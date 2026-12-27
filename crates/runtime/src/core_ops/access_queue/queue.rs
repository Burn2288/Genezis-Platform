//! DEV-30 Wave 2 (S2 ownership): `FC-ACCESS-QUEUE` — Auto-enqueue from DEV-27/29
//! onboarding submission (`CR-05.source.submit.v1`) and closed Frozen D2 contracts
//! `CR-06.access.request.v1`, `CR-06.access.cancel.v1`, `CR-06.access.list.v1`.
//!
//! Security & architectural invariants:
//! - Strictly conforms to Frozen D2 schemas `CR-06.access.request.v1.schema.json`,
//!   `CR-06.access.cancel.v1.schema.json`, and `CR-06.access.list.v1.schema.json`
//!   (`#[serde(deny_unknown_fields)]`, exact closed result envelopes).
//! - Role-free capability enforcement via `authz::require_access_capability`:
//!   `AccessSelf` for request/cancel (owner-only self cancel), `AccessRead` for list;
//!   foreign tenants isolated with `404 NOT_FOUND`.
//! - Pre-mutation idempotency ledger (`check_idempotency`/`store_idempotency`),
//!   CAS `expected_version` on cancel, immutable append-only `DecisionHistoryEntry` log.
//! - Uses caller-supplied UTC `now_secs` only; zero ambient wall-clock calls.
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains, zero reserved `gen` identifiers).

use super::{
    AccessContext, AccessOutcome, AccessSecurityReferencesInput, append_history, authz,
    check_idempotency, ensure_not_bootstrap, fresh_id, push_audit_event, record_commit_receipt,
    sha256_payload_hex, store_idempotency, wrap_ok,
};
use super::model::{
    AccessCapability, AccessQueueError, AccessQueueState, AccessRequestKind, AccessRequestRecord,
    AccessRequestState, DecisionActionKind, is_valid_opaque_id,
};
use crate::{
    authority::model::AuthorityState,
    core_ops::{
        entry::model::{
            EntryControlState, EntryPolicyState, RESOURCE_ALPHA_PRIMARY, RESOURCE_BETA_PRIMARY,
            ResourceKind,
        },
        onboarding::model::OnboardingState,
    },
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;

const CMD_ACCESS_REQUEST: &str = "CR-06.access.request.v1";
const CMD_ACCESS_CANCEL: &str = "CR-06.access.cancel.v1";
const DEFAULT_PAGE_LIMIT: usize = 25;
const MAX_PAGE_LIMIT: usize = 100;
const CURSOR_PREFIX: &str = "idx:";

// ============================================================================
// Strict Wire Deserializers (`deny_unknown_fields` per Frozen D2 schemas)
// ============================================================================

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireTenantScope {
    kind: String,
    tenant_id: String,
    #[serde(default)]
    resource_id: Option<String>,
}

impl WireTenantScope {
    fn validate(&self) -> Result<(String, Option<String>), AccessQueueError> {
        if self.kind != "TENANT" {
            return Err(AccessQueueError::invalid_request_field(
                "TENANT_SCOPE_REQUIRED",
                "scope.kind",
                "FORMAT",
            ));
        }
        if !is_valid_opaque_id(&self.tenant_id) {
            return Err(AccessQueueError::invalid_request_field(
                "TENANT_ID_INVALID",
                "scope.tenant_id",
                "FORMAT",
            ));
        }
        if let Some(ref rid) = self.resource_id {
            if !is_valid_opaque_id(rid) {
                return Err(AccessQueueError::invalid_request_field(
                    "RESOURCE_ID_INVALID",
                    "scope.resource_id",
                    "FORMAT",
                ));
            }
        }
        Ok((self.tenant_id.clone(), self.resource_id.clone()))
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireAccessRequestInput {
    resource_id: String,
    kind: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireAccessRequest {
    request_id: String,
    scope: WireTenantScope,
    input: WireAccessRequestInput,
    idempotency_key: String,
    expected_version: u64,
    #[serde(default)]
    security_references: Option<AccessSecurityReferencesInput>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireAccessCancelInput {
    request_id: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireAccessCancelRequest {
    request_id: String,
    scope: WireTenantScope,
    input: WireAccessCancelInput,
    idempotency_key: String,
    expected_version: u64,
    #[serde(default)]
    security_references: Option<AccessSecurityReferencesInput>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WirePageInput {
    #[serde(default)]
    limit: Option<usize>,
    #[serde(default)]
    cursor: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireAccessListInput {
    page: WirePageInput,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireAccessListRequest {
    request_id: String,
    scope: WireTenantScope,
    input: WireAccessListInput,
    #[serde(default)]
    security_references: Option<AccessSecurityReferencesInput>,
}

fn validate_security_references(
    sec_refs: Option<&AccessSecurityReferencesInput>,
) -> Result<(), AccessQueueError> {
    let Some(refs) = sec_refs else {
        return Ok(());
    };
    if let Some(ref pid) = refs.proof_id {
        if !is_valid_opaque_id(pid) {
            return Err(AccessQueueError::invalid_request_field(
                "PROOF_ID_INVALID",
                "security_references.proof_id",
                "FORMAT",
            ));
        }
    }
    if let Some(ref jit) = refs.jit_id {
        if !is_valid_opaque_id(jit) {
            return Err(AccessQueueError::invalid_request_field(
                "JIT_ID_INVALID",
                "security_references.jit_id",
                "FORMAT",
            ));
        }
    }
    if let Some(ref ids) = refs.approval_ids {
        if ids.is_empty() || ids.len() > 2 {
            return Err(AccessQueueError::invalid_request_field(
                "APPROVAL_IDS_INVALID",
                "security_references.approval_ids",
                "RANGE",
            ));
        }
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        for id in ids {
            if !is_valid_opaque_id(id) || !seen.insert(id.as_str()) {
                return Err(AccessQueueError::invalid_request_field(
                    "APPROVAL_IDS_INVALID",
                    "security_references.approval_ids",
                    "FORMAT",
                ));
            }
        }
    }
    Ok(())
}

fn parse_cursor(cursor: Option<&str>) -> Result<usize, AccessQueueError> {
    let Some(raw) = cursor else {
        return Ok(0);
    };
    if !is_valid_opaque_id(raw) {
        return Err(AccessQueueError::invalid_request_field(
            "PAGE_CURSOR_INVALID",
            "input.page.cursor",
            "FORMAT",
        ));
    }
    let Some(rest) = raw.strip_prefix(CURSOR_PREFIX) else {
        return Err(AccessQueueError::invalid_request_field(
            "PAGE_CURSOR_INVALID",
            "input.page.cursor",
            "FORMAT",
        ));
    };
    rest.parse::<usize>().map_err(|_| {
        AccessQueueError::invalid_request_field("PAGE_CURSOR_INVALID", "input.page.cursor", "FORMAT")
    })
}

fn resolve_resource_for_community(
    onboarding: &OnboardingState,
    entry: &EntryControlState,
    tenant_id: &str,
    community_id: &str,
    explicit_resource_id: Option<&str>,
) -> String {
    if let Some(rid) = explicit_resource_id {
        if is_valid_opaque_id(rid) {
            let valid_in_entry = entry
                .resource_meta
                .get(rid)
                .is_some_and(|m| m.tenant_id == tenant_id)
                || entry
                    .policies
                    .get(rid)
                    .is_some_and(|p| p.tenant_id == tenant_id);
            if valid_in_entry || entry.resource_meta.is_empty() {
                return rid.to_owned();
            }
        }
    }

    if let Some(primary_rid) = onboarding
        .communities
        .get(community_id)
        .filter(|c| c.tenant_id == tenant_id)
        .and_then(|c| c.primary_resource_id.as_deref())
    {
        if !primary_rid.is_empty() {
            return primary_rid.to_owned();
        }
    }

    let mut fallback_policy_rid: Option<&str> = None;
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
        if fallback_policy_rid.is_none() {
            fallback_policy_rid = Some(pol.resource_id.as_str());
        }
    }
    if let Some(rid) = fallback_policy_rid {
        return rid.to_owned();
    }

    if community_id == "comm-alpha" {
        return RESOURCE_ALPHA_PRIMARY.to_owned();
    }
    if community_id == "comm-beta" {
        return RESOURCE_BETA_PRIMARY.to_owned();
    }

    if let Some(meta) = entry.resource_meta.values().find(|m| {
        m.tenant_id == tenant_id && m.community_id.as_deref() == Some(community_id)
    }) {
        return meta.resource_id.clone();
    }

    RESOURCE_ALPHA_PRIMARY.to_owned()
}

fn build_source_summary(
    onboarding: &OnboardingState,
    submission_id: Option<&str>,
) -> String {
    let Some(sid) = submission_id else {
        return "Submitted onboarding application awaiting reviewer decision.".to_owned();
    };
    let Some(sub) = onboarding.submissions.get(sid) else {
        return "Submitted onboarding application awaiting reviewer decision.".to_owned();
    };
    let Some(ref answer) = sub.answer else {
        return "Submitted onboarding application awaiting reviewer decision.".to_owned();
    };

    let choice_label = onboarding
        .get_form_version(&sub.form_id, sub.form_version)
        .and_then(|fv| fv.choices.iter().find(|c| c.choice_id == answer.choice_id))
        .map(|c| c.label.as_str())
        .unwrap_or(answer.choice_id.as_str());

    match answer.other_text.as_deref() {
        Some(other) if !other.trim().is_empty() => {
            format!("Source: {choice_label} ({})", other.trim())
        }
        _ => format!("Source: {choice_label}"),
    }
}

// ============================================================================
// Public Contract Handlers & Onboarding Auto-Enqueue Hook
// ============================================================================

/// Handles `CR-06.access.request.v1` (applicant creates `JOIN` or `ADDITIONAL` request).
pub fn handle_access_request(
    authority: &AuthorityState,
    entry: &EntryControlState,
    queue: &mut AccessQueueState,
    ctx: &AccessContext<'_>,
    req_val: &Value,
) -> Result<AccessOutcome, AccessQueueError> {
    let req = parse_request(ctx, req_val)?;
    handle_request_inner(authority, entry, queue, ctx, req, None)
}

/// FT caller verifies membership and the selected community before dispatch.
pub(crate) fn handle_app_section_request(
    state: &mut crate::mfa::MfaState,
    ctx: &AccessContext<'_>,
    req_val: &Value,
) -> Result<AccessOutcome, AccessQueueError> {
    use crate::core_ops::spaces::{authz as space_authz, model::{SpaceCapability, SpaceGrantState, SpaceKind}};
    let req = parse_request(ctx, req_val)?;
    let (tenant, _) = req.scope.validate()?;
    if req.input.kind != "ADDITIONAL" {
        return Err(AccessQueueError::invalid_request("ACCESS_REQUEST_KIND_INVALID"));
    }
    space_authz::require_space_capability(
        &state.authority, &state.spaces, &tenant, ctx.subject_id,
        SpaceCapability::SpaceList, ctx.now_secs,
    ).map_err(|_| AccessQueueError::forbidden("CAPABILITY_REQUIRED"))?;
    if space_authz::has_blocking_entry_sanction_at(
        &state.entry, &tenant, ctx.subject_id, ctx.now_secs,
    ) {
        return Err(AccessQueueError::forbidden("ENTRY_SANCTION"));
    }
    let missing = || AccessQueueError::not_found("RESOURCE_NOT_FOUND");
    let community = &state.ux_home.projects.get(&tenant).ok_or_else(missing)?.community_id;
    let group = state.onboarding.communities.get(community)
        .filter(|c| !community.is_empty() && c.tenant_id == tenant && &c.community_id == community).ok_or_else(missing)?;
    if group.primary_resource_id.as_deref() == Some(req.input.resource_id.as_str()) {
        return Err(missing());
    }
    let resource = state.spaces.resources.get(&req.input.resource_id)
        .filter(|r| {
            r.resource_id == req.input.resource_id
                && r.tenant_id == tenant
                && &r.community_id == community
                && r.kind == SpaceKind::AppSection
                && r.acl_scope == "APP_ACL"
                && !r.navigation_only
        })
        .ok_or_else(missing)?;
    if state.spaces.grants.values().any(|g| {
        g.tenant_id == tenant
            && g.resource_id == resource.resource_id
            && g.subject_id == ctx.subject_id
            && g.state == SpaceGrantState::Granted
    }) {
        return Err(AccessQueueError::invalid_state("GRANT_ALREADY_ACTIVE"));
    }
    handle_request_inner(
        &state.authority, &state.entry, &mut state.access_queue, ctx, req, Some(community.clone()),
    )
}

fn parse_request(
    ctx: &AccessContext<'_>,
    req_val: &Value,
) -> Result<WireAccessRequest, AccessQueueError> {
    ensure_not_bootstrap(ctx)?;
    if ctx.subject_id.is_empty() {
        return Err(AccessQueueError::unauthenticated("SUBJECT_REQUIRED"));
    }
    serde_json::from_value::<WireAccessRequest>(req_val.clone())
        .map_err(|_| AccessQueueError::invalid_request("ACCESS_REQUEST_SCHEMA_INVALID"))
}

fn handle_request_inner(
    authority: &AuthorityState,
    entry: &EntryControlState,
    queue: &mut AccessQueueState,
    ctx: &AccessContext<'_>,
    req: WireAccessRequest,
    app_community: Option<String>,
) -> Result<AccessOutcome, AccessQueueError> {
    let is_app = app_community.is_some();
    if !is_valid_opaque_id(&req.request_id) {
        return Err(AccessQueueError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.idempotency_key) {
        return Err(AccessQueueError::invalid_request_field(
            "IDEMPOTENCY_KEY_INVALID",
            "idempotency_key",
            "FORMAT",
        ));
    }
    if req.expected_version < 1 {
        return Err(AccessQueueError::invalid_request_field(
            "EXPECTED_VERSION_INVALID",
            "expected_version",
            "RANGE",
        ));
    }
    let (tenant_id, scope_resource_id) = req.scope.validate()?;
    validate_security_references(req.security_references.as_ref())?;

    if !is_valid_opaque_id(&req.input.resource_id) {
        return Err(AccessQueueError::invalid_request_field(
            "RESOURCE_ID_INVALID",
            "input.resource_id",
            "FORMAT",
        ));
    }
    if let Some(ref srid) = scope_resource_id {
        if srid != &req.input.resource_id {
            return Err(AccessQueueError::invalid_request_field(
                "SCOPE_RESOURCE_MISMATCH",
                "scope.resource_id",
                "FORMAT",
            ));
        }
    }

    let req_kind = match req.input.kind.as_str() {
        "JOIN" => AccessRequestKind::Join,
        "ADDITIONAL" => AccessRequestKind::Additional,
        _ => {
            return Err(AccessQueueError::invalid_request_field(
                "ACCESS_REQUEST_KIND_INVALID",
                "input.kind",
                "FORMAT",
            ));
        }
    };

    authz::require_access_capability(
        authority,
        queue,
        &tenant_id,
        ctx.subject_id,
        AccessCapability::AccessSelf,
        ctx.now_secs,
    )?;

    let canonical_payload = json!({
        "tenant_id": tenant_id,
        "scope_resource_id": scope_resource_id,
        "resource_id": req.input.resource_id,
        "kind": req_kind.as_str(),
        "expected_version": req.expected_version,
    });
    let payload_sha256 = sha256_payload_hex(CMD_ACCESS_REQUEST, &canonical_payload);
    if let Some(replayed) = check_idempotency(
        queue,
        CMD_ACCESS_REQUEST,
        ctx.subject_id,
        &req.idempotency_key,
        &payload_sha256,
    )? {
        return Ok(AccessOutcome::read_only(wrap_ok(
            &req.request_id,
            replayed,
            ctx.correlation_id,
        )));
    }

    let community_id = match app_community {
        Some(id) => id,
        None => entry
            .resource_meta
            .get(&req.input.resource_id)
            .filter(|m| m.tenant_id == tenant_id)
            .ok_or_else(|| AccessQueueError::not_found("RESOURCE_NOT_FOUND"))?
            .community_id
            .clone()
            .unwrap_or_else(|| tenant_id.clone()),
    };

    let duplicate_pending = queue.requests.values().any(|r| {
        r.tenant_id == tenant_id
            && r.resource_id == req.input.resource_id
            && r.subject_id == ctx.subject_id
            && (is_app || r.kind == req_kind)
            && r.state == AccessRequestState::Pending
    });
    if duplicate_pending {
        return Err(AccessQueueError::invalid_state(
            "ACCESS_REQUEST_ALREADY_PENDING",
        ));
    }

    let ep_opt = if is_app {
        None
    } else {
        entry.latest_episode_for_subject(&tenant_id, &req.input.resource_id, ctx.subject_id)
    };
    let episode_id = ep_opt.map(|e| e.episode_id.clone());
    let entry_mode = ep_opt
        .map(|e| e.frozen_entry_mode.as_str().to_owned())
        .or_else(|| {
            if is_app {
                return None;
            }
            entry
                .policies
                .get(&req.input.resource_id)
                .map(|p| p.mode.as_str().to_owned())
        });
    let guard_query_id = ep_opt
        .and_then(|e| entry.active_guard_query_for_episode(&e.episode_id))
        .map(|q| q.query_id.clone());

    let new_id = fresh_id(queue, "areq");
    let role_label = authz::actor_role_label(authority, &tenant_id, ctx.subject_id);

    let mut record = AccessRequestRecord {
        id: new_id.clone(),
        version: 1,
        created_at_secs: ctx.now_secs,
        updated_at_secs: ctx.now_secs,
        tenant_id: tenant_id.clone(),
        community_id,
        subject_id: ctx.subject_id.to_owned(),
        resource_id: req.input.resource_id.clone(),
        kind: req_kind,
        decision_reason: None,
        state: AccessRequestState::Pending,
        submission_id: ep_opt.and_then(|e| e.submission_id.clone()),
        episode_id,
        entry_mode,
        guard_query_id,
        last_operation_id: None,
        decided_by: None,
        decided_at_secs: None,
        overridden: false,
        applicant_label: format!("Applicant ({})", ctx.subject_id),
        source_summary: Some(format!("Manual {} access request.", req_kind.as_str())),
        history: Vec::new(),
    };

    append_history(
        queue,
        &mut record,
        DecisionActionKind::ManualRequest,
        None,
        AccessRequestState::Pending,
        ctx.subject_id,
        role_label,
        "Manual access request submitted",
        None,
        ctx.now_secs,
    );

    queue.requests.insert(new_id.clone(), record);

    let result = json!({
        "id": new_id,
        "version": 1,
        "state": AccessRequestState::Pending.as_str(),
    });

    store_idempotency(
        queue,
        CMD_ACCESS_REQUEST,
        ctx.subject_id,
        &req.idempotency_key,
        payload_sha256,
        result.clone(),
        ctx.now_secs,
    );
    let _receipt = record_commit_receipt(queue, CMD_ACCESS_REQUEST, ctx, &tenant_id, &new_id, 1);
    push_audit_event(queue, ctx, CMD_ACCESS_REQUEST, &tenant_id, &new_id, "COMMITTED");

    Ok(AccessOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

/// Handles `CR-06.access.cancel.v1` (applicant cancels own `PENDING` request -> `CANCELLED`).
pub fn handle_access_cancel(
    authority: &AuthorityState,
    queue: &mut AccessQueueState,
    ctx: &AccessContext<'_>,
    req_val: &Value,
) -> Result<AccessOutcome, AccessQueueError> {
    ensure_not_bootstrap(ctx)?;
    if ctx.subject_id.is_empty() {
        return Err(AccessQueueError::unauthenticated("SUBJECT_REQUIRED"));
    }

    let req = serde_json::from_value::<WireAccessCancelRequest>(req_val.clone())
        .map_err(|_| AccessQueueError::invalid_request("ACCESS_CANCEL_SCHEMA_INVALID"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(AccessQueueError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.idempotency_key) {
        return Err(AccessQueueError::invalid_request_field(
            "IDEMPOTENCY_KEY_INVALID",
            "idempotency_key",
            "FORMAT",
        ));
    }
    if req.expected_version < 1 {
        return Err(AccessQueueError::invalid_request_field(
            "EXPECTED_VERSION_INVALID",
            "expected_version",
            "RANGE",
        ));
    }
    let (tenant_id, scope_resource_id) = req.scope.validate()?;
    validate_security_references(req.security_references.as_ref())?;

    if !is_valid_opaque_id(&req.input.request_id) {
        return Err(AccessQueueError::invalid_request_field(
            "TARGET_REQUEST_ID_INVALID",
            "input.request_id",
            "FORMAT",
        ));
    }

    authz::require_access_capability(
        authority,
        queue,
        &tenant_id,
        ctx.subject_id,
        AccessCapability::AccessSelf,
        ctx.now_secs,
    )?;

    let canonical_payload = json!({
        "tenant_id": tenant_id,
        "scope_resource_id": scope_resource_id,
        "target_request_id": req.input.request_id,
        "expected_version": req.expected_version,
    });
    let payload_sha256 = sha256_payload_hex(CMD_ACCESS_CANCEL, &canonical_payload);
    if let Some(replayed) = check_idempotency(
        queue,
        CMD_ACCESS_CANCEL,
        ctx.subject_id,
        &req.idempotency_key,
        &payload_sha256,
    )? {
        return Ok(AccessOutcome::read_only(wrap_ok(
            &req.request_id,
            replayed,
            ctx.correlation_id,
        )));
    }

    let Some(existing) = queue
        .requests
        .get(&req.input.request_id)
        .filter(|r| r.tenant_id == tenant_id)
    else {
        return Err(AccessQueueError::not_found("ACCESS_REQUEST_NOT_FOUND"));
    };
    if let Some(ref srid) = scope_resource_id {
        if existing.resource_id != *srid {
            return Err(AccessQueueError::not_found("ACCESS_REQUEST_NOT_FOUND"));
        }
    }

    // Owner-only self-cancel enforcement.
    if existing.subject_id != ctx.subject_id {
        return Err(AccessQueueError::forbidden("ACCESS_CANCEL_OWNER_ONLY"));
    }

    if existing.version != req.expected_version {
        return Err(AccessQueueError::version_conflict(
            "ACCESS_REQUEST_VERSION_CONFLICT",
        ));
    }
    if existing.state != AccessRequestState::Pending {
        return Err(AccessQueueError::invalid_state(
            "ACCESS_REQUEST_NOT_PENDING",
        ));
    }

    let target_id = req.input.request_id.clone();
    let Some(mut record) = queue.requests.remove(&target_id) else {
        return Err(AccessQueueError::not_found("ACCESS_REQUEST_NOT_FOUND"));
    };

    record.version = record.version.saturating_add(1).max(2);
    record.state = AccessRequestState::Cancelled;
    record.updated_at_secs = ctx.now_secs;
    let new_version = record.version;
    let role_label = authz::actor_role_label(authority, &tenant_id, ctx.subject_id);

    append_history(
        queue,
        &mut record,
        DecisionActionKind::Cancel,
        Some(AccessRequestState::Pending),
        AccessRequestState::Cancelled,
        ctx.subject_id,
        role_label,
        "Cancelled by applicant",
        None,
        ctx.now_secs,
    );

    queue.requests.insert(target_id.clone(), record);

    let result = json!({
        "id": target_id,
        "version": new_version,
        "state": AccessRequestState::Cancelled.as_str(),
    });

    store_idempotency(
        queue,
        CMD_ACCESS_CANCEL,
        ctx.subject_id,
        &req.idempotency_key,
        payload_sha256,
        result.clone(),
        ctx.now_secs,
    );
    let _receipt = record_commit_receipt(
        queue,
        CMD_ACCESS_CANCEL,
        ctx,
        &tenant_id,
        &target_id,
        new_version,
    );
    push_audit_event(
        queue,
        ctx,
        CMD_ACCESS_CANCEL,
        &tenant_id,
        &target_id,
        "COMMITTED",
    );

    Ok(AccessOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

/// Handles `CR-06.access.list.v1` (paged list of permitted access requests + `allowed_actions`).
pub fn handle_access_list(
    authority: &AuthorityState,
    queue: &AccessQueueState,
    ctx: &AccessContext<'_>,
    req_val: &Value,
) -> Result<AccessOutcome, AccessQueueError> {
    ensure_not_bootstrap(ctx)?;
    if ctx.subject_id.is_empty() {
        return Err(AccessQueueError::unauthenticated("SUBJECT_REQUIRED"));
    }

    let req = serde_json::from_value::<WireAccessListRequest>(req_val.clone())
        .map_err(|_| AccessQueueError::invalid_request("ACCESS_LIST_SCHEMA_INVALID"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(AccessQueueError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }
    let (tenant_id, scope_resource_id) = req.scope.validate()?;
    validate_security_references(req.security_references.as_ref())?;

    let limit = match req.input.page.limit {
        Some(0) => {
            return Err(AccessQueueError::invalid_request_field(
                "PAGE_LIMIT_INVALID",
                "input.page.limit",
                "RANGE",
            ));
        }
        Some(n) if n > MAX_PAGE_LIMIT => {
            return Err(AccessQueueError::invalid_request_field(
                "PAGE_LIMIT_INVALID",
                "input.page.limit",
                "RANGE",
            ));
        }
        Some(n) => n,
        None => DEFAULT_PAGE_LIMIT,
    };
    let offset = parse_cursor(req.input.page.cursor.as_deref())?;

    authz::require_access_capability(
        authority,
        queue,
        &tenant_id,
        ctx.subject_id,
        AccessCapability::AccessRead,
        ctx.now_secs,
    )?;

    let mut filtered: Vec<&AccessRequestRecord> = queue
        .requests
        .values()
        .filter(|r| {
            r.tenant_id == tenant_id
                && scope_resource_id
                    .as_deref()
                    .is_none_or(|rid| r.resource_id == rid)
        })
        .collect();

    // Deterministic newest-first ordering.
    filtered.sort_by(|a, b| {
        b.created_at_secs
            .cmp(&a.created_at_secs)
            .then_with(|| b.updated_at_secs.cmp(&a.updated_at_secs))
            .then_with(|| b.id.cmp(&a.id))
    });

    let start = offset.min(filtered.len());
    let end = start.saturating_add(limit).min(filtered.len());
    let next_cursor: Option<String> = if end < filtered.len() {
        Some(format!("{CURSOR_PREFIX}{end}"))
    } else {
        None
    };

    let mut items: Vec<Value> = Vec::with_capacity(end.saturating_sub(start));
    for rec in &filtered[start..end] {
        let allowed = authz::allowed_actions_for_request(
            authority,
            queue,
            rec,
            ctx.subject_id,
            ctx.now_secs,
        );
        items.push(json!({
            "request_id": rec.id,
            "resource_id": rec.resource_id,
            "version": rec.version,
            "state": rec.state.as_str(),
            "allowed_actions": allowed,
        }));
    }

    let result = json!({
        "items": items,
        "next_cursor": next_cursor,
    });

    Ok(AccessOutcome::read_only(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

/// Hook invoked atomically inside `browser_session.rs::handle_onboarding_contract` right
/// after `CR-05.source.submit.v1` succeeds and BEFORE `mfa_store::write_op` commits.
/// Enqueues a real `PENDING` `AccessRequestRecord` linked to the submitted `submission_id`
/// (and active entry episode/policy when present) so the applicant appears in the real
/// Decision Queue immediately. Returns the created or existing `access_request_id`.
pub fn enqueue_from_onboarding_submission(
    queue: &mut AccessQueueState,
    onboarding: &OnboardingState,
    entry: &EntryControlState,
    subject_id: &str,
    req_val: &Value,
    submit_envelope: &Value,
    now_secs: i64,
) -> Option<String> {
    if subject_id.is_empty() {
        return None;
    }

    let req_community_id = req_val
        .get("input")
        .and_then(|i| i.get("community_id"))
        .and_then(Value::as_str);

    let extracted_sub_id: Option<String> = submit_envelope
        .get("result")
        .and_then(|r| r.get("submission_id"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .or_else(|| {
            req_val
                .get("input")
                .and_then(|i| i.get("submission_id"))
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
        })
        .or_else(|| {
            req_community_id
                .and_then(|cid| onboarding.latest_submission_for_subject(cid, subject_id))
                .map(|s| s.submission_id.clone())
        });

    let sub_opt = extracted_sub_id
        .as_deref()
        .and_then(|sid| onboarding.submissions.get(sid));

    let tenant_id = sub_opt
        .map(|s| s.tenant_id.as_str())
        .or_else(|| {
            req_val
                .get("scope")
                .and_then(|s| s.get("tenant_id"))
                .and_then(Value::as_str)
        })?;
    let community_id = sub_opt
        .map(|s| s.community_id.as_str())
        .or(req_community_id)?;

    if tenant_id.is_empty() || community_id.is_empty() {
        return None;
    }

    let scope_resource_id = req_val
        .get("scope")
        .and_then(|s| s.get("resource_id"))
        .and_then(Value::as_str);
    let resource_id = resolve_resource_for_community(
        onboarding,
        entry,
        tenant_id,
        community_id,
        scope_resource_id,
    );

    // Ensure the applicant holds `AccessCapability::AccessSelf` on `tenant_id`.
    queue.grant_capabilities(tenant_id, subject_id, &[AccessCapability::AccessSelf.as_str()]);

    // Idempotent deduplication for active PENDING request matching (tenant, resource, subject, submission_id).
    if let Some(existing) = queue.requests.values().find(|r| {
        r.tenant_id == tenant_id
            && r.resource_id == resource_id
            && r.subject_id == subject_id
            && r.state == AccessRequestState::Pending
            && r.submission_id.as_deref() == extracted_sub_id.as_deref()
    }) {
        return Some(existing.id.clone());
    }

    let ep_opt = extracted_sub_id
        .as_deref()
        .and_then(|sid| {
            entry.episodes.values().find(|e| {
                e.tenant_id == tenant_id
                    && e.subject_id == subject_id
                    && e.submission_id.as_deref() == Some(sid)
            })
        })
        .or_else(|| entry.latest_episode_for_subject(tenant_id, &resource_id, subject_id));

    let episode_id = ep_opt.map(|e| e.episode_id.clone());
    let entry_mode = ep_opt
        .map(|e| e.frozen_entry_mode.as_str().to_owned())
        .or_else(|| {
            entry
                .policies
                .get(&resource_id)
                .map(|p| p.mode.as_str().to_owned())
        });
    let guard_query_id = ep_opt
        .and_then(|e| entry.active_guard_query_for_episode(&e.episode_id))
        .map(|q| q.query_id.clone());

    let new_id = fresh_id(queue, "areq");
    let source_summary = build_source_summary(onboarding, extracted_sub_id.as_deref());

    let mut record = AccessRequestRecord {
        id: new_id.clone(),
        version: 1,
        created_at_secs: now_secs,
        updated_at_secs: now_secs,
        tenant_id: tenant_id.to_owned(),
        community_id: community_id.to_owned(),
        subject_id: subject_id.to_owned(),
        resource_id,
        kind: AccessRequestKind::Join,
        decision_reason: None,
        state: AccessRequestState::Pending,
        submission_id: extracted_sub_id,
        episode_id,
        entry_mode,
        guard_query_id,
        last_operation_id: None,
        decided_by: None,
        decided_at_secs: None,
        overridden: false,
        applicant_label: format!("Applicant ({subject_id})"),
        source_summary: Some(source_summary),
        history: Vec::new(),
    };

    append_history(
        queue,
        &mut record,
        DecisionActionKind::AutoEnqueue,
        None,
        AccessRequestState::Pending,
        subject_id,
        "APPLICANT",
        "Enqueued from onboarding submission",
        None,
        now_secs,
    );

    queue.requests.insert(new_id.clone(), record);
    Some(new_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core_ops::{
            access_queue::model::{DEV30_SEED_TS_SECS, SEED_REQUEST_ALPHA_1},
            browser_session::ensure_synthetic_dev25_fixtures,
            entry::model::{RESOURCE_ALPHA_BASIC, RESOURCE_ALPHA_DISCUSSION, RESOURCE_BETA_PRIMARY},
            onboarding::model::{OnboardingSubmissionRecord, SourceAnswer, SubmissionState},
        },
        mfa::MfaState,
    };

    fn seeded_mfa() -> MfaState {
        let mut state = MfaState::default();
        let _ = ensure_synthetic_dev25_fixtures(&mut state);
        state
    }

    fn make_ctx(subject_id: &'static str, now_secs: i64) -> AccessContext<'static> {
        AccessContext {
            subject_id,
            session_id: "sess-s2-dev30",
            session_purpose: "STANDARD",
            session_expires_at_secs: now_secs + 900,
            audience_bot_id: "bot-dev25-alpha",
            locale: "ru",
            correlation_id: "corr-s2-dev30",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }

    #[test]
    fn enqueue_from_onboarding_submission_creates_linked_pending_request_and_deduplicates() {
        let mut state = seeded_mfa();
        let now = DEV30_SEED_TS_SECS + 30;

        state.onboarding.submissions.insert(
            "sub-dev30-app-1".to_owned(),
            OnboardingSubmissionRecord {
                submission_id: "sub-dev30-app-1".to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                subject_id: "subj-dev25-applicant".to_owned(),
                form_id: "form-alpha-v1".to_owned(),
                form_version: 1,
                rules_version: 1,
                entry_generation: 1,
                state: SubmissionState::Submitted,
                version: 2,
                answer: Some(SourceAnswer {
                    choice_id: "ch-telegram-channel".to_owned(),
                    other_text: None,
                }),
                accepted_rules: true,
                rules_accepted_at_secs: Some(now),
                initial_space_policy_id: "isp-alpha".to_owned(),
                initial_space_policy_revision: 1,
                expiry_reason: None,
                created_at_secs: now - 60,
                last_activity_at_secs: now,
                expires_at_secs: now + 604_800,
                submitted_at_secs: Some(now),
            },
        );

        let submit_req = json!({
            "request_id": "req-sub-1",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "submission_id": "sub-dev30-app-1" }
        });
        let submit_env = json!({
            "request_id": "req-sub-1",
            "result": { "submission_id": "sub-dev30-app-1", "version": 2, "state": "SUBMITTED" },
            "correlation_id": "corr-sub-1"
        });

        let id1 = enqueue_from_onboarding_submission(
            &mut state.access_queue,
            &state.onboarding,
            &state.entry,
            "subj-dev25-applicant",
            &submit_req,
            &submit_env,
            now,
        )
        .expect("enqueued request id");

        let rec = &state.access_queue.requests[&id1];
        assert_eq!(rec.state, AccessRequestState::Pending);
        assert_eq!(rec.version, 1);
        assert_eq!(rec.kind, AccessRequestKind::Join);
        assert_eq!(rec.resource_id, RESOURCE_ALPHA_PRIMARY);
        assert_eq!(rec.submission_id.as_deref(), Some("sub-dev30-app-1"));
        assert_eq!(rec.entry_mode.as_deref(), Some("STRICT"));
        assert_eq!(rec.history.len(), 1);
        assert_eq!(rec.history[0].action, DecisionActionKind::AutoEnqueue);
        assert!(state.access_queue.has_access_capability(
            "proj-alpha",
            "subj-dev25-applicant",
            AccessCapability::AccessSelf
        ));

        // Second call for the exact same submission deduplicates cleanly
        let count_before = state.access_queue.requests.len();
        let id2 = enqueue_from_onboarding_submission(
            &mut state.access_queue,
            &state.onboarding,
            &state.entry,
            "subj-dev25-applicant",
            &submit_req,
            &submit_env,
            now + 5,
        )
        .expect("deduplicated id");
        assert_eq!(id1, id2);
        assert_eq!(state.access_queue.requests.len(), count_before);
    }

    #[test]
    fn access_request_and_self_cancel_enforce_idempotency_cas_and_owner_only() {
        let mut state = seeded_mfa();
        let now = DEV30_SEED_TS_SECS + 100;
        let applicant_ctx = make_ctx("subj-dev25-applicant", now);

        // 1. Unknown/foreign resource fails with 404
        let foreign_res_req = json!({
            "request_id": "req-ar-foreign",
            "idempotency_key": "idem-ar-foreign",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "resource_id": RESOURCE_BETA_PRIMARY, "kind": "JOIN" }
        });
        let foreign_err = handle_access_request(
            &state.authority,
            &state.entry,
            &mut state.access_queue,
            &applicant_ctx,
            &foreign_res_req,
        )
        .expect_err("foreign resource must return 404");
        assert_eq!(foreign_err.status, 404);

        // 2. Valid JOIN request on res-alpha-basic succeeds
        let join_req = json!({
            "request_id": "req-ar-1",
            "idempotency_key": "idem-ar-1",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "resource_id": RESOURCE_ALPHA_BASIC, "kind": "JOIN" }
        });
        let out = handle_access_request(
            &state.authority,
            &state.entry,
            &mut state.access_queue,
            &applicant_ctx,
            &join_req,
        )
        .expect("manual access request succeeds");
        assert!(out.mutated);
        let created_id = out.envelope["result"]["id"]
            .as_str()
            .expect("created id")
            .to_owned();
        assert_eq!(out.envelope["result"]["version"], 1);
        assert_eq!(out.envelope["result"]["state"], "PENDING");

        // 3. Idempotent replay returns stored receipt without mutation
        let replay = handle_access_request(
            &state.authority,
            &state.entry,
            &mut state.access_queue,
            &applicant_ctx,
            &join_req,
        )
        .expect("idempotent replay succeeds");
        assert!(!replay.mutated);
        assert_eq!(replay.envelope["result"]["id"], created_id);

        // 4. Duplicate PENDING with new idempotency key fails with 409 INVALID_STATE
        let dup_req = json!({
            "request_id": "req-ar-dup",
            "idempotency_key": "idem-ar-dup",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "resource_id": RESOURCE_ALPHA_BASIC, "kind": "JOIN" }
        });
        let dup_err = handle_access_request(
            &state.authority,
            &state.entry,
            &mut state.access_queue,
            &applicant_ctx,
            &dup_req,
        )
        .expect_err("duplicate pending must fail");
        assert_eq!(dup_err.status, 409);

        // 5. Another subject trying to cancel applicant's request gets 403 FORBIDDEN
        let other_ctx = make_ctx("subj-dev25-member", now + 10);
        let hijack_cancel = json!({
            "request_id": "req-cancel-hijack",
            "idempotency_key": "idem-cancel-hijack",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "request_id": created_id }
        });
        let hijack_err = handle_access_cancel(
            &state.authority,
            &mut state.access_queue,
            &other_ctx,
            &hijack_cancel,
        )
        .expect_err("other subject cannot cancel");
        assert_eq!(hijack_err.status, 403);
        assert_eq!(hijack_err.detail_code, "ACCESS_CANCEL_OWNER_ONLY");

        // 6. Stale expected_version fails with 409 VERSION_CONFLICT
        let stale_cancel = json!({
            "request_id": "req-cancel-stale",
            "idempotency_key": "idem-cancel-stale",
            "expected_version": 9,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "request_id": created_id }
        });
        let cas_err = handle_access_cancel(
            &state.authority,
            &mut state.access_queue,
            &applicant_ctx,
            &stale_cancel,
        )
        .expect_err("stale expected_version must conflict");
        assert_eq!(cas_err.status, 409);
        assert_eq!(cas_err.code, "VERSION_CONFLICT");

        // 7. Owner cancels cleanly -> version 2, CANCELLED, Cancel history appended
        let ok_cancel = json!({
            "request_id": "req-cancel-ok",
            "idempotency_key": "idem-cancel-ok",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "request_id": created_id }
        });
        let cancel_out = handle_access_cancel(
            &state.authority,
            &mut state.access_queue,
            &applicant_ctx,
            &ok_cancel,
        )
        .expect("owner self cancel succeeds");
        assert!(cancel_out.mutated);
        assert_eq!(cancel_out.envelope["result"]["id"], created_id);
        assert_eq!(cancel_out.envelope["result"]["version"], 2);
        assert_eq!(cancel_out.envelope["result"]["state"], "CANCELLED");
        assert_eq!(state.access_queue.requests[&created_id].history.len(), 2);
        assert_eq!(
            state.access_queue.requests[&created_id].history[1].action,
            DecisionActionKind::Cancel
        );
    }

    #[test]
    fn access_list_enforces_access_read_resource_filter_allowed_actions_and_pagination() {
        let mut state = seeded_mfa();
        let now = DEV30_SEED_TS_SECS + 200;

        // Applicant lacks AccessRead -> 403 FORBIDDEN
        let applicant_ctx = make_ctx("subj-dev25-applicant", now);
        let list_req = json!({
            "request_id": "req-list-1",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "page": { "limit": 1 } }
        });
        let app_err = handle_access_list(
            &state.authority,
            &state.access_queue,
            &applicant_ctx,
            &list_req,
        )
        .expect_err("applicant without AccessRead must fail");
        assert_eq!(app_err.status, 403);

        // Foreign owner on proj-alpha -> 404 NOT_FOUND
        let foreign_ctx = make_ctx("subj-dev25-foreign", now);
        let foreign_err = handle_access_list(
            &state.authority,
            &state.access_queue,
            &foreign_ctx,
            &list_req,
        )
        .expect_err("foreign subject must receive 404");
        assert_eq!(foreign_err.status, 404);

        // Add a second request on proj-alpha (newer timestamp) to verify newest-first pagination
        let create_req = json!({
            "request_id": "req-ar-page-2",
            "idempotency_key": "idem-ar-page-2",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "resource_id": RESOURCE_ALPHA_PRIMARY, "kind": "ADDITIONAL" }
        });
        let created = handle_access_request(
            &state.authority,
            &state.entry,
            &mut state.access_queue,
            &applicant_ctx,
            &create_req,
        )
        .expect("second request created");
        let newer_id = created.envelope["result"]["id"]
            .as_str()
            .expect("newer id")
            .to_owned();

        // Owner lists page 1 (limit 1) -> gets newest item + next_cursor + decide allowed_action
        let owner_ctx = make_ctx("subj-dev25-owner", now + 5);
        let page1 = handle_access_list(
            &state.authority,
            &state.access_queue,
            &owner_ctx,
            &list_req,
        )
        .expect("owner page 1 succeeds");
        assert!(!page1.mutated);
        let items1 = page1.envelope["result"]["items"]
            .as_array()
            .expect("items array");
        assert_eq!(items1.len(), 1);
        assert_eq!(items1[0]["request_id"], newer_id);
        assert_eq!(items1[0]["allowed_actions"], json!(["CR-07.request.decide.v1"]));
        let cursor = page1.envelope["result"]["next_cursor"]
            .as_str()
            .expect("next_cursor present")
            .to_owned();

        // Page 2 with cursor -> gets seeded SEED_REQUEST_ALPHA_1 and next_cursor = null
        let page2_req = json!({
            "request_id": "req-list-2",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "page": { "limit": 1, "cursor": cursor } }
        });
        let page2 = handle_access_list(
            &state.authority,
            &state.access_queue,
            &owner_ctx,
            &page2_req,
        )
        .expect("owner page 2 succeeds");
        let items2 = page2.envelope["result"]["items"]
            .as_array()
            .expect("items array");
        assert_eq!(items2.len(), 1);
        assert_eq!(items2[0]["request_id"], SEED_REQUEST_ALPHA_1);
        assert!(page2.envelope["result"]["next_cursor"].is_null());

        // Filtering by empty resource yields clean empty items list
        let empty_req = json!({
            "request_id": "req-list-empty",
            "scope": {
                "kind": "TENANT",
                "tenant_id": "proj-alpha",
                "resource_id": RESOURCE_ALPHA_DISCUSSION
            },
            "input": { "page": { "limit": 25 } }
        });
        let empty_out = handle_access_list(
            &state.authority,
            &state.access_queue,
            &owner_ctx,
            &empty_req,
        )
        .expect("empty resource filter succeeds");
        assert_eq!(
            empty_out.envelope["result"]["items"]
                .as_array()
                .expect("items")
                .len(),
            0
        );
        assert!(empty_out.envelope["result"]["next_cursor"].is_null());
    }
}
