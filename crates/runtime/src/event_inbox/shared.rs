//! Server-created synthetic ingress context. Saved coordinates are DATA only.
use crate::{
    authority::model::AuthorityState,
    byob::{
        custody::PrivateCustody,
        model::ByobState,
        rotation::{self, ActiveCredentialExpectation},
    },
    identity::store::{DbUtc, IdentityUnitOfWork, UowBinding},
    mfa::shared::{MfaError, MfaResult, VerifiedActor},
};
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct IngressCoordinates {
    pub(crate) bot_id: String,
    pub(crate) project_id: String,
    pub(crate) binding_id: String,
    pub(crate) binding_version: u64,
    pub(crate) binding_epoch: u64,
    pub(crate) credential_epoch: u64,
    pub(crate) custody_receipt_id: String,
    pub(crate) resource_id: String,
    pub(crate) resource_version: u64,
    pub(crate) provider_chat_id: String,
}
/// Constructed only by the explicit isolated server adapter, never request JSON.
pub(crate) struct SyntheticBotAdapter {
    bot_id: &'static str,
}
impl SyntheticBotAdapter {
    pub(crate) fn fixture() -> Self {
        Self { bot_id: "900001" }
    }
    pub(crate) fn resolve<'a>(
        &'a self,
        byob: &'a ByobState,
        authority: &'a AuthorityState,
        vault: &'a PrivateCustody,
        actor: &'a VerifiedActor,
        uow: &IdentityUnitOfWork,
        expected: ActiveCredentialExpectation,
        chat: &str,
        clock: &DbUtc,
    ) -> MfaResult<ResolvedIngress<'a>> {
        let coordinates = coordinates(
            self, byob, authority, vault, actor, uow, &expected, chat, clock,
        )?;
        Ok(ResolvedIngress {
            adapter: self,
            byob,
            authority,
            vault,
            actor,
            expected,
            coordinates,
            binding: uow.binding(),
        })
    }
}
/// No Clone/serde/public fields/caller-constructed verified flag. Borrows current
/// locked BYOB/Authority state; EACH new consumer must call ensure_current.
pub(crate) struct ResolvedIngress<'a> {
    adapter: &'a SyntheticBotAdapter,
    byob: &'a ByobState,
    authority: &'a AuthorityState,
    vault: &'a PrivateCustody,
    actor: &'a VerifiedActor,
    expected: ActiveCredentialExpectation,
    coordinates: IngressCoordinates,
    binding: UowBinding,
}
impl ResolvedIngress<'_> {
    pub(crate) fn coordinates(&self) -> &IngressCoordinates {
        &self.coordinates
    }
    pub(crate) fn ensure_for(
        &self,
        pinned: &IngressCoordinates,
        uow: &IdentityUnitOfWork,
        clock: &DbUtc,
    ) -> MfaResult<()> {
        self.ensure_current(uow, clock)?;
        if &self.coordinates != pinned {
            return Err(MfaError::Denied);
        }
        Ok(())
    }
    pub(crate) fn ensure_current(&self, uow: &IdentityUnitOfWork, clock: &DbUtc) -> MfaResult<()> {
        if !uow.matches_binding(&self.binding) {
            return Err(MfaError::Denied);
        }
        let now = coordinates(
            self.adapter,
            self.byob,
            self.authority,
            self.vault,
            self.actor,
            uow,
            &self.expected,
            &self.coordinates.provider_chat_id,
            clock,
        )?;
        if now != self.coordinates {
            return Err(MfaError::Denied);
        }
        Ok(())
    }
}
#[allow(clippy::too_many_arguments)]
fn coordinates(
    adapter: &SyntheticBotAdapter,
    byob: &ByobState,
    authority: &AuthorityState,
    vault: &PrivateCustody,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    expected: &ActiveCredentialExpectation,
    chat: &str,
    clock: &DbUtc,
) -> MfaResult<IngressCoordinates> {
    let active = rotation::resolve_active(vault, byob, authority, actor, uow, expected, clock)
        .map_err(|_| MfaError::Denied)?;
    if active.bot_id != adapter.bot_id {
        return Err(MfaError::Denied);
    }
    let b = byob
        .bindings
        .get(&active.binding_id)
        .ok_or(MfaError::Denied)?;
    let mut matches = byob
        .resources
        .records
        .values()
        .filter(|r| r.provider_chat_id == chat && r.target.bot_id == adapter.bot_id);
    let r = matches.next().ok_or(MfaError::Denied)?;
    if matches.next().is_some() {
        return Err(MfaError::Denied);
    }
    if r.target.project_id != b.project_id
        || r.target.binding_id != b.id
        || r.target.binding_version != b.version
        || r.target.binding_epoch != b.epoch
        || r.audience != actor.audience()
        || !r.rights.is_administrator
        || clock.value().timestamp() < r.observed_at
        || clock.value().timestamp() >= r.control_expires_at
    {
        return Err(MfaError::Denied);
    }
    Ok(IngressCoordinates {
        bot_id: active.bot_id,
        project_id: b.project_id.clone(),
        binding_id: b.id.clone(),
        binding_version: b.version,
        binding_epoch: b.epoch,
        credential_epoch: b.credential_epoch,
        custody_receipt_id: b.custody_receipt_id.clone(),
        resource_id: r.target.resource_id.clone(),
        resource_version: r.version,
        provider_chat_id: r.provider_chat_id.clone(),
    })
}
