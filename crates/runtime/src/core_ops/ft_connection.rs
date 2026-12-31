//! FT operator device possession. The caller supplies a current scoped Telegram
//! actor and commits the locked aggregate in the same UOW as the mutation.
use crate::{
    identity::store::{DbUtc, IdentityUnitOfWork},
    mfa::{
        MfaState,
        shared::VerifiedActor,
        step_up::{ActorBinding, IntentBinding},
    },
};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json, value::RawValue};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

const ACCESS: &str = "FT.projects.access.v1";
const DENIED: &str = "FT_CONNECTION_DENIED";
const INVALID: &str = "FT_CONNECTION_INVALID";
const CONFLICT: &str = "FT_CONNECTION_CONFLICT";
type Check<T> = Result<T, &'static str>;
type Hash = [u8; 32];

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct State {
    // One permanent pin per project. An ownership change cannot enroll over it.
    pins: BTreeMap<String, Pin>,
    pending: BTreeMap<String, Pending>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Scope {
    owner: String,
    audience: String,
    project: String,
    ownership_epoch: u64,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Pin {
    scope: Scope,
    key: Hash,
}

#[derive(Clone, Serialize, Deserialize)]
struct Pending {
    pin: Pin,
    intent: Hash,
    issued: i64,
    expires: i64,
    phase: Phase,
}

#[derive(Clone, Serialize, Deserialize)]
enum Phase {
    Challenge { id: String, raw_digest: Hash },
    Proof { digest: Hash },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope<'a> {
    op: String,
    command_id: String,
    #[serde(borrow)]
    request: &'a RawValue,
    public_key: String,
    #[serde(default, deserialize_with = "present")]
    challenge_id: Option<String>,
    #[serde(default, deserialize_with = "present")]
    signature: Option<String>,
}

fn present<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    String::deserialize(d).map(Some)
}

fn decode<const N: usize>(s: &str) -> Check<[u8; N]> {
    if s.len() != 2 * N
        || !s
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(INVALID);
    }
    let mut bytes = [0; N];
    for (i, b) in bytes.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).map_err(|_| INVALID)?;
    }
    Ok(bytes)
}

fn random_id() -> Check<String> {
    let mut bytes = [0; 32];
    getrandom::getrandom(&mut bytes).map_err(|_| DENIED)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

fn hash(bytes: &[u8]) -> Hash {
    Sha256::digest(bytes).into()
}

fn current(
    state: &MfaState,
    actor: &VerifiedActor,
    intent: &IntentBinding,
    now: i64,
) -> Check<(Scope, Hash)> {
    let tenant = actor.tenant_id().ok_or(DENIED)?;
    if actor.not_after().timestamp() <= now
        || intent.actor != ActorBinding::from_actor(actor).map_err(|_| DENIED)?
    {
        return Err(DENIED);
    }
    super::ft_projects::verify_personal(state, actor.subject_id(), tenant, actor.audience(), now)
        .map_err(|_| DENIED)?;
    let p = state.authority.projects.get(tenant).ok_or(DENIED)?;
    if p.id != tenant || p.owner_subject_id != actor.subject_id() || p.ownership_epoch == 0 {
        return Err(DENIED);
    }
    let m = &state.management_ops;
    let target = &intent.target_id;
    let resource = match intent.action.as_str() {
        crate::mfa::factors::personal::BEGIN | crate::mfa::factors::personal::REVOKE => None,
        ACCESS if target == tenant => None,
        // The dedicated intent builder validates the community and draft.
        "CR-04.form.publish.v1" | "CR-01.initial_spaces.publish.v1"
        | "CR-12.capability.invite.v1" | "CR-12.capability.revoke.v1" => None,
        "CR-06.migration.plan.v1" | "CR-06.migration.start.v1" | "CR-06.migration.pause.v1"
        | "CR-06.migration.resume.v1" | "CR-06.migration.cancel.v1"
        | "CR-06.migration.finish.v1" => Some(target),
        "CR-01.resource.register.v1" if target == tenant => None,
        "CR-01.resource.update.v1" | "CR-09.rule.publish.v1"
        | "CR-09.rule.disable.v1" | "CR-09.rule.rollback.v1" => Some(target),
        "CR-01.custody.intake.v1" | "CR-01.resource.control.verify.v1" => Some(target),
        "CR-01.binding.stage.v1" => {
            let r = m.custody_receipts.get(target).ok_or(DENIED)?;
            if r.tenant_id != tenant || r.custody_receipt_id != *target {
                return Err(DENIED);
            }
            Some(&r.resource_id)
        }
        // Transfers require independent approval. A personal device cannot authorize either phase.
        "CR-01.binding.activate.v1" if m.pending_byob_transfers.contains(target) => return Err(DENIED),
        "CR-01.binding.activate.v1" | "CR-01.binding.rotate.v1" | "CR-01.binding.disconnect.v1" => {
            let b = m.bindings.get(target).ok_or(DENIED)?;
            if b.project_id != tenant || b.binding_id != *target {
                return Err(DENIED);
            }
            Some(&b.primary_resource_id)
        }
        _ => return Err(DENIED),
    };
    if let Some(id) = resource {
        let r = m.resources.get(id).ok_or(DENIED)?;
        if r.resource_id != *id || r.tenant_id != tenant ||
            !super::management_ops::ft_resource_proof_target(r, intent.action.as_str()) {
            return Err(DENIED);
        }
    }
    let scope = Scope {
        owner: actor.subject_id().into(),
        audience: actor.audience().into(),
        project: tenant.into(),
        ownership_epoch: p.ownership_epoch,
    };
    // A device challenge for a live permissions refresh must not cross
    // rotation, activation or disconnect, including the primary group.
    let live_check = intent.action == "CR-01.resource.control.verify.v1"
        && m.resources.get(target).is_some_and(|r| r.role == "SECONDARY" || r.state == "ACTIVE");
    let digest = if intent.action == "CR-01.resource.register.v1" || live_check {
        let binding = state.byob.bindings.values().find(|b| b.project_id == tenant
            && b.status == crate::byob::model::BindingStatus::Active);
        if binding.is_some_and(|b| b.audience != actor.audience()) {
            return Err(DENIED);
        }
        let pin = binding.map(|b| (&b.id, &b.primary_resource_id, b.version, b.epoch, b.credential_epoch));
        hash(&serde_json::to_vec(&(intent, pin)).map_err(|_| DENIED)?)
    } else {
        hash(&serde_json::to_vec(intent).map_err(|_| DENIED)?)
    };
    Ok((scope, digest))
}

impl State {
    pub(crate) fn is_empty(&self) -> bool {
        self.pins.is_empty() && self.pending.is_empty()
    }

    fn require_pin(&self, pin: &Pin) -> Check<()> {
        (self.pins.get(&pin.scope.project) == Some(pin)).then_some(()).ok_or(DENIED)
    }

    fn confirm(
        &mut self,
        session: &str,
        pin: Pin,
        intent: Hash,
        raw_digest: Hash,
        now: i64,
        deadline: i64,
    ) -> Check<Value> {
        let saved = self.pins.get(&pin.scope.project);
        if saved.is_some_and(|s| s != &pin) {
            return Err(DENIED);
        }
        let enrolling = saved.is_none();
        let expires = now.checked_add(120).ok_or(DENIED)?.min(deadline);
        if expires <= now {
            return Err(DENIED);
        }
        let id = random_id()?;
        self.pending.retain(|_, p| p.expires > now);
        self.pending.insert(
            session.into(),
            Pending {
                pin,
                intent,
                issued: now,
                expires,
                phase: Phase::Challenge {
                    id: id.clone(),
                    raw_digest,
                },
            },
        );
        Ok(json!({"challenge_id":id,"expires_at":expires,"enrolling":enrolling}))
    }

    fn prove(
        &mut self,
        session: &str,
        pin: Pin,
        intent: Hash,
        raw: Hash,
        now: i64,
        id: &str,
        signature: &str,
    ) -> Check<Value> {
        let sig = Signature::from_bytes(&decode(signature)?);
        let p = self.pending.get_mut(session).ok_or(CONFLICT)?;
        if p.issued > now
            || now >= p.expires
            || p.pin != pin
            || p.intent != intent
            || !matches!(&p.phase,Phase::Challenge{id:expected,raw_digest} if expected==id && *raw_digest==raw)
        {
            return Err(CONFLICT);
        }
        let key = VerifyingKey::from_bytes(&pin.key).map_err(|_| DENIED)?;
        key.verify_strict(format!("GENEZIS-FT-CONNECTION-V1\n{id}").as_bytes(), &sig)
            .map_err(|_| DENIED)?;
        // Recheck under the state lock: another session may have enrolled first.
        if self.pins.get(&pin.scope.project).is_some_and(|s| s != &pin) {
            return Err(DENIED);
        }
        let proof = format!("ftc-{}", random_id()?);
        self.pins.entry(pin.scope.project.clone()).or_insert(pin);
        p.phase = Phase::Proof {
            digest: hash(proof.as_bytes()),
        };
        Ok(json!({"proof_id":proof,"expires_at":p.expires}))
    }

    fn take(
        &mut self,
        session: &str,
        scope: &Scope,
        intent: Hash,
        proof: &str,
        now: i64,
    ) -> Check<()> {
        let p = self.pending.get(session).ok_or(CONFLICT)?;
        if !proof.starts_with("ftc-")
            || p.issued > now
            || now >= p.expires
            || p.intent != intent
            || &p.pin.scope != scope
            || self.pins.get(&scope.project) != Some(&p.pin)
            || !matches!(&p.phase,Phase::Proof{digest} if *digest==hash(proof.as_bytes()))
        {
            return Err(DENIED);
        }
        self.pending.remove(session);
        Ok(())
    }
}

pub(crate) fn execute(
    state: &mut MfaState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
    body: &[u8],
) -> Check<Value> {
    let env: Envelope<'_> = serde_json::from_slice(body).map_err(|_| INVALID)?;
    state.platform_settings.defaults.check_module(&env.command_id)?;
    let key = decode(&env.public_key)?;
    if VerifyingKey::from_bytes(&key)
        .map_err(|_| INVALID)?
        .is_weak()
    {
        return Err(INVALID);
    }
    let raw = env.request.get();
    let mut request: Value = if env.command_id == ACCESS {
        if !raw.trim_start().starts_with('{') { return Err(INVALID); }
        // Parse before Value so duplicate fields cannot be collapsed.
        let body: AccessRequest = serde_json::from_str(raw).map_err(|_| INVALID)?;
        serde_json::to_value(body).map_err(|_| INVALID)?
    } else {
        serde_json::from_str(raw).map_err(|_| INVALID)?
    };
    if request.get("security_references").is_some()
        || (env.command_id == "CR-01.resource.register.v1"
            && request
                .pointer("/input/resource_type")
                .is_some_and(|v| v != "GROUP"))
    {
        return Err(INVALID);
    }
    use crate::mfa::factors::personal;
    let factor = matches!(env.command_id.as_str(), personal::BEGIN | personal::REVOKE);
    let result = if env.command_id == ACCESS {
        Ok(access_intent(state, actor, uow, clock, &request)?)
    } else if factor {
        personal::intent(state, actor, uow, clock, &env.command_id, &request)
    } else if env.command_id.starts_with("CR-06.migration.") {
        Ok(migration_intent(state, actor, uow, clock, &env.command_id, &request)?)
    } else if env.command_id == "CR-12.capability.invite.v1" {
        super::management_ops::ft_invite_intent(state, actor, uow, clock, &request)
    } else if env.command_id == "CR-12.capability.revoke.v1" {
        super::management_ops::ft_revoke_intent(state, actor, uow, clock, &request)
    } else if env.command_id == "CR-01.resource.update.v1"
        && super::entry::policy::personal::selects(state, &request)
    {
        super::entry::policy::personal::intent(state, actor, uow, clock, &request)
    } else if env.command_id == "CR-04.form.publish.v1" {
        super::management_ops::ft_publication_intent(state, actor, uow, clock, &request)
    } else if env.command_id == "CR-01.initial_spaces.publish.v1" {
        super::spaces::policy::ft_publication_intent(state, actor, uow, clock, &request)
    } else if matches!(env.command_id.as_str(),
        "CR-09.rule.publish.v1" | "CR-09.rule.disable.v1" | "CR-09.rule.rollback.v1")
    {
        super::rule_editor::lifecycle::ft_rule_intent(state, actor, uow, clock, &env.command_id, &request)
    } else {
        super::management_ops::native_management_intent(
            state,
            actor,
            uow,
            clock,
            &env.command_id,
            &request,
        )
    };
    if let Some(Value::String(token)) = request.pointer_mut("/input/token") {
        super::management_ops::zeroize_string(token);
    }
    let (intent, tenant) = result.map_err(|_| DENIED)?;
    let now = clock.value().timestamp();
    let (scope, digest) = current(state, actor, &intent, now)?;
    if scope.project != tenant || intent.action != env.command_id {
        return Err(DENIED);
    }
    let pin = Pin { scope, key };
    let connection = &mut state.ft_projects.connection;
    if factor || env.command_id == ACCESS {
        connection.require_pin(&pin)?;
    }
    let session = actor.session_id();
    let raw_digest = hash(raw.as_bytes());
    match (env.op.as_str(), env.challenge_id, env.signature) {
        ("confirm", None, None) => connection.confirm(
            session,
            pin,
            digest,
            raw_digest,
            now,
            actor.not_after().timestamp(),
        ),
        ("prove", Some(id), Some(sig)) => {
            connection.prove(session, pin, digest, raw_digest, now, &id, &sig)
        }
        _ => Err(INVALID),
    }
}

// A selector is not a proof. Reconstruct the binding under the caller's
// aggregate lock, then consume the device proof only after replay and CAS.
pub(crate) struct Publication {
    scope: Scope,
    session: String,
    intent: Hash,
    request: Hash,
    now: i64,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct AccessRequest {
    project_id: String,
    expected_version: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    purpose: Option<SupportPurpose>,
    #[serde(default, deserialize_with = "present_field", skip_serializing_if = "Option::is_none")]
    join_id: Option<String>,
    #[serde(default, deserialize_with = "present_field", skip_serializing_if = "Option::is_none")]
    enable: Option<bool>,
}

// Missing fields are optional for legacy requests, explicit nulls are invalid.
fn present_field<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

#[derive(Deserialize, Serialize)]
pub(crate) enum SupportPurpose {
    #[serde(rename = "SUPPORT_QUEUE")]
    Queue,
    #[serde(rename = "MEMBER_CATALOG")]
    MemberCatalog,
    #[serde(rename = "COMMUNITY_SAFETY")]
    CommunitySafety,
}

fn access_binding(
    actor: ActorBinding, tenant: &str, version: u64, request: &Value,
) -> Check<IntentBinding> {
    if !request.is_object() { return Err(INVALID); }
    let body: AccessRequest = serde_json::from_value(request.clone()).map_err(|_| INVALID)?;
    match (&body.purpose, body.join_id.as_deref(), body.enable) {
        (Some(SupportPurpose::MemberCatalog), Some(id), Some(_))
            if super::access_queue::model::is_valid_opaque_id(id) => {}
        (None | Some(SupportPurpose::Queue | SupportPurpose::CommunitySafety), None, None) => {}
        _ => return Err(INVALID),
    }
    if body.project_id != tenant || version == 0 || body.expected_version != version {
        return Err(DENIED);
    }
    let payload = serde_json::to_vec(&body).map_err(|_| INVALID)?;
    IntentBinding::new(actor, ACCESS, tenant, version.to_string().parse().map_err(|_| INVALID)?, &payload)
        .map_err(|_| DENIED)
}

// Re-evaluate the existing grant and project version at confirm, prove and bind.
fn access_intent(
    state: &MfaState, actor: &VerifiedActor, uow: &IdentityUnitOfWork, clock: &DbUtc,
    request: &Value,
) -> Check<(IntentBinding, String)> {
    use crate::authority::{model::{Action, Scope as GrantScope}, policy};
    use crate::identity::session::{SessionPurpose, SessionScopeKind};
    let tenant = actor.tenant_id().ok_or(DENIED)?;
    if std::env::var("GENEZIS_FT_PROFILE").as_deref() != Ok("operator-v1")
        || !actor.matches_uow(uow) || !uow.matches_binding(clock.binding())
        || actor.purpose() != SessionPurpose::Standard || actor.scope_kind() != SessionScopeKind::Tenant
        || actor.bootstrap_nomination_id().is_some()
        || !super::ft_projects::is_personal_project(state, tenant)
    {
        return Err(DENIED);
    }
    actor.ensure_current(clock.value()).map_err(|_| DENIED)?;
    let project = state.authority.projects.get(tenant).ok_or(DENIED)?;
    if request["purpose"] == "MEMBER_CATALOG" {
        use super::access_queue::model::{AccessRequestKind, AccessRequestState};
        let id = request["join_id"].as_str().ok_or(INVALID)?;
        let enable = request["enable"].as_bool().ok_or(INVALID)?;
        let join = state.access_queue.requests.get(id).ok_or(DENIED)?;
        if join.id != id || join.tenant_id != tenant || join.kind != AccessRequestKind::Join
            || join.subject_id.is_empty() || join.subject_id == actor.subject_id()
            || (enable && join.state != AccessRequestState::Approved)
        {
            return Err(DENIED);
        }
    } else if request["purpose"] == "COMMUNITY_SAFETY" {
        if super::ft_projects::safety_version(state, tenant, actor.subject_id(), clock.value().timestamp()) != Some(project.version) {
            return Err(DENIED);
        }
    } else if request.get("purpose").is_some() {
        if request["purpose"] != "SUPPORT_QUEUE"
            || !super::ft_projects::support_project_selected(tenant)
        {
            return Err(DENIED);
        }
        policy::authorize(&state.authority, actor, uow, Action::TicketRead,
            &GrantScope::Project { project_id: tenant.into() }, clock.value()).map_err(|_| DENIED)?;
    }
    let pin = state.ft_projects.connection.pins.get(tenant).ok_or(DENIED)?;
    if pin.scope.project != tenant || pin.scope.owner != actor.subject_id()
        || pin.scope.ownership_epoch != project.ownership_epoch || pin.scope.audience != actor.audience()
    {
        return Err(DENIED);
    }
    // current() also verifies the active personal owner and the exact actor binding.
    policy::authorize(&state.authority, actor, uow, Action::AccessManage,
        &GrantScope::Project { project_id: tenant.into() }, clock.value()).map_err(|_| DENIED)?;
    let intent = access_binding(ActorBinding::from_actor(actor).map_err(|_| DENIED)?,
        tenant, project.version, request)?;
    Ok((intent, tenant.into()))
}

impl Publication {
    pub(crate) fn bind_access(
        state: &MfaState, actor: &VerifiedActor, uow: &IdentityUnitOfWork, clock: &DbUtc,
        request: &Value,
    ) -> Check<Self> {
        state.platform_settings.defaults.check_module(ACCESS)?;
        let mut payload = request.clone();
        let refs = payload.as_object_mut().and_then(|m| m.remove("security_references")).ok_or(INVALID)?;
        let proof = refs["proof_id"].as_str().ok_or(INVALID)?;
        if refs != json!({"proof_id": proof}) { return Err(INVALID); }
        decode::<32>(proof.strip_prefix("ftc-").ok_or(INVALID)?)?;
        let (intent, _) = access_intent(state, actor, uow, clock, &payload)?;
        Self::from_intent(state, actor, clock, request, &intent)
    }
    pub(crate) fn bind_spaces(
        state: &MfaState, actor: &VerifiedActor, uow: &IdentityUnitOfWork, clock: &DbUtc,
        request: &Value,
    ) -> Check<Self> {
        let (intent, _) = super::spaces::policy::ft_publication_intent(state, actor, uow, clock, request)
            .map_err(|_| DENIED)?;
        Self::from_intent(state, actor, clock, request, &intent)
    }

    pub(crate) fn bind(
        state: &MfaState,
        actor: &VerifiedActor,
        uow: &IdentityUnitOfWork,
        clock: &DbUtc,
        request: &Value,
    ) -> Check<Self> {
        let (intent, _) =
            super::management_ops::ft_publication_intent(state, actor, uow, clock, request)
                .map_err(|_| DENIED)?;
        Self::from_intent(state, actor, clock, request, &intent)
    }

    fn from_intent(
        state: &MfaState, actor: &VerifiedActor, clock: &DbUtc, request: &Value,
        intent: &IntentBinding,
    ) -> Check<Self> {
        let now = clock.value().timestamp();
        let (scope, intent) = current(state, actor, intent, now)?;
        Ok(Self {
            scope,
            session: actor.session_id().into(),
            intent,
            request: hash(&serde_json::to_vec(request).map_err(|_| INVALID)?),
            now,
        })
    }

    pub(crate) fn consume(
        self,
        connection: &mut State,
        subject: &str,
        tenant: &str,
        request: &Value,
    ) -> Check<()> {
        if self.scope.owner != subject
            || self.scope.project != tenant
            || self.request != hash(&serde_json::to_vec(request).map_err(|_| INVALID)?)
        {
            return Err(DENIED);
        }
        let proof = request["security_references"]["proof_id"]
            .as_str()
            .ok_or(DENIED)?;
        connection.take(&self.session, &self.scope, self.intent, proof, self.now)
    }
}

// Only the five personal onboarding operations can use the FT device.
// Recompute this under the aggregate lock on confirm, prove and dispatch.
fn migration_intent(
    state: &MfaState, actor: &VerifiedActor, uow: &IdentityUnitOfWork, clock: &DbUtc,
    command: &str, request: &Value,
) -> Check<(IntentBinding, String)> {
    use super::migration::{authz, model::MigrationCapability};
    let tenant = actor.tenant_id().ok_or(DENIED)?;
    let now = clock.value().timestamp();
    if std::env::var("GENEZIS_FT_PROFILE").as_deref() != Ok("operator-v1")
        || !actor.matches_uow(uow) || !uow.matches_binding(clock.binding())
        || actor.purpose() != crate::identity::session::SessionPurpose::Standard
        || actor.scope_kind() != crate::identity::session::SessionScopeKind::Tenant
        || actor.bootstrap_nomination_id().is_some()
        || !super::ft_projects::is_personal_project(state, tenant)
        || request["scope"] != json!({"kind":"TENANT", "tenant_id":tenant})
    {
        return Err(DENIED);
    }
    actor.ensure_current(clock.value()).map_err(|_| DENIED)?;
    for cap in [MigrationCapability::MigrationRead, MigrationCapability::MigrationManage] {
        authz::require_migration_capability(
            &state.authority, &state.migration, tenant, actor.subject_id(), cap, now,
        ).map_err(|_| DENIED)?;
    }
    let mut payload = request.clone();
    if let Some(refs) = payload.as_object_mut().ok_or(INVALID)?.remove("security_references") {
        let id = refs["proof_id"].as_str().ok_or(INVALID)?;
        if !id.starts_with("ftc-") || refs != json!({"proof_id":id}) {
            return Err(DENIED);
        }
    }
    let input = &request["input"];
    let version = request["expected_version"].as_u64().filter(|v| *v > 0).ok_or(INVALID)?;
    let purpose = match command {
        "CR-06.migration.plan.v1" if input["intent"] == "COMMIT" => Some("PREVIEW"),
        "CR-06.migration.start.v1" if input["intent"] == "ACTIVATE" => Some("ACTIVATE"),
        "CR-06.migration.resume.v1" => Some("RESUME"),
        "CR-06.migration.pause.v1" | "CR-06.migration.cancel.v1"
        | "CR-06.migration.finish.v1" => None,
        _ => return Err(DENIED),
    };
    let plan = if purpose == Some("PREVIEW") {
        None
    } else {
        let id = input["migration_id"].as_str().ok_or(INVALID)?;
        let p = state.migration.plans.get(id).ok_or(DENIED)?;
        let allowed = matches!((command, p.state.as_str()),
            ("CR-06.migration.start.v1", "DRAFT")
            | ("CR-06.migration.pause.v1", "RUNNING")
            | ("CR-06.migration.resume.v1", "PAUSED")
            | ("CR-06.migration.finish.v1", "RUNNING" | "PAUSED")
            | ("CR-06.migration.cancel.v1", "DRAFT" | "RUNNING" | "PAUSED")
        );
        if !allowed || p.tenant_id != tenant || p.migration_id != id || p.version != version {
            return Err(DENIED);
        }
        Some(p)
    };
    let resource = match plan {
        Some(p) => p.resource_id.as_str(),
        None => input["resource_id"].as_str().ok_or(INVALID)?,
    };
    let home = state.ux_home.projects.get(tenant).ok_or(DENIED)?;
    let r = state.management_ops.resources.get(resource).ok_or(DENIED)?;
    let binding = state.management_ops.bindings.values()
        .filter(|b| b.project_id == tenant && b.primary_resource_id == resource && b.binding_state == "ACTIVE")
        .max_by_key(|b| b.binding_epoch).ok_or(DENIED)?;
    if r.resource_id != resource || r.tenant_id != tenant || r.community_id != home.community_id
        || r.resource_type != "GROUP" || !matches!(r.state.as_str(), "ACTIVE" | "VERIFIED")
        || r.is_administrator != Some(true) || binding.binding_epoch == 0 || binding.credential_epoch == 0
        || plan.is_some_and(|p| p.community_id != r.community_id || p.binding_epoch != binding.binding_epoch)
    {
        return Err(DENIED);
    }
    let preview = if let Some(kind) = purpose {
        let token = input["preview_token"].as_str().ok_or(INVALID)?;
        let p = state.migration.previews.get(token).ok_or(DENIED)?;
        if p.preview_token != token || p.consumed || p.valid_until_secs <= now || p.purpose != kind
            || p.created_by != actor.subject_id() || p.tenant_id != tenant || p.resource_id != resource
            || p.community_id != r.community_id || p.binding_epoch != binding.binding_epoch
            || p.migration_id.as_deref() != plan.map(|v| v.migration_id.as_str())
            || p.plan_version != plan.map(|v| v.version)
            || (plan.is_none() && version != p.entry_policy_revision)
        {
            return Err(DENIED);
        }
        Some(p)
    } else {
        None
    };
    let bytes = serde_json::to_vec(&(payload, r, binding, plan, preview)).map_err(|_| INVALID)?;
    let intent = IntentBinding::new(
        ActorBinding::from_actor(actor).map_err(|_| DENIED)?, command, resource,
        version.to_string().parse().map_err(|_| INVALID)?, &bytes,
    ).map_err(|_| DENIED)?;
    Ok((intent, tenant.into()))
}

pub(crate) struct Migration {
    bound: Publication,
    command: String,
}

impl Migration {
    pub(crate) fn bind(
        state: &MfaState, actor: &VerifiedActor, uow: &IdentityUnitOfWork, clock: &DbUtc,
        command: &str, request: &Value,
    ) -> Check<Self> {
        let (intent, _) = migration_intent(state, actor, uow, clock, command, request)?;
        let now = clock.value().timestamp();
        let (scope, intent) = current(state, actor, &intent, now)?;
        Ok(Self {
            bound: Publication {
                scope, session: actor.session_id().into(), intent, now,
                request: hash(&serde_json::to_vec(request).map_err(|_| INVALID)?),
            },
            command: command.into(),
        })
    }

    pub(crate) fn consume(
        self, connection: &mut State, subject: &str, tenant: &str,
        command: &str, proof: &str, request: &Value,
    ) -> Check<()> {
        // The pending challenge belongs to the verified project child session,
        // not the parent browser cookie. Publication::consume takes that exact session.
        if self.command != command
            || request["security_references"]["proof_id"] != proof
        {
            return Err(DENIED);
        }
        self.bound.consume(connection, subject, tenant, request)
    }
}

// Keep invitation and publication selectors non-interchangeable.
pub(crate) struct Invitation(Publication);

impl Invitation {
    pub(crate) fn bind(
        state: &MfaState,
        actor: &VerifiedActor,
        uow: &IdentityUnitOfWork,
        clock: &DbUtc,
        request: &Value,
    ) -> Check<Self> {
        let (intent, _) =
            super::management_ops::ft_invite_intent(state, actor, uow, clock, request)
                .map_err(|_| DENIED)?;
        let now = clock.value().timestamp();
        let (scope, intent) = current(state, actor, &intent, now)?;
        Ok(Self(Publication {
            scope,
            session: actor.session_id().into(),
            intent,
            request: hash(&serde_json::to_vec(request).map_err(|_| INVALID)?),
            now,
        }))
    }

    pub(crate) fn audience(&self) -> &str {
        &self.0.scope.audience
    }

    pub(crate) fn consume(
        self,
        connection: &mut State,
        subject: &str,
        tenant: &str,
        request: &Value,
    ) -> Check<()> {
        self.0.consume(connection, subject, tenant, request)
    }
}

/// Caller reconstructs the native intent from the live CR-01 request and
/// accepts exactly one proof selector with approval_ids absent.
pub(crate) fn consume(
    state: &mut MfaState,
    actor: &VerifiedActor,
    intent: &IntentBinding,
    proof_id: &str,
    now: i64,
) -> Check<()> {
    let (scope, digest) = current(state, actor, intent, now)?;
    state
        .ft_projects
        .connection
        .take(actor.session_id(), &scope, digest, proof_id, now)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    fn device() -> (SigningKey, Pin) {
        let mut seed = [0; 32];
        getrandom::getrandom(&mut seed).unwrap();
        let k = SigningKey::from_bytes(&seed);
        let pin = Pin {
            scope: Scope {
                owner: "owner".into(),
                audience: "bot".into(),
                project: "personal".into(),
                ownership_epoch: 1,
            },
            key: k.verifying_key().to_bytes(),
        };
        (k, pin)
    }
    fn sign(k: &SigningKey, id: &str) -> String {
        k.sign(format!("GENEZIS-FT-CONNECTION-V1\n{id}").as_bytes())
            .to_bytes()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }
    pub(crate) fn exercise_leaf_proof(
        state: &mut State, tenant: &str, intent: &IntentBinding, drifted: &IntentBinding,
        request: &Value, now: i64,
    ) -> String {
        let (key, mut pin) = device();
        pin.scope.owner = intent.actor.subject_id.clone();
        pin.scope.audience = intent.actor.audience.clone();
        pin.scope.project = tenant.into();
        let session = &intent.actor.session_id;
        let digest = hash(&serde_json::to_vec(intent).unwrap());
        let changed = hash(&serde_json::to_vec(drifted).unwrap());
        let raw = hash(&serde_json::to_vec(request).unwrap());
        let challenge = state.confirm(session, pin.clone(), digest, raw, now, now + 300).unwrap();
        let id = challenge["challenge_id"].as_str().unwrap();
        let result = state.prove(session, pin.clone(), digest, raw, now, id, &sign(&key, id)).unwrap();
        let proof = result["proof_id"].as_str().unwrap();
        assert!(state.take(session, &pin.scope, changed, proof, now).is_err());
        assert!(state.take("other", &pin.scope, digest, proof, now).is_err());
        state.take(session, &pin.scope, digest, proof, now).unwrap();
        assert!(state.take(session, &pin.scope, digest, proof, now).is_err());
        proof.into()
    }

    pub(crate) fn signed_publication(
        state: &mut State,
        request: &mut Value,
        now: i64,
    ) -> impl Fn(&Value, &str, i64) -> Publication + use<> {
        use crate::mfa::step_up::{EpochBinding, IntentScope};
        let (key, mut pin) = device();
        pin.scope.owner = "subj-dev25-owner".into();
        pin.scope.project = "proj-alpha".into();
        let scope = pin.scope.clone();
        let digest = |req: &Value, session: &str| {
            let actor = ActorBinding {
                subject_id: "subj-dev25-owner".into(),
                session_id: session.into(),
                audience: "bot".into(),
                scope: IntentScope::Tenant {
                    tenant_id: "proj-alpha".into(),
                },
                epochs: EpochBinding {
                    identity: "1".parse().unwrap(),
                    session: "1".parse().unwrap(),
                    membership: Some("1".parse().unwrap()),
                    binding: None,
                },
            };
            let intent = crate::core_ops::management_ops::ft_publication_binding(
                actor,
                req["input"]["form_id"].as_str().unwrap(),
                req["expected_version"].as_u64().unwrap(),
                req,
            )
            .unwrap();
            hash(&serde_json::to_vec(&intent).unwrap())
        };
        let session = "project-session";
        let intent = digest(request, session);
        let raw = hash(&serde_json::to_vec(request).unwrap());
        let challenge = state
            .confirm(session, pin.clone(), intent, raw, now, now + 300)
            .unwrap();
        let id = challenge["challenge_id"].as_str().unwrap();
        let proof = state
            .prove(session, pin, intent, raw, now, id, &sign(&key, id))
            .unwrap();
        request["security_references"] = json!({"proof_id": proof["proof_id"]});
        move |req, session, now| Publication {
            scope: scope.clone(),
            session: session.into(),
            intent: digest(req, session),
            request: hash(&serde_json::to_vec(req).unwrap()),
            now,
        }
    }

    fn start(s: &mut State, pin: &Pin, session: &str) -> String {
        let out = s
            .confirm(session, pin.clone(), [1; 32], [2; 32], 100, 300)
            .unwrap();
        assert_eq!(out["expires_at"], 220);
        assert_eq!(out["enrolling"], true);
        let id = out["challenge_id"].as_str().unwrap();
        assert!(decode::<32>(id).is_ok());
        id.into()
    }
    #[test]
    fn personal_invite_device_scoped_one_shot() {
        use crate::{
            authority::model::{
                Action, CapabilityGrant, Membership, Project, ProjectStatus, Role,
                Scope as GrantScope, Status,
            },
            core_ops::management_ops::{
                ActorContext, ft_invite_binding, handle_capability_accept, invite_personal,
            },
            mfa::step_up::{EpochBinding, IntentScope},
        };
        const PROJECT: &str = "ft-project-7";
        const OWNER: &str = "subj-tg-111";
        const RECIPIENT: &str = "subj-tg-222";
        const SESSION: &str = "project-session";
        let mut state = MfaState::default();
        state.authority.projects.insert(
            PROJECT.into(),
            Project {
                id: PROJECT.into(),
                owner_subject_id: OWNER.into(),
                ownership_epoch: 1,
                version: 1,
                status: ProjectStatus::Active,
            },
        );
        state.authority.memberships.insert(
            "owner".into(),
            Membership {
                id: "owner".into(),
                subject_id: OWNER.into(),
                project_id: PROJECT.into(),
                role: Role::Owner,
                epoch: 1,
                version: 1,
                status: Status::Active,
            },
        );
        state.authority.grants.insert(
            "parent".into(),
            CapabilityGrant {
                id: "parent".into(),
                subject_id: OWNER.into(),
                scope: GrantScope::Project {
                    project_id: PROJECT.into(),
                },
                actions: [
                    Action::TeamRead,
                    Action::CapabilityDelegate,
                    Action::ProjectRead,
                ]
                .into_iter()
                .collect(),
                delegable: true,
                issuer_subject_id: OWNER.into(),
                parent_grant_id: None,
                issuer_epoch: 1,
                subject_epoch: 1,
                ownership_epoch: 1,
                version: 2,
                status: Status::Active,
                expires_at: None,
            },
        );
        let actor = ActorContext {
            subject_id: OWNER,
            session_id: "parent-session",
            purpose: "STANDARD",
            now_secs: 100,
            session_expires_at_secs: 300,
            correlation_id: "test",
        };
        let mut req = json!({"request_id":"req","idempotency_key":"one","expected_version":2,
            "scope":{"kind":"TENANT","tenant_id":PROJECT},
            "input":{"recipient_selector":RECIPIENT,"role_label":"MODERATOR","capabilities":["team.read"]}});
        let digest = |state: &MfaState, r: &Value, session: &str| {
            let actor = ActorBinding {
                subject_id: OWNER.into(),
                session_id: session.into(),
                audience: "bot".into(),
                scope: IntentScope::Tenant {
                    tenant_id: PROJECT.into(),
                },
                epochs: EpochBinding {
                    identity: "1".parse().unwrap(),
                    session: "1".parse().unwrap(),
                    membership: Some("1".parse().unwrap()),
                    binding: None,
                },
            };
            ft_invite_binding(&state.authority, actor, PROJECT, r, 100)
                .map(|intent| hash(&serde_json::to_vec(&intent).unwrap()))
        };
        for (path, value) in [
            ("/expected_version", json!(1)),
            ("/scope/tenant_id", json!("other")),
            ("/input/recipient_selector", json!(OWNER)),
            ("/input/role_label", json!("OWNER")),
            ("/input/role_label", json!("ADMIN")),
            ("/input/capabilities", json!(["binding.read"])),
            ("/input/capabilities", json!(["capability.delegate"])),
            ("/input/capabilities", json!(["access.manage"])),
        ] {
            let mut bad = req.clone();
            *bad.pointer_mut(path).unwrap() = value;
            assert!(digest(&state, &bad, SESSION).is_err());
        }
        let (key, mut pin) = device();
        pin.scope.owner = OWNER.into();
        pin.scope.project = PROJECT.into();
        let intent = digest(&state, &req, SESSION).unwrap();
        let raw = hash(&serde_json::to_vec(&req).unwrap());
        let device = &mut state.ft_projects.connection;
        let challenge = device
            .confirm(SESSION, pin.clone(), intent, raw, 100, 300)
            .unwrap();
        let id = challenge["challenge_id"].as_str().unwrap();
        let proof = device
            .prove(SESSION, pin.clone(), intent, raw, 100, id, &sign(&key, id))
            .unwrap();
        req["security_references"] = json!({"proof_id":proof["proof_id"]});
        let bind = |s: &MfaState, r: &Value, session: &str, now| {
            Invitation(Publication {
                scope: pin.scope.clone(),
                session: session.into(),
                intent: digest(s, r, session).unwrap(),
                request: hash(&serde_json::to_vec(r).unwrap()),
                now,
            })
        };
        let issue = |s: &mut MfaState, r: &Value, session: &str, now| {
            let proof = bind(s, r, session, now);
            invite_personal(s, &actor, r, proof)
        };
        let mut changed = req.clone();
        changed["input"]["capabilities"] = json!(["project.read"]);
        assert!(issue(&mut state, &changed, SESSION, 101).is_err());
        assert!(issue(&mut state, &req, "other", 101).is_err());
        assert!(issue(&mut state, &req, SESSION, 220).is_err());
        let issued = issue(&mut state, &req, SESSION, 101).unwrap();
        assert_eq!(issued.envelope["result"]["state"], "PENDING");
        assert!(state.authority.membership(PROJECT, RECIPIENT).is_none());
        assert!(!issue(&mut state, &req, SESSION, 102).unwrap().mutated);
        assert!(
            bind(&state, &req, SESSION, 102)
                .consume(&mut state.ft_projects.connection, OWNER, PROJECT, &req)
                .is_err()
        );
        let invitation = &issued.envelope["result"]["id"];
        let accept = json!({"request_id":"accept","idempotency_key":"accept-1","expected_version":1,
            "scope":req["scope"],"input":{"invitation_id":invitation}});
        let recipient = ActorContext {
            subject_id: RECIPIENT,
            session_id: "recipient-session",
            ..actor.clone()
        };
        let apply = |s: &mut MfaState, by: &ActorContext<'_>| {
            handle_capability_accept(
                &mut s.authority,
                &mut s.project_team,
                &mut s.management_ops,
                by,
                &accept,
            )
        };
        assert!(apply(&mut state, &actor).is_err());
        let grants = std::mem::take(&mut state.authority.grants);
        assert!(apply(&mut state, &recipient).is_err());
        state.authority.grants = grants;
        let accepted = apply(&mut state, &recipient).unwrap();
        assert_eq!(
            state.authority.membership(PROJECT, RECIPIENT).unwrap().role,
            Role::Moderator
        );
        let grant = &state.authority.grants[accepted.envelope["result"]["id"].as_str().unwrap()];
        assert_eq!(grant.actions, [Action::TeamRead].into_iter().collect());
        assert!(!grant.delegable);
        assert!(!apply(&mut state, &recipient).unwrap().mutated);
    }

    #[test]
    fn access_requires_exact_version_and_existing_device_proof() {
        use crate::mfa::step_up::{EpochBinding, IntentScope};
        let actor = ActorBinding {
            subject_id: "owner".into(), session_id: "session".into(), audience: "bot".into(),
            scope: IntentScope::Tenant { tenant_id: "personal".into() },
            epochs: EpochBinding {
                identity: "1".parse().unwrap(), session: "1".parse().unwrap(),
                membership: Some("1".parse().unwrap()), binding: None,
            },
        };
        let req = json!({"project_id":"personal","expected_version":7});
        let bind = |v, r: &Value| access_binding(actor.clone(), "personal", v, r);
        assert!(bind(8, &req).is_err());
        assert!(bind(7, &json!(["personal", 7])).is_err());
        assert!(bind(7, &json!({"project_id":"other","expected_version":7})).is_err());
        assert!(bind(7, &json!({"project_id":"personal","expected_version":7,"rights":[]})).is_err());
        let intent = bind(7, &req).unwrap();
        assert_eq!(intent.action, ACCESS);
        let digest = hash(&serde_json::to_vec(&intent).unwrap());
        let support = bind(7, &json!({"project_id":"personal","expected_version":7,
            "purpose":"SUPPORT_QUEUE"})).unwrap();
        assert_ne!(digest, hash(&serde_json::to_vec(&support).unwrap()));
        assert!(bind(7, &json!({"project_id":"personal","expected_version":7,"purpose":"OTHER"})).is_err());
        let mut catalog = json!({"project_id":"personal","expected_version":7,
            "purpose":"MEMBER_CATALOG","join_id":"join-12345678","enable":true});
        let signed = |r: &Value| hash(&serde_json::to_vec(&bind(7, r).unwrap()).unwrap());
        let original = signed(&catalog);
        catalog["enable"] = json!(false);
        assert_ne!(original, signed(&catalog));
        catalog["enable"] = json!(true);
        catalog["join_id"] = json!("join-12345679");
        assert_ne!(original, signed(&catalog));
        for key in ["join_id", "enable"] {
            let mut missing = catalog.clone();
            missing.as_object_mut().unwrap().remove(key);
            assert!(bind(7, &missing).is_err());
            let mut legacy = req.clone();
            legacy[key] = catalog[key].clone();
            assert!(bind(7, &legacy).is_err());
            legacy["purpose"] = json!("SUPPORT_QUEUE");
            assert!(bind(7, &legacy).is_err());
            legacy[key] = Value::Null;
            assert!(bind(7, &legacy).is_err());
        }
        catalog["join_id"] = json!("");
        assert!(bind(7, &catalog).is_err());
        let updated = bind(8, &json!({"project_id":"personal","expected_version":8})).unwrap();
        let changed = hash(&serde_json::to_vec(&updated).unwrap());
        let (key, pin) = device();
        let mut state = State::default();
        assert!(state.require_pin(&pin).is_err());
        state.pins.insert("personal".into(), pin.clone());
        assert!(state.require_pin(&pin).is_ok());
        assert!(state.require_pin(&device().1).is_err());
        let mut transferred = pin.clone();
        transferred.scope.ownership_epoch += 1;
        assert!(state.require_pin(&transferred).is_err());
        let raw = hash(&serde_json::to_vec(&req).unwrap());
        let challenge = state.confirm("session", pin.clone(), digest, raw, 10, 300).unwrap();
        assert_eq!(challenge["enrolling"], false);
        let id = challenge["challenge_id"].as_str().unwrap();
        let proof = state.prove("session", pin.clone(), digest, raw, 11, id, &sign(&key, id)).unwrap();
        let proof = proof["proof_id"].as_str().unwrap();
        assert!(state.take("session", &pin.scope, changed, proof, 12).is_err());
        assert!(state.take("other", &pin.scope, digest, proof, 12).is_err());
        state.take("session", &pin.scope, digest, proof, 12).unwrap();
        assert!(state.take("session", &pin.scope, digest, proof, 12).is_err());
    }

    #[test]
    fn exact_one_shot_and_durable_pin() {
        let mut s = State::default();
        assert!(s.is_empty());
        let (k, p) = device();
        let (other, q) = device();
        let id = start(&mut s, &p, "a");
        let race = start(&mut s, &q, "b");
        let sig = sign(&k, &id);
        assert!(
            s.prove(
                "a",
                p.clone(),
                [1; 32],
                [2; 32],
                101,
                &id,
                &sign(&other, &id)
            )
            .is_err()
        );
        assert!(s.pins.is_empty());
        let out = s
            .prove("a", p.clone(), [1; 32], [2; 32], 101, &id, &sig)
            .unwrap();
        let proof = out["proof_id"].as_str().unwrap();
        assert!(proof.starts_with("ftc-"));
        let mut s: State = serde_json::from_value(serde_json::to_value(s).unwrap()).unwrap();
        assert!(
            s.prove(
                "b",
                q.clone(),
                [1; 32],
                [2; 32],
                102,
                &race,
                &sign(&other, &race)
            )
            .is_err()
        );
        assert!(
            s.prove("a", p.clone(), [1; 32], [2; 32], 102, &id, &sig)
                .is_err()
        );
        let mut changed = p.scope.clone();
        changed.ownership_epoch += 1;
        assert!(s.take("a", &changed, [1; 32], proof, 102).is_err());
        assert!(s.take("b", &p.scope, [1; 32], proof, 102).is_err());
        assert!(s.take("a", &p.scope, [3; 32], proof, 102).is_err());
        assert!(s.clone().take("a", &p.scope, [1; 32], proof, 220).is_err());
        s.take("a", &p.scope, [1; 32], proof, 102).unwrap();
        assert!(s.take("a", &p.scope, [1; 32], proof, 102).is_err());
        assert!(s.confirm("a", q, [1; 32], [2; 32], 103, 110).is_err());
        let next = s.confirm("a", p, [1; 32], [2; 32], 103, 110).unwrap();
        assert_eq!(next["enrolling"], false);
        assert_eq!(next["expires_at"], 110);
    }

    #[test]
    fn challenge_replacement_expiry_and_request_drift() {
        let mut s = State::default();
        let (k, p) = device();
        let old = start(&mut s, &p, "a");
        let id = start(&mut s, &p, "a");
        assert_eq!(s.pending.len(), 1);
        assert!(
            s.prove("a", p.clone(), [1; 32], [2; 32], 101, &old, &sign(&k, &old))
                .is_err()
        );
        let sig = sign(&k, &id);
        for (session, intent, raw, now) in [
            ("b", 1, 2, 101),
            ("a", 3, 2, 101),
            ("a", 1, 3, 101),
            ("a", 1, 2, 220),
            ("a", 1, 2, 99),
        ] {
            assert!(
                s.prove(session, p.clone(), [intent; 32], [raw; 32], now, &id, &sig)
                    .is_err()
            );
        }
        assert!(s.pins.is_empty());
        for invalid in [
            "A".repeat(64),
            "0".repeat(63),
            "z".repeat(128),
            "é".repeat(32),
        ] {
            assert!(decode::<32>(&invalid).is_err());
            assert!(decode::<64>(&invalid).is_err());
        }
    }
}
