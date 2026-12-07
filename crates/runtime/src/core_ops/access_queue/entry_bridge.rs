//! DEV-30 Wave 2 (S8 ownership): Bridge between Decision Queue (`AccessRequestRecord`
//! decide/override) and DEV-29 Entry Control (`EntryControlState`, `STRICT`/`FLEXIBLE`
//! sync, `ModerationRestriction` lift for `ONBOARDING` cause only, `OnboardingReminder`
//! cancellation, and `EntryOperationRecord` ledger) without ever faking confirmed
//! Telegram membership from a local `APPROVED` decision alone.
//!
//! Initial Wave 1 seam stub scaffolded by S1; S8 owns full implementation in Wave 2.
#![allow(dead_code, unused_variables)]

use super::model::{AccessDecision, AccessRequestRecord};
use crate::core_ops::{
    entry::model::{
        EntryControlState, EntryOperationRecord, EntryOperationState, ObservationPresence,
    },
    onboarding::model::OnboardingState,
};
use serde_json::{Value, json};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct BridgeSyncResult {
    pub operation_id: String,
    pub operation_state: String,
    pub lifted_restriction_ids: Vec<String>,
    pub cancelled_reminder_count: usize,
    pub telegram_observation: String,
}

/// Synchronizes a committed `APPROVE` / `DECLINE` decision (initial or Owner override)
/// with `EntryControlState` and `OnboardingState` inside the same PostgreSQL UOW.
///
/// Guarantees:
/// - Records a durable `EntryOperationRecord` readable via `CR-10.operation.read.v1`.
/// - NEVER sets `telegram_observation = PRESENT` solely from local `APPROVED`.
#[allow(clippy::too_many_arguments)]
pub fn sync_decision_with_entry(
    entry: &mut EntryControlState,
    onboarding: &mut OnboardingState,
    record: &AccessRequestRecord,
    decision: AccessDecision,
    is_override: bool,
    actor_subject_id: &str,
    reason: &str,
    correlation_id: &str,
    now_secs: i64,
) -> BridgeSyncResult {
    let seq = entry.next_seq();
    let op_id = format!("op-access-{seq}");
    let command_id = if is_override {
        "CR-07.request.override.v1"
    } else {
        "CR-07.request.decide.v1"
    };
    let intent_id = if is_override {
        "ACCESS_OVERRIDE_SYNC"
    } else {
        "ACCESS_DECISION_SYNC"
    };
    let observed = observe_telegram_presence(
        entry,
        &record.tenant_id,
        &record.resource_id,
        &record.subject_id,
    );
    let obs_enum = match observed {
        "PRESENT" => ObservationPresence::Present,
        "ABSENT" => ObservationPresence::Absent,
        _ => ObservationPresence::Unknown,
    };
    entry.operations.insert(
        op_id.clone(),
        EntryOperationRecord {
            id: op_id.clone(),
            version: 1,
            created_at_secs: now_secs,
            updated_at_secs: now_secs,
            tenant_id: record.tenant_id.clone(),
            resource_id: record.resource_id.clone(),
            actor_id: actor_subject_id.to_owned(),
            intent_id: intent_id.to_owned(),
            command_id: command_id.to_owned(),
            decision_version: record.version,
            binding_epoch: 1,
            proof_id: None,
            cause_root_id: Some(record.id.clone()),
            deadline_secs: None,
            reason_code: None,
            state: EntryOperationState::Queued,
            dispatched_at_secs: None,
            observed_at_secs: now_secs,
            telegram_observation: obs_enum,
            local_decision_ref: Some(record.id.clone()),
            summary: format!("Queued {} for {}", decision.as_str(), record.id),
        },
    );
    BridgeSyncResult {
        operation_id: op_id,
        operation_state: EntryOperationState::Queued.as_str().to_owned(),
        lifted_restriction_ids: Vec::new(),
        cancelled_reminder_count: 0,
        telegram_observation: observed.to_owned(),
    }
}

/// Looks up the linked `EntryOperationRecord` summary for queue/detail/self projections.
pub fn lookup_linked_operation_summary(
    entry: &EntryControlState,
    operation_id: Option<&str>,
) -> Option<Value> {
    let op_id = operation_id?;
    let op = entry.operations.get(op_id)?;
    Some(json!({
        "operation_id": op.id,
        "state": op.state.as_str(),
        "reason_code": op.reason_code,
        "observed_at": super::format_utc_rfc3339(op.observed_at_secs),
    }))
}

/// Reads the authoritative Telegram membership observation strictly from `EntryControlState`
/// (NEVER inferring `PRESENT` from a local `APPROVED` decision).
pub fn observe_telegram_presence(
    entry: &EntryControlState,
    tenant_id: &str,
    resource_id: &str,
    subject_id: &str,
) -> &'static str {
    entry
        .latest_episode_for_subject(tenant_id, resource_id, subject_id)
        .map(|ep| ep.telegram_observation.as_str())
        .unwrap_or("UNKNOWN")
}
