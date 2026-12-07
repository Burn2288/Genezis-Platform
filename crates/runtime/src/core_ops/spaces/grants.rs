//! DEV-31 Wave 2 (S5 ownership): `FC-SPACE-GRANT` + `FC-SPACE-RESOURCE-GUARD` —
//! `CR-08.grant.grant.v1`, `CR-08.grant.revoke.v1`, `CR-08.grant.expire.v1`,
//! `CR-08.grant.read.v1`, and `CR-08.grant.list.v1`.
//!
//! Security & architectural invariants:
//! - Strictly fail-closed: rejects `BOOTSTRAP_RESTRICTED` sessions (`403`), foreign
//!   tenants (`404 NOT_FOUND`), and missing role-free capabilities (`403 FORBIDDEN`).
//! - `FORUM_TOPIC` / `navigation_only` resources are strictly non-grantable
//!   (`409 INVALID_STATE` `FORUM_TOPIC_NOT_GRANTABLE`).
//! - Active `MANUAL` / `SPAM` / `ABUSE` sanctions in `EntryControlState` (or revoked
//!   tenant membership in `AuthorityState`) block grant issuance with `409 INVALID_STATE`
//!   (`ACTIVE_SANCTION_BLOCKS_GRANT`); issuing a grant NEVER lifts any sanction.
//! - Records linked `EntryOperationRecord` readable via `CR-10.operation.read.v1`
//!   without ever fabricating `PRESENT` Telegram observation.
//! - Uses caller-supplied UTC `ctx.now_secs` only; zero ambient clock calls.
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains, zero reserved `gen` identifiers).

use super::{
    SpaceContext, SpaceOutcome, SpaceSecurityReferencesInput, SpaceWireScope, admission_bridge,
    authz, check_idempotency, ensure_not_bootstrap, format_utc_rfc3339, fresh_id, push_audit_event,
    record_commit_receipt, sha256_payload_hex, store_idempotency, wrap_ok,
    model::{
        AccessGrantRecord, MAX_SPACES_REASON_LEN, SpaceCapability, SpaceGrantState, SpaceKind,
        SpacesError, SpacesState, is_valid_opaque_id,
    },
};
use crate::{
    authority::model::{AuthorityState, Status},
    core_ops::entry::model::{
        EntryControlState, EntryOperationRecord, EntryOperationState, ObservationPresence,
        RestrictionCause, RestrictionState,
    },
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::cmp::Reverse;

const CMD_GRANT_GRANT: &str = "CR-08.grant.grant.v1";
const CMD_GRANT_REVOKE: &str = "CR-08.grant.revoke.v1";
const CMD_GRANT_EXPIRE: &str = "CR-08.grant.expire.v1";
const DEFAULT_PAGE_LIMIT: usize = 25;
const MAX_PAGE_LIMIT: usize = 100;

// ============================================================================
// Strict Frozen D2 Wire Input DTOs (`CR-08.grant.*.v1.schema.json`)
// ============================================================================

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct GrantMutationEnvelope<T> {
    request_id: String,
    scope: SpaceWireScope,
    input: T,
    #[serde(default)]
    idempotency_key: Option<String>,
    #[serde(default)]
    expected_version: Option<u64>,
    #[serde(default)]
    #[allow(dead_code)]
    security_references: Option<SpaceSecurityReferencesInput>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct GrantIssueInput {
    #[serde(default)]
    grant_id: Option<String>,
    resource_id: String,
    #[serde(alias = "subject_id", alias = "target_subject_id")]
    subject_selector: String,
    reason: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct GrantTransitionInput {
    grant_id: String,
    #[serde(default)]
    resource_id: Option<String>,
    #[serde(default, alias = "subject_id", alias = "target_subject_id")]
    subject_selector: Option<String>,
    reason: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct GrantReadEnvelope {
    request_id: String,
    scope: SpaceWireScope,
    input: GrantReadInput,
    #[serde(default)]
    #[allow(dead_code)]
    security_references: Option<SpaceSecurityReferencesInput>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct GrantReadInput {
    grant_id: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct GrantListPageInput {
    #[serde(default)]
    limit: Option<usize>,
    #[serde(default)]
    cursor: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct GrantListEnvelope {
    request_id: String,
    scope: SpaceWireScope,
    input: GrantListInput,
    #[serde(default)]
    #[allow(dead_code)]
    security_references: Option<SpaceSecurityReferencesInput>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct GrantListInput {
    #[serde(default)]
    resource_id: Option<String>,
    #[serde(default)]
    page: Option<GrantListPageInput>,
    #[serde(default)]
    subject_id: Option<String>,
    #[serde(default)]
    state: Option<SpaceGrantState>,
    #[serde(default)]
    community_id: Option<String>,
}

// ============================================================================
// Internal Helpers
// ============================================================================

fn require_tenant_scope_strict(
    scope: &SpaceWireScope,
) -> Result<(String, Option<String>), SpacesError> {
    if scope.kind.as_deref() != Some("TENANT") {
        return Err(SpacesError::invalid_request_field(
            "TENANT_SCOPE_REQUIRED",
            "scope.kind",
            "REQUIRED",
        ));
    }
    scope.require_tenant_scope()
}

fn validate_reason(raw: &str) -> Result<String, SpacesError> {
    let trimmed = raw.trim();
    let count = trimmed.chars().count();
    if count > MAX_SPACES_REASON_LEN
        || trimmed.chars().any(|c| c.is_control() && c != '\n')
        || trimmed.contains('<')
        || trimmed.contains('>')
    {
        return Err(SpacesError::invalid_request_field(
            "GRANT_REASON_INVALID",
            "input.reason",
            "FORMAT",
        ));
    }
    Ok(trimmed.to_owned())
}

fn resolve_idempotency_key<'a>(
    body_key: Option<&'a str>,
    ctx: &'a SpaceContext<'a>,
) -> Result<&'a str, SpacesError> {
    let Some(raw) = body_key.or(ctx.idempotency_key) else {
        return Err(SpacesError::invalid_request_field(
            "IDEMPOTENCY_KEY_REQUIRED",
            "idempotency_key",
            "REQUIRED",
        ));
    };
    let trimmed = raw.trim();
    if !is_valid_opaque_id(trimmed) {
        return Err(SpacesError::invalid_request_field(
            "IDEMPOTENCY_KEY_INVALID",
            "idempotency_key",
            "FORMAT",
        ));
    }
    Ok(trimmed)
}

/// Checks whether `target_subject_id` has an active independent blocking sanction
/// (`MANUAL` / `SPAM` / `ABUSE` `InForce` and not expired) in `EntryControlState`, or a
/// revoked membership status in `AuthorityState`. Issuing a grant NEVER lifts sanctions.
fn has_blocking_sanction(
    authority: &AuthorityState,
    entry: &EntryControlState,
    tenant_id: &str,
    target_subject_id: &str,
    now_secs: i64,
) -> bool {
    let membership_revoked = authority
        .membership(tenant_id, target_subject_id)
        .is_some_and(|m| m.status == Status::Revoked);
    if membership_revoked {
        return true;
    }

    entry.restrictions.values().any(|r| {
        r.tenant_id == tenant_id
            && r.subject_id == target_subject_id
            && r.state == RestrictionState::InForce
            && matches!(
                r.cause,
                RestrictionCause::Manual | RestrictionCause::Spam | RestrictionCause::Abuse
            )
            && r.expires_at_secs.is_none_or(|exp| exp > now_secs)
    })
}

fn observation_enum_from_str(obs: &str) -> ObservationPresence {
    match obs {
        "PRESENT" => ObservationPresence::Present,
        "ABSENT" => ObservationPresence::Absent,
        _ => ObservationPresence::Unknown,
    }
}

#[allow(clippy::too_many_arguments)]
fn record_grant_operation(
    entry: &mut EntryControlState,
    spaces: &mut SpacesState,
    command_id: &str,
    intent_id: &str,
    tenant_id: &str,
    resource_id: &str,
    grant_id: &str,
    decision_version: u64,
    obs_state: &str,
    actor_subject_id: &str,
    summary: String,
    now_secs: i64,
) -> String {
    let op_id = fresh_id(spaces, "op-grant");
    entry.operations.insert(
        op_id.clone(),
        EntryOperationRecord {
            id: op_id.clone(),
            version: 1,
            created_at_secs: now_secs,
            updated_at_secs: now_secs,
            tenant_id: tenant_id.to_owned(),
            resource_id: resource_id.to_owned(),
            actor_id: actor_subject_id.to_owned(),
            intent_id: intent_id.to_owned(),
            command_id: command_id.to_owned(),
            decision_version,
            binding_epoch: 1,
            proof_id: None,
            cause_root_id: Some(grant_id.to_owned()),
            deadline_secs: None,
            reason_code: None,
            state: EntryOperationState::Queued,
            dispatched_at_secs: None,
            observed_at_secs: now_secs,
            telegram_observation: observation_enum_from_str(obs_state),
            local_decision_ref: Some(grant_id.to_owned()),
            summary,
        },
    );
    op_id
}

#[allow(clippy::too_many_arguments)]
fn execute_grant_transition(
    authority: &AuthorityState,
    entry: &mut EntryControlState,
    spaces: &mut SpacesState,
    ctx: &SpaceContext<'_>,
    req_val: &Value,
    command_id: &str,
    intent_id: &str,
    target_state: SpaceGrantState,
    invalid_state_detail: &'static str,
    audit_outcome: &str,
) -> Result<SpaceOutcome, SpacesError> {
    ensure_not_bootstrap(ctx)?;

    let req: GrantMutationEnvelope<GrantTransitionInput> =
        serde_json::from_value(req_val.clone())
            .map_err(|_| SpacesError::invalid_request("GRANT_TRANSITION_SCHEMA_INVALID"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(SpacesError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }
    let (tenant_id, scope_resource_id) = require_tenant_scope_strict(&req.scope)?;

    if !is_valid_opaque_id(&req.input.grant_id) {
        return Err(SpacesError::invalid_request_field(
            "GRANT_ID_INVALID",
            "input.grant_id",
            "FORMAT",
        ));
    }
    if let Some(ref rid) = req.input.resource_id {
        if !is_valid_opaque_id(rid) {
            return Err(SpacesError::invalid_request_field(
                "RESOURCE_ID_INVALID",
                "input.resource_id",
                "FORMAT",
            ));
        }
        if let Some(ref srid) = scope_resource_id {
            if srid != rid {
                return Err(SpacesError::invalid_request_field(
                    "SCOPE_RESOURCE_MISMATCH",
                    "scope.resource_id",
                    "FORMAT",
                ));
            }
        }
    }
    if let Some(ref subj) = req.input.subject_selector {
        if !is_valid_opaque_id(subj) {
            return Err(SpacesError::invalid_request_field(
                "SUBJECT_SELECTOR_INVALID",
                "input.subject_selector",
                "FORMAT",
            ));
        }
    }
    let clean_reason = validate_reason(&req.input.reason)?;
    let idem_key = resolve_idempotency_key(req.idempotency_key.as_deref(), ctx)?;
    let expected_version = req
        .expected_version
        .or(ctx.expected_version)
        .ok_or_else(|| {
            SpacesError::invalid_request_field(
                "EXPECTED_VERSION_REQUIRED",
                "expected_version",
                "REQUIRED",
            )
        })?;
    if expected_version < 1 {
        return Err(SpacesError::invalid_request_field(
            "EXPECTED_VERSION_INVALID",
            "expected_version",
            "RANGE",
        ));
    }

    // Fail-closed capability & tenant isolation check.
    authz::require_space_capability(
        authority,
        spaces,
        &tenant_id,
        ctx.subject_id,
        SpaceCapability::AccessManage,
        ctx.now_secs,
    )?;

    // Pre-mutation idempotency check.
    let canonical_payload = json!({
        "tenant_id": tenant_id,
        "scope_resource_id": scope_resource_id,
        "grant_id": req.input.grant_id,
        "resource_id": req.input.resource_id,
        "subject_selector": req.input.subject_selector,
        "reason": clean_reason,
        "expected_version": expected_version,
        "target_state": target_state.as_str(),
    });
    let payload_sha256 = sha256_payload_hex(command_id, &canonical_payload);
    if let Some(cached) = check_idempotency(
        spaces,
        command_id,
        ctx.subject_id,
        idem_key,
        &payload_sha256,
    )? {
        return Ok(SpaceOutcome::read_only(wrap_ok(
            &req.request_id,
            cached,
            ctx.correlation_id,
        )));
    }

    // Lookup grant strictly inside caller's tenant (cross-tenant -> 404 NOT_FOUND).
    let Some(existing) = spaces.grants.get(&req.input.grant_id) else {
        return Err(SpacesError::not_found("GRANT_NOT_FOUND"));
    };
    if existing.tenant_id != tenant_id {
        return Err(SpacesError::not_found("GRANT_TENANT_MISMATCH"));
    }
    if let Some(ref srid) = scope_resource_id {
        if existing.resource_id != *srid {
            return Err(SpacesError::not_found("GRANT_RESOURCE_MISMATCH"));
        }
    }
    if let Some(ref rid) = req.input.resource_id {
        if existing.resource_id != *rid {
            return Err(SpacesError::not_found("GRANT_RESOURCE_MISMATCH"));
        }
    }
    if let Some(ref subj) = req.input.subject_selector {
        if existing.subject_id != *subj {
            return Err(SpacesError::invalid_state("GRANT_SUBJECT_MISMATCH"));
        }
    }

    // Optimistic concurrency check (`409 VERSION_CONFLICT` with zero mutation).
    if existing.version != expected_version {
        return Err(SpacesError::version_conflict("GRANT_VERSION_CONFLICT"));
    }

    // Allowed transition strictly ONLY from `SpaceGrantState::Granted`.
    if existing.state != SpaceGrantState::Granted {
        return Err(SpacesError::invalid_state(invalid_state_detail));
    }

    let grant_id = existing.grant_id.clone();
    let resource_id = existing.resource_id.clone();
    let subject_id = existing.subject_id.clone();
    let next_version = existing.version.saturating_add(1);
    let obs_state =
        admission_bridge::observe_resource_presence(entry, &tenant_id, &resource_id, &subject_id);

    let op_id = record_grant_operation(
        entry,
        spaces,
        command_id,
        intent_id,
        &tenant_id,
        &resource_id,
        &grant_id,
        next_version,
        obs_state,
        ctx.subject_id,
        format!(
            "Queued {} ({}) for grant {} on {}",
            command_id,
            target_state.as_str(),
            grant_id,
            resource_id
        ),
        ctx.now_secs,
    );

    if let Some(grant_mut) = spaces.grants.get_mut(&grant_id) {
        grant_mut.version = next_version;
        grant_mut.state = target_state;
        grant_mut.reason = clean_reason;
        grant_mut.last_operation_id = Some(op_id.clone());
        grant_mut.observation_state = obs_state.to_owned();
        grant_mut.updated_at_secs = ctx.now_secs;
    }

    let _ = record_commit_receipt(
        spaces,
        command_id,
        ctx,
        &tenant_id,
        &grant_id,
        next_version,
    );
    push_audit_event(spaces, ctx, command_id, &tenant_id, &grant_id, audit_outcome);

    // Exact Frozen D2 `CR-08.grant.{revoke,expire}.v1.schema.json#/$defs/result`.
    let result = json!({
        "grant_id": grant_id,
        "version": next_version,
        "state": target_state.as_str(),
        "operation_id": op_id,
    });

    store_idempotency(
        spaces,
        command_id,
        ctx.subject_id,
        idem_key,
        payload_sha256,
        result.clone(),
        ctx.now_secs,
    );

    Ok(SpaceOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

// ============================================================================
// Public Contract Handlers (`CR-08.grant.{grant,revoke,expire,read,list}.v1`)
// ============================================================================

/// Handles `CR-08.grant.grant.v1` (`AccessManage`).
pub fn handle_grant_grant(
    authority: &AuthorityState,
    entry: &mut EntryControlState,
    spaces: &mut SpacesState,
    ctx: &SpaceContext<'_>,
    req_val: &Value,
) -> Result<SpaceOutcome, SpacesError> {
    ensure_not_bootstrap(ctx)?;

    let req: GrantMutationEnvelope<GrantIssueInput> = serde_json::from_value(req_val.clone())
        .map_err(|_| SpacesError::invalid_request("GRANT_ISSUE_SCHEMA_INVALID"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(SpacesError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }
    let (tenant_id, scope_resource_id) = require_tenant_scope_strict(&req.scope)?;

    if !is_valid_opaque_id(&req.input.resource_id) {
        return Err(SpacesError::invalid_request_field(
            "RESOURCE_ID_INVALID",
            "input.resource_id",
            "FORMAT",
        ));
    }
    if let Some(ref srid) = scope_resource_id {
        if srid != &req.input.resource_id {
            return Err(SpacesError::invalid_request_field(
                "SCOPE_RESOURCE_MISMATCH",
                "scope.resource_id",
                "FORMAT",
            ));
        }
    }
    if !is_valid_opaque_id(&req.input.subject_selector) {
        return Err(SpacesError::invalid_request_field(
            "SUBJECT_SELECTOR_INVALID",
            "input.subject_selector",
            "FORMAT",
        ));
    }
    if let Some(ref gid) = req.input.grant_id {
        if !is_valid_opaque_id(gid) {
            return Err(SpacesError::invalid_request_field(
                "GRANT_ID_INVALID",
                "input.grant_id",
                "FORMAT",
            ));
        }
    }
    if let Some(ev) = req.expected_version.or(ctx.expected_version) {
        if ev < 1 {
            return Err(SpacesError::invalid_request_field(
                "EXPECTED_VERSION_INVALID",
                "expected_version",
                "RANGE",
            ));
        }
    }
    let clean_reason = validate_reason(&req.input.reason)?;
    let idem_key = resolve_idempotency_key(req.idempotency_key.as_deref(), ctx)?;

    // Fail-closed capability & tenant isolation check.
    authz::require_space_capability(
        authority,
        spaces,
        &tenant_id,
        ctx.subject_id,
        SpaceCapability::AccessManage,
        ctx.now_secs,
    )?;

    // Pre-mutation idempotency check.
    let canonical_payload = json!({
        "tenant_id": tenant_id,
        "scope_resource_id": scope_resource_id,
        "grant_id": req.input.grant_id,
        "resource_id": req.input.resource_id,
        "subject_selector": req.input.subject_selector,
        "reason": clean_reason,
    });
    let payload_sha256 = sha256_payload_hex(CMD_GRANT_GRANT, &canonical_payload);
    if let Some(cached) = check_idempotency(
        spaces,
        CMD_GRANT_GRANT,
        ctx.subject_id,
        idem_key,
        &payload_sha256,
    )? {
        return Ok(SpaceOutcome::read_only(wrap_ok(
            &req.request_id,
            cached,
            ctx.correlation_id,
        )));
    }

    // RESOURCE GUARD (`FC-SPACE-RESOURCE-GUARD`): resource must belong to caller's tenant.
    let Some(resource) = spaces.resources.get(&req.input.resource_id).cloned() else {
        return Err(SpacesError::not_found("SPACE_RESOURCE_NOT_FOUND"));
    };
    if resource.tenant_id != tenant_id {
        return Err(SpacesError::not_found("SPACE_RESOURCE_TENANT_MISMATCH"));
    }

    // Reject ForumTopic / navigation-only resources (never convey private reading ACL).
    if resource.navigation_only || resource.kind == SpaceKind::ForumTopic {
        return Err(SpacesError::invalid_state("FORUM_TOPIC_NOT_GRANTABLE"));
    }

    // SANCTION GUARD: active MANUAL / SPAM / ABUSE sanction or revoked membership blocks grant.
    // Issuing a grant NEVER lifts any sanction.
    if has_blocking_sanction(
        authority,
        entry,
        &tenant_id,
        &req.input.subject_selector,
        ctx.now_secs,
    ) {
        return Err(SpacesError::invalid_state("ACTIVE_SANCTION_BLOCKS_GRANT"));
    }

    // Reject duplicate active grant for `(tenant_id, resource_id, target_subject_id)`.
    let active_duplicate = spaces.grants.values().any(|g| {
        g.tenant_id == tenant_id
            && g.resource_id == resource.resource_id
            && g.subject_id == req.input.subject_selector
            && g.state == SpaceGrantState::Granted
    });
    if active_duplicate {
        return Err(SpacesError::invalid_state("GRANT_ALREADY_ACTIVE"));
    }

    let grant_id = match req.input.grant_id {
        Some(gid) => {
            if spaces.grants.contains_key(&gid) {
                return Err(SpacesError::invalid_state("GRANT_ID_ALREADY_EXISTS"));
            }
            gid
        }
        None => fresh_id(spaces, "grant"),
    };

    // Authoritative Telegram presence strictly from `EntryControlState` (NEVER fake `PRESENT`).
    let obs_state = admission_bridge::observe_resource_presence(
        entry,
        &tenant_id,
        &resource.resource_id,
        &req.input.subject_selector,
    );
    let observed_at_secs = entry
        .latest_episode_for_subject(&tenant_id, &resource.resource_id, &req.input.subject_selector)
        .filter(|ep| ep.telegram_observation != ObservationPresence::Unknown)
        .map(|ep| ep.updated_at_secs);

    let op_id = record_grant_operation(
        entry,
        spaces,
        CMD_GRANT_GRANT,
        "GRANT_ISSUE",
        &tenant_id,
        &resource.resource_id,
        &grant_id,
        1,
        obs_state,
        ctx.subject_id,
        format!(
            "Queued CR-08.grant.grant.v1 for grant {} on {} (subject {})",
            grant_id, resource.resource_id, req.input.subject_selector
        ),
        ctx.now_secs,
    );

    spaces.grants.insert(
        grant_id.clone(),
        AccessGrantRecord {
            grant_id: grant_id.clone(),
            version: 1,
            tenant_id: tenant_id.clone(),
            community_id: resource.community_id.clone(),
            resource_id: resource.resource_id.clone(),
            subject_id: req.input.subject_selector.clone(),
            state: SpaceGrantState::Granted,
            reason: clean_reason,
            source_policy_id: None,
            source_policy_revision: None,
            source_request_id: None,
            last_operation_id: Some(op_id.clone()),
            observation_state: obs_state.to_owned(),
            observed_at_secs,
            granted_by: ctx.subject_id.to_owned(),
            created_at_secs: ctx.now_secs,
            updated_at_secs: ctx.now_secs,
        },
    );

    let _ = record_commit_receipt(spaces, CMD_GRANT_GRANT, ctx, &tenant_id, &grant_id, 1);
    push_audit_event(
        spaces,
        ctx,
        CMD_GRANT_GRANT,
        &tenant_id,
        &grant_id,
        "GRANT_ISSUED_OK",
    );

    // Exact Frozen D2 `CR-08.grant.grant.v1.schema.json#/$defs/result`.
    let result = json!({
        "grant_id": grant_id,
        "version": 1,
        "state": SpaceGrantState::Granted.as_str(),
        "operation_id": op_id,
    });

    store_idempotency(
        spaces,
        CMD_GRANT_GRANT,
        ctx.subject_id,
        idem_key,
        payload_sha256,
        result.clone(),
        ctx.now_secs,
    );

    Ok(SpaceOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

/// Handles `CR-08.grant.revoke.v1` (`AccessManage`, CAS `expected_version`).
pub fn handle_grant_revoke(
    authority: &AuthorityState,
    entry: &mut EntryControlState,
    spaces: &mut SpacesState,
    ctx: &SpaceContext<'_>,
    req_val: &Value,
) -> Result<SpaceOutcome, SpacesError> {
    execute_grant_transition(
        authority,
        entry,
        spaces,
        ctx,
        req_val,
        CMD_GRANT_REVOKE,
        "GRANT_REVOKE",
        SpaceGrantState::Revoked,
        "GRANT_NOT_ACTIVE_FOR_REVOKE",
        "GRANT_REVOKED_OK",
    )
}

/// Handles `CR-08.grant.expire.v1` (`AccessManage`, CAS `expected_version`).
pub fn handle_grant_expire(
    authority: &AuthorityState,
    entry: &mut EntryControlState,
    spaces: &mut SpacesState,
    ctx: &SpaceContext<'_>,
    req_val: &Value,
) -> Result<SpaceOutcome, SpacesError> {
    execute_grant_transition(
        authority,
        entry,
        spaces,
        ctx,
        req_val,
        CMD_GRANT_EXPIRE,
        "GRANT_EXPIRE",
        SpaceGrantState::Expired,
        "GRANT_NOT_ACTIVE_FOR_EXPIRE",
        "GRANT_EXPIRED_OK",
    )
}

/// Handles `CR-08.grant.read.v1` (`GrantRead` or self-read for own grant, `404 NOT_FOUND` on
/// foreign/hidden tenant or unknown grant, `403 FORBIDDEN` when lacking `GrantRead` for other
/// subject's grant).
pub fn handle_grant_read(
    authority: &AuthorityState,
    entry: &EntryControlState,
    spaces: &SpacesState,
    ctx: &SpaceContext<'_>,
    req_val: &Value,
) -> Result<SpaceOutcome, SpacesError> {
    ensure_not_bootstrap(ctx)?;

    let req: GrantReadEnvelope = serde_json::from_value(req_val.clone())
        .map_err(|_| SpacesError::invalid_request("GRANT_READ_SCHEMA_INVALID"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(SpacesError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }
    let (tenant_id, scope_resource_id) = require_tenant_scope_strict(&req.scope)?;

    if !is_valid_opaque_id(&req.input.grant_id) {
        return Err(SpacesError::invalid_request_field(
            "GRANT_ID_INVALID",
            "input.grant_id",
            "FORMAT",
        ));
    }

    // Isolate foreign tenants fail-closed with 404 NOT_FOUND.
    authz::ensure_tenant_visible(authority, spaces, &tenant_id, ctx.subject_id, ctx.now_secs)?;

    let has_grant_read = authz::has_space_capability(
        authority,
        spaces,
        &tenant_id,
        ctx.subject_id,
        SpaceCapability::GrantRead,
        ctx.now_secs,
    );
    let has_space_list = authz::has_space_capability(
        authority,
        spaces,
        &tenant_id,
        ctx.subject_id,
        SpaceCapability::SpaceList,
        ctx.now_secs,
    );

    let Some(grant) = spaces.grants.get(&req.input.grant_id) else {
        if !has_grant_read && !has_space_list {
            return Err(SpacesError::forbidden("CAPABILITY_REQUIRED"));
        }
        return Err(SpacesError::not_found("GRANT_NOT_FOUND"));
    };
    if grant.tenant_id != tenant_id {
        return Err(SpacesError::not_found("GRANT_NOT_FOUND"));
    }
    if let Some(ref srid) = scope_resource_id {
        if grant.resource_id != *srid {
            return Err(SpacesError::not_found("GRANT_NOT_FOUND"));
        }
    }

    // Authorize: either explicit `GrantRead` OR reading own grant with `SpaceList`.
    if !has_grant_read && !(has_space_list && grant.subject_id == ctx.subject_id) {
        return Err(SpacesError::forbidden("GRANT_READ_FORBIDDEN"));
    }

    let live_obs = admission_bridge::observe_resource_presence(
        entry,
        &grant.tenant_id,
        &grant.resource_id,
        &grant.subject_id,
    );
    let observation_state = if live_obs != "UNKNOWN" {
        live_obs
    } else if grant.observation_state == "PRESENT" || grant.observation_state == "ABSENT" {
        grant.observation_state.as_str()
    } else {
        "UNKNOWN"
    };
    let observed_at = if live_obs != "UNKNOWN" {
        entry
            .latest_episode_for_subject(&grant.tenant_id, &grant.resource_id, &grant.subject_id)
            .map(|ep| format_utc_rfc3339(ep.updated_at_secs))
    } else {
        grant.observed_at_secs.map(format_utc_rfc3339)
    };

    // Exact Frozen D2 `CR-08.grant.read.v1.schema.json#/$defs/result`.
    let result = json!({
        "grant_id": grant.grant_id,
        "resource_id": grant.resource_id,
        "state": grant.state.as_str(),
        "version": grant.version,
        "observation_state": observation_state,
        "observed_at": observed_at,
    });

    Ok(SpaceOutcome::read_only(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

/// Handles `CR-08.grant.list.v1` (`GrantRead` or self-scoped own grants, paged `grant_ids` +
/// `next_cursor`).
pub fn handle_grant_list(
    authority: &AuthorityState,
    spaces: &SpacesState,
    ctx: &SpaceContext<'_>,
    req_val: &Value,
) -> Result<SpaceOutcome, SpacesError> {
    ensure_not_bootstrap(ctx)?;

    let req: GrantListEnvelope = serde_json::from_value(req_val.clone())
        .map_err(|_| SpacesError::invalid_request("GRANT_LIST_SCHEMA_INVALID"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(SpacesError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }
    let (tenant_id, scope_resource_id) = require_tenant_scope_strict(&req.scope)?;

    if let Some(ref rid) = req.input.resource_id {
        if !is_valid_opaque_id(rid) {
            return Err(SpacesError::invalid_request_field(
                "RESOURCE_ID_INVALID",
                "input.resource_id",
                "FORMAT",
            ));
        }
        if let Some(ref srid) = scope_resource_id {
            if srid != rid {
                return Err(SpacesError::invalid_request_field(
                    "SCOPE_RESOURCE_MISMATCH",
                    "scope.resource_id",
                    "FORMAT",
                ));
            }
        }
    }
    if let Some(ref subj) = req.input.subject_id {
        if !is_valid_opaque_id(subj) {
            return Err(SpacesError::invalid_request_field(
                "SUBJECT_ID_INVALID",
                "input.subject_id",
                "FORMAT",
            ));
        }
    }
    if let Some(ref cid) = req.input.community_id {
        if !is_valid_opaque_id(cid) {
            return Err(SpacesError::invalid_request_field(
                "COMMUNITY_ID_INVALID",
                "input.community_id",
                "FORMAT",
            ));
        }
    }

    let limit = match req.input.page.as_ref().and_then(|p| p.limit) {
        Some(0) => {
            return Err(SpacesError::invalid_request_field(
                "PAGE_LIMIT_INVALID",
                "input.page.limit",
                "RANGE",
            ));
        }
        Some(n) if n > MAX_PAGE_LIMIT => {
            return Err(SpacesError::invalid_request_field(
                "PAGE_LIMIT_EXCEEDED",
                "input.page.limit",
                "RANGE",
            ));
        }
        Some(n) => n,
        None => DEFAULT_PAGE_LIMIT,
    };
    let cursor = req
        .input
        .page
        .as_ref()
        .and_then(|p| p.cursor.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if let Some(c) = cursor {
        if !is_valid_opaque_id(c) {
            return Err(SpacesError::invalid_request_field(
                "PAGE_CURSOR_INVALID",
                "input.page.cursor",
                "FORMAT",
            ));
        }
    }

    // Isolate foreign tenants fail-closed with 404 NOT_FOUND.
    authz::ensure_tenant_visible(authority, spaces, &tenant_id, ctx.subject_id, ctx.now_secs)?;

    let has_grant_read = authz::has_space_capability(
        authority,
        spaces,
        &tenant_id,
        ctx.subject_id,
        SpaceCapability::GrantRead,
        ctx.now_secs,
    );
    let has_space_list = authz::has_space_capability(
        authority,
        spaces,
        &tenant_id,
        ctx.subject_id,
        SpaceCapability::SpaceList,
        ctx.now_secs,
    );
    if !has_grant_read && !has_space_list {
        return Err(SpacesError::forbidden("GRANT_LIST_FORBIDDEN"));
    }

    // Callers without `GrantRead` may only list their own grants; targeting another subject -> 403.
    let effective_subject_filter: Option<&str> = if has_grant_read {
        req.input.subject_id.as_deref()
    } else {
        if let Some(ref requested_subj) = req.input.subject_id {
            if requested_subj != ctx.subject_id {
                return Err(SpacesError::forbidden("GRANT_LIST_OTHER_SUBJECT_FORBIDDEN"));
            }
        }
        Some(ctx.subject_id)
    };

    let effective_resource_filter = req
        .input
        .resource_id
        .as_deref()
        .or(scope_resource_id.as_deref());
    if let Some(rid) = effective_resource_filter {
        if let Some(res) = spaces.resources.get(rid) {
            if res.tenant_id != tenant_id {
                return Err(SpacesError::not_found("SPACE_RESOURCE_NOT_FOUND"));
            }
        }
    }

    let mut matching: Vec<&AccessGrantRecord> = spaces
        .grants
        .values()
        .filter(|g| g.tenant_id == tenant_id)
        .filter(|g| effective_resource_filter.is_none_or(|rid| g.resource_id == rid))
        .filter(|g| effective_subject_filter.is_none_or(|sid| g.subject_id == sid))
        .filter(|g| req.input.state.is_none_or(|st| g.state == st))
        .filter(|g| {
            req.input
                .community_id
                .as_deref()
                .is_none_or(|cid| g.community_id == cid)
        })
        .collect();

    // Deterministic newest-first ordering with `grant_id` tie-breaker.
    matching.sort_by_key(|g| (Reverse(g.updated_at_secs), g.grant_id.as_str()));

    let start_idx = if let Some(c) = cursor {
        match matching.iter().position(|g| g.grant_id == c) {
            Some(pos) => pos + 1,
            None => {
                return Err(SpacesError::invalid_request_field(
                    "PAGE_CURSOR_UNKNOWN",
                    "input.page.cursor",
                    "FORMAT",
                ));
            }
        }
    } else {
        0
    };

    let remaining = if start_idx < matching.len() {
        &matching[start_idx..]
    } else {
        &[]
    };
    let take_count = remaining.len().min(limit);
    let page_slice = &remaining[..take_count];
    let has_more = remaining.len() > take_count;

    let grant_ids: Vec<String> = page_slice.iter().map(|g| g.grant_id.clone()).collect();
    let next_cursor: Option<String> = if has_more {
        grant_ids.last().cloned()
    } else {
        None
    };

    // Exact Frozen D2 `CR-08.grant.list.v1.schema.json#/$defs/result`.
    let result = json!({
        "grant_ids": grant_ids,
        "next_cursor": next_cursor,
    });

    Ok(SpaceOutcome::read_only(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

// ============================================================================
// Unit Tests (`FC-SPACE-GRANT` + `FC-SPACE-RESOURCE-GUARD`)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core_ops::{
        entry::model::{
            DEV29_SEED_TS_SECS, ModerationRestrictionRecord, RESOURCE_ALPHA_PRIMARY,
            RestrictionDimensions, seed_dev29_fixtures,
        },
        management_ops::ManagementOpsState,
        onboarding::model::OnboardingState,
        spaces::model::{
            DEV31_SEED_TS_SECS, GRANT_ALPHA_LEGACY_1, GRANT_ALPHA_SEED_1, GRANT_BETA_SEED_1,
            RESOURCE_ALPHA_APP, RESOURCE_ALPHA_TOPIC, RESOURCE_ALPHA_VIP, RESOURCE_BETA_APP,
            seed_dev31_fixtures,
        },
    };

    fn test_ctx<'a>(subject_id: &'a str, now_secs: i64) -> SpaceContext<'a> {
        SpaceContext {
            subject_id,
            session_id: "sess-grant-1",
            session_purpose: "STANDARD",
            session_expires_at_secs: now_secs + 900,
            audience_bot_id: "bot-dev25-alpha",
            locale: "ru",
            correlation_id: "corr-grant-1",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }

    fn seeded_fixture() -> (AuthorityState, EntryControlState, SpacesState) {
        let authority = AuthorityState::default();
        let mut mgmt = ManagementOpsState::default();
        let mut onboarding = OnboardingState::default();
        let mut entry = EntryControlState::default();
        seed_dev29_fixtures(&mut entry, &mut mgmt, &mut onboarding, DEV29_SEED_TS_SECS);

        let mut spaces = SpacesState::default();
        seed_dev31_fixtures(&mut spaces, DEV31_SEED_TS_SECS);
        (authority, entry, spaces)
    }

    #[test]
    fn forum_topic_grant_issuance_is_rejected_with_409_invalid_state() {
        let (authority, mut entry, mut spaces) = seeded_fixture();
        let owner_ctx = test_ctx("subj-dev25-owner", DEV31_SEED_TS_SECS + 10);

        let err = handle_grant_grant(
            &authority,
            &mut entry,
            &mut spaces,
            &owner_ctx,
            &json!({
                "request_id": "req-topic-grant",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "grant_id": "grant-topic-attempt",
                    "resource_id": RESOURCE_ALPHA_TOPIC,
                    "subject_selector": "subj-dev25-applicant",
                    "reason": "Attempt grant on navigation-only forum topic",
                },
                "idempotency_key": "idem-topic-1",
                "expected_version": 1,
            }),
        )
        .expect_err("FORUM_TOPIC must never accept AccessGrant issuance");

        assert_eq!(err.status, 409);
        assert_eq!(err.code, "INVALID_STATE");
        assert_eq!(err.detail_code, "FORUM_TOPIC_NOT_GRANTABLE");
        assert!(!spaces.grants.contains_key("grant-topic-attempt"));
    }

    #[test]
    fn active_manual_sanction_blocks_grant_and_is_never_lifted() {
        let (authority, mut entry, mut spaces) = seeded_fixture();
        let t0 = DEV31_SEED_TS_SECS + 20;

        entry.restrictions.insert(
            "restr-manual-1".to_owned(),
            ModerationRestrictionRecord {
                id: "restr-manual-1".to_owned(),
                version: 1,
                created_at_secs: t0 - 100,
                updated_at_secs: t0 - 100,
                tenant_id: "proj-alpha".to_owned(),
                subject_id: "subj-dev25-applicant".to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                rule_version_id: None,
                cause: RestrictionCause::Manual,
                reason_class: "MANUAL_MUTE".to_owned(),
                reason: "Active moderation sanction".to_owned(),
                dimensions: RestrictionDimensions {
                    send_messages: false,
                    send_media: false,
                    join: false,
                },
                expires_at_secs: Some(t0 + 3600),
                state: RestrictionState::InForce,
                apply_operation_id: "op-restr-1".to_owned(),
                lift_operation_id: None,
            },
        );

        let owner_ctx = test_ctx("subj-dev25-owner", t0);
        let err = handle_grant_grant(
            &authority,
            &mut entry,
            &mut spaces,
            &owner_ctx,
            &json!({
                "request_id": "req-sanctioned-grant",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "grant_id": "grant-blocked-1",
                    "resource_id": RESOURCE_ALPHA_VIP,
                    "subject_selector": "subj-dev25-applicant",
                    "reason": "VIP invite attempt for sanctioned user",
                },
                "idempotency_key": "idem-sanctioned-1",
                "expected_version": 1,
            }),
        )
        .expect_err("active MANUAL sanction must block grant issuance");

        assert_eq!(err.status, 409);
        assert_eq!(err.code, "INVALID_STATE");
        assert_eq!(err.detail_code, "ACTIVE_SANCTION_BLOCKS_GRANT");
        assert!(!spaces.grants.contains_key("grant-blocked-1"));
        // Sanction MUST remain strictly InForce!
        assert_eq!(
            entry.restrictions["restr-manual-1"].state,
            RestrictionState::InForce
        );
    }

    #[test]
    fn grant_revoke_and_double_revoke_enforces_cas_and_409_invalid_state() {
        let (authority, mut entry, mut spaces) = seeded_fixture();
        let owner_ctx = test_ctx("subj-dev25-owner", DEV31_SEED_TS_SECS + 30);

        // Issue grant
        let issued = handle_grant_grant(
            &authority,
            &mut entry,
            &mut spaces,
            &owner_ctx,
            &json!({
                "request_id": "req-grant-1",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "grant_id": "grant-life-1",
                    "resource_id": RESOURCE_ALPHA_APP,
                    "subject_selector": "subj-dev25-applicant",
                    "reason": "Direct app hub grant",
                },
                "idempotency_key": "idem-grant-life-1",
                "expected_version": 1,
            }),
        )
        .expect("grant issue must succeed");
        assert!(issued.mutated);
        assert_eq!(issued.envelope["result"]["grant_id"], "grant-life-1");
        assert_eq!(issued.envelope["result"]["version"], 1);
        assert_eq!(issued.envelope["result"]["state"], "GRANTED");
        let issue_op_id = issued.envelope["result"]["operation_id"]
            .as_str()
            .expect("operation_id")
            .to_owned();
        assert!(entry.operations.contains_key(&issue_op_id));
        // Honest observation: never fake PRESENT
        assert_eq!(spaces.grants["grant-life-1"].observation_state, "UNKNOWN");

        // Duplicate active grant with different grant_id & idempotency_key -> 409 GRANT_ALREADY_ACTIVE
        let dup_err = handle_grant_grant(
            &authority,
            &mut entry,
            &mut spaces,
            &owner_ctx,
            &json!({
                "request_id": "req-grant-dup",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "grant_id": "grant-life-dup",
                    "resource_id": RESOURCE_ALPHA_APP,
                    "subject_selector": "subj-dev25-applicant",
                    "reason": "Duplicate active grant",
                },
                "idempotency_key": "idem-grant-life-dup",
                "expected_version": 1,
            }),
        )
        .expect_err("duplicate active grant must fail");
        assert_eq!(dup_err.status, 409);
        assert_eq!(dup_err.detail_code, "GRANT_ALREADY_ACTIVE");

        // Stale CAS expected_version=99 on revoke -> 409 VERSION_CONFLICT
        let cas_err = handle_grant_revoke(
            &authority,
            &mut entry,
            &mut spaces,
            &owner_ctx,
            &json!({
                "request_id": "req-rev-stale",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "grant_id": "grant-life-1",
                    "resource_id": RESOURCE_ALPHA_APP,
                    "subject_selector": "subj-dev25-applicant",
                    "reason": "Stale revoke",
                },
                "idempotency_key": "idem-rev-stale",
                "expected_version": 99,
            }),
        )
        .expect_err("stale CAS version must fail");
        assert_eq!(cas_err.status, 409);
        assert_eq!(cas_err.code, "VERSION_CONFLICT");

        // Valid revoke at expected_version=1 -> version=2, state=REVOKED
        let revoked = handle_grant_revoke(
            &authority,
            &mut entry,
            &mut spaces,
            &owner_ctx,
            &json!({
                "request_id": "req-rev-1",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "grant_id": "grant-life-1",
                    "resource_id": RESOURCE_ALPHA_APP,
                    "subject_selector": "subj-dev25-applicant",
                    "reason": "Access revoked by owner",
                },
                "idempotency_key": "idem-rev-1",
                "expected_version": 1,
            }),
        )
        .expect("revoke must succeed");
        assert!(revoked.mutated);
        assert_eq!(revoked.envelope["result"]["version"], 2);
        assert_eq!(revoked.envelope["result"]["state"], "REVOKED");

        // Double-revoke on already REVOKED grant -> 409 INVALID_STATE
        let double_rev = handle_grant_revoke(
            &authority,
            &mut entry,
            &mut spaces,
            &owner_ctx,
            &json!({
                "request_id": "req-rev-2",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "grant_id": "grant-life-1",
                    "resource_id": RESOURCE_ALPHA_APP,
                    "subject_selector": "subj-dev25-applicant",
                    "reason": "Second revoke attempt",
                },
                "idempotency_key": "idem-rev-2",
                "expected_version": 2,
            }),
        )
        .expect_err("double-revoke must fail with 409 INVALID_STATE");
        assert_eq!(double_rev.status, 409);
        assert_eq!(double_rev.code, "INVALID_STATE");
        assert_eq!(double_rev.detail_code, "GRANT_NOT_ACTIVE_FOR_REVOKE");
    }

    #[test]
    fn grant_expire_and_re_expire_enforces_409_invalid_state() {
        let (authority, mut entry, mut spaces) = seeded_fixture();
        let owner_ctx = test_ctx("subj-dev25-owner", DEV31_SEED_TS_SECS + 40);

        let expired = handle_grant_expire(
            &authority,
            &mut entry,
            &mut spaces,
            &owner_ctx,
            &json!({
                "request_id": "req-exp-1",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "grant_id": GRANT_ALPHA_SEED_1,
                    "resource_id": RESOURCE_ALPHA_VIP,
                    "subject_selector": "subj-dev25-member",
                    "reason": "Time-limited VIP pass expired",
                },
                "idempotency_key": "idem-exp-1",
                "expected_version": 1,
            }),
        )
        .expect("expire must succeed");
        assert!(expired.mutated);
        assert_eq!(expired.envelope["result"]["version"], 2);
        assert_eq!(expired.envelope["result"]["state"], "EXPIRED");

        // Re-expire on already EXPIRED grant -> 409 INVALID_STATE
        let re_exp = handle_grant_expire(
            &authority,
            &mut entry,
            &mut spaces,
            &owner_ctx,
            &json!({
                "request_id": "req-exp-2",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "grant_id": GRANT_ALPHA_SEED_1,
                    "resource_id": RESOURCE_ALPHA_VIP,
                    "subject_selector": "subj-dev25-member",
                    "reason": "Re-expire attempt",
                },
                "idempotency_key": "idem-exp-2",
                "expected_version": 2,
            }),
        )
        .expect_err("re-expire must fail with 409 INVALID_STATE");
        assert_eq!(re_exp.status, 409);
        assert_eq!(re_exp.code, "INVALID_STATE");
        assert_eq!(re_exp.detail_code, "GRANT_NOT_ACTIVE_FOR_EXPIRE");
    }

    #[test]
    fn idempotency_replay_returns_read_only_and_mismatch_returns_409_conflict() {
        let (authority, mut entry, mut spaces) = seeded_fixture();
        let owner_ctx = test_ctx("subj-dev25-owner", DEV31_SEED_TS_SECS + 50);

        let req = json!({
            "request_id": "req-idem-1",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "grant_id": "grant-idem-1",
                "resource_id": RESOURCE_ALPHA_VIP,
                "subject_selector": "subj-dev25-applicant",
                "reason": "Initial VIP grant",
            },
            "idempotency_key": "idem-key-shared",
            "expected_version": 1,
        });

        let first = handle_grant_grant(&authority, &mut entry, &mut spaces, &owner_ctx, &req)
            .expect("first call succeeds");
        assert!(first.mutated);
        let ops_before = entry.operations.len();

        let replay = handle_grant_grant(&authority, &mut entry, &mut spaces, &owner_ctx, &req)
            .expect("exact replay succeeds");
        assert!(!replay.mutated);
        assert_eq!(replay.envelope["result"], first.envelope["result"]);
        assert_eq!(entry.operations.len(), ops_before);

        // Same idempotency key with different reason -> 409 IDEMPOTENCY_CONFLICT
        let conflict = handle_grant_grant(
            &authority,
            &mut entry,
            &mut spaces,
            &owner_ctx,
            &json!({
                "request_id": "req-idem-2",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "grant_id": "grant-idem-1",
                    "resource_id": RESOURCE_ALPHA_VIP,
                    "subject_selector": "subj-dev25-applicant",
                    "reason": "Tampered payload under same idempotency key",
                },
                "idempotency_key": "idem-key-shared",
                "expected_version": 1,
            }),
        )
        .expect_err("payload mismatch must return 409 IDEMPOTENCY_CONFLICT");
        assert_eq!(conflict.status, 409);
        assert_eq!(conflict.code, "IDEMPOTENCY_CONFLICT");
    }

    #[test]
    fn cross_tenant_isolation_and_read_list_permissions_are_enforced() {
        let (authority, mut entry, mut spaces) = seeded_fixture();
        let owner_ctx = test_ctx("subj-dev25-owner", DEV31_SEED_TS_SECS + 60);
        let foreign_ctx = test_ctx("subj-dev25-foreign", DEV31_SEED_TS_SECS + 60);
        let member_ctx = test_ctx("subj-dev25-member", DEV31_SEED_TS_SECS + 60);
        let mod_ctx = test_ctx("subj-dev25-mod", DEV31_SEED_TS_SECS + 60);

        // Foreign owner on proj-alpha -> 404 NOT_FOUND
        let foreign_read = handle_grant_read(
            &authority,
            &entry,
            &spaces,
            &foreign_ctx,
            &json!({
                "request_id": "req-foreign-read",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "grant_id": GRANT_ALPHA_SEED_1 },
            }),
        )
        .expect_err("foreign tenant must receive 404");
        assert_eq!(foreign_read.status, 404);

        // Alpha owner attempting to read beta grant under proj-alpha -> 404 NOT_FOUND
        let cross_grant = handle_grant_read(
            &authority,
            &entry,
            &spaces,
            &owner_ctx,
            &json!({
                "request_id": "req-cross-read",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "grant_id": GRANT_BETA_SEED_1 },
            }),
        )
        .expect_err("cross-tenant grant_id must return 404");
        assert_eq!(cross_grant.status, 404);

        // Alpha owner attempting to grant beta resource under proj-alpha -> 404 NOT_FOUND
        let cross_res = handle_grant_grant(
            &authority,
            &mut entry,
            &mut spaces,
            &owner_ctx,
            &json!({
                "request_id": "req-cross-res",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "grant_id": "grant-cross-1",
                    "resource_id": RESOURCE_BETA_APP,
                    "subject_selector": "subj-dev25-member",
                    "reason": "Cross-tenant resource grant attempt",
                },
                "idempotency_key": "idem-cross-res",
                "expected_version": 1,
            }),
        )
        .expect_err("cross-tenant resource must fail closed");
        assert_eq!(cross_res.status, 404);

        // Moderator lacks AccessManage -> 403 FORBIDDEN on grant.grant, allowed on grant.read
        let mod_grant_err = handle_grant_grant(
            &authority,
            &mut entry,
            &mut spaces,
            &mod_ctx,
            &json!({
                "request_id": "req-mod-grant",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "grant_id": "grant-mod-1",
                    "resource_id": RESOURCE_ALPHA_APP,
                    "subject_selector": "subj-dev25-applicant",
                    "reason": "Mod cannot grant",
                },
                "idempotency_key": "idem-mod-1",
                "expected_version": 1,
            }),
        )
        .expect_err("mod lacking AccessManage must get 403");
        assert_eq!(mod_grant_err.status, 403);

        let mod_read_ok = handle_grant_read(
            &authority,
            &entry,
            &spaces,
            &mod_ctx,
            &json!({
                "request_id": "req-mod-read",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "grant_id": GRANT_ALPHA_SEED_1 },
            }),
        )
        .expect("mod with GrantRead can read alpha grant");
        assert_eq!(mod_read_ok.envelope["result"]["grant_id"], GRANT_ALPHA_SEED_1);
        assert_eq!(mod_read_ok.envelope["result"]["observation_state"], "UNKNOWN");
        assert!(mod_read_ok.envelope["result"]["observed_at"].is_null());

        // Member can read own grant (`GRANT_ALPHA_SEED_1`), gets 403 on other subject's grant (`GRANT_ALPHA_LEGACY_1`)
        let self_read = handle_grant_read(
            &authority,
            &entry,
            &spaces,
            &member_ctx,
            &json!({
                "request_id": "req-self-read",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "grant_id": GRANT_ALPHA_SEED_1 },
            }),
        )
        .expect("member can read own grant");
        assert_eq!(self_read.envelope["result"]["grant_id"], GRANT_ALPHA_SEED_1);

        let other_read = handle_grant_read(
            &authority,
            &entry,
            &spaces,
            &member_ctx,
            &json!({
                "request_id": "req-other-read",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "grant_id": GRANT_ALPHA_LEGACY_1 },
            }),
        )
        .expect_err("member without GrantRead cannot read another subject's grant");
        assert_eq!(other_read.status, 403);

        // Paged grant.list with limit=1 strictly excludes proj-beta grants
        let page1 = handle_grant_list(
            &authority,
            &spaces,
            &owner_ctx,
            &json!({
                "request_id": "req-list-1",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "page": { "limit": 1 },
                },
            }),
        )
        .expect("list page 1 succeeds");
        let ids1 = page1.envelope["result"]["grant_ids"].as_array().unwrap();
        assert_eq!(ids1.len(), 1);
        let cursor1 = page1.envelope["result"]["next_cursor"]
            .as_str()
            .expect("next_cursor expected for 2 alpha grants");

        let page2 = handle_grant_list(
            &authority,
            &spaces,
            &owner_ctx,
            &json!({
                "request_id": "req-list-2",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "page": { "limit": 1, "cursor": cursor1 },
                },
            }),
        )
        .expect("list page 2 succeeds");
        let ids2 = page2.envelope["result"]["grant_ids"].as_array().unwrap();
        assert_eq!(ids2.len(), 1);
        assert!(page2.envelope["result"]["next_cursor"].is_null());
        assert_ne!(ids1[0], ids2[0]);
        assert_ne!(ids1[0], GRANT_BETA_SEED_1);
        assert_ne!(ids2[0], GRANT_BETA_SEED_1);
    }
}
