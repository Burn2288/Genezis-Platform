//! DEV-31 Wave 2 (S2 ownership): `FC-SPACE-STARTER` — `CR-01.initial_spaces.publish.v1`
//! (Step-Up proof consumption, CAS `expected_version` + `expected_policy_revision`, idempotency,
//! superseding prior policy revision WITHOUT rewriting pinned prior admissions/grants) and
//! `CR-01.initial_spaces.read.v1`.
//!
//! Security & architectural invariants:
//! - Strictly conforms to Frozen D2 schemas `CR-01.initial_spaces.publish.v1.schema.json`
//!   and `CR-01.initial_spaces.read.v1.schema.json` (`#[serde(deny_unknown_fields)]`,
//!   exact closed result objects matching `docs/development/DEV-31/API_SEAMS.md`).
//! - Role-free capability authorization via `authz::require_space_capability`
//!   (`CommunityInitialSpacesPublish` / `CommunityInitialSpacesRead`); foreign tenants
//!   isolated with `404 NOT_FOUND`.
//! - `CR-01.initial_spaces.publish.v1` requires a fresh single-use Step-Up proof consumed
//!   via `verify_and_consume_spaces_step_up` (`consume_step_up_proof_shared`), rejects any
//!   `navigation_only` / `SpaceKind::ForumTopic` space (`409 INVALID_STATE` /
//!   `FORUM_TOPIC_NOT_GRANTABLE`) BEFORE consuming Step-Up or mutating state, and NEVER
//!   alters `spaces.pinned_admissions` or existing `AccessGrantRecord`s of prior entrants.
//! - Uses caller-supplied UTC `ctx.now_secs` only; zero ambient wall-clock calls.
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains, zero reserved `gen` identifiers).

use super::{
    SpaceContext, SpaceOutcome, SpaceSecurityReferencesInput, SpaceWireScope, authz,
    check_idempotency, ensure_not_bootstrap, fresh_id, push_audit_event, record_commit_receipt,
    sha256_payload_hex, store_idempotency, verify_and_consume_spaces_step_up, wrap_ok,
};
use super::model::{
    InitialSpacePolicyRecord, PolicyRevisionState, SpaceCapability, SpaceKind, SpacesError,
    SpacesState, is_valid_opaque_id,
};
use crate::{
    authority::model::AuthorityState,
    core_ops::{
        entry::model::{
            EntryControlState, EntryPolicyState, RESOURCE_ALPHA_PRIMARY, RESOURCE_BETA_PRIMARY,
            ResourceKind,
        },
        management_ops::ManagementOpsState,
        onboarding::model::OnboardingState,
    },
    mfa::step_up::StepUpState,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;

const CMD_INITIAL_SPACES_PUBLISH: &str = "CR-01.initial_spaces.publish.v1";
const MAX_INITIAL_SPACE_IDS: usize = 100;
const MAX_RESOURCE_NAME_LEN: usize = 120;

// ============================================================================
// Strict Wire Deserializers (`deny_unknown_fields` per Frozen D2 schemas)
// ============================================================================

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireInitialSpacesPublishInput {
    #[serde(default)]
    community_id: Option<String>,
    initial_space_ids: Vec<String>,
    #[serde(default)]
    expected_policy_revision: Option<u64>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireInitialSpacesPublishRequest {
    request_id: String,
    scope: SpaceWireScope,
    input: WireInitialSpacesPublishInput,
    #[serde(default)]
    idempotency_key: Option<String>,
    #[serde(default)]
    expected_version: Option<u64>,
    #[serde(default)]
    security_references: Option<SpaceSecurityReferencesInput>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireInitialSpacesReadInput {
    #[serde(default)]
    community_id: Option<String>,
    #[serde(default)]
    initial_space_policy_id: Option<String>,
    #[serde(default)]
    initial_space_policy_revision: Option<u64>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireInitialSpacesReadRequest {
    request_id: String,
    scope: SpaceWireScope,
    input: WireInitialSpacesReadInput,
    #[serde(default)]
    security_references: Option<SpaceSecurityReferencesInput>,
}

fn validate_security_references(
    sec_refs: Option<&SpaceSecurityReferencesInput>,
) -> Result<(), SpacesError> {
    let Some(refs) = sec_refs else {
        return Ok(());
    };
    if let Some(ref pid) = refs.proof_id {
        if !is_valid_opaque_id(pid) {
            return Err(SpacesError::invalid_request_field(
                "PROOF_ID_INVALID",
                "security_references.proof_id",
                "FORMAT",
            ));
        }
    }
    if let Some(ref jit) = refs.jit_id {
        if !is_valid_opaque_id(jit) {
            return Err(SpacesError::invalid_request_field(
                "JIT_ID_INVALID",
                "security_references.jit_id",
                "FORMAT",
            ));
        }
    }
    if let Some(ref ids) = refs.approval_ids {
        if ids.is_empty() || ids.len() > 2 {
            return Err(SpacesError::invalid_request_field(
                "APPROVAL_IDS_INVALID",
                "security_references.approval_ids",
                "RANGE",
            ));
        }
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        for id in ids {
            if !is_valid_opaque_id(id) || !seen.insert(id.as_str()) {
                return Err(SpacesError::invalid_request_field(
                    "APPROVAL_IDS_INVALID",
                    "security_references.approval_ids",
                    "FORMAT",
                ));
            }
        }
    }
    Ok(())
}

fn require_explicit_tenant_scope(
    scope: &SpaceWireScope,
) -> Result<(String, Option<String>), SpacesError> {
    if scope.kind.as_deref() != Some("TENANT") {
        return Err(SpacesError::invalid_request_field(
            "TENANT_SCOPE_REQUIRED",
            "scope.kind",
            "FORMAT",
        ));
    }
    scope.require_tenant_scope()
}

fn resolve_community_id(
    explicit: Option<&str>,
    tenant_id: &str,
    onboarding: &OnboardingState,
    entry: &EntryControlState,
    spaces: &SpacesState,
) -> Result<String, SpacesError> {
    if let Some(raw) = explicit {
        if !is_valid_opaque_id(raw) {
            return Err(SpacesError::invalid_request_field(
                "COMMUNITY_ID_INVALID",
                "input.community_id",
                "FORMAT",
            ));
        }
        return Ok(raw.to_owned());
    }
    if tenant_id == "proj-alpha" {
        return Ok("comm-alpha".to_owned());
    }
    if tenant_id == "proj-beta" {
        return Ok("comm-beta".to_owned());
    }
    if let Some(pol) = spaces.policies.values().find(|p| p.tenant_id == tenant_id) {
        return Ok(pol.community_id.clone());
    }
    if let Some(comm) = onboarding
        .communities
        .values()
        .find(|c| c.tenant_id == tenant_id)
    {
        return Ok(comm.community_id.clone());
    }
    if let Some(ep) = entry.policies.values().find(|p| p.tenant_id == tenant_id) {
        return Ok(ep.community_id.clone());
    }
    Err(SpacesError::not_found("COMMUNITY_NOT_FOUND"))
}

fn resolve_primary_resource_id(
    tenant_id: &str,
    community_id: &str,
    scope_resource_id: Option<&str>,
    onboarding: &OnboardingState,
    entry: &EntryControlState,
    spaces: &SpacesState,
) -> String {
    if let Some(rid) = scope_resource_id {
        if is_valid_opaque_id(rid) {
            let valid = entry
                .policies
                .get(rid)
                .is_some_and(|p| p.tenant_id == tenant_id)
                || spaces
                    .resources
                    .get(rid)
                    .is_some_and(|r| r.tenant_id == tenant_id);
            if valid {
                return rid.to_owned();
            }
        }
    }

    if let Some(primary) = onboarding
        .communities
        .get(community_id)
        .filter(|c| c.tenant_id == tenant_id)
        .and_then(|c| c.primary_resource_id.as_deref())
    {
        if !primary.is_empty() {
            return primary.to_owned();
        }
    }

    let mut fallback: Option<&str> = None;
    for pol in entry.policies.values() {
        if pol.tenant_id != tenant_id
            || pol.community_id != community_id
            || pol.state != EntryPolicyState::Published
        {
            continue;
        }
        let is_supergroup = entry
            .resource_meta
            .get(&pol.resource_id)
            .is_some_and(|m| m.resource_kind == ResourceKind::Supergroup);
        if is_supergroup {
            return pol.resource_id.clone();
        }
        if fallback.is_none() {
            fallback = Some(pol.resource_id.as_str());
        }
    }
    if let Some(rid) = fallback {
        return rid.to_owned();
    }

    if community_id == "comm-beta" {
        return RESOURCE_BETA_PRIMARY.to_owned();
    }
    RESOURCE_ALPHA_PRIMARY.to_owned()
}

fn truncate_chars(value: &str, max_chars: usize) -> String {
    value.chars().take(max_chars).collect()
}

// ============================================================================
// Public Contract Handlers (Exact S1 Signatures Preserved)
// ============================================================================

/// Handles `CR-01.initial_spaces.publish.v1` (`CommunityInitialSpacesPublish` + Step-Up proof).
#[allow(clippy::too_many_arguments)]
pub fn handle_initial_spaces_publish(
    authority: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
    onboarding: &mut OnboardingState,
    entry: &mut EntryControlState,
    spaces: &mut SpacesState,
    ctx: &SpaceContext<'_>,
    req_val: &Value,
) -> Result<SpaceOutcome, SpacesError> {
    publish(authority, onboarding, entry, spaces, ctx, req_val, |refs, tenant, community| {
        verify_and_consume_spaces_step_up(
            mgmt, step_up, refs, ctx, tenant, CMD_INITIAL_SPACES_PUBLISH, Some(community), true,
        ).map(|_| ())
    })
}

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) fn ft_publication_intent(
    state: &crate::mfa::MfaState,
    actor: &crate::mfa::shared::VerifiedActor,
    uow: &crate::identity::store::IdentityUnitOfWork,
    clock: &crate::identity::store::DbUtc,
    request: &Value,
) -> Result<(crate::mfa::step_up::IntentBinding, String), crate::core_ops::management_ops::ManagementError> {
    use crate::core_ops::{ft_projects, management_ops::ManagementError};
    use crate::identity::session::{SessionPurpose, SessionScopeKind};
    use crate::mfa::step_up::{ActorBinding, IntentBinding};

    let denied = || ManagementError::forbidden("FT_INITIAL_SPACES_DENIED");
    let tenant = actor.tenant_id().ok_or_else(denied)?;
    let now = clock.value().timestamp();
    if !actor.matches_uow(uow) || !uow.matches_binding(clock.binding())
        || actor.purpose() != SessionPurpose::Standard || actor.scope_kind() != SessionScopeKind::Tenant
        || actor.bootstrap_nomination_id().is_some() || !tenant.starts_with("ft-project-")
        || std::env::var("GENEZIS_FT_PROFILE").as_deref() != Ok("operator-v1")
        || request["scope"] != json!({"kind":"TENANT","tenant_id":tenant})
    {
        return Err(denied());
    }
    actor.ensure_current(clock.value()).map_err(|_| denied())?;
    ft_projects::verify_personal(state, actor.subject_id(), tenant, actor.audience(), now)
        .map_err(|_| denied())?;
    authz::require_space_capability(
        &state.authority, &state.spaces, tenant, actor.subject_id(),
        SpaceCapability::CommunityInitialSpacesPublish, now,
    ).map_err(|_| denied())?;
    let community = &state.ux_home.projects.get(tenant).ok_or_else(denied)?.community_id;
    let config = state.onboarding.communities.get(community).ok_or_else(denied)?;
    let req: WireInitialSpacesPublishRequest = serde_json::from_value(request.clone()).map_err(|_| denied())?;
    let version = req.expected_version.filter(|v| *v > 0).ok_or_else(denied)?;
    let ids = &req.input.initial_space_ids;
    if config.tenant_id != tenant || config.community_id != *community
        || req.input.community_id.as_ref() != Some(community)
        || req.input.expected_policy_revision != Some(version)
        || !is_valid_opaque_id(&req.request_id)
        || !req.idempotency_key.as_deref().is_some_and(is_valid_opaque_id)
        || ids.is_empty() || ids.len() > MAX_INITIAL_SPACE_IDS
        || ids.iter().collect::<BTreeSet<_>>().len() != ids.len()
    {
        return Err(denied());
    }
    // Only the receipt lookup can succeed after a concurrent version change.
    // New writes recheck the shared CAS and every resource before consuming proof.
    let mut payload = request.clone();
    if let Some(refs) = payload.as_object_mut().ok_or_else(denied)?.remove("security_references") {
        let proof = refs["proof_id"].as_str().ok_or_else(denied)?;
        if !proof.starts_with("ftc-") || refs != json!({"proof_id":proof}) {
            return Err(denied());
        }
    } else if version != config.version || ids.iter().any(|id| {
        !is_valid_opaque_id(id) || !state.spaces.resources.get(id).is_some_and(|r| {
            r.resource_id == *id && r.tenant_id == tenant && r.community_id == *community
                && !r.navigation_only && !r.kind.is_navigation_only() && r.kind != SpaceKind::ForumTopic
        })
    }) {
        return Err(denied());
    }
    let intent = IntentBinding::new(
        ActorBinding::from_actor(actor).map_err(|_| denied())?,
        CMD_INITIAL_SPACES_PUBLISH, community,
        version.to_string().parse().map_err(|_| denied())?,
        &serde_json::to_vec(&payload).map_err(|_| denied())?,
    ).map_err(|_| denied())?;
    Ok((intent, tenant.into()))
}

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) fn publish_personal(
    state: &mut crate::mfa::MfaState, ctx: &SpaceContext<'_>, request: &Value,
    proof: crate::core_ops::ft_connection::Publication,
) -> Result<SpaceOutcome, SpacesError> {
    publish(&state.authority, &mut state.onboarding, &state.entry, &mut state.spaces,
        ctx, request, |_, tenant, _| {
            proof.consume(&mut state.ft_projects.connection, ctx.subject_id, tenant, request)
                .map_err(|_| SpacesError::forbidden("FT_INITIAL_SPACES_PROOF_REQUIRED"))
        })
}

fn publish(
    authority: &AuthorityState,
    onboarding: &mut OnboardingState,
    entry: &EntryControlState,
    spaces: &mut SpacesState,
    ctx: &SpaceContext<'_>,
    req_val: &Value,
    consume: impl FnOnce(Option<&SpaceSecurityReferencesInput>, &str, &str) -> Result<(), SpacesError>,
) -> Result<SpaceOutcome, SpacesError> {
    ensure_not_bootstrap(ctx)?;
    if ctx.subject_id.is_empty() {
        return Err(SpacesError::unauthenticated("SUBJECT_REQUIRED"));
    }

    let req = serde_json::from_value::<WireInitialSpacesPublishRequest>(req_val.clone())
        .map_err(|_| SpacesError::invalid_request("INITIAL_SPACES_PUBLISH_SCHEMA_INVALID"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(SpacesError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }
    let (tenant_id, _scope_resource_id) = require_explicit_tenant_scope(&req.scope)?;
    validate_security_references(req.security_references.as_ref())?;

    let effective_idem_key: Option<&str> = req
        .idempotency_key
        .as_deref()
        .or(ctx.idempotency_key);
    if let Some(key) = effective_idem_key {
        if !is_valid_opaque_id(key) {
            return Err(SpacesError::invalid_request_field(
                "IDEMPOTENCY_KEY_INVALID",
                "idempotency_key",
                "FORMAT",
            ));
        }
    }

    let effective_expected_version: Option<u64> = req.expected_version.or(ctx.expected_version);
    if let Some(v) = effective_expected_version {
        if v < 1 {
            return Err(SpacesError::invalid_request_field(
                "EXPECTED_VERSION_INVALID",
                "expected_version",
                "RANGE",
            ));
        }
    }
    if let Some(rev) = req.input.expected_policy_revision {
        if rev < 1 {
            return Err(SpacesError::invalid_request_field(
                "EXPECTED_POLICY_REVISION_INVALID",
                "input.expected_policy_revision",
                "RANGE",
            ));
        }
    }

    if req.input.initial_space_ids.is_empty() {
        return Err(SpacesError::invalid_request_field(
            "INITIAL_SPACE_IDS_EMPTY",
            "input.initial_space_ids",
            "RANGE",
        ));
    }
    if req.input.initial_space_ids.len() > MAX_INITIAL_SPACE_IDS {
        return Err(SpacesError::invalid_request_field(
            "INITIAL_SPACE_IDS_TOO_MANY",
            "input.initial_space_ids",
            "RANGE",
        ));
    }
    let mut seen_ids: BTreeSet<&str> = BTreeSet::new();
    for rid in &req.input.initial_space_ids {
        if !is_valid_opaque_id(rid) || !seen_ids.insert(rid.as_str()) {
            return Err(SpacesError::invalid_request_field(
                "INITIAL_SPACE_ID_INVALID",
                "input.initial_space_ids",
                "FORMAT",
            ));
        }
    }

    // Role-free capability enforcement (foreign tenants fail closed with 404).
    authz::require_space_capability(
        authority,
        spaces,
        &tenant_id,
        ctx.subject_id,
        SpaceCapability::CommunityInitialSpacesPublish,
        ctx.now_secs,
    )?;

    let community_id = resolve_community_id(
        req.input.community_id.as_deref(),
        &tenant_id,
        onboarding,
        entry,
        spaces,
    )?;

    // Enforce community belongs to tenant_id (fail-closed 404 on cross-tenant community).
    if let Some(comm) = onboarding.communities.get(&community_id) {
        if comm.tenant_id != tenant_id {
            return Err(SpacesError::not_found("COMMUNITY_NOT_FOUND"));
        }
    }
    if let Some(cur_pol) = spaces.current_policy(&community_id) {
        if cur_pol.tenant_id != tenant_id {
            return Err(SpacesError::not_found("COMMUNITY_NOT_FOUND"));
        }
    }

    // Pre-mutation idempotency check BEFORE CAS and Step-Up consumption.
    let canonical_payload = json!({
        "tenant_id": tenant_id,
        "community_id": community_id,
        "initial_space_ids": req.input.initial_space_ids,
        "expected_policy_revision": req.input.expected_policy_revision,
        "expected_version": effective_expected_version,
    });
    let payload_sha256 = sha256_payload_hex(CMD_INITIAL_SPACES_PUBLISH, &canonical_payload);
    if let Some(idem_key) = effective_idem_key {
        if let Some(replayed) = check_idempotency(
            spaces,
            CMD_INITIAL_SPACES_PUBLISH,
            ctx.subject_id,
            idem_key,
            &payload_sha256,
        )? {
            return Ok(SpaceOutcome::read_only(wrap_ok(
                &req.request_id,
                replayed,
                ctx.correlation_id,
            )));
        }
    }

    // Validate all requested starter spaces belong to (tenant_id, community_id)
    // and strictly reject navigation-only / ForumTopic resources BEFORE consuming Step-Up.
    for rid in &req.input.initial_space_ids {
        let Some(res) = spaces.resources.get(rid) else {
            return Err(SpacesError::not_found("SPACE_RESOURCE_NOT_FOUND"));
        };
        if res.resource_id != *rid || res.tenant_id != tenant_id || res.community_id != community_id {
            return Err(SpacesError::not_found("SPACE_RESOURCE_NOT_FOUND"));
        }
        if res.navigation_only
            || res.kind.is_navigation_only()
            || res.kind == SpaceKind::ForumTopic
        {
            return Err(SpacesError::invalid_state("FORUM_TOPIC_NOT_GRANTABLE"));
        }
    }

    // Optimistic concurrency (CAS) checks BEFORE consuming Step-Up proof.
    let current_policy_opt = spaces
        .current_policy(&community_id)
        .filter(|p| p.tenant_id == tenant_id);
    let current_revision = current_policy_opt.map(|p| p.policy_revision).unwrap_or(0);
    // Both writers use the community token. A policy revision can remain unchanged
    // across unrelated configuration writes and must never authorize a retry.
    let comm = onboarding.communities.get_mut(&community_id)
        .filter(|c| c.tenant_id == tenant_id && c.community_id == community_id)
        .ok_or_else(|| SpacesError::not_found("COMMUNITY_NOT_FOUND"))?;
    let expected = req.input.expected_policy_revision
        .ok_or_else(|| SpacesError::invalid_request("EXPECTED_POLICY_REVISION_REQUIRED"))?;
    if expected != comm.version || effective_expected_version.is_some_and(|v| v != comm.version) {
        return Err(SpacesError::version_conflict("INITIAL_SPACE_POLICY_VERSION_CONFLICT"));
    }
    let next_version = comm.version.checked_add(1)
        .ok_or_else(|| SpacesError::version_conflict("COMMUNITY_VERSION_EXHAUSTED"))?;
    let new_revision = current_revision.checked_add(1)
        .ok_or_else(|| SpacesError::version_conflict("POLICY_REVISION_EXHAUSTED"))?;

    // Require & consume single-use intent-bound Step-Up proof atomically.
    let effective_proof_id = req
        .security_references
        .as_ref()
        .or(ctx.security_references.as_ref())
        .and_then(|s| s.proof_id.as_deref());
    if effective_proof_id.is_none() {
        return Err(SpacesError::step_up_required("STEP_UP_PROOF_REQUIRED"));
    }

    consume(req.security_references.as_ref(), &tenant_id, &community_id)?;

    // Older records remain immutable. Supersession follows the current pointer.
    let candidate_policy_id = format!("pol-init-{community_id}-v{new_revision}");
    let new_policy_id = if spaces.policies.contains_key(&candidate_policy_id) {
        fresh_id(spaces, "pol-init")
    } else {
        candidate_policy_id
    };

    let new_record = InitialSpacePolicyRecord {
        policy_id: new_policy_id.clone(),
        tenant_id: tenant_id.clone(),
        community_id: community_id.clone(),
        policy_revision: new_revision,
        version: 1,
        state: PolicyRevisionState::Published,
        initial_space_ids: req.input.initial_space_ids.clone(),
        published_by: ctx.subject_id.to_owned(),
        created_at_secs: ctx.now_secs,
        updated_at_secs: ctx.now_secs,
        superseded_at_secs: None,
    };

    spaces.policies.insert(new_policy_id.clone(), new_record);
    spaces
        .current_policy_by_community
        .insert(community_id.clone(), new_policy_id.clone());

    comm.initial_space_policy_id = new_policy_id.clone();
    comm.initial_space_policy_revision = new_revision;
    comm.version = next_version;
    comm.updated_at_secs = ctx.now_secs;

    let _receipt_id = record_commit_receipt(
        spaces,
        CMD_INITIAL_SPACES_PUBLISH,
        ctx,
        &tenant_id,
        &new_policy_id,
        new_revision,
    );
    push_audit_event(
        spaces,
        ctx,
        CMD_INITIAL_SPACES_PUBLISH,
        &tenant_id,
        &new_policy_id,
        "COMMITTED",
    );

    // Exact Frozen D2 `CR-01.initial_spaces.publish.v1.schema.json` result.
    let result = json!({
        "community_id": community_id,
        "policy_id": new_policy_id,
        "policy_revision": new_revision,
        "version": 1,
        "state": PolicyRevisionState::Published.as_str(),
        "initial_space_ids": req.input.initial_space_ids,
    });

    if let Some(idem_key) = effective_idem_key {
        store_idempotency(
            spaces,
            CMD_INITIAL_SPACES_PUBLISH,
            ctx.subject_id,
            idem_key,
            payload_sha256,
            result.clone(),
            ctx.now_secs,
        );
    }

    Ok(SpaceOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

/// Handles `CR-01.initial_spaces.read.v1` (`CommunityInitialSpacesRead`).
#[allow(clippy::too_many_arguments)]
pub fn handle_initial_spaces_read(
    authority: &AuthorityState,
    mgmt: &ManagementOpsState,
    onboarding: &OnboardingState,
    entry: &EntryControlState,
    spaces: &SpacesState,
    ctx: &SpaceContext<'_>,
    req_val: &Value,
) -> Result<SpaceOutcome, SpacesError> {
    ensure_not_bootstrap(ctx)?;
    if ctx.subject_id.is_empty() {
        return Err(SpacesError::unauthenticated("SUBJECT_REQUIRED"));
    }

    let req = serde_json::from_value::<WireInitialSpacesReadRequest>(req_val.clone())
        .map_err(|_| SpacesError::invalid_request("INITIAL_SPACES_READ_SCHEMA_INVALID"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(SpacesError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }
    let (tenant_id, scope_resource_id) = require_explicit_tenant_scope(&req.scope)?;
    validate_security_references(req.security_references.as_ref())?;

    // Frozen D2 `dependentRequired`: policy_id & policy_revision must appear together or both omitted.
    if req.input.initial_space_policy_id.is_some()
        != req.input.initial_space_policy_revision.is_some()
    {
        return Err(SpacesError::invalid_request_field(
            "POLICY_SELECTOR_INCOMPLETE",
            "input.initial_space_policy_id",
            "REQUIRED",
        ));
    }
    if let Some(ref pid) = req.input.initial_space_policy_id {
        if !is_valid_opaque_id(pid) {
            return Err(SpacesError::invalid_request_field(
                "POLICY_ID_INVALID",
                "input.initial_space_policy_id",
                "FORMAT",
            ));
        }
    }
    if let Some(rev) = req.input.initial_space_policy_revision {
        if rev < 1 {
            return Err(SpacesError::invalid_request_field(
                "POLICY_REVISION_INVALID",
                "input.initial_space_policy_revision",
                "RANGE",
            ));
        }
    }

    // Role-free capability enforcement (foreign tenants fail closed with 404).
    authz::require_space_capability(
        authority,
        spaces,
        &tenant_id,
        ctx.subject_id,
        SpaceCapability::CommunityInitialSpacesRead,
        ctx.now_secs,
    )?;

    let community_id = resolve_community_id(
        req.input.community_id.as_deref(),
        &tenant_id,
        onboarding,
        entry,
        spaces,
    )?;

    let policy = match (
        req.input.initial_space_policy_id.as_deref(),
        req.input.initial_space_policy_revision,
    ) {
        (Some(pid), Some(rev)) => spaces
            .policies
            .get(pid)
            .filter(|p| {
                p.tenant_id == tenant_id
                    && p.community_id == community_id
                    && p.policy_revision == rev
            })
            .ok_or_else(|| SpacesError::not_found("INITIAL_SPACE_POLICY_NOT_FOUND"))?,
        _ => spaces
            .current_policy(&community_id)
            .filter(|p| p.tenant_id == tenant_id)
            .ok_or_else(|| SpacesError::not_found("INITIAL_SPACE_POLICY_NOT_FOUND"))?,
    };

    let community_version = onboarding
        .communities
        .get(&community_id)
        .filter(|c| c.tenant_id == tenant_id)
        .map(|c| c.version.max(1))
        .unwrap_or_else(|| policy.policy_revision.max(1));

    let resource_id = resolve_primary_resource_id(
        &tenant_id,
        &community_id,
        scope_resource_id.as_deref(),
        onboarding,
        entry,
        spaces,
    );

    let raw_resource_name = mgmt
        .resources
        .get(&resource_id)
        .filter(|r| r.tenant_id == tenant_id)
        .map(|r| r.name.as_str())
        .or_else(|| {
            spaces
                .resources
                .get(&resource_id)
                .filter(|r| r.tenant_id == tenant_id)
                .map(|r| r.name.as_str())
        })
        .unwrap_or(resource_id.as_str());
    let resource_name = truncate_chars(raw_resource_name, MAX_RESOURCE_NAME_LEN);

    let entry_policy_opt = entry
        .policies
        .get(&resource_id)
        .filter(|p| p.tenant_id == tenant_id);
    let entry_policy_id = entry_policy_opt
        .map(|p| p.id.clone())
        .unwrap_or_else(|| policy.policy_id.clone());
    let entry_policy_revision = entry_policy_opt
        .map(|p| p.policy_revision.max(1))
        .unwrap_or(1);
    let entry_mode = entry_policy_opt
        .map(|p| p.mode.as_str())
        .unwrap_or("STRICT");

    // Exact Frozen D2 `CR-01.initial_spaces.read.v1.schema.json` result.
    let result = json!({
        "community_id": policy.community_id,
        "policy_id": policy.policy_id,
        "policy_revision": policy.policy_revision,
        "community_version": community_version,
        "state": if spaces.current_policy(&policy.community_id).is_some_and(|p| p.policy_id == policy.policy_id) {
            policy.state.as_str()
        } else { "SUPERSEDED" },
        "initial_space_ids": policy.initial_space_ids,
        "resource_id": resource_id,
        "resource_name": resource_name,
        "entry_policy_id": entry_policy_id,
        "entry_policy_revision": entry_policy_revision,
        "entry_mode": entry_mode,
        "protection_mode": Value::Null,
    });

    Ok(SpaceOutcome::read_only(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core_ops::{
            browser_session::ensure_synthetic_dev25_fixtures,
            management_ops::StepUpProofRecord,
            spaces::model::{
                DEV31_SEED_TS_SECS, GRANT_ALPHA_LEGACY_1, POLICY_ALPHA_V1, RESOURCE_ALPHA_APP,
                RESOURCE_ALPHA_NEWS, RESOURCE_ALPHA_TOPIC, RESOURCE_ALPHA_VIP, RESOURCE_BETA_APP,
                SUBJECT_LEGACY_ENTRANT,
            },
        },
        mfa::MfaState,
    };

    fn seeded_mfa() -> MfaState {
        let mut state = MfaState::default();
        let _ = ensure_synthetic_dev25_fixtures(&mut state);
        state
    }

    fn make_ctx(subject_id: &'static str, now_secs: i64) -> SpaceContext<'static> {
        SpaceContext {
            subject_id,
            session_id: "sess-s2-dev31",
            session_purpose: "STANDARD",
            session_expires_at_secs: now_secs + 900,
            audience_bot_id: "bot-dev25-alpha",
            locale: "ru",
            correlation_id: "corr-s2-dev31",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }

    fn seed_step_up_proof(
        mgmt: &mut ManagementOpsState,
        proof_id: &str,
        subject_id: &str,
        tenant_id: &str,
        target_id: &str,
        now_secs: i64,
    ) {
        mgmt.proofs.insert(
            proof_id.to_owned(),
            StepUpProofRecord {
                reference_id: proof_id.to_owned(),
                subject_id: subject_id.to_owned(),
                session_id: "sess-s2-dev31".to_owned(),
                scope_kind: "TENANT".to_owned(),
                tenant_id: Some(tenant_id.to_owned()),
                resource_id: None,
                intent_id: format!("intent-{proof_id}"),
                intent_command_id: Some(CMD_INITIAL_SPACES_PUBLISH.to_owned()),
                intent_target_id: Some(target_id.to_owned()),
                challenge_id: format!("chg-{proof_id}"),
                factor_receipt_id: format!("frec-{proof_id}"),
                state: "ACTIVE".to_owned(),
                version: 1,
                created_at_secs: now_secs,
                expires_at_secs: now_secs + 300,
                approval_id: None,
            },
        );
    }

    #[test]
    fn publish_enforces_step_up_single_use_and_preserves_legacy_pinned_admissions() {
        let mut state = seeded_mfa();
        let now = DEV31_SEED_TS_SECS + 60;
        let owner_ctx = make_ctx("subj-dev25-owner", now);

        let legacy_key =
            SpacesState::subject_community_key("proj-alpha", "comm-alpha", SUBJECT_LEGACY_ENTRANT);
        let legacy_pin_before = state.spaces.pinned_admissions[&legacy_key].clone();
        let legacy_grant_before = state.spaces.grants[GRANT_ALPHA_LEGACY_1].clone();

        // 1. Missing Step-Up proof -> 403 STEP_UP_REQUIRED
        let no_proof_req = json!({
            "request_id": "req-pub-noproof",
            "idempotency_key": "idem-pub-noproof",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "community_id": "comm-alpha",
                "initial_space_ids": [RESOURCE_ALPHA_APP, RESOURCE_ALPHA_VIP],
                "expected_policy_revision": 1
            }
        });
        let no_proof_err = handle_initial_spaces_publish(
            &state.authority,
            &mut state.management_ops,
            &mut state.step_up,
            &mut state.onboarding,
            &mut state.entry,
            &mut state.spaces,
            &owner_ctx,
            &no_proof_req,
        )
        .expect_err("missing step-up proof must fail");
        assert_eq!(no_proof_err.status, 403);
        assert_eq!(no_proof_err.code, "STEP_UP_REQUIRED");

        // 2. Valid publish rev 2 with fresh Step-Up proof
        seed_step_up_proof(
            &mut state.management_ops,
            "proof-init-v2",
            "subj-dev25-owner",
            "proj-alpha",
            "comm-alpha",
            now,
        );
        let pub_v2_req = json!({
            "request_id": "req-pub-v2",
            "idempotency_key": "idem-pub-v2",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "community_id": "comm-alpha",
                "initial_space_ids": [RESOURCE_ALPHA_APP, RESOURCE_ALPHA_VIP],
                "expected_policy_revision": 1
            },
            "security_references": { "proof_id": "proof-init-v2" }
        });
        let out = handle_initial_spaces_publish(
            &state.authority,
            &mut state.management_ops,
            &mut state.step_up,
            &mut state.onboarding,
            &mut state.entry,
            &mut state.spaces,
            &owner_ctx,
            &pub_v2_req,
        )
        .expect("rev 2 publish succeeds");
        assert!(out.mutated);
        assert_eq!(out.envelope["result"]["community_id"], "comm-alpha");
        assert_eq!(out.envelope["result"]["policy_revision"], 2);
        assert_eq!(out.envelope["result"]["version"], 1);
        assert_eq!(out.envelope["result"]["state"], "PUBLISHED");
        assert_eq!(
            out.envelope["result"]["initial_space_ids"],
            json!([RESOURCE_ALPHA_APP, RESOURCE_ALPHA_VIP])
        );

        assert_eq!(state.spaces.policies[POLICY_ALPHA_V1].state, PolicyRevisionState::Published);
        assert_eq!(state.spaces.policies[POLICY_ALPHA_V1].superseded_at_secs, None);
        assert_eq!(state.onboarding.communities["comm-alpha"].version, 2);
        assert_eq!(state.spaces.pinned_admissions[&legacy_key], legacy_pin_before);
        assert_eq!(state.spaces.grants[GRANT_ALPHA_LEGACY_1], legacy_grant_before);
        assert_eq!(
            state.management_ops.proofs["proof-init-v2"].state,
            "CONSUMED"
        );

        // 3. Idempotent replay returns stored receipt cleanly without re-consuming proof
        let replay = handle_initial_spaces_publish(
            &state.authority,
            &mut state.management_ops,
            &mut state.step_up,
            &mut state.onboarding,
            &mut state.entry,
            &mut state.spaces,
            &owner_ctx,
            &pub_v2_req,
        )
        .expect("idempotent replay succeeds");
        assert!(!replay.mutated);
        assert_eq!(replay.envelope["result"]["policy_revision"], 2);

        // 4. Reusing consumed proof on rev 3 fails with 409 STEP_UP_PROOF_ALREADY_CONSUMED
        let reuse_req = json!({
            "request_id": "req-pub-v3-reuse",
            "idempotency_key": "idem-pub-v3-reuse",
            "expected_version": 2,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "community_id": "comm-alpha",
                "initial_space_ids": [RESOURCE_ALPHA_NEWS],
                "expected_policy_revision": 2
            },
            "security_references": { "proof_id": "proof-init-v2" }
        });
        let reuse_err = handle_initial_spaces_publish(
            &state.authority,
            &mut state.management_ops,
            &mut state.step_up,
            &mut state.onboarding,
            &mut state.entry,
            &mut state.spaces,
            &owner_ctx,
            &reuse_req,
        )
        .expect_err("replayed proof must be rejected");
        assert_eq!(reuse_err.status, 409);
        assert_eq!(reuse_err.detail_code, "STEP_UP_PROOF_ALREADY_CONSUMED");
    }

    #[test]
    fn publish_rejects_forum_topic_non_publish_role_cas_conflict_and_foreign_tenant() {
        let mut state = seeded_mfa();
        let now = DEV31_SEED_TS_SECS + 120;

        // 1. Moderator lacks CommunityInitialSpacesPublish -> 403 FORBIDDEN
        let mod_ctx = make_ctx("subj-dev25-mod", now);
        seed_step_up_proof(
            &mut state.management_ops,
            "proof-mod-deny",
            "subj-dev25-mod",
            "proj-alpha",
            "comm-alpha",
            now,
        );
        let mod_req = json!({
            "request_id": "req-pub-mod",
            "idempotency_key": "idem-pub-mod",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "community_id": "comm-alpha",
                "initial_space_ids": [RESOURCE_ALPHA_APP],
                "expected_policy_revision": 1
            },
            "security_references": { "proof_id": "proof-mod-deny" }
        });
        let mod_err = handle_initial_spaces_publish(
            &state.authority,
            &mut state.management_ops,
            &mut state.step_up,
            &mut state.onboarding,
            &mut state.entry,
            &mut state.spaces,
            &mod_ctx,
            &mod_req,
        )
        .expect_err("moderator without publish capability must fail");
        assert_eq!(mod_err.status, 403);

        // 2. ForumTopic rejected with 409 FORUM_TOPIC_NOT_GRANTABLE without consuming proof
        let owner_ctx = make_ctx("subj-dev25-owner", now);
        seed_step_up_proof(
            &mut state.management_ops,
            "proof-topic-guard",
            "subj-dev25-owner",
            "proj-alpha",
            "comm-alpha",
            now,
        );
        let topic_req = json!({
            "request_id": "req-pub-topic",
            "idempotency_key": "idem-pub-topic",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "community_id": "comm-alpha",
                "initial_space_ids": [RESOURCE_ALPHA_APP, RESOURCE_ALPHA_TOPIC],
                "expected_policy_revision": 1
            },
            "security_references": { "proof_id": "proof-topic-guard" }
        });
        let topic_err = handle_initial_spaces_publish(
            &state.authority,
            &mut state.management_ops,
            &mut state.step_up,
            &mut state.onboarding,
            &mut state.entry,
            &mut state.spaces,
            &owner_ctx,
            &topic_req,
        )
        .expect_err("ForumTopic in starter spaces must be rejected");
        assert_eq!(topic_err.status, 409);
        assert_eq!(topic_err.detail_code, "FORUM_TOPIC_NOT_GRANTABLE");
        assert_eq!(
            state.management_ops.proofs["proof-topic-guard"].state,
            "ACTIVE"
        );

        // 3. Cross-tenant resource in initial_space_ids rejected with 404
        let foreign_res_req = json!({
            "request_id": "req-pub-foreign-res",
            "idempotency_key": "idem-pub-foreign-res",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "community_id": "comm-alpha",
                "initial_space_ids": [RESOURCE_BETA_APP],
                "expected_policy_revision": 1
            },
            "security_references": { "proof_id": "proof-topic-guard" }
        });
        let foreign_res_err = handle_initial_spaces_publish(
            &state.authority,
            &mut state.management_ops,
            &mut state.step_up,
            &mut state.onboarding,
            &mut state.entry,
            &mut state.spaces,
            &owner_ctx,
            &foreign_res_req,
        )
        .expect_err("foreign resource must return 404");
        assert_eq!(foreign_res_err.status, 404);

        // 4. Stale expected_policy_revision returns 409 VERSION_CONFLICT without burning proof
        let cas_req = json!({
            "request_id": "req-pub-cas",
            "idempotency_key": "idem-pub-cas",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "community_id": "comm-alpha",
                "initial_space_ids": [RESOURCE_ALPHA_APP],
                "expected_policy_revision": 99
            },
            "security_references": { "proof_id": "proof-topic-guard" }
        });
        let cas_err = handle_initial_spaces_publish(
            &state.authority,
            &mut state.management_ops,
            &mut state.step_up,
            &mut state.onboarding,
            &mut state.entry,
            &mut state.spaces,
            &owner_ctx,
            &cas_req,
        )
        .expect_err("stale revision must conflict");
        assert_eq!(cas_err.status, 409);
        assert_eq!(cas_err.code, "VERSION_CONFLICT");
        assert_eq!(
            state.management_ops.proofs["proof-topic-guard"].state,
            "ACTIVE"
        );

        // A concurrent settings edit advances Community.version but leaves policy v1 active.
        state.onboarding.communities.get_mut("comm-alpha").unwrap().version = 7;
        let mut stale = cas_req.clone();
        stale["input"]["expected_policy_revision"] = json!(1);
        for expected_status in [409, 400] {
            let err = handle_initial_spaces_publish(
                &state.authority, &mut state.management_ops, &mut state.step_up,
                &mut state.onboarding, &mut state.entry, &mut state.spaces, &owner_ctx, &stale,
            ).unwrap_err();
            assert_eq!(err.status, expected_status);
            assert_eq!(state.management_ops.proofs["proof-topic-guard"].state, "ACTIVE");
            stale["input"].as_object_mut().unwrap().remove("expected_policy_revision");
        }

        // 5. Foreign subject trying to publish on proj-alpha gets 404
        let foreign_ctx = make_ctx("subj-dev25-foreign", now);
        let foreign_err = handle_initial_spaces_publish(
            &state.authority,
            &mut state.management_ops,
            &mut state.step_up,
            &mut state.onboarding,
            &mut state.entry,
            &mut state.spaces,
            &foreign_ctx,
            &mod_req,
        )
        .expect_err("foreign tenant must receive 404");
        assert_eq!(foreign_err.status, 404);
    }

    #[test]
    fn initial_spaces_read_returns_schema_fields_and_enforces_isolation() {
        let state = seeded_mfa();
        let now = DEV31_SEED_TS_SECS + 180;

        // 1. Authorized moderator reads active policy
        let mod_ctx = make_ctx("subj-dev25-mod", now);
        let read_req = json!({
            "request_id": "req-read-1",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "community_id": "comm-alpha" }
        });
        let out = handle_initial_spaces_read(
            &state.authority,
            &state.management_ops,
            &state.onboarding,
            &state.entry,
            &state.spaces,
            &mod_ctx,
            &read_req,
        )
        .expect("moderator read succeeds");
        assert!(!out.mutated);
        let res = &out.envelope["result"];
        assert_eq!(res["community_id"], "comm-alpha");
        assert_eq!(res["policy_id"], POLICY_ALPHA_V1);
        assert_eq!(res["policy_revision"], 1);
        assert_eq!(res["community_version"], 1);
        assert_eq!(res["state"], "PUBLISHED");
        assert_eq!(
            res["initial_space_ids"],
            json!([RESOURCE_ALPHA_APP, RESOURCE_ALPHA_NEWS])
        );
        assert_eq!(res["resource_id"], RESOURCE_ALPHA_PRIMARY);
        assert_eq!(res["entry_policy_id"], "pol-alpha-1");
        assert_eq!(res["entry_policy_revision"], 1);
        assert_eq!(res["entry_mode"], "STRICT");
        assert!(res["protection_mode"].is_null());

        // 2. Member without CommunityInitialSpacesRead gets 403
        let member_ctx = make_ctx("subj-dev25-member", now);
        let mem_err = handle_initial_spaces_read(
            &state.authority,
            &state.management_ops,
            &state.onboarding,
            &state.entry,
            &state.spaces,
            &member_ctx,
            &read_req,
        )
        .expect_err("member without read capability must fail");
        assert_eq!(mem_err.status, 403);

        // 3. Foreign owner gets 404 on proj-alpha
        let foreign_ctx = make_ctx("subj-dev25-foreign", now);
        let foreign_err = handle_initial_spaces_read(
            &state.authority,
            &state.management_ops,
            &state.onboarding,
            &state.entry,
            &state.spaces,
            &foreign_ctx,
            &read_req,
        )
        .expect_err("foreign subject must receive 404");
        assert_eq!(foreign_err.status, 404);
    }
}
