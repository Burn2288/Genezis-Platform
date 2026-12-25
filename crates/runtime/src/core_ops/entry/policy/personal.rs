//! FT mode-only CONFIGURE. Never change a name, initial spaces, guard or ACL here.
use super::*;
use crate::{
    authority::policy::authorize,
    byob::resources::{LiveResourceProvider, observed_group_type},
    core_ops::{
        entry::model::ResourceEntryMeta, ft_connection, ft_projects::entry as owner,
        management_ops::ManagementError, onboarding::model::DEFAULT_SUBMISSION_TTL_SECS,
        spaces::model::PolicyRevisionState,
    },
    identity::{
        session::{SessionPurpose, SessionScopeKind},
        store::{DbUtc, IdentityUnitOfWork},
    },
    mfa::{
        MfaState,
        shared::VerifiedActor,
        step_up::{ActorBinding, IntentBinding},
    },
};

fn denied() -> EntryError {
    EntryError::forbidden("ENTRY_CONFIGURATION_DENIED")
}
fn conflict() -> EntryError {
    EntryError::version_conflict("ENTRY_CONFIGURATION_CHANGED")
}
fn inc(n: u64) -> Result<u64, EntryError> {
    n.checked_add(1).ok_or_else(conflict)
}

fn strict_blockers(meta: &ResourceEntryMeta) -> Vec<&'static str> {
    [
        (meta.resource_kind != ResourceKind::Supergroup, "SUPERGROUP"),
        (!meta.bot_is_admin, "ADMIN"),
        (!meta.can_invite_users, "INVITE"),
        (meta.degraded, "DEGRADED"),
        (meta.guard_capable != TriState::True, "GUARD_CAPABLE"),
        (meta.guard_assigned != TriState::True, "GUARD_ASSIGNED"),
    ].into_iter().filter_map(|(missing, code)| missing.then_some(code)).collect()
}

struct Pins<'a> {
    revision: u64,
    rules: u64,
    spaces: &'a crate::core_ops::spaces::model::InitialSpacePolicyRecord,
}
fn pins<'a>(s: &'a MfaState, tenant: &str, cid: &str, id: &str) -> Result<Pins<'a>, &'static str> {
    let c = s
        .onboarding
        .communities
        .get(cid)
        .filter(|c| {
            c.tenant_id == tenant
                && c.community_id == cid
                && c.primary_resource_id.as_deref().is_none_or(|rid| rid == id)
                && c.version > 0
        })
        .ok_or("COMMUNITY")?;
    let rules = c.current_rules_version.filter(|v| *v > 0).ok_or("RULES")?;
    let spaces = s
        .spaces
        .current_policy(cid)
        .filter(|p| {
            p.tenant_id == tenant
                && p.community_id == cid
                && p.state == PolicyRevisionState::Published
                && p.policy_id == c.initial_space_policy_id
                && p.policy_revision == c.initial_space_policy_revision
                && p.policy_revision > 0
                && p.initial_space_ids.len() <= MAX_INITIAL_SPACE_IDS
        })
        .ok_or("SPACES")?;
    let revision = match s.entry.policies.get(id) {
        None => c.version, // first publication compares against the existing community revision
        Some(p)
            if p.state == EntryPolicyState::Published
                && p.policy_revision > 0
                && p.tenant_id == tenant
                && p.community_id == cid
                && p.resource_id == id =>
        {
            p.policy_revision
        }
        _ => return Err("POLICY"),
    };
    Ok(Pins {
        revision,
        rules,
        spaces,
    })
}

pub(crate) fn settings(s: &MfaState, ctx: &EntryContext<'_>, meta: &ResourceEntryMeta) -> Value {
    // The owner reader verified the signed observation in this same snapshot.
    let mut view = json!({"draft_ttl_seconds":DEFAULT_SUBMISSION_TTL_SECS,"strict_available":false});
    let Some(record) = s.byob.resources.records.get(&meta.resource_id).filter(|r| {
        r.target.resource_id == meta.resource_id && r.target.project_id == meta.tenant_id
            && r.observed_at <= ctx.now_secs && ctx.now_secs < r.control_expires_at
            && r.rights.is_administrator == meta.bot_is_admin
            && r.rights.can_invite_users == meta.can_invite_users
            && r.rights.can_restrict_members == meta.can_restrict_members
    }) else {
        view["blocked"] = json!("OBSERVATION");
        return view;
    };
    let blockers = strict_blockers(meta);
    view["strict_available"] = json!(blockers.is_empty());
    view["strict_blockers"] = json!(blockers);
    view["observation"] = json!({
        "resource_id":meta.resource_id, "observed_at":record.observed_at,
        "expires_at":record.control_expires_at, "server_time":ctx.now_secs
    });
    let scope = Scope::Project {
        project_id: meta.tenant_id.clone(),
    };
    if !home_projection::subject_has_action(
        &s.authority,
        ctx.subject_id,
        &scope,
        Action::BindingManage,
        ctx.now_secs,
    ) {
        view["blocked"] = json!("READ_ONLY");
        return view;
    }
    let cid = meta.community_id.as_deref().unwrap_or_default();
    match pins(s, &meta.tenant_id, cid, &meta.resource_id) {
        Err(reason) => view["blocked"] = json!(reason),
        Ok(p) => {
            let r = &s.management_ops.resources[&meta.resource_id];
            view["configure"] = json!({"resource_version":r.version,"name":r.name,
                "expected_policy_revision":p.revision,"initial_space_ids":p.spaces.initial_space_ids});
        }
    }
    view
}

// ROOT routes CONFIGURE with unchanged name and a different (or absent) mode here.
// The full validation is repeated for both confirmation and consumption.
pub(crate) fn selects(s: &MfaState, raw: &Value) -> bool {
    let i = &raw["input"];
    i["intent"] == "CONFIGURE"
        && raw["scope"]["tenant_id"]
            .as_str()
            .is_some_and(|v| v.starts_with("ft-project-"))
        && i["resource_id"].as_str().is_some_and(|id| {
            s.management_ops
                .resources
                .get(id)
                .is_some_and(|r| i["name"] == r.name)
                && s.entry
                    .policies
                    .get(id)
                    .is_none_or(|p| i["entry_mode"] != p.mode.as_str())
        })
}

fn context<'a>(actor: &'a VerifiedActor, now: i64, corr: &'a str) -> EntryContext<'a> {
    EntryContext {
        subject_id: actor.subject_id(),
        session_id: actor.session_id(),
        session_purpose: "STANDARD",
        session_expires_at_secs: actor.not_after().timestamp(),
        audience_bot_id: actor.audience(),
        locale: "ru",
        correlation_id: corr,
        now_secs: now,
        idempotency_key: None,
        expected_version: None,
        security_references: None,
    }
}

fn parse(raw: &Value) -> Result<WireDev29ResourceUpdateRequest, EntryError> {
    let r: WireDev29ResourceUpdateRequest =
        serde_json::from_value(raw.clone()).map_err(|_| denied())?;
    if !is_valid_opaque_id(&r.request_id)
        || !is_valid_opaque_id(&r.idempotency_key)
        || !is_valid_opaque_id(&r.input.resource_id)
        || !is_valid_resource_name(&r.input.name)
        || r.input.intent != "CONFIGURE"
        || !matches!(r.input.entry_mode.as_str(), "STRICT" | "FLEXIBLE")
        || r.expected_version == 0
        || r.input.expected_policy_revision == 0
        || r.scope.kind != "TENANT"
        || r.scope.resource_id.is_some()
    {
        return Err(denied());
    }
    Ok(r)
}

fn prepare(
    s: &MfaState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
    raw: &Value,
) -> Result<(IntentBinding, String), EntryError> {
    let r = parse(raw)?;
    let tenant = actor.tenant_id().ok_or_else(denied)?;
    if actor.purpose() != SessionPurpose::Standard
        || actor.scope_kind() != SessionScopeKind::Tenant
        || raw["scope"] != json!({"kind":"TENANT","tenant_id":tenant})
        || actor.bootstrap_nomination_id().is_some()
        || !actor.matches_uow(uow)
        || !uow.matches_binding(clock.binding())
        || std::env::var("GENEZIS_FT_PROFILE").as_deref() != Ok("operator-v1")
        || r.scope.tenant_id != tenant
        || !selects(s, raw)
    {
        return Err(denied());
    }
    let now = clock.value();
    actor.ensure_current(now).map_err(|_| denied())?;
    authorize(
        &s.authority,
        actor,
        uow,
        Action::BindingManage,
        &Scope::Project {
            project_id: tenant.into(),
        },
        now,
    )
    .map_err(|_| denied())?;
    let id = &r.input.resource_id;
    let ctx = context(actor, now.timestamp(), "entry-configure");
    let (record, _, cid) = owner::current(s, &ctx, tenant, id)?;
    let p = pins(s, tenant, cid, id).map_err(|_| conflict())?;
    if r.expected_version != s.management_ops.resources[id].version
        || r.input.expected_policy_revision != p.revision
        || r.input.initial_space_ids != p.spaces.initial_space_ids
    {
        return Err(conflict());
    }
    let mut payload = raw.clone();
    if let Some(refs) = payload
        .as_object_mut()
        .ok_or_else(denied)?
        .remove("security_references")
    {
        let proof = refs["proof_id"].as_str().ok_or_else(denied)?;
        if !proof.starts_with("ftc-") || refs != json!({"proof_id":proof}) {
            return Err(denied());
        }
    }
    let bytes = serde_json::to_vec(&json!([
        payload,
        p.rules,
        p.spaces.policy_id,
        p.spaces.policy_revision,
        record.target.binding_epoch,
        record.target.binding_version,
        record.observed_at
    ]))
    .map_err(|_| denied())?;
    let intent = IntentBinding::new(
        ActorBinding::from_actor(actor).map_err(|_| denied())?,
        CMD_RESOURCE_UPDATE,
        id,
        r.expected_version
            .to_string()
            .parse()
            .map_err(|_| denied())?,
        &bytes,
    )
    .map_err(|_| denied())?;
    Ok((intent, tenant.into()))
}
pub(crate) fn intent(
    s: &MfaState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
    raw: &Value,
) -> Result<(IntentBinding, String), ManagementError> {
    prepare(s, actor, uow, clock, raw)
        .map_err(|_| ManagementError::forbidden("ENTRY_CONFIGURATION_DENIED"))
}

/// Same transaction and response type as the FT group CONFIGURE dispatcher.
pub(crate) fn handle(
    s: &mut MfaState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
    provider: &LiveResourceProvider,
    raw: &Value,
    receipt: &str,
) -> Result<management_ops::ManagementOutcome, ManagementError> {
    let out = apply(s, actor, uow, clock, provider, raw, receipt).map_err(|e| ManagementError {
        status: e.status,
        contract_code: e.code,
        detail_code: e.detail_code,
        retryable: e.retryable,
    })?;
    Ok(management_ops::ManagementOutcome {
        envelope: out.envelope,
        mutated: out.mutated,
        upgrade_bootstrap_session: false,
    })
}

fn apply(
    s: &mut MfaState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
    provider: &LiveResourceProvider,
    raw: &Value,
    receipt: &str,
) -> Result<EntryOutcome, EntryError> {
    let now = clock.value().timestamp();
    let ctx = context(actor, now, receipt);
    let req = parse(raw)?;
    let proof = raw["security_references"]["proof_id"]
        .as_str()
        .ok_or_else(denied)?;
    let digest = sha256_payload_hex(CMD_RESOURCE_UPDATE, raw);
    let (intent, tenant) = prepare(s, actor, uow, clock, raw)?;
    let id = &req.input.resource_id;
    let (record, evidence, cid) = owner::current(s, &ctx, &tenant, id)?;
    let kind = observed_group_type(
        &s.byob,
        record,
        evidence,
        provider,
        actor,
        uow,
        clock.value(),
    )
    .map_err(|_| denied())?;
    let meta = owner::verified_metadata(s, record, cid, kind, now)?;
    let mode = match req.input.entry_mode.as_str() {
        "STRICT" if strict_blockers(&meta).is_empty() => EntryMode::Strict,
        "FLEXIBLE" => EntryMode::Flexible,
        _ => return Err(EntryError::invalid_state("STRICT_ENTRY_UNSUPPORTED")),
    };
    let epoch = record.target.binding_epoch;
    let p = pins(s, &tenant, cid, id).map_err(|_| conflict())?;
    let initial_id = p.spaces.policy_id.clone();
    let initial_revision = p.spaces.policy_revision;
    let revision = inc(p.revision)?;
    let version = inc(req.expected_version)?;
    let edits = inc(s
        .management_ops
        .group_config_edits
        .get(id)
        .copied()
        .unwrap_or_default())?;
    let mut next = s
        .entry
        .policies
        .get(id)
        .cloned()
        .unwrap_or_else(|| EntryPolicyRecord {
            tenant_id: tenant.clone(),
            community_id: cid.into(),
            resource_id: id.clone(),
            created_at_secs: now,
            ..Default::default()
        });
    next.version = inc(next.version)?;
    next.mode = mode;
    next.rules_version = p.rules;
    next.state = EntryPolicyState::Published;
    next.policy_revision = revision;
    next.initial_space_ids = req.input.initial_space_ids.clone();
    next.updated_at_secs = now;
    if check_idempotency(
        &s.entry,
        CMD_RESOURCE_UPDATE,
        ctx.subject_id,
        &req.idempotency_key,
        &digest,
    )?
    .is_some()
    {
        return Err(conflict());
    }
    ft_connection::consume(s, actor, &intent, proof, now).map_err(|_| denied())?;
    if next.id.is_empty() {
        next.id = fresh_id(&mut s.entry, "entry-policy");
    }
    let policy_id = next.id.clone();
    let row = s.management_ops.resources.get_mut(id).ok_or_else(denied)?;
    row.version = version;
    row.updated_at_secs = now;
    s.management_ops
        .group_config_edits
        .insert(id.clone(), edits);
    s.ux_home
        .projects
        .get_mut(&tenant)
        .and_then(|p| p.resource_setup.as_mut())
        .ok_or_else(denied)?
        .resource_version = version;
    s.entry.policies.insert(id.clone(), next);
    finish_update(
        &mut s.entry,
        &ctx,
        req,
        tenant,
        mode,
        policy_id,
        revision,
        version,
        "ACTIVE",
        epoch,
        proof.into(),
        digest,
        initial_id,
        initial_revision,
    )
}
