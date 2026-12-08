//! DEV-36 Wave 2 (S4 ownership): OP Case Opening, Independent JIT Request/Decide/Revoke
//! & Redacted Diagnostics Read (`CR-14.op.*`, `CR-10.op.case.diagnostics.read.v1`).
//!
//! Security & architectural invariants:
//! - Strictly enforces dedicated OP lane separation via `authz::require_op_lane` /
//!   `authz::is_op_eligible`: regular tenant-only actors (`owner`, `admin`, `mod`, `member`)
//!   always fail closed with `403 OP_LANE_REQUIRED`.
//! - Enforces independent two-person JIT approval: `ctx.subject_id == jit.requester_id`
//!   fails closed with `403 SELF_APPROVAL_FORBIDDEN`.
//! - Enforces strict JIT time-bounded expiry (`effective_now >= expires_at_secs -> 403 JIT_EXPIRED`),
//!   revocation (`403 JIT_NOT_ACTIVE`), and case binding (`403 JIT_CASE_MISMATCH`).
//! - Redacted diagnostics always return `tenant_redacted: true` and `secrets_stripped: true`
//!   without expanding tenant visibility.
//! - Uses caller-supplied UTC `ctx.now_secs` / `input.now_secs` only; zero ambient clock calls,
//!   zero let-chains, zero reserved Rust 2024 `gen` identifiers, strictly ASCII English strings.

use super::{
    PortalContext, PortalOutcome, PortalSecurityReferencesInput, PortalWireScope, authz,
    check_idempotency, ensure_not_bootstrap, format_utc_rfc3339, fresh_id, op_case_to_wire,
    op_jit_grant_to_wire, push_audit_entry, record_commit_receipt, sha256_payload_hex,
    store_idempotency, wrap_ok,
    model::{
        MAX_OP_JIT_DURATION_SECS, MAX_PORTAL_TEXT_LEN, MIN_OP_JIT_DURATION_SECS, OpCaseRecord,
        OpCaseStateKind, OpJitGrantRecord, OpJitStateKind, PortalCapability, PortalError,
        PortalState, is_valid_opaque_id,
    },
};
use crate::authority::model::AuthorityState;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;

const CMD_OP_CASE_OPEN: &str = "CR-14.op.case.open.v1";
const CMD_OP_JIT_REQUEST: &str = "CR-14.op.jit.request.v1";
const CMD_OP_JIT_DECIDE: &str = "CR-14.op.jit.decide.v1";
const CMD_OP_JIT_REVOKE: &str = "CR-14.op.jit.revoke.v1";
const MAX_JIT_ACTIONS: usize = 16;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum OpJitDecision {
    Approve,
    Deny,
}

impl OpJitDecision {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Approve => "APPROVE",
            Self::Deny => "DENY",
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OpCaseOpenInput {
    ticket_id: String,
    reason: String,
    target_resource_id: String,
    duration_seconds: i64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OpCaseOpenRequest {
    request_id: String,
    scope: PortalWireScope,
    input: OpCaseOpenInput,
    #[serde(default)]
    idempotency_key: Option<String>,
    #[serde(default)]
    expected_version: Option<u64>,
    #[serde(default)]
    security_references: Option<PortalSecurityReferencesInput>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OpJitRequestInput {
    case_id: String,
    #[serde(default)]
    expected_case_version: Option<u64>,
    actions: Vec<String>,
    duration_seconds: i64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OpJitRequestEnvelope {
    request_id: String,
    scope: PortalWireScope,
    input: OpJitRequestInput,
    #[serde(default)]
    idempotency_key: Option<String>,
    #[serde(default)]
    expected_version: Option<u64>,
    #[serde(default)]
    security_references: Option<PortalSecurityReferencesInput>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OpJitDecideInput {
    jit_id: String,
    #[serde(default)]
    expected_version: Option<u64>,
    decision: OpJitDecision,
    #[serde(default)]
    reason: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OpJitDecideRequest {
    request_id: String,
    scope: PortalWireScope,
    input: OpJitDecideInput,
    #[serde(default)]
    idempotency_key: Option<String>,
    #[serde(default)]
    expected_version: Option<u64>,
    #[serde(default)]
    security_references: Option<PortalSecurityReferencesInput>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OpJitRevokeInput {
    jit_id: String,
    #[serde(default)]
    expected_version: Option<u64>,
    #[serde(default)]
    close_case: bool,
    reason: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OpJitRevokeRequest {
    request_id: String,
    scope: PortalWireScope,
    input: OpJitRevokeInput,
    #[serde(default)]
    idempotency_key: Option<String>,
    #[serde(default)]
    expected_version: Option<u64>,
    #[serde(default)]
    security_references: Option<PortalSecurityReferencesInput>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OpCaseDiagnosticsReadInput {
    operator_case_id: String,
    jit_grant_id: String,
    operation_id: String,
    #[serde(default)]
    now_secs: Option<i64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OpCaseDiagnosticsReadRequest {
    request_id: String,
    scope: PortalWireScope,
    input: OpCaseDiagnosticsReadInput,
    #[serde(default)]
    security_references: Option<PortalSecurityReferencesInput>,
}

fn resolve_idempotency_key<'a>(
    body_key: Option<&'a str>,
    ctx: &'a PortalContext<'_>,
) -> Result<&'a str, PortalError> {
    let key = body_key.or(ctx.idempotency_key).unwrap_or("");
    if !is_valid_opaque_id(key) {
        return Err(PortalError::invalid_request_field(
            "INVALID_IDEMPOTENCY_KEY",
            "idempotency_key",
            "FORMAT",
        ));
    }
    Ok(key)
}

fn validate_text(
    raw: &str,
    field: &str,
    require_non_empty: bool,
) -> Result<String, PortalError> {
    if raw.contains('<')
        || raw.contains('>')
        || raw.chars().any(|c| c.is_control() && c != '\n')
    {
        return Err(PortalError::invalid_request_field(
            "TEXT_FORBIDDEN_CHARS",
            field,
            "FORMAT",
        ));
    }
    let trimmed = raw.trim();
    if require_non_empty && trimmed.is_empty() {
        return Err(PortalError::invalid_request_field(
            "TEXT_REQUIRED",
            field,
            "REQUIRED",
        ));
    }
    if trimmed.chars().count() > MAX_PORTAL_TEXT_LEN {
        return Err(PortalError::invalid_request_field(
            "TEXT_TOO_LONG",
            field,
            "RANGE",
        ));
    }
    Ok(trimmed.to_owned())
}

fn validate_duration_seconds(secs: i64) -> Result<i64, PortalError> {
    if !(MIN_OP_JIT_DURATION_SECS..=MAX_OP_JIT_DURATION_SECS).contains(&secs) {
        return Err(PortalError::invalid_request_field(
            "INVALID_DURATION_SECONDS",
            "input.duration_seconds",
            "RANGE",
        ));
    }
    Ok(secs)
}

fn validate_jit_actions(raw: &[String]) -> Result<Vec<String>, PortalError> {
    if raw.is_empty() || raw.len() > MAX_JIT_ACTIONS {
        return Err(PortalError::invalid_request_field(
            "INVALID_JIT_ACTIONS",
            "input.actions",
            "RANGE",
        ));
    }
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut clean: Vec<String> = Vec::with_capacity(raw.len());
    for action in raw {
        let trimmed = action.trim();
        if !is_valid_opaque_id(trimmed) {
            return Err(PortalError::invalid_request_field(
                "INVALID_JIT_ACTION",
                "input.actions",
                "FORMAT",
            ));
        }
        let owned = trimmed.to_owned();
        if seen.insert(owned.clone()) {
            clean.push(owned);
        }
    }
    Ok(clean)
}

/// Handles `CR-14.op.case.open.v1` (OP eligible + `PortalCapability::PortalOpCase`).
pub fn handle_op_case_open(
    authority: &AuthorityState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    ensure_not_bootstrap(ctx)?;

    let req: OpCaseOpenRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| PortalError::invalid_request("INVALID_OP_CASE_OPEN_REQUEST"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(PortalError::invalid_request_field(
            "INVALID_REQUEST_ID",
            "request_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.input.ticket_id) {
        return Err(PortalError::invalid_request_field(
            "INVALID_TICKET_ID",
            "input.ticket_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.input.target_resource_id) {
        return Err(PortalError::invalid_request_field(
            "INVALID_TARGET_RESOURCE_ID",
            "input.target_resource_id",
            "FORMAT",
        ));
    }
    if let Some(ev) = req.expected_version {
        if ev < 1 {
            return Err(PortalError::invalid_request_field(
                "INVALID_EXPECTED_VERSION",
                "expected_version",
                "RANGE",
            ));
        }
    }
    let _sec_refs = &req.security_references;
    let idempotency_key = resolve_idempotency_key(req.idempotency_key.as_deref(), ctx)?;
    let reason = validate_text(&req.input.reason, "input.reason", true)?;
    let duration_seconds = validate_duration_seconds(req.input.duration_seconds)?;
    let (tenant_id, _scope_res_id) = req.scope.require_tenant_scope()?;

    authz::require_op_lane(authority, portal, ctx, &tenant_id, PortalCapability::PortalOpCase)?;

    let payload_sha = sha256_payload_hex(
        CMD_OP_CASE_OPEN,
        &json!({
            "tenant_id": tenant_id,
            "ticket_id": req.input.ticket_id,
            "target_resource_id": req.input.target_resource_id,
            "reason": reason,
            "duration_seconds": duration_seconds,
        }),
    );
    if let Some(prev) = check_idempotency(
        portal,
        CMD_OP_CASE_OPEN,
        ctx.subject_id,
        idempotency_key,
        &payload_sha,
    )? {
        return Ok(PortalOutcome::read_only(wrap_ok(
            &req.request_id,
            prev,
            ctx.correlation_id,
        )));
    }

    let Some(ticket) = portal.tickets.get(&req.input.ticket_id) else {
        return Err(PortalError::not_found_with_code(
            "TICKET_NOT_FOUND",
            "TICKET_NOT_FOUND",
        ));
    };
    if ticket.tenant_id != tenant_id {
        return Err(PortalError::not_found_with_code(
            "TICKET_NOT_FOUND",
            "TICKET_NOT_FOUND",
        ));
    }

    let case_id = fresh_id(portal, "opcase");
    let case_rec = OpCaseRecord {
        case_id: case_id.clone(),
        tenant_id: tenant_id.clone(),
        ticket_id: req.input.ticket_id.clone(),
        target_resource_id: req.input.target_resource_id.clone(),
        requester_id: ctx.subject_id.to_owned(),
        reason: reason.clone(),
        duration_seconds,
        state: OpCaseStateKind::Open,
        version: 1,
        created_at_secs: ctx.now_secs,
        updated_at_secs: ctx.now_secs,
        closed_at_secs: None,
    };
    let case_wire = op_case_to_wire(&case_rec);
    portal.op_cases.insert(case_id.clone(), case_rec);

    let state_version = portal.bump_version();
    let _receipt = record_commit_receipt(portal, CMD_OP_CASE_OPEN, ctx, &tenant_id, &case_id, 1);
    push_audit_entry(
        portal,
        ctx,
        &tenant_id,
        CMD_OP_CASE_OPEN,
        &case_id,
        "OPEN",
        true,
        format!(
            "Opened OP case {} for ticket {} on resource {}",
            case_id, req.input.ticket_id, req.input.target_resource_id
        ),
    );

    let result = json!({
        "case": case_wire,
        "case_id": case_id,
        "state_version": state_version,
    });
    store_idempotency(
        portal,
        CMD_OP_CASE_OPEN,
        ctx.subject_id,
        idempotency_key,
        payload_sha,
        result.clone(),
        ctx.now_secs,
    );

    Ok(PortalOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

/// Handles `CR-14.op.jit.request.v1` (OP eligible + `PortalCapability::PortalOpCase`).
pub fn handle_op_jit_request(
    authority: &AuthorityState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    ensure_not_bootstrap(ctx)?;

    let req: OpJitRequestEnvelope = serde_json::from_value(req_val.clone())
        .map_err(|_| PortalError::invalid_request("INVALID_OP_JIT_REQUEST"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(PortalError::invalid_request_field(
            "INVALID_REQUEST_ID",
            "request_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.input.case_id) {
        return Err(PortalError::invalid_request_field(
            "INVALID_CASE_ID",
            "input.case_id",
            "FORMAT",
        ));
    }
    let expected_case_version = req
        .input
        .expected_case_version
        .or(req.expected_version)
        .or(ctx.expected_version)
        .unwrap_or(0);
    if expected_case_version < 1 {
        return Err(PortalError::invalid_request_field(
            "INVALID_EXPECTED_CASE_VERSION",
            "input.expected_case_version",
            "RANGE",
        ));
    }
    let _sec_refs = &req.security_references;
    let idempotency_key = resolve_idempotency_key(req.idempotency_key.as_deref(), ctx)?;
    let actions = validate_jit_actions(&req.input.actions)?;
    let duration_seconds = validate_duration_seconds(req.input.duration_seconds)?;
    let (tenant_id, _scope_res_id) = req.scope.require_tenant_scope()?;

    authz::require_op_lane(authority, portal, ctx, &tenant_id, PortalCapability::PortalOpCase)?;

    let payload_sha = sha256_payload_hex(
        CMD_OP_JIT_REQUEST,
        &json!({
            "tenant_id": tenant_id,
            "case_id": req.input.case_id,
            "expected_case_version": expected_case_version,
            "actions": actions,
            "duration_seconds": duration_seconds,
        }),
    );
    if let Some(prev) = check_idempotency(
        portal,
        CMD_OP_JIT_REQUEST,
        ctx.subject_id,
        idempotency_key,
        &payload_sha,
    )? {
        return Ok(PortalOutcome::read_only(wrap_ok(
            &req.request_id,
            prev,
            ctx.correlation_id,
        )));
    }

    let Some(op_case) = portal.op_cases.get(&req.input.case_id) else {
        return Err(PortalError::not_found_with_code(
            "OP_CASE_NOT_FOUND",
            "OP_CASE_NOT_FOUND",
        ));
    };
    if op_case.tenant_id != tenant_id {
        return Err(PortalError::not_found_with_code(
            "OP_CASE_NOT_FOUND",
            "OP_CASE_NOT_FOUND",
        ));
    }
    if op_case.state != OpCaseStateKind::Open {
        return Err(PortalError::conflict_with_code(
            "OP_CASE_CLOSED",
            "OP_CASE_CLOSED",
        ));
    }
    if op_case.version != expected_case_version {
        return Err(PortalError::version_conflict("OP_CASE_VERSION_CONFLICT"));
    }

    let jit_id = fresh_id(portal, "opjit");
    let jit_rec = OpJitGrantRecord {
        jit_id: jit_id.clone(),
        case_id: req.input.case_id.clone(),
        tenant_id: tenant_id.clone(),
        requester_id: ctx.subject_id.to_owned(),
        approver_id: None,
        actions,
        duration_seconds,
        state: OpJitStateKind::Pending,
        reason: None,
        version: 1,
        created_at_secs: ctx.now_secs,
        approved_at_secs: None,
        expires_at_secs: None,
        revoked_at_secs: None,
    };
    let jit_wire = op_jit_grant_to_wire(&jit_rec, ctx.now_secs);
    portal.jit_grants.insert(jit_id.clone(), jit_rec);

    let state_version = portal.bump_version();
    let _receipt = record_commit_receipt(portal, CMD_OP_JIT_REQUEST, ctx, &tenant_id, &jit_id, 1);
    push_audit_entry(
        portal,
        ctx,
        &tenant_id,
        CMD_OP_JIT_REQUEST,
        &jit_id,
        "PENDING",
        true,
        format!(
            "Requested OP JIT grant {} for case {} ({}s)",
            jit_id, req.input.case_id, duration_seconds
        ),
    );

    let result = json!({
        "jit_grant": jit_wire,
        "jit_id": jit_id,
        "state_version": state_version,
    });
    store_idempotency(
        portal,
        CMD_OP_JIT_REQUEST,
        ctx.subject_id,
        idempotency_key,
        payload_sha,
        result.clone(),
        ctx.now_secs,
    );

    Ok(PortalOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

/// Handles `CR-14.op.jit.decide.v1` (independent OP authorizer; strictly rejects self-approval).
pub fn handle_op_jit_decide(
    authority: &AuthorityState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    ensure_not_bootstrap(ctx)?;

    let req: OpJitDecideRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| PortalError::invalid_request("INVALID_OP_JIT_DECIDE_REQUEST"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(PortalError::invalid_request_field(
            "INVALID_REQUEST_ID",
            "request_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.input.jit_id) {
        return Err(PortalError::invalid_request_field(
            "INVALID_JIT_ID",
            "input.jit_id",
            "FORMAT",
        ));
    }
    let expected_version = req
        .input
        .expected_version
        .or(req.expected_version)
        .or(ctx.expected_version)
        .unwrap_or(0);
    if expected_version < 1 {
        return Err(PortalError::invalid_request_field(
            "INVALID_EXPECTED_VERSION",
            "input.expected_version",
            "RANGE",
        ));
    }
    let clean_reason = match req.input.reason.as_deref() {
        Some(raw) => {
            let trimmed = validate_text(raw, "input.reason", false)?;
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed)
            }
        }
        None => None,
    };
    let _sec_refs = &req.security_references;
    let idempotency_key = resolve_idempotency_key(req.idempotency_key.as_deref(), ctx)?;
    let (tenant_id, _scope_res_id) = req.scope.require_tenant_scope()?;

    authz::require_op_lane(
        authority,
        portal,
        ctx,
        &tenant_id,
        PortalCapability::PortalOpJitAuthorize,
    )?;

    let payload_sha = sha256_payload_hex(
        CMD_OP_JIT_DECIDE,
        &json!({
            "tenant_id": tenant_id,
            "jit_id": req.input.jit_id,
            "expected_version": expected_version,
            "decision": req.input.decision.as_str(),
            "reason": clean_reason,
        }),
    );
    if let Some(prev) = check_idempotency(
        portal,
        CMD_OP_JIT_DECIDE,
        ctx.subject_id,
        idempotency_key,
        &payload_sha,
    )? {
        return Ok(PortalOutcome::read_only(wrap_ok(
            &req.request_id,
            prev,
            ctx.correlation_id,
        )));
    }

    let Some(existing) = portal.jit_grants.get(&req.input.jit_id).cloned() else {
        return Err(PortalError::not_found_with_code(
            "JIT_GRANT_NOT_FOUND",
            "JIT_GRANT_NOT_FOUND",
        ));
    };
    if existing.tenant_id != tenant_id {
        return Err(PortalError::not_found_with_code(
            "JIT_GRANT_NOT_FOUND",
            "JIT_GRANT_NOT_FOUND",
        ));
    }

    // Fail-closed independent two-person approval: requester CANNOT approve or decide own JIT.
    if ctx.subject_id == existing.requester_id {
        return Err(PortalError::forbidden_with_code(
            "SELF_APPROVAL_FORBIDDEN",
            "SELF_APPROVAL_FORBIDDEN",
        ));
    }

    if existing.version != expected_version {
        return Err(PortalError::version_conflict("JIT_VERSION_CONFLICT"));
    }
    if existing.state != OpJitStateKind::Pending {
        return Err(PortalError::invalid_state("JIT_NOT_PENDING"));
    }

    if req.input.decision == OpJitDecision::Approve {
        let case_open = portal
            .op_cases
            .get(&existing.case_id)
            .is_some_and(|c| c.tenant_id == tenant_id && c.state == OpCaseStateKind::Open);
        if !case_open {
            return Err(PortalError::conflict_with_code(
                "OP_CASE_CLOSED",
                "OP_CASE_CLOSED",
            ));
        }
    }

    let new_ver = existing.version.saturating_add(1);
    let mut updated = existing;
    updated.version = new_ver;
    updated.approver_id = Some(ctx.subject_id.to_owned());
    updated.reason = clean_reason;
    match req.input.decision {
        OpJitDecision::Approve => {
            updated.state = OpJitStateKind::Active;
            updated.approved_at_secs = Some(ctx.now_secs);
            updated.expires_at_secs = Some(ctx.now_secs.saturating_add(updated.duration_seconds));
        }
        OpJitDecision::Deny => {
            updated.state = OpJitStateKind::Denied;
        }
    }

    let jit_id = updated.jit_id.clone();
    let outcome_state = updated.state.as_str();
    let jit_wire = op_jit_grant_to_wire(&updated, ctx.now_secs);
    portal.jit_grants.insert(jit_id.clone(), updated);

    let state_version = portal.bump_version();
    let _receipt =
        record_commit_receipt(portal, CMD_OP_JIT_DECIDE, ctx, &tenant_id, &jit_id, new_ver);
    push_audit_entry(
        portal,
        ctx,
        &tenant_id,
        CMD_OP_JIT_DECIDE,
        &jit_id,
        outcome_state,
        true,
        format!(
            "Independent OP authorizer {} decided {} on JIT {}",
            ctx.subject_id,
            req.input.decision.as_str(),
            jit_id
        ),
    );

    let result = json!({
        "jit_grant": jit_wire,
        "jit_id": jit_id,
        "decision": req.input.decision.as_str(),
        "state_version": state_version,
    });
    store_idempotency(
        portal,
        CMD_OP_JIT_DECIDE,
        ctx.subject_id,
        idempotency_key,
        payload_sha,
        result.clone(),
        ctx.now_secs,
    );

    Ok(PortalOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

/// Handles `CR-14.op.jit.revoke.v1` (OP requester or authorizer; optional `close_case`).
pub fn handle_op_jit_revoke(
    authority: &AuthorityState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    ensure_not_bootstrap(ctx)?;

    let req: OpJitRevokeRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| PortalError::invalid_request("INVALID_OP_JIT_REVOKE_REQUEST"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(PortalError::invalid_request_field(
            "INVALID_REQUEST_ID",
            "request_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.input.jit_id) {
        return Err(PortalError::invalid_request_field(
            "INVALID_JIT_ID",
            "input.jit_id",
            "FORMAT",
        ));
    }
    let expected_version = req
        .input
        .expected_version
        .or(req.expected_version)
        .or(ctx.expected_version)
        .unwrap_or(0);
    if expected_version < 1 {
        return Err(PortalError::invalid_request_field(
            "INVALID_EXPECTED_VERSION",
            "input.expected_version",
            "RANGE",
        ));
    }
    let _sec_refs = &req.security_references;
    let idempotency_key = resolve_idempotency_key(req.idempotency_key.as_deref(), ctx)?;
    let reason = validate_text(&req.input.reason, "input.reason", true)?;
    let (tenant_id, _scope_res_id) = req.scope.require_tenant_scope()?;

    if !authz::is_op_eligible(authority, portal, &tenant_id, ctx.subject_id, ctx.now_secs) {
        return Err(PortalError::op_lane_required());
    }
    let can_revoke = authz::has_portal_capability(
        authority,
        portal,
        &tenant_id,
        ctx.subject_id,
        PortalCapability::PortalOpCase,
        ctx.now_secs,
    ) || authz::has_portal_capability(
        authority,
        portal,
        &tenant_id,
        ctx.subject_id,
        PortalCapability::PortalOpJitAuthorize,
        ctx.now_secs,
    );
    if !can_revoke {
        return Err(PortalError::op_lane_required());
    }

    let payload_sha = sha256_payload_hex(
        CMD_OP_JIT_REVOKE,
        &json!({
            "tenant_id": tenant_id,
            "jit_id": req.input.jit_id,
            "expected_version": expected_version,
            "close_case": req.input.close_case,
            "reason": reason,
        }),
    );
    if let Some(prev) = check_idempotency(
        portal,
        CMD_OP_JIT_REVOKE,
        ctx.subject_id,
        idempotency_key,
        &payload_sha,
    )? {
        return Ok(PortalOutcome::read_only(wrap_ok(
            &req.request_id,
            prev,
            ctx.correlation_id,
        )));
    }

    let Some(existing) = portal.jit_grants.get(&req.input.jit_id).cloned() else {
        return Err(PortalError::not_found_with_code(
            "JIT_GRANT_NOT_FOUND",
            "JIT_GRANT_NOT_FOUND",
        ));
    };
    if existing.tenant_id != tenant_id {
        return Err(PortalError::not_found_with_code(
            "JIT_GRANT_NOT_FOUND",
            "JIT_GRANT_NOT_FOUND",
        ));
    }
    if existing.version != expected_version {
        return Err(PortalError::version_conflict("JIT_VERSION_CONFLICT"));
    }
    if existing.state == OpJitStateKind::Revoked || existing.state == OpJitStateKind::Denied {
        return Err(PortalError::invalid_state("JIT_ALREADY_TERMINAL"));
    }

    let new_ver = existing.version.saturating_add(1);
    let case_id = existing.case_id.clone();
    let mut updated_jit = existing;
    updated_jit.version = new_ver;
    updated_jit.state = OpJitStateKind::Revoked;
    updated_jit.revoked_at_secs = Some(ctx.now_secs);
    updated_jit.reason = Some(reason.clone());

    let jit_id = updated_jit.jit_id.clone();
    let jit_wire = op_jit_grant_to_wire(&updated_jit, ctx.now_secs);
    portal.jit_grants.insert(jit_id.clone(), updated_jit);

    let mut closed_case_wire = Value::Null;
    if req.input.close_case {
        if let Some(op_case) = portal.op_cases.get_mut(&case_id) {
            if op_case.tenant_id == tenant_id && op_case.state == OpCaseStateKind::Open {
                op_case.state = OpCaseStateKind::Closed;
                op_case.closed_at_secs = Some(ctx.now_secs);
                op_case.updated_at_secs = ctx.now_secs;
                op_case.version = op_case.version.saturating_add(1);
            }
            closed_case_wire = op_case_to_wire(op_case);
        }
    }

    let state_version = portal.bump_version();
    let _receipt =
        record_commit_receipt(portal, CMD_OP_JIT_REVOKE, ctx, &tenant_id, &jit_id, new_ver);
    push_audit_entry(
        portal,
        ctx,
        &tenant_id,
        CMD_OP_JIT_REVOKE,
        &jit_id,
        "REVOKED",
        true,
        format!(
            "Revoked OP JIT {} (close_case={}): {}",
            jit_id, req.input.close_case, reason
        ),
    );

    let result = json!({
        "jit_grant": jit_wire,
        "jit_id": jit_id,
        "case": closed_case_wire,
        "case_closed": req.input.close_case,
        "state_version": state_version,
    });
    store_idempotency(
        portal,
        CMD_OP_JIT_REVOKE,
        ctx.subject_id,
        idempotency_key,
        payload_sha,
        result.clone(),
        ctx.now_secs,
    );

    Ok(PortalOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

/// Handles `CR-10.op.case.diagnostics.read.v1` (read-only; OP lane + active unexpired JIT).
pub fn handle_op_case_diagnostics_read(
    authority: &AuthorityState,
    portal: &PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    ensure_not_bootstrap(ctx)?;

    let req: OpCaseDiagnosticsReadRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| PortalError::invalid_request("INVALID_OP_DIAGNOSTICS_READ_REQUEST"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(PortalError::invalid_request_field(
            "INVALID_REQUEST_ID",
            "request_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.input.operator_case_id) {
        return Err(PortalError::invalid_request_field(
            "INVALID_OPERATOR_CASE_ID",
            "input.operator_case_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.input.jit_grant_id) {
        return Err(PortalError::invalid_request_field(
            "INVALID_JIT_GRANT_ID",
            "input.jit_grant_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.input.operation_id) {
        return Err(PortalError::invalid_request_field(
            "INVALID_OPERATION_ID",
            "input.operation_id",
            "FORMAT",
        ));
    }
    let _sec_refs = &req.security_references;
    let (tenant_id, _scope_res_id) = req.scope.require_tenant_scope()?;

    authz::require_op_lane(authority, portal, ctx, &tenant_id, PortalCapability::PortalOpRead)?;

    let Some(op_case) = portal.op_cases.get(&req.input.operator_case_id) else {
        return Err(PortalError::not_found_with_code(
            "OP_CASE_NOT_FOUND",
            "OP_CASE_NOT_FOUND",
        ));
    };
    if op_case.tenant_id != tenant_id {
        return Err(PortalError::not_found_with_code(
            "OP_CASE_NOT_FOUND",
            "OP_CASE_NOT_FOUND",
        ));
    }
    if op_case.state != OpCaseStateKind::Open {
        return Err(PortalError::forbidden_with_code(
            "OP_CASE_CLOSED",
            "OP_CASE_CLOSED",
        ));
    }

    let Some(jit) = portal.jit_grants.get(&req.input.jit_grant_id) else {
        return Err(PortalError::forbidden_with_code(
            "JIT_NOT_FOUND",
            "JIT_NOT_FOUND",
        ));
    };
    if jit.tenant_id != tenant_id || jit.case_id != op_case.case_id {
        return Err(PortalError::forbidden_with_code(
            "JIT_CASE_MISMATCH",
            "JIT_CASE_MISMATCH",
        ));
    }
    if jit.state != OpJitStateKind::Active {
        return Err(PortalError::forbidden_with_code(
            "JIT_NOT_ACTIVE",
            "JIT_NOT_ACTIVE",
        ));
    }

    let effective_now = req.input.now_secs.unwrap_or(ctx.now_secs);
    let expired = match jit.expires_at_secs {
        Some(exp) => effective_now >= exp,
        None => true,
    };
    if expired {
        return Err(PortalError::forbidden_with_code(
            "JIT_EXPIRED",
            "JIT_EXPIRED",
        ));
    }

    let Some(diag) = portal.redacted_diagnostics.values().find(|d| {
        d.tenant_id == tenant_id
            && (d.operation_id == req.input.operation_id
                || d.diagnostic_ref_id == req.input.operation_id)
    }) else {
        return Err(PortalError::not_found_with_code(
            "DIAGNOSTIC_NOT_FOUND",
            "DIAGNOSTIC_NOT_FOUND",
        ));
    };

    let result = json!({
        "operator_case_id": op_case.case_id,
        "jit_grant_id": jit.jit_id,
        "diagnostic_ref_id": diag.diagnostic_ref_id,
        "operation_id": diag.operation_id,
        "resource_id": diag.resource_id,
        "visibility": "OP_REDACTED",
        "tenant_redacted": true,
        "secrets_stripped": true,
        "reason_codes": diag.reason_codes,
        "summary": diag.summary,
        "created_at": format_utc_rfc3339(diag.created_at_secs),
        "evaluated_at": format_utc_rfc3339(effective_now),
    });

    Ok(PortalOutcome::read_only(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core_ops::{
        entry::model::RESOURCE_ALPHA_PRIMARY,
        portal::model::{
            DEV36_SEED_TS_SECS, SEED_DIAGNOSTIC_REF_ID, SupportTicketRecord, TicketKind,
            TicketState,
        },
    };

    fn seeded_with_ticket() -> (AuthorityState, PortalState) {
        let auth = AuthorityState::default();
        let mut portal = PortalState::default();
        portal.seed_synthetic_dev36(DEV36_SEED_TS_SECS);
        portal.tickets.insert(
            "tkt-alpha-1".to_owned(),
            SupportTicketRecord {
                ticket_id: "tkt-alpha-1".to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                author_subject_id: "subj-dev25-member".to_owned(),
                kind: TicketKind::General,
                state: TicketState::Escalated,
                subject_title: "Delivery diagnostic handoff".to_owned(),
                body: "Please check synthetic outbox retry status.".to_owned(),
                restriction_id: None,
                topic_resource_id: Some(RESOURCE_ALPHA_PRIMARY.to_owned()),
                assignee_id: Some("subj-dev25-mod".to_owned()),
                escalated_queue_id: Some("queue-op-1".to_owned()),
                resolution_note: None,
                appeal_decision: None,
                appeal_reason_code: None,
                messages: Vec::new(),
                linked_diagnostics: Vec::new(),
                version: 1,
                created_at_secs: DEV36_SEED_TS_SECS,
                updated_at_secs: DEV36_SEED_TS_SECS,
            },
        );
        (auth, portal)
    }

    fn make_ctx(subject_id: &'static str, now_secs: i64) -> PortalContext<'static> {
        PortalContext {
            subject_id,
            session_id: "sess-op-handoff-1",
            session_purpose: "STANDARD",
            session_expires_at_secs: now_secs + 3600,
            audience_bot_id: "bot-dev25-alpha",
            locale: "en",
            correlation_id: "corr-op-handoff",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }

    #[test]
    fn tenant_only_actors_rejected_with_403_op_lane_required() {
        let (auth, mut portal) = seeded_with_ticket();
        let now = DEV36_SEED_TS_SECS + 60;

        for actor in ["subj-dev25-owner", "subj-dev25-mod", "subj-dev25-member"] {
            let ctx = make_ctx(actor, now);
            let err = handle_op_case_open(
                &auth,
                &mut portal,
                &ctx,
                &json!({
                    "request_id": "req-op-deny",
                    "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                    "input": {
                        "ticket_id": "tkt-alpha-1",
                        "reason": "Tenant actor attempt",
                        "target_resource_id": RESOURCE_ALPHA_PRIMARY,
                        "duration_seconds": 600,
                    },
                    "idempotency_key": "idem-op-deny",
                }),
            )
            .expect_err("tenant-only actor must receive 403 OP_LANE_REQUIRED");
            assert_eq!(err.status, 403);
            assert_eq!(err.code, "OP_LANE_REQUIRED");
        }
    }

    #[test]
    fn op_case_independent_jit_self_approval_blocked_diagnostics_expiry_and_revoke() {
        let (auth, mut portal) = seeded_with_ticket();
        let now = DEV36_SEED_TS_SECS + 120;
        let privacy_ctx = make_ctx("subj-dev25-privacy", now);
        let owner_diag_ctx = make_ctx("subj-dev25-owner-diag", now + 5);

        // 1. Missing ticket -> 404 TICKET_NOT_FOUND
        let miss = handle_op_case_open(
            &auth,
            &mut portal,
            &privacy_ctx,
            &json!({
                "request_id": "req-op-miss",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "ticket_id": "tkt-does-not-exist",
                    "reason": "Investigate missing ticket",
                    "target_resource_id": RESOURCE_ALPHA_PRIMARY,
                    "duration_seconds": 300,
                },
                "idempotency_key": "idem-op-miss",
            }),
        )
        .expect_err("missing ticket must return 404");
        assert_eq!(miss.status, 404);
        assert_eq!(miss.code, "TICKET_NOT_FOUND");

        // 2. Open OP case as OP actor `subj-dev25-privacy`
        let open_req = json!({
            "request_id": "req-op-open-1",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "ticket_id": "tkt-alpha-1",
                "reason": "Inspect bounded worker retry telemetry",
                "target_resource_id": RESOURCE_ALPHA_PRIMARY,
                "duration_seconds": 300,
            },
            "idempotency_key": "idem-op-open-1",
        });
        let opened = handle_op_case_open(&auth, &mut portal, &privacy_ctx, &open_req)
            .expect("OP case open succeeds");
        assert!(opened.mutated);
        let case_id = opened.envelope["result"]["case_id"]
            .as_str()
            .unwrap()
            .to_owned();
        assert_eq!(opened.envelope["result"]["case"]["state"], "OPEN");

        // Idempotent replay returns exact receipt read-only
        let open_replay = handle_op_case_open(&auth, &mut portal, &privacy_ctx, &open_req)
            .expect("idempotent open replay succeeds");
        assert!(!open_replay.mutated);
        assert_eq!(open_replay.envelope["result"]["case_id"], case_id);

        // 3. Request JIT grant on case_id as `subj-dev25-privacy`
        let jit_req = handle_op_jit_request(
            &auth,
            &mut portal,
            &privacy_ctx,
            &json!({
                "request_id": "req-jit-1",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "case_id": case_id,
                    "expected_case_version": 1,
                    "actions": ["diagnostics.read"],
                    "duration_seconds": 300,
                },
                "idempotency_key": "idem-jit-1",
            }),
        )
        .expect("OP JIT request succeeds");
        let jit_id = jit_req.envelope["result"]["jit_id"]
            .as_str()
            .unwrap()
            .to_owned();
        assert_eq!(jit_req.envelope["result"]["jit_grant"]["state"], "PENDING");

        // 4. Self-approval MUST fail closed with 403 SELF_APPROVAL_FORBIDDEN
        let self_err = handle_op_jit_decide(
            &auth,
            &mut portal,
            &privacy_ctx,
            &json!({
                "request_id": "req-jit-self",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "jit_id": jit_id,
                    "expected_version": 1,
                    "decision": "APPROVE",
                },
                "idempotency_key": "idem-jit-self",
            }),
        )
        .expect_err("self-approval must be blocked");
        assert_eq!(self_err.status, 403);
        assert_eq!(self_err.code, "SELF_APPROVAL_FORBIDDEN");

        // 5. Independent OP authorizer (`subj-dev25-owner-diag`) approves -> ACTIVE
        let approved = handle_op_jit_decide(
            &auth,
            &mut portal,
            &owner_diag_ctx,
            &json!({
                "request_id": "req-jit-approve",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "jit_id": jit_id,
                    "expected_version": 1,
                    "decision": "APPROVE",
                    "reason": "Independent approval granted",
                },
                "idempotency_key": "idem-jit-approve",
            }),
        )
        .expect("independent OP authorizer approval succeeds");
        assert_eq!(approved.envelope["result"]["jit_grant"]["state"], "ACTIVE");
        assert_eq!(approved.envelope["result"]["jit_grant"]["version"], 2);

        // 6. Redacted diagnostics read succeeds before expiry (now + 10 < now + 5 + 300)
        let diag_ok = handle_op_case_diagnostics_read(
            &auth,
            &portal,
            &privacy_ctx,
            &json!({
                "request_id": "req-diag-ok",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "operator_case_id": case_id,
                    "jit_grant_id": jit_id,
                    "operation_id": SEED_DIAGNOSTIC_REF_ID,
                    "now_secs": now + 10,
                },
            }),
        )
        .expect("redacted diagnostics read succeeds under active JIT");
        assert!(!diag_ok.mutated);
        assert_eq!(diag_ok.envelope["result"]["tenant_redacted"], true);
        assert_eq!(diag_ok.envelope["result"]["secrets_stripped"], true);
        assert_eq!(diag_ok.envelope["result"]["visibility"], "OP_REDACTED");

        // 7. At exact expiry (now + 5 + 300) -> 403 JIT_EXPIRED
        let diag_exp = handle_op_case_diagnostics_read(
            &auth,
            &portal,
            &privacy_ctx,
            &json!({
                "request_id": "req-diag-exp",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "operator_case_id": case_id,
                    "jit_grant_id": jit_id,
                    "operation_id": SEED_DIAGNOSTIC_REF_ID,
                    "now_secs": now + 305,
                },
            }),
        )
        .expect_err("expired JIT must fail with 403 JIT_EXPIRED");
        assert_eq!(diag_exp.status, 403);
        assert_eq!(diag_exp.code, "JIT_EXPIRED");

        // 8. Revoke JIT & close OP case -> REVOKED + CLOSED, subsequent read -> 403
        let revoked = handle_op_jit_revoke(
            &auth,
            &mut portal,
            &owner_diag_ctx,
            &json!({
                "request_id": "req-jit-revoke",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "jit_id": jit_id,
                    "expected_version": 2,
                    "close_case": true,
                    "reason": "Investigation completed",
                },
                "idempotency_key": "idem-jit-revoke",
            }),
        )
        .expect("JIT revoke + close case succeeds");
        assert_eq!(revoked.envelope["result"]["jit_grant"]["state"], "REVOKED");
        assert_eq!(revoked.envelope["result"]["case"]["state"], "CLOSED");
        assert!(portal.audit_log.iter().all(|a| a.is_op_lane));

        let after_rev = handle_op_case_diagnostics_read(
            &auth,
            &portal,
            &privacy_ctx,
            &json!({
                "request_id": "req-diag-after-rev",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "operator_case_id": case_id,
                    "jit_grant_id": jit_id,
                    "operation_id": SEED_DIAGNOSTIC_REF_ID,
                    "now_secs": now + 10,
                },
            }),
        )
        .expect_err("closed case / revoked JIT must fail 403");
        assert_eq!(after_rev.status, 403);
    }
}
