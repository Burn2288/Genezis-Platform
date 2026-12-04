//! DEV17 finite owner-operated synthetic effect guard. Existing policy and
//! current credential resolver are the ONLY authority engines. A saved snapshot
//! is DATA, never permission; every new create/send needs a closed current permit.
//! No outcome is changed here: denial cannot cancel/relabel a possible send.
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
    identity::store::{DbUtc, IdentityUnitOfWork, UowBinding},
    mfa::shared::VerifiedActor,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AuthorizationSnapshot {
    pub(crate) actor_subject_id: String,
    pub(crate) actor_session_id: String,
    pub(crate) audience: String,
    pub(crate) session_epoch: String,
    pub(crate) identity_epoch: String,
    pub(crate) privacy_epoch: String,
    pub(crate) session_binding_epoch: Option<String>,
    pub(crate) action: Action,
    pub(crate) scope: Scope,
    pub(crate) grant_id: String,
    pub(crate) grant_version: u64,
    pub(crate) grant_lineage: Vec<(String, u64)>,
    pub(crate) membership_epoch: u64,
    pub(crate) membership_version: u64,
    pub(crate) ownership_epoch: u64,
    pub(crate) coordinates: IngressCoordinates,
    pub(crate) intent_digest: String,
    pub(crate) causation_event_id: Option<String>,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum AuthorizationError {
    Denied,
    Stale,
    InvalidInput,
}

/// Nonserializable, noncloneable permit borrowing actual current server state.
/// No public field/constructor accepting a caller 'verified' flag. S1/S2 MUST
/// call ensure_current immediately before their create/SEND_STARTED write; S4
/// commits that boundary before invoking its fixed synthetic executor outside SQL.
pub(crate) struct CurrentEffectPermit<'a> {
    snapshot: AuthorizationSnapshot,
    authority: &'a AuthorityState,
    byob: &'a ByobState,
    inbox: &'a InboxState,
    vault: &'a PrivateCustody,
    actor: &'a VerifiedActor,
    binding: UowBinding,
}
impl CurrentEffectPermit<'_> {
    pub(crate) fn snapshot(&self) -> &AuthorizationSnapshot {
        &self.snapshot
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
            &self.snapshot.grant_id,
            &self.snapshot.coordinates.resource_id,
            &self.snapshot.intent_digest,
            self.snapshot.causation_event_id.as_deref(),
            clock,
        )?;
        if current != self.snapshot {
            return Err(AuthorizationError::Stale);
        }
        Ok(())
    }
}
