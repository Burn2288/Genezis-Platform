//! DEV17 finite initiating-owner Session guard, NOT a new policy engine.
//! S1's snapshots are DATA. Create and immediately-before-send require an actual
//! current-UOW permit. This module NEVER mutates an outcome: later denial cannot
//! turn a possible send/UNKNOWN into cancellation or provider success.
use super::model::{AuthoritySnapshot, Causation, Effect, EffectIntent};
use crate::{
    authority::{
        model::{Action, AuthorityState, Scope},
        policy,
    },
    byob::{
        custody::PrivateCustody,
        model::ByobState,
        rotation::{self, ActiveCredentialExpectation},
    },
    event_inbox::{model::InboxState, shared::IngressCoordinates},
    identity::{
        principal::positive_to_pg_i64,
        store::{DbUtc, IdentityUnitOfWork, UowBinding},
    },
    mfa::shared::VerifiedActor,
};
use genezis_contracts::PositiveInteger;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum AuthorizationError {
    Denied,
    Stale,
    InvalidInput,
}
impl std::fmt::Display for AuthorizationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "EFFECT_AUTH:{self:?}")
    }
}
impl std::error::Error for AuthorizationError {}

/// No Clone, serde, public fields, body verified flag, or UID actor constructor.
/// Borrows actual current loaded server state; S1/S2 recheck at their final write.
pub(crate) struct CurrentEffectPermit<'a> {
    snapshot: AuthoritySnapshot,
    intent: EffectIntent,
    normalized_digest: String,
    causation: Option<Causation>,
    authority: &'a AuthorityState,
    byob: &'a ByobState,
    inbox: &'a InboxState,
    vault: &'a PrivateCustody,
    actor: &'a VerifiedActor,
    binding: UowBinding,
}
pub(crate) type CreationPermit<'a> = CurrentEffectPermit<'a>;
pub(crate) type DispatchPermit<'a> = CurrentEffectPermit<'a>;
impl CurrentEffectPermit<'_> {
    pub(crate) fn snapshot(&self) -> &AuthoritySnapshot {
        &self.snapshot
    }
    pub(crate) fn intent(&self) -> &EffectIntent {
        &self.intent
    }
    pub(crate) fn normalized_digest(&self) -> &str {
        &self.normalized_digest
    }
    pub(crate) fn causation(&self) -> Option<&Causation> {
        self.causation.as_ref()
    }
    pub(crate) fn ensure_current(
        &self,
        uow: &IdentityUnitOfWork,
        clock: &DbUtc,
    ) -> Result<(), AuthorizationError> {
        if !uow.matches_binding(&self.binding) {
            return Err(AuthorizationError::Denied);
        }
        let current = check_current(
            self.authority,
            self.byob,
            self.inbox,
            self.vault,
            self.actor,
            uow,
            &self.snapshot.grant.id,
            &self.snapshot.coordinates.resource_id,
            self.causation.as_ref(),
            clock,
        )?;
        if current != self.snapshot {
            return Err(AuthorizationError::Stale);
        }
        Ok(())
    }
    /// Runner supplies its CURRENT stored effect before durable SEND_STARTED.
    /// S4 commits that boundary, then invokes only its fixed executor outside SQL.
    pub(crate) fn ensure_for(
        &self,
        effect: &Effect,
        uow: &IdentityUnitOfWork,
        clock: &DbUtc,
    ) -> Result<(), AuthorizationError> {
        if effect.authority != self.snapshot
            || effect.intent != self.intent
            || effect.normalized_digest != self.normalized_digest
            || effect.causation != self.causation
        {
            return Err(AuthorizationError::Stale);
        }
        self.ensure_current(uow, clock)
    }
}

/// Exact requested source grant is a DATA selector. Existing current_grant checks
/// its whole lineage/epochs/revoke/expiry; a different still-valid root cannot
/// substitute for this pin. Existing authorize separately proves current actor.
fn selected_grant<'a>(
    authority: &'a AuthorityState,
    subject: &str,
    grant_id: &str,
    scope: &Scope,
    now: i64,
) -> Result<&'a crate::authority::model::CapabilityGrant, AuthorizationError> {
    let grant = authority
        .grants
        .get(grant_id)
        .ok_or(AuthorizationError::Denied)?;
    if grant.subject_id != subject
        || !grant.actions.contains(&Action::ModerationRestrict)
        || !policy::scope_contains(&grant.scope, scope)
    {
        return Err(AuthorizationError::Denied);
    }
    policy::current_grant(authority, grant, now).map_err(|_| AuthorizationError::Denied)?;
    Ok(grant)
}
fn epoch(value: &PositiveInteger) -> Result<u64, AuthorizationError> {
    // S1 finite persisted projection is u64; deny physical nonrepresentation,
    // never cast/truncate an arbitrary logical PositiveInteger through a float.
    u64::try_from(positive_to_pg_i64(value).map_err(|_| AuthorizationError::InvalidInput)?)
        .map_err(|_| AuthorizationError::InvalidInput)
}
#[allow(clippy::too_many_arguments)]
fn check_current(
    authority: &AuthorityState,
    byob: &ByobState,
    inbox: &InboxState,
    vault: &PrivateCustody,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    grant_id: &str,
    resource_id: &str,
    causation: Option<&Causation>,
    clock: &DbUtc,
) -> Result<AuthoritySnapshot, AuthorizationError> {
    if !uow.matches_binding(clock.binding())
        || !actor.matches_uow(uow)
        || actor.ensure_current(clock.value()).is_err()
    {
        return Err(AuthorizationError::Denied);
    }
    let resource = byob
        .resources
        .records
        .get(resource_id)
        .ok_or(AuthorizationError::Denied)?;
    let scope = Scope::Resource {
        project_id: resource.target.project_id.clone(),
        resource_id: resource_id.into(),
    };
    policy::authorize(
        authority,
        actor,
        uow,
        Action::ModerationRestrict,
        &scope,
        clock.value(),
    )
    .map_err(|_| AuthorizationError::Denied)?;
    let grant = selected_grant(
        authority,
        actor.subject_id(),
        grant_id,
        &scope,
        clock.value().timestamp(),
    )?;
    let binding = byob
        .bindings
        .get(&resource.target.binding_id)
        .ok_or(AuthorizationError::Denied)?;
    let expected = ActiveCredentialExpectation {
        binding_id: binding.id.clone(),
        custody_receipt_id: binding.custody_receipt_id.clone(),
        binding_epoch: binding.epoch,
        credential_epoch: binding.credential_epoch,
    };
    let active = rotation::resolve_active(vault, byob, authority, actor, uow, &expected, clock)
        .map_err(|_| AuthorizationError::Denied)?;
    if resource.target.project_id != active.project_id
        || resource.target.bot_id != active.bot_id
        || resource.target.binding_version != binding.version
        || resource.target.binding_epoch != binding.epoch
        || resource.audience != actor.audience()
        || !resource.rights.is_administrator
        || !resource.rights.can_restrict_members
        || clock.value().timestamp() < resource.observed_at
        || clock.value().timestamp() >= resource.control_expires_at
    {
        return Err(AuthorizationError::Denied);
    }
    let coordinates = IngressCoordinates {
        bot_id: active.bot_id,
        project_id: binding.project_id.clone(),
        binding_id: binding.id.clone(),
        binding_version: binding.version,
        binding_epoch: binding.epoch,
        credential_epoch: binding.credential_epoch,
        custody_receipt_id: binding.custody_receipt_id.clone(),
        resource_id: resource_id.into(),
        resource_version: resource.version,
        provider_chat_id: resource.provider_chat_id.clone(),
    };
    if let Some(cause) = causation {
        let record = inbox
            .records
            .get(&cause.event_id)
            .ok_or(AuthorizationError::Denied)?;
        if record.quarantined
            || record.normalized_digest != cause.normalized_digest
            || record.coordinates != coordinates
        {
            return Err(AuthorizationError::Denied);
        }
    }
    let epochs = actor.epochs();
    Ok(AuthoritySnapshot {
        subject_id: actor.subject_id().into(),
        session_id: actor.session_id().into(),
        audience: actor.audience().into(),
        session_epoch: epoch(&epochs.session)?,
        identity_epoch: epoch(&epochs.identity)?,
        session_binding_epoch: epochs.binding.as_ref().map(epoch).transpose()?,
        privacy_epoch: epoch(&epochs.privacy)?,
        grant: grant.clone(),
        coordinates,
    })
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn for_creation<'a>(
    authority: &'a AuthorityState,
    byob: &'a ByobState,
    inbox: &'a InboxState,
    vault: &'a PrivateCustody,
    actor: &'a VerifiedActor,
    uow: &IdentityUnitOfWork,
    grant_id: &str,
    resource_id: &str,
    intent: &EffectIntent,
    normalized_digest: &str,
    causation: Option<&Causation>,
    clock: &DbUtc,
) -> Result<CreationPermit<'a>, AuthorizationError> {
    if !intent.validate() || normalized_digest.is_empty() || normalized_digest.len() > 128 {
        return Err(AuthorizationError::InvalidInput);
    }
    let snapshot = check_current(
        authority,
        byob,
        inbox,
        vault,
        actor,
        uow,
        grant_id,
        resource_id,
        causation,
        clock,
    )?;
    Ok(CurrentEffectPermit {
        snapshot,
        intent: intent.clone(),
        normalized_digest: normalized_digest.into(),
        causation: causation.cloned(),
        authority,
        byob,
        inbox,
        vault,
        actor,
        binding: uow.binding(),
    })
}
#[allow(clippy::too_many_arguments)]
pub(crate) fn for_dispatch<'a>(
    effect: &Effect,
    authority: &'a AuthorityState,
    byob: &'a ByobState,
    inbox: &'a InboxState,
    vault: &'a PrivateCustody,
    actor: &'a VerifiedActor,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
) -> Result<DispatchPermit<'a>, AuthorizationError> {
    let permit = for_creation(
        authority,
        byob,
        inbox,
        vault,
        actor,
        uow,
        &effect.authority.grant.id,
        &effect.authority.coordinates.resource_id,
        &effect.intent,
        &effect.normalized_digest,
        effect.causation.as_ref(),
        clock,
    )?;
    permit.ensure_for(effect, uow, clock)?;
    Ok(permit)
}
