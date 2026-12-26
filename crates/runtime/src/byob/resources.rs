//! Signed resource control observations, never token possession as owner authority.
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
    pub(crate) binding_epoch: u64,
    pub(crate) bot_id: String,
    pub(crate) resource_id: String,
    /// 0 means an absent resource, otherwise the currently loaded row version.
    pub(crate) resource_version: u64,
}
/// TG-R01 and TG-R02 are independent observations. Only retain the match
/// against the signed target, never another bot's identity or chat details.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct GuardObservation {
    pub(crate) capable: Option<bool>,
    pub(crate) assigned: Option<bool>,
}

impl GuardObservation {
    pub(crate) fn from_results(
        me: &serde_json::Value,
        chat: &serde_json::Value,
        bot_id: u64,
        chat_id: i64,
    ) -> Option<Self> {
        if bot_id == 0 || me["id"].as_u64() != Some(bot_id) || me["is_bot"] != true
            || chat["id"].as_i64() != Some(chat_id) || chat["type"] != "supergroup"
        {
            return None;
        }
        let guard = &chat["guard_bot"];
        let assigned = guard["id"].as_u64()
            .filter(|id| *id > 0 && guard["is_bot"] == true)
            .map(|id| id == bot_id);
        Some(Self { capable: me["supports_join_request_queries"].as_bool(), assigned })
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ControlClaims {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    guard: Option<GuardObservation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    chat_type: Option<String>,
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
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    pub(crate) fn same_controller(&self, old: &ResourceRecord) -> bool {
        self.claims.provider_actor_id == old.provider_actor_id
            && self.claims.actor_subject == old.controller_subject_id
            && self.claims.actor_audience == old.audience
    }

    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    pub(crate) fn resource_type(&self, primary: bool) -> Result<&'static str, ResourceError> {
        signed_resource_type(&self.claims, primary)
    }

    pub(crate) fn rights(&self) -> &BotRights {
        &self.claims.rights
    }
    pub(crate) fn provider_chat_id(&self) -> &str {
        &self.claims.provider_chat_id
    }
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

/// Private BYOB credential staged by the existing custody reader, tied to the
/// same current binding and UOW as the pending external work. No serde/Clone/Debug.
/// Custody is the intended producer; this bridge does not read secrets itself.
pub(crate) struct PendingLiveCredential {
    bytes: Vec<u8>,
    pin: super::model::BotBinding,
    uow: UowBinding,
}
impl Drop for PendingLiveCredential {
    fn drop(&mut self) {
        self.bytes.fill(0);
    }
}
impl PendingLiveCredential {
    pub(crate) fn from_custody(
        bytes: Vec<u8>,
        binding: &super::model::BotBinding,
        uow: &IdentityUnitOfWork,
    ) -> Result<Self, ResourceError> {
        let mut bytes = bytes;
        let valid = !bytes.is_empty()
            && bytes.len() <= 256
            && !bytes.starts_with(b"DEV14_TEST:")
            && std::str::from_utf8(&bytes).is_ok()
            && bytes.iter().all(|b| b.is_ascii_graphic());
        if !valid {
            bytes.fill(0);
            return Err(ResourceError::Denied);
        }
        Ok(Self {
            bytes,
            pin: binding.clone(),
            uow: uow.binding(),
        })
    }
    pub(crate) fn ensure_for(
        &self,
        binding: &super::model::BotBinding,
        uow: &IdentityUnitOfWork,
    ) -> Result<(), ResourceError> {
        if !uow.matches_binding(&self.uow)
            || self.pin.id != binding.id
            || self.pin.project_id != binding.project_id
            || self.pin.bot_id != binding.bot_id
            || self.pin.version != binding.version
            || self.pin.epoch != binding.epoch
            || self.pin.credential_epoch != binding.credential_epoch
            || self.pin.custody_receipt_id != binding.custody_receipt_id
            || self.pin.ownership_epoch != binding.ownership_epoch
            || self.pin.audience != binding.audience
            || self.pin.staged_by != binding.staged_by
            || self.pin.status != binding.status
        {
            return Err(ResourceError::Denied);
        }
        Ok(())
    }
    pub(crate) fn release(
        mut self,
        commit: &crate::postgres::unit_of_work::CommitReceipt,
    ) -> Result<CommittedLiveCredential, ResourceError> {
        if !self.uow.matches_commit(commit) {
            return Err(ResourceError::Denied);
        }
        Ok(CommittedLiveCredential {
            bytes: std::mem::take(&mut self.bytes),
        })
    }
}
pub(crate) struct CommittedLiveCredential {
    bytes: Vec<u8>,
}
impl Drop for CommittedLiveCredential {
    fn drop(&mut self) {
        self.bytes.fill(0);
    }
}
impl CommittedLiveCredential {
    pub(crate) fn expose<T>(&self, f: impl FnOnce(&str) -> T) -> Result<T, ResourceError> {
        let token = std::str::from_utf8(&self.bytes).map_err(|_| ResourceError::Denied)?;
        Ok(f(token))
    }
}

/// Server-owned live provider. Keep this instance/key for evidence verification;
/// neither the key nor a signed observation is accepted from browser input.
pub(crate) struct LiveResourceProvider {
    signing: ed25519_dalek::SigningKey,
    client: crate::core_ops::telegram_bot_api::TelegramBotApiClient,
}

/// Prepared under current authority, consumed outside SQL, then recorded in a
/// fresh ordinary UOW with record_control (which rechecks all current pins).
/// No Clone/Deserialize, credential, or browser-supplied provider actor ID.
pub(crate) struct LiveControlProbe {
    target: ControlTarget,
    subject: String,
    audience: String,
    telegram_user_id: u64,
    chat_id: i64,
    observed_at: DateTime<Utc>,
}
impl LiveResourceProvider {
    pub(crate) fn new(
        client: crate::core_ops::telegram_bot_api::TelegramBotApiClient,
    ) -> Result<Self, ResourceError> {
        let mut seed = [0u8; 32];
        getrandom::getrandom(&mut seed).map_err(|_| ResourceError::InvalidInput)?;
        let signing = ed25519_dalek::SigningKey::from_bytes(&seed);
        seed.fill(0);
        Ok(Self { signing, client })
    }

    pub(crate) fn verifying_key(&self) -> VerifyingKey {
        self.signing.verifying_key()
    }

    pub(crate) fn prepare(
        &self,
        state: &ByobState,
        authority: &AuthorityState,
        actor: &VerifiedActor,
        uow: &IdentityUnitOfWork,
        target: &ControlTarget,
        chat_id: i64,
        now: DateTime<Utc>,
    ) -> Result<LiveControlProbe, ResourceError> {
        current_target(state, authority, actor, uow, target, now)?;
        let telegram_user_id=actor.subject_id().strip_prefix("subj-tg-").and_then(|v|v.parse::<u64>().ok()).filter(|v|*v>0).ok_or(ResourceError::Denied)?;
        self.prepare_with_user_id(state,authority,actor,uow,target,chat_id,telegram_user_id,now)
    }
    /// Genuine actor's provider UID comes ONLY from S1's locked same-UOW reader.
    pub(crate) fn prepare_current(
        &self,state:&ByobState,authority:&AuthorityState,actor:&VerifiedActor,uow:&IdentityUnitOfWork,
        target:&ControlTarget,chat_id:i64,provider:&crate::identity::store::CurrentTelegramProviderSubject,
        clock:&crate::identity::store::DbUtc,
    )->Result<LiveControlProbe,ResourceError> {
        let user=provider.telegram_user_id(actor,uow,clock).map_err(|_|ResourceError::Denied)?;
        self.prepare_with_user_id(state,authority,actor,uow,target,chat_id,user,clock.value())
    }
    fn prepare_with_user_id(
        &self,state:&ByobState,authority:&AuthorityState,actor:&VerifiedActor,uow:&IdentityUnitOfWork,
        target:&ControlTarget,chat_id:i64,telegram_user_id:u64,now:DateTime<Utc>,
    )->Result<LiveControlProbe,ResourceError> {
        current_target(state,authority,actor,uow,target,now)?;
        if actor.tenant_id() != Some(target.project_id.as_str())
            || actor.purpose() != crate::identity::session::SessionPurpose::Standard
            || chat_id >= 0
        {
            return Err(ResourceError::Denied);
        }
        Ok(LiveControlProbe {
            target: target.clone(),
            subject: actor.subject_id().into(),
            audience: actor.audience().into(),
            telegram_user_id,
            chat_id,
            observed_at: now,
        })
    }

    /// Run ONLY after the preparing UOW has closed. The credential must come
    /// from this target's BYOB custody, never platform_bot_token/1. getMe pins
    /// the credential to the bot; a separate human membership check proves
    /// control independently of knowing that credential.
    pub(crate) fn observe(
        &self,
        probe: LiveControlProbe,
        byob_token: &str,
    ) -> Result<SignedControlObservation, ResourceError> {
        use ed25519_dalek::Signer;
        let observation = crate::core_ops::telegram_live_adapter::probe_byob_resource_control(
            &self.client,
            byob_token,
            probe.chat_id,
            &probe.observed_at.to_rfc3339(),
        )
        .map_err(|_| ResourceError::Denied)?;
        if observation.bot_id.to_string() != probe.target.bot_id
            || observation.chat_id != probe.chat_id
            || !observation.rights.is_administrator
        {
            return Err(ResourceError::Denied);
        }
        let member = self
            .client
            .get_chat_member(byob_token, probe.chat_id, probe.telegram_user_id)
            .map_err(|_| ResourceError::Denied)?;
        let member = member.get("result").unwrap_or(&member);
        if member
            .get("user")
            .and_then(|user| user.get("id"))
            .and_then(serde_json::Value::as_u64)
            != Some(probe.telegram_user_id)
            || !matches!(
                member.get("status").and_then(serde_json::Value::as_str),
                Some("administrator" | "creator")
            )
        {
            return Err(ResourceError::Denied);
        }
        // The shared rights adapter discards the optional Telegram fields.
        // Read both outside SQL with the same scoped credential. A failed
        // refresh yields no guard evidence, never reuse the previous match.
        let guard = if observation.chat_type == "supergroup" && observation.rights.can_invite_users {
            self.client.get_me(byob_token).ok().and_then(|me| {
                let chat = self.client.get_chat(byob_token, probe.chat_id).ok()?;
                GuardObservation::from_results(&me, &chat, observation.bot_id, probe.chat_id)
            })
        } else {
            None
        };
        let claims = ControlClaims {
            guard,
            chat_type: Some(observation.chat_type),
            target: probe.target,
            actor_subject: probe.subject,
            actor_audience: probe.audience,
            provider_actor_id: probe.telegram_user_id.to_string(),
            provider_chat_id: observation.chat_id.to_string(),
            rights: observation.rights.to_byob_rights(),
            observed_at: probe.observed_at.timestamp(),
            expires_at: probe
                .observed_at
                .timestamp()
                .checked_add(300)
                .ok_or(ResourceError::InvalidInput)?,
        };
        let payload = serde_json::to_vec(&claims).map_err(|_| ResourceError::InvalidInput)?;
        let signature = self.signing.sign(&payload).to_bytes();
        Ok(SignedControlObservation { payload, signature })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ResourceRecord {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) guard: Option<GuardObservation>,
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
    pub(crate) evidence: BTreeMap<String, ControlEvidence>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ControlEvidence {
    pub(crate) id: String,
    pub(crate) version: u64,
    payload: Vec<u8>,
    signature: Vec<u8>,
}

use super::model::{BindingStatus, ByobState};
use crate::authority::{
    model::{Action, AuthorityState, Scope},
    policy,
};

fn map_error(_: impl std::fmt::Debug) -> ResourceError {
    ResourceError::Denied
}

/// BindingManage is the existing authority action extension owned by S4, not a
/// role shortcut. Validate server CURRENT binding before signing or using a fact.
pub(crate) fn current_target(
    state: &ByobState,
    authority: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    target: &ControlTarget,
    now: DateTime<Utc>,
) -> Result<(), ResourceError> {
    policy::authorize(
        authority,
        actor,
        uow,
        Action::BindingManage,
        &Scope::Project {
            project_id: target.project_id.clone(),
        },
        now,
    )
    .map_err(map_error)?;
    let binding = state
        .bindings
        .get(&target.binding_id)
        .ok_or(ResourceError::Denied)?;
    if !matches!(
        binding.status,
        BindingStatus::Staged | BindingStatus::Active
    ) || binding.project_id != target.project_id
        || binding.bot_id != target.bot_id
        || binding.version != target.binding_version
        || binding.epoch != target.binding_epoch
        || binding.audience != actor.audience()
        || authority
            .projects
            .get(&target.project_id)
            .is_none_or(|project| project.ownership_epoch != binding.ownership_epoch)
    {
        return Err(ResourceError::Denied);
    }
    let actual_version = state
        .resources
        .records
        .get(&target.resource_id)
        .map_or(0, |record| record.version);
    if target.resource_version != actual_version {
        return Err(ResourceError::Conflict);
    }
    for id in [
        &target.project_id,
        &target.binding_id,
        &target.bot_id,
        &target.resource_id,
    ] {
        crate::authority::model::validate_id(id).map_err(|_| ResourceError::InvalidInput)?;
    }
    Ok(())
}

/// S4 calls with the fixed independent provider key and current binding/authority.
/// Saving this fact gives no grant and does not activate a binding or resource.
pub(crate) fn record_control(
    state: &mut ByobState,
    authority: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    target: &ControlTarget,
    key: &VerifyingKey,
    observation: SignedControlObservation,
    now: DateTime<Utc>,
) -> Result<String, ResourceError> {
    current_target(state, authority, actor, uow, target, now)?;
    let payload = observation.payload.clone();
    let signature = observation.signature.to_vec();
    verify_control(key, observation, actor, uow, target, now)?;
    let id = fresh_id()?;
    let next = state
        .version
        .checked_add(1)
        .ok_or(ResourceError::Conflict)?;
    if state.resources.evidence.contains_key(&id) {
        return Err(ResourceError::Conflict);
    }
    state.resources.evidence.insert(
        id.clone(),
        ControlEvidence {
            id: id.clone(),
            version: 1,
            payload,
            signature,
        },
    );
    state.version = next;
    Ok(id)
}

/// S2 activation uses this selector, its expected version and exact target. All
/// arguments other than actor/UOW are DATA; the stored signature is reverified.
pub(crate) fn load_control(
    state: &ByobState,
    authority: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    evidence_id: &str,
    expected_version: u64,
    target: &ControlTarget,
    key: &VerifyingKey,
    now: DateTime<Utc>,
) -> Result<VerifiedResourceControl, ResourceError> {
    current_target(state, authority, actor, uow, target, now)?;
    let evidence = state
        .resources
        .evidence
        .get(evidence_id)
        .ok_or(ResourceError::Denied)?;
    if expected_version == 0 || expected_version != evidence.version {
        return Err(ResourceError::Conflict);
    }
    let signature: [u8; 64] = evidence
        .signature
        .as_slice()
        .try_into()
        .map_err(|_| ResourceError::Denied)?;
    verify_control(
        key,
        SignedControlObservation {
            payload: evidence.payload.clone(),
            signature,
        },
        actor,
        uow,
        target,
        now,
    )
}

/// S4 must consume required fresh exact-intent MFA/approval with THIS mutation
/// and persist ResourceState + audit/receipt in its existing UOW. No SQL here.
pub(crate) fn register_resource(
    state: &mut ByobState,
    authority: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    verified: VerifiedResourceControl,
    now: DateTime<Utc>,
) -> Result<ResourceView, ResourceError> {
    let target = &verified.claims.target;
    current_target(state, authority, actor, uow, target, now)?;
    verified.ensure_for(actor, uow, target, now)?;
    if state.bindings[&target.binding_id].status != BindingStatus::Active
        || target.resource_version != 0
        || state.resources.records.contains_key(&target.resource_id)
        || state
            .resources
            .records
            .values()
            .any(|resource| resource.provider_chat_id == verified.claims.provider_chat_id)
    {
        return Err(ResourceError::Conflict);
    }
    let record = ResourceRecord {
        guard: verified.claims.guard,
        target: target.clone(),
        version: 1,
        provider_chat_id: verified.claims.provider_chat_id,
        provider_actor_id: verified.claims.provider_actor_id,
        controller_subject_id: verified.claims.actor_subject,
        audience: verified.claims.actor_audience,
        rights: verified.claims.rights,
        observed_at: verified.claims.observed_at,
        control_expires_at: verified.claims.expires_at,
    };
    let next = state
        .version
        .checked_add(1)
        .ok_or(ResourceError::Conflict)?;
    let result = view(state, &record, now);
    state
        .resources
        .records
        .insert(record.target.resource_id.clone(), record);
    state.version = next;
    Ok(result)
}

/// Safe read DTO omits private actor-provider association and signed evidence.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ResourceView {
    pub(crate) id: String,
    pub(crate) project_id: String,
    pub(crate) binding_id: String,
    pub(crate) bot_id: String,
    pub(crate) version: u64,
    pub(crate) provider_chat_id: String,
    pub(crate) rights: BotRights,
    pub(crate) observed_at: i64,
    pub(crate) control_current: bool,
}
fn view(state: &ByobState, record: &ResourceRecord, now: DateTime<Utc>) -> ResourceView {
    ResourceView {
        id: record.target.resource_id.clone(),
        project_id: record.target.project_id.clone(),
        binding_id: record.target.binding_id.clone(),
        bot_id: record.target.bot_id.clone(),
        version: record.version,
        provider_chat_id: record.provider_chat_id.clone(),
        rights: record.rights.clone(),
        observed_at: record.observed_at,
        control_current: now.timestamp() >= record.observed_at
            && now.timestamp() < record.control_expires_at
            && state
                .bindings
                .get(&record.target.binding_id)
                .is_some_and(|binding| {
                    binding.status == BindingStatus::Active
                        && binding.project_id == record.target.project_id
                        && binding.bot_id == record.target.bot_id
                        && binding.version == record.target.binding_version
                        && binding.epoch == record.target.binding_epoch
                        && binding.audience == record.audience
                }),
    }
}
pub(crate) fn list_resources(
    state: &ByobState,
    authority: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    project_id: &str,
    now: DateTime<Utc>,
) -> Result<Vec<ResourceView>, ResourceError> {
    policy::authorize(
        authority,
        actor,
        uow,
        Action::BindingManage,
        &Scope::Project {
            project_id: project_id.into(),
        },
        now,
    )
    .map_err(map_error)?;
    Ok(state
        .resources
        .records
        .values()
        .filter(|record| record.target.project_id == project_id)
        .map(|record| view(state, record, now))
        .collect())
}
pub(crate) fn read_resource(
    state: &ByobState,
    authority: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    resource_id: &str,
    now: DateTime<Utc>,
) -> Result<ResourceView, ResourceError> {
    let record = state
        .resources
        .records
        .get(resource_id)
        .ok_or(ResourceError::Denied)?;
    policy::authorize(
        authority,
        actor,
        uow,
        Action::BindingManage,
        &Scope::Project {
            project_id: record.target.project_id.clone(),
        },
        now,
    )
    .map_err(map_error)?;
    Ok(view(state, record, now))
}
fn fresh_id() -> Result<String, ResourceError> {
    let mut bytes = [0u8; 16];
    getrandom::getrandom(&mut bytes).map_err(|_| ResourceError::InvalidInput)?;
    Ok(format!(
        "control-{}",
        bytes
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>()
    ))
}

/// Explicit isolated simulation of independent provider actor binding and chat
/// administrator observations. Neither bot token nor getMe reaches this adapter.
#[cfg(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
pub(crate) mod synthetic {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    #[derive(Clone)]
    pub(crate) struct SyntheticResource {
        pub(crate) resource_id: String,
        pub(crate) provider_chat_id: String,
        pub(crate) bot_id: String,
        pub(crate) controller_provider_actor_id: String,
        pub(crate) rights: BotRights,
    }
    /// Server-configured roster for the isolated fixture, never request JSON.
    /// InternalIdentity -> independently verified synthetic provider actor ID.
    pub(crate) struct SyntheticResourceProvider {
        signing: SigningKey,
        actors: BTreeMap<String, String>,
        resources: BTreeMap<String, SyntheticResource>,
    }
    impl SyntheticResourceProvider {
        pub(crate) fn new(
            actors: BTreeMap<String, String>,
            resources: Vec<SyntheticResource>,
        ) -> Result<Self, ResourceError> {
            let mut seed = [0u8; 32];
            getrandom::getrandom(&mut seed).map_err(|_| ResourceError::InvalidInput)?;
            let mut mapped = BTreeMap::new();
            for resource in resources {
                if mapped
                    .insert(resource.resource_id.clone(), resource)
                    .is_some()
                {
                    return Err(ResourceError::InvalidInput);
                }
            }
            Ok(Self {
                signing: SigningKey::from_bytes(&seed),
                actors,
                resources: mapped,
            })
        }
        pub(crate) fn verifying_key(&self) -> VerifyingKey {
            self.signing.verifying_key()
        }
        pub(crate) fn observe(
            &self,
            actor: &VerifiedActor,
            uow: &IdentityUnitOfWork,
            target: &ControlTarget,
            now: DateTime<Utc>,
        ) -> Result<SignedControlObservation, ResourceError> {
            if !actor.matches_uow(uow)
                || actor.ensure_current(now).is_err()
                || actor.tenant_id() != Some(target.project_id.as_str())
                || actor.purpose() != crate::identity::session::SessionPurpose::Standard
            {
                return Err(ResourceError::Denied);
            }
            self.observe_identity(
                actor.subject_id(),
                actor.audience(),
                target,
                now.timestamp(),
            )
        }
        fn observe_identity(
            &self,
            subject: &str,
            audience: &str,
            target: &ControlTarget,
            now: i64,
        ) -> Result<SignedControlObservation, ResourceError> {
            let provider_actor = self.actors.get(subject).ok_or(ResourceError::Denied)?;
            let resource = self
                .resources
                .get(&target.resource_id)
                .ok_or(ResourceError::Denied)?;
            if provider_actor.is_empty()
                || provider_actor != &resource.controller_provider_actor_id
                || resource.bot_id != target.bot_id
                || !resource.rights.is_administrator
            {
                return Err(ResourceError::Denied);
            }
            let claims = ControlClaims {
                guard: None,
                chat_type: None,
                target: target.clone(),
                actor_subject: subject.into(),
                actor_audience: audience.into(),
                provider_actor_id: provider_actor.clone(),
                provider_chat_id: resource.provider_chat_id.clone(),
                rights: resource.rights.clone(),
                observed_at: now,
                expires_at: now.checked_add(300).ok_or(ResourceError::InvalidInput)?,
            };
            let payload = serde_json::to_vec(&claims).map_err(|_| ResourceError::InvalidInput)?;
            let signature = self.signing.sign(&payload).to_bytes();
            Ok(SignedControlObservation { payload, signature })
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        #[test]
        fn independent_provider_denies_noncontroller_and_signs_exact_coordinates() {
            let provider = SyntheticResourceProvider::new(
                [
                    ("owner".into(), "provider-owner".into()),
                    ("outsider".into(), "provider-outsider".into()),
                ]
                .into_iter()
                .collect(),
                vec![SyntheticResource {
                    resource_id: "r".into(),
                    provider_chat_id: "-1001".into(),
                    bot_id: "bot".into(),
                    controller_provider_actor_id: "provider-owner".into(),
                    rights: BotRights {
                        is_administrator: true,
                        can_invite_users: true,
                        can_restrict_members: true,
                        can_delete_messages: true,
                        can_post_messages: false,
                    },
                }],
            )
            .unwrap();
            let target = ControlTarget {
                project_id: "p".into(),
                binding_id: "b".into(),
                binding_version: 1,
                binding_epoch: 1,
                bot_id: "bot".into(),
                resource_id: "r".into(),
                resource_version: 0,
            };
            // Domain adapter test only, not a substitute for genuine Session/UOW.
            assert!(
                provider
                    .observe_identity("outsider", "aud", &target, 100)
                    .is_err()
            );
            let observation = provider
                .observe_identity("owner", "aud", &target, 100)
                .unwrap();
            let key = provider.verifying_key();
            key.verify_strict(
                &observation.payload,
                &Signature::from_bytes(&observation.signature),
            )
            .unwrap();
            let claims: ControlClaims = serde_json::from_slice(&observation.payload).unwrap();
            assert_eq!(claims.target, target);
            assert_eq!(claims.provider_actor_id, "provider-owner");
            assert_eq!(claims.expires_at, 400);
            let mut tampered = observation.payload.clone();
            tampered[0] ^= 1;
            assert!(
                key.verify_strict(&tampered, &Signature::from_bytes(&observation.signature))
                    .is_err()
            );
        }
    }
}

/// Selector metadata only, not a verified fact. S4/S2 then call load_control with
/// the independently configured provider key and current actor/UOW/binding.
pub(crate) fn evidence_target(
    state: &ByobState,
    evidence_id: &str,
    expected_version: u64,
) -> Result<ControlTarget, ResourceError> {
    let evidence = state
        .resources
        .evidence
        .get(evidence_id)
        .ok_or(ResourceError::Denied)?;
    if expected_version == 0 || evidence.version != expected_version {
        return Err(ResourceError::Conflict);
    }
    let claims: ControlClaims =
        serde_json::from_slice(&evidence.payload).map_err(|_| ResourceError::InvalidInput)?;
    Ok(claims.target)
}

pub(crate) fn registration_intent_payload(
    state: &ByobState,
    target: &ControlTarget,
) -> Result<Vec<u8>, ResourceError> {
    serde_json::to_vec(&("resource.register", state.version, target))
        .map_err(|_| ResourceError::InvalidInput)
}
impl std::fmt::Display for ResourceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "RESOURCE:{self:?}")
    }
}
impl std::error::Error for ResourceError {}

#[cfg(test)]
pub(crate) mod live_tests {
    use super::*;
    use crate::core_ops::telegram_bot_api::{TelegramApiConfig, TelegramBotApiClient};
    use serde_json::{Value, json};
    use std::{
        io::{Read, Write},
        net::TcpListener,
        thread,
    };

    /// Loopback only. Domain adapter checks; no Session/UOW or live evidence.
    pub(crate) fn mock_api(
        replies: Vec<(&'static str, Value)>,
    ) -> (TelegramBotApiClient, thread::JoinHandle<Vec<Value>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base_url = format!("http://{}", listener.local_addr().unwrap());
        let worker = thread::spawn(move || {
            let mut requests = Vec::new();
            for (method, reply) in replies {
                let (mut stream, _) = listener.accept().unwrap();
                stream
                    .set_read_timeout(Some(std::time::Duration::from_secs(5)))
                    .unwrap();
                let mut header = Vec::new();
                while !header.ends_with(b"\r\n\r\n") {
                    let mut byte = [0];
                    stream.read_exact(&mut byte).unwrap();
                    header.push(byte[0]);
                    assert!(header.len() < 8192);
                }
                let header = String::from_utf8(header).unwrap();
                assert!(
                    header
                        .lines()
                        .next()
                        .unwrap()
                        .ends_with(&format!("/{method} HTTP/1.1"))
                );
                let length = header
                    .lines()
                    .find_map(|line| {
                        let (key, value) = line.split_once(':')?;
                        key.eq_ignore_ascii_case("content-length")
                            .then(|| value.trim().parse::<usize>().unwrap())
                    })
                    .unwrap();
                let mut body = vec![0; length];
                stream.read_exact(&mut body).unwrap();
                requests.push(serde_json::from_slice(&body).unwrap());
                let body = reply.to_string();
                write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body).unwrap();
            }
            requests
        });
        let client = TelegramBotApiClient::new(TelegramApiConfig {
            base_url,
            ca_cert_path: None,
            timeout_secs: 2,
        })
        .unwrap();
        (client, worker)
    }

    fn probe() -> LiveControlProbe {
        LiveControlProbe {
            target: ControlTarget {
                project_id: "p".into(),
                binding_id: "b".into(),
                binding_version: 1,
                binding_epoch: 1,
                bot_id: "900001".into(),
                resource_id: "r".into(),
                resource_version: 0,
            },
            subject: "subj-tg-42".into(),
            audience: "aud".into(),
            telegram_user_id: 42,
            chat_id: -1001,
            observed_at: DateTime::from_timestamp(1_800_000_000, 0).unwrap(),
        }
    }

    #[test]
    fn live_control_signs_observed_rights_and_independent_human_control() {
        for human_status in ["administrator", "member"] {
            let (client, server) = mock_api(vec![
                (
                    "getMe",
                    json!({"ok":true,"result":{"id":900001,"is_bot":true,"username":"mock_bot"}}),
                ),
                (
                    "getChat",
                    json!({"ok":true,"result":{"id":-1001,"type":"supergroup"}}),
                ),
                (
                    "getChatMember",
                    json!({"ok":true,"result":{"status":"administrator","can_restrict_members":true}}),
                ),
                (
                    "getChatMember",
                    json!({"ok":true,"result":{"status":human_status,"user":{"id":42}}}),
                ),
            ]);
            let provider = LiveResourceProvider::new(client).unwrap();
            let result = provider.observe(probe(), "isolated-mock-credential");
            let requests = server.join().unwrap();
            assert_eq!(requests[2]["user_id"], 900001);
            assert_eq!(requests[3]["user_id"], 42);
            if human_status == "member" {
                assert!(matches!(result, Err(ResourceError::Denied)));
                continue;
            }
            let observation = result.unwrap();
            provider
                .verifying_key()
                .verify_strict(
                    &observation.payload,
                    &Signature::from_bytes(&observation.signature),
                )
                .unwrap();
            let claims: ControlClaims = serde_json::from_slice(&observation.payload).unwrap();
            assert_eq!(claims.target, probe().target);
            assert_eq!(claims.chat_type.as_deref(), Some("supergroup"));
            assert_eq!(claims.provider_actor_id, "42");
            assert!(claims.rights.can_restrict_members);
            assert!(!claims.rights.can_invite_users);
            assert!(!claims.rights.can_delete_messages);
            assert_eq!(claims.expires_at - claims.observed_at, 300);
        }
    }
}

/// The same owner activation UOW may bind an already verified bot/chat fact to
/// the immediately next LOCAL binding version. No provider rights are invented;
/// epochs, bot/chat/resource/actor and observation expiry remain pinned.
pub(crate) fn after_live_activation(
    mut verified: VerifiedResourceControl,
    state: &ByobState,
    authority: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    now: DateTime<Utc>,
) -> Result<VerifiedResourceControl, ResourceError> {
    let old = verified.claims.target.clone();
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    if old.project_id.starts_with("ft-project-") {
        verified.resource_type(true)?;
    }
    verified.ensure_for(actor, uow, &old, now)?;
    let binding = state
        .bindings
        .get(&old.binding_id)
        .ok_or(ResourceError::Denied)?;
    if binding.status != BindingStatus::Active
        || binding.version
            != old
                .binding_version
                .checked_add(1)
                .ok_or(ResourceError::Conflict)?
        || binding.epoch != old.binding_epoch
        || binding.bot_id != old.bot_id
        || binding.project_id != old.project_id
    {
        return Err(ResourceError::Denied);
    }
    verified.claims.target.binding_version = binding.version;
    current_target(state, authority, actor, uow, &verified.claims.target, now)?;
    Ok(verified)
}

pub(crate) fn refresh_live_resource(
    state: &mut ByobState,
    authority: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    verified: VerifiedResourceControl,
    now: DateTime<Utc>,
) -> Result<ResourceView, ResourceError> {
    let target = verified.claims.target.clone();
    current_target(state, authority, actor, uow, &target, now)?;
    verified.ensure_for(actor, uow, &target, now)?;
    let old = state
        .resources
        .records
        .get(&target.resource_id)
        .ok_or(ResourceError::Denied)?;
    if state.bindings[&target.binding_id].status != BindingStatus::Active
        || old.target.binding_id != target.binding_id
        || old.provider_chat_id != verified.claims.provider_chat_id
    {
        return Err(ResourceError::Denied);
    }
    let version = old.version.checked_add(1).ok_or(ResourceError::Conflict)?;
    let next = state
        .version
        .checked_add(1)
        .ok_or(ResourceError::Conflict)?;
    let record = ResourceRecord {
        guard: verified.claims.guard,
        target: target.clone(),
        version,
        provider_chat_id: verified.claims.provider_chat_id,
        provider_actor_id: verified.claims.provider_actor_id,
        controller_subject_id: verified.claims.actor_subject,
        audience: verified.claims.actor_audience,
        rights: verified.claims.rights,
        observed_at: verified.claims.observed_at,
        control_expires_at: verified.claims.expires_at,
    };
    let result = view(state, &record, now);
    state.resources.records.insert(target.resource_id, record);
    state.version = next;
    Ok(result)
}

/// Reverify the original signed observation, then pin it to the committed
/// resource. load_control is a pre-write check and expects the old versions.
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) fn observed_group_type(
    state: &ByobState,
    record: &ResourceRecord,
    evidence_id: &str,
    provider: &LiveResourceProvider,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    now: DateTime<Utc>,
) -> Result<&'static str, ResourceError> {
    group_only(observed_resource_type(state, record, evidence_id, provider, actor, uow, now)?)
}

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
fn group_only(kind: &'static str) -> Result<&'static str, ResourceError> {
    match kind {
        "group" | "supergroup" => Ok(kind),
        _ => Err(ResourceError::Denied),
    }
}

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) fn observed_resource_type(
    state: &ByobState,
    record: &ResourceRecord,
    evidence_id: &str,
    provider: &LiveResourceProvider,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    now: DateTime<Utc>,
) -> Result<&'static str, ResourceError> {
    let evidence = state.resources.evidence.get(evidence_id)
        .filter(|e| e.id == evidence_id && e.version == 1)
        .ok_or(ResourceError::Denied)?;
    let target = evidence_target(state, evidence_id, 1)?;
    let verified = verify_control(
        &provider.verifying_key(),
        SignedControlObservation {
            payload: evidence.payload.clone(),
            signature: evidence.signature.as_slice().try_into().map_err(|_| ResourceError::Denied)?,
        },
        actor, uow, &target, now,
    )?;
    let binding = state.bindings.get(&target.binding_id).ok_or(ResourceError::Denied)?;
    let primary = binding.primary_resource_id == target.resource_id;
    if binding.status != BindingStatus::Active || binding.project_id != target.project_id
        || binding.bot_id != target.bot_id || binding.version != record.target.binding_version
        || binding.epoch != target.binding_epoch
        || (primary && record.version == 1 && binding.control_evidence_id.as_deref() != Some(evidence_id))
        || (!primary && binding.control_evidence_id.as_deref().is_none_or(|id| id == evidence_id))
    {
        return Err(ResourceError::Denied);
    }
    committed_resource_type(record, &verified.claims, primary)
}

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
fn committed_resource_type(record: &ResourceRecord, claims: &ControlClaims, primary: bool) -> Result<&'static str, ResourceError> {
    let mut expected = claims.target.clone();
    // Only primary activation advances the binding. Secondary registration
    // and all refreshes use the existing active binding version.
    if primary && expected.resource_version == 0 {
        expected.binding_version = expected.binding_version.checked_add(1).ok_or(ResourceError::Denied)?;
    }
    if expected != record.target || expected.resource_version.checked_add(1) != Some(record.version)
        || claims.provider_chat_id != record.provider_chat_id
        || claims.provider_actor_id != record.provider_actor_id
        || claims.actor_subject != record.controller_subject_id
        || claims.actor_audience != record.audience
        || claims.guard != record.guard
        || claims.rights != record.rights || claims.observed_at != record.observed_at
        || claims.expires_at != record.control_expires_at
    {
        return Err(ResourceError::Denied);
    }
    signed_resource_type(claims, primary)
}

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
fn signed_resource_type(claims: &ControlClaims, primary: bool) -> Result<&'static str, ResourceError> {
    match claims.chat_type.as_deref() {
        Some("channel") if !primary => Ok("channel"),
        Some("group") => Ok("group"),
        Some("supergroup") => Ok("supergroup"),
        _ => Err(ResourceError::Denied),
    }
}

#[cfg(all(test, feature = "ft-provisioning", target_os = "linux"))]
pub(crate) fn check_entry_evidence_fixture(record: &ResourceRecord) {
    let mut claims = ControlClaims {
        guard: record.guard,
        target: record.target.clone(),
        actor_subject: record.controller_subject_id.clone(),
        actor_audience: record.audience.clone(),
        provider_actor_id: record.provider_actor_id.clone(),
        provider_chat_id: record.provider_chat_id.clone(),
        rights: record.rights.clone(),
        observed_at: record.observed_at,
        expires_at: record.control_expires_at,
        chat_type: None,
    };
    claims.target.binding_version -= 1;
    let old = serde_json::to_value(&claims).unwrap();
    assert!(old.get("chat_type").is_none());
    let legacy: ControlClaims = serde_json::from_value(old).unwrap();
    assert!(committed_resource_type(record, &legacy, true).is_err());
    claims.chat_type = Some("channel".into());
    assert!(committed_resource_type(record, &claims, true).is_err());
    claims.chat_type = Some("group".into());
    assert_eq!(committed_resource_type(record, &claims, true).unwrap(), "group");
    claims.target.binding_version += 1;
    assert!(committed_resource_type(record, &claims, true).is_err());
    let mut refreshed = record.clone();
    refreshed.version += 1;
    refreshed.target.resource_version = 1;
    claims.target.resource_version = 1;
    claims.chat_type = Some("supergroup".into());
    assert_eq!(committed_resource_type(&refreshed, &claims, true).unwrap(), "supergroup");
    claims.rights.can_invite_users = !claims.rights.can_invite_users;
    assert!(committed_resource_type(&refreshed, &claims, true).is_err());
}

#[cfg(all(test, feature = "ft-provisioning", target_os = "linux"))]
#[test]
fn secondary_control_pins_active_version_and_own_resource() {
    let target = ControlTarget {
        project_id: "p".into(), binding_id: "b".into(), binding_version: 3,
        binding_epoch: 1, bot_id: "bot".into(), resource_id: "second".into(), resource_version: 0,
    };
    let rights = BotRights {
        is_administrator: true, can_invite_users: false, can_delete_messages: false,
        can_restrict_members: false, can_post_messages: false,
    };
    let mut record = ResourceRecord {
        guard: None,
        target: target.clone(), version: 1, provider_chat_id: "-22".into(),
        provider_actor_id: "42".into(), controller_subject_id: "owner".into(),
        audience: "a".into(), rights: rights.clone(), observed_at: 10, control_expires_at: 100,
    };
    let mut claims = ControlClaims {
        guard: None,
        target, actor_subject: "owner".into(), actor_audience: "a".into(),
        provider_actor_id: "42".into(), provider_chat_id: "-22".into(), rights,
        observed_at: 10, expires_at: 100, chat_type: Some("supergroup".into()),
    };
    assert!(committed_resource_type(&record, &claims, false).is_ok());
    assert!(committed_resource_type(&record, &claims, true).is_err());
    claims.target.binding_version -= 1;
    assert!(committed_resource_type(&record, &claims, true).is_ok());
    assert!(committed_resource_type(&record, &claims, false).is_err());
    claims.target = record.target.clone();
    claims.target.resource_id = "primary".into();
    assert!(committed_resource_type(&record, &claims, false).is_err());
    record.version = 2;
    record.target.resource_version = 1;
    claims.target = record.target.clone();
    assert!(committed_resource_type(&record, &claims, false).is_ok());
    assert_eq!(committed_resource_type(&record, &claims, false).unwrap(), "supergroup");
    claims.chat_type = Some("group".into());
    assert_eq!(committed_resource_type(&record, &claims, false).unwrap(), "group");
    claims.chat_type = Some("channel".into());
    let channel = committed_resource_type(&record, &claims, false).unwrap();
    assert_eq!(channel, "channel");
    assert!(group_only(channel).is_err());
    assert!(committed_resource_type(&record, &claims, true).is_err());
    claims.provider_chat_id = "-23".into();
    assert!(committed_resource_type(&record, &claims, false).is_err());
    claims.provider_chat_id = record.provider_chat_id.clone();
    for unsupported in [None, Some("private".into())] {
        claims.chat_type = unsupported;
        assert!(committed_resource_type(&record, &claims, false).is_err());
    }
}
