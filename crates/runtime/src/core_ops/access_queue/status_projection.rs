//! DEV-30 Wave 2 (S6): Read-only `CR-06.access.projection.v1` (`QUEUE` | `DETAIL` | `SELF`
//! views) and `CR-04.onboarding.projection.v1` (`SELF`) enrichment attaching real applicant
//! decision status, reason, next step, immutable history, and linked operation state without
//! ever faking confirmed Telegram membership from a local `APPROVED` decision.
//!
//! Security & behavioral invariants:
//! - Strictly read-only (`AccessOutcome::read_only`); never mutates persisted state.
//! - Rejects `BOOTSTRAP_RESTRICTED` sessions (`403 FORBIDDEN`).
//! - Enforces tenant isolation (`404 NOT_FOUND` for foreign tenants) and role-free
//!   capabilities (`AccessRead` for `QUEUE`/`DETAIL`, `AccessSelf | AccessRead` for `SELF`).
//! - Emits ONLY permitted non-secret fields (never raw tokens, cookies, or deleted PII).
//! - Keeps Local Decision, Operation State, and Telegram Observation strictly separated;
//!   `attach_decision_status_to_self_projection` NEVER overwrites `telegram_observation`.
//! - Uses caller-supplied UTC `now_secs` only; zero ambient clock calls.
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains, zero reserved `gen` identifiers).

use super::{
    AccessContext, AccessOutcome, AccessSecurityReferencesInput, AccessWireScope, authz,
    ensure_not_bootstrap, entry_bridge, format_utc_rfc3339,
    model::{
        AccessCapability, AccessQueueError, AccessQueueState, AccessRequestRecord,
        AccessRequestState, DecisionHistoryEntry, is_valid_opaque_id,
    },
    wrap_ok,
};
use crate::{
    authority::model::AuthorityState,
    core_ops::{entry::model::EntryControlState, onboarding::model::OnboardingState},
};
use serde::Deserialize;
use serde_json::{Value, json};

// ============================================================================
// Wire Request Types (`CR-06.access.projection.v1`)
// ============================================================================

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct AccessProjectionInput {
    #[serde(default)]
    view: Option<String>,
    #[serde(default)]
    resource_id: Option<String>,
    #[serde(default)]
    access_request_id: Option<String>,
    #[serde(default)]
    state_filter: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AccessProjectionRequest {
    request_id: String,
    scope: AccessWireScope,
    #[serde(default)]
    input: AccessProjectionInput,
    #[serde(default, rename = "security_references")]
    _security_references: Option<AccessSecurityReferencesInput>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ProjectionView {
    Queue,
    Detail,
    SelfView,
}

impl ProjectionView {
    fn parse(raw: Option<&str>) -> Result<Self, AccessQueueError> {
        match raw.unwrap_or("QUEUE") {
            "QUEUE" => Ok(Self::Queue),
            "DETAIL" => Ok(Self::Detail),
            "SELF" => Ok(Self::SelfView),
            _ => Err(AccessQueueError::invalid_request_field(
                "PROJECTION_VIEW_INVALID",
                "input.view",
                "UNSUPPORTED",
            )),
        }
    }

    const fn as_str(self) -> &'static str {
        match self {
            Self::Queue => "QUEUE",
            Self::Detail => "DETAIL",
            Self::SelfView => "SELF",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum StateFilter {
    All,
    Pending,
    Processed,
    Approved,
    Declined,
    Cancelled,
    Expired,
}

impl StateFilter {
    fn parse(raw: Option<&str>) -> Result<Self, AccessQueueError> {
        match raw.unwrap_or("ALL") {
            "ALL" => Ok(Self::All),
            "PENDING" => Ok(Self::Pending),
            "PROCESSED" => Ok(Self::Processed),
            "APPROVED" => Ok(Self::Approved),
            "DECLINED" => Ok(Self::Declined),
            "CANCELLED" => Ok(Self::Cancelled),
            "EXPIRED" => Ok(Self::Expired),
            _ => Err(AccessQueueError::invalid_request_field(
                "STATE_FILTER_INVALID",
                "input.state_filter",
                "UNSUPPORTED",
            )),
        }
    }

    const fn as_str(self) -> &'static str {
        match self {
            Self::All => "ALL",
            Self::Pending => "PENDING",
            Self::Processed => "PROCESSED",
            Self::Approved => "APPROVED",
            Self::Declined => "DECLINED",
            Self::Cancelled => "CANCELLED",
            Self::Expired => "EXPIRED",
        }
    }

    const fn matches(self, state: AccessRequestState) -> bool {
        match self {
            Self::All => true,
            Self::Pending => matches!(state, AccessRequestState::Pending),
            Self::Processed => matches!(
                state,
                AccessRequestState::Approved
                    | AccessRequestState::Declined
                    | AccessRequestState::Cancelled
                    | AccessRequestState::Expired
            ),
            Self::Approved => matches!(state, AccessRequestState::Approved),
            Self::Declined => matches!(state, AccessRequestState::Declined),
            Self::Cancelled => matches!(state, AccessRequestState::Cancelled),
            Self::Expired => matches!(state, AccessRequestState::Expired),
        }
    }
}

// ============================================================================
// Deterministic Guidance & Item Serialization Helpers
// ============================================================================

/// Computes a deterministic, non-misleading next-step code for an access request based on
/// its local decision state, live entry mode, and authoritative Telegram observation.
///
/// NEVER claims confirmed Telegram membership unless `telegram_observation == "PRESENT"`.
pub(crate) fn compute_next_step(
    state: AccessRequestState,
    entry_mode: Option<&str>,
    telegram_observation: &str,
) -> &'static str {
    match state {
        AccessRequestState::Pending => "AWAITING_REVIEWER_DECISION",
        AccessRequestState::Approved => {
            if telegram_observation == "PRESENT" {
                "TELEGRAM_MEMBERSHIP_OBSERVED"
            } else if entry_mode == Some("STRICT") {
                "APPROVED_AWAITING_STRICT_GUARD_JOIN_SYNC"
            } else if entry_mode == Some("FLEXIBLE") {
                "APPROVED_AWAITING_FLEXIBLE_ENTRY_SYNC"
            } else {
                "APPROVED_AWAITING_TELEGRAM_ENTRY_SYNC"
            }
        }
        AccessRequestState::Declined => "DECLINED_REVIEW_REASON_OR_REAPPLY",
        AccessRequestState::Cancelled => "CANCELLED_BY_APPLICANT_SUBMIT_NEW_REQUEST",
        AccessRequestState::Expired => "EXPIRED_SUBMIT_NEW_ONBOARDING_REQUEST",
    }
}

fn serialize_history_entry(entry: &DecisionHistoryEntry) -> Value {
    json!({
        "seq": entry.seq,
        "version_after": entry.version_after,
        "action": entry.action.as_str(),
        "from_state": entry.from_state.map(|s| s.as_str()),
        "to_state": entry.to_state.as_str(),
        "actor_subject_id": entry.actor_subject_id,
        "actor_role_label": entry.actor_role_label,
        "reason": entry.reason,
        "operation_id": entry.operation_id,
        "created_at": format_utc_rfc3339(entry.created_at_secs),
        "created_at_secs": entry.created_at_secs,
    })
}

fn resolve_live_onboarding_state(
    onboarding: &OnboardingState,
    rec: &AccessRequestRecord,
) -> Option<&'static str> {
    if let Some(ref sub_id) = rec.submission_id {
        if let Some(sub) = onboarding.submissions.get(sub_id) {
            if sub.tenant_id == rec.tenant_id {
                return Some(sub.state.as_str());
            }
        }
    }
    onboarding
        .latest_submission_for_subject(&rec.community_id, &rec.subject_id)
        .filter(|s| s.tenant_id == rec.tenant_id)
        .map(|s| s.state.as_str())
}

fn resolve_live_entry_mode(entry: &EntryControlState, rec: &AccessRequestRecord) -> Option<String> {
    entry
        .policies
        .get(&rec.resource_id)
        .map(|p| p.mode.as_str().to_owned())
        .or_else(|| rec.entry_mode.clone())
}

// An earlier decision may still have a running operation after an override.
fn decision_operation(entry: &EntryControlState, rec: &AccessRequestRecord) -> Option<Value> {
    let id = rec.last_operation_id.as_ref()?;
    let op = entry.operations.get(id)?;
    if op.id != *id || op.tenant_id != rec.tenant_id || op.resource_id != rec.resource_id
        || op.local_decision_ref.as_ref() != Some(&rec.id) || op.decision_version != rec.version
    {
        return None;
    }
    entry_bridge::lookup_linked_operation_summary(entry, Some(id))
}

fn project_access_request(
    authority: &AuthorityState,
    onboarding: &OnboardingState,
    entry: &EntryControlState,
    queue: &AccessQueueState,
    rec: &AccessRequestRecord,
    viewer_subject_id: &str,
    now_secs: i64,
) -> Value {
    let onboarding_state = resolve_live_onboarding_state(onboarding, rec);
    let entry_mode = resolve_live_entry_mode(entry, rec);
    let episode_id = rec.episode_id.clone().or_else(|| {
        entry
            .latest_episode_for_subject(&rec.tenant_id, &rec.resource_id, &rec.subject_id)
            .map(|e| e.episode_id.clone())
    });
    let guard_query_id = rec.guard_query_id.clone().or_else(|| {
        episode_id
            .as_deref()
            .and_then(|eid| entry.active_guard_query_for_episode(eid))
            .map(|q| q.query_id.clone())
    });

    let allowed_actions =
        authz::allowed_actions_for_request(authority, queue, rec, viewer_subject_id, now_secs);
    let operation =
        decision_operation(entry, rec);
    let telegram_observation = entry_bridge::observe_telegram_presence(
        entry,
        &rec.tenant_id,
        &rec.resource_id,
        &rec.subject_id,
    );
    let next_step = compute_next_step(rec.state, entry_mode.as_deref(), telegram_observation);
    let history: Vec<Value> = rec.history.iter().map(serialize_history_entry).collect();

    json!({
        "request_id": rec.id,
        "version": rec.version,
        "tenant_id": rec.tenant_id,
        "community_id": rec.community_id,
        "resource_id": rec.resource_id,
        "subject_id": rec.subject_id,
        "applicant_label": rec.applicant_label,
        "kind": rec.kind.as_str(),
        "state": rec.state.as_str(),
        "decision_reason": rec.decision_reason,
        "overridden": rec.overridden,
        "submission_id": rec.submission_id,
        "onboarding_state": onboarding_state,
        "entry_mode": entry_mode,
        "episode_id": episode_id,
        "guard_query_id": guard_query_id,
        "source_summary": rec.source_summary,
        "decided_by": rec.decided_by,
        "decided_at": rec.decided_at_secs.map(format_utc_rfc3339),
        "created_at": format_utc_rfc3339(rec.created_at_secs),
        "updated_at": format_utc_rfc3339(rec.updated_at_secs),
        "allowed_actions": allowed_actions,
        "operation": operation,
        "telegram_observation": telegram_observation,
        "next_step": next_step,
        "history": history,
    })
}

// ============================================================================
// 1. `CR-06.access.projection.v1` (Read-Only Queue, Detail & Self Status View)
// ============================================================================

/// Handles `CR-06.access.projection.v1` (read-only filtered queue, request detail, or self status).
pub fn handle_access_projection(
    authority: &AuthorityState,
    onboarding: &OnboardingState,
    entry: &EntryControlState,
    queue: &AccessQueueState,
    ctx: &AccessContext<'_>,
    req_val: &Value,
) -> Result<AccessOutcome, AccessQueueError> {
    ensure_not_bootstrap(ctx)?;
    if ctx.subject_id.is_empty() {
        return Err(AccessQueueError::unauthenticated("SUBJECT_REQUIRED"));
    }

    let req: AccessProjectionRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| AccessQueueError::invalid_request("ACCESS_PROJECTION_REQUEST_INVALID"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(AccessQueueError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }

    let (tenant_id, scope_resource_id) = req.scope.require_tenant_scope()?;
    if let Some(ref rid) = req.input.resource_id {
        if !is_valid_opaque_id(rid) {
            return Err(AccessQueueError::invalid_request_field(
                "RESOURCE_ID_INVALID",
                "input.resource_id",
                "FORMAT",
            ));
        }
    }
    if let Some(ref arid) = req.input.access_request_id {
        if !is_valid_opaque_id(arid) {
            return Err(AccessQueueError::invalid_request_field(
                "ACCESS_REQUEST_ID_INVALID",
                "input.access_request_id",
                "FORMAT",
            ));
        }
    }
    if let Some(ref srid) = scope_resource_id {
        if let Some(ref irid) = req.input.resource_id {
            if srid != irid {
                return Err(AccessQueueError::invalid_request_field(
                    "RESOURCE_SCOPE_MISMATCH",
                    "input.resource_id",
                    "MISMATCH",
                ));
            }
        }
    }

    let view = ProjectionView::parse(req.input.view.as_deref())?;
    let state_filter = StateFilter::parse(req.input.state_filter.as_deref())?;
    let resource_filter = req
        .input
        .resource_id
        .as_deref()
        .or(scope_resource_id.as_deref());

    match view {
        ProjectionView::Queue | ProjectionView::Detail => {
            authz::require_access_capability(
                authority,
                queue,
                &tenant_id,
                ctx.subject_id,
                AccessCapability::AccessRead,
                ctx.now_secs,
            )?;
        }
        ProjectionView::SelfView => {
            authz::ensure_tenant_visible(authority, queue, &tenant_id, ctx.subject_id, ctx.now_secs)?;
            let can_self = authz::has_access_capability(
                authority,
                queue,
                &tenant_id,
                ctx.subject_id,
                AccessCapability::AccessSelf,
                ctx.now_secs,
            ) || authz::has_access_capability(
                authority,
                queue,
                &tenant_id,
                ctx.subject_id,
                AccessCapability::AccessRead,
                ctx.now_secs,
            );
            if !can_self {
                return Err(AccessQueueError::forbidden("ACCESS_SELF_REQUIRED"));
            }
        }
    }

    let mut scoped_records: Vec<&AccessRequestRecord> = queue
        .requests
        .values()
        .filter(|r| {
            r.tenant_id == tenant_id
                && resource_filter.is_none_or(|rid| r.resource_id == rid)
                && (view != ProjectionView::SelfView || r.subject_id == ctx.subject_id)
        })
        .collect();

    scoped_records.sort_by(|a, b| {
        b.updated_at_secs
            .cmp(&a.updated_at_secs)
            .then_with(|| b.created_at_secs.cmp(&a.created_at_secs))
            .then_with(|| b.version.cmp(&a.version))
            .then_with(|| b.id.cmp(&a.id))
    });

    let mut pending_count: usize = 0;
    let mut approved_count: usize = 0;
    let mut declined_count: usize = 0;
    let mut cancelled_count: usize = 0;
    let mut expired_count: usize = 0;
    for rec in &scoped_records {
        match rec.state {
            AccessRequestState::Pending => pending_count += 1,
            AccessRequestState::Approved => approved_count += 1,
            AccessRequestState::Declined => declined_count += 1,
            AccessRequestState::Cancelled => cancelled_count += 1,
            AccessRequestState::Expired => expired_count += 1,
        }
    }
    let processed_count = approved_count + declined_count + cancelled_count + expired_count;
    let total_count = scoped_records.len();

    let filtered_records: Vec<&AccessRequestRecord> = scoped_records
        .iter()
        .copied()
        .filter(|r| state_filter.matches(r.state))
        .collect();

    let selected: Option<Value> = match req.input.access_request_id.as_deref() {
        Some(arid) => {
            let Some(rec) = queue.requests.get(arid) else {
                return Err(AccessQueueError::not_found("ACCESS_REQUEST_NOT_FOUND"));
            };
            if rec.tenant_id != tenant_id {
                return Err(AccessQueueError::not_found("ACCESS_REQUEST_NOT_FOUND"));
            }
            if let Some(rid) = resource_filter {
                if rec.resource_id != rid {
                    return Err(AccessQueueError::not_found("ACCESS_REQUEST_NOT_FOUND"));
                }
            }
            if view == ProjectionView::SelfView && rec.subject_id != ctx.subject_id {
                return Err(AccessQueueError::forbidden(
                    "ACCESS_REQUEST_OWNERSHIP_MISMATCH",
                ));
            }
            Some(project_access_request(
                authority,
                onboarding,
                entry,
                queue,
                rec,
                ctx.subject_id,
                ctx.now_secs,
            ))
        }
        None => {
            if view == ProjectionView::SelfView || view == ProjectionView::Detail {
                filtered_records.first().map(|rec| {
                    project_access_request(
                        authority,
                        onboarding,
                        entry,
                        queue,
                        rec,
                        ctx.subject_id,
                        ctx.now_secs,
                    )
                })
            } else {
                None
            }
        }
    };

    let items: Vec<Value> = filtered_records
        .iter()
        .map(|rec| {
            project_access_request(
                authority,
                onboarding,
                entry,
                queue,
                rec,
                ctx.subject_id,
                ctx.now_secs,
            )
        })
        .collect();

    let permitted_actions =
        authz::permitted_actions_for_subject(authority, queue, &tenant_id, ctx.subject_id, ctx.now_secs);

    let result = json!({
        "view": view.as_str(),
        "tenant_id": tenant_id,
        "resource_id": resource_filter,
        "state_filter": state_filter.as_str(),
        "items": items,
        "counts": {
            "total": total_count,
            "pending": pending_count,
            "approved": approved_count,
            "declined": declined_count,
            "cancelled": cancelled_count,
            "expired": expired_count,
            "processed": processed_count,
        },
        "selected": selected,
        "permitted_actions": permitted_actions,
        "metadata": {
            "TELEGRAM_LIVE_GUI_NOT_RUN": true,
            "external_effects_enabled": false,
            "observed_at": format_utc_rfc3339(ctx.now_secs),
        },
    });

    Ok(AccessOutcome::read_only(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

// ============================================================================
// 2. `CR-04.onboarding.projection.v1` (`SELF`) Decision Status Enrichment Hook
// ============================================================================

fn find_latest_request_for_self_projection<'a>(
    queue: &'a AccessQueueState,
    tenant_id: &str,
    community_id: Option<&str>,
    resource_id: Option<&str>,
    submission_id: Option<&str>,
    subject_id: &str,
) -> Option<&'a AccessRequestRecord> {
    let candidates: Vec<&AccessRequestRecord> = queue
        .requests
        .values()
        .filter(|r| {
            r.tenant_id == tenant_id
                && r.subject_id == subject_id
                && community_id.is_none_or(|cid| r.community_id == cid)
                && resource_id.is_none_or(|rid| r.resource_id == rid)
        })
        .collect();

    if let Some(sid) = submission_id {
        if let Some(exact) = candidates
            .iter()
            .copied()
            .filter(|r| r.submission_id.as_deref() == Some(sid))
            .max_by_key(|r| (r.updated_at_secs, r.version, r.id.as_str()))
        {
            return Some(exact);
        }
    }

    candidates
        .into_iter()
        .max_by_key(|r| (r.updated_at_secs, r.version, r.id.as_str()))
}

/// Hook invoked inside `browser_session.rs::handle_onboarding_contract` right after
/// `CR-04.onboarding.projection.v1` succeeds to attach real applicant decision state
/// (`decision_request_id`, `decision_state`, `decision_version`, `decision_reason`,
/// `decision_overridden`, `decision_next_step`, `decision_operation_id`,
/// `decision_operation_state`, `decision_telegram_observation`, `decision_updated_at`,
/// `decision_history`) without altering existing `telegram_observation`.
pub fn attach_decision_status_to_self_projection(
    queue: &AccessQueueState,
    entry: &EntryControlState,
    subject_id: &str,
    req_val: &Value,
    projection_envelope: &mut Value,
) {
    if subject_id.is_empty() {
        return;
    }

    let Some(result_obj) = projection_envelope
        .get_mut("result")
        .and_then(Value::as_object_mut)
    else {
        return;
    };

    if let Some(view) = result_obj.get("view").and_then(Value::as_str) {
        if view != "SELF" {
            return;
        }
    }

    let Some(tenant_id) = req_val
        .get("scope")
        .and_then(|s| s.get("tenant_id"))
        .and_then(Value::as_str)
    else {
        return;
    };

    let community_id = req_val
        .get("input")
        .and_then(|i| i.get("community_id"))
        .and_then(Value::as_str)
        .or_else(|| {
            req_val
                .get("scope")
                .and_then(|s| s.get("community_id"))
                .and_then(Value::as_str)
        });
    let resource_id = req_val
        .get("scope")
        .and_then(|s| s.get("resource_id"))
        .and_then(Value::as_str);
    let submission_id = req_val
        .get("input")
        .and_then(|i| i.get("submission_id"))
        .and_then(Value::as_str)
        .or_else(|| {
            result_obj
                .get("self")
                .and_then(|s| s.get("submission_id"))
                .and_then(Value::as_str)
        })
        .map(str::to_owned);

    let Some(rec) = find_latest_request_for_self_projection(
        queue,
        tenant_id,
        community_id,
        resource_id,
        submission_id.as_deref(),
        subject_id,
    ) else {
        return;
    };

    let entry_mode = resolve_live_entry_mode(entry, rec);
    let telegram_observation = entry_bridge::observe_telegram_presence(
        entry,
        &rec.tenant_id,
        &rec.resource_id,
        &rec.subject_id,
    );
    let op_summary =
        decision_operation(entry, rec);
    let op_state = op_summary
        .as_ref()
        .and_then(|v| v.get("state"))
        .and_then(Value::as_str)
        .map(str::to_owned);
    let next_step = compute_next_step(rec.state, entry_mode.as_deref(), telegram_observation);
    let updated_at = format_utc_rfc3339(rec.updated_at_secs);
    let history: Vec<Value> = rec.history.iter().map(serialize_history_entry).collect();

    let decision_request_id = Value::String(rec.id.clone());
    let decision_state = Value::String(rec.state.as_str().to_owned());
    let decision_version = json!(rec.version);
    let decision_reason = rec
        .decision_reason
        .as_ref()
        .map(|s| Value::String(s.clone()))
        .unwrap_or(Value::Null);
    let decision_overridden = Value::Bool(rec.overridden);
    let decision_next_step = Value::String(next_step.to_owned());
    let decision_operation_id = op_summary.as_ref()
        .map(|op| op["operation_id"].clone()).unwrap_or(Value::Null);
    let decision_operation_state = op_state
        .as_ref()
        .map(|s| Value::String(s.clone()))
        .unwrap_or(Value::Null);
    let decision_telegram_observation = Value::String(telegram_observation.to_owned());
    let decision_updated_at = Value::String(updated_at);
    let decision_history = Value::Array(history);

    // Merge onto `projection_envelope["result"]` without ever overwriting `telegram_observation`.
    result_obj.insert("decision_request_id".to_owned(), decision_request_id.clone());
    result_obj.insert("decision_state".to_owned(), decision_state.clone());
    result_obj.insert("decision_version".to_owned(), decision_version.clone());
    result_obj.insert("decision_reason".to_owned(), decision_reason.clone());
    result_obj.insert("decision_overridden".to_owned(), decision_overridden.clone());
    result_obj.insert("decision_next_step".to_owned(), decision_next_step.clone());
    result_obj.insert(
        "decision_operation_id".to_owned(),
        decision_operation_id.clone(),
    );
    result_obj.insert(
        "decision_operation_state".to_owned(),
        decision_operation_state.clone(),
    );
    result_obj.insert(
        "decision_telegram_observation".to_owned(),
        decision_telegram_observation.clone(),
    );
    result_obj.insert("decision_updated_at".to_owned(), decision_updated_at.clone());
    result_obj.insert("decision_history".to_owned(), decision_history.clone());

    // Mirror onto nested `result["self"]` if present, strictly preserving `telegram_observation`,
    // `membership_observation`, and `grant_state`.
    if let Some(self_obj) = result_obj.get_mut("self").and_then(Value::as_object_mut) {
        self_obj.insert("decision_request_id".to_owned(), decision_request_id);
        self_obj.insert("decision_state".to_owned(), decision_state);
        self_obj.insert("decision_version".to_owned(), decision_version);
        self_obj.insert("decision_reason".to_owned(), decision_reason);
        self_obj.insert("decision_overridden".to_owned(), decision_overridden);
        self_obj.insert("decision_next_step".to_owned(), decision_next_step);
        self_obj.insert("decision_operation_id".to_owned(), decision_operation_id);
        self_obj.insert(
            "decision_operation_state".to_owned(),
            decision_operation_state,
        );
        self_obj.insert(
            "decision_telegram_observation".to_owned(),
            decision_telegram_observation,
        );
        self_obj.insert("decision_updated_at".to_owned(), decision_updated_at);
        self_obj.insert("decision_history".to_owned(), decision_history);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core_ops::{
            access_queue::{
                append_history,
                model::{
                    AccessDecision, AccessRequestKind, DEV30_SEED_TS_SECS, DecisionActionKind,
                    SEED_REQUEST_ALPHA_1, SEED_REQUEST_BETA_1, seed_dev30_fixtures,
                },
            },
            entry::model::{
                DEV29_SEED_TS_SECS, RESOURCE_ALPHA_BASIC, RESOURCE_ALPHA_PRIMARY,
                seed_dev29_fixtures,
            },
            onboarding::model::{
                OnboardingSubmissionRecord, SUBJECT_APPLICANT_2, SubmissionState,
                ensure_synthetic_dev27_fixtures,
            },
        },
        mfa::MfaState,
    };

    fn seeded_state() -> MfaState {
        let mut mfa = MfaState::default();
        ensure_synthetic_dev27_fixtures(&mut mfa);
        seed_dev29_fixtures(
            &mut mfa.entry,
            &mut mfa.management_ops,
            &mut mfa.onboarding,
            DEV29_SEED_TS_SECS,
        );
        seed_dev30_fixtures(&mut mfa.access_queue, &mfa.entry, DEV30_SEED_TS_SECS);
        mfa
    }

    fn make_ctx(subject_id: &'static str, now_secs: i64) -> AccessContext<'static> {
        AccessContext {
            subject_id,
            session_id: "sess-s6-test",
            session_purpose: "STANDARD",
            session_expires_at_secs: now_secs + 3600,
            audience_bot_id: "bot-dev25-alpha",
            locale: "ru",
            correlation_id: "corr-s6-1",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }

    #[test]
    fn queue_and_detail_views_project_filters_counts_role_boundaries_and_honest_observation() {
        let mut mfa = seeded_state();
        let now = DEV30_SEED_TS_SECS + 120;

        // Seed a live onboarding submission linked to SEED_REQUEST_ALPHA_1
        mfa.onboarding.submissions.insert(
            "sub-dev30-seed-alpha-2".to_owned(),
            OnboardingSubmissionRecord {
                submission_id: "sub-dev30-seed-alpha-2".to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                subject_id: SUBJECT_APPLICANT_2.to_owned(),
                form_id: "form-alpha".to_owned(),
                form_version: 1,
                rules_version: 1,
                entry_generation: 1,
                state: SubmissionState::Submitted,
                version: 1,
                answer: None,
                accepted_rules: true,
                rules_accepted_at_secs: Some(DEV30_SEED_TS_SECS),
                initial_space_policy_id: "pol-alpha-1".to_owned(),
                initial_space_policy_revision: 1,
                expiry_reason: None,
                created_at_secs: DEV30_SEED_TS_SECS,
                last_activity_at_secs: DEV30_SEED_TS_SECS,
                expires_at_secs: DEV30_SEED_TS_SECS + 604_800,
                submitted_at_secs: Some(DEV30_SEED_TS_SECS),
            },
        );

        // Add a second APPROVED (overridden) request with linked operation on res-alpha-1
        let mut approved_rec = AccessRequestRecord {
            id: "areq-dev30-alpha-approved".to_owned(),
            version: 2,
            created_at_secs: DEV30_SEED_TS_SECS + 10,
            updated_at_secs: now - 10,
            tenant_id: "proj-alpha".to_owned(),
            community_id: "comm-alpha".to_owned(),
            subject_id: "subj-dev25-applicant".to_owned(),
            resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
            kind: AccessRequestKind::Join,
            decision_reason: Some("Owner override approved".to_owned()),
            state: AccessRequestState::Approved,
            submission_id: None,
            episode_id: None,
            entry_mode: Some("STRICT".to_owned()),
            guard_query_id: None,
            last_operation_id: None,
            decided_by: Some("subj-dev25-owner".to_owned()),
            decided_at_secs: Some(now - 10),
            overridden: true,
            applicant_label: "Applicant #1".to_owned(),
            source_summary: Some("Verified source".to_owned()),
            history: Vec::new(),
        };
        let sync = entry_bridge::sync_decision_with_entry(
            &mut mfa.entry,
            &mut mfa.onboarding,
            &approved_rec,
            AccessDecision::Approve,
            true,
            "subj-dev25-owner",
            "Owner override approved",
            "corr-sync-1",
            now - 10,
        );
        approved_rec.last_operation_id = Some(sync.operation_id.clone());
        append_history(
            &mut mfa.access_queue,
            &mut approved_rec,
            DecisionActionKind::InitialDecide,
            Some(AccessRequestState::Pending),
            AccessRequestState::Declined,
            "subj-dev25-mod",
            "MODERATOR",
            "Initial decline",
            None,
            now - 50,
        );
        append_history(
            &mut mfa.access_queue,
            &mut approved_rec,
            DecisionActionKind::OwnerOverride,
            Some(AccessRequestState::Declined),
            AccessRequestState::Approved,
            "subj-dev25-owner",
            "OWNER",
            "Owner override approved",
            Some(sync.operation_id.clone()),
            now - 10,
        );
        mfa.access_queue
            .requests
            .insert(approved_rec.id.clone(), approved_rec);

        // 1. Owner QUEUE ALL view
        let owner_ctx = make_ctx("subj-dev25-owner", now);
        let req_all = json!({
            "request_id": "req-proj-all",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "view": "QUEUE", "state_filter": "ALL" }
        });
        let out_all = handle_access_projection(
            &mfa.authority,
            &mfa.onboarding,
            &mfa.entry,
            &mfa.access_queue,
            &owner_ctx,
            &req_all,
        )
        .expect("owner queue projection succeeds");
        assert!(!out_all.mutated);
        let res = &out_all.envelope["result"];
        assert_eq!(res["counts"]["total"], 2);
        assert_eq!(res["counts"]["pending"], 1);
        assert_eq!(res["counts"]["approved"], 1);
        assert_eq!(res["counts"]["processed"], 1);
        assert_eq!(res["metadata"]["TELEGRAM_LIVE_GUI_NOT_RUN"], true);
        let items = res["items"].as_array().expect("items array");
        assert_eq!(items.len(), 2);
        // Newest-first: approved_rec first
        assert_eq!(items[0]["request_id"], "areq-dev30-alpha-approved");
        assert_eq!(items[0]["telegram_observation"], "UNKNOWN");
        assert_eq!(
            items[0]["next_step"],
            "APPROVED_AWAITING_STRICT_GUARD_JOIN_SYNC"
        );
        assert_eq!(items[0]["operation"]["operation_id"], sync.operation_id);
        assert_eq!(items[0]["operation"]["state"], "QUEUED");
        assert_eq!(items[0]["allowed_actions"], json!(["CR-07.request.override.v1"]));
        assert_eq!(items[0]["history"].as_array().expect("history").len(), 2);

        // Second item is SEED_REQUEST_ALPHA_1 with live onboarding_state
        assert_eq!(items[1]["request_id"], SEED_REQUEST_ALPHA_1);
        assert_eq!(items[1]["onboarding_state"], "SUBMITTED");
        assert_eq!(items[1]["entry_mode"], "STRICT");
        assert_eq!(items[1]["next_step"], "AWAITING_REVIEWER_DECISION");

        let mut stale = mfa.access_queue.requests["areq-dev30-alpha-approved"].clone();
        stale.version += 1;
        assert!(decision_operation(&mfa.entry, &stale).is_none());
        stale.version -= 1;
        stale.resource_id = "another-resource".into();
        assert!(decision_operation(&mfa.entry, &stale).is_none());

        // 2. Admin PROCESSED view: strictly NO CR-07.request.override.v1 in allowed_actions!
        let admin_ctx = make_ctx("subj-dev25-admin", now);
        let req_proc = json!({
            "request_id": "req-proj-proc",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "view": "QUEUE", "state_filter": "PROCESSED" }
        });
        let out_proc = handle_access_projection(
            &mfa.authority,
            &mfa.onboarding,
            &mfa.entry,
            &mfa.access_queue,
            &admin_ctx,
            &req_proc,
        )
        .expect("admin processed projection succeeds");
        let proc_items = out_proc.envelope["result"]["items"]
            .as_array()
            .expect("processed items");
        assert_eq!(proc_items.len(), 1);
        assert_eq!(proc_items[0]["allowed_actions"], json!([]));

        // 3. Empty resource filter yields empty queue
        let req_empty = json!({
            "request_id": "req-proj-empty",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "view": "QUEUE", "resource_id": RESOURCE_ALPHA_BASIC }
        });
        let out_empty = handle_access_projection(
            &mfa.authority,
            &mfa.onboarding,
            &mfa.entry,
            &mfa.access_queue,
            &owner_ctx,
            &req_empty,
        )
        .expect("empty resource filter succeeds");
        assert_eq!(
            out_empty.envelope["result"]["items"]
                .as_array()
                .expect("items")
                .len(),
            0
        );
        assert_eq!(out_empty.envelope["result"]["counts"]["total"], 0);

        // 4. DETAIL view returns selected item and rejects foreign-tenant ID with 404
        let req_detail = json!({
            "request_id": "req-proj-detail",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "view": "DETAIL",
                "access_request_id": "areq-dev30-alpha-approved"
            }
        });
        let out_detail = handle_access_projection(
            &mfa.authority,
            &mfa.onboarding,
            &mfa.entry,
            &mfa.access_queue,
            &owner_ctx,
            &req_detail,
        )
        .expect("detail projection succeeds");
        assert_eq!(
            out_detail.envelope["result"]["selected"]["request_id"],
            "areq-dev30-alpha-approved"
        );

        let req_foreign_id = json!({
            "request_id": "req-proj-foreign-id",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "view": "DETAIL",
                "access_request_id": SEED_REQUEST_BETA_1
            }
        });
        let err_foreign_id = handle_access_projection(
            &mfa.authority,
            &mfa.onboarding,
            &mfa.entry,
            &mfa.access_queue,
            &owner_ctx,
            &req_foreign_id,
        )
        .expect_err("cross-tenant detail request must fail 404");
        assert_eq!(err_foreign_id.status, 404);
    }

    #[test]
    fn self_view_and_access_isolation_enforce_self_only_forbidden_and_foreign_404() {
        let mfa = seeded_state();
        let now = DEV30_SEED_TS_SECS + 150;

        // Applicant #2 can read SELF view and sees only own seeded request
        let app2_ctx = make_ctx(SUBJECT_APPLICANT_2, now);
        let self_req = json!({
            "request_id": "req-self-1",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "view": "SELF" }
        });
        let out_self = handle_access_projection(
            &mfa.authority,
            &mfa.onboarding,
            &mfa.entry,
            &mfa.access_queue,
            &app2_ctx,
            &self_req,
        )
        .expect("applicant self projection succeeds");
        let self_items = out_self.envelope["result"]["items"]
            .as_array()
            .expect("self items");
        assert_eq!(self_items.len(), 1);
        assert_eq!(self_items[0]["request_id"], SEED_REQUEST_ALPHA_1);
        assert_eq!(
            self_items[0]["allowed_actions"],
            json!(["CR-06.access.cancel.v1"])
        );

        // Applicant #1 cannot read Applicant #2's request via SELF access_request_id -> 403
        let app1_ctx = make_ctx("subj-dev25-applicant", now);
        let peek_req = json!({
            "request_id": "req-self-peek",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "view": "SELF",
                "access_request_id": SEED_REQUEST_ALPHA_1
            }
        });
        let err_peek = handle_access_projection(
            &mfa.authority,
            &mfa.onboarding,
            &mfa.entry,
            &mfa.access_queue,
            &app1_ctx,
            &peek_req,
        )
        .expect_err("reading another applicant's request in SELF must fail 403");
        assert_eq!(err_peek.status, 403);

        // Applicant cannot read QUEUE view -> 403 FORBIDDEN
        let queue_req = json!({
            "request_id": "req-app-queue",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "view": "QUEUE" }
        });
        let err_queue = handle_access_projection(
            &mfa.authority,
            &mfa.onboarding,
            &mfa.entry,
            &mfa.access_queue,
            &app1_ctx,
            &queue_req,
        )
        .expect_err("applicant QUEUE read must fail 403");
        assert_eq!(err_queue.status, 403);

        // Foreign owner on proj-alpha -> 404 NOT_FOUND
        let foreign_ctx = make_ctx("subj-dev25-foreign", now);
        let err_foreign = handle_access_projection(
            &mfa.authority,
            &mfa.onboarding,
            &mfa.entry,
            &mfa.access_queue,
            &foreign_ctx,
            &queue_req,
        )
        .expect_err("foreign tenant probe must fail 404");
        assert_eq!(err_foreign.status, 404);

        // Bootstrap session -> 403 FORBIDDEN
        let mut boot_ctx = make_ctx("subj-dev25-owner", now);
        boot_ctx.session_purpose = "BOOTSTRAP_RESTRICTED";
        let err_boot = handle_access_projection(
            &mfa.authority,
            &mfa.onboarding,
            &mfa.entry,
            &mfa.access_queue,
            &boot_ctx,
            &queue_req,
        )
        .expect_err("bootstrap session must fail 403");
        assert_eq!(err_boot.status, 403);
    }

    #[test]
    fn attach_decision_status_merges_real_decision_without_overwriting_telegram_observation() {
        let mut mfa = seeded_state();
        let now = DEV30_SEED_TS_SECS + 300;

        // Transition SEED_REQUEST_ALPHA_1 to APPROVED with linked operation
        let sync = {
            let rec = mfa
                .access_queue
                .requests
                .get_mut(SEED_REQUEST_ALPHA_1)
                .expect("seeded alpha request");
            rec.version = 2;
            rec.state = AccessRequestState::Approved;
            rec.decision_reason = Some("Approved after verification".to_owned());
            rec.decided_by = Some("subj-dev25-owner".to_owned());
            rec.decided_at_secs = Some(now);
            rec.updated_at_secs = now;
            rec.overridden = true;
            entry_bridge::sync_decision_with_entry(
                &mut mfa.entry,
                &mut mfa.onboarding,
                rec,
                AccessDecision::Approve,
                true,
                "subj-dev25-owner",
                "Approved after verification",
                "corr-attach-1",
                now,
            )
        };
        if let Some(rec) = mfa.access_queue.requests.get_mut(SEED_REQUEST_ALPHA_1) {
            rec.last_operation_id = Some(sync.operation_id.clone());
        }

        let req_val = json!({
            "request_id": "req-onb-self",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "view": "SELF", "community_id": "comm-alpha" }
        });
        let mut envelope = json!({
            "request_id": "req-onb-self",
            "result": {
                "view": "SELF",
                "telegram_observation": "UNKNOWN",
                "self": {
                    "submission_id": "sub-dev30-seed-alpha-2",
                    "state": "SUBMITTED",
                    "grant_state": "NONE",
                    "decision_state": "NOT_ISSUED",
                    "membership_observation": "UNKNOWN",
                    "operation_state": "NONE"
                },
                "editor": null
            },
            "correlation_id": "corr-onb-1"
        });

        attach_decision_status_to_self_projection(
            &mfa.access_queue,
            &mfa.entry,
            SUBJECT_APPLICANT_2,
            &req_val,
            &mut envelope,
        );

        let res = &envelope["result"];
        assert_eq!(res["decision_request_id"], SEED_REQUEST_ALPHA_1);
        assert_eq!(res["decision_state"], "APPROVED");
        assert_eq!(res["decision_version"], 2);
        assert_eq!(res["decision_reason"], "Approved after verification");
        assert_eq!(res["decision_overridden"], true);
        assert_eq!(
            res["decision_next_step"],
            "APPROVED_AWAITING_STRICT_GUARD_JOIN_SYNC"
        );
        assert_eq!(res["decision_operation_id"], sync.operation_id);
        assert_eq!(res["decision_operation_state"], "QUEUED");
        assert_eq!(res["decision_telegram_observation"], "UNKNOWN");
        assert_eq!(res["decision_updated_at"], format_utc_rfc3339(now));
        assert_eq!(
            res["decision_history"].as_array().expect("history").len(),
            1
        );
        // Must NEVER overwrite existing telegram_observation or membership_observation
        assert_eq!(res["telegram_observation"], "UNKNOWN");
        assert_eq!(res["self"]["membership_observation"], "UNKNOWN");
        assert_eq!(res["self"]["grant_state"], "NONE");
        assert_eq!(res["self"]["decision_state"], "APPROVED");

        // EDITOR view must NOT be mutated by the SELF enrichment hook
        let mut editor_env = json!({
            "request_id": "req-onb-editor",
            "result": {
                "view": "EDITOR",
                "self": null,
                "editor": { "community_id": "comm-alpha" }
            },
            "correlation_id": "corr-onb-2"
        });
        attach_decision_status_to_self_projection(
            &mfa.access_queue,
            &mfa.entry,
            SUBJECT_APPLICANT_2,
            &req_val,
            &mut editor_env,
        );
        assert!(editor_env["result"].get("decision_state").is_none());
    }
}
