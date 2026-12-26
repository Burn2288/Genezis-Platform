//! Closed current ingress witnesses. Saved coordinates remain DATA only.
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
            self.bot_id,
            byob,
            authority,
            vault,
            actor,
            uow,
            &expected,
            chat,
            clock,
        )?;
        Ok(ResolvedIngress {
            source: IngressSource::Synthetic(self),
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
enum IngressSource<'a> {
    Synthetic(&'a SyntheticBotAdapter),
    Live(&'a LiveMembershipBatch),
}
pub(crate) struct ResolvedIngress<'a> {
    source: IngressSource<'a>,
    byob: &'a ByobState,
    authority: &'a AuthorityState,
    vault: &'a PrivateCustody,
    actor: &'a VerifiedActor,
    expected: ActiveCredentialExpectation,
    coordinates: IngressCoordinates,
    binding: UowBinding,
}
impl ResolvedIngress<'_> {
    pub(super) fn ensure_update(&self, update: &super::model::SyntheticUpdate) -> MfaResult<()> {
        if let IngressSource::Live(batch) = &self.source {
            if batch.update.as_ref() != Some(update) {
                return Err(MfaError::Denied);
            }
        }
        Ok(())
    }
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
        let bot_id = match &self.source {
            IngressSource::Synthetic(adapter) => adapter.bot_id,
            IngressSource::Live(batch) => {
                batch.ensure_actor(self.actor)?;
                batch.coordinates.bot_id.as_str()
            }
        };
        let now = coordinates(
            bot_id,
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
    bot_id: &str,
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
    if active.bot_id != bot_id {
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
        .filter(|r| r.provider_chat_id == chat && r.target.bot_id == bot_id);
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

/// Private token holder before commit. No serde/Clone/Debug/raw constructor.
pub(crate) struct PendingLiveMembershipPoll {
    credential: crate::byob::resources::PendingLiveCredential,
    coordinates: IngressCoordinates,
    subject: String,
    session: String,
}
/// Only release with the matching real primary-UOW CommitReceipt creates this.
pub(crate) struct CommittedLiveMembershipPoll {
    credential: crate::byob::resources::CommittedLiveCredential,
    coordinates: IngressCoordinates,
    subject: String,
    session: String,
}
/// Created only by this module's actual post-commit fixed provider call.
/// No raw JSON/verified bool/credential is accepted as evidence by a constructor.
pub(crate) struct LiveMembershipBatch {
    transition: Option<MembershipTransition>,
    coordinates: IngressCoordinates,
    subject: String,
    session: String,
    update: Option<super::model::SyntheticUpdate>,
}
impl PendingLiveMembershipPoll {
    pub(crate) fn prepare(
        byob: &ByobState,
        authority: &AuthorityState,
        vault: &PrivateCustody,
        actor: &VerifiedActor,
        uow: &IdentityUnitOfWork,
        expected: ActiveCredentialExpectation,
        resource_id: &str,
        clock: &DbUtc,
    ) -> MfaResult<Self> {
        let resource = byob
            .resources
            .records
            .get(resource_id)
            .ok_or(MfaError::Denied)?;
        let binding = byob
            .bindings
            .get(&expected.binding_id)
            .ok_or(MfaError::Denied)?;
        let pin = coordinates(
            &binding.bot_id,
            byob,
            authority,
            vault,
            actor,
            uow,
            &expected,
            &resource.provider_chat_id,
            clock,
        )?;
        if pin.resource_id != resource_id {
            return Err(MfaError::Denied);
        }
        let credential =
            rotation::prepare_live_credential(vault, byob, authority, actor, uow, &expected, clock)
                .map_err(|_| MfaError::Denied)?;
        credential
            .ensure_for(binding, uow)
            .map_err(|_| MfaError::Denied)?;
        Ok(Self {
            credential,
            coordinates: pin,
            subject: actor.subject_id().to_owned(),
            session: actor.session_id().to_owned(),
        })
    }
    pub(crate) fn release(
        self,
        receipt: &crate::postgres::unit_of_work::CommitReceipt,
    ) -> MfaResult<CommittedLiveMembershipPoll> {
        let credential = self
            .credential
            .release(receipt)
            .map_err(|_| MfaError::Denied)?;
        Ok(CommittedLiveMembershipPoll {
            credential,
            coordinates: self.coordinates,
            subject: self.subject,
            session: self.session,
        })
    }
}
impl CommittedLiveMembershipPoll {
    /// Call ONLY outside SQL, with the fixed server-owned client. No caller method,
    /// update JSON, endpoint, token, or offset/ACK can enter this boundary.
    pub(crate) fn poll(
        self,
        client: &crate::core_ops::telegram_bot_api::TelegramBotApiClient,
    ) -> MfaResult<LiveMembershipBatch> {
        let result =
            self.credential
                .expose(|token| {
                    client.call_method(token,"getUpdates",
            &serde_json::json!({"limit":1,"timeout":0,"allowed_updates":["chat_member"]}))
                })
                .map_err(|_| MfaError::Denied)?
                .map_err(|_| MfaError::StorageUnavailable)?;
        let update = super::ingress::normalize_live_membership(&result)?;
        if update
            .as_ref()
            .is_some_and(|u| u.provider_chat_id() != self.coordinates.provider_chat_id)
        {
            return Err(MfaError::Denied);
        }
        Ok(LiveMembershipBatch {
            transition: live_transition(&result),
            coordinates: self.coordinates,
            subject: self.subject,
            session: self.session,
            update,
        })
    }
}
// Keep the Telegram transition only in this authenticated batch. A stored
// membership snapshot alone cannot distinguish a join from a role change.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct MembershipTransition {
    entered: bool,
    at: i64,
    welcome: bool,
}

fn live_transition(rows: &serde_json::Value) -> Option<MembershipTransition> {
    let [row] = rows.as_array()?.as_slice() else { return None };
    let event = &row["chat_member"];
    let old = &event["old_chat_member"];
    let new = &event["new_chat_member"];
    let id = new["user"]["id"].as_i64()?;
    if id <= 0 || old["user"]["id"].as_i64() != Some(id)
        || new["user"]["is_bot"] != false
    {
        return None;
    }
    let present = |member: &serde_json::Value| match member["status"].as_str()? {
        "creator" | "administrator" | "member" => Some(true),
        "left" | "kicked" => Some(false),
        "restricted" => member["is_member"].as_bool(),
        _ => None,
    };
    let entered = present(new)?;
    if present(old)? == entered { return None; }
    Some(MembershipTransition {
        entered,
        at: event["date"].as_i64().filter(|t| *t > 0)?,
        // Keep the existing, narrower welcome trigger.
        welcome: matches!(old["status"].as_str(), Some("left" | "kicked")) && new["status"] == "member",
    })
}

#[cfg(test)]
#[test]
fn ft2012_join_requires_a_transition_for_the_same_person() {
    let mut rows = serde_json::json!([{"chat_member": {
        "date": 100,
        "old_chat_member": {"status":"left","user":{"id":42}},
        "new_chat_member": {"status":"member","user":{"id":42,"is_bot":false}}
    }}]);
    assert_eq!(live_transition(&rows), Some(MembershipTransition { entered: true, at: 100, welcome: true }));
    rows[0]["chat_member"]["old_chat_member"]["status"] = "administrator".into();
    assert_eq!(live_transition(&rows), None);
    rows[0]["chat_member"]["new_chat_member"]["status"] = "left".into();
    assert_eq!(live_transition(&rows), Some(MembershipTransition { entered: false, at: 100, welcome: false }));
    rows[0]["chat_member"]["new_chat_member"]["status"] = "member".into();
    rows[0]["chat_member"]["old_chat_member"]["status"] = "left".into();
    rows[0]["chat_member"]["old_chat_member"]["user"]["id"] = 43.into();
    assert_eq!(live_transition(&rows), None);
}
impl LiveMembershipBatch {
    pub(crate) fn live_join_at(&self) -> Option<i64> {
        self.transition.filter(|t| t.welcome).map(|t| t.at)
    }
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    pub(crate) fn confirmed_transition(&self, row: &super::model::InboxRecord) -> Option<(bool, i64)> {
        let t = self.transition?;
        if row.quarantined || self.coordinates != row.coordinates || self.update.as_ref() != Some(&row.update)
            || t.at > row.received_at { return None; }
        Some((t.entered, t.at))
    }
    pub(crate) fn is_empty(&self) -> bool {
        self.update.is_none()
    }
    pub(crate) fn update_id(&self) -> Option<u64> {
        self.update.as_ref().map(|u| u.update_id())
    }
    fn ensure_actor(&self, actor: &VerifiedActor) -> MfaResult<()> {
        if actor.subject_id() != self.subject || actor.session_id() != self.session {
            return Err(MfaError::Denied);
        }
        Ok(())
    }
    pub(crate) fn resolve<'a>(
        &'a self,
        byob: &'a ByobState,
        authority: &'a AuthorityState,
        vault: &'a PrivateCustody,
        actor: &'a VerifiedActor,
        uow: &IdentityUnitOfWork,
        clock: &DbUtc,
    ) -> MfaResult<ResolvedIngress<'a>> {
        self.ensure_actor(actor)?;
        let pin = &self.coordinates;
        let expected = ActiveCredentialExpectation {
            binding_id: pin.binding_id.clone(),
            custody_receipt_id: pin.custody_receipt_id.clone(),
            binding_epoch: pin.binding_epoch,
            credential_epoch: pin.credential_epoch,
        };
        let current = coordinates(
            &pin.bot_id,
            byob,
            authority,
            vault,
            actor,
            uow,
            &expected,
            &pin.provider_chat_id,
            clock,
        )?;
        if &current != pin {
            return Err(MfaError::Denied);
        }
        Ok(ResolvedIngress {
            source: IngressSource::Live(self),
            byob,
            authority,
            vault,
            actor,
            expected,
            coordinates: current,
            binding: uow.binding(),
        })
    }
    pub(crate) fn receive(
        &self,
        state: &mut super::model::InboxState,
        context: &ResolvedIngress<'_>,
        uow: &IdentityUnitOfWork,
        clock: &DbUtc,
    ) -> MfaResult<super::model::ReceiveOutcome> {
        match &context.source {
            IngressSource::Live(batch) if std::ptr::eq(*batch, self) => {}
            _ => return Err(MfaError::Denied),
        }
        let update = self.update.clone().ok_or(MfaError::NotFound)?;
        super::ingress::receive(state, context, update, uow, clock)
    }
}

// Keep construction of live batches inside the sealed ingress boundary.
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
#[path = "../core_ops/ft_command_worker.rs"]
pub(crate) mod ft_command_worker;
