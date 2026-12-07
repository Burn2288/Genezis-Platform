//! DEV-29 Wave 2 (S5 ownership): `FC-ENTRY-GUARD` — `guard_capable` vs `guard_assigned`
//! separation, `TG-M01`/`TG-M02` guard query answer (`APPROVE`/`DECLINE`/`QUEUE`), expiry
//! without form loss, non-repurpose across episodes, and `my_chat_member` rights-loss pause.
//!
//! Security & architectural invariants (`docs/d2/v2/11_TELEGRAM_REGISTRY.md`):
//! - `guard_capable` (`getMe.supports_join_request_queries`) and `guard_assigned`
//!   (`getChat.guard_bot` manual appointment) are strictly independent tri-state fields;
//!   `setMySettings` NEVER mutates `guard_assigned`, and absent observations stay `UNKNOWN`.
//! - `GuardQuery` terminal states (`APPROVED`, `DECLINED`, `EXPIRED`) NEVER re-open and NEVER
//!   repurpose across `entry_generation` / `episode_id`.
//! - Query expiry preserves the linked `OnboardingSubmission` (`submission_id`, `submission_state`,
//!   7-day TTL) completely intact and sets single recovery action `REENTER`.
//! - `my_chat_member` loss of `bot_is_admin` or `can_invite_users` degrades the resource
//!   (`BOT_RIGHTS_LOST`), pauses pending `STRICT` episodes (`RIGHTS_LOST` / `ENTRY_UNAVAILABLE` /
//!   `SUPPORT`), and never erases existing approved grants or submissions.
//! - Uses caller-supplied UTC `now_secs` only; zero ambient `chrono::Utc::now()` / `Local::now()`.
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains).

use super::{
    EntryContext, EntryOutcome, EntrySecurityReferencesInput, EntryWireScope, check_idempotency,
    format_utc_rfc3339, fresh_id, push_audit_event, push_event, record_commit_receipt,
    sha256_payload_hex, store_idempotency, wrap_ok,
    model::{
        EntryAuditEvent, EntryCapability, EntryControlState, EntryError, EntryEventRecord,
        EntryLocalDecision, EntryMode, EntryOperationRecord, EntryOperationState,
        EntryPolicyState, GuardQueryState, ObservationPresence, RecoveryAction, ResourceEntryMeta,
        RouteClassification, TriState, is_valid_opaque_id,
    },
};
use crate::{
    authority::model::{Action, AuthorityState, Scope},
    core_ops::{home_projection::subject_has_action, management_ops::ManagementOpsState},
};
use serde::Deserialize;
use serde_json::{Value, json};

const MAX_REASON_LEN: usize = 512;
const CMD_ENTRY_ACTION: &str = "CR-04.entry.action.v1";
const CMD_VERIFY_GUARD_CONFIG_IDEM: &str = "CR-04.entry.action.v1:VERIFY_GUARD_CONFIG";
const CMD_ANSWER_GUARD_QUERY_IDEM: &str = "CR-04.entry.action.v1:ANSWER_GUARD_QUERY";

// ============================================================================
// Wire Input DTOs (`deny_unknown_fields`)
// ============================================================================

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct VerifyGuardConfigEnvelope {
    request_id: String,
    scope: EntryWireScope,
    input: VerifyGuardConfigInput,
    #[serde(default)]
    idempotency_key: Option<String>,
    #[serde(default)]
    #[allow(dead_code)]
    expected_version: Option<u64>,
    #[serde(default)]
    #[allow(dead_code)]
    security_references: Option<EntrySecurityReferencesInput>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct VerifyGuardConfigInput {
    intent: String,
    resource_id: String,
    #[serde(default)]
    bot_id: Option<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum GuardAnswerAction {
    Approve,
    Decline,
    Queue,
}

impl GuardAnswerAction {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Approve => "APPROVE",
            Self::Decline => "DECLINE",
            Self::Queue => "QUEUE",
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AnswerGuardQueryEnvelope {
    request_id: String,
    scope: EntryWireScope,
    input: AnswerGuardQueryInput,
    #[serde(default)]
    idempotency_key: Option<String>,
    #[serde(default)]
    #[allow(dead_code)]
    expected_version: Option<u64>,
    #[serde(default)]
    #[allow(dead_code)]
    security_references: Option<EntrySecurityReferencesInput>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AnswerGuardQueryInput {
    intent: String,
    resource_id: String,
    query_id: String,
    action: GuardAnswerAction,
    #[serde(default)]
    reason: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TestingGuardCapabilityUpdateInput {
    #[allow(dead_code)]
    kind: String,
    resource_id: String,
    #[serde(default)]
    guard_capable: Option<TriState>,
    #[serde(default)]
    via_set_my_settings: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TestingGuardAssignmentUpdateInput {
    #[allow(dead_code)]
    kind: String,
    resource_id: String,
    #[serde(default)]
    guard_assigned: Option<TriState>,
    #[serde(default)]
    guard_bot_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TestingGuardQueryExpireInput {
    #[allow(dead_code)]
    kind: String,
    query_id: String,
    #[serde(default)]
    now_secs: Option<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TestingMyChatMemberRightsChangeInput {
    #[allow(dead_code)]
    kind: String,
    resource_id: String,
    bot_is_admin: bool,
    can_invite_users: bool,
    can_restrict_members: bool,
}

// ============================================================================
// Internal Helpers
// ============================================================================

fn expired_error(detail: &'static str) -> EntryError {
    EntryError {
        status: 409,
        code: "EXPIRED",
        detail_code: detail,
        retryable: false,
        field_errors: Vec::new(),
    }
}

fn validate_optional_reason(reason: Option<&str>) -> Result<Option<String>, EntryError> {
    let Some(raw) = reason else {
        return Ok(None);
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let count = trimmed.chars().count();
    if count > MAX_REASON_LEN
        || trimmed.chars().any(char::is_control)
        || trimmed.contains('<')
        || trimmed.contains('>')
    {
        return Err(EntryError::invalid_request_field(
            "REASON_INVALID",
            "input.reason",
            "FORMAT",
        ));
    }
    Ok(Some(trimmed.to_owned()))
}

fn has_guard_manage_capability(
    authority: &AuthorityState,
    entry: &EntryControlState,
    tenant_id: &str,
    resource_id: &str,
    subject_id: &str,
    now_secs: i64,
) -> bool {
    if entry.has_entry_capability(tenant_id, subject_id, EntryCapability::EntryManage) {
        return true;
    }
    let res_scope = Scope::Resource {
        project_id: tenant_id.to_owned(),
        resource_id: resource_id.to_owned(),
    };
    if subject_has_action(
        authority,
        subject_id,
        &res_scope,
        Action::BindingManage,
        now_secs,
    ) {
        return true;
    }
    let proj_scope = Scope::Project {
        project_id: tenant_id.to_owned(),
    };
    subject_has_action(
        authority,
        subject_id,
        &proj_scope,
        Action::BindingManage,
        now_secs,
    )
}

fn has_entry_self_capability(
    entry: &EntryControlState,
    tenant_id: &str,
    subject_id: &str,
) -> bool {
    entry.has_entry_capability(tenant_id, subject_id, EntryCapability::EntryRead)
        || entry.has_capability(tenant_id, subject_id, "onboarding.self")
}

fn current_binding_epoch(mgmt: &ManagementOpsState, tenant_id: &str) -> u64 {
    mgmt.bindings
        .values()
        .filter(|b| b.project_id == tenant_id && b.binding_state == "ACTIVE")
        .map(|b| b.binding_epoch)
        .max()
        .unwrap_or(1)
}

fn current_policy_version(entry: &EntryControlState, resource_id: &str) -> u64 {
    entry
        .policies
        .get(resource_id)
        .map(|p| p.version)
        .unwrap_or(1)
}

fn sync_mgmt_resource_guard_and_rights(
    mgmt: &mut ManagementOpsState,
    meta: &ResourceEntryMeta,
    now_secs: i64,
) {
    if let Some(rec) = mgmt.resources.get_mut(&meta.resource_id) {
        rec.can_invite_users = Some(meta.can_invite_users);
        rec.is_administrator = Some(meta.bot_is_admin);
        rec.guard_capability = match meta.guard_capable {
            TriState::True => "CAPABLE".to_owned(),
            TriState::False => "INSUFFICIENT".to_owned(),
            TriState::Unknown => "UNKNOWN".to_owned(),
        };
        rec.guard_assignment = match meta.guard_assigned {
            TriState::True => "ASSIGNED".to_owned(),
            TriState::False => "UNASSIGNED".to_owned(),
            TriState::Unknown => "UNKNOWN".to_owned(),
        };
        rec.observed_at = Some(format_utc_rfc3339(now_secs));
        rec.updated_at_secs = now_secs;
    }
}

/// Reconciles `BOT_RIGHTS_LOST` and `MISSING_GUARD` degradation flags on `ResourceEntryMeta`.
///
/// Clears `MISSING_GUARD` degradation strictly ONLY when all four invariants hold:
/// `bot_is_admin && can_invite_users && guard_capable == True && guard_assigned == True`.
fn reconcile_guard_degradation(entry: &mut EntryControlState, resource_id: &str) {
    let is_strict = entry
        .policies
        .get(resource_id)
        .is_some_and(|p| p.mode == EntryMode::Strict && p.state == EntryPolicyState::Published);

    let Some(meta) = entry.resource_meta.get_mut(resource_id) else {
        return;
    };

    if !meta.bot_is_admin || !meta.can_invite_users {
        meta.degraded = true;
        meta.degraded_reason = Some("BOT_RIGHTS_LOST".to_owned());
        return;
    }

    if meta.guard_capable == TriState::True && meta.guard_assigned == TriState::True {
        let clearable = matches!(
            meta.degraded_reason.as_deref(),
            Some("MISSING_GUARD") | Some("BOT_RIGHTS_LOST")
        );
        if clearable {
            meta.degraded = false;
            meta.degraded_reason = None;
        }
        return;
    }

    // Bot has admin + invite rights, but guard is not both capable AND assigned.
    if is_strict {
        meta.degraded = true;
        meta.degraded_reason = Some("MISSING_GUARD".to_owned());
    } else if meta.degraded_reason.as_deref() == Some("BOT_RIGHTS_LOST") {
        // Rights restored on a non-strict (FLEXIBLE) resource.
        meta.degraded = false;
        meta.degraded_reason = None;
    }
}

fn push_testing_event(
    entry: &mut EntryControlState,
    event_type: &str,
    tenant_id: &str,
    resource_id: &str,
    target_id: &str,
    payload: Value,
    now_secs: i64,
) {
    let event_id = fresh_id(entry, "evt-entry");
    entry.events.push(EntryEventRecord {
        event_id,
        event_type: event_type.to_owned(),
        tenant_id: tenant_id.to_owned(),
        resource_id: resource_id.to_owned(),
        target_id: target_id.to_owned(),
        subject_id: "system:telegram-adapter".to_owned(),
        correlation_id: format!("testing-entry-{now_secs}"),
        payload,
        recorded_at_secs: now_secs,
    });
}

// ============================================================================
// Public Contract Handlers (`CR-04.entry.action.v1`)
// ============================================================================

/// Handles `CR-04.entry.action.v1` (`intent: "VERIFY_GUARD_CONFIG"`).
pub fn handle_verify_guard_config(
    authority: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    entry: &mut EntryControlState,
    ctx: &EntryContext<'_>,
    req_val: &Value,
) -> Result<EntryOutcome, EntryError> {
    let req: VerifyGuardConfigEnvelope = serde_json::from_value(req_val.clone())
        .map_err(|_| EntryError::invalid_request("VERIFY_GUARD_CONFIG_SCHEMA_INVALID"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(EntryError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }
    let (tenant_id, scope_resource_id) = req.scope.require_tenant_scope()?;
    if req.input.intent != "VERIFY_GUARD_CONFIG" {
        return Err(EntryError::invalid_request_field(
            "INTENT_MISMATCH",
            "input.intent",
            "VERIFY_GUARD_CONFIG_REQUIRED",
        ));
    }
    if !is_valid_opaque_id(&req.input.resource_id) {
        return Err(EntryError::invalid_request_field(
            "RESOURCE_ID_INVALID",
            "input.resource_id",
            "FORMAT",
        ));
    }
    if let Some(ref srid) = scope_resource_id {
        if srid != &req.input.resource_id {
            return Err(EntryError::invalid_request_field(
                "SCOPE_RESOURCE_MISMATCH",
                "scope.resource_id",
                "MISMATCH",
            ));
        }
    }
    if let Some(ref bid) = req.input.bot_id {
        if !is_valid_opaque_id(bid) {
            return Err(EntryError::invalid_request_field(
                "BOT_ID_INVALID",
                "input.bot_id",
                "FORMAT",
            ));
        }
    }

    if !has_guard_manage_capability(
        authority,
        entry,
        &tenant_id,
        &req.input.resource_id,
        ctx.subject_id,
        ctx.now_secs,
    ) {
        return Err(EntryError::forbidden("ENTRY_MANAGE_FORBIDDEN"));
    }

    let Some(existing_meta) = entry.resource_meta.get(&req.input.resource_id) else {
        return Err(EntryError::not_found("RESOURCE_NOT_FOUND"));
    };
    if existing_meta.tenant_id != tenant_id {
        return Err(EntryError::not_found("RESOURCE_TENANT_MISMATCH"));
    }

    let idem_key_opt = req
        .idempotency_key
        .as_deref()
        .or(ctx.idempotency_key)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let canonical_payload = json!({
        "tenant_id": tenant_id,
        "resource_id": req.input.resource_id,
        "bot_id": req.input.bot_id,
    });
    let payload_sha256 = sha256_payload_hex(CMD_VERIFY_GUARD_CONFIG_IDEM, &canonical_payload);
    if let Some(idem_key) = idem_key_opt {
        if !is_valid_opaque_id(idem_key) {
            return Err(EntryError::invalid_request_field(
                "IDEMPOTENCY_KEY_INVALID",
                "idempotency_key",
                "FORMAT",
            ));
        }
        if let Some(cached) = check_idempotency(
            entry,
            CMD_VERIFY_GUARD_CONFIG_IDEM,
            ctx.subject_id,
            idem_key,
            &payload_sha256,
        )? {
            return Ok(EntryOutcome::read_only(wrap_ok(
                &req.request_id,
                cached,
                ctx.correlation_id,
            )));
        }
    }

    // Reconcile current degradation state based on authoritative stored getMe / getChat observations.
    // Verification NEVER fabricates `guard_capable = TRUE` or `guard_assigned = TRUE`.
    reconcile_guard_degradation(entry, &req.input.resource_id);

    let meta_snap = {
        let Some(meta) = entry.resource_meta.get_mut(&req.input.resource_id) else {
            return Err(EntryError::not_found("RESOURCE_NOT_FOUND"));
        };
        meta.guard_last_verified_at = Some(ctx.now_secs);
        meta.clone()
    };

    sync_mgmt_resource_guard_and_rights(mgmt, &meta_snap, ctx.now_secs);

    let op_id = fresh_id(entry, "op-guard-verify");
    let decision_version = current_policy_version(entry, &meta_snap.resource_id);
    let binding_epoch = current_binding_epoch(mgmt, &tenant_id);
    let reason_code = meta_snap
        .degraded_reason
        .clone()
        .or_else(|| Some("GUARD_CONFIG_VERIFIED".to_owned()));
    let summary = format!(
        "TG-R01/TG-R02 verify guard config: getMe.guard_capable={}, getChat.guard_assigned={}",
        meta_snap.guard_capable.as_str(),
        meta_snap.guard_assigned.as_str()
    );

    entry.operations.insert(
        op_id.clone(),
        EntryOperationRecord {
            id: op_id.clone(),
            version: 1,
            created_at_secs: ctx.now_secs,
            updated_at_secs: ctx.now_secs,
            tenant_id: tenant_id.clone(),
            resource_id: meta_snap.resource_id.clone(),
            actor_id: ctx.subject_id.to_owned(),
            intent_id: "VERIFY_GUARD_CONFIG".to_owned(),
            command_id: "TG-R01/TG-R02:verifyGuardConfig".to_owned(),
            decision_version,
            binding_epoch,
            proof_id: None,
            cause_root_id: None,
            deadline_secs: None,
            reason_code,
            state: EntryOperationState::Confirmed,
            dispatched_at_secs: Some(ctx.now_secs),
            observed_at_secs: ctx.now_secs,
            telegram_observation: ObservationPresence::Unknown,
            local_decision_ref: None,
            summary,
        },
    );

    let verified_at = format_utc_rfc3339(ctx.now_secs);
    let result = json!({
        "resource_id": meta_snap.resource_id,
        "guard_capable": meta_snap.guard_capable.as_str(),
        "guard_assigned": meta_snap.guard_assigned.as_str(),
        "guard_bot_id": meta_snap.guard_bot_id,
        "verified_at": verified_at,
        "degraded": meta_snap.degraded,
        "degraded_reason": meta_snap.degraded_reason,
        "operation_id": op_id,
    });

    push_audit_event(
        entry,
        ctx,
        CMD_ENTRY_ACTION,
        &tenant_id,
        &meta_snap.resource_id,
        "VERIFY_GUARD_CONFIG_OK",
    );
    push_event(
        entry,
        "entry.guard.config.verified",
        &tenant_id,
        &meta_snap.resource_id,
        &op_id,
        ctx,
        result.clone(),
    );
    let _ = record_commit_receipt(
        entry,
        CMD_ENTRY_ACTION,
        ctx,
        &tenant_id,
        &meta_snap.resource_id,
        decision_version,
    );

    if let Some(idem_key) = idem_key_opt {
        store_idempotency(
            entry,
            CMD_VERIFY_GUARD_CONFIG_IDEM,
            ctx.subject_id,
            idem_key,
            payload_sha256,
            result.clone(),
            ctx.now_secs,
        );
    }

    Ok(EntryOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

/// Handles `CR-04.entry.action.v1` (`intent: "ANSWER_GUARD_QUERY"`).
pub fn handle_answer_guard_query(
    authority: &AuthorityState,
    entry: &mut EntryControlState,
    ctx: &EntryContext<'_>,
    req_val: &Value,
) -> Result<EntryOutcome, EntryError> {
    let req: AnswerGuardQueryEnvelope = serde_json::from_value(req_val.clone())
        .map_err(|_| EntryError::invalid_request("ANSWER_GUARD_QUERY_SCHEMA_INVALID"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(EntryError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }
    let (tenant_id, scope_resource_id) = req.scope.require_tenant_scope()?;
    if req.input.intent != "ANSWER_GUARD_QUERY" {
        return Err(EntryError::invalid_request_field(
            "INTENT_MISMATCH",
            "input.intent",
            "ANSWER_GUARD_QUERY_REQUIRED",
        ));
    }
    if !is_valid_opaque_id(&req.input.resource_id) {
        return Err(EntryError::invalid_request_field(
            "RESOURCE_ID_INVALID",
            "input.resource_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.input.query_id) {
        return Err(EntryError::invalid_request_field(
            "QUERY_ID_INVALID",
            "input.query_id",
            "FORMAT",
        ));
    }
    if let Some(ref srid) = scope_resource_id {
        if srid != &req.input.resource_id {
            return Err(EntryError::invalid_request_field(
                "SCOPE_RESOURCE_MISMATCH",
                "scope.resource_id",
                "MISMATCH",
            ));
        }
    }
    let reason_clean = validate_optional_reason(req.input.reason.as_deref())?;

    let Some(meta_snap) = entry.resource_meta.get(&req.input.resource_id).cloned() else {
        return Err(EntryError::not_found("RESOURCE_NOT_FOUND"));
    };
    if meta_snap.tenant_id != tenant_id {
        return Err(EntryError::not_found("RESOURCE_TENANT_MISMATCH"));
    }

    let Some(query_snap) = entry.guard_queries.get(&req.input.query_id).cloned() else {
        return Err(EntryError::not_found("GUARD_QUERY_NOT_FOUND"));
    };
    if query_snap.tenant_id != tenant_id || query_snap.resource_id != req.input.resource_id {
        return Err(EntryError::not_found("GUARD_QUERY_SCOPE_MISMATCH"));
    }

    let Some(ep_snap) = entry.episodes.get(&query_snap.episode_id).cloned() else {
        return Err(EntryError::not_found("ENTRY_EPISODE_NOT_FOUND"));
    };
    if ep_snap.tenant_id != tenant_id || ep_snap.resource_id != req.input.resource_id {
        return Err(EntryError::not_found("ENTRY_EPISODE_SCOPE_MISMATCH"));
    }

    // Role-free authorization: operator (`entry.manage` or `Action::BindingManage`) OR matching
    // self-subject (`query.subject_id == ctx.subject_id` with `entry.read`/`onboarding.self`).
    let is_operator = has_guard_manage_capability(
        authority,
        entry,
        &tenant_id,
        &req.input.resource_id,
        ctx.subject_id,
        ctx.now_secs,
    );
    let is_self_subject = query_snap.subject_id == ctx.subject_id
        && has_entry_self_capability(entry, &tenant_id, ctx.subject_id);
    if !is_operator && !is_self_subject {
        return Err(EntryError::forbidden("GUARD_QUERY_ANSWER_FORBIDDEN"));
    }

    // Idempotency check after auth.
    let idem_key_opt = req
        .idempotency_key
        .as_deref()
        .or(ctx.idempotency_key)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let canonical_payload = json!({
        "tenant_id": tenant_id,
        "resource_id": req.input.resource_id,
        "query_id": req.input.query_id,
        "action": req.input.action.as_str(),
        "reason": reason_clean,
    });
    let payload_sha256 = sha256_payload_hex(CMD_ANSWER_GUARD_QUERY_IDEM, &canonical_payload);
    if let Some(idem_key) = idem_key_opt {
        if !is_valid_opaque_id(idem_key) {
            return Err(EntryError::invalid_request_field(
                "IDEMPOTENCY_KEY_INVALID",
                "idempotency_key",
                "FORMAT",
            ));
        }
        if let Some(cached) = check_idempotency(
            entry,
            CMD_ANSWER_GUARD_QUERY_IDEM,
            ctx.subject_id,
            idem_key,
            &payload_sha256,
        )? {
            return Ok(EntryOutcome::read_only(wrap_ok(
                &req.request_id,
                cached,
                ctx.correlation_id,
            )));
        }
    }

    // Bot rights must still hold before dispatching TG-M02.
    if !meta_snap.bot_is_admin || !meta_snap.can_invite_users {
        return Err(EntryError::invalid_state("BOT_RIGHTS_LOST"));
    }

    // Non-repurpose guardrails: reject terminal/non-active query OR cross-episode mismatch
    // OR any query superseded by a newer entry generation for the same subject on this resource.
    if query_snap.state != GuardQueryState::Active {
        return Err(EntryError::invalid_state(
            "GUARD_QUERY_NOT_ACTIVE_NO_REPURPOSE",
        ));
    }
    if ep_snap.episode_id != query_snap.episode_id
        || ep_snap.entry_generation != query_snap.entry_generation
    {
        return Err(EntryError::invalid_state(
            "GUARD_QUERY_NOT_ACTIVE_NO_REPURPOSE",
        ));
    }
    if let Some(latest_ep) =
        entry.latest_episode_for_subject(&tenant_id, &req.input.resource_id, &query_snap.subject_id)
    {
        if latest_ep.entry_generation > query_snap.entry_generation
            || latest_ep.episode_id != query_snap.episode_id
        {
            return Err(EntryError::invalid_state(
                "GUARD_QUERY_NOT_ACTIVE_NO_REPURPOSE",
            ));
        }
    }

    // Strict deadline check: auto-expire query to Expired and reject with 409 EXPIRED
    // while NEVER mutating linked OnboardingSubmission fields (`submission_id`, `submission_state`,
    // `submission_ttl_expires_at_secs`).
    if ctx.now_secs > query_snap.query_expires_at_secs {
        if let Some(q) = entry.guard_queries.get_mut(&req.input.query_id) {
            q.state = GuardQueryState::Expired;
        }
        if let Some(ep) = entry.episodes.get_mut(&query_snap.episode_id) {
            ep.route_classification = RouteClassification::GuardQueryExpired;
            ep.local_decision = EntryLocalDecision::FallbackRequired;
            ep.recovery_action = Some(RecoveryAction::Reenter);
            ep.updated_at_secs = ctx.now_secs;
        }
        return Err(expired_error("GUARD_QUERY_EXPIRED"));
    }

    let op_id = fresh_id(entry, "op-guard-ans");
    let action_str = req.input.action.as_str();
    let (new_query_state, new_local_decision, clear_recovery, default_reason_code) =
        match req.input.action {
            GuardAnswerAction::Approve => (
                GuardQueryState::Approved,
                EntryLocalDecision::Approved,
                true,
                "GUARD_QUERY_APPROVED",
            ),
            GuardAnswerAction::Decline => (
                GuardQueryState::Declined,
                EntryLocalDecision::Declined,
                true,
                "GUARD_QUERY_DECLINED",
            ),
            GuardAnswerAction::Queue => (
                GuardQueryState::Queued,
                EntryLocalDecision::Pending,
                false,
                "GUARD_QUERY_QUEUED",
            ),
        };

    if let Some(q) = entry.guard_queries.get_mut(&req.input.query_id) {
        q.state = new_query_state;
        q.answered_at_secs = Some(ctx.now_secs);
        q.answer_action = Some(action_str.to_owned());
        q.operation_id = Some(op_id.clone());
    }

    // Keep `telegram_observation` strictly honest: TG-M02 response NEVER claims `PRESENT`
    // unless already observed via membership event / read-back.
    let honest_observation = if let Some(ep) = entry.episodes.get_mut(&query_snap.episode_id) {
        ep.local_decision = new_local_decision;
        if clear_recovery {
            ep.recovery_action = None;
        }
        ep.updated_at_secs = ctx.now_secs;
        ep.telegram_observation
    } else {
        ep_snap.telegram_observation
    };

    let decision_version = current_policy_version(entry, &req.input.resource_id);
    let summary = match reason_clean.as_deref() {
        Some(r) => format!(
            "TG-M02 answerChatJoinRequestQuery {} for {} ({})",
            action_str, req.input.query_id, r
        ),
        None => format!(
            "TG-M02 answerChatJoinRequestQuery {} for {}",
            action_str, req.input.query_id
        ),
    };

    entry.operations.insert(
        op_id.clone(),
        EntryOperationRecord {
            id: op_id.clone(),
            version: 1,
            created_at_secs: ctx.now_secs,
            updated_at_secs: ctx.now_secs,
            tenant_id: tenant_id.clone(),
            resource_id: req.input.resource_id.clone(),
            actor_id: ctx.subject_id.to_owned(),
            intent_id: "ANSWER_GUARD_QUERY".to_owned(),
            command_id: "TG-M02:answerChatJoinRequestQuery".to_owned(),
            decision_version,
            binding_epoch: 1,
            proof_id: None,
            cause_root_id: Some(query_snap.episode_id.clone()),
            deadline_secs: Some(query_snap.query_expires_at_secs),
            reason_code: Some(default_reason_code.to_owned()),
            state: EntryOperationState::Confirmed,
            dispatched_at_secs: Some(ctx.now_secs),
            observed_at_secs: ctx.now_secs,
            telegram_observation: honest_observation,
            local_decision_ref: Some(query_snap.episode_id.clone()),
            summary,
        },
    );

    let result = json!({
        "query_id": query_snap.query_id,
        "resource_id": query_snap.resource_id,
        "episode_id": query_snap.episode_id,
        "entry_generation": query_snap.entry_generation,
        "action": action_str,
        "query_state": new_query_state.as_str(),
        "local_decision": new_local_decision.as_str(),
        "telegram_observation": honest_observation.as_str(),
        "operation_id": op_id,
        "answered_at": format_utc_rfc3339(ctx.now_secs),
    });

    push_audit_event(
        entry,
        ctx,
        CMD_ENTRY_ACTION,
        &tenant_id,
        &query_snap.query_id,
        default_reason_code,
    );
    push_event(
        entry,
        "entry.guard.query.answered",
        &tenant_id,
        &query_snap.resource_id,
        &query_snap.query_id,
        ctx,
        result.clone(),
    );
    let _ = record_commit_receipt(
        entry,
        CMD_ENTRY_ACTION,
        ctx,
        &tenant_id,
        &query_snap.query_id,
        decision_version,
    );

    if let Some(idem_key) = idem_key_opt {
        store_idempotency(
            entry,
            CMD_ANSWER_GUARD_QUERY_IDEM,
            ctx.subject_id,
            idem_key,
            payload_sha256,
            result.clone(),
            ctx.now_secs,
        );
    }

    Ok(EntryOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

// ============================================================================
// Synthetic Testing Event Handlers (`POST /v2/testing/entry-event`)
// ============================================================================

/// Handles `POST /v2/testing/entry-event` (`kind: "GUARD_CAPABILITY_UPDATE"`).
///
/// Updates ONLY `ResourceEntryMeta.guard_capable` from synthetic
/// `getMe.supports_join_request_queries`. NEVER mutates `guard_assigned` (including when
/// `via_set_my_settings == true`). Absent capability observation stays `TriState::Unknown`.
pub fn handle_testing_guard_capability_update(
    entry: &mut EntryControlState,
    mgmt: &mut ManagementOpsState,
    payload: &Value,
    now_secs: i64,
) -> Result<Value, EntryError> {
    let input: TestingGuardCapabilityUpdateInput = serde_json::from_value(payload.clone())
        .map_err(|_| EntryError::invalid_request("GUARD_CAPABILITY_UPDATE_SCHEMA_INVALID"))?;

    if !is_valid_opaque_id(&input.resource_id) {
        return Err(EntryError::invalid_request_field(
            "RESOURCE_ID_INVALID",
            "resource_id",
            "FORMAT",
        ));
    }

    let new_capable = input.guard_capable.unwrap_or(TriState::Unknown);
    {
        let Some(meta) = entry.resource_meta.get_mut(&input.resource_id) else {
            return Err(EntryError::not_found("RESOURCE_NOT_FOUND"));
        };
        meta.guard_capable = new_capable;
        // CRITICAL INVARIANT (`11_TELEGRAM_REGISTRY.md`):
        // Updating `guard_capable` or `setMySettings` NEVER mutates `guard_assigned` or `guard_bot_id`.
    }

    reconcile_guard_degradation(entry, &input.resource_id);

    let Some(meta_snap) = entry.resource_meta.get(&input.resource_id).cloned() else {
        return Err(EntryError::not_found("RESOURCE_NOT_FOUND"));
    };
    sync_mgmt_resource_guard_and_rights(mgmt, &meta_snap, now_secs);

    let out = json!({
        "resource_id": meta_snap.resource_id,
        "tenant_id": meta_snap.tenant_id,
        "guard_capable": meta_snap.guard_capable.as_str(),
        "guard_assigned": meta_snap.guard_assigned.as_str(),
        "guard_bot_id": meta_snap.guard_bot_id,
        "via_set_my_settings": input.via_set_my_settings,
        "degraded": meta_snap.degraded,
        "degraded_reason": meta_snap.degraded_reason,
        "observed_at": format_utc_rfc3339(now_secs),
    });

    push_testing_event(
        entry,
        "entry.guard.capability.updated",
        &meta_snap.tenant_id,
        &meta_snap.resource_id,
        &meta_snap.resource_id,
        out.clone(),
        now_secs,
    );

    Ok(out)
}

/// Handles `POST /v2/testing/entry-event` (`kind: "GUARD_ASSIGNMENT_UPDATE"`).
///
/// Updates ONLY `ResourceEntryMeta.guard_assigned` & `guard_bot_id` from synthetic
/// `getChat.guard_bot` manual appointment/read-back (independent from `guard_capable`).
/// Missing observation stays `TriState::Unknown`. Clears `MISSING_GUARD` degradation ONLY when
/// `bot_is_admin && can_invite_users && guard_capable == True && guard_assigned == True`.
pub fn handle_testing_guard_assignment_update(
    entry: &mut EntryControlState,
    mgmt: &mut ManagementOpsState,
    payload: &Value,
    now_secs: i64,
) -> Result<Value, EntryError> {
    let input: TestingGuardAssignmentUpdateInput = serde_json::from_value(payload.clone())
        .map_err(|_| EntryError::invalid_request("GUARD_ASSIGNMENT_UPDATE_SCHEMA_INVALID"))?;

    if !is_valid_opaque_id(&input.resource_id) {
        return Err(EntryError::invalid_request_field(
            "RESOURCE_ID_INVALID",
            "resource_id",
            "FORMAT",
        ));
    }
    let clean_bot_id = match input.guard_bot_id {
        Some(ref bid) => {
            let trimmed = bid.trim();
            if trimmed.is_empty() {
                None
            } else if is_valid_opaque_id(trimmed) {
                Some(trimmed.to_owned())
            } else {
                return Err(EntryError::invalid_request_field(
                    "GUARD_BOT_ID_INVALID",
                    "guard_bot_id",
                    "FORMAT",
                ));
            }
        }
        None => None,
    };

    let new_assigned = input.guard_assigned.unwrap_or(TriState::Unknown);
    {
        let Some(meta) = entry.resource_meta.get_mut(&input.resource_id) else {
            return Err(EntryError::not_found("RESOURCE_NOT_FOUND"));
        };
        meta.guard_assigned = new_assigned;
        match new_assigned {
            TriState::True => {
                if let Some(bid) = clean_bot_id {
                    meta.guard_bot_id = Some(bid);
                }
            }
            TriState::False | TriState::Unknown => {
                meta.guard_bot_id = None;
            }
        }
    }

    reconcile_guard_degradation(entry, &input.resource_id);

    let Some(meta_snap) = entry.resource_meta.get(&input.resource_id).cloned() else {
        return Err(EntryError::not_found("RESOURCE_NOT_FOUND"));
    };
    sync_mgmt_resource_guard_and_rights(mgmt, &meta_snap, now_secs);

    let out = json!({
        "resource_id": meta_snap.resource_id,
        "tenant_id": meta_snap.tenant_id,
        "guard_capable": meta_snap.guard_capable.as_str(),
        "guard_assigned": meta_snap.guard_assigned.as_str(),
        "guard_bot_id": meta_snap.guard_bot_id,
        "degraded": meta_snap.degraded,
        "degraded_reason": meta_snap.degraded_reason,
        "observed_at": format_utc_rfc3339(now_secs),
    });

    push_testing_event(
        entry,
        "entry.guard.assignment.updated",
        &meta_snap.tenant_id,
        &meta_snap.resource_id,
        &meta_snap.resource_id,
        out.clone(),
        now_secs,
    );

    Ok(out)
}

/// Handles `POST /v2/testing/entry-event` (`kind: "GUARD_QUERY_EXPIRE"`).
///
/// Marks `GuardQueryRecord` `Expired` while strictly preserving linked
/// `EntryEpisodeRecord.submission_id`, `submission_state`, and `submission_ttl_expires_at_secs`,
/// setting `route_classification = GuardQueryExpired`, `local_decision = FallbackRequired`, and
/// `recovery_action = Some(RecoveryAction::Reenter)`.
pub fn handle_testing_guard_query_expire(
    entry: &mut EntryControlState,
    payload: &Value,
    now_secs: i64,
) -> Result<Value, EntryError> {
    let input: TestingGuardQueryExpireInput = serde_json::from_value(payload.clone())
        .map_err(|_| EntryError::invalid_request("GUARD_QUERY_EXPIRE_SCHEMA_INVALID"))?;

    if !is_valid_opaque_id(&input.query_id) {
        return Err(EntryError::invalid_request_field(
            "QUERY_ID_INVALID",
            "query_id",
            "FORMAT",
        ));
    }

    let effective_now = input.now_secs.unwrap_or(now_secs);
    let query_snap = {
        let Some(query) = entry.guard_queries.get_mut(&input.query_id) else {
            return Err(EntryError::not_found("GUARD_QUERY_NOT_FOUND"));
        };
        if matches!(
            query.state,
            GuardQueryState::Approved | GuardQueryState::Declined
        ) {
            return Err(EntryError::invalid_state("GUARD_QUERY_ALREADY_TERMINAL"));
        }
        query.state = GuardQueryState::Expired;
        query.clone()
    };

    let (submission_id, submission_state) =
        if let Some(ep) = entry.episodes.get_mut(&query_snap.episode_id) {
            // Preserve `submission_id`, `submission_state`, and `submission_ttl_expires_at_secs` untouched.
            ep.route_classification = RouteClassification::GuardQueryExpired;
            ep.local_decision = EntryLocalDecision::FallbackRequired;
            ep.recovery_action = Some(RecoveryAction::Reenter);
            ep.updated_at_secs = effective_now;
            (ep.submission_id.clone(), ep.submission_state.clone())
        } else {
            (None, None)
        };

    let out = json!({
        "query_id": query_snap.query_id,
        "resource_id": query_snap.resource_id,
        "episode_id": query_snap.episode_id,
        "entry_generation": query_snap.entry_generation,
        "query_state": GuardQueryState::Expired.as_str(),
        "route_classification": RouteClassification::GuardQueryExpired.as_str(),
        "local_decision": EntryLocalDecision::FallbackRequired.as_str(),
        "recovery_action": RecoveryAction::Reenter.as_str(),
        "submission_id": submission_id,
        "submission_state": submission_state,
        "expired_at": format_utc_rfc3339(effective_now),
    });

    push_testing_event(
        entry,
        "entry.guard.query.expired",
        &query_snap.tenant_id,
        &query_snap.resource_id,
        &query_snap.query_id,
        out.clone(),
        effective_now,
    );

    Ok(out)
}

/// Handles `POST /v2/testing/entry-event` (`kind: "MY_CHAT_MEMBER_RIGHTS_CHANGE"`).
///
/// Updates `bot_is_admin`, `can_invite_users`, `can_restrict_members`. When
/// `!bot_is_admin || !can_invite_users`: sets `degraded = true`,
/// `degraded_reason = Some("BOT_RIGHTS_LOST")`, pauses active pending `STRICT` episodes on that
/// resource (`route_classification = RightsLost`, `local_decision = EntryUnavailable`,
/// `recovery_action = Some(RecoveryAction::Support)`), and emits an audit + operation record
/// without erasing existing approved grants or submissions.
pub fn handle_testing_my_chat_member_rights_change(
    entry: &mut EntryControlState,
    mgmt: &mut ManagementOpsState,
    payload: &Value,
    now_secs: i64,
) -> Result<Value, EntryError> {
    let input: TestingMyChatMemberRightsChangeInput = serde_json::from_value(payload.clone())
        .map_err(|_| EntryError::invalid_request("MY_CHAT_MEMBER_RIGHTS_CHANGE_SCHEMA_INVALID"))?;

    if !is_valid_opaque_id(&input.resource_id) {
        return Err(EntryError::invalid_request_field(
            "RESOURCE_ID_INVALID",
            "resource_id",
            "FORMAT",
        ));
    }

    let tenant_id = {
        let Some(meta) = entry.resource_meta.get_mut(&input.resource_id) else {
            return Err(EntryError::not_found("RESOURCE_NOT_FOUND"));
        };
        meta.bot_is_admin = input.bot_is_admin;
        meta.can_invite_users = input.can_invite_users;
        meta.can_restrict_members = input.can_restrict_members;
        meta.tenant_id.clone()
    };

    reconcile_guard_degradation(entry, &input.resource_id);

    let rights_lost = !input.bot_is_admin || !input.can_invite_users;
    let mut paused_episode_ids: Vec<String> = Vec::new();
    if rights_lost {
        for ep in entry.episodes.values_mut() {
            if ep.tenant_id == tenant_id
                && ep.resource_id == input.resource_id
                && ep.frozen_entry_mode == EntryMode::Strict
                && ep.local_decision == EntryLocalDecision::Pending
            {
                ep.route_classification = RouteClassification::RightsLost;
                ep.local_decision = EntryLocalDecision::EntryUnavailable;
                ep.recovery_action = Some(RecoveryAction::Support);
                ep.updated_at_secs = now_secs;
                paused_episode_ids.push(ep.episode_id.clone());
            }
        }
    }

    let Some(meta_snap) = entry.resource_meta.get(&input.resource_id).cloned() else {
        return Err(EntryError::not_found("RESOURCE_NOT_FOUND"));
    };
    sync_mgmt_resource_guard_and_rights(mgmt, &meta_snap, now_secs);

    let op_id = fresh_id(entry, "op-rights-chg");
    let decision_version = current_policy_version(entry, &meta_snap.resource_id);
    let binding_epoch = current_binding_epoch(mgmt, &tenant_id);
    let reason_code = if rights_lost {
        "BOT_RIGHTS_LOST"
    } else {
        "BOT_RIGHTS_UPDATED"
    };
    let summary = format!(
        "my_chat_member rights update: bot_is_admin={}, can_invite_users={}, can_restrict_members={}, paused_strict_episodes={}",
        meta_snap.bot_is_admin,
        meta_snap.can_invite_users,
        meta_snap.can_restrict_members,
        paused_episode_ids.len()
    );

    entry.operations.insert(
        op_id.clone(),
        EntryOperationRecord {
            id: op_id.clone(),
            version: 1,
            created_at_secs: now_secs,
            updated_at_secs: now_secs,
            tenant_id: tenant_id.clone(),
            resource_id: meta_snap.resource_id.clone(),
            actor_id: "system:telegram-adapter".to_owned(),
            intent_id: "MY_CHAT_MEMBER_RIGHTS_CHANGE".to_owned(),
            command_id: "TG-U03:my_chat_member".to_owned(),
            decision_version,
            binding_epoch,
            proof_id: None,
            cause_root_id: None,
            deadline_secs: None,
            reason_code: Some(reason_code.to_owned()),
            state: EntryOperationState::Confirmed,
            dispatched_at_secs: Some(now_secs),
            observed_at_secs: now_secs,
            telegram_observation: ObservationPresence::Unknown,
            local_decision_ref: None,
            summary,
        },
    );

    let audit_id = fresh_id(entry, "aud-entry");
    entry.audit_events.push(EntryAuditEvent {
        audit_id,
        command_id: "TG-U03:my_chat_member".to_owned(),
        actor_subject_id: "system:telegram-adapter".to_owned(),
        tenant_id: tenant_id.clone(),
        target_id: meta_snap.resource_id.clone(),
        outcome: reason_code.to_owned(),
        correlation_id: format!("testing-entry-{now_secs}"),
        recorded_at_secs: now_secs,
    });

    let out = json!({
        "resource_id": meta_snap.resource_id,
        "tenant_id": meta_snap.tenant_id,
        "bot_is_admin": meta_snap.bot_is_admin,
        "can_invite_users": meta_snap.can_invite_users,
        "can_restrict_members": meta_snap.can_restrict_members,
        "degraded": meta_snap.degraded,
        "degraded_reason": meta_snap.degraded_reason,
        "paused_episode_ids": paused_episode_ids,
        "operation_id": op_id,
        "observed_at": format_utc_rfc3339(now_secs),
    });

    push_testing_event(
        entry,
        "entry.bot.rights.changed",
        &tenant_id,
        &meta_snap.resource_id,
        &op_id,
        out.clone(),
        now_secs,
    );

    Ok(out)
}

// ============================================================================
// Unit Tests (`FC-ENTRY-GUARD` / `C04`)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        authority::model::{
            CapabilityGrant, Membership, Project, ProjectStatus, Role, Status,
        },
        core_ops::{
            entry::model::{
                DEV29_SEED_TS_SECS, EntryEpisodeRecord, GUARD_QUERY_TTL_SECS,
                GUARD_WEBAPP_WINDOW_SECS, GuardQueryRecord, RESOURCE_ALPHA_PRIMARY,
                seed_dev29_fixtures,
            },
            onboarding::model::OnboardingState,
        },
    };
    use std::collections::BTreeSet;

    fn test_ctx<'a>(subject_id: &'a str, now_secs: i64) -> EntryContext<'a> {
        EntryContext {
            subject_id,
            session_id: "sess-guard-1",
            session_purpose: "STANDARD",
            session_expires_at_secs: now_secs + 900,
            audience_bot_id: "bot-dev25-alpha",
            locale: "ru",
            correlation_id: "corr-guard-1",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }

    fn seeded_fixture() -> (AuthorityState, ManagementOpsState, EntryControlState) {
        let authority = AuthorityState::default();
        let mut mgmt = ManagementOpsState::default();
        let mut onboarding = OnboardingState::default();
        let mut entry = EntryControlState::default();
        seed_dev29_fixtures(&mut entry, &mut mgmt, &mut onboarding, DEV29_SEED_TS_SECS);
        (authority, mgmt, entry)
    }

    fn insert_strict_episode_and_query(
        entry: &mut EntryControlState,
        episode_id: &str,
        query_id: &str,
        subject_id: &str,
        entry_generation: u64,
        submission_id: Option<&str>,
        now_secs: i64,
    ) {
        entry.episodes.insert(
            episode_id.to_owned(),
            EntryEpisodeRecord {
                episode_id: episode_id.to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                subject_id: subject_id.to_owned(),
                entry_generation,
                frozen_policy_id: "pol-alpha-1".to_owned(),
                frozen_policy_revision: 1,
                frozen_entry_mode: EntryMode::Strict,
                submission_id: submission_id.map(str::to_owned),
                submission_state: submission_id.map(|_| "SUBMITTED".to_owned()),
                submission_ttl_expires_at_secs: submission_id.map(|_| now_secs + 7 * 86_400),
                local_decision: EntryLocalDecision::Pending,
                route_classification: RouteClassification::ManagedStrict,
                recovery_action: None,
                telegram_observation: ObservationPresence::Unknown,
                channel_read_observed: false,
                discussion_member_observed: ObservationPresence::Unknown,
                created_at_secs: now_secs,
                updated_at_secs: now_secs,
            },
        );
        entry.guard_queries.insert(
            query_id.to_owned(),
            GuardQueryRecord {
                query_id: query_id.to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                community_id: "comm-alpha".to_owned(),
                subject_id: subject_id.to_owned(),
                episode_id: episode_id.to_owned(),
                entry_generation,
                state: GuardQueryState::Active,
                created_at_secs: now_secs,
                webapp_deadline_secs: now_secs + GUARD_WEBAPP_WINDOW_SECS,
                query_expires_at_secs: now_secs + GUARD_QUERY_TTL_SECS,
                answered_at_secs: None,
                answer_action: None,
                operation_id: None,
            },
        );
    }

    #[test]
    fn guard_capability_update_via_set_my_settings_never_auto_appoints_and_missing_stays_unknown() {
        let (_authority, mut mgmt, mut entry) = seeded_fixture();
        let meta = entry.resource_meta.get_mut(RESOURCE_ALPHA_PRIMARY).unwrap();
        meta.guard_capable = TriState::Unknown;
        meta.guard_assigned = TriState::False;
        meta.guard_bot_id = None;
        meta.degraded = true;
        meta.degraded_reason = Some("MISSING_GUARD".to_owned());

        let out = handle_testing_guard_capability_update(
            &mut entry,
            &mut mgmt,
            &json!({
                "kind": "GUARD_CAPABILITY_UPDATE",
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "guard_capable": "TRUE",
                "via_set_my_settings": true,
            }),
            DEV29_SEED_TS_SECS + 10,
        )
        .expect("capability update must succeed");

        assert_eq!(out["guard_capable"], "TRUE");
        assert_eq!(out["guard_assigned"], "FALSE");
        assert_eq!(out["via_set_my_settings"], true);
        assert_eq!(out["degraded"], true);
        assert_eq!(out["degraded_reason"], "MISSING_GUARD");

        let meta_after = &entry.resource_meta[RESOURCE_ALPHA_PRIMARY];
        assert_eq!(meta_after.guard_capable, TriState::True);
        assert_eq!(meta_after.guard_assigned, TriState::False);
        assert!(meta_after.guard_bot_id.is_none());

        // Missing observation stays TriState::Unknown.
        let unknown_out = handle_testing_guard_capability_update(
            &mut entry,
            &mut mgmt,
            &json!({
                "kind": "GUARD_CAPABILITY_UPDATE",
                "resource_id": RESOURCE_ALPHA_PRIMARY,
            }),
            DEV29_SEED_TS_SECS + 20,
        )
        .expect("missing capability observation must default to UNKNOWN");
        assert_eq!(unknown_out["guard_capable"], "UNKNOWN");
        assert_eq!(
            entry.resource_meta[RESOURCE_ALPHA_PRIMARY].guard_capable,
            TriState::Unknown
        );
    }

    #[test]
    fn guard_assignment_clears_missing_guard_only_when_capable_assigned_and_rights_all_hold() {
        let (_authority, mut mgmt, mut entry) = seeded_fixture();
        let meta = entry.resource_meta.get_mut(RESOURCE_ALPHA_PRIMARY).unwrap();
        meta.guard_capable = TriState::Unknown;
        meta.guard_assigned = TriState::Unknown;
        meta.guard_bot_id = None;
        meta.degraded = true;
        meta.degraded_reason = Some("MISSING_GUARD".to_owned());

        // Step 1: Manual appointment sets guard_assigned = TRUE, but guard_capable is still UNKNOWN.
        let step1 = handle_testing_guard_assignment_update(
            &mut entry,
            &mut mgmt,
            &json!({
                "kind": "GUARD_ASSIGNMENT_UPDATE",
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "guard_assigned": "TRUE",
                "guard_bot_id": "bot-dev25-alpha",
            }),
            DEV29_SEED_TS_SECS + 10,
        )
        .expect("assignment update must succeed");
        assert_eq!(step1["guard_capable"], "UNKNOWN");
        assert_eq!(step1["guard_assigned"], "TRUE");
        assert_eq!(step1["guard_bot_id"], "bot-dev25-alpha");
        assert_eq!(step1["degraded"], true);
        assert_eq!(step1["degraded_reason"], "MISSING_GUARD");

        // Step 2: Lose bot_is_admin and set guard_capable = TRUE -> must remain degraded (BOT_RIGHTS_LOST).
        entry
            .resource_meta
            .get_mut(RESOURCE_ALPHA_PRIMARY)
            .unwrap()
            .bot_is_admin = false;
        let step2 = handle_testing_guard_capability_update(
            &mut entry,
            &mut mgmt,
            &json!({
                "kind": "GUARD_CAPABILITY_UPDATE",
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "guard_capable": "TRUE",
            }),
            DEV29_SEED_TS_SECS + 20,
        )
        .expect("capability update must succeed");
        assert_eq!(step2["degraded"], true);
        assert_eq!(step2["degraded_reason"], "BOT_RIGHTS_LOST");

        // Step 3: Restore rights while guard_capable == True && guard_assigned == True -> degradation clears!
        let step3 = handle_testing_my_chat_member_rights_change(
            &mut entry,
            &mut mgmt,
            &json!({
                "kind": "MY_CHAT_MEMBER_RIGHTS_CHANGE",
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "bot_is_admin": true,
                "can_invite_users": true,
                "can_restrict_members": true,
            }),
            DEV29_SEED_TS_SECS + 30,
        )
        .expect("rights restore must succeed");
        assert_eq!(step3["degraded"], false);
        assert!(step3["degraded_reason"].is_null());

        // Step 4: Missing assignment observation maps to UNKNOWN and re-triggers MISSING_GUARD on STRICT.
        let step4 = handle_testing_guard_assignment_update(
            &mut entry,
            &mut mgmt,
            &json!({
                "kind": "GUARD_ASSIGNMENT_UPDATE",
                "resource_id": RESOURCE_ALPHA_PRIMARY,
            }),
            DEV29_SEED_TS_SECS + 40,
        )
        .expect("missing assignment must default to UNKNOWN");
        assert_eq!(step4["guard_assigned"], "UNKNOWN");
        assert!(step4["guard_bot_id"].is_null());
        assert_eq!(step4["degraded"], true);
        assert_eq!(step4["degraded_reason"], "MISSING_GUARD");
    }

    #[test]
    fn verify_guard_config_enforces_capability_supports_binding_manage_and_records_operation() {
        let (mut authority, mut mgmt, mut entry) = seeded_fixture();
        let req = json!({
            "request_id": "req-verify-1",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "intent": "VERIFY_GUARD_CONFIG", "resource_id": RESOURCE_ALPHA_PRIMARY },
            "idempotency_key": "idem-verify-1",
        });

        // Admin without entry.manage or BindingManage -> 403 FORBIDDEN
        let admin_ctx = test_ctx("subj-dev25-admin", DEV29_SEED_TS_SECS + 50);
        let denied =
            handle_verify_guard_config(&authority, &mut mgmt, &mut entry, &admin_ctx, &req)
                .expect_err("admin lacking entry.manage must be rejected");
        assert_eq!(denied.status, 403);
        assert_eq!(denied.code, "FORBIDDEN");

        // Owner with entry.manage succeeds and creates durable operation
        let owner_ctx = test_ctx("subj-dev25-owner", DEV29_SEED_TS_SECS + 60);
        let outcome =
            handle_verify_guard_config(&authority, &mut mgmt, &mut entry, &owner_ctx, &req)
                .expect("owner verify must succeed");
        assert!(outcome.mutated);
        let res = &outcome.envelope["result"];
        assert_eq!(res["resource_id"], RESOURCE_ALPHA_PRIMARY);
        assert_eq!(res["guard_capable"], "TRUE");
        assert_eq!(res["guard_assigned"], "TRUE");
        assert_eq!(res["guard_bot_id"], "bot-dev25-alpha");
        assert_eq!(res["degraded"], false);
        let op_id = res["operation_id"].as_str().expect("operation_id string");
        assert!(entry.operations.contains_key(op_id));
        assert_eq!(
            entry.resource_meta[RESOURCE_ALPHA_PRIMARY].guard_last_verified_at,
            Some(DEV29_SEED_TS_SECS + 60)
        );

        // Idempotency replay returns read_only cached result without duplicate operation
        let op_count_before = entry.operations.len();
        let replay =
            handle_verify_guard_config(&authority, &mut mgmt, &mut entry, &owner_ctx, &req)
                .expect("idempotent replay must succeed");
        assert!(!replay.mutated);
        assert_eq!(entry.operations.len(), op_count_before);
        assert_eq!(replay.envelope["result"]["operation_id"], op_id);

        // Live AuthorityState Action::BindingManage grant authorizes verification without entry.manage
        let mut actions = BTreeSet::new();
        actions.insert(Action::BindingManage);
        authority.projects.insert(
            "proj-alpha".to_owned(),
            Project {
                id: "proj-alpha".to_owned(),
                owner_subject_id: "subj-dev25-owner".to_owned(),
                ownership_epoch: 1,
                version: 1,
                status: ProjectStatus::Active,
            },
        );
        authority.memberships.insert(
            "mem-owner".to_owned(),
            Membership {
                id: "mem-owner".to_owned(),
                subject_id: "subj-dev25-owner".to_owned(),
                project_id: "proj-alpha".to_owned(),
                role: Role::Owner,
                epoch: 1,
                version: 1,
                status: Status::Active,
            },
        );
        authority.memberships.insert(
            "mem-admin".to_owned(),
            Membership {
                id: "mem-admin".to_owned(),
                subject_id: "subj-dev25-admin".to_owned(),
                project_id: "proj-alpha".to_owned(),
                role: Role::Admin,
                epoch: 1,
                version: 1,
                status: Status::Active,
            },
        );
        authority.grants.insert(
            "grant-owner-root".to_owned(),
            CapabilityGrant {
                id: "grant-owner-root".to_owned(),
                subject_id: "subj-dev25-owner".to_owned(),
                scope: Scope::Project {
                    project_id: "proj-alpha".to_owned(),
                },
                actions: actions.clone(),
                delegable: true,
                issuer_subject_id: "subj-dev25-owner".to_owned(),
                parent_grant_id: None,
                issuer_epoch: 1,
                subject_epoch: 1,
                ownership_epoch: 1,
                version: 1,
                status: Status::Active,
                expires_at: None,
            },
        );
        authority.grants.insert(
            "grant-bind-1".to_owned(),
            CapabilityGrant {
                id: "grant-bind-1".to_owned(),
                subject_id: "subj-dev25-admin".to_owned(),
                scope: Scope::Project {
                    project_id: "proj-alpha".to_owned(),
                },
                actions,
                delegable: false,
                issuer_subject_id: "subj-dev25-owner".to_owned(),
                parent_grant_id: Some("grant-owner-root".to_owned()),
                issuer_epoch: 1,
                subject_epoch: 1,
                ownership_epoch: 1,
                version: 1,
                status: Status::Active,
                expires_at: None,
            },
        );
        let req2 = json!({
            "request_id": "req-verify-2",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "intent": "VERIFY_GUARD_CONFIG", "resource_id": RESOURCE_ALPHA_PRIMARY },
        });
        let delegated_ok =
            handle_verify_guard_config(&authority, &mut mgmt, &mut entry, &admin_ctx, &req2)
                .expect("BindingManage grant must authorize verify");
        assert!(delegated_ok.mutated);
    }

    #[test]
    fn answer_guard_query_handles_approve_decline_queue_honest_observation_and_blocks_repurpose() {
        let (authority, _mgmt, mut entry) = seeded_fixture();
        let t0 = DEV29_SEED_TS_SECS + 100;
        insert_strict_episode_and_query(
            &mut entry,
            "ep-1",
            "gq-1",
            "subj-dev25-applicant",
            1,
            Some("sub-1"),
            t0,
        );

        // Unrelated applicant cannot answer someone else's query
        let other_ctx = test_ctx("subj-dev25-member", t0 + 10);
        let forbidden = handle_answer_guard_query(
            &authority,
            &mut entry,
            &other_ctx,
            &json!({
                "request_id": "req-ans-forb",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "intent": "ANSWER_GUARD_QUERY",
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "query_id": "gq-1",
                    "action": "APPROVE",
                },
            }),
        )
        .expect_err("unrelated user must receive 403");
        assert_eq!(forbidden.status, 403);

        // Self-subject with matching entry_generation can answer APPROVE
        let self_ctx = test_ctx("subj-dev25-applicant", t0 + 20);
        let approved = handle_answer_guard_query(
            &authority,
            &mut entry,
            &self_ctx,
            &json!({
                "request_id": "req-ans-1",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "intent": "ANSWER_GUARD_QUERY",
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "query_id": "gq-1",
                    "action": "APPROVE",
                },
            }),
        )
        .expect("matching subject approve must succeed");
        let res = &approved.envelope["result"];
        assert_eq!(res["query_state"], "APPROVED");
        assert_eq!(res["local_decision"], "APPROVED");
        // Honest observation: approval never fabricates PRESENT
        assert_eq!(res["telegram_observation"], "UNKNOWN");
        let op_id = res["operation_id"].as_str().unwrap();
        assert_eq!(
            entry.operations[op_id].command_id,
            "TG-M02:answerChatJoinRequestQuery"
        );
        assert_eq!(
            entry.operations[op_id].telegram_observation,
            ObservationPresence::Unknown
        );

        // Repurpose attempt on already-Approved query -> 409 INVALID_STATE
        let owner_ctx = test_ctx("subj-dev25-owner", t0 + 30);
        let repurpose = handle_answer_guard_query(
            &authority,
            &mut entry,
            &owner_ctx,
            &json!({
                "request_id": "req-ans-repurpose",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "intent": "ANSWER_GUARD_QUERY",
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "query_id": "gq-1",
                    "action": "DECLINE",
                },
            }),
        )
        .expect_err("terminal query cannot be repurposed");
        assert_eq!(repurpose.status, 409);
        assert_eq!(repurpose.detail_code, "GUARD_QUERY_NOT_ACTIVE_NO_REPURPOSE");

        // Cross-episode repurpose: ep-2 (gen 2) superseded by ep-3 (gen 3) -> gq-2 rejected
        insert_strict_episode_and_query(
            &mut entry,
            "ep-2",
            "gq-2",
            "subj-dev25-applicant",
            2,
            Some("sub-2"),
            t0 + 40,
        );
        insert_strict_episode_and_query(
            &mut entry,
            "ep-3",
            "gq-3",
            "subj-dev25-applicant",
            3,
            Some("sub-2"),
            t0 + 50,
        );
        let stale_gen = handle_answer_guard_query(
            &authority,
            &mut entry,
            &owner_ctx,
            &json!({
                "request_id": "req-ans-stale-gen",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "intent": "ANSWER_GUARD_QUERY",
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "query_id": "gq-2",
                    "action": "APPROVE",
                },
            }),
        )
        .expect_err("query from superseded generation must be rejected");
        assert_eq!(stale_gen.status, 409);
        assert_eq!(stale_gen.detail_code, "GUARD_QUERY_NOT_ACTIVE_NO_REPURPOSE");

        // QUEUE & DECLINE on latest episodes
        let queued = handle_answer_guard_query(
            &authority,
            &mut entry,
            &owner_ctx,
            &json!({
                "request_id": "req-ans-queue",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "intent": "ANSWER_GUARD_QUERY",
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "query_id": "gq-3",
                    "action": "QUEUE",
                    "reason": "manual review",
                },
            }),
        )
        .expect("QUEUE must succeed");
        assert_eq!(queued.envelope["result"]["query_state"], "QUEUED");
        assert_eq!(queued.envelope["result"]["local_decision"], "PENDING");

        insert_strict_episode_and_query(
            &mut entry,
            "ep-4",
            "gq-4",
            "subj-dev25-applicant",
            4,
            Some("sub-4"),
            t0 + 60,
        );
        let declined = handle_answer_guard_query(
            &authority,
            &mut entry,
            &owner_ctx,
            &json!({
                "request_id": "req-ans-decline",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "intent": "ANSWER_GUARD_QUERY",
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "query_id": "gq-4",
                    "action": "DECLINE",
                },
            }),
        )
        .expect("DECLINE must succeed");
        assert_eq!(declined.envelope["result"]["query_state"], "DECLINED");
        assert_eq!(declined.envelope["result"]["local_decision"], "DECLINED");
    }

    #[test]
    fn answer_guard_query_past_deadline_auto_expires_with_409_expired_and_preserves_submission() {
        let (authority, _mgmt, mut entry) = seeded_fixture();
        let t0 = DEV29_SEED_TS_SECS + 100;
        insert_strict_episode_and_query(
            &mut entry,
            "ep-exp-1",
            "gq-exp-1",
            "subj-dev25-applicant",
            1,
            Some("sub-keep-1"),
            t0,
        );

        let late_ctx = test_ctx("subj-dev25-owner", t0 + GUARD_QUERY_TTL_SECS + 1);
        let err = handle_answer_guard_query(
            &authority,
            &mut entry,
            &late_ctx,
            &json!({
                "request_id": "req-ans-late",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "intent": "ANSWER_GUARD_QUERY",
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "query_id": "gq-exp-1",
                    "action": "APPROVE",
                },
            }),
        )
        .expect_err("expired query must reject with 409 EXPIRED");

        assert_eq!(err.status, 409);
        assert_eq!(err.code, "EXPIRED");
        assert_eq!(err.detail_code, "GUARD_QUERY_EXPIRED");
        assert_eq!(entry.guard_queries["gq-exp-1"].state, GuardQueryState::Expired);

        let ep = &entry.episodes["ep-exp-1"];
        assert_eq!(ep.route_classification, RouteClassification::GuardQueryExpired);
        assert_eq!(ep.local_decision, EntryLocalDecision::FallbackRequired);
        assert_eq!(ep.recovery_action, Some(RecoveryAction::Reenter));
        // Linked submission MUST stay intact!
        assert_eq!(ep.submission_id.as_deref(), Some("sub-keep-1"));
        assert_eq!(ep.submission_state.as_deref(), Some("SUBMITTED"));
        assert_eq!(ep.submission_ttl_expires_at_secs, Some(t0 + 7 * 86_400));
    }

    #[test]
    fn testing_guard_query_expire_preserves_submission_and_blocks_subsequent_answer() {
        let (authority, _mgmt, mut entry) = seeded_fixture();
        let t0 = DEV29_SEED_TS_SECS + 200;
        insert_strict_episode_and_query(
            &mut entry,
            "ep-texp",
            "gq-texp",
            "subj-dev25-applicant",
            1,
            Some("sub-preserved-7d"),
            t0,
        );

        let out = handle_testing_guard_query_expire(
            &mut entry,
            &json!({
                "kind": "GUARD_QUERY_EXPIRE",
                "query_id": "gq-texp",
                "now_secs": t0 + 305,
            }),
            t0 + 305,
        )
        .expect("testing guard query expire must succeed");

        assert_eq!(out["query_state"], "EXPIRED");
        assert_eq!(out["route_classification"], "GUARD_QUERY_EXPIRED");
        assert_eq!(out["local_decision"], "FALLBACK_REQUIRED");
        assert_eq!(out["recovery_action"], "REENTER");
        assert_eq!(out["submission_id"], "sub-preserved-7d");
        assert_eq!(out["submission_state"], "SUBMITTED");

        let owner_ctx = test_ctx("subj-dev25-owner", t0 + 306);
        let rejected = handle_answer_guard_query(
            &authority,
            &mut entry,
            &owner_ctx,
            &json!({
                "request_id": "req-after-expire",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "intent": "ANSWER_GUARD_QUERY",
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "query_id": "gq-texp",
                    "action": "APPROVE",
                },
            }),
        )
        .expect_err("already expired query must return INVALID_STATE");
        assert_eq!(rejected.status, 409);
        assert_eq!(rejected.code, "INVALID_STATE");
        assert_eq!(rejected.detail_code, "GUARD_QUERY_NOT_ACTIVE_NO_REPURPOSE");
    }

    #[test]
    fn my_chat_member_rights_change_degrades_resource_and_pauses_only_pending_strict_episodes() {
        let (authority, mut mgmt, mut entry) = seeded_fixture();
        let t0 = DEV29_SEED_TS_SECS + 300;
        insert_strict_episode_and_query(
            &mut entry,
            "ep-strict-pending",
            "gq-strict-pending",
            "subj-dev25-applicant",
            1,
            Some("sub-strict-1"),
            t0,
        );

        // Already-approved strict episode must NOT be revoked/erased
        entry.episodes.insert(
            "ep-strict-approved".to_owned(),
            EntryEpisodeRecord {
                episode_id: "ep-strict-approved".to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                subject_id: "subj-dev25-member".to_owned(),
                entry_generation: 1,
                frozen_policy_id: "pol-alpha-1".to_owned(),
                frozen_policy_revision: 1,
                frozen_entry_mode: EntryMode::Strict,
                submission_id: Some("sub-approved".to_owned()),
                submission_state: Some("SUBMITTED".to_owned()),
                submission_ttl_expires_at_secs: Some(t0 + 7 * 86_400),
                local_decision: EntryLocalDecision::Approved,
                route_classification: RouteClassification::ManagedStrict,
                recovery_action: None,
                telegram_observation: ObservationPresence::Present,
                channel_read_observed: false,
                discussion_member_observed: ObservationPresence::Unknown,
                created_at_secs: t0,
                updated_at_secs: t0,
            },
        );

        // Pending FLEXIBLE episode is NOT paused by strict rights-loss handler
        entry.episodes.insert(
            "ep-flex-pending".to_owned(),
            EntryEpisodeRecord {
                episode_id: "ep-flex-pending".to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                subject_id: "subj-dev25-applicant-2".to_owned(),
                entry_generation: 1,
                frozen_policy_id: "pol-alpha-1".to_owned(),
                frozen_policy_revision: 1,
                frozen_entry_mode: EntryMode::Flexible,
                submission_id: None,
                submission_state: None,
                submission_ttl_expires_at_secs: None,
                local_decision: EntryLocalDecision::Pending,
                route_classification: RouteClassification::FlexibleDirect,
                recovery_action: None,
                telegram_observation: ObservationPresence::Present,
                channel_read_observed: false,
                discussion_member_observed: ObservationPresence::Unknown,
                created_at_secs: t0,
                updated_at_secs: t0,
            },
        );

        let out = handle_testing_my_chat_member_rights_change(
            &mut entry,
            &mut mgmt,
            &json!({
                "kind": "MY_CHAT_MEMBER_RIGHTS_CHANGE",
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "bot_is_admin": true,
                "can_invite_users": false,
                "can_restrict_members": true,
            }),
            t0 + 25,
        )
        .expect("rights change must succeed");

        assert_eq!(out["degraded"], true);
        assert_eq!(out["degraded_reason"], "BOT_RIGHTS_LOST");
        assert_eq!(out["paused_episode_ids"], json!(["ep-strict-pending"]));
        let op_id = out["operation_id"].as_str().expect("operation_id");
        assert!(entry.operations.contains_key(op_id));
        assert!(!entry.audit_events.is_empty());

        let paused = &entry.episodes["ep-strict-pending"];
        assert_eq!(paused.route_classification, RouteClassification::RightsLost);
        assert_eq!(paused.local_decision, EntryLocalDecision::EntryUnavailable);
        assert_eq!(paused.recovery_action, Some(RecoveryAction::Support));
        assert_eq!(paused.submission_id.as_deref(), Some("sub-strict-1"));

        // Approved episode untouched!
        let approved = &entry.episodes["ep-strict-approved"];
        assert_eq!(approved.local_decision, EntryLocalDecision::Approved);
        assert_eq!(approved.recovery_action, None);

        // Flexible episode untouched!
        let flex = &entry.episodes["ep-flex-pending"];
        assert_eq!(flex.local_decision, EntryLocalDecision::Pending);

        // Answering guard query while bot rights are lost -> 409 INVALID_STATE (BOT_RIGHTS_LOST)
        let owner_ctx = test_ctx("subj-dev25-owner", t0 + 30);
        let blocked = handle_answer_guard_query(
            &authority,
            &mut entry,
            &owner_ctx,
            &json!({
                "request_id": "req-rights-lost-ans",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "intent": "ANSWER_GUARD_QUERY",
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "query_id": "gq-strict-pending",
                    "action": "APPROVE",
                },
            }),
        )
        .expect_err("answering query under lost bot rights must fail closed");
        assert_eq!(blocked.status, 409);
        assert_eq!(blocked.detail_code, "BOT_RIGHTS_LOST");
    }
}
