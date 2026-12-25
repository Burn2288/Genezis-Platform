//! DEV-29 Wave 2 (S7 ownership): `FC-ENTRY-REMINDER` — Bounded `OnboardingReminder`,
//! rolling 24h UTC `ReminderSuppression` gate (`23:59 -> 00:01` UTC denied), `UNKNOWN`
//! delivery gate preservation, cancellation on completion/withdrawal/revocation, DM
//! fallback instruction, and 100/resource/minute dispatch cap.
//!
//! Security & domain invariants:
//! - Strictly rejects `BOOTSTRAP_RESTRICTED` sessions and cross-tenant resource access.
//! - Uses caller-supplied UTC timestamps (`at_utc_secs` / `payload.now_secs` / `ctx.now_secs`)
//!   only; zero ambient system clock calls.
//! - Rolling 24h suppression key `"{tenant_id}:{community_id}:{subject_id}:{notice_kind}"`
//!   applies across ALL episode routes and policy revisions; `UNKNOWN` delivery preserves
//!   `next_eligible_at_secs` (`preserved_on_unknown = true`) without rollback or auto-reissue.
//! - Cancellation mutates ONLY `Scheduled` reminders and NEVER alters already-`Admitted`
//!   reminders or suppression gates.
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains).

use super::{
    EntryContext, EntryOutcome, EntrySecurityReferencesInput, EntryWireScope, check_idempotency,
    ensure_not_bootstrap, format_utc_rfc3339, fresh_id, push_audit_event, push_event,
    record_commit_receipt, sha256_payload_hex, store_idempotency, wrap_ok,
    model::{
        EntryCapability, EntryControlState, EntryEpisodeRecord, EntryError, EntryLocalDecision, EntryOperationRecord, EntryOperationState,
        ObservationPresence, OnboardingReminderRecord, REMINDER_INITIAL_DUE_DELAY_SECS,
        REMINDER_RESOURCE_MINUTE_CAP, REMINDER_SUPPRESSION_WINDOW_SECS, ReminderDeliveryChannel,
        ReminderState, ReminderSuppressionRecord, is_valid_opaque_id,
    },
};
use crate::authority::model::AuthorityState;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const CMD_SCHEDULE_REMINDER: &str = "CR-04.entry.action.v1#SCHEDULE_REMINDER";
const CMD_EVALUATE_REMINDERS: &str = "CR-04.entry.action.v1#EVALUATE_REMINDERS";
const CMD_CANCEL_REMINDER: &str = "CR-04.entry.action.v1#CANCEL_REMINDER";
const DEFAULT_NOTICE_KIND: &str = "ONBOARDING_REMINDER";
const OP_CMD_SEND_DM: &str = "TG-REM.sendMessage.v1";
const OP_CMD_FALLBACK_INSTRUCTION: &str = "ENTRY.FallbackInstruction.v1";
const MAX_CANCEL_REASON_LEN: usize = 128;

// ============================================================================
// Wire Request Types
// ============================================================================

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ScheduleReminderInput {
    intent: String,
    resource_id: String,
    #[serde(default)]
    community_id: Option<String>,
    subject_id: String,
    #[serde(default)]
    notice_kind: Option<String>,
    #[serde(default)]
    episode_id: Option<String>,
    #[serde(default)]
    membership_id: Option<String>,
    #[serde(default)]
    first_received_at_secs: Option<i64>,
    #[serde(default)]
    episode_expiry_secs: Option<i64>,
    #[serde(default)]
    policy_deadline_secs: Option<i64>,
    #[serde(default)]
    dm_available: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ScheduleReminderRequest {
    request_id: String,
    scope: EntryWireScope,
    input: ScheduleReminderInput,
    #[serde(default)]
    idempotency_key: Option<String>,
    #[serde(default)]
    expected_version: Option<u64>,
    #[serde(default, rename = "security_references")]
    _security_references: Option<EntrySecurityReferencesInput>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct EvaluateRemindersInput {
    intent: String,
    resource_id: String,
    #[serde(default)]
    subject_id: Option<String>,
    #[serde(default)]
    at_utc_secs: Option<i64>,
    #[serde(default)]
    simulate_unknown_delivery: Option<bool>,
    #[serde(default)]
    dm_available: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct EvaluateRemindersRequest {
    request_id: String,
    scope: EntryWireScope,
    input: EvaluateRemindersInput,
    #[serde(default)]
    idempotency_key: Option<String>,
    #[serde(default)]
    expected_version: Option<u64>,
    #[serde(default, rename = "security_references")]
    _security_references: Option<EntrySecurityReferencesInput>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct CancelReminderInput {
    intent: String,
    reminder_id: String,
    reason: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CancelReminderRequest {
    request_id: String,
    scope: EntryWireScope,
    input: CancelReminderInput,
    #[serde(default)]
    idempotency_key: Option<String>,
    #[serde(default)]
    expected_version: Option<u64>,
    #[serde(default, rename = "security_references")]
    _security_references: Option<EntrySecurityReferencesInput>,
}

#[derive(Debug, Deserialize)]
struct TestingReminderTickPayload {
    #[serde(default)]
    tenant_id: Option<String>,
    resource_id: String,
    #[serde(default)]
    subject_id: Option<String>,
    #[serde(default)]
    now_secs: Option<i64>,
    #[serde(default)]
    at_utc_secs: Option<i64>,
    #[serde(default)]
    simulate_unknown_delivery: Option<bool>,
    #[serde(default)]
    dm_available: Option<bool>,
}

// ============================================================================
// Entity Schema Serializers & Helper Checks
// ============================================================================

/// Serializes strictly per `docs/d2/v2/schemas/onboarding_reminder.entity.schema.json`.
fn serialize_reminder_entity(r: &OnboardingReminderRecord) -> Value {
    json!({
        "id": r.id,
        "version": r.version,
        "created_at": format_utc_rfc3339(r.created_at_secs),
        "updated_at": format_utc_rfc3339(r.updated_at_secs),
        "tenant_id": r.tenant_id,
        "resource_id": r.resource_id,
        "subject_id": r.subject_id,
        "membership_id": r.membership_id,
        "entry_generation": r.entry_generation,
        "policy_revision": r.policy_revision,
        "next_due_at": format_utc_rfc3339(r.next_due_at_secs),
        "deadline": format_utc_rfc3339(r.deadline_secs),
        "last_admitted_at": r.last_admitted_at_secs.map(format_utc_rfc3339),
        "operation_id": r.operation_id,
        "state": r.state.as_str(),
    })
}

/// Serializes strictly per `docs/d2/v2/schemas/reminder_suppression.entity.schema.json`.
fn serialize_suppression_entity(s: &ReminderSuppressionRecord) -> Value {
    json!({
        "id": s.id,
        "version": s.version,
        "created_at": format_utc_rfc3339(s.created_at_secs),
        "updated_at": format_utc_rfc3339(s.updated_at_secs),
        "tenant_id": s.tenant_id,
        "community_id": s.community_id,
        "subject_id": s.subject_id,
        "last_accepted_at": format_utc_rfc3339(s.last_accepted_at_secs),
        "next_eligible_at": format_utc_rfc3339(s.next_eligible_at_secs),
        "operation_id": s.operation_id,
    })
}

fn is_valid_reason_text(reason: &str) -> bool {
    let trimmed = reason.trim();
    let len = trimmed.chars().count();
    len >= 1
        && len <= MAX_CANCEL_REASON_LEN
        && !trimmed.chars().any(char::is_control)
        && !trimmed.contains('<')
        && !trimmed.contains('>')
}

fn has_reminder_manage_capability(
    entry: &EntryControlState,
    tenant_id: &str,
    subject_id: &str,
) -> bool {
    entry.has_entry_capability(tenant_id, subject_id, EntryCapability::EntryManage)
        || entry.has_entry_capability(tenant_id, subject_id, EntryCapability::OperationManage)
}

// ============================================================================
// Shared Due Evaluation & Rolling 24h Suppression Engine
// ============================================================================

struct EvaluationSummary {
    mutated: bool,
    evaluated_count: usize,
    admitted_ids: Vec<String>,
    expired_ids: Vec<String>,
    suppressed_ids: Vec<String>,
    deferred_cap_ids: Vec<String>,
    not_due_ids: Vec<String>,
    operation_ids: Vec<String>,
    decisions: Vec<Value>,
}

pub(super) fn completion_open(ep: &EntryEpisodeRecord) -> bool {
    matches!(ep.local_decision, EntryLocalDecision::Pending | EntryLocalDecision::FallbackRequired)
        && matches!(ep.submission_state.as_deref(), None | Some("IN_PROGRESS"))
}

pub(super) fn reminder_window(ep: &EntryEpisodeRecord) -> (i64, i64) {
    let due = ep.created_at_secs.saturating_add(REMINDER_INITIAL_DUE_DELAY_SECS);
    let end = due.saturating_add(REMINDER_SUPPRESSION_WINDOW_SECS);
    (due, ep.submission_ttl_expires_at_secs.map_or(end, |ttl| ttl.min(end)))
}

#[allow(clippy::too_many_arguments)]
fn evaluate_due_reminders_internal(
    entry: &mut EntryControlState,
    tenant_id: &str,
    resource_id: &str,
    subject_filter: Option<&str>,
    actor_subject_id: &str,
    correlation_id: &str,
    eval_now_secs: i64,
    simulate_unknown_delivery: bool,
    dm_available_override: Option<bool>,
) -> EvaluationSummary {
    // Collect deterministic candidate order: (next_due_at_secs, created_at_secs, id).
    let mut candidates: Vec<(i64, i64, String)> = entry
        .reminders
        .values()
        .filter(|r| {
            r.tenant_id == tenant_id
                && r.resource_id == resource_id
                && r.state == ReminderState::Scheduled
                && match subject_filter {
                    Some(sid) => r.subject_id == sid,
                    None => true,
                }
        })
        .map(|r| (r.next_due_at_secs, r.created_at_secs, r.id.clone()))
        .collect();
    candidates.sort();

    let mut summary = EvaluationSummary {
        mutated: false,
        evaluated_count: candidates.len(),
        admitted_ids: Vec::new(),
        expired_ids: Vec::new(),
        suppressed_ids: Vec::new(),
        deferred_cap_ids: Vec::new(),
        not_due_ids: Vec::new(),
        operation_ids: Vec::new(),
        decisions: Vec::new(),
    };

    for (_, _, rem_id) in candidates {
        let Some(snapshot) = entry.reminders.get(&rem_id).cloned() else {
            continue;
        };

        // Recheck the current attempt before admitting even a previously scheduled notice.
        let project = tenant_id.starts_with("ft-project-");
        let current = entry.latest_episode_for_subject(tenant_id, resource_id, &snapshot.subject_id)
            .filter(|ep| ep.community_id == snapshot.community_id
                && ep.episode_id == snapshot.episode_id
                && ep.entry_generation == snapshot.entry_generation);
        let expired = project && (eval_now_secs >= snapshot.deadline_secs
            || current.is_some_and(|ep| ep.submission_state.as_deref() == Some("EXPIRED")
                || eval_now_secs >= reminder_window(ep).1));
        if expired || eval_now_secs > snapshot.deadline_secs {
            if let Some(rem) = entry.reminders.get_mut(&rem_id) {
                rem.state = ReminderState::Expired;
                rem.version = rem.version.saturating_add(1);
                rem.updated_at_secs = eval_now_secs;
            }
            summary.mutated = true;
            summary.expired_ids.push(rem_id.clone());
            summary.decisions.push(json!({
                "reminder_id": rem_id,
                "subject_id": snapshot.subject_id,
                "outcome": "EXPIRED",
                "state": ReminderState::Expired.as_str(),
                "reason_code": "REMINDER_DEADLINE_EXCEEDED",
                "deadline": format_utc_rfc3339(snapshot.deadline_secs),
            }));
            continue;
        }

        if project && !current.is_some_and(completion_open) {
            if let Some(rem) = entry.reminders.get_mut(&rem_id) {
                rem.state = ReminderState::Cancelled;
                rem.cancel_reason = Some("ENTRY_ATTEMPT_CLOSED".into());
                rem.version = rem.version.saturating_add(1);
                rem.updated_at_secs = eval_now_secs;
            }
            summary.mutated = true;
            summary.decisions.push(json!({
                "reminder_id": rem_id, "outcome": "CANCELLED",
                "reason_code": "ENTRY_ATTEMPT_CLOSED"
            }));
            continue;
        }

        // 2. Not yet due (`now_secs < next_due_at_secs`): keep Scheduled untouched.
        if eval_now_secs < snapshot.next_due_at_secs {
            summary.not_due_ids.push(rem_id.clone());
            summary.decisions.push(json!({
                "reminder_id": rem_id,
                "subject_id": snapshot.subject_id,
                "outcome": "NOT_DUE",
                "state": ReminderState::Scheduled.as_str(),
                "reason_code": "NOT_YET_DUE",
                "next_due_at": format_utc_rfc3339(snapshot.next_due_at_secs),
            }));
            continue;
        }

        // 3. Per-resource minute bucket cap (`100 / resource / minute`).
        let bucket_key = EntryControlState::minute_bucket_key(&snapshot.resource_id, eval_now_secs);
        let current_bucket_count = entry
            .minute_dispatch_counts
            .get(&bucket_key)
            .copied()
            .unwrap_or(0);
        if current_bucket_count >= REMINDER_RESOURCE_MINUTE_CAP {
            summary.deferred_cap_ids.push(rem_id.clone());
            summary.decisions.push(json!({
                "reminder_id": rem_id,
                "subject_id": snapshot.subject_id,
                "outcome": "DEFERRED",
                "state": ReminderState::Scheduled.as_str(),
                "reason_code": "CAP_100_PER_MINUTE_REACHED",
                "minute_bucket": bucket_key,
                "minute_bucket_count": current_bucket_count,
            }));
            continue;
        }

        // 4. Rolling 24h UTC suppression gate across ALL episode routes & policy revisions.
        let supp_key = EntryControlState::suppression_key(
            &snapshot.tenant_id,
            &snapshot.community_id,
            &snapshot.subject_id,
            &snapshot.notice_kind,
        );
        if let Some(existing_supp) = entry.suppressions.get(&supp_key) {
            if existing_supp.next_eligible_at_secs > eval_now_secs {
                summary.suppressed_ids.push(rem_id.clone());
                summary.decisions.push(json!({
                    "reminder_id": rem_id,
                    "subject_id": snapshot.subject_id,
                    "outcome": "DENIED",
                    "state": ReminderState::Scheduled.as_str(),
                    "reason_code": "SUPPRESSED_24H",
                    "next_eligible_at": format_utc_rfc3339(existing_supp.next_eligible_at_secs),
                    "preserved_on_unknown": existing_supp.preserved_on_unknown,
                    "suppression": serialize_suppression_entity(existing_supp),
                }));
                continue;
            }
        }

        // 5. Eligible! Atomically admit reminder, advance suppression gate (+86400s),
        //    increment minute bucket, and emit durable EntryOperationRecord.
        let effective_dm_available = dm_available_override.unwrap_or(snapshot.dm_available);
        let effective_channel = if effective_dm_available {
            ReminderDeliveryChannel::Dm
        } else {
            ReminderDeliveryChannel::FallbackInstruction
        };

        let op_id = fresh_id(entry, "op-rem");
        let (op_command_id, op_intent_id, op_summary) = if effective_dm_available {
            (
                OP_CMD_SEND_DM,
                format!("sendMessage:{rem_id}"),
                format!(
                    "Onboarding reminder sendMessage for subject {} on resource {}",
                    snapshot.subject_id, snapshot.resource_id
                ),
            )
        } else {
            (
                OP_CMD_FALLBACK_INSTRUCTION,
                format!("FallbackInstruction:{rem_id}"),
                format!(
                    "DM unavailable; emitted FallbackInstruction for subject {} on resource {}",
                    snapshot.subject_id, snapshot.resource_id
                ),
            )
        };

        let (op_state, op_reason_code) = if simulate_unknown_delivery {
            (
                EntryOperationState::Unknown,
                Some("REMINDER_DELIVERY_UNKNOWN".to_owned()),
            )
        } else if effective_dm_available {
            (
                EntryOperationState::Queued,
                Some("REMINDER_ADMITTED_DM".to_owned()),
            )
        } else {
            (
                EntryOperationState::Queued,
                Some("REMINDER_FALLBACK_INSTRUCTION".to_owned()),
            )
        };

        let next_eligible_at_secs = eval_now_secs.saturating_add(REMINDER_SUPPRESSION_WINDOW_SECS);
        let suppression_snapshot = if entry.suppressions.contains_key(&supp_key) {
            let supp = entry
                .suppressions
                .get_mut(&supp_key)
                .expect("suppression key checked");
            supp.version = supp.version.saturating_add(1);
            supp.updated_at_secs = eval_now_secs;
            supp.last_accepted_at_secs = eval_now_secs;
            supp.next_eligible_at_secs = next_eligible_at_secs;
            supp.operation_id = op_id.clone();
            supp.preserved_on_unknown = simulate_unknown_delivery;
            supp.clone()
        } else {
            let supp_id = fresh_id(entry, "supp");
            let new_supp = ReminderSuppressionRecord {
                id: supp_id,
                version: 1,
                created_at_secs: eval_now_secs,
                updated_at_secs: eval_now_secs,
                tenant_id: snapshot.tenant_id.clone(),
                community_id: snapshot.community_id.clone(),
                subject_id: snapshot.subject_id.clone(),
                notice_kind: snapshot.notice_kind.clone(),
                last_accepted_at_secs: eval_now_secs,
                next_eligible_at_secs,
                operation_id: op_id.clone(),
                preserved_on_unknown: simulate_unknown_delivery,
            };
            entry.suppressions.insert(supp_key, new_supp.clone());
            new_supp
        };

        let updated_reminder = {
            let rem = entry
                .reminders
                .get_mut(&rem_id)
                .expect("reminder key checked");
            rem.state = ReminderState::Admitted;
            rem.version = rem.version.saturating_add(1);
            rem.updated_at_secs = eval_now_secs;
            rem.last_admitted_at_secs = Some(eval_now_secs);
            rem.operation_id = Some(op_id.clone());
            rem.dm_available = effective_dm_available;
            rem.delivery_channel = effective_channel;
            rem.clone()
        };

        let bucket_entry = entry.minute_dispatch_counts.entry(bucket_key).or_insert(0);
        *bucket_entry = bucket_entry.saturating_add(1);

        let op_record = EntryOperationRecord {
            id: op_id.clone(),
            version: 1,
            created_at_secs: eval_now_secs,
            updated_at_secs: eval_now_secs,
            tenant_id: snapshot.tenant_id.clone(),
            resource_id: snapshot.resource_id.clone(),
            actor_id: actor_subject_id.to_owned(),
            intent_id: op_intent_id,
            command_id: op_command_id.to_owned(),
            decision_version: updated_reminder.version,
            binding_epoch: 1,
            proof_id: None,
            cause_root_id: Some(rem_id.clone()),
            deadline_secs: Some(snapshot.deadline_secs),
            reason_code: op_reason_code.clone(),
            state: op_state,
            dispatched_at_secs: Some(eval_now_secs),
            observed_at_secs: eval_now_secs,
            telegram_observation: ObservationPresence::Unknown,
            local_decision_ref: Some(snapshot.episode_id.clone()),
            summary: op_summary,
        };
        entry.operations.insert(op_id.clone(), op_record);

        let audit_id = fresh_id(entry, "aud-entry");
        entry.audit_events.push(super::model::EntryAuditEvent {
            audit_id,
            command_id: "dev29.reminder.admit.v1".to_owned(),
            actor_subject_id: actor_subject_id.to_owned(),
            tenant_id: snapshot.tenant_id.clone(),
            target_id: rem_id.clone(),
            outcome: if simulate_unknown_delivery {
                "ADMITTED_UNKNOWN".to_owned()
            } else {
                "ADMITTED".to_owned()
            },
            correlation_id: correlation_id.to_owned(),
            recorded_at_secs: eval_now_secs,
        });

        summary.mutated = true;
        summary.admitted_ids.push(rem_id.clone());
        summary.operation_ids.push(op_id.clone());
        summary.decisions.push(json!({
            "reminder_id": rem_id,
            "subject_id": snapshot.subject_id,
            "outcome": "ADMITTED",
            "state": ReminderState::Admitted.as_str(),
            "delivery_channel": effective_channel.as_str(),
            "dm_available": effective_dm_available,
            "operation_id": op_id,
            "operation_command_id": op_command_id,
            "operation_state": op_state.as_str(),
            "reason_code": op_reason_code,
            "preserved_on_unknown": suppression_snapshot.preserved_on_unknown,
            "next_eligible_at": format_utc_rfc3339(suppression_snapshot.next_eligible_at_secs),
            "reminder": serialize_reminder_entity(&updated_reminder),
            "suppression": serialize_suppression_entity(&suppression_snapshot),
        }));
    }

    summary
}

// ============================================================================
// Public Contract & Testing Handlers (Exact Signatures Preserved)
// ============================================================================

/// Handles `CR-04.entry.action.v1` (`intent: "SCHEDULE_REMINDER"`).
pub fn handle_schedule_reminder(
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

    let req: ScheduleReminderRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| EntryError::invalid_request("SCHEDULE_REMINDER_REQUEST_INVALID"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(EntryError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }
    if req.input.intent != "SCHEDULE_REMINDER" {
        return Err(EntryError::invalid_request_field(
            "INTENT_MISMATCH",
            "input.intent",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.input.resource_id) {
        return Err(EntryError::invalid_request_field(
            "RESOURCE_ID_INVALID",
            "input.resource_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.input.subject_id) {
        return Err(EntryError::invalid_request_field(
            "SUBJECT_ID_INVALID",
            "input.subject_id",
            "FORMAT",
        ));
    }

    let idempotency_key = req
        .idempotency_key
        .as_deref()
        .or(ctx.idempotency_key)
        .filter(|k| is_valid_opaque_id(k))
        .ok_or_else(|| {
            EntryError::invalid_request_field(
                "IDEMPOTENCY_KEY_REQUIRED",
                "idempotency_key",
                "REQUIRED",
            )
        })?
        .to_owned();

    let expected_version = req
        .expected_version
        .or(ctx.expected_version)
        .filter(|&v| v >= 1)
        .ok_or_else(|| {
            EntryError::invalid_request_field(
                "EXPECTED_VERSION_REQUIRED",
                "expected_version",
                "RANGE",
            )
        })?;

    let (tenant_id, scope_resource_id) = req.scope.require_tenant_scope()?;
    if let Some(ref srid) = scope_resource_id {
        if srid != &req.input.resource_id {
            return Err(EntryError::invalid_request_field(
                "SCOPE_RESOURCE_MISMATCH",
                "scope.resource_id",
                "FORMAT",
            ));
        }
    }

    // Check idempotency BEFORE mutating state.
    let payload_digest = sha256_payload_hex(
        CMD_SCHEDULE_REMINDER,
        &json!({
            "tenant_id": tenant_id,
            "expected_version": expected_version,
            "input": &req.input,
        }),
    );
    if let Some(stored) = check_idempotency(
        entry,
        CMD_SCHEDULE_REMINDER,
        ctx.subject_id,
        &idempotency_key,
        &payload_digest,
    )? {
        return Ok(EntryOutcome::read_only(wrap_ok(
            &req.request_id,
            stored,
            ctx.correlation_id,
        )));
    }

    let Some(res_meta) = entry.resource_meta.get(&req.input.resource_id).cloned() else {
        return Err(EntryError::not_found("RESOURCE_NOT_FOUND"));
    };
    if res_meta.tenant_id != tenant_id {
        return Err(EntryError::not_found("RESOURCE_NOT_FOUND"));
    }

    if !has_reminder_manage_capability(entry, &tenant_id, ctx.subject_id) {
        return Err(EntryError::forbidden("REMINDER_MANAGE_CAPABILITY_REQUIRED"));
    }

    let policy_opt = entry.policies.get(&req.input.resource_id).cloned();
    if let Some(ref pol) = policy_opt {
        if pol.tenant_id != tenant_id {
            return Err(EntryError::not_found("POLICY_NOT_FOUND"));
        }
        if expected_version != pol.version {
            return Err(EntryError::version_conflict("POLICY_VERSION_CONFLICT"));
        }
    } else if expected_version != 1 {
        return Err(EntryError::version_conflict("REMINDER_VERSION_CONFLICT"));
    }

    let community_id = match req.input.community_id.as_deref() {
        Some(cid) => {
            if !is_valid_opaque_id(cid) {
                return Err(EntryError::invalid_request_field(
                    "COMMUNITY_ID_INVALID",
                    "input.community_id",
                    "FORMAT",
                ));
            }
            if let Some(ref meta_cid) = res_meta.community_id {
                if meta_cid != cid {
                    return Err(EntryError::not_found("COMMUNITY_RESOURCE_MISMATCH"));
                }
            }
            cid.to_owned()
        }
        None => res_meta
            .community_id
            .clone()
            .or_else(|| policy_opt.as_ref().map(|p| p.community_id.clone()))
            .ok_or_else(|| {
                EntryError::invalid_request_field(
                    "COMMUNITY_ID_REQUIRED",
                    "input.community_id",
                    "REQUIRED",
                )
            })?,
    };

    let project = tenant_id.starts_with("ft-project-");
    let notice_kind = match req.input.notice_kind.as_deref() {
        _ if project => "ONB_REM".to_owned(),
        Some(nk) => {
            if !is_valid_opaque_id(nk) {
                return Err(EntryError::invalid_request_field(
                    "NOTICE_KIND_INVALID",
                    "input.notice_kind",
                    "FORMAT",
                ));
            }
            nk.to_owned()
        }
        None => DEFAULT_NOTICE_KIND.to_owned(),
    };

    let linked_episode = match req.input.episode_id.as_deref() {
        Some(ep_id) => {
            if !is_valid_opaque_id(ep_id) {
                return Err(EntryError::invalid_request_field(
                    "EPISODE_ID_INVALID",
                    "input.episode_id",
                    "FORMAT",
                ));
            }
            match entry.episodes.get(ep_id).cloned() {
                Some(ep) => {
                    if ep.tenant_id != tenant_id
                        || ep.resource_id != req.input.resource_id
                        || ep.subject_id != req.input.subject_id
                    {
                        return Err(EntryError::not_found("EPISODE_NOT_FOUND"));
                    }
                    Some(ep)
                }
                None => None,
            }
        }
        None => entry
            .latest_episode_for_subject(&tenant_id, &req.input.resource_id, &req.input.subject_id)
            .cloned(),
    };

    let episode_id = req
        .input
        .episode_id
        .clone()
        .or_else(|| linked_episode.as_ref().map(|e| e.episode_id.clone()))
        .unwrap_or_else(|| format!("ep-{}-{}", req.input.resource_id, req.input.subject_id));
    let entry_generation = linked_episode
        .as_ref()
        .map(|e| e.entry_generation)
        .unwrap_or(1);
    let policy_revision = policy_opt
        .as_ref()
        .map(|p| p.policy_revision)
        .or_else(|| linked_episode.as_ref().map(|e| e.frozen_policy_revision))
        .unwrap_or(1);
    let membership_id = match req.input.membership_id.as_deref() {
        Some(mid) => {
            if !is_valid_opaque_id(mid) {
                return Err(EntryError::invalid_request_field(
                    "MEMBERSHIP_ID_INVALID",
                    "input.membership_id",
                    "FORMAT",
                ));
            }
            mid.to_owned()
        }
        None => format!("mem-{}", req.input.subject_id),
    };

    if project {
        let ep = linked_episode.as_ref().ok_or_else(|| EntryError::not_found("EPISODE_NOT_FOUND"))?;
        if policy_opt.is_none() || ep.community_id != community_id
            || entry.latest_episode_for_subject(&tenant_id, &ep.resource_id, &ep.subject_id) != Some(ep)
            || !completion_open(ep)
        {
            return Err(EntryError::version_conflict("ENTRY_ATTEMPT_CLOSED"));
        }
        if req.input.first_received_at_secs.is_some() || req.input.episode_expiry_secs.is_some()
            || req.input.policy_deadline_secs.is_some()
        {
            return Err(EntryError::invalid_request("REMINDER_SERVER_TIME_REQUIRED"));
        }
        let (due, end) = reminder_window(ep);
        if ctx.now_secs.max(due) >= end {
            return Err(EntryError::version_conflict("REMINDER_WINDOW_CLOSED"));
        }
        if entry.reminders.values().any(|r| r.tenant_id == tenant_id && r.resource_id == ep.resource_id
            && r.episode_id == episode_id && r.entry_generation == entry_generation
            && r.state == ReminderState::Scheduled)
        {
            return Err(EntryError::version_conflict("REMINDER_ALREADY_SCHEDULED"));
        }
    }

    let first_received_at_secs = req
        .input
        .first_received_at_secs
        .or_else(|| linked_episode.as_ref().map(|e| e.created_at_secs))
        .unwrap_or(ctx.now_secs);
    let next_due_at_secs = first_received_at_secs.saturating_add(REMINDER_INITIAL_DUE_DELAY_SECS);
    let mut deadline_secs = next_due_at_secs.saturating_add(REMINDER_SUPPRESSION_WINDOW_SECS);
    let episode_expiry = req
        .input
        .episode_expiry_secs
        .or_else(|| linked_episode.as_ref().and_then(|e| e.submission_ttl_expires_at_secs));
    if let Some(ep_exp) = episode_expiry {
        if ep_exp < deadline_secs {
            deadline_secs = ep_exp;
        }
    }
    if let Some(pol_dl) = req.input.policy_deadline_secs {
        if pol_dl < deadline_secs {
            deadline_secs = pol_dl;
        }
    }

    let dm_available = req.input.dm_available.unwrap_or(true);
    let delivery_channel = if dm_available {
        ReminderDeliveryChannel::Dm
    } else {
        ReminderDeliveryChannel::FallbackInstruction
    };

    let reminder_id = fresh_id(entry, "rem");
    let record = OnboardingReminderRecord {
        id: reminder_id.clone(),
        version: 1,
        created_at_secs: ctx.now_secs,
        updated_at_secs: ctx.now_secs,
        tenant_id: tenant_id.clone(),
        community_id,
        resource_id: req.input.resource_id.clone(),
        subject_id: req.input.subject_id.clone(),
        membership_id,
        episode_id,
        entry_generation,
        policy_revision,
        notice_kind,
        first_received_at_secs,
        next_due_at_secs,
        deadline_secs,
        last_admitted_at_secs: None,
        operation_id: None,
        delivery_channel,
        dm_available,
        state: ReminderState::Scheduled,
        cancel_reason: None,
    };

    entry.reminders.insert(reminder_id.clone(), record.clone());

    let result = json!({
        "reminder_id": reminder_id,
        "version": record.version,
        "state": record.state.as_str(),
        "next_due_at": format_utc_rfc3339(record.next_due_at_secs),
        "deadline": format_utc_rfc3339(record.deadline_secs),
        "delivery_channel": record.delivery_channel.as_str(),
        "dm_available": record.dm_available,
        "reminder": serialize_reminder_entity(&record),
    });

    store_idempotency(
        entry,
        CMD_SCHEDULE_REMINDER,
        ctx.subject_id,
        &idempotency_key,
        payload_digest,
        result.clone(),
        ctx.now_secs,
    );
    record_commit_receipt(
        entry,
        CMD_SCHEDULE_REMINDER,
        ctx,
        &tenant_id,
        &reminder_id,
        record.version,
    );
    push_audit_event(
        entry,
        ctx,
        "dev29.reminder.schedule.v1",
        &tenant_id,
        &reminder_id,
        ReminderState::Scheduled.as_str(),
    );
    push_event(
        entry,
        "INT-ENTRY-REMINDER-SCHEDULED-v1",
        &tenant_id,
        &req.input.resource_id,
        &reminder_id,
        ctx,
        json!({
            "reminder_id": reminder_id,
            "subject_id": record.subject_id,
            "notice_kind": record.notice_kind,
            "next_due_at": format_utc_rfc3339(record.next_due_at_secs),
            "deadline": format_utc_rfc3339(record.deadline_secs),
            "delivery_channel": record.delivery_channel.as_str(),
        }),
    );

    Ok(EntryOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

/// Handles `CR-04.entry.action.v1` (`intent: "EVALUATE_REMINDERS"`).
pub fn handle_evaluate_reminders(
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

    let req: EvaluateRemindersRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| EntryError::invalid_request("EVALUATE_REMINDERS_REQUEST_INVALID"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(EntryError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }
    if req.input.intent != "EVALUATE_REMINDERS" {
        return Err(EntryError::invalid_request_field(
            "INTENT_MISMATCH",
            "input.intent",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.input.resource_id) {
        return Err(EntryError::invalid_request_field(
            "RESOURCE_ID_INVALID",
            "input.resource_id",
            "FORMAT",
        ));
    }
    if let Some(ref sid) = req.input.subject_id {
        if !is_valid_opaque_id(sid) {
            return Err(EntryError::invalid_request_field(
                "SUBJECT_ID_INVALID",
                "input.subject_id",
                "FORMAT",
            ));
        }
    }

    let (tenant_id, scope_resource_id) = req.scope.require_tenant_scope()?;
    if let Some(ref srid) = scope_resource_id {
        if srid != &req.input.resource_id {
            return Err(EntryError::invalid_request_field(
                "SCOPE_RESOURCE_MISMATCH",
                "scope.resource_id",
                "FORMAT",
            ));
        }
    }

    let idempotency_key_opt = req
        .idempotency_key
        .as_deref()
        .or(ctx.idempotency_key)
        .map(str::to_owned);
    if let Some(ref key) = idempotency_key_opt {
        if !is_valid_opaque_id(key) {
            return Err(EntryError::invalid_request_field(
                "IDEMPOTENCY_KEY_INVALID",
                "idempotency_key",
                "FORMAT",
            ));
        }
    }
    let _ = req.expected_version;

    let payload_digest = sha256_payload_hex(
        CMD_EVALUATE_REMINDERS,
        &json!({
            "tenant_id": tenant_id,
            "input": &req.input,
        }),
    );
    if let Some(ref key) = idempotency_key_opt {
        if let Some(stored) = check_idempotency(
            entry,
            CMD_EVALUATE_REMINDERS,
            ctx.subject_id,
            key,
            &payload_digest,
        )? {
            return Ok(EntryOutcome::read_only(wrap_ok(
                &req.request_id,
                stored,
                ctx.correlation_id,
            )));
        }
    }

    let Some(res_meta) = entry.resource_meta.get(&req.input.resource_id) else {
        return Err(EntryError::not_found("RESOURCE_NOT_FOUND"));
    };
    if res_meta.tenant_id != tenant_id {
        return Err(EntryError::not_found("RESOURCE_NOT_FOUND"));
    }

    if !has_reminder_manage_capability(entry, &tenant_id, ctx.subject_id) {
        return Err(EntryError::forbidden("REMINDER_MANAGE_CAPABILITY_REQUIRED"));
    }

    if tenant_id.starts_with("ft-project-") && (req.input.subject_id.is_none()
        || req.input.at_utc_secs.is_some() || req.input.simulate_unknown_delivery.is_some()
        || req.input.dm_available.is_some())
    {
        return Err(EntryError::invalid_request("REMINDER_SUBJECT_AND_SERVER_TIME_REQUIRED"));
    }
    let eval_now_secs = req.input.at_utc_secs.unwrap_or(ctx.now_secs);
    let summary = evaluate_due_reminders_internal(
        entry,
        &tenant_id,
        &req.input.resource_id,
        req.input.subject_id.as_deref(),
        ctx.subject_id,
        ctx.correlation_id,
        eval_now_secs,
        req.input.simulate_unknown_delivery.unwrap_or(false),
        req.input.dm_available,
    );

    let bucket_key = EntryControlState::minute_bucket_key(&req.input.resource_id, eval_now_secs);
    let minute_bucket_count = entry
        .minute_dispatch_counts
        .get(&bucket_key)
        .copied()
        .unwrap_or(0);

    let result = json!({
        "resource_id": req.input.resource_id,
        "evaluated_at": format_utc_rfc3339(eval_now_secs),
        "evaluated_count": summary.evaluated_count,
        "admitted_count": summary.admitted_ids.len(),
        "expired_count": summary.expired_ids.len(),
        "suppressed_count": summary.suppressed_ids.len(),
        "deferred_cap_count": summary.deferred_cap_ids.len(),
        "not_due_count": summary.not_due_ids.len(),
        "admitted_ids": summary.admitted_ids,
        "expired_ids": summary.expired_ids,
        "suppressed_ids": summary.suppressed_ids,
        "deferred_cap_ids": summary.deferred_cap_ids,
        "operation_ids": summary.operation_ids,
        "minute_bucket": bucket_key,
        "minute_bucket_count": minute_bucket_count,
        "minute_bucket_cap": REMINDER_RESOURCE_MINUTE_CAP,
        "decisions": summary.decisions,
    });

    if let Some(ref key) = idempotency_key_opt {
        store_idempotency(
            entry,
            CMD_EVALUATE_REMINDERS,
            ctx.subject_id,
            key,
            payload_digest,
            result.clone(),
            ctx.now_secs,
        );
    }

    if summary.mutated {
        Ok(EntryOutcome::mutated(wrap_ok(
            &req.request_id,
            result,
            ctx.correlation_id,
        )))
    } else {
        Ok(EntryOutcome::read_only(wrap_ok(
            &req.request_id,
            result,
            ctx.correlation_id,
        )))
    }
}

/// Handles `CR-04.entry.action.v1` (`intent: "CANCEL_REMINDER"`).
/// Cancels ONLY `Scheduled` reminders (`-> Cancelled`); NEVER retroactively alters
/// already-`Admitted` records or suppression gates.
pub fn handle_cancel_reminder(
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

    let req: CancelReminderRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| EntryError::invalid_request("CANCEL_REMINDER_REQUEST_INVALID"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(EntryError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }
    if req.input.intent != "CANCEL_REMINDER" {
        return Err(EntryError::invalid_request_field(
            "INTENT_MISMATCH",
            "input.intent",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.input.reminder_id) {
        return Err(EntryError::invalid_request_field(
            "REMINDER_ID_INVALID",
            "input.reminder_id",
            "FORMAT",
        ));
    }
    if !is_valid_reason_text(&req.input.reason) {
        return Err(EntryError::invalid_request_field(
            "CANCEL_REASON_INVALID",
            "input.reason",
            "FORMAT",
        ));
    }

    let (tenant_id, scope_resource_id) = req.scope.require_tenant_scope()?;

    let idempotency_key_opt = req
        .idempotency_key
        .as_deref()
        .or(ctx.idempotency_key)
        .map(str::to_owned);
    if let Some(ref key) = idempotency_key_opt {
        if !is_valid_opaque_id(key) {
            return Err(EntryError::invalid_request_field(
                "IDEMPOTENCY_KEY_INVALID",
                "idempotency_key",
                "FORMAT",
            ));
        }
    }
    let expected_version_opt = req.expected_version.or(ctx.expected_version);
    if let Some(ev) = expected_version_opt {
        if ev < 1 {
            return Err(EntryError::invalid_request_field(
                "EXPECTED_VERSION_INVALID",
                "expected_version",
                "RANGE",
            ));
        }
    }

    let payload_digest = sha256_payload_hex(
        CMD_CANCEL_REMINDER,
        &json!({
            "tenant_id": tenant_id,
            "expected_version": expected_version_opt,
            "input": &req.input,
        }),
    );
    if let Some(ref key) = idempotency_key_opt {
        if let Some(stored) = check_idempotency(
            entry,
            CMD_CANCEL_REMINDER,
            ctx.subject_id,
            key,
            &payload_digest,
        )? {
            return Ok(EntryOutcome::read_only(wrap_ok(
                &req.request_id,
                stored,
                ctx.correlation_id,
            )));
        }
    }

    let Some(existing) = entry.reminders.get(&req.input.reminder_id).cloned() else {
        return Err(EntryError::not_found("REMINDER_NOT_FOUND"));
    };
    if existing.tenant_id != tenant_id {
        return Err(EntryError::not_found("REMINDER_NOT_FOUND"));
    }
    if let Some(ref srid) = scope_resource_id {
        if srid != &existing.resource_id {
            return Err(EntryError::not_found("REMINDER_NOT_FOUND"));
        }
    }

    let can_manage = has_reminder_manage_capability(entry, &tenant_id, ctx.subject_id);
    let can_cancel_own = existing.subject_id == ctx.subject_id
        && entry.has_entry_capability(&tenant_id, ctx.subject_id, EntryCapability::OperationSelf);
    if !can_manage && !can_cancel_own {
        return Err(EntryError::forbidden("REMINDER_CANCEL_FORBIDDEN"));
    }

    if let Some(ev) = expected_version_opt {
        if ev != existing.version {
            return Err(EntryError::version_conflict("REMINDER_VERSION_CONFLICT"));
        }
    }

    match existing.state {
        ReminderState::Scheduled => {}
        ReminderState::Admitted => {
            return Err(EntryError::invalid_state("REMINDER_ALREADY_ADMITTED"));
        }
        ReminderState::Cancelled => {
            return Err(EntryError::invalid_state("REMINDER_ALREADY_CANCELLED"));
        }
        ReminderState::Expired => {
            return Err(EntryError::invalid_state("REMINDER_EXPIRED"));
        }
    }

    let clean_reason = req.input.reason.trim().to_owned();
    let updated = {
        let rem = entry
            .reminders
            .get_mut(&req.input.reminder_id)
            .expect("reminder checked");
        rem.state = ReminderState::Cancelled;
        rem.version = rem.version.saturating_add(1);
        rem.updated_at_secs = ctx.now_secs;
        rem.cancel_reason = Some(clean_reason.clone());
        rem.clone()
    };

    let result = json!({
        "reminder_id": updated.id,
        "version": updated.version,
        "state": updated.state.as_str(),
        "cancel_reason": updated.cancel_reason,
        "reminder": serialize_reminder_entity(&updated),
    });

    if let Some(ref key) = idempotency_key_opt {
        store_idempotency(
            entry,
            CMD_CANCEL_REMINDER,
            ctx.subject_id,
            key,
            payload_digest,
            result.clone(),
            ctx.now_secs,
        );
    }
    record_commit_receipt(
        entry,
        CMD_CANCEL_REMINDER,
        ctx,
        &tenant_id,
        &updated.id,
        updated.version,
    );
    push_audit_event(
        entry,
        ctx,
        "dev29.reminder.cancel.v1",
        &tenant_id,
        &updated.id,
        ReminderState::Cancelled.as_str(),
    );
    push_event(
        entry,
        "INT-ENTRY-REMINDER-CANCELLED-v1",
        &tenant_id,
        &updated.resource_id,
        &updated.id,
        ctx,
        json!({
            "reminder_id": updated.id,
            "subject_id": updated.subject_id,
            "cancel_reason": clean_reason,
        }),
    );

    Ok(EntryOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

/// Handles `POST /v2/testing/entry-event` (`kind: "REMINDER_TICK"`).
pub fn handle_testing_reminder_tick(
    entry: &mut EntryControlState,
    payload: &Value,
    now_secs: i64,
) -> Result<Value, EntryError> {
    let parsed: TestingReminderTickPayload = serde_json::from_value(payload.clone())
        .map_err(|_| EntryError::invalid_request("REMINDER_TICK_PAYLOAD_INVALID"))?;

    if !is_valid_opaque_id(&parsed.resource_id) {
        return Err(EntryError::invalid_request_field(
            "RESOURCE_ID_INVALID",
            "resource_id",
            "FORMAT",
        ));
    }
    if let Some(ref sid) = parsed.subject_id {
        if !is_valid_opaque_id(sid) {
            return Err(EntryError::invalid_request_field(
                "SUBJECT_ID_INVALID",
                "subject_id",
                "FORMAT",
            ));
        }
    }

    let Some(res_meta) = entry.resource_meta.get(&parsed.resource_id).cloned() else {
        return Err(EntryError::not_found("RESOURCE_NOT_FOUND"));
    };
    if let Some(ref req_tid) = parsed.tenant_id {
        if req_tid != &res_meta.tenant_id {
            return Err(EntryError::not_found("RESOURCE_NOT_FOUND"));
        }
    }

    let eval_now_secs = parsed.now_secs.or(parsed.at_utc_secs).unwrap_or(now_secs);
    let summary = evaluate_due_reminders_internal(
        entry,
        &res_meta.tenant_id,
        &parsed.resource_id,
        parsed.subject_id.as_deref(),
        "system:reminder-tick",
        "corr-testing-reminder-tick",
        eval_now_secs,
        parsed.simulate_unknown_delivery.unwrap_or(false),
        parsed.dm_available,
    );

    let bucket_key = EntryControlState::minute_bucket_key(&parsed.resource_id, eval_now_secs);
    let minute_bucket_count = entry
        .minute_dispatch_counts
        .get(&bucket_key)
        .copied()
        .unwrap_or(0);

    Ok(json!({
        "kind": "REMINDER_TICK",
        "tenant_id": res_meta.tenant_id,
        "resource_id": parsed.resource_id,
        "evaluated_at": format_utc_rfc3339(eval_now_secs),
        "evaluated_count": summary.evaluated_count,
        "admitted_count": summary.admitted_ids.len(),
        "expired_count": summary.expired_ids.len(),
        "suppressed_count": summary.suppressed_ids.len(),
        "deferred_cap_count": summary.deferred_cap_ids.len(),
        "not_due_count": summary.not_due_ids.len(),
        "admitted_ids": summary.admitted_ids,
        "expired_ids": summary.expired_ids,
        "suppressed_ids": summary.suppressed_ids,
        "deferred_cap_ids": summary.deferred_cap_ids,
        "operation_ids": summary.operation_ids,
        "minute_bucket": bucket_key,
        "minute_bucket_count": minute_bucket_count,
        "minute_bucket_cap": REMINDER_RESOURCE_MINUTE_CAP,
        "decisions": summary.decisions,
    }))
}

/// Shared cancellation helper invoked by `flexible::handle_complete_flexible_onboarding`
/// (and revocation/withdrawal flows) to cancel unsent `Scheduled` reminders cleanly
/// WITHOUT retroactively altering already-`Admitted` records or suppression gates.
pub fn cancel_scheduled_reminders_for_subject(
    entry: &mut EntryControlState,
    tenant_id: &str,
    resource_id: &str,
    subject_id: &str,
    reason: &str,
    now_secs: i64,
) -> usize {
    let clean_reason = if reason.trim().is_empty() {
        "ONBOARDING_COMPLETED".to_owned()
    } else {
        reason.trim().to_owned()
    };

    let mut cancelled = 0usize;
    for rem in entry.reminders.values_mut() {
        if rem.tenant_id == tenant_id
            && rem.resource_id == resource_id
            && rem.subject_id == subject_id
            && rem.state == ReminderState::Scheduled
        {
            rem.state = ReminderState::Cancelled;
            rem.version = rem.version.saturating_add(1);
            rem.updated_at_secs = now_secs;
            rem.cancel_reason = Some(clean_reason.clone());
            cancelled += 1;
        }
    }
    cancelled
}

// ============================================================================
// Unit Tests (`FC-ENTRY-REMINDER` / `C06`)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core_ops::{
        entry::model::{DEV29_SEED_TS_SECS, RESOURCE_ALPHA_PRIMARY, seed_dev29_fixtures},
        management_ops::ManagementOpsState,
        onboarding::model::OnboardingState,
    };
    use std::collections::BTreeSet;

    fn make_ctx(subject_id: &'static str, now_secs: i64) -> EntryContext<'static> {
        EntryContext {
            subject_id,
            session_id: "sess-rem-test",
            session_purpose: "STANDARD",
            session_expires_at_secs: now_secs + 3600,
            audience_bot_id: "bot-dev25-alpha",
            locale: "ru",
            correlation_id: "corr-rem-test",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }

    fn seeded_entry(now_secs: i64) -> EntryControlState {
        let mut entry = EntryControlState::default();
        let mut mgmt = ManagementOpsState::default();
        let mut onboarding = OnboardingState::default();
        seed_dev29_fixtures(&mut entry, &mut mgmt, &mut onboarding, now_secs);
        entry
    }

    fn schedule_req(
        req_id: &str,
        idem_key: &str,
        subject_id: &str,
        first_received_at_secs: i64,
        episode_expiry_secs: Option<i64>,
        policy_deadline_secs: Option<i64>,
        dm_available: bool,
        episode_id: &str,
    ) -> Value {
        let mut input = json!({
            "intent": "SCHEDULE_REMINDER",
            "resource_id": RESOURCE_ALPHA_PRIMARY,
            "community_id": "comm-alpha",
            "subject_id": subject_id,
            "notice_kind": DEFAULT_NOTICE_KIND,
            "episode_id": episode_id,
            "first_received_at_secs": first_received_at_secs,
            "dm_available": dm_available,
        });
        if let Some(ep) = episode_expiry_secs {
            input["episode_expiry_secs"] = json!(ep);
        }
        if let Some(pd) = policy_deadline_secs {
            input["policy_deadline_secs"] = json!(pd);
        }
        json!({
            "request_id": req_id,
            "scope": {
                "kind": "TENANT",
                "tenant_id": "proj-alpha",
                "resource_id": RESOURCE_ALPHA_PRIMARY,
            },
            "idempotency_key": idem_key,
            "expected_version": 1,
            "input": input,
        })
    }

    #[test]
    fn project_reminder_stops_at_shortened_completion_deadline() {
        let mut entry = EntryControlState::default();
        let ep = EntryEpisodeRecord {
            episode_id: "ep1".into(), tenant_id: "ft-project-test".into(),
            resource_id: "group".into(), subject_id: "member".into(),
            submission_ttl_expires_at_secs: Some(4000), ..Default::default()
        };
        assert_eq!(reminder_window(&ep), (3600, 4000));
        entry.reminders.insert("r".into(), OnboardingReminderRecord {
            id: "r".into(), tenant_id: ep.tenant_id.clone(), episode_id: ep.episode_id.clone(),
            resource_id: ep.resource_id.clone(), subject_id: ep.subject_id.clone(),
            next_due_at_secs: 3600, deadline_secs: 90000, ..Default::default()
        });
        entry.episodes.insert(ep.episode_id.clone(), ep);
        let result = evaluate_due_reminders_internal(&mut entry, "ft-project-test", "group",
            Some("member"), "owner", "test", 4000, false, None);
        assert_eq!(result.expired_ids, ["r"]);
        assert_eq!(entry.reminders["r"].state, ReminderState::Expired);
        assert!(entry.operations.is_empty() && entry.suppressions.is_empty());
    }

    #[test]
    fn schedule_reminder_computes_1h_due_and_min_deadline_and_expires_past_deadline() {
        let authority = AuthorityState::default();
        let t0 = DEV29_SEED_TS_SECS;
        let mut entry = seeded_entry(t0);
        let ctx = make_ctx("subj-dev25-owner", t0);

        // Policy deadline (t0 + 7200) is smaller than episode expiry (t0 + 20000) and due + 86400
        let req = schedule_req(
            "req-sched-1",
            "idem-sched-1",
            "subj-dev25-applicant",
            t0,
            Some(t0 + 20_000),
            Some(t0 + 7_200),
            true,
            "ep-bound-1",
        );
        let out = handle_schedule_reminder(&authority, &mut entry, &ctx, &req)
            .expect("schedule reminder succeeds");
        assert!(out.mutated);

        let rem_id = out.envelope["result"]["reminder_id"]
            .as_str()
            .expect("rem id")
            .to_owned();
        let rem = &entry.reminders[&rem_id];
        assert_eq!(rem.next_due_at_secs, t0 + 3_600);
        assert_eq!(rem.deadline_secs, t0 + 7_200);
        assert_eq!(rem.state, ReminderState::Scheduled);

        // Verify strict onboarding_reminder.entity.schema.json keys (15 keys, zero extras)
        let rem_obj = out.envelope["result"]["reminder"]
            .as_object()
            .expect("reminder entity");
        let expected_keys: BTreeSet<&str> = [
            "id",
            "version",
            "created_at",
            "updated_at",
            "tenant_id",
            "resource_id",
            "subject_id",
            "membership_id",
            "entry_generation",
            "policy_revision",
            "next_due_at",
            "deadline",
            "last_admitted_at",
            "operation_id",
            "state",
        ]
        .into_iter()
        .collect();
        let actual_keys: BTreeSet<&str> = rem_obj.keys().map(String::as_str).collect();
        assert_eq!(actual_keys, expected_keys);

        // Idempotent replay returns identical ACK without creating a second reminder
        let replay = handle_schedule_reminder(&authority, &mut entry, &ctx, &req)
            .expect("idempotent replay");
        assert!(!replay.mutated);
        assert_eq!(replay.envelope["result"]["reminder_id"], rem_id);
        assert_eq!(entry.reminders.len(), 1);

        // Tick before 1h due -> NOT_DUE, stays Scheduled
        let early_tick = handle_testing_reminder_tick(
            &mut entry,
            &json!({
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "subject_id": "subj-dev25-applicant",
                "now_secs": t0 + 1_800,
            }),
            t0 + 1_800,
        )
        .expect("early tick");
        assert_eq!(early_tick["not_due_count"], 1);
        assert_eq!(early_tick["admitted_count"], 0);
        assert_eq!(entry.reminders[&rem_id].state, ReminderState::Scheduled);

        // Tick past deadline (t0 + 7201) -> transitions Scheduled -> Expired, zero ops/suppressions
        let late_tick = handle_testing_reminder_tick(
            &mut entry,
            &json!({
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "subject_id": "subj-dev25-applicant",
                "now_secs": t0 + 7_201,
            }),
            t0 + 7_201,
        )
        .expect("late tick");
        assert_eq!(late_tick["expired_count"], 1);
        assert_eq!(late_tick["admitted_count"], 0);
        assert_eq!(entry.reminders[&rem_id].state, ReminderState::Expired);
        assert!(entry.operations.is_empty());
        assert!(entry.suppressions.is_empty());

        // Unauthorized caller (applicant lacks EntryManage/OperationManage) -> 403 FORBIDDEN
        let unauth_ctx = make_ctx("subj-dev25-applicant", t0);
        let unauth_req = schedule_req(
            "req-sched-unauth",
            "idem-sched-unauth",
            "subj-dev25-applicant",
            t0,
            None,
            None,
            true,
            "ep-unauth",
        );
        let err = handle_schedule_reminder(&authority, &mut entry, &unauth_ctx, &unauth_req)
            .expect_err("unauthorized caller must fail");
        assert_eq!(err.status, 403);
    }

    #[test]
    fn rolling_24h_utc_suppression_denies_23_59_to_00_01_and_allows_after_86400() {
        let authority = AuthorityState::default();
        // 2026-12-07T22:59:00Z -> due at 2026-12-07T23:59:00Z
        let first_received_1 = 1_796_684_340i64;
        let ts_23_59 = first_received_1 + 3_600; // 2026-12-07T23:59:00Z
        let ts_00_01_next_day = ts_23_59 + 120; // 2026-12-08T00:01:00Z
        let ts_after_24h = ts_23_59 + 86_400; // 2026-12-08T23:59:00Z

        let mut entry = seeded_entry(first_received_1);
        let ctx = make_ctx("subj-dev25-owner", first_received_1);

        // Schedule reminder 1 due at 23:59:00Z
        let req1 = schedule_req(
            "req-r1",
            "idem-r1",
            "subj-dev25-applicant",
            first_received_1,
            None,
            None,
            true,
            "ep-route-a",
        );
        let out1 = handle_schedule_reminder(&authority, &mut entry, &ctx, &req1)
            .expect("schedule r1");
        let rem1_id = out1.envelope["result"]["reminder_id"]
            .as_str()
            .expect("rem1")
            .to_owned();

        // Admit reminder 1 at 2026-12-07T23:59:00Z
        let tick1 = handle_testing_reminder_tick(
            &mut entry,
            &json!({
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "subject_id": "subj-dev25-applicant",
                "now_secs": ts_23_59,
            }),
            ts_23_59,
        )
        .expect("tick at 23:59Z");
        assert_eq!(tick1["admitted_count"], 1);
        assert_eq!(entry.reminders[&rem1_id].state, ReminderState::Admitted);
        assert_eq!(entry.operations.len(), 1);

        let supp_key = EntryControlState::suppression_key(
            "proj-alpha",
            "comm-alpha",
            "subj-dev25-applicant",
            DEFAULT_NOTICE_KIND,
        );
        let supp = &entry.suppressions[&supp_key];
        assert_eq!(supp.last_accepted_at_secs, ts_23_59);
        assert_eq!(supp.next_eligible_at_secs, ts_after_24h);
        assert_eq!(supp.version, 1);

        // Schedule reminder 2 on a DIFFERENT episode & bumped policy revision, due at 00:01:00Z next UTC day
        entry
            .policies
            .get_mut(RESOURCE_ALPHA_PRIMARY)
            .expect("policy")
            .policy_revision = 2;
        let req2 = schedule_req(
            "req-r2",
            "idem-r2",
            "subj-dev25-applicant",
            ts_00_01_next_day - 3_600,
            None,
            Some(ts_after_24h + 3_600),
            true,
            "ep-route-b-reentry",
        );
        let out2 = handle_schedule_reminder(&authority, &mut entry, &ctx, &req2)
            .expect("schedule r2");
        let rem2_id = out2.envelope["result"]["reminder_id"]
            .as_str()
            .expect("rem2")
            .to_owned();

        // Tick at 00:01:00Z next calendar UTC day -> MUST BE DENIED (SUPPRESSED_24H)!
        let tick_00_01 = handle_testing_reminder_tick(
            &mut entry,
            &json!({
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "subject_id": "subj-dev25-applicant",
                "now_secs": ts_00_01_next_day,
            }),
            ts_00_01_next_day,
        )
        .expect("tick at 00:01Z");
        assert_eq!(tick_00_01["admitted_count"], 0);
        assert_eq!(tick_00_01["suppressed_count"], 1);
        assert_eq!(tick_00_01["decisions"][0]["reason_code"], "SUPPRESSED_24H");
        assert_eq!(entry.reminders[&rem2_id].state, ReminderState::Scheduled);
        assert_eq!(entry.operations.len(), 1);

        // Tick at exact rolling 24h boundary (2026-12-08T23:59:00Z) -> ADMITTED!
        let tick_after = handle_testing_reminder_tick(
            &mut entry,
            &json!({
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "subject_id": "subj-dev25-applicant",
                "now_secs": ts_after_24h,
            }),
            ts_after_24h,
        )
        .expect("tick after 24h");
        assert_eq!(tick_after["admitted_count"], 1);
        assert_eq!(entry.reminders[&rem2_id].state, ReminderState::Admitted);
        assert_eq!(entry.operations.len(), 2);
        assert_eq!(entry.suppressions[&supp_key].version, 2);
        assert_eq!(
            entry.suppressions[&supp_key].next_eligible_at_secs,
            ts_after_24h + 86_400
        );
    }

    #[test]
    fn unknown_delivery_preserves_suppression_gate_and_never_auto_reissues() {
        let authority = AuthorityState::default();
        let t0 = DEV29_SEED_TS_SECS;
        let mut entry = seeded_entry(t0);
        let ctx = make_ctx("subj-dev25-owner", t0);

        let req1 = schedule_req(
            "req-unk-1",
            "idem-unk-1",
            "subj-dev25-applicant",
            t0,
            None,
            None,
            true,
            "ep-unk-1",
        );
        let out1 = handle_schedule_reminder(&authority, &mut entry, &ctx, &req1)
            .expect("schedule unknown test");
        let rem1_id = out1.envelope["result"]["reminder_id"]
            .as_str()
            .expect("rem1")
            .to_owned();

        let due_ts = t0 + 3_600;
        let tick_unk = handle_testing_reminder_tick(
            &mut entry,
            &json!({
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "subject_id": "subj-dev25-applicant",
                "now_secs": due_ts,
                "simulate_unknown_delivery": true,
            }),
            due_ts,
        )
        .expect("unknown tick");
        assert_eq!(tick_unk["admitted_count"], 1);
        assert_eq!(tick_unk["decisions"][0]["operation_state"], "UNKNOWN");
        assert_eq!(tick_unk["decisions"][0]["preserved_on_unknown"], true);

        let op_id = tick_unk["operation_ids"][0]
            .as_str()
            .expect("op id")
            .to_owned();
        assert_eq!(entry.operations[&op_id].state, EntryOperationState::Unknown);
        assert_eq!(entry.reminders[&rem1_id].state, ReminderState::Admitted);

        let supp_key = EntryControlState::suppression_key(
            "proj-alpha",
            "comm-alpha",
            "subj-dev25-applicant",
            DEFAULT_NOTICE_KIND,
        );
        assert!(entry.suppressions[&supp_key].preserved_on_unknown);
        assert_eq!(
            entry.suppressions[&supp_key].next_eligible_at_secs,
            due_ts + 86_400
        );

        // Subsequent tick does NOT auto-reissue
        let repeat_tick = handle_testing_reminder_tick(
            &mut entry,
            &json!({
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "subject_id": "subj-dev25-applicant",
                "now_secs": due_ts + 60,
            }),
            due_ts + 60,
        )
        .expect("repeat tick");
        assert_eq!(repeat_tick["evaluated_count"], 0);
        assert_eq!(entry.operations.len(), 1);

        // Even if another reminder is scheduled within 24h, preserved gate STILL denies it
        let req2 = schedule_req(
            "req-unk-2",
            "idem-unk-2",
            "subj-dev25-applicant",
            due_ts,
            None,
            None,
            true,
            "ep-unk-2",
        );
        handle_schedule_reminder(&authority, &mut entry, &ctx, &req2).expect("schedule r2");
        let blocked_tick = handle_testing_reminder_tick(
            &mut entry,
            &json!({
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "subject_id": "subj-dev25-applicant",
                "now_secs": due_ts + 3_600,
            }),
            due_ts + 3_600,
        )
        .expect("blocked tick");
        assert_eq!(blocked_tick["admitted_count"], 0);
        assert_eq!(blocked_tick["suppressed_count"], 1);
        assert_eq!(blocked_tick["decisions"][0]["preserved_on_unknown"], true);
        assert_eq!(entry.operations.len(), 1);
    }

    #[test]
    fn cancellation_cancels_scheduled_only_and_preserves_admitted_and_suppression() {
        let authority = AuthorityState::default();
        let t0 = DEV29_SEED_TS_SECS;
        let mut entry = seeded_entry(t0);
        let ctx = make_ctx("subj-dev25-owner", t0);

        // Schedule & admit reminder 1
        let req1 = schedule_req(
            "req-c1",
            "idem-c1",
            "subj-dev25-applicant",
            t0,
            None,
            None,
            true,
            "ep-c1",
        );
        let rem1_id = handle_schedule_reminder(&authority, &mut entry, &ctx, &req1)
            .expect("sched c1")
            .envelope["result"]["reminder_id"]
            .as_str()
            .expect("r1")
            .to_owned();
        handle_testing_reminder_tick(
            &mut entry,
            &json!({
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "subject_id": "subj-dev25-applicant",
                "now_secs": t0 + 3_600,
            }),
            t0 + 3_600,
        )
        .expect("admit r1");

        // Schedule reminders 2 & 3 (still Scheduled)
        let req2 = schedule_req(
            "req-c2",
            "idem-c2",
            "subj-dev25-applicant",
            t0 + 4_000,
            None,
            None,
            true,
            "ep-c2",
        );
        let rem2_id = handle_schedule_reminder(&authority, &mut entry, &ctx, &req2)
            .expect("sched c2")
            .envelope["result"]["reminder_id"]
            .as_str()
            .expect("r2")
            .to_owned();
        let req3 = schedule_req(
            "req-c3",
            "idem-c3",
            "subj-dev25-applicant",
            t0 + 4_100,
            None,
            None,
            true,
            "ep-c3",
        );
        let rem3_id = handle_schedule_reminder(&authority, &mut entry, &ctx, &req3)
            .expect("sched c3")
            .envelope["result"]["reminder_id"]
            .as_str()
            .expect("r3")
            .to_owned();

        let supp_key = EntryControlState::suppression_key(
            "proj-alpha",
            "comm-alpha",
            "subj-dev25-applicant",
            DEFAULT_NOTICE_KIND,
        );
        let supp_before = entry.suppressions[&supp_key].clone();

        // Trying to cancel already-Admitted reminder via contract fails 409 INVALID_STATE
        let cancel_admitted = json!({
            "request_id": "req-cancel-adm",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha", "resource_id": RESOURCE_ALPHA_PRIMARY },
            "idempotency_key": "idem-cancel-adm",
            "expected_version": entry.reminders[&rem1_id].version,
            "input": {
                "intent": "CANCEL_REMINDER",
                "reminder_id": rem1_id,
                "reason": "WITHDRAWN",
            }
        });
        let err = handle_cancel_reminder(&authority, &mut entry, &ctx, &cancel_admitted)
            .expect_err("admitted reminder cannot be cancelled");
        assert_eq!(err.status, 409);
        assert_eq!(err.detail_code, "REMINDER_ALREADY_ADMITTED");

        // Cancel reminder 2 via contract
        let cancel_req = json!({
            "request_id": "req-cancel-2",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha", "resource_id": RESOURCE_ALPHA_PRIMARY },
            "idempotency_key": "idem-cancel-2",
            "expected_version": 1,
            "input": {
                "intent": "CANCEL_REMINDER",
                "reminder_id": rem2_id,
                "reason": "WITHDRAWN_BY_USER",
            }
        });
        let cancel_out = handle_cancel_reminder(&authority, &mut entry, &ctx, &cancel_req)
            .expect("cancel scheduled reminder");
        assert_eq!(cancel_out.envelope["result"]["state"], "CANCELLED");
        assert_eq!(
            entry.reminders[&rem2_id].cancel_reason.as_deref(),
            Some("WITHDRAWN_BY_USER")
        );

        // Bulk cancel remaining Scheduled reminders on completion -> cancels ONLY rem3, leaves rem1 Admitted
        let bulk_cancelled = cancel_scheduled_reminders_for_subject(
            &mut entry,
            "proj-alpha",
            RESOURCE_ALPHA_PRIMARY,
            "subj-dev25-applicant",
            "ONBOARDING_COMPLETED",
            t0 + 5_000,
        );
        assert_eq!(bulk_cancelled, 1);
        assert_eq!(entry.reminders[&rem1_id].state, ReminderState::Admitted);
        assert_eq!(entry.reminders[&rem2_id].state, ReminderState::Cancelled);
        assert_eq!(entry.reminders[&rem3_id].state, ReminderState::Cancelled);
        assert_eq!(entry.suppressions[&supp_key], supp_before);
    }

    #[test]
    fn dm_unavailable_emits_fallback_instruction_operation() {
        let authority = AuthorityState::default();
        let t0 = DEV29_SEED_TS_SECS;
        let mut entry = seeded_entry(t0);
        let ctx = make_ctx("subj-dev25-owner", t0);

        let req = schedule_req(
            "req-fb-1",
            "idem-fb-1",
            "subj-dev25-applicant",
            t0,
            None,
            None,
            false, // dm_available = false
            "ep-fb-1",
        );
        let out = handle_schedule_reminder(&authority, &mut entry, &ctx, &req)
            .expect("schedule fallback reminder");
        assert_eq!(
            out.envelope["result"]["delivery_channel"],
            "FALLBACK_INSTRUCTION"
        );

        let eval_req = json!({
            "request_id": "req-eval-fb",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha", "resource_id": RESOURCE_ALPHA_PRIMARY },
            "idempotency_key": "idem-eval-fb",
            "input": {
                "intent": "EVALUATE_REMINDERS",
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "subject_id": "subj-dev25-applicant",
                "at_utc_secs": t0 + 3_600,
            }
        });
        let eval_out = handle_evaluate_reminders(&authority, &mut entry, &ctx, &eval_req)
            .expect("evaluate fallback reminder");
        assert_eq!(eval_out.envelope["result"]["admitted_count"], 1);
        assert_eq!(
            eval_out.envelope["result"]["decisions"][0]["delivery_channel"],
            "FALLBACK_INSTRUCTION"
        );
        let op_id = eval_out.envelope["result"]["operation_ids"][0]
            .as_str()
            .expect("op id");
        assert_eq!(entry.operations[op_id].command_id, OP_CMD_FALLBACK_INSTRUCTION);
    }

    #[test]
    fn minute_cap_defers_101st_reminder_and_admits_in_next_minute() {
        let authority = AuthorityState::default();
        let t0 = DEV29_SEED_TS_SECS;
        let mut entry = seeded_entry(t0);
        let ctx = make_ctx("subj-dev25-owner", t0);

        for i in 0..101u64 {
            let req = schedule_req(
                &format!("req-cap-{i}"),
                &format!("idem-cap-{i}"),
                &format!("subj-cap-{i:03}"),
                t0,
                None,
                None,
                true,
                &format!("ep-cap-{i:03}"),
            );
            handle_schedule_reminder(&authority, &mut entry, &ctx, &req)
                .expect("schedule cap reminder");
        }

        let due_ts = t0 + 3_600;
        let tick1 = handle_testing_reminder_tick(
            &mut entry,
            &json!({
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "now_secs": due_ts,
            }),
            due_ts,
        )
        .expect("cap tick 1");
        assert_eq!(tick1["admitted_count"], 100);
        assert_eq!(tick1["deferred_cap_count"], 1);
        assert_eq!(tick1["minute_bucket_count"], 100);
        assert_eq!(entry.operations.len(), 100);

        let deferred_id = tick1["deferred_cap_ids"][0]
            .as_str()
            .expect("deferred id")
            .to_owned();
        assert_eq!(entry.reminders[&deferred_id].state, ReminderState::Scheduled);

        // Next UTC minute bucket (+60s) admits the 101st reminder cleanly
        let tick2 = handle_testing_reminder_tick(
            &mut entry,
            &json!({
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "now_secs": due_ts + 60,
            }),
            due_ts + 60,
        )
        .expect("cap tick 2");
        assert_eq!(tick2["admitted_count"], 1);
        assert_eq!(tick2["deferred_cap_count"], 0);
        assert_eq!(entry.reminders[&deferred_id].state, ReminderState::Admitted);
        assert_eq!(entry.operations.len(), 101);
    }
}
