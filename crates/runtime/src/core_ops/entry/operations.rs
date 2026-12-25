//! DEV-29 Wave 2 (S8): Unified `CR-10.operation.{list,read,reconcile,cancel}.v1`,
//! `OPERATION_OUTCOME_REPORT`, `UNKNOWN` non-retry & cancel-unsent-only semantics,
//! and `CR-04.entry.projection.v1` read-only snapshot builder separating
//! System Decision, Operation State, and Telegram Observation.
//!
//! Security & domain invariants:
//! - Strictly fail-closed: rejects `BOOTSTRAP_RESTRICTED` sessions (`403 FORBIDDEN`)
//!   and derives all authorization from explicit role-free capabilities.
//! - Preserves DEV-26 `management_ops::handle_operation_{list,read}` compatibility
//!   while returning exact Frozen D2 schema payloads for DEV-29 operations.
//! - Never fakes cancellation on dispatched operations (`RUNNING`/`UNKNOWN` -> `UNKNOWN`
//!   with `DISPATCHED_CANNOT_PROVE_UNSENT`) and never blind-retries `UNKNOWN`.
//! - Uses caller-supplied UTC `now_secs` only; zero ambient clocks, zero let-chains.

use super::{
    EntryContext, EntryOutcome, EntrySecurityReferencesInput, EntryWireScope, check_idempotency,
    ensure_not_bootstrap, format_utc_rfc3339, map_management_error, push_audit_event, push_event,
    record_commit_receipt, sha256_payload_hex, store_idempotency,
    model::{
        EntryCapability, EntryControlState, EntryEpisodeRecord, EntryError, EntryOperationRecord,
        EntryOperationState, GuardQueryRecord, ModerationRestrictionRecord, ObservationPresence,
        OnboardingReminderRecord, ReminderState, ReminderSuppressionRecord, is_valid_opaque_id,
    },
    wrap_ok,
};
use crate::{
    authority::model::AuthorityState,
    core_ops::{
        management_ops::{self, ManagementOpsState, OperationLogRecord},
        onboarding::model::OnboardingState,
    },
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;

const MAX_OPERATION_LIST_LIMIT: usize = 100;
const MAX_REASON_CODE_LEN: usize = 64;
const MAX_PROJECTION_EPISODES: usize = 25;

// ============================================================================
// Wire Request Types (Frozen D2 & Declared Entry Projection)
// ============================================================================

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct OperationListPageInput {
    #[serde(default)]
    limit: Option<u64>,
    #[serde(default)]
    cursor: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct OperationListInput {
    #[serde(default)]
    resource_id: Option<String>,
    #[serde(default)]
    page: Option<OperationListPageInput>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct OperationListRequest {
    request_id: String,
    scope: EntryWireScope,
    #[serde(default)]
    input: OperationListInput,
    #[serde(default, rename = "security_references")]
    _security_references: Option<EntrySecurityReferencesInput>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct OperationReadInput {
    operation_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct OperationReadRequest {
    request_id: String,
    scope: EntryWireScope,
    input: OperationReadInput,
    #[serde(default, rename = "security_references")]
    _security_references: Option<EntrySecurityReferencesInput>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct OperationReconcileInput {
    operation_id: String,
    #[serde(default)]
    telegram_observation: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct OperationReconcileRequest {
    request_id: String,
    scope: EntryWireScope,
    input: OperationReconcileInput,
    idempotency_key: String,
    expected_version: u64,
    #[serde(default, rename = "security_references")]
    _security_references: Option<EntrySecurityReferencesInput>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct OperationCancelInput {
    operation_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct OperationCancelRequest {
    request_id: String,
    scope: EntryWireScope,
    input: OperationCancelInput,
    idempotency_key: String,
    expected_version: u64,
    #[serde(default, rename = "security_references")]
    _security_references: Option<EntrySecurityReferencesInput>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct EntryProjectionInput {
    #[serde(default)]
    resource_id: Option<String>,
    #[serde(default)]
    view: Option<String>,
    #[serde(default)]
    subject_id: Option<String>,
    #[serde(default)]
    episode_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct EntryProjectionRequest {
    request_id: String,
    scope: EntryWireScope,
    #[serde(default)]
    input: EntryProjectionInput,
    #[serde(default, rename = "security_references")]
    _security_references: Option<EntrySecurityReferencesInput>,
}

// ============================================================================
// Shared Parsing & Serialization Helpers
// ============================================================================

fn truncate_reason_code(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "OK".to_owned();
    }
    trimmed.chars().take(MAX_REASON_CODE_LEN).collect()
}

fn parse_observation_presence(
    raw: &str,
    field: &'static str,
) -> Result<ObservationPresence, EntryError> {
    match raw {
        "PRESENT" => Ok(ObservationPresence::Present),
        "ABSENT" => Ok(ObservationPresence::Absent),
        "UNKNOWN" => Ok(ObservationPresence::Unknown),
        _ => Err(EntryError::invalid_request_field(
            "INVALID_TELEGRAM_OBSERVATION",
            field,
            "FORMAT",
        )),
    }
}

fn parse_report_operation_state(raw: &str) -> Result<EntryOperationState, EntryError> {
    match raw {
        "CONFIRMED" => Ok(EntryOperationState::Confirmed),
        "FAILED" => Ok(EntryOperationState::Failed),
        "UNKNOWN" => Ok(EntryOperationState::Unknown),
        "EXPIRED" => Ok(EntryOperationState::Expired),
        _ => Err(EntryError::invalid_request_field(
            "INVALID_OPERATION_OUTCOME_STATE",
            "operation_state",
            "FORMAT",
        )),
    }
}

fn mgmt_operation_to_json(op: &OperationLogRecord) -> Value {
    json!({
        "operation_id": op.operation_id,
        "command_id": op.command_id,
        "state": op.state,
        "local_state": op.local_state,
        "external_state": op.external_state,
        "last_confirmed_observation": op.last_confirmed_observation,
        "scoped_reason": op.scoped_reason,
        "correlation_id": op.correlation_id,
        "reason_code": op.reason_code,
        "observed_at": op.observed_at,
    })
}

fn entry_operation_to_list_json(op: &EntryOperationRecord, correlation_id: &str) -> Value {
    let reason_code = truncate_reason_code(op.reason_code.as_deref().unwrap_or("OK"));
    let last_confirmed = match op.telegram_observation {
        ObservationPresence::Unknown => Value::Null,
        other => Value::String(other.as_str().to_owned()),
    };
    json!({
        "operation_id": op.id,
        "version": op.version,
        "resource_id": op.resource_id,
        "actor_id": op.actor_id,
        "intent_id": op.intent_id,
        "command_id": op.command_id,
        "binding_epoch": op.binding_epoch,
        "state": op.state.as_str(),
        "local_state": op.local_decision_ref.as_deref().unwrap_or(op.state.as_str()),
        "external_state": op.telegram_observation.as_str(),
        "telegram_observation": op.telegram_observation.as_str(),
        "last_confirmed_observation": last_confirmed,
        "scoped_reason": op.summary,
        "summary": op.summary,
        "correlation_id": correlation_id,
        "reason_code": reason_code,
        "observed_at": format_utc_rfc3339(op.observed_at_secs),
        "local_decision_ref": op.local_decision_ref,
        "dispatched": op.dispatched_at_secs.is_some(),
    })
}

fn entry_operation_to_projection_json(op: &EntryOperationRecord) -> Value {
    let reason_code = truncate_reason_code(op.reason_code.as_deref().unwrap_or("OK"));
    json!({
        "operation_id": op.id,
        "version": op.version,
        "state": op.state.as_str(),
        "command_id": op.command_id,
        "intent_id": op.intent_id,
        "binding_epoch": op.binding_epoch,
        "telegram_observation": op.telegram_observation.as_str(),
        "reason_code": reason_code,
        "observed_at": format_utc_rfc3339(op.observed_at_secs),
        "summary": op.summary,
        "local_decision_ref": op.local_decision_ref,
        "dispatched": op.dispatched_at_secs.is_some(),
        "actor_id": op.actor_id,
    })
}

pub(super) fn episode_to_json(ep: &EntryEpisodeRecord, onboarding: &OnboardingState) -> Value {
    // Draft saves renew the submission deadline without rewriting the frozen episode.
    let current = ep.submission_id.as_deref().and_then(|id| onboarding.submissions.get(id))
        .filter(|s| s.tenant_id == ep.tenant_id && s.community_id == ep.community_id
            && s.subject_id == ep.subject_id && s.entry_generation == ep.entry_generation);
    let resolved_sub_state = current.map(|s| s.state.as_str()).or(ep.submission_state.as_deref());
    let deadline = current.map(|s| s.expires_at_secs).or(ep.submission_ttl_expires_at_secs);
    json!({
        "episode_id": ep.episode_id,
        "subject_id": ep.subject_id,
        "community_id": ep.community_id,
        "resource_id": ep.resource_id,
        "entry_generation": ep.entry_generation,
        "frozen_policy_id": ep.frozen_policy_id,
        "frozen_policy_revision": ep.frozen_policy_revision,
        "frozen_entry_mode": ep.frozen_entry_mode.as_str(),
        "route_classification": ep.route_classification.as_str(),
        "local_decision": ep.local_decision.as_str(),
        "recovery_action": ep.recovery_action.map(|a| a.as_str()),
        "submission_id": ep.submission_id,
        "submission_state": resolved_sub_state,
        "reminder_window_end": format_utc_rfc3339(super::reminder::reminder_window(ep).1),
        "reminder_due_at": format_utc_rfc3339(super::reminder::reminder_window(ep).0),
        "submission_ttl_expires_at": deadline.map(format_utc_rfc3339),
        "created_at": format_utc_rfc3339(ep.created_at_secs),
        "updated_at": format_utc_rfc3339(ep.updated_at_secs),
    })
}

fn guard_query_to_json(q: &GuardQueryRecord) -> Value {
    json!({
        "query_id": q.query_id,
        "episode_id": q.episode_id,
        "subject_id": q.subject_id,
        "resource_id": q.resource_id,
        "state": q.state.as_str(),
        "entry_generation": q.entry_generation,
        "webapp_deadline_at": format_utc_rfc3339(q.webapp_deadline_secs),
        "query_expires_at": format_utc_rfc3339(q.query_expires_at_secs),
        "answered_at": q.answered_at_secs.map(format_utc_rfc3339),
        "answer_action": q.answer_action,
        "operation_id": q.operation_id,
    })
}

fn restriction_to_json(r: &ModerationRestrictionRecord) -> Value {
    json!({
        "id": r.id,
        "version": r.version,
        "tenant_id": r.tenant_id,
        "subject_id": r.subject_id,
        "resource_id": r.resource_id,
        "rule_version_id": r.rule_version_id,
        "cause": r.cause.as_str(),
        "reason_class": r.reason_class,
        "reason": r.reason,
        "dimensions": {
            "send_messages": r.dimensions.send_messages,
            "send_media": r.dimensions.send_media,
            "join": r.dimensions.join,
        },
        "expires_at": r.expires_at_secs.map(format_utc_rfc3339),
        "state": r.state.as_str(),
        "apply_operation_id": r.apply_operation_id,
        "lift_operation_id": r.lift_operation_id,
        "created_at": format_utc_rfc3339(r.created_at_secs),
        "updated_at": format_utc_rfc3339(r.updated_at_secs),
    })
}

fn reminder_to_json(rem: &OnboardingReminderRecord) -> Value {
    json!({
        "id": rem.id,
        "version": rem.version,
        "community_id": rem.community_id,
        "resource_id": rem.resource_id,
        "subject_id": rem.subject_id,
        "episode_id": rem.episode_id,
        "entry_generation": rem.entry_generation,
        "policy_revision": rem.policy_revision,
        "notice_kind": rem.notice_kind,
        "first_received_at": format_utc_rfc3339(rem.first_received_at_secs),
        "next_due_at": format_utc_rfc3339(rem.next_due_at_secs),
        "deadline": format_utc_rfc3339(rem.deadline_secs),
        "last_admitted_at": rem.last_admitted_at_secs.map(format_utc_rfc3339),
        "operation_id": rem.operation_id,
        "delivery_channel": rem.delivery_channel.as_str(),
        "dm_available": rem.dm_available,
        "state": rem.state.as_str(),
        "cancel_reason": rem.cancel_reason,
    })
}

fn suppression_gate_to_json(gate: Option<&ReminderSuppressionRecord>, now_secs: i64) -> Value {
    match gate {
        Some(g) => json!({
            "id": g.id,
            "notice_kind": g.notice_kind,
            "subject_id": g.subject_id,
            "last_accepted_at": format_utc_rfc3339(g.last_accepted_at_secs),
            "next_eligible_at": format_utc_rfc3339(g.next_eligible_at_secs),
            "preserved_on_unknown": g.preserved_on_unknown,
            "suppressed_now": now_secs < g.next_eligible_at_secs,
            "operation_id": g.operation_id,
        }),
        None => json!({
            "id": Value::Null,
            "notice_kind": Value::Null,
            "subject_id": Value::Null,
            "last_accepted_at": Value::Null,
            "next_eligible_at": Value::Null,
            "preserved_on_unknown": false,
            "suppressed_now": false,
            "operation_id": Value::Null,
        }),
    }
}

fn has_broad_operation_read(
    authority: &AuthorityState,
    mgmt: &ManagementOpsState,
    entry: &EntryControlState,
    ctx: &EntryContext<'_>,
    tenant_id: &str,
    resource_id: Option<&str>,
) -> bool {
    management_ops::subject_has_capability(
        authority,
        mgmt,
        ctx.subject_id,
        tenant_id,
        resource_id,
        "diagnostics.read",
        ctx.now_secs,
    ) || management_ops::subject_has_capability(
        authority,
        mgmt,
        ctx.subject_id,
        tenant_id,
        resource_id,
        "operation.read",
        ctx.now_secs,
    ) || entry.has_entry_capability(tenant_id, ctx.subject_id, EntryCapability::OperationRead)
}

fn resolve_linked_episode_observation(
    entry: &EntryControlState,
    op: &EntryOperationRecord,
) -> ObservationPresence {
    if let Some(ref ep_ref) = op.local_decision_ref {
        if let Some(ep) = entry.episodes.get(ep_ref) {
            if ep.tenant_id == op.tenant_id && ep.telegram_observation != ObservationPresence::Unknown
            {
                return ep.telegram_observation;
            }
        }
    }
    if let Some(ep) = entry.latest_episode_for_subject(&op.tenant_id, &op.resource_id, &op.actor_id)
    {
        if ep.telegram_observation != ObservationPresence::Unknown {
            return ep.telegram_observation;
        }
    }
    op.telegram_observation
}

// ============================================================================
// 1. Unified CR-10.operation.list.v1
// ============================================================================

/// Unified handler for `CR-10.operation.list.v1` merging `ManagementOpsState::operations`
/// and `EntryControlState::operations` newest-first with tenant/resource isolation.
pub fn handle_operation_list_unified(
    authority: &AuthorityState,
    mgmt: &ManagementOpsState,
    entry: &EntryControlState,
    ctx: &EntryContext<'_>,
    req_val: &Value,
) -> Result<EntryOutcome, EntryError> {
    ensure_not_bootstrap(ctx)?;
    if ctx.subject_id.is_empty() {
        return Err(EntryError::unauthenticated("SUBJECT_REQUIRED"));
    }

    let req: OperationListRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| EntryError::invalid_request("INVALID_OPERATION_LIST_REQUEST"))?;
    if !is_valid_opaque_id(&req.request_id) {
        return Err(EntryError::invalid_request_field(
            "INVALID_REQUEST_ID",
            "request_id",
            "FORMAT",
        ));
    }
    let (tenant_id, scope_res_id) = req.scope.require_tenant_scope()?;
    if let Some(ref rid) = req.input.resource_id {
        if !is_valid_opaque_id(rid) {
            return Err(EntryError::invalid_request_field(
                "INVALID_RESOURCE_ID",
                "input.resource_id",
                "FORMAT",
            ));
        }
    }
    let filter_res_id = req.input.resource_id.as_deref().or(scope_res_id.as_deref());

    let allowed = has_broad_operation_read(
        authority,
        mgmt,
        entry,
        ctx,
        &tenant_id,
        filter_res_id,
    ) || entry.has_entry_capability(&tenant_id, ctx.subject_id, EntryCapability::EntryRead);
    if !allowed {
        return Err(EntryError::forbidden("OPERATION_READ_FORBIDDEN"));
    }

    let limit = match req.input.page.as_ref().and_then(|p| p.limit) {
        Some(v) => {
            if v < 1 || v > MAX_OPERATION_LIST_LIMIT as u64 {
                return Err(EntryError::invalid_request_field(
                    "INVALID_PAGE_LIMIT",
                    "input.page.limit",
                    "RANGE",
                ));
            }
            v as usize
        }
        None => MAX_OPERATION_LIST_LIMIT,
    };

    let offset = match req.input.page.as_ref().and_then(|p| p.cursor.as_deref()) {
        Some(raw) => raw.parse::<usize>().map_err(|_| {
            EntryError::invalid_request_field("INVALID_PAGE_CURSOR", "input.page.cursor", "FORMAT")
        })?,
        None => 0usize,
    };

    let mut merged: Vec<(i64, String, Value)> = Vec::new();
    let mut seen_ids: BTreeSet<String> = BTreeSet::new();

    for op in entry.operations.values() {
        if op.tenant_id != tenant_id {
            continue;
        }
        if let Some(rid) = filter_res_id {
            if op.resource_id != rid {
                continue;
            }
        }
        seen_ids.insert(op.id.clone());
        merged.push((
            op.created_at_secs,
            op.id.clone(),
            entry_operation_to_list_json(op, ctx.correlation_id),
        ));
    }

    for op in mgmt.operations.values() {
        if op.tenant_id != tenant_id {
            continue;
        }
        if let Some(rid) = filter_res_id {
            if op.resource_id.as_deref() != Some(rid) {
                continue;
            }
        }
        if seen_ids.contains(&op.operation_id) {
            continue;
        }
        merged.push((
            op.created_at_secs,
            op.operation_id.clone(),
            mgmt_operation_to_json(op),
        ));
    }

    merged.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));

    let total = merged.len();
    let page_slice = if offset >= total {
        &[][..]
    } else {
        let end = offset.saturating_add(limit).min(total);
        &merged[offset..end]
    };

    let operation_ids: Vec<String> = page_slice.iter().map(|(_, id, _)| id.clone()).collect();
    let operations: Vec<Value> = page_slice.iter().map(|(_, _, val)| val.clone()).collect();
    let next_cursor: Option<String> = if offset.saturating_add(limit) < total {
        Some(offset.saturating_add(limit).to_string())
    } else {
        None
    };

    let result = json!({
        "operation_ids": operation_ids,
        "operations": operations,
        "next_cursor": next_cursor,
    });

    Ok(EntryOutcome::read_only(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

// ============================================================================
// 2. Unified CR-10.operation.read.v1
// ============================================================================

/// Unified handler for `CR-10.operation.read.v1`: returns exact Frozen D2 schema
/// `{ operation_id, state, reason_code, observed_at }` for `EntryControlState::operations`,
/// falling back cleanly to DEV-26 `management_ops::handle_operation_read` for
/// `ManagementOpsState::operations`.
pub fn handle_operation_read_unified(
    authority: &AuthorityState,
    mgmt: &ManagementOpsState,
    entry: &EntryControlState,
    ctx: &EntryContext<'_>,
    req_val: &Value,
) -> Result<EntryOutcome, EntryError> {
    ensure_not_bootstrap(ctx)?;
    if ctx.subject_id.is_empty() {
        return Err(EntryError::unauthenticated("SUBJECT_REQUIRED"));
    }

    let req: OperationReadRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| EntryError::invalid_request("INVALID_OPERATION_READ_REQUEST"))?;
    if !is_valid_opaque_id(&req.request_id) || !is_valid_opaque_id(&req.input.operation_id) {
        return Err(EntryError::invalid_request("INVALID_OPERATION_READ_FIELDS"));
    }
    let (tenant_id, scope_res_id) = req.scope.require_tenant_scope()?;

    if let Some(op) = entry.operations.get(&req.input.operation_id) {
        if op.tenant_id != tenant_id {
            return Err(EntryError::not_found("OPERATION_TENANT_MISMATCH"));
        }
        if let Some(ref rid) = scope_res_id {
            if op.resource_id != *rid {
                return Err(EntryError::not_found("OPERATION_RESOURCE_MISMATCH"));
            }
        }

        let broad_allowed = has_broad_operation_read(
            authority,
            mgmt,
            entry,
            ctx,
            &tenant_id,
            scope_res_id.as_deref(),
        );
        let self_allowed =
            entry.has_entry_capability(&tenant_id, ctx.subject_id, EntryCapability::OperationSelf)
                && op.actor_id == ctx.subject_id;
        if !broad_allowed && !self_allowed {
            return Err(EntryError::forbidden("OPERATION_READ_FORBIDDEN"));
        }

        // CR-08 plans are local records, not committed LiveExecutor work.
        // Project the gap for existing plans too, without rewriting the ledger.
        let reason = op.reason_code.as_deref().unwrap_or("OK");
        let reason_code = if op.state == EntryOperationState::Queued && op.dispatched_at_secs.is_none() {
            match (op.command_id.as_str(), reason) {
                ("restrictChatMember", "RESTRICTION_APPLY_PLANNED") => "RESTRICTION_APPLY_NO_EXECUTOR".to_owned(),
                ("restrictChatMember.lift", "RESTRICTION_LIFT_PLANNED") => "RESTRICTION_LIFT_NO_EXECUTOR".to_owned(),
                _ => truncate_reason_code(reason),
            }
        } else {
            truncate_reason_code(reason)
        };
        let result = json!({
            "operation_id": op.id,
            "state": op.state.as_str(),
            "reason_code": reason_code,
            "observed_at": format_utc_rfc3339(op.observed_at_secs),
        });
        return Ok(EntryOutcome::read_only(wrap_ok(
            &req.request_id,
            result,
            ctx.correlation_id,
        )));
    }

    let actor = ctx.as_actor_context();
    let out = management_ops::handle_operation_read(authority, mgmt, &actor, req_val)
        .map_err(map_management_error)?;
    Ok(EntryOutcome {
        envelope: out.envelope,
        mutated: out.mutated,
    })
}

// ============================================================================
// 3. Synthetic Testing Adapter: OPERATION_OUTCOME_REPORT
// ============================================================================

/// Handles `POST /v2/testing/entry-event` (`kind: "OPERATION_OUTCOME_REPORT"`).
/// Updates `EntryOperationRecord`, syncs linked `EntryEpisodeRecord.telegram_observation`
/// when provided, and preserves uncertainty & reminder suppression gates on `UNKNOWN`
/// with zero automatic retry.
pub fn handle_testing_operation_outcome_report(
    entry: &mut EntryControlState,
    payload: &Value,
    now_secs: i64,
) -> Result<Value, EntryError> {
    let operation_id = payload
        .get("operation_id")
        .and_then(Value::as_str)
        .filter(|id| is_valid_opaque_id(id))
        .ok_or_else(|| {
            EntryError::invalid_request_field("OPERATION_ID_REQUIRED", "operation_id", "REQUIRED")
        })?;

    let state_raw = payload
        .get("operation_state")
        .and_then(Value::as_str)
        .ok_or_else(|| {
            EntryError::invalid_request_field(
                "OPERATION_STATE_REQUIRED",
                "operation_state",
                "REQUIRED",
            )
        })?;
    let next_state = parse_report_operation_state(state_raw)?;

    let obs_opt = match payload.get("telegram_observation") {
        Some(Value::String(s)) => Some(parse_observation_presence(s, "telegram_observation")?),
        Some(Value::Null) | None => None,
        Some(_) => {
            return Err(EntryError::invalid_request_field(
                "INVALID_TELEGRAM_OBSERVATION",
                "telegram_observation",
                "TYPE",
            ));
        }
    };

    let reason_opt = match payload.get("reason_code") {
        Some(Value::String(s)) => Some(truncate_reason_code(s)),
        Some(Value::Null) | None => None,
        Some(_) => {
            return Err(EntryError::invalid_request_field(
                "INVALID_REASON_CODE",
                "reason_code",
                "TYPE",
            ));
        }
    };

    let effective_now = payload
        .get("now_secs")
        .and_then(Value::as_i64)
        .unwrap_or(now_secs);

    let (op_tenant, linked_ep_ref, new_version, final_obs, final_reason) = {
        let Some(op) = entry.operations.get_mut(operation_id) else {
            return Err(EntryError::not_found("OPERATION_NOT_FOUND"));
        };
        op.state = next_state;
        op.observed_at_secs = effective_now;
        op.updated_at_secs = effective_now;
        op.version = op.version.saturating_add(1);
        if op.dispatched_at_secs.is_none() {
            op.dispatched_at_secs = Some(effective_now);
        }
        if let Some(obs) = obs_opt {
            op.telegram_observation = obs;
        }
        if let Some(rc) = reason_opt {
            op.reason_code = Some(rc);
        } else if next_state == EntryOperationState::Unknown && op.reason_code.is_none() {
            op.reason_code = Some("DELIVERY_OUTCOME_UNKNOWN".to_owned());
        } else if next_state == EntryOperationState::Confirmed && op.reason_code.is_none() {
            op.reason_code = Some("OUTCOME_CONFIRMED".to_owned());
        } else if next_state == EntryOperationState::Failed && op.reason_code.is_none() {
            op.reason_code = Some("OUTCOME_FAILED".to_owned());
        } else if next_state == EntryOperationState::Expired && op.reason_code.is_none() {
            op.reason_code = Some("OUTCOME_EXPIRED".to_owned());
        }

        (
            op.tenant_id.clone(),
            op.local_decision_ref.clone(),
            op.version,
            op.telegram_observation,
            truncate_reason_code(op.reason_code.as_deref().unwrap_or("OK")),
        )
    };

    // Sync linked EntryEpisodeRecord.telegram_observation when explicitly observed.
    if let Some(obs) = obs_opt {
        if let Some(ref ep_id) = linked_ep_ref {
            if let Some(ep) = entry.episodes.get_mut(ep_id) {
                if ep.tenant_id == op_tenant {
                    ep.telegram_observation = obs;
                    ep.updated_at_secs = effective_now;
                }
            }
        }
    }

    // Preserve reminder suppression gate on UNKNOWN (zero rollback, zero auto-retry).
    if next_state == EntryOperationState::Unknown {
        for sup in entry.suppressions.values_mut() {
            if sup.tenant_id == op_tenant && sup.operation_id == operation_id {
                sup.preserved_on_unknown = true;
                sup.updated_at_secs = effective_now;
            }
        }
    }

    Ok(json!({
        "operation_id": operation_id,
        "state": next_state.as_str(),
        "version": new_version,
        "telegram_observation": final_obs.as_str(),
        "reason_code": final_reason,
        "observed_at": format_utc_rfc3339(effective_now),
        "auto_retry_scheduled": false,
    }))
}

// ============================================================================
// 4. CR-10.operation.reconcile.v1
// ============================================================================

/// Handles `CR-10.operation.reconcile.v1`: reconciles `UNKNOWN`/`RUNNING` against
/// verified `TelegramMembershipObservation` without blind auto-retry.
pub fn handle_operation_reconcile(
    authority: &AuthorityState,
    entry: &mut EntryControlState,
    ctx: &EntryContext<'_>,
    req_val: &Value,
) -> Result<EntryOutcome, EntryError> {
    let _ = authority;
    ensure_not_bootstrap(ctx)?;
    if ctx.subject_id.is_empty() {
        return Err(EntryError::unauthenticated("SUBJECT_REQUIRED"));
    }

    let req: OperationReconcileRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| EntryError::invalid_request("INVALID_OPERATION_RECONCILE_REQUEST"))?;
    if !is_valid_opaque_id(&req.request_id)
        || !is_valid_opaque_id(&req.idempotency_key)
        || !is_valid_opaque_id(&req.input.operation_id)
    {
        return Err(EntryError::invalid_request(
            "INVALID_OPERATION_RECONCILE_FIELDS",
        ));
    }
    if req.expected_version < 1 {
        return Err(EntryError::invalid_request_field(
            "EXPECTED_VERSION_INVALID",
            "expected_version",
            "RANGE",
        ));
    }

    let (tenant_id, scope_res_id) = req.scope.require_tenant_scope()?;
    if !entry.has_entry_capability(&tenant_id, ctx.subject_id, EntryCapability::OperationManage) {
        return Err(EntryError::forbidden("OPERATION_MANAGE_FORBIDDEN"));
    }

    let explicit_obs = match req.input.telegram_observation.as_deref() {
        Some(raw) => Some(parse_observation_presence(
            raw,
            "input.telegram_observation",
        )?),
        None => None,
    };

    let payload_sha = sha256_payload_hex("CR-10.operation.reconcile.v1", req_val);
    if let Some(cached) = check_idempotency(
        entry,
        "CR-10.operation.reconcile.v1",
        ctx.subject_id,
        &req.idempotency_key,
        &payload_sha,
    )? {
        return Ok(EntryOutcome::read_only(wrap_ok(
            &req.request_id,
            cached,
            ctx.correlation_id,
        )));
    }

    let (effective_obs, op_resource_id, linked_ep_ref) = {
        let Some(op) = entry.operations.get(&req.input.operation_id) else {
            return Err(EntryError::not_found("OPERATION_NOT_FOUND"));
        };
        if op.tenant_id != tenant_id {
            return Err(EntryError::not_found("OPERATION_TENANT_MISMATCH"));
        }
        if let Some(ref rid) = scope_res_id {
            if op.resource_id != *rid {
                return Err(EntryError::not_found("OPERATION_RESOURCE_MISMATCH"));
            }
        }
        if op.version != req.expected_version {
            return Err(EntryError::version_conflict("OPERATION_VERSION_CONFLICT"));
        }
        if !matches!(
            op.state,
            EntryOperationState::Unknown | EntryOperationState::Running
        ) {
            return Err(EntryError::invalid_state("OPERATION_NOT_RECONCILABLE"));
        }

        // Membership presence cannot attest to a member's effective permissions (TG-M04).
        if matches!(op.command_id.as_str(), "restrictChatMember" | "restrictChatMember.lift") {
            return Err(EntryError::invalid_state("RESTRICTION_PERMISSION_READBACK_REQUIRED"));
        }
        let obs = match explicit_obs {
            Some(o) => o,
            None => resolve_linked_episode_observation(entry, op),
        };
        (obs, op.resource_id.clone(), op.local_decision_ref.clone())
    };

    let (next_state, reason_code) = match effective_obs {
        ObservationPresence::Present => (EntryOperationState::Confirmed, "RECONCILED_PRESENT"),
        ObservationPresence::Absent => (EntryOperationState::Failed, "RECONCILED_ABSENT"),
        ObservationPresence::Unknown => {
            (EntryOperationState::Unknown, "RECONCILED_STILL_UNKNOWN")
        }
    };

    let new_version = {
        let op = entry
            .operations
            .get_mut(&req.input.operation_id)
            .ok_or_else(|| EntryError::not_found("OPERATION_NOT_FOUND"))?;
        op.state = next_state;
        op.telegram_observation = effective_obs;
        op.reason_code = Some(reason_code.to_owned());
        op.observed_at_secs = ctx.now_secs;
        op.updated_at_secs = ctx.now_secs;
        op.version = op.version.saturating_add(1);
        op.version
    };

    if explicit_obs.is_some() {
        if let Some(ref ep_id) = linked_ep_ref {
            if let Some(ep) = entry.episodes.get_mut(ep_id) {
                if ep.tenant_id == tenant_id {
                    ep.telegram_observation = effective_obs;
                    ep.updated_at_secs = ctx.now_secs;
                }
            }
        }
    }

    let result = json!({
        "operation_id": &req.input.operation_id,
        "state": next_state.as_str(),
        "reason_code": reason_code,
        "observed_at": format_utc_rfc3339(ctx.now_secs),
    });

    store_idempotency(
        entry,
        "CR-10.operation.reconcile.v1",
        ctx.subject_id,
        &req.idempotency_key,
        payload_sha,
        result.clone(),
        ctx.now_secs,
    );
    record_commit_receipt(
        entry,
        "CR-10.operation.reconcile.v1",
        ctx,
        &tenant_id,
        &req.input.operation_id,
        new_version,
    );
    push_audit_event(
        entry,
        ctx,
        "CR-10.operation.reconcile.v1",
        &tenant_id,
        &req.input.operation_id,
        next_state.as_str(),
    );
    push_event(
        entry,
        "dev29.operation.reconciled.v1",
        &tenant_id,
        &op_resource_id,
        &req.input.operation_id,
        ctx,
        json!({
            "operation_id": &req.input.operation_id,
            "state": next_state.as_str(),
            "telegram_observation": effective_obs.as_str(),
            "reason_code": reason_code,
            "version": new_version,
        }),
    );

    Ok(EntryOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

// ============================================================================
// 5. CR-10.operation.cancel.v1
// ============================================================================

/// Handles `CR-10.operation.cancel.v1`: cancels proven-unsent `QUEUED` operations
/// (`-> CANCELLED`) and linked scheduled reminders; refuses fake cancel on dispatched
/// `RUNNING`/`UNKNOWN` operations (`-> UNKNOWN`, `DISPATCHED_CANNOT_PROVE_UNSENT`).
pub fn handle_operation_cancel(
    authority: &AuthorityState,
    entry: &mut EntryControlState,
    ctx: &EntryContext<'_>,
    req_val: &Value,
) -> Result<EntryOutcome, EntryError> {
    let _ = authority;
    ensure_not_bootstrap(ctx)?;
    if ctx.subject_id.is_empty() {
        return Err(EntryError::unauthenticated("SUBJECT_REQUIRED"));
    }

    let req: OperationCancelRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| EntryError::invalid_request("INVALID_OPERATION_CANCEL_REQUEST"))?;
    if !is_valid_opaque_id(&req.request_id)
        || !is_valid_opaque_id(&req.idempotency_key)
        || !is_valid_opaque_id(&req.input.operation_id)
    {
        return Err(EntryError::invalid_request(
            "INVALID_OPERATION_CANCEL_FIELDS",
        ));
    }
    if req.expected_version < 1 {
        return Err(EntryError::invalid_request_field(
            "EXPECTED_VERSION_INVALID",
            "expected_version",
            "RANGE",
        ));
    }

    let (tenant_id, scope_res_id) = req.scope.require_tenant_scope()?;
    if !entry.has_entry_capability(&tenant_id, ctx.subject_id, EntryCapability::OperationManage) {
        return Err(EntryError::forbidden("OPERATION_MANAGE_FORBIDDEN"));
    }

    let payload_sha = sha256_payload_hex("CR-10.operation.cancel.v1", req_val);
    if let Some(cached) = check_idempotency(
        entry,
        "CR-10.operation.cancel.v1",
        ctx.subject_id,
        &req.idempotency_key,
        &payload_sha,
    )? {
        return Ok(EntryOutcome::read_only(wrap_ok(
            &req.request_id,
            cached,
            ctx.correlation_id,
        )));
    }

    let (next_state, reason_code, new_version, op_resource_id, op_command_id, op_intent_id) = {
        let Some(op) = entry.operations.get_mut(&req.input.operation_id) else {
            return Err(EntryError::not_found("OPERATION_NOT_FOUND"));
        };
        if op.tenant_id != tenant_id {
            return Err(EntryError::not_found("OPERATION_TENANT_MISMATCH"));
        }
        if let Some(ref rid) = scope_res_id {
            if op.resource_id != *rid {
                return Err(EntryError::not_found("OPERATION_RESOURCE_MISMATCH"));
            }
        }
        if op.version != req.expected_version {
            return Err(EntryError::version_conflict("OPERATION_VERSION_CONFLICT"));
        }

        let (state_after, rc) = match op.state {
            EntryOperationState::Queued if op.dispatched_at_secs.is_none() => {
                (EntryOperationState::Cancelled, "CANCELLED_UNSENT")
            }
            EntryOperationState::Queued
            | EntryOperationState::Running
            | EntryOperationState::Unknown => {
                (EntryOperationState::Unknown, "DISPATCHED_CANNOT_PROVE_UNSENT")
            }
            EntryOperationState::Confirmed
            | EntryOperationState::Failed
            | EntryOperationState::Expired
            | EntryOperationState::Cancelled
            | EntryOperationState::Superseded => {
                return Err(EntryError::invalid_state("OPERATION_TERMINAL_CANNOT_CANCEL"));
            }
        };

        op.state = state_after;
        op.reason_code = Some(rc.to_owned());
        op.observed_at_secs = ctx.now_secs;
        op.updated_at_secs = ctx.now_secs;
        op.version = op.version.saturating_add(1).max(2);

        (
            state_after,
            rc,
            op.version,
            op.resource_id.clone(),
            op.command_id.clone(),
            op.intent_id.clone(),
        )
    };

    // If proven-unsent reminder operation was cancelled, cancel matching SCHEDULED reminder too.
    if next_state == EntryOperationState::Cancelled {
        let is_reminder_cmd = op_command_id.to_ascii_lowercase().contains("reminder");
        for rem in entry.reminders.values_mut() {
            if rem.tenant_id != tenant_id || rem.state != ReminderState::Scheduled {
                continue;
            }
            let linked_by_op = rem.operation_id.as_deref() == Some(req.input.operation_id.as_str());
            let linked_by_intent = is_reminder_cmd && rem.id == op_intent_id;
            if linked_by_op || linked_by_intent {
                rem.state = ReminderState::Cancelled;
                rem.version = rem.version.saturating_add(1);
                rem.updated_at_secs = ctx.now_secs;
                rem.cancel_reason = Some("OPERATION_CANCELLED".to_owned());
            }
        }
    }

    let result = json!({
        "operation_id": &req.input.operation_id,
        "state": next_state.as_str(),
        "reason_code": reason_code,
        "observed_at": format_utc_rfc3339(ctx.now_secs),
        "version": new_version,
    });

    store_idempotency(
        entry,
        "CR-10.operation.cancel.v1",
        ctx.subject_id,
        &req.idempotency_key,
        payload_sha,
        result.clone(),
        ctx.now_secs,
    );
    record_commit_receipt(
        entry,
        "CR-10.operation.cancel.v1",
        ctx,
        &tenant_id,
        &req.input.operation_id,
        new_version,
    );
    push_audit_event(
        entry,
        ctx,
        "CR-10.operation.cancel.v1",
        &tenant_id,
        &req.input.operation_id,
        next_state.as_str(),
    );
    push_event(
        entry,
        "dev29.operation.cancelled.v1",
        &tenant_id,
        &op_resource_id,
        &req.input.operation_id,
        ctx,
        json!({
            "operation_id": &req.input.operation_id,
            "state": next_state.as_str(),
            "reason_code": reason_code,
            "version": new_version,
        }),
    );

    Ok(EntryOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

// ============================================================================
// 6. CR-04.entry.projection.v1 (Read-Only Unified Snapshot)
// ============================================================================

/// Handles `CR-04.entry.projection.v1`: returns a complete read-only snapshot
/// explicitly separating `policy`, `resource`, `local_decision`, `guard_query`,
/// `telegram_observation`, `restrictions`, `reminders`, `operations`,
/// `permitted_actions`, and `metadata`.
pub fn handle_entry_projection(
    authority: &AuthorityState,
    mgmt: &ManagementOpsState,
    onboarding: &OnboardingState,
    entry: &EntryControlState,
    ctx: &EntryContext<'_>,
    req_val: &Value,
) -> Result<EntryOutcome, EntryError> {
    projection(authority, mgmt, onboarding, entry, ctx, req_val, None)
}

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) fn personal_projection(
    read: crate::core_ops::ft_projects::entry::OwnerRead<'_>,
) -> Result<EntryOutcome, EntryError> {
    let (state, ctx, request, meta) = read.into_parts();
    let mut out = projection(&state.authority, &state.management_ops, &state.onboarding,
        &state.entry, ctx, request, Some(&meta))?;
    out.envelope["result"]["entry_settings"] = super::policy::personal::settings(state, ctx, &meta);
    Ok(out)
}

fn projection(
    authority: &AuthorityState,
    mgmt: &ManagementOpsState,
    onboarding: &OnboardingState,
    entry: &EntryControlState,
    ctx: &EntryContext<'_>,
    req_val: &Value,
    owner_meta: Option<&super::model::ResourceEntryMeta>,
) -> Result<EntryOutcome, EntryError> {
    ensure_not_bootstrap(ctx)?;
    if ctx.subject_id.is_empty() {
        return Err(EntryError::unauthenticated("SUBJECT_REQUIRED"));
    }

    let req: EntryProjectionRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| EntryError::invalid_request("INVALID_ENTRY_PROJECTION_REQUEST"))?;
    if !is_valid_opaque_id(&req.request_id) {
        return Err(EntryError::invalid_request_field(
            "INVALID_REQUEST_ID",
            "request_id",
            "FORMAT",
        ));
    }

    let (tenant_id, scope_res_id) = req.scope.require_tenant_scope()?;
    let resource_id = req
        .input
        .resource_id
        .as_deref()
        .or(scope_res_id.as_deref())
        .ok_or_else(|| {
            EntryError::invalid_request_field(
                "RESOURCE_ID_REQUIRED",
                "input.resource_id",
                "REQUIRED",
            )
        })?;
    if !is_valid_opaque_id(resource_id) {
        return Err(EntryError::invalid_request_field(
            "INVALID_RESOURCE_ID",
            "input.resource_id",
            "FORMAT",
        ));
    }

    if let Some(ref sid) = req.input.subject_id {
        if !is_valid_opaque_id(sid) {
            return Err(EntryError::invalid_request_field(
                "INVALID_SUBJECT_ID",
                "input.subject_id",
                "FORMAT",
            ));
        }
    }
    if let Some(ref eid) = req.input.episode_id {
        if !is_valid_opaque_id(eid) {
            return Err(EntryError::invalid_request_field(
                "INVALID_EPISODE_ID",
                "input.episode_id",
                "FORMAT",
            ));
        }
    }

    let Some(res_meta) = owner_meta.or_else(|| entry.resource_meta.get(resource_id)) else {
        return Err(EntryError::not_found("RESOURCE_NOT_FOUND"));
    };
    if res_meta.tenant_id != tenant_id {
        return Err(EntryError::not_found("RESOURCE_TENANT_MISMATCH"));
    }

    if let Some(meta) = owner_meta {
        if meta.resource_id != resource_id || req.input.view.as_deref() != Some("ADMIN") {
            return Err(EntryError::forbidden("ENTRY_ADMIN_VIEW_FORBIDDEN"));
        }
    }

    let has_entry_read = entry.has_entry_capability(&tenant_id, ctx.subject_id, EntryCapability::EntryRead);
    let has_entry_manage = entry.has_entry_capability(&tenant_id, ctx.subject_id, EntryCapability::EntryManage);
    let has_mod_restrict = entry.has_entry_capability(&tenant_id, ctx.subject_id, EntryCapability::ModerationRestrict);
    let has_op_read = has_broad_operation_read(
        authority,
        mgmt,
        entry,
        ctx,
        &tenant_id,
        Some(resource_id),
    );
    let has_op_self = entry.has_entry_capability(&tenant_id, ctx.subject_id, EntryCapability::OperationSelf);
    let has_op_manage = entry.has_entry_capability(&tenant_id, ctx.subject_id, EntryCapability::OperationManage);

    let has_admin_cap = owner_meta.is_some() || has_entry_manage || has_mod_restrict || has_op_read || has_op_manage;
    let has_any_read = has_entry_read || has_op_self || has_admin_cap;
    if !has_any_read {
        return Err(EntryError::forbidden("ENTRY_PROJECTION_FORBIDDEN"));
    }

    let view = match req.input.view.as_deref() {
        Some("ADMIN") => {
            if !has_admin_cap {
                return Err(EntryError::forbidden("ENTRY_ADMIN_VIEW_FORBIDDEN"));
            }
            "ADMIN"
        }
        Some("SELF") => "SELF",
        Some(_) => {
            return Err(EntryError::invalid_request_field(
                "INVALID_PROJECTION_VIEW",
                "input.view",
                "FORMAT",
            ));
        }
        None => {
            if has_admin_cap {
                "ADMIN"
            } else {
                "SELF"
            }
        }
    };

    let subject_filter: Option<&str> = if view == "SELF" {
        if let Some(ref requested_sub) = req.input.subject_id {
            if requested_sub != ctx.subject_id {
                return Err(EntryError::forbidden("SELF_VIEW_SUBJECT_MISMATCH"));
            }
        }
        Some(ctx.subject_id)
    } else {
        req.input.subject_id.as_deref()
    };

    // 1. Policy projection
    let policy_json = match entry.policies.get(resource_id) {
        Some(pol) if pol.tenant_id == tenant_id => json!({
            "policy_id": &pol.id,
            "id": &pol.id,
            "version": pol.version,
            "mode": pol.mode.as_str(),
            "rules_version": pol.rules_version,
            "policy_revision": pol.policy_revision,
            "initial_space_ids": &pol.initial_space_ids,
            "state": pol.state.as_str(),
            "community_id": &pol.community_id,
            "updated_at": format_utc_rfc3339(pol.updated_at_secs),
        }),
        _ => Value::Null,
    };

    // 2. ResourceEntryMeta projection
    let resource_json = json!({
        "resource_id": res_meta.resource_id,
        "tenant_id": res_meta.tenant_id,
        "community_id": res_meta.community_id,
        "resource_kind": res_meta.resource_kind.as_str(),
        "linked_discussion_resource_id": res_meta.linked_discussion_resource_id,
        "can_invite_users": res_meta.can_invite_users,
        "can_restrict_members": res_meta.can_restrict_members,
        "bot_is_admin": res_meta.bot_is_admin,
        "guard_capable": res_meta.guard_capable.as_str(),
        "guard_assigned": res_meta.guard_assigned.as_str(),
        "guard_bot_id": res_meta.guard_bot_id,
        "guard_last_verified_at": res_meta.guard_last_verified_at.map(format_utc_rfc3339),
        "degraded": res_meta.degraded,
        "degraded_reason": res_meta.degraded_reason,
    });

    // 3. Local Decision & Recent Episodes
    let mut matching_episodes: Vec<&EntryEpisodeRecord> = entry
        .episodes
        .values()
        .filter(|ep| {
            ep.tenant_id == tenant_id
                && ep.resource_id == resource_id
                && subject_filter.is_none_or(|sid| ep.subject_id == sid)
        })
        .collect();
    matching_episodes.sort_by(|a, b| {
        b.updated_at_secs
            .cmp(&a.updated_at_secs)
            .then_with(|| b.entry_generation.cmp(&a.entry_generation))
            .then_with(|| b.episode_id.cmp(&a.episode_id))
    });

    let selected_episode: Option<&EntryEpisodeRecord> = if let Some(ref eid) = req.input.episode_id
    {
        let Some(ep) = entry.episodes.get(eid) else {
            return Err(EntryError::not_found("EPISODE_NOT_FOUND"));
        };
        if ep.tenant_id != tenant_id || ep.resource_id != resource_id {
            return Err(EntryError::not_found("EPISODE_SCOPE_MISMATCH"));
        }
        if view == "SELF" && ep.subject_id != ctx.subject_id {
            return Err(EntryError::forbidden("EPISODE_OWNERSHIP_MISMATCH"));
        }
        Some(ep)
    } else {
        matching_episodes.first().copied()
    };

    let recent_episodes_json: Vec<Value> = matching_episodes
        .iter()
        .take(MAX_PROJECTION_EPISODES)
        .map(|ep| episode_to_json(ep, onboarding))
        .collect();

    let local_decision_json = match selected_episode {
        Some(ep) => {
            let mut obj = episode_to_json(ep, onboarding);
            if let Some(map) = obj.as_object_mut() {
                map.insert(
                    "recent_episodes".to_owned(),
                    Value::Array(recent_episodes_json.clone()),
                );
            }
            obj
        }
        None => Value::Null,
    };

    // 4. Guard Query projection
    let selected_guard_query: Option<&GuardQueryRecord> = match selected_episode {
        Some(ep) => entry.active_guard_query_for_episode(&ep.episode_id)
            .filter(|q| owner_meta.is_none() || (q.tenant_id == tenant_id && q.resource_id == resource_id
                && q.community_id == ep.community_id && q.subject_id == ep.subject_id)),
        None => entry
            .guard_queries
            .values()
            .filter(|q| {
                q.tenant_id == tenant_id
                    && q.resource_id == resource_id
                    && subject_filter.is_none_or(|sid| q.subject_id == sid)
            })
            .max_by_key(|q| (q.created_at_secs, q.query_id.as_str())),
    };
    let guard_query_json = match selected_guard_query {
        Some(q) => guard_query_to_json(q),
        None => Value::Null,
    };

    // 5. Telegram Observation (strictly separated from local_decision & operations)
    let telegram_observation_json = match selected_episode {
        Some(ep) => json!({
            "member_presence": ep.telegram_observation.as_str(),
            "channel_read_observed": ep.channel_read_observed,
            "discussion_member_observed": ep.discussion_member_observed.as_str(),
            "observed_at": format_utc_rfc3339(ep.updated_at_secs),
        }),
        None => json!({
            "member_presence": ObservationPresence::Unknown.as_str(),
            "channel_read_observed": false,
            "discussion_member_observed": ObservationPresence::Unknown.as_str(),
            "observed_at": Value::Null,
        }),
    };

    // 6. Restrictions (SELF filtered by ctx.subject_id; ADMIN scoped to resource + optional subject)
    let mut matching_restrictions: Vec<&ModerationRestrictionRecord> = entry
        .restrictions
        .values()
        .filter(|r| {
            r.tenant_id == tenant_id
                && r.resource_id == resource_id
                && subject_filter.is_none_or(|sid| r.subject_id == sid)
        })
        .collect();
    matching_restrictions.sort_by(|a, b| {
        b.updated_at_secs
            .cmp(&a.updated_at_secs)
            .then_with(|| b.id.cmp(&a.id))
    });
    let restrictions_json: Vec<Value> = matching_restrictions
        .iter()
        .map(|r| restriction_to_json(r))
        .collect();

    // 7. Reminders & Suppression Gate
    let mut matching_reminders: Vec<&OnboardingReminderRecord> = entry
        .reminders
        .values()
        .filter(|rem| {
            rem.tenant_id == tenant_id
                && rem.resource_id == resource_id
                && res_meta.community_id.as_ref().is_none_or(|cid| &rem.community_id == cid)
                && subject_filter.is_none_or(|sid| rem.subject_id == sid)
        })
        .collect();
    matching_reminders.sort_by(|a, b| {
        b.updated_at_secs
            .cmp(&a.updated_at_secs)
            .then_with(|| b.id.cmp(&a.id))
    });
    let reminders_items: Vec<Value> = matching_reminders
        .iter()
        .map(|rem| reminder_to_json(rem))
        .collect();

    let comm_id_opt = res_meta
        .community_id
        .as_deref()
        .or_else(|| entry.policies.get(resource_id).map(|p| p.community_id.as_str()));
    let gate_subject = subject_filter.or_else(|| selected_episode.map(|ep| ep.subject_id.as_str()));
    let matching_gate: Option<&ReminderSuppressionRecord> = entry
        .suppressions
        .values()
        .filter(|sup| {
            sup.tenant_id == tenant_id
                && comm_id_opt.is_none_or(|cid| sup.community_id == cid)
                && gate_subject.is_none_or(|sid| sup.subject_id == sid)
        })
        .max_by_key(|sup| (sup.last_accepted_at_secs, sup.id.as_str()));
    let suppression_gate_json = suppression_gate_to_json(matching_gate, ctx.now_secs);

    // 8. Operations (strictly separated from local_decision & telegram_observation)
    let caller_episode_ids: BTreeSet<&str> = matching_episodes
        .iter()
        .map(|ep| ep.episode_id.as_str())
        .collect();
    let mut matching_ops: Vec<&EntryOperationRecord> = entry
        .operations
        .values()
        .filter(|op| {
            if op.tenant_id != tenant_id || op.resource_id != resource_id {
                return false;
            }
            if view == "SELF" {
                let is_actor = op.actor_id == ctx.subject_id;
                let linked_to_self_ep = op
                    .local_decision_ref
                    .as_deref()
                    .is_some_and(|ref_id| caller_episode_ids.contains(ref_id));
                is_actor || linked_to_self_ep
            } else {
                true
            }
        })
        .collect();
    matching_ops.sort_by(|a, b| {
        b.created_at_secs
            .cmp(&a.created_at_secs)
            .then_with(|| b.id.cmp(&a.id))
    });
    let operations_json: Vec<Value> = matching_ops
        .iter()
        .map(|op| entry_operation_to_projection_json(op))
        .collect();

    // 9. Role-free permitted_actions for UI capability gating
    let mut permitted_actions: Vec<&'static str> = Vec::new();
    if has_entry_read {
        permitted_actions.push(EntryCapability::EntryRead.as_str());
    }
    if has_entry_manage {
        permitted_actions.push(EntryCapability::EntryManage.as_str());
    }
    if has_mod_restrict {
        permitted_actions.push(EntryCapability::ModerationRestrict.as_str());
    }
    if has_op_read {
        permitted_actions.push(EntryCapability::OperationRead.as_str());
    }
    if has_op_self {
        permitted_actions.push(EntryCapability::OperationSelf.as_str());
    }
    if has_op_manage {
        permitted_actions.push(EntryCapability::OperationManage.as_str());
    }

    // The scoped FT read never advertises mutation capabilities.
    if owner_meta.is_some() {
        permitted_actions.clear();
    }
    let result = json!({
        "view": view,
        "policy": policy_json,
        "resource": resource_json,
        "local_decision": local_decision_json,
        "recent_episodes": recent_episodes_json,
        "guard_query": guard_query_json,
        "telegram_observation": telegram_observation_json,
        "restrictions": restrictions_json,
        "reminders": {
            "items": &reminders_items,
            "active_reminders": reminders_items.iter().filter(|item| item["state"] == "SCHEDULED").collect::<Vec<_>>(),
            "suppression_gate": suppression_gate_json,
        },
        "operations": operations_json,
        "permitted_actions": permitted_actions,
        "metadata": {
            "TELEGRAM_LIVE_GUI_NOT_RUN": true,
            "external_effects_enabled": false,
            "tenant_id": tenant_id,
            "resource_id": resource_id,
            "community_id": comm_id_opt,
            "as_of": format_utc_rfc3339(ctx.now_secs),
        },
    });

    Ok(EntryOutcome::read_only(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core_ops::entry::model::{
        DEV29_SEED_TS_SECS, EntryLocalDecision, EntryMode, GuardQueryState, RESOURCE_ALPHA_PRIMARY,
        RESOURCE_BETA_PRIMARY, RecoveryAction, ReminderDeliveryChannel, RestrictionCause,
        RestrictionDimensions, RestrictionState, RouteClassification, seed_dev29_fixtures,
    };

    const NOW: i64 = DEV29_SEED_TS_SECS + 1_000;
    const OWNER_ID: &str = "subj-dev25-owner";
    const ADMIN_ID: &str = "subj-dev25-admin";
    const APPLICANT_ID: &str = "subj-dev25-applicant";
    const FOREIGN_ID: &str = "subj-dev25-foreign";

    fn make_ctx(subject_id: &'static str, now_secs: i64) -> EntryContext<'static> {
        EntryContext {
            subject_id,
            session_id: "sess-ops-test",
            session_purpose: "STANDARD",
            session_expires_at_secs: now_secs + 3600,
            audience_bot_id: "bot-dev25-alpha",
            locale: "ru",
            correlation_id: "corr-ops-test-1",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }

    fn seeded_states() -> (AuthorityState, ManagementOpsState, OnboardingState, EntryControlState) {
        let authority = AuthorityState::default();
        let mut mgmt = ManagementOpsState::default();
        let mut onboarding = OnboardingState::default();
        let mut entry = EntryControlState::default();
        seed_dev29_fixtures(&mut entry, &mut mgmt, &mut onboarding, DEV29_SEED_TS_SECS);
        (authority, mgmt, onboarding, entry)
    }

    #[allow(clippy::too_many_arguments)]
    fn insert_entry_op(
        entry: &mut EntryControlState,
        id: &str,
        tenant_id: &str,
        resource_id: &str,
        actor_id: &str,
        command_id: &str,
        state: EntryOperationState,
        dispatched_at_secs: Option<i64>,
        created_at_secs: i64,
        local_decision_ref: Option<&str>,
    ) {
        entry.operations.insert(
            id.to_owned(),
            EntryOperationRecord {
                id: id.to_owned(),
                version: 1,
                created_at_secs,
                updated_at_secs: created_at_secs,
                tenant_id: tenant_id.to_owned(),
                resource_id: resource_id.to_owned(),
                actor_id: actor_id.to_owned(),
                intent_id: format!("intent-{id}"),
                command_id: command_id.to_owned(),
                decision_version: 1,
                binding_epoch: 2,
                proof_id: None,
                cause_root_id: None,
                deadline_secs: Some(created_at_secs + 300),
                reason_code: Some("INITIAL".to_owned()),
                state,
                dispatched_at_secs,
                observed_at_secs: created_at_secs,
                telegram_observation: ObservationPresence::Unknown,
                local_decision_ref: local_decision_ref.map(str::to_owned),
                summary: format!("Synthetic operation {id}"),
            },
        );
    }

    #[test]
    fn operation_list_merges_mgmt_and_entry_newest_first_with_tenant_isolation() {
        let (authority, mut mgmt, _onboarding, mut entry) = seeded_states();

        mgmt.operations.insert(
            "op-mgmt-1".to_owned(),
            OperationLogRecord {
                operation_id: "op-mgmt-1".to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                resource_id: Some(RESOURCE_ALPHA_PRIMARY.to_owned()),
                command_id: "CR-01.binding.activate.v1".to_owned(),
                actor_subject_id: OWNER_ID.to_owned(),
                state: "CONFIRMED".to_owned(),
                local_state: "ACTIVE".to_owned(),
                external_state: "CONFIRMED".to_owned(),
                last_confirmed_observation: Some("ACTIVE".to_owned()),
                scoped_reason: "Binding activated".to_owned(),
                correlation_id: "corr-mgmt-1".to_owned(),
                reason_code: "OK".to_owned(),
                observed_at: format_utc_rfc3339(NOW - 200),
                created_at_secs: NOW - 200,
            },
        );
        insert_entry_op(
            &mut entry,
            "op-entry-new",
            "proj-alpha",
            RESOURCE_ALPHA_PRIMARY,
            OWNER_ID,
            "CR-08.restriction.apply.v1",
            EntryOperationState::Queued,
            None,
            NOW - 10,
            None,
        );
        insert_entry_op(
            &mut entry,
            "op-beta-foreign",
            "proj-beta",
            RESOURCE_BETA_PRIMARY,
            FOREIGN_ID,
            "CR-08.restriction.apply.v1",
            EntryOperationState::Confirmed,
            Some(NOW - 5),
            NOW - 5,
            None,
        );

        let owner_ctx = make_ctx(OWNER_ID, NOW);
        let req = json!({
            "request_id": "req-op-list-1",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "resource_id": RESOURCE_ALPHA_PRIMARY }
        });
        let out = handle_operation_list_unified(&authority, &mgmt, &entry, &owner_ctx, &req)
            .expect("owner list succeeds");
        assert!(!out.mutated);
        let ids = out.envelope["result"]["operation_ids"]
            .as_array()
            .expect("ids array");
        assert_eq!(ids.len(), 2);
        assert_eq!(ids[0], "op-entry-new");
        assert_eq!(ids[1], "op-mgmt-1");
        assert!(out.envelope["result"]["next_cursor"].is_null());

        // Foreign owner denied on proj-alpha
        let foreign_ctx = make_ctx(FOREIGN_ID, NOW);
        let err = handle_operation_list_unified(&authority, &mgmt, &entry, &foreign_ctx, &req)
            .expect_err("foreign owner must be denied");
        assert_eq!(err.status, 403);
    }

    #[test]
    fn operation_read_returns_closed_schema_for_entry_and_enforces_self_ownership() {
        let (authority, mgmt, _onboarding, mut entry) = seeded_states();
        insert_entry_op(
            &mut entry,
            "op-entry-self",
            "proj-alpha",
            RESOURCE_ALPHA_PRIMARY,
            APPLICANT_ID,
            "CR-04.entry.action.v1",
            EntryOperationState::Unknown,
            Some(NOW - 50),
            NOW - 50,
            None,
        );
        insert_entry_op(
            &mut entry,
            "op-entry-owner",
            "proj-alpha",
            RESOURCE_ALPHA_PRIMARY,
            OWNER_ID,
            "CR-08.restriction.apply.v1",
            EntryOperationState::Queued,
            None,
            NOW - 40,
            None,
        );

        let app_ctx = make_ctx(APPLICANT_ID, NOW);
        let self_req = json!({
            "request_id": "req-read-self",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "operation_id": "op-entry-self" }
        });
        let out = handle_operation_read_unified(&authority, &mgmt, &entry, &app_ctx, &self_req)
            .expect("applicant reads own operation");
        let res_obj = out.envelope["result"].as_object().expect("result object");
        // Strictly closed schema: exactly 4 fields
        assert_eq!(res_obj.len(), 4);
        assert_eq!(res_obj["operation_id"], "op-entry-self");
        assert_eq!(res_obj["state"], "UNKNOWN");
        assert_eq!(res_obj["reason_code"], "INITIAL");
        assert!(
            res_obj["observed_at"]
                .as_str()
                .expect("observed_at")
                .ends_with('Z')
        );

        // Applicant cannot read Owner's operation
        let other_req = json!({
            "request_id": "req-read-other",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "operation_id": "op-entry-owner" }
        });
        let err = handle_operation_read_unified(&authority, &mgmt, &entry, &app_ctx, &other_req)
            .expect_err("applicant cannot read owner op");
        assert_eq!(err.status, 403);
    }

    #[test]
    fn outcome_report_and_reconcile_transition_unknown_without_blind_retry() {
        let (authority, _mgmt, _onboarding, mut entry) = seeded_states();
        entry.episodes.insert(
            "ep-1".to_owned(),
            EntryEpisodeRecord {
                episode_id: "ep-1".to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                subject_id: APPLICANT_ID.to_owned(),
                entry_generation: 1,
                frozen_policy_id: "pol-alpha-1".to_owned(),
                frozen_policy_revision: 1,
                frozen_entry_mode: EntryMode::Strict,
                submission_id: Some("sub-1".to_owned()),
                submission_state: Some("SUBMITTED".to_owned()),
                submission_ttl_expires_at_secs: Some(NOW + 86_400),
                local_decision: EntryLocalDecision::Approved,
                route_classification: RouteClassification::ManagedStrict,
                recovery_action: None,
                telegram_observation: ObservationPresence::Unknown,
                channel_read_observed: false,
                discussion_member_observed: ObservationPresence::Unknown,
                created_at_secs: NOW - 100,
                updated_at_secs: NOW - 100,
            },
        );
        entry.suppressions.insert(
            EntryControlState::suppression_key("proj-alpha", "comm-alpha", APPLICANT_ID, "ONB_REM"),
            ReminderSuppressionRecord {
                id: "sup-1".to_owned(),
                version: 1,
                created_at_secs: NOW - 80,
                updated_at_secs: NOW - 80,
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                subject_id: APPLICANT_ID.to_owned(),
                notice_kind: "ONB_REM".to_owned(),
                last_accepted_at_secs: NOW - 80,
                next_eligible_at_secs: NOW + 86_320,
                operation_id: "op-rec-1".to_owned(),
                preserved_on_unknown: false,
            },
        );
        insert_entry_op(
            &mut entry,
            "op-rec-1",
            "proj-alpha",
            RESOURCE_ALPHA_PRIMARY,
            APPLICANT_ID,
            "CR-04.entry.action.v1",
            EntryOperationState::Running,
            Some(NOW - 80),
            NOW - 80,
            Some("ep-1"),
        );

        // 1. Report UNKNOWN outcome -> preserves suppression gate, no auto-retry, version -> 2
        let rep = handle_testing_operation_outcome_report(
            &mut entry,
            &json!({
                "kind": "OPERATION_OUTCOME_REPORT",
                "operation_id": "op-rec-1",
                "operation_state": "UNKNOWN",
                "telegram_observation": "UNKNOWN",
                "reason_code": "TG_TIMEOUT"
            }),
            NOW - 20,
        )
        .expect("unknown outcome report");
        assert_eq!(rep["state"], "UNKNOWN");
        assert_eq!(rep["version"], 2);
        assert_eq!(rep["auto_retry_scheduled"], false);
        assert!(
            entry
                .suppressions
                .values()
                .next()
                .expect("suppression")
                .preserved_on_unknown
        );

        // 2. Admin lacks operation.manage -> 403 FORBIDDEN
        let admin_ctx = make_ctx(ADMIN_ID, NOW);
        let rec_req_still_unknown = json!({
            "request_id": "req-rec-1",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "operation_id": "op-rec-1" },
            "idempotency_key": "idem-rec-1",
            "expected_version": 2
        });
        let forb = handle_operation_reconcile(&authority, &mut entry, &admin_ctx, &rec_req_still_unknown)
            .expect_err("admin lacks operation.manage");
        assert_eq!(forb.status, 403);

        // 3. Owner reconciles while still UNKNOWN -> stays UNKNOWN, version -> 3
        let owner_ctx = make_ctx(OWNER_ID, NOW);
        let out_unk = handle_operation_reconcile(&authority, &mut entry, &owner_ctx, &rec_req_still_unknown)
            .expect("reconcile while unknown");
        assert!(out_unk.mutated);
        assert_eq!(out_unk.envelope["result"]["state"], "UNKNOWN");
        assert_eq!(entry.operations["op-rec-1"].version, 3);

        // 4. Idempotent replay returns cached result without mutating
        let replay = handle_operation_reconcile(&authority, &mut entry, &owner_ctx, &rec_req_still_unknown)
            .expect("idempotent replay");
        assert!(!replay.mutated);
        assert_eq!(entry.operations["op-rec-1"].version, 3);

        // 5. Verified PRESENT observation reconciles UNKNOWN -> CONFIRMED, version -> 4
        let rec_present = json!({
            "request_id": "req-rec-2",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "operation_id": "op-rec-1", "telegram_observation": "PRESENT" },
            "idempotency_key": "idem-rec-2",
            "expected_version": 3
        });
        let out_conf = handle_operation_reconcile(&authority, &mut entry, &owner_ctx, &rec_present)
            .expect("reconcile to confirmed");
        assert!(out_conf.mutated);
        assert_eq!(out_conf.envelope["result"]["state"], "CONFIRMED");
        assert_eq!(entry.operations["op-rec-1"].version, 4);
        assert_eq!(
            entry.episodes["ep-1"].telegram_observation,
            ObservationPresence::Present
        );
    }

    #[test]
    fn operation_cancel_distinguishes_unsent_queued_vs_dispatched_and_terminal() {
        let (authority, _mgmt, _onboarding, mut entry) = seeded_states();
        insert_entry_op(
            &mut entry,
            "op-unsent",
            "proj-alpha",
            RESOURCE_ALPHA_PRIMARY,
            OWNER_ID,
            "CR-04.entry.action.v1:REMINDER",
            EntryOperationState::Queued,
            None,
            NOW - 10,
            None,
        );
        entry.reminders.insert(
            "rem-1".to_owned(),
            OnboardingReminderRecord {
                id: "rem-1".to_owned(),
                version: 1,
                created_at_secs: NOW - 10,
                updated_at_secs: NOW - 10,
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                subject_id: APPLICANT_ID.to_owned(),
                membership_id: "mem-1".to_owned(),
                episode_id: "ep-1".to_owned(),
                entry_generation: 1,
                policy_revision: 1,
                notice_kind: "ONB_REM".to_owned(),
                first_received_at_secs: NOW - 10,
                next_due_at_secs: NOW + 3590,
                deadline_secs: NOW + 86_400,
                last_admitted_at_secs: None,
                operation_id: Some("op-unsent".to_owned()),
                delivery_channel: ReminderDeliveryChannel::Dm,
                dm_available: true,
                state: ReminderState::Scheduled,
                cancel_reason: None,
            },
        );
        insert_entry_op(
            &mut entry,
            "op-dispatched",
            "proj-alpha",
            RESOURCE_ALPHA_PRIMARY,
            OWNER_ID,
            "CR-08.restriction.apply.v1",
            EntryOperationState::Running,
            Some(NOW - 5),
            NOW - 5,
            None,
        );

        let owner_ctx = make_ctx(OWNER_ID, NOW);

        // 1. Proven-unsent QUEUED -> CANCELLED (version 2) + linked reminder CANCELLED
        let cancel_unsent = json!({
            "request_id": "req-can-1",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "operation_id": "op-unsent" },
            "idempotency_key": "idem-can-1",
            "expected_version": 1
        });
        let out_can = handle_operation_cancel(&authority, &mut entry, &owner_ctx, &cancel_unsent)
            .expect("cancel unsent");
        assert!(out_can.mutated);
        assert_eq!(out_can.envelope["result"]["state"], "CANCELLED");
        assert_eq!(out_can.envelope["result"]["version"], 2);
        assert_eq!(entry.reminders["rem-1"].state, ReminderState::Cancelled);

        // 2. Cancelling terminal CANCELLED -> 409 INVALID_STATE
        let cancel_again = json!({
            "request_id": "req-can-2",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "operation_id": "op-unsent" },
            "idempotency_key": "idem-can-2",
            "expected_version": 2
        });
        let term_err = handle_operation_cancel(&authority, &mut entry, &owner_ctx, &cancel_again)
            .expect_err("terminal cancel must fail");
        assert_eq!(term_err.status, 409);
        assert_eq!(term_err.code, "INVALID_STATE");

        // 3. Dispatched RUNNING -> refuses fake cancel, returns UNKNOWN + DISPATCHED_CANNOT_PROVE_UNSENT
        let cancel_disp = json!({
            "request_id": "req-can-3",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "operation_id": "op-dispatched" },
            "idempotency_key": "idem-can-3",
            "expected_version": 1
        });
        let out_disp = handle_operation_cancel(&authority, &mut entry, &owner_ctx, &cancel_disp)
            .expect("cancel dispatched returns UNKNOWN");
        assert!(out_disp.mutated);
        assert_eq!(out_disp.envelope["result"]["state"], "UNKNOWN");
        assert_eq!(
            out_disp.envelope["result"]["reason_code"],
            "DISPATCHED_CANNOT_PROVE_UNSENT"
        );
        assert_eq!(out_disp.envelope["result"]["version"], 2);
    }

    #[test]
    fn entry_projection_separates_decision_operations_and_observation_with_self_isolation() {
        let (authority, mgmt, onboarding, mut entry) = seeded_states();

        entry.episodes.insert(
            "ep-app".to_owned(),
            EntryEpisodeRecord {
                episode_id: "ep-app".to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                subject_id: APPLICANT_ID.to_owned(),
                entry_generation: 2,
                frozen_policy_id: "pol-alpha-1".to_owned(),
                frozen_policy_revision: 1,
                frozen_entry_mode: EntryMode::Strict,
                submission_id: Some("sub-app".to_owned()),
                submission_state: Some("SUBMITTED".to_owned()),
                submission_ttl_expires_at_secs: Some(NOW + 86_400),
                local_decision: EntryLocalDecision::FallbackRequired,
                route_classification: RouteClassification::DirectAdd,
                recovery_action: Some(RecoveryAction::Complete),
                telegram_observation: ObservationPresence::Present,
                channel_read_observed: true,
                discussion_member_observed: ObservationPresence::Absent,
                created_at_secs: NOW - 60,
                updated_at_secs: NOW - 30,
            },
        );
        entry.guard_queries.insert(
            "gq-1".to_owned(),
            GuardQueryRecord {
                query_id: "gq-1".to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                community_id: "comm-alpha".to_owned(),
                subject_id: APPLICANT_ID.to_owned(),
                episode_id: "ep-app".to_owned(),
                entry_generation: 2,
                state: GuardQueryState::Active,
                created_at_secs: NOW - 50,
                webapp_deadline_secs: NOW - 40,
                query_expires_at_secs: NOW + 250,
                answered_at_secs: None,
                answer_action: None,
                operation_id: Some("op-proj-1".to_owned()),
            },
        );
        entry.restrictions.insert(
            "rst-app".to_owned(),
            ModerationRestrictionRecord {
                id: "rst-app".to_owned(),
                version: 1,
                created_at_secs: NOW - 45,
                updated_at_secs: NOW - 45,
                tenant_id: "proj-alpha".to_owned(),
                subject_id: APPLICANT_ID.to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                rule_version_id: None,
                cause: RestrictionCause::Onboarding,
                reason_class: "ONBOARDING_PENDING".to_owned(),
                reason: "Complete onboarding".to_owned(),
                dimensions: RestrictionDimensions {
                    send_messages: true,
                    send_media: true,
                    join: false,
                },
                expires_at_secs: None,
                state: RestrictionState::InForce,
                apply_operation_id: "op-proj-1".to_owned(),
                lift_operation_id: None,
            },
        );
        entry.restrictions.insert(
            "rst-other".to_owned(),
            ModerationRestrictionRecord {
                id: "rst-other".to_owned(),
                version: 1,
                created_at_secs: NOW - 40,
                updated_at_secs: NOW - 40,
                tenant_id: "proj-alpha".to_owned(),
                subject_id: "subj-other".to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                rule_version_id: None,
                cause: RestrictionCause::Manual,
                reason_class: "SPAM".to_owned(),
                reason: "Independent sanction".to_owned(),
                dimensions: RestrictionDimensions {
                    send_messages: true,
                    send_media: true,
                    join: false,
                },
                expires_at_secs: None,
                state: RestrictionState::InForce,
                apply_operation_id: "op-other".to_owned(),
                lift_operation_id: None,
            },
        );
        insert_entry_op(
            &mut entry,
            "op-proj-1",
            "proj-alpha",
            RESOURCE_ALPHA_PRIMARY,
            APPLICANT_ID,
            "CR-08.restriction.apply.v1",
            EntryOperationState::Unknown,
            Some(NOW - 45),
            NOW - 45,
            Some("ep-app"),
        );

        // 1. SELF view for APPLICANT_ID sees only own restriction & operation
        let app_ctx = make_ctx(APPLICANT_ID, NOW);
        let self_req = json!({
            "request_id": "req-proj-self",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "resource_id": RESOURCE_ALPHA_PRIMARY, "view": "SELF" }
        });
        let self_out = handle_entry_projection(
            &authority,
            &mgmt,
            &onboarding,
            &entry,
            &app_ctx,
            &self_req,
        )
        .expect("self projection");
        assert!(!self_out.mutated);
        let res = &self_out.envelope["result"];
        assert_eq!(res["policy"]["mode"], "STRICT");
        assert_eq!(res["local_decision"]["local_decision"], "FALLBACK_REQUIRED");
        assert_eq!(res["local_decision"]["recovery_action"], "COMPLETE");
        assert_eq!(res["guard_query"]["query_id"], "gq-1");
        assert_eq!(res["telegram_observation"]["member_presence"], "PRESENT");
        assert_eq!(res["telegram_observation"]["channel_read_observed"], true);
        assert_eq!(
            res["telegram_observation"]["discussion_member_observed"],
            "ABSENT"
        );
        assert_eq!(res["restrictions"].as_array().expect("rst").len(), 1);
        assert_eq!(res["restrictions"][0]["id"], "rst-app");
        assert_eq!(res["operations"].as_array().expect("ops").len(), 1);
        assert_eq!(res["metadata"]["TELEGRAM_LIVE_GUI_NOT_RUN"], true);
        assert_eq!(res["metadata"]["external_effects_enabled"], false);

        // 2. APPLICANT_ID denied ADMIN view
        let admin_req = json!({
            "request_id": "req-proj-admin-deny",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "resource_id": RESOURCE_ALPHA_PRIMARY, "view": "ADMIN" }
        });
        let deny = handle_entry_projection(
            &authority,
            &mgmt,
            &onboarding,
            &entry,
            &app_ctx,
            &admin_req,
        )
        .expect_err("applicant denied admin view");
        assert_eq!(deny.status, 403);

        // 3. OWNER_ID sees all restrictions on resource in ADMIN view
        let owner_ctx = make_ctx(OWNER_ID, NOW);
        let owner_out = handle_entry_projection(
            &authority,
            &mgmt,
            &onboarding,
            &entry,
            &owner_ctx,
            &admin_req,
        )
        .expect("owner admin projection");
        assert_eq!(
            owner_out.envelope["result"]["restrictions"]
                .as_array()
                .expect("all rst")
                .len(),
            2
        );
    }
}
