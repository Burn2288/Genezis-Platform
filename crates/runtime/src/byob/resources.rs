//! Independent synthetic resource control, NOT getMe or token possession.
//! S2 embeds ResourceState in ByobState. S4 loads current binding/authority and
//! uses the same existing UOW; token custody never enters these types.
use crate::{
    identity::store::{IdentityUnitOfWork, UowBinding},
    mfa::shared::VerifiedActor,
};
use chrono::{DateTime, Utc};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BotRights {
    pub(crate) is_administrator: bool,
    pub(crate) can_invite_users: bool,
    pub(crate) can_restrict_members: bool,
    pub(crate) can_delete_messages: bool,
    pub(crate) can_post_messages: bool,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ControlTarget {
    pub(crate) project_id: String,
    pub(crate) binding_id: String,
    pub(crate) binding_version: u64,
    pub(crate) bot_id: String,
    pub(crate) resource_id: String,
    /// 0 means an absent resource, otherwise the currently loaded row version.
    pub(crate) resource_version: u64,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ControlClaims {
    target: ControlTarget,
    actor_subject: String,
    actor_audience: String,
    provider_actor_id: String,
    provider_chat_id: String,
    rights: BotRights,
    observed_at: i64,
    expires_at: i64,
}
/// Untrusted signed bytes; only verify_control can turn them into a sealed fact.
pub(crate) struct SignedControlObservation {
    payload: Vec<u8>,
    signature: [u8; 64],
}
/// No Deserialize/Clone or caller-controlled 'verified' constructor.
pub(crate) struct VerifiedResourceControl {
    claims: ControlClaims,
    actor_session: String,
    uow: UowBinding,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ResourceError {
    Denied,
    Conflict,
    Expired,
    InvalidInput,
}
impl VerifiedResourceControl {
    pub(crate) fn target(&self) -> &ControlTarget {
        &self.claims.target
    }
    pub(crate) fn ensure_for(
        &self,
        actor: &VerifiedActor,
        uow: &IdentityUnitOfWork,
        target: &ControlTarget,
        now: DateTime<Utc>,
    ) -> Result<(), ResourceError> {
        if !uow.matches_binding(&self.uow)
            || !actor.matches_uow(uow)
            || actor.ensure_current(now).is_err()
            || self.actor_session != actor.session_id()
            || self.claims.actor_subject != actor.subject_id()
            || self.claims.actor_audience != actor.audience()
            || &self.claims.target != target
        {
            return Err(ResourceError::Denied);
        }
        if now.timestamp() < self.claims.observed_at || now.timestamp() >= self.claims.expires_at {
            return Err(ResourceError::Expired);
        }
        Ok(())
    }
}

/// The key is supplied only by the isolated provider instance, never by HTTP.
/// A signature from the independent control adapter is required, not getMe.
pub(crate) fn verify_control(
    key: &VerifyingKey,
    observation: SignedControlObservation,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    target: &ControlTarget,
    now: DateTime<Utc>,
) -> Result<VerifiedResourceControl, ResourceError> {
    key.verify_strict(
        &observation.payload,
        &Signature::from_bytes(&observation.signature),
    )
    .map_err(|_| ResourceError::Denied)?;
    let claims: ControlClaims =
        serde_json::from_slice(&observation.payload).map_err(|_| ResourceError::InvalidInput)?;
    if claims.expires_at <= claims.observed_at
        || claims
            .expires_at
            .checked_sub(claims.observed_at)
            .is_none_or(|ttl| ttl > 300)
        || claims.provider_actor_id.is_empty()
        || claims.provider_chat_id.is_empty()
        || !claims.rights.is_administrator
    {
        return Err(ResourceError::Denied);
    }
    let verified = VerifiedResourceControl {
        claims,
        actor_session: actor.session_id().into(),
        uow: uow.binding(),
    };
    verified.ensure_for(actor, uow, target, now)?;
    Ok(verified)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ResourceRecord {
    pub(crate) target: ControlTarget,
    pub(crate) version: u64,
    pub(crate) provider_chat_id: String,
    pub(crate) provider_actor_id: String,
    pub(crate) controller_subject_id: String,
    pub(crate) audience: String,
    pub(crate) rights: BotRights,
    pub(crate) observed_at: i64,
    pub(crate) control_expires_at: i64,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct ResourceState {
    pub(crate) records: BTreeMap<String, ResourceRecord>,
}
