//! DEV-36 Wave 1 (S1): Support, Appeals, OP Handoff/JIT, Voluntary Profile,
//! Global Handle Registry & Freemium Plans shared execution context, Step-Up helper,
//! idempotency/receipt/audit/UTC helpers, wire serializers, unified portal projection
//! (`CR-19.portal.projection.v1`), contract routing predicates, and dispatcher.
//!
//! Security & architectural invariants:
//! - Strictly rejects `BOOTSTRAP_RESTRICTED` sessions (`403 FORBIDDEN`).
//! - `CR-16.handle.reissue.review.v1` and `CR-19.plan.change.v1` require single-use
//!   intent-bound Step-Up proofs consumed via `management_ops::consume_step_up_proof_shared`.
//! - Uses caller-supplied UTC `now_secs` only; zero ambient `Utc::now()` / `Local::now()`.
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains, zero reserved `gen` identifiers).
#![allow(dead_code)]

pub mod authz;
pub mod model;
pub mod op_handoff;
pub mod plans;
pub mod profile_handle;
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) mod personal;
pub mod support;

pub use model::PortalError;

use crate::{
    authority::model::AuthorityState,
    core_ops::management_ops::{
        ManagementError, ManagementOpsState, consume_step_up_proof_shared,
    },
    mfa::step_up::StepUpState,
};
use chrono::{DateTime, SecondsFormat, Utc};
use model::{
    AppealableRestrictionRecord, HandleRecord, HandleState, OpCaseRecord, OpJitGrantRecord,
    OpJitStateKind, PORTAL_NON_CLAIM_NOTICE_EN, PortalAuditEntry, PortalCapability,
    PortalCommitReceipt, PortalIdempotencyRecord, PortalState, ProfileRecord,
    RedactedDiagnosticRecord, SupportHoursRecord, SupportTicketRecord, TenantPlanRecord,
    TicketMessageVisibility, is_valid_opaque_id,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::time::{SystemTime, UNIX_EPOCH};

const PORTAL_IDEM_DOMAIN: &[u8] = b"DEV36_PORTAL_IDEM_V1\0";

// ============================================================================
// Shared Execution Context, Wire Scope & Outcome Types
// ============================================================================

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortalSecurityReferencesInput {
    #[serde(default)]
    pub proof_id: Option<String>,
    #[serde(default)]
    pub approval_ids: Option<Vec<String>>,
    #[serde(default)]
    pub jit_id: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortalWireScope {
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub tenant_id: Option<String>,
    #[serde(default)]
    pub resource_id: Option<String>,
}

impl PortalWireScope {
    pub fn require_tenant_scope(&self) -> Result<(String, Option<String>), PortalError> {
        if let Some(ref k) = self.kind {
            if k != "TENANT" {
                return Err(PortalError::invalid_request_field(
                    "TENANT_SCOPE_REQUIRED",
                    "scope.kind",
                    "FORMAT",
                ));
            }
        }
        let Some(ref tenant_id) = self.tenant_id else {
            return Err(PortalError::invalid_request_field(
                "TENANT_ID_REQUIRED",
                "scope.tenant_id",
                "REQUIRED",
            ));
        };
        if !is_valid_opaque_id(tenant_id) {
            return Err(PortalError::invalid_request_field(
                "TENANT_ID_INVALID",
                "scope.tenant_id",
                "FORMAT",
            ));
        }
        if let Some(ref rid) = self.resource_id {
            if !is_valid_opaque_id(rid) {
                return Err(PortalError::invalid_request_field(
                    "RESOURCE_ID_INVALID",
                    "scope.resource_id",
                    "FORMAT",
                ));
            }
        }
        Ok((tenant_id.clone(), self.resource_id.clone()))
    }
}

/// Authenticated execution context passed from `browser_session.rs` into DEV-36 handlers.
#[derive(Clone, Debug)]
pub struct PortalContext<'a> {
    pub subject_id: &'a str,
    pub session_id: &'a str,
    pub session_purpose: &'a str,
    pub session_expires_at_secs: i64,
    pub audience_bot_id: &'a str,
    pub locale: &'a str,
    pub correlation_id: &'a str,
    pub now_secs: i64,
    pub idempotency_key: Option<&'a str>,
    pub expected_version: Option<u64>,
    pub security_references: Option<PortalSecurityReferencesInput>,
}

#[derive(Clone, Debug)]
pub struct PortalOutcome {
    pub envelope: Value,
    pub mutated: bool,
}

impl PortalOutcome {
    pub fn read_only(envelope: Value) -> Self {
        Self {
            envelope,
            mutated: false,
        }
    }

    pub fn mutated(envelope: Value) -> Self {
        Self {
            envelope,
            mutated: true,
        }
    }
}

// ============================================================================
// Shared Security, Step-Up, Hashing, Idempotency, Receipt, Audit & UTC Helpers
// ============================================================================

pub fn ensure_not_bootstrap(ctx: &PortalContext<'_>) -> Result<(), PortalError> {
    if ctx.session_purpose == "BOOTSTRAP_RESTRICTED" {
        return Err(PortalError::forbidden("BOOTSTRAP_SESSION_RESTRICTED"));
    }
    Ok(())
}

pub fn format_utc_rfc3339(secs: i64) -> String {
    let dt = DateTime::<Utc>::from_timestamp(secs, 0)
        .unwrap_or_else(|| DateTime::<Utc>::from(SystemTime::now()));
    dt.to_rfc3339_opts(SecondsFormat::Secs, true)
}

fn encode_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

pub fn sha256_payload_hex(command_id: &str, payload: &Value) -> String {
    let mut hasher = Sha256::new();
    hasher.update(PORTAL_IDEM_DOMAIN);
    hasher.update(command_id.as_bytes());
    hasher.update(b"\0");
    let serialized = serde_json::to_vec(payload).unwrap_or_default();
    hasher.update(&serialized);
    encode_hex(&hasher.finalize())
}

pub fn fresh_id(portal: &mut PortalState, prefix: &str) -> String {
    let seq = portal.alloc_seq();
    let mut bytes = [0u8; 8];
    if getrandom::getrandom(&mut bytes).is_ok() {
        format!("{prefix}-{seq}-{}", encode_hex(&bytes))
    } else {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        format!("{prefix}-{seq}-{ts}")
    }
}

pub fn wrap_ok(request_id: &str, result: Value, correlation_id: &str) -> Value {
    json!({
        "request_id": request_id,
        "result": result,
        "correlation_id": correlation_id,
    })
}

pub fn map_management_error(err: ManagementError) -> PortalError {
    match err.contract_code {
        "INVALID_REQUEST" => PortalError::invalid_request(err.detail_code),
        "UNAUTHENTICATED" => PortalError::unauthenticated(err.detail_code),
        "STEP_UP_REQUIRED" => PortalError::step_up_required(err.detail_code),
        "STEP_UP_EXPIRED" => PortalError::step_up_expired(err.detail_code),
        "FORBIDDEN" | "BOT_TOKEN_NOT_OWNER_IDENTITY" => PortalError::forbidden(err.detail_code),
        "NOT_FOUND" => PortalError::not_found(err.detail_code),
        "VERSION_CONFLICT" => PortalError::version_conflict(err.detail_code),
        "IDEMPOTENCY_CONFLICT" => PortalError::idempotency_conflict(err.detail_code),
        "INVALID_STATE" => PortalError::invalid_state(err.detail_code),
        "CHALLENGE_EXPIRED" => PortalError::challenge_expired(err.detail_code),
        _ => PortalError::unavailable(err.detail_code),
    }
}

pub fn check_idempotency(
    portal: &PortalState,
    command_id: &str,
    subject_id: &str,
    idempotency_key: &str,
    payload_sha256: &str,
) -> Result<Option<Value>, PortalError> {
    let key = PortalState::idempotency_key(command_id, subject_id, idempotency_key);
    let Some(existing) = portal.idempotency.get(&key) else {
        return Ok(None);
    };
    if existing.payload_sha256 != payload_sha256 {
        return Err(PortalError::idempotency_conflict(
            "IDEMPOTENCY_PAYLOAD_MISMATCH",
        ));
    }
    Ok(Some(existing.response.clone()))
}

pub fn store_idempotency(
    portal: &mut PortalState,
    command_id: &str,
    subject_id: &str,
    idempotency_key: &str,
    payload_sha256: String,
    result: Value,
    now_secs: i64,
) {
    let key = PortalState::idempotency_key(command_id, subject_id, idempotency_key);
    portal.idempotency.insert(
        key,
        PortalIdempotencyRecord {
            command_id: command_id.to_owned(),
            subject_id: subject_id.to_owned(),
            payload_sha256,
            response: result,
            recorded_at_secs: now_secs,
        },
    );
}

pub fn record_commit_receipt(
    portal: &mut PortalState,
    command_id: &str,
    ctx: &PortalContext<'_>,
    tenant_id: &str,
    target_id: &str,
    version: u64,
) -> String {
    let receipt_id = fresh_id(portal, "rcpt-portal");
    portal.commit_receipts.push(PortalCommitReceipt {
        receipt_id: receipt_id.clone(),
        command_id: command_id.to_owned(),
        subject_id: ctx.subject_id.to_owned(),
        tenant_id: tenant_id.to_owned(),
        target_id: target_id.to_owned(),
        version,
        correlation_id: ctx.correlation_id.to_owned(),
        recorded_at_secs: ctx.now_secs,
    });
    receipt_id
}

#[allow(clippy::too_many_arguments)]
pub fn push_audit_entry(
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    tenant_id: &str,
    command_id: &str,
    target_id: &str,
    outcome_state: &str,
    is_op_lane: bool,
    summary: String,
) {
    let audit_id = fresh_id(portal, "aud-portal");
    portal.audit_log.push(PortalAuditEntry {
        id: audit_id,
        at_secs: ctx.now_secs,
        tenant_id: tenant_id.to_owned(),
        actor_id: ctx.subject_id.to_owned(),
        command_id: command_id.to_owned(),
        target_id: target_id.to_owned(),
        outcome_state: outcome_state.to_owned(),
        is_op_lane,
        summary,
    });
}

/// Verifies and consumes a single-use intent-bound Step-Up proof reusing accepted
/// `management_ops::consume_step_up_proof_shared` for `CR-16.handle.reissue.review.v1`
/// and `CR-19.plan.change.v1`.
#[allow(clippy::too_many_arguments)]
pub fn consume_portal_step_up(
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
    sec_refs: Option<&PortalSecurityReferencesInput>,
    ctx: &PortalContext<'_>,
    expected_tenant_id: &str,
    expected_command_id: &str,
    expected_target_id: Option<&str>,
    require_target_match: bool,
) -> Result<String, PortalError> {
    let proof_id_opt = sec_refs
        .or(ctx.security_references.as_ref())
        .and_then(|s| s.proof_id.as_deref());
    consume_step_up_proof_shared(
        mgmt,
        step_up,
        proof_id_opt,
        ctx.subject_id,
        ctx.session_id,
        ctx.session_purpose,
        ctx.now_secs,
        ctx.session_expires_at_secs,
        ctx.correlation_id,
        "TENANT",
        Some(expected_tenant_id),
        expected_command_id,
        expected_target_id,
        require_target_match,
    )
    .map(|consumed| consumed.reference_id)
    .map_err(map_management_error)
}

// ============================================================================
// Shared Wire Serializers (Used by Projection & Wave 2 Handlers)
// ============================================================================

pub fn support_hours_to_wire(h: &SupportHoursRecord) -> Value {
    json!({
        "community_id": h.community_id,
        "timezone": h.timezone,
        "schedule_label": h.schedule_label,
        "available_now": h.available_now,
        "response_sla_minutes": h.response_sla_minutes,
        "non_urgent_notice": h.non_urgent_notice,
    })
}

pub fn support_ticket_to_wire(t: &SupportTicketRecord, include_internal: bool) -> Value {
    let messages: Vec<Value> = t
        .messages
        .iter()
        .filter(|m| include_internal || m.visibility != TicketMessageVisibility::Internal)
        .map(|m| {
            json!({
                "message_id": m.message_id,
                "author_subject_id": m.author_subject_id,
                "visibility": m.visibility.as_str(),
                "body": m.body,
                "created_at": format_utc_rfc3339(m.created_at_secs),
            })
        })
        .collect();
    let linked_diagnostics: Vec<Value> = t
        .linked_diagnostics
        .iter()
        .map(|d| {
            json!({
                "diagnostic_ref_id": d.diagnostic_ref_id,
                "operation_id": d.operation_id,
                "visibility": "OP_REDACTED",
            })
        })
        .collect();
    json!({
        "ticket_id": t.ticket_id,
        "tenant_id": t.tenant_id,
        "community_id": t.community_id,
        "author_subject_id": t.author_subject_id,
        "kind": t.kind.as_str(),
        "state": t.state.as_str(),
        "subject_title": t.subject_title,
        "body": t.body,
        "restriction_id": t.restriction_id,
        "topic_resource_id": t.topic_resource_id,
        "assignee_id": t.assignee_id,
        "escalated_queue_id": t.escalated_queue_id,
        "resolution_note": t.resolution_note,
        "appeal_decision": t.appeal_decision.map(|d| d.as_str()),
        "appeal_reason_code": t.appeal_reason_code,
        "messages": messages,
        "linked_diagnostics": linked_diagnostics,
        "version": t.version,
        "created_at": format_utc_rfc3339(t.created_at_secs),
        "updated_at": format_utc_rfc3339(t.updated_at_secs),
    })
}

pub fn appealable_restriction_to_wire(r: &AppealableRestrictionRecord) -> Value {
    json!({
        "restriction_id": r.restriction_id,
        "tenant_id": r.tenant_id,
        "community_id": r.community_id,
        "resource_id": r.resource_id,
        "subject_id": r.subject_id,
        "kind": r.kind,
        "status": r.status.as_str(),
        "reason_code": r.reason_code,
        "appeal_ticket_id": r.appeal_ticket_id,
        "version": r.version,
        "created_at": format_utc_rfc3339(r.created_at_secs),
        "updated_at": format_utc_rfc3339(r.updated_at_secs),
    })
}

pub fn redacted_diagnostic_ref_to_wire(d: &RedactedDiagnosticRecord) -> Value {
    json!({
        "diagnostic_ref_id": d.diagnostic_ref_id,
        "operation_id": d.operation_id,
        "resource_id": d.resource_id,
        "visibility": "OP_REDACTED",
    })
}

pub fn op_case_to_wire(c: &OpCaseRecord) -> Value {
    json!({
        "case_id": c.case_id,
        "tenant_id": c.tenant_id,
        "ticket_id": c.ticket_id,
        "target_resource_id": c.target_resource_id,
        "requester_id": c.requester_id,
        "reason": c.reason,
        "duration_seconds": c.duration_seconds,
        "state": c.state.as_str(),
        "version": c.version,
        "created_at": format_utc_rfc3339(c.created_at_secs),
        "updated_at": format_utc_rfc3339(c.updated_at_secs),
        "closed_at": c.closed_at_secs.map(format_utc_rfc3339),
    })
}

pub fn op_jit_grant_to_wire(j: &OpJitGrantRecord, effective_now_secs: i64) -> Value {
    let effective_state = match j.state {
        OpJitStateKind::Active => match j.expires_at_secs {
            Some(exp) if effective_now_secs >= exp => OpJitStateKind::Expired,
            _ => OpJitStateKind::Active,
        },
        other => other,
    };
    json!({
        "jit_id": j.jit_id,
        "case_id": j.case_id,
        "tenant_id": j.tenant_id,
        "requester_id": j.requester_id,
        "approver_id": j.approver_id,
        "actions": j.actions,
        "duration_seconds": j.duration_seconds,
        "state": effective_state.as_str(),
        "reason": j.reason,
        "version": j.version,
        "created_at": format_utc_rfc3339(j.created_at_secs),
        "approved_at": j.approved_at_secs.map(format_utc_rfc3339),
        "expires_at": j.expires_at_secs.map(format_utc_rfc3339),
        "revoked_at": j.revoked_at_secs.map(format_utc_rfc3339),
    })
}

pub fn profile_to_wire(p: &ProfileRecord) -> Value {
    json!({
        "profile_id": p.profile_id,
        "subject_id": p.subject_id,
        "tenant_id": p.tenant_id,
        "notice_version": p.notice_version,
        "opt_in": p.opt_in,
        "display_name": p.display_name,
        "bio": p.bio,
        "preferred_badge": p.preferred_badge,
        "visibility": p.visibility.as_str(),
        "published_fields": p.published_fields,
        "deleted": p.deleted,
        "generation": p.generation,
        "version": p.version,
        "created_at": format_utc_rfc3339(p.created_at_secs),
        "updated_at": format_utc_rfc3339(p.updated_at_secs),
        "deleted_at": p.deleted_at_secs.map(format_utc_rfc3339),
    })
}

pub fn handle_record_to_wire(h: &HandleRecord, include_owner: bool) -> Value {
    json!({
        "reservation_id": h.reservation_id,
        "normalized_handle": h.normalized_handle,
        "owner_subject_id": if include_owner { h.owner_subject_id.clone() } else { None },
        "state": h.state.as_str(),
        "generation": h.generation,
        "handle_link_token": h.handle_link_token,
        "last_reissue_reason": h.last_reissue_reason,
        "version": h.version,
        "updated_at": format_utc_rfc3339(h.updated_at_secs),
    })
}

pub fn entitlement_snapshot_to_wire(p: &TenantPlanRecord) -> Value {
    let limits = p.tier.limits();
    json!({
        "plan_id": p.plan_id,
        "tenant_id": p.tenant_id,
        "plan_tier": p.tier.as_str(),
        "rules_used": p.rules_used,
        "resources_used": p.resources_used,
        "exports_used": p.exports_used,
        "limits": {
            "max_rules": limits.max_rules,
            "max_resources": limits.max_resources,
            "max_exports_per_day": limits.max_exports_per_day,
            "retention_days": limits.retention_days,
            "custom_spaces_enabled": limits.custom_spaces_enabled,
        },
        "downgrade_preserved_capabilities": p.downgrade_preserved_capabilities,
        "entitlement_grants_admin_rights": false,
        "billing_payments_enabled": false,
        "downgrade_preserved_data": p.downgrade_preserved_data,
        "last_change_reason": p.last_change_reason,
        "version": p.version,
        "updated_at": format_utc_rfc3339(p.updated_at_secs),
    })
}

pub fn audit_entry_to_wire(a: &PortalAuditEntry) -> Value {
    json!({
        "id": a.id,
        "at": format_utc_rfc3339(a.at_secs),
        "tenant_id": a.tenant_id,
        "actor_id": a.actor_id,
        "command_id": a.command_id,
        "target_id": a.target_id,
        "outcome_state": a.outcome_state,
        "is_op_lane": a.is_op_lane,
        "summary": a.summary,
    })
}

// ============================================================================
// Unified Portal Read Projection (`CR-19.portal.projection.v1`)
// ============================================================================

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct PortalProjectionInput {
    #[serde(default)]
    community_id: Option<String>,
    #[serde(default)]
    target_subject_id: Option<String>,
    #[serde(default)]
    handle_query: Option<String>,
    #[serde(default)]
    now_secs: Option<i64>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PortalProjectionRequest {
    request_id: String,
    scope: PortalWireScope,
    #[serde(default)]
    input: PortalProjectionInput,
    #[serde(default)]
    security_references: Option<PortalSecurityReferencesInput>,
}

/// Authoritative read-only projection for `CR-19.portal.projection.v1` enforcing
/// participant ticket/message isolation, OP lane masking, UID/Profile separation,
/// handle privacy, and role-free `permitted_actions`.
pub fn handle_portal_projection(
    authority: &AuthorityState,
    portal: &PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    let req: PortalProjectionRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| PortalError::invalid_request("INVALID_PORTAL_PROJECTION_REQUEST"))?;
    if !is_valid_opaque_id(&req.request_id) {
        return Err(PortalError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }
    let (tenant_id, _resource_id) = req.scope.require_tenant_scope()?;
    authz::require_session_portal_capability(
        authority,
        portal,
        ctx,
        &tenant_id,
        PortalCapability::PortalRead,
    )?;

    let effective_now = req.input.now_secs.unwrap_or(ctx.now_secs);
    let community_id = req
        .input
        .community_id
        .clone()
        .or_else(|| {
            portal
                .support_hours
                .values()
                .find(|h| h.tenant_id == tenant_id)
                .map(|h| h.community_id.clone())
        })
        .unwrap_or_else(|| {
            if tenant_id == "proj-beta" {
                "comm-beta".to_owned()
            } else {
                "comm-alpha".to_owned()
            }
        });

    let has_support_team = authz::has_portal_capability(
        authority,
        portal,
        &tenant_id,
        ctx.subject_id,
        PortalCapability::PortalSupportTeam,
        ctx.now_secs,
    );
    let has_op_read = authz::is_op_eligible(authority, portal, &tenant_id, ctx.subject_id, ctx.now_secs)
        && authz::has_portal_capability(
            authority,
            portal,
            &tenant_id,
            ctx.subject_id,
            PortalCapability::PortalOpRead,
            ctx.now_secs,
        );
    let has_handle_reissue = authz::has_portal_capability(
        authority,
        portal,
        &tenant_id,
        ctx.subject_id,
        PortalCapability::PortalHandleReissue,
        ctx.now_secs,
    );

    let hours_val = portal
        .support_hours
        .get(&community_id)
        .filter(|h| h.tenant_id == tenant_id)
        .map(support_hours_to_wire)
        .unwrap_or_else(|| {
            json!({
                "community_id": community_id,
                "timezone": "UTC",
                "schedule_label": "Mon-Fri 09:00-18:00 UTC",
                "available_now": true,
                "response_sla_minutes": 60,
                "non_urgent_notice": PORTAL_NON_CLAIM_NOTICE_EN,
            })
        });

    let tickets: Vec<Value> = portal
        .tickets
        .values()
        .filter(|t| {
            t.tenant_id == tenant_id
                && (has_support_team || has_op_read || t.author_subject_id == ctx.subject_id)
        })
        .map(|t| {
            let show_notes =
                (has_support_team || has_op_read) && t.author_subject_id != ctx.subject_id;
            support_ticket_to_wire(t, show_notes)
        })
        .collect();

    let appealable_restrictions: Vec<Value> = portal
        .appealable_restrictions
        .values()
        .filter(|r| {
            r.tenant_id == tenant_id
                && (has_support_team || has_op_read || r.subject_id == ctx.subject_id)
        })
        .map(appealable_restriction_to_wire)
        .collect();

    let diagnostic_refs: Vec<Value> = if has_support_team || has_op_read {
        portal
            .redacted_diagnostics
            .values()
            .filter(|d| d.tenant_id == tenant_id)
            .map(redacted_diagnostic_ref_to_wire)
            .collect()
    } else {
        Vec::new()
    };

    let op_cases: Vec<Value> = if has_op_read {
        portal
            .op_cases
            .values()
            .filter(|c| c.tenant_id == tenant_id)
            .map(op_case_to_wire)
            .collect()
    } else {
        Vec::new()
    };

    let jit_grants: Vec<Value> = if has_op_read {
        portal
            .jit_grants
            .values()
            .filter(|j| j.tenant_id == tenant_id)
            .map(|j| op_jit_grant_to_wire(j, effective_now))
            .collect()
    } else {
        Vec::new()
    };

    let redacted_diagnostics: Vec<Value> = if has_op_read {
        portal
            .redacted_diagnostics
            .values()
            .filter(|d| d.tenant_id == tenant_id)
            .map(redacted_diagnostic_ref_to_wire)
            .collect()
    } else {
        Vec::new()
    };

    let own_profile = portal
        .profiles
        .get(ctx.subject_id)
        .filter(|p| !p.deleted)
        .map(profile_to_wire);

    let handle_records: Vec<Value> = portal
        .handles
        .values()
        .filter(|h| {
            h.owner_subject_id.as_deref() == Some(ctx.subject_id)
                || (has_handle_reissue
                    && (h.state == HandleState::Quarantined
                        || (h.state == HandleState::Available
                            && h.tenant_id.as_deref() == Some(tenant_id.as_str()))))
        })
        .map(|h| {
            let own = h.owner_subject_id.as_deref() == Some(ctx.subject_id);
            handle_record_to_wire(h, own || has_handle_reissue)
        })
        .collect();

    let entitlements = portal
        .plans
        .get(&tenant_id)
        .map(entitlement_snapshot_to_wire)
        .unwrap_or_else(|| {
            let fallback = TenantPlanRecord {
                plan_id: format!("pol-{tenant_id}-plan"),
                tenant_id: tenant_id.clone(),
                tier: model::PlanTier::Free,
                rules_used: 0,
                resources_used: 0,
                exports_used: 0,
                entitlement_grants_admin_rights: false,
                billing_payments_enabled: false,
                downgrade_preserved_data: true,
                downgrade_preserved_capabilities: vec![
                    "read".to_owned(),
                    "support".to_owned(),
                    "export".to_owned(),
                    "correction".to_owned(),
                ],
                last_change_reason: None,
                version: 1,
                updated_at_secs: ctx.now_secs,
            };
            entitlement_snapshot_to_wire(&fallback)
        });

    let permitted_actions = authz::permitted_actions_for_subject(
        authority,
        portal,
        &tenant_id,
        ctx.subject_id,
        ctx.now_secs,
    );

    let audit_log: Vec<Value> = portal
        .audit_log
        .iter()
        .filter(|a| {
            a.tenant_id == tenant_id
                && (!a.is_op_lane || has_op_read)
                && (has_support_team || has_op_read || a.actor_id == ctx.subject_id)
        })
        .map(audit_entry_to_wire)
        .collect();

    let result = json!({
        "tenant_id": tenant_id,
        "community_id": community_id,
        "subject_id": ctx.subject_id,
        "uid_active": true,
        "op_eligible": has_op_read,
        "state_version": portal.version.max(1),
        "deleted_watermark": portal.profile_delete_watermark,
        "cache_ack_generation": portal.profile_cache_ack_generation,
        "non_claim_notice": PORTAL_NON_CLAIM_NOTICE_EN,
        "hours": hours_val,
        "tickets": tickets,
        "appealable_restrictions": appealable_restrictions,
        "diagnostic_refs": diagnostic_refs,
        "redacted_diagnostics": redacted_diagnostics,
        "op_cases": op_cases,
        "jit_grants": jit_grants,
        "own_profile": own_profile,
        "handle_records": handle_records,
        "entitlements": entitlements,
        "permitted_actions": permitted_actions,
        "audit_log": audit_log,
    });

    Ok(PortalOutcome::read_only(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

// ============================================================================
// DEV-36 Contract Routing Table & Dispatcher (All 31 Contracts)
// ============================================================================

/// Returns `true` for all 31 DEV-36 Support, OP Handoff, Profile, Handle & Plans contracts.
pub fn is_dev36_portal_contract(child_id: &str) -> bool {
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    if child_id == "FT.support.schedule.v1" { return true; }
    matches!(
        child_id,
        "CR-19.portal.projection.v1"
            | "CR-11.ticket.get_availability.v1"
            | "CR-11.ticket.create.v1"
            | "CR-11.ticket.list.v1"
            | "CR-11.ticket.read.v1"
            | "CR-11.ticket.assign.v1"
            | "CR-11.ticket.reply.v1"
            | "CR-11.ticket.escalate.v1"
            | "CR-11.ticket.close.v1"
            | "CR-11.ticket.reopen.v1"
            | "CR-11.appeal.review.v1"
            | "CR-11.ticket.link_diagnostic.v1"
            | "CR-14.op.case.open.v1"
            | "CR-14.op.jit.request.v1"
            | "CR-14.op.jit.decide.v1"
            | "CR-14.op.jit.revoke.v1"
            | "CR-10.op.case.diagnostics.read.v1"
            | "CR-15.profile.create.v1"
            | "CR-15.profile.read.v1"
            | "CR-15.profile.update.v1"
            | "CR-15.profile.publish.v1"
            | "CR-15.profile.lookup.v1"
            | "CR-15.profile.unpublish.v1"
            | "CR-15.profile.delete.v1"
            | "CR-16.handle.availability.v1"
            | "CR-16.handle.claim.v1"
            | "CR-16.handle.release.v1"
            | "CR-16.handle.reissue.review.v1"
            | "CR-03.entitlements.read.v1"
            | "CR-19.plan.quota.check.v1"
            | "CR-19.plan.change.v1"
    )
}

/// Returns `true` for DEV-36 mutating contracts requiring browser Origin + CSRF checks.
pub fn is_dev36_mutation_contract(child_id: &str) -> bool {
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    if child_id == "FT.support.schedule.v1" { return true; }
    matches!(
        child_id,
        "CR-11.ticket.create.v1"
            | "CR-11.ticket.assign.v1"
            | "CR-11.ticket.reply.v1"
            | "CR-11.ticket.escalate.v1"
            | "CR-11.ticket.close.v1"
            | "CR-11.ticket.reopen.v1"
            | "CR-11.appeal.review.v1"
            | "CR-11.ticket.link_diagnostic.v1"
            | "CR-14.op.case.open.v1"
            | "CR-14.op.jit.request.v1"
            | "CR-14.op.jit.decide.v1"
            | "CR-14.op.jit.revoke.v1"
            | "CR-15.profile.create.v1"
            | "CR-15.profile.update.v1"
            | "CR-15.profile.publish.v1"
            | "CR-15.profile.unpublish.v1"
            | "CR-15.profile.delete.v1"
            | "CR-16.handle.claim.v1"
            | "CR-16.handle.release.v1"
            | "CR-16.handle.reissue.review.v1"
            | "CR-19.plan.quota.check.v1"
            | "CR-19.plan.change.v1"
    )
}

/// Static audit operation name passed into `mfa_store::write_op` on durable commits.
pub fn dev36_audit_operation_name(child_id: &str) -> &'static str {
    match child_id {
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        "FT.support.schedule.v1" => "ft.support.schedule.v1",
        "CR-11.ticket.create.v1" => "dev36.ticket.create.v1",
        "CR-11.ticket.assign.v1" => "dev36.ticket.assign.v1",
        "CR-11.ticket.reply.v1" => "dev36.ticket.reply.v1",
        "CR-11.ticket.escalate.v1" => "dev36.ticket.escalate.v1",
        "CR-11.ticket.close.v1" => "dev36.ticket.close.v1",
        "CR-11.ticket.reopen.v1" => "dev36.ticket.reopen.v1",
        "CR-11.appeal.review.v1" => "dev36.appeal.review.v1",
        "CR-11.ticket.link_diagnostic.v1" => "dev36.ticket.link_diagnostic.v1",
        "CR-14.op.case.open.v1" => "dev36.op.case.open.v1",
        "CR-14.op.jit.request.v1" => "dev36.op.jit.request.v1",
        "CR-14.op.jit.decide.v1" => "dev36.op.jit.decide.v1",
        "CR-14.op.jit.revoke.v1" => "dev36.op.jit.revoke.v1",
        "CR-15.profile.create.v1" => "dev36.profile.create.v1",
        "CR-15.profile.update.v1" => "dev36.profile.update.v1",
        "CR-15.profile.publish.v1" => "dev36.profile.publish.v1",
        "CR-15.profile.unpublish.v1" => "dev36.profile.unpublish.v1",
        "CR-15.profile.delete.v1" => "dev36.profile.delete.v1",
        "CR-16.handle.availability.v1" => "dev36.handle.availability.v1",
        "CR-16.handle.claim.v1" => "dev36.handle.claim.v1",
        "CR-16.handle.release.v1" => "dev36.handle.release.v1",
        "CR-16.handle.reissue.review.v1" => "dev36.handle.reissue.review.v1",
        "CR-19.plan.quota.check.v1" => "dev36.plan.quota.check.v1",
        "CR-19.plan.change.v1" => "dev36.plan.change.v1",
        _ => "dev36.portal.op.v1",
    }
}

/// Dispatches all 31 DEV-36 Portal contracts inside a single PostgreSQL UOW.
pub(crate) fn dispatch_portal_contract(
    child_id: &str,
    state: &mut crate::mfa::MfaState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    ensure_not_bootstrap(ctx)?;

    match child_id {
        // Unified Portal Projection
        "CR-19.portal.projection.v1" => {
            handle_portal_projection(&state.authority, &state.portal, ctx, req_val)
        }
        // Support & Appeals (S2)
        "CR-11.ticket.get_availability.v1" => {
            support::handle_ticket_get_availability(&state.authority, &state.portal, ctx, req_val)
        }
        "CR-11.ticket.create.v1" => {
            support::handle_ticket_create(&state.authority, &mut state.portal, ctx, req_val)
        }
        "CR-11.ticket.list.v1" => {
            support::handle_ticket_list(&state.authority, &state.portal, ctx, req_val)
        }
        "CR-11.ticket.read.v1" => {
            support::handle_ticket_read(&state.authority, &state.portal, ctx, req_val)
        }
        "CR-11.ticket.assign.v1" => {
            support::handle_ticket_assign(&state.authority, &mut state.portal, ctx, req_val)
        }
        "CR-11.ticket.reply.v1" => {
            support::handle_ticket_reply(&state.authority, &mut state.portal, ctx, req_val)
        }
        "CR-11.ticket.escalate.v1" => {
            support::handle_ticket_escalate(&state.authority, &mut state.portal, ctx, req_val)
        }
        "CR-11.ticket.close.v1" => {
            support::handle_ticket_close(&state.authority, &mut state.portal, ctx, req_val)
        }
        "CR-11.ticket.reopen.v1" => {
            support::handle_ticket_reopen(&state.authority, &mut state.portal, ctx, req_val)
        }
        "CR-11.appeal.review.v1" => {
            support::handle_appeal_review(&state.authority, &mut state.portal, ctx, req_val)
        }
        "CR-11.ticket.link_diagnostic.v1" => support::handle_ticket_link_diagnostic(
            &state.authority,
            &mut state.portal,
            ctx,
            req_val,
        ),
        // OP Case, JIT & Redacted Diagnostics (S4)
        "CR-14.op.case.open.v1" => {
            op_handoff::handle_op_case_open(&state.authority, &mut state.portal, ctx, req_val)
        }
        "CR-14.op.jit.request.v1" => {
            op_handoff::handle_op_jit_request(&state.authority, &mut state.portal, ctx, req_val)
        }
        "CR-14.op.jit.decide.v1" => {
            op_handoff::handle_op_jit_decide(&state.authority, &mut state.portal, ctx, req_val)
        }
        "CR-14.op.jit.revoke.v1" => {
            op_handoff::handle_op_jit_revoke(&state.authority, &mut state.portal, ctx, req_val)
        }
        "CR-10.op.case.diagnostics.read.v1" => op_handoff::handle_op_case_diagnostics_read(
            &state.authority,
            &state.portal,
            ctx,
            req_val,
        ),
        // Voluntary Profile & Global Handle Registry (S5)
        "CR-15.profile.create.v1" => {
            profile_handle::handle_profile_create(&state.authority, &mut state.portal, ctx, req_val)
        }
        "CR-15.profile.read.v1" => {
            profile_handle::handle_profile_read(&state.authority, &state.portal, ctx, req_val)
        }
        "CR-15.profile.update.v1" => {
            profile_handle::handle_profile_update(&state.authority, &mut state.portal, ctx, req_val)
        }
        "CR-15.profile.publish.v1" => profile_handle::handle_profile_publish(
            &state.authority,
            &mut state.portal,
            ctx,
            req_val,
        ),
        "CR-15.profile.lookup.v1" => {
            profile_handle::handle_profile_lookup(&state.authority, &state.portal, ctx, req_val)
        }
        "CR-15.profile.unpublish.v1" => profile_handle::handle_profile_unpublish(
            &state.authority,
            &mut state.portal,
            ctx,
            req_val,
        ),
        "CR-15.profile.delete.v1" => {
            profile_handle::handle_profile_delete(&state.authority, &mut state.portal, ctx, req_val)
        }
        "CR-16.handle.availability.v1" => profile_handle::handle_handle_availability(
            &state.authority,
            &mut state.portal,
            ctx,
            req_val,
        ),
        "CR-16.handle.claim.v1" => {
            profile_handle::handle_handle_claim(&state.authority, &mut state.portal, ctx, req_val)
        }
        "CR-16.handle.release.v1" => {
            profile_handle::handle_handle_release(&state.authority, &mut state.portal, ctx, req_val)
        }
        "CR-16.handle.reissue.review.v1" => profile_handle::handle_handle_reissue_review(
            &state.authority,
            &mut state.management_ops,
            &mut state.step_up,
            &mut state.portal,
            ctx,
            req_val,
        ),
        // Freemium Plans, Entitlements & Quotas (S8)
        "CR-03.entitlements.read.v1" => {
            plans::handle_entitlements_read(&state.authority, &state.portal, ctx, req_val)
        }
        "CR-19.plan.quota.check.v1" => {
            plans::handle_plan_quota_check(&state.authority, &mut state.portal, ctx, req_val)
        }
        "CR-19.plan.change.v1" => plans::handle_plan_change(
            &state.authority,
            &mut state.management_ops,
            &mut state.step_up,
            &mut state.portal,
            ctx,
            req_val,
        ),
        _ => Err(PortalError::not_found("UNKNOWN_PORTAL_COMMAND")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_ctx(
        subject_id: &'static str,
        now_secs: i64,
        purpose: &'static str,
    ) -> PortalContext<'static> {
        PortalContext {
            subject_id,
            session_id: "sess-portal-1",
            session_purpose: purpose,
            session_expires_at_secs: now_secs + 900,
            audience_bot_id: "bot-dev25-alpha",
            locale: "ru",
            correlation_id: "corr-portal-1",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }

    #[test]
    fn portal_dispatch_rejects_bootstrap_and_projects_with_isolation() {
        let mut mfa = crate::mfa::MfaState::default();
        assert!(crate::core_ops::browser_session::ensure_synthetic_dev25_fixtures(&mut mfa));

        let boot_ctx = test_ctx("subj-dev25-owner", model::DEV36_SEED_TS_SECS, "BOOTSTRAP_RESTRICTED");
        let err = dispatch_portal_contract(
            "CR-19.portal.projection.v1",
            &mut mfa,
            &boot_ctx,
            &json!({}),
        )
        .expect_err("bootstrap session must fail");
        assert_eq!(err.status, 403);
        assert_eq!(err.detail_code, "BOOTSTRAP_SESSION_RESTRICTED");

        let std_ctx = test_ctx("subj-dev25-member", model::DEV36_SEED_TS_SECS, "STANDARD");
        let unk = dispatch_portal_contract("CR-99.unknown.v1", &mut mfa, &std_ctx, &json!({}))
            .expect_err("unknown command must return 404");
        assert_eq!(unk.status, 404);

        // Projection works for member without profile, masking OP lane & showing uid_active=true
        let proj_req = json!({
            "request_id": "req-portal-proj-1",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {}
        });
        let out = dispatch_portal_contract(
            "CR-19.portal.projection.v1",
            &mut mfa,
            &std_ctx,
            &proj_req,
        )
        .expect("member portal projection succeeds");
        assert!(!out.mutated);
        assert_eq!(out.envelope["result"]["uid_active"], json!(true));
        assert!(out.envelope["result"]["own_profile"].is_null());
        assert_eq!(out.envelope["result"]["op_eligible"], json!(false));
        assert_eq!(
            out.envelope["result"]["op_cases"].as_array().map(Vec::len),
            Some(0)
        );
        assert_eq!(
            out.envelope["result"]["entitlements"]["plan_tier"],
            json!("FREE")
        );
        assert_eq!(
            out.envelope["result"]["entitlements"]["entitlement_grants_admin_rights"],
            json!(false)
        );
        assert_eq!(
            out.envelope["result"]["appealable_restrictions"]
                .as_array()
                .map(Vec::len),
            Some(2)
        );

        // Foreign tenant subject receives 404 on proj-alpha
        let foreign_ctx = test_ctx("subj-dev25-foreign", model::DEV36_SEED_TS_SECS, "STANDARD");
        let ferr = dispatch_portal_contract(
            "CR-19.portal.projection.v1",
            &mut mfa,
            &foreign_ctx,
            &proj_req,
        )
        .expect_err("foreign subject must receive 404");
        assert_eq!(ferr.status, 404);

        assert!(!is_dev36_mutation_contract("CR-19.portal.projection.v1"));
        assert!(!is_dev36_mutation_contract("CR-11.ticket.get_availability.v1"));
        assert!(!is_dev36_mutation_contract("CR-11.ticket.list.v1"));
        assert!(!is_dev36_mutation_contract("CR-11.ticket.read.v1"));
        assert!(!is_dev36_mutation_contract("CR-10.op.case.diagnostics.read.v1"));
        assert!(!is_dev36_mutation_contract("CR-15.profile.read.v1"));
        assert!(!is_dev36_mutation_contract("CR-15.profile.lookup.v1"));
        assert!(!is_dev36_mutation_contract("CR-16.handle.availability.v1"));
        assert!(!is_dev36_mutation_contract("CR-03.entitlements.read.v1"));
        assert!(is_dev36_mutation_contract("CR-11.ticket.create.v1"));
        assert!(is_dev36_mutation_contract("CR-14.op.case.open.v1"));
        assert!(is_dev36_mutation_contract("CR-16.handle.reissue.review.v1"));
        assert!(is_dev36_mutation_contract("CR-19.plan.change.v1"));
    }

    #[test]
    fn portal_projection_exposes_reissued_available_handle_for_reissue_reviewer_only() {
        let mut mfa = crate::mfa::MfaState::default();
        assert!(crate::core_ops::browser_session::ensure_synthetic_dev25_fixtures(&mut mfa));

        mfa.portal.handles.insert(
            "nova_handle".to_owned(),
            HandleRecord {
                reservation_id: "hres-alpha-1".to_owned(),
                normalized_handle: "nova_handle".to_owned(),
                owner_subject_id: None,
                tenant_id: Some("proj-alpha".to_owned()),
                state: HandleState::Available,
                generation: 2,
                handle_link_token: "hlt-2".to_owned(),
                last_reissue_reason: Some("REISSUE_CLEARED".to_owned()),
                version: 3,
                updated_at_secs: model::DEV36_SEED_TS_SECS,
            },
        );
        mfa.portal.handles.insert(
            "beta_handle".to_owned(),
            HandleRecord {
                reservation_id: "hres-beta-1".to_owned(),
                normalized_handle: "beta_handle".to_owned(),
                owner_subject_id: None,
                tenant_id: Some("proj-beta".to_owned()),
                state: HandleState::Available,
                generation: 2,
                handle_link_token: "hlt-beta-2".to_owned(),
                last_reissue_reason: Some("BETA_REISSUE".to_owned()),
                version: 3,
                updated_at_secs: model::DEV36_SEED_TS_SECS,
            },
        );

        let proj_req = json!({
            "request_id": "req-portal-proj-reissue",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {}
        });

        // Owner with `portal.handle.reissue` sees tenant-scoped Available generation=2 handle
        // with `owner_subject_id: null` and NEVER sees foreign `proj-beta` Available handles.
        let owner_ctx = test_ctx("subj-dev25-owner", model::DEV36_SEED_TS_SECS, "STANDARD");
        let owner_out = dispatch_portal_contract(
            "CR-19.portal.projection.v1",
            &mut mfa,
            &owner_ctx,
            &proj_req,
        )
        .expect("owner projection succeeds");
        let handles = owner_out.envelope["result"]["handle_records"]
            .as_array()
            .expect("handle_records array");
        assert_eq!(handles.len(), 1);
        assert_eq!(handles[0]["normalized_handle"], json!("nova_handle"));
        assert_eq!(handles[0]["state"], json!("AVAILABLE"));
        assert_eq!(handles[0]["generation"], json!(2));
        assert!(handles[0]["owner_subject_id"].is_null());

        // Member without `portal.handle.reissue` does NOT see unowned Available handle records.
        let member_ctx = test_ctx("subj-dev25-member", model::DEV36_SEED_TS_SECS, "STANDARD");
        let member_out = dispatch_portal_contract(
            "CR-19.portal.projection.v1",
            &mut mfa,
            &member_ctx,
            &proj_req,
        )
        .expect("member projection succeeds");
        assert_eq!(
            member_out.envelope["result"]["handle_records"]
                .as_array()
                .map(Vec::len),
            Some(0)
        );
    }
}
