//! DEV-30 Wave 2 (S8): Authoritative bridge between Decision Queue
//! (`AccessRequestRecord` decide/override) and DEV-29 Entry Control
//! (`EntryControlState`, `STRICT`/`FLEXIBLE` episode & guard query sync,
//! `ModerationRestriction` lift strictly for `ONBOARDING` cause,
//! `OnboardingReminder` cancellation, and durable `EntryOperationRecord` ledger).
//!
//! Security & domain invariants:
//! - Local `APPROVE` NEVER fabricates `ObservationPresence::Present`; Telegram
//!   membership observation remains strictly derived from `EntryControlState`.
//! - `APPROVE` lifts ONLY `RestrictionCause::Onboarding` restrictions in `IN_FORCE`
//!   and NEVER modifies independent `MANUAL` / `SPAM` / `ABUSE` sanctions.
//! - `APPROVE` cancels ONLY unsent `ReminderState::Scheduled` reminders and NEVER
//!   alters `ADMITTED` reminder history or rolling 24h suppression gates.
//! - Expired or terminal `GuardQueryRecord` entries stay strictly immutable.
//! - Owner overrides never retroactively rewrite prior `CONFIRMED`/dispatched
//!   operations; only an unsent `QUEUED` prior decision operation is cancelled.
//! - Uses caller-supplied UTC `now_secs` only; Rust 1.85.0 (edition 2024) clean
//!   (zero let-chains, zero `gen` identifiers, zero ambient clocks).

use super::model::{AccessDecision, AccessRequestRecord};
use crate::core_ops::{
    entry::{
        model::{
            EntryAuditEvent, EntryControlState, EntryLocalDecision, EntryOperationRecord,
            EntryOperationState, GuardQueryState, ObservationPresence, RestrictionCause,
            RestrictionState,
        },
        reminder as entry_reminder,
    },
    onboarding::model::{OnboardingState, SubmissionState},
};
use serde_json::{Value, json};

const MAX_SUMMARY_REASON_CHARS: usize = 160;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct BridgeSyncResult {
    pub operation_id: String,
    pub operation_state: String,
    pub lifted_restriction_ids: Vec<String>,
    pub cancelled_reminder_count: usize,
    pub telegram_observation: String,
}

fn sanitize_summary_reason(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "none".to_owned();
    }
    trimmed
        .chars()
        .filter(|c| !c.is_control() && *c != '<' && *c != '>')
        .take(MAX_SUMMARY_REASON_CHARS)
        .collect()
}

fn resolve_episode_id(entry: &EntryControlState, record: &AccessRequestRecord) -> Option<String> {
    if let Some(ref explicit_ep_id) = record.episode_id {
        if let Some(ep) = entry.episodes.get(explicit_ep_id) {
            if ep.tenant_id == record.tenant_id
                && ep.resource_id == record.resource_id
                && ep.subject_id == record.subject_id
            {
                return Some(ep.episode_id.clone());
            }
        }
    }
    entry
        .latest_episode_for_subject(&record.tenant_id, &record.resource_id, &record.subject_id)
        .map(|ep| ep.episode_id.clone())
}

fn resolve_guard_query_id(
    entry: &EntryControlState,
    record: &AccessRequestRecord,
    linked_episode_id: Option<&str>,
) -> Option<String> {
    if let Some(ref explicit_qid) = record.guard_query_id {
        if let Some(q) = entry.guard_queries.get(explicit_qid) {
            if q.tenant_id == record.tenant_id
                && q.resource_id == record.resource_id
                && q.subject_id == record.subject_id
            {
                return Some(q.query_id.clone());
            }
        }
    }
    if let Some(ep_id) = linked_episode_id {
        if let Some(q) = entry.active_guard_query_for_episode(ep_id) {
            if q.tenant_id == record.tenant_id
                && q.resource_id == record.resource_id
                && q.subject_id == record.subject_id
            {
                return Some(q.query_id.clone());
            }
        }
    }
    entry
        .guard_queries
        .values()
        .filter(|q| {
            q.tenant_id == record.tenant_id
                && q.resource_id == record.resource_id
                && q.subject_id == record.subject_id
        })
        .max_by_key(|q| (q.created_at_secs, q.query_id.as_str()))
        .map(|q| q.query_id.clone())
}

/// Synchronizes a committed `APPROVE` / `DECLINE` decision (initial or Owner override)
/// with `EntryControlState` and `OnboardingState` inside the same PostgreSQL UOW.
///
/// Guarantees:
/// - Updates linked `EntryEpisodeRecord.local_decision` while preserving `telegram_observation`.
/// - Syncs active/queued non-expired `GuardQueryRecord` (leaving expired/terminal queries intact).
/// - On `APPROVE`, lifts ONLY `ONBOARDING` restrictions in `IN_FORCE` (preserving `MANUAL`/`SPAM`/`ABUSE`)
///   and cancels unsent `SCHEDULED` reminders.
/// - On `is_override`, cancels only an unsent `QUEUED` prior decision operation without rewriting
///   prior confirmed or dispatched operations.
/// - Records a durable `EntryOperationRecord` readable via `CR-10.operation.read.v1`.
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
    // 1. Inspect linked episode & active entry policy BEFORE mutation.
    let linked_episode_id = resolve_episode_id(entry, record);
    let obs_enum = match linked_episode_id
        .as_deref()
        .and_then(|eid| entry.episodes.get(eid))
    {
        Some(ep) => ep.telegram_observation,
        None => match observe_telegram_presence(
            entry,
            &record.tenant_id,
            &record.resource_id,
            &record.subject_id,
        ) {
            "PRESENT" => ObservationPresence::Present,
            "ABSENT" => ObservationPresence::Absent,
            _ => ObservationPresence::Unknown,
        },
    };

    let (policy_mode_label, binding_epoch) = match entry.policies.get(&record.resource_id) {
        Some(pol) if pol.tenant_id == record.tenant_id => {
            (pol.mode.as_str(), pol.policy_revision.max(1))
        }
        _ => (
            record.entry_mode.as_deref().unwrap_or("STRICT"),
            1u64,
        ),
    };

    // 2. Allocate durable operation ID for this decision / override sync.
    let op_seq = entry.next_seq();
    let op_id = format!("op-access-{op_seq}");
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
    let reason_code = if is_override {
        "ACCESS_OVERRIDE_QUEUED"
    } else {
        "ACCESS_DECISION_QUEUED"
    };

    // 3. On Owner override, cancel ONLY an unsent QUEUED prior decision operation
    //    (NEVER retroactively rewrite prior confirmed, dispatched, or terminal operations).
    if is_override {
        if let Some(ref prev_op_id) = record.last_operation_id {
            if let Some(prev_op) = entry.operations.get_mut(prev_op_id) {
                if prev_op.tenant_id == record.tenant_id
                    && prev_op.resource_id == record.resource_id
                    && prev_op.state == EntryOperationState::Queued
                    && prev_op.dispatched_at_secs.is_none()
                {
                    prev_op.state = EntryOperationState::Cancelled;
                    prev_op.version = prev_op.version.saturating_add(1);
                    prev_op.updated_at_secs = now_secs;
                    prev_op.observed_at_secs = now_secs;
                    prev_op.reason_code = Some("SUPERSEDED_BY_OWNER_OVERRIDE".to_owned());
                }
            }
        }
    }

    // 4. Update linked EntryEpisodeRecord.local_decision (NEVER fake telegram_observation!).
    if let Some(ref ep_id) = linked_episode_id {
        if let Some(ep) = entry.episodes.get_mut(ep_id) {
            ep.local_decision = match decision {
                AccessDecision::Approve => EntryLocalDecision::Approved,
                AccessDecision::Decline => EntryLocalDecision::Declined,
            };
            if decision == AccessDecision::Approve {
                ep.recovery_action = None;
            }
            ep.updated_at_secs = now_secs;
        }
    }

    // 5. Sync matching active/queued non-expired GuardQueryRecord (preserve expired/terminal).
    if let Some(query_id) = resolve_guard_query_id(entry, record, linked_episode_id.as_deref()) {
        if let Some(q) = entry.guard_queries.get_mut(&query_id) {
            let is_open = matches!(q.state, GuardQueryState::Active | GuardQueryState::Queued);
            let not_expired = now_secs < q.query_expires_at_secs;
            if is_open && not_expired {
                q.state = match decision {
                    AccessDecision::Approve => GuardQueryState::Approved,
                    AccessDecision::Decline => GuardQueryState::Declined,
                };
                q.answered_at_secs = Some(now_secs);
                q.answer_action = Some(decision.as_str().to_owned());
                q.operation_id = Some(op_id.clone());
            }
        }
    }

    // 6. Verify linked OnboardingSubmissionRecord cleanly without mutating SubmissionState
    //    (SubmissionState is strictly IN_PROGRESS | SUBMITTED | EXPIRED; preserve history).
    let submission_tag = match record.submission_id.as_deref() {
        Some(sub_id) => match onboarding.submissions.get(sub_id) {
            Some(sub)
                if sub.tenant_id == record.tenant_id && sub.subject_id == record.subject_id =>
            {
                if sub.state == SubmissionState::Submitted {
                    "SUBMITTED"
                } else {
                    sub.state.as_str()
                }
            }
            _ => "UNLINKED",
        },
        None => "NONE",
    };

    // 7. On APPROVE: lift ONLY RestrictionCause::Onboarding in IN_FORCE (NEVER touch
    //    MANUAL/SPAM/ABUSE) and cancel unsent SCHEDULED reminders.
    let mut lifted_restriction_ids: Vec<String> = Vec::new();
    let mut cancelled_reminder_count: usize = 0;

    if decision == AccessDecision::Approve {
        let matching_onboarding_ids: Vec<String> = entry
            .restrictions
            .values()
            .filter(|r| {
                r.tenant_id == record.tenant_id
                    && r.resource_id == record.resource_id
                    && r.subject_id == record.subject_id
                    && r.cause == RestrictionCause::Onboarding
                    && r.state == RestrictionState::InForce
            })
            .map(|r| r.id.clone())
            .collect();

        for rid in matching_onboarding_ids {
            if let Some(r) = entry.restrictions.get_mut(&rid) {
                r.state = RestrictionState::Lifted;
                r.version = r.version.saturating_add(1);
                r.updated_at_secs = now_secs;
                r.lift_operation_id = Some(op_id.clone());
                lifted_restriction_ids.push(rid);
            }
        }

        cancelled_reminder_count = entry_reminder::cancel_scheduled_reminders_for_subject(
            entry,
            &record.tenant_id,
            &record.resource_id,
            &record.subject_id,
            "ACCESS_APPROVED",
            now_secs,
        );
    }

    // 8. Record durable EntryOperationRecord readable via CR-10.operation.read.v1.
    let safe_reason = sanitize_summary_reason(reason);
    let summary = format!(
        "Queued {} ({}) for {} [mode={}, sub={}, lifted={}, reminders_cancelled={}]: {}",
        decision.as_str(),
        if is_override { "OVERRIDE" } else { "DECIDE" },
        record.id,
        policy_mode_label,
        submission_tag,
        lifted_restriction_ids.len(),
        cancelled_reminder_count,
        safe_reason,
    );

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
            binding_epoch,
            proof_id: None,
            cause_root_id: Some(record.id.clone()),
            deadline_secs: None,
            reason_code: Some(reason_code.to_owned()),
            state: EntryOperationState::Queued,
            dispatched_at_secs: None,
            observed_at_secs: now_secs,
            telegram_observation: obs_enum,
            local_decision_ref: Some(record.id.clone()),
            summary,
        },
    );

    // Record cross-domain bridge audit trail with correlation_id.
    let audit_seq = entry.next_seq();
    entry.audit_events.push(EntryAuditEvent {
        audit_id: format!("aud-bridge-{audit_seq}"),
        command_id: command_id.to_owned(),
        actor_subject_id: actor_subject_id.to_owned(),
        tenant_id: record.tenant_id.clone(),
        target_id: op_id.clone(),
        outcome: decision.as_str().to_owned(),
        correlation_id: correlation_id.to_owned(),
        recorded_at_secs: now_secs,
    });

    BridgeSyncResult {
        operation_id: op_id,
        operation_state: EntryOperationState::Queued.as_str().to_owned(),
        lifted_restriction_ids,
        cancelled_reminder_count,
        telegram_observation: obs_enum.as_str().to_owned(),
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

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core_ops::{
        access_queue::model::{AccessRequestKind, AccessRequestState, DEV30_SEED_TS_SECS},
        entry::model::{
            EntryEpisodeRecord, EntryMode, GuardQueryRecord, ModerationRestrictionRecord,
            OnboardingReminderRecord, RESOURCE_ALPHA_PRIMARY, RecoveryAction,
            ReminderDeliveryChannel, ReminderState, RestrictionDimensions, RouteClassification,
            seed_dev29_fixtures,
        },
        management_ops::ManagementOpsState,
        onboarding::model::{OnboardingSubmissionRecord, SUBJECT_APPLICANT_2},
    };

    const NOW: i64 = DEV30_SEED_TS_SECS + 500;
    const OWNER_ID: &str = "subj-dev25-owner";
    const ADMIN_ID: &str = "subj-dev25-admin";

    fn sample_request(id: &str, version: u64, last_op: Option<&str>) -> AccessRequestRecord {
        AccessRequestRecord {
            id: id.to_owned(),
            version,
            created_at_secs: NOW - 200,
            updated_at_secs: NOW - 10,
            tenant_id: "proj-alpha".to_owned(),
            community_id: "comm-alpha".to_owned(),
            subject_id: SUBJECT_APPLICANT_2.to_owned(),
            resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
            kind: AccessRequestKind::Join,
            decision_reason: None,
            state: AccessRequestState::Approved,
            submission_id: Some("sub-bridge-1".to_owned()),
            episode_id: Some("ep-bridge-1".to_owned()),
            entry_mode: Some("STRICT".to_owned()),
            guard_query_id: Some("gq-bridge-1".to_owned()),
            last_operation_id: last_op.map(str::to_owned),
            decided_by: Some(ADMIN_ID.to_owned()),
            decided_at_secs: Some(NOW),
            overridden: false,
            applicant_label: "Applicant #2".to_owned(),
            source_summary: None,
            history: Vec::new(),
        }
    }

    fn seed_bridge_fixture() -> (EntryControlState, OnboardingState) {
        let mut entry = EntryControlState::default();
        let mut mgmt = ManagementOpsState::default();
        let mut onboarding = OnboardingState::default();
        seed_dev29_fixtures(&mut entry, &mut mgmt, &mut onboarding, NOW - 1000);

        onboarding.submissions.insert(
            "sub-bridge-1".to_owned(),
            OnboardingSubmissionRecord {
                submission_id: "sub-bridge-1".to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                subject_id: SUBJECT_APPLICANT_2.to_owned(),
                form_id: "form-alpha-v1".to_owned(),
                form_version: 1,
                rules_version: 1,
                entry_generation: 1,
                state: SubmissionState::Submitted,
                version: 2,
                answer: None,
                accepted_rules: true,
                rules_accepted_at_secs: Some(NOW - 300),
                initial_space_policy_id: "isp-alpha".to_owned(),
                initial_space_policy_revision: 1,
                expiry_reason: None,
                created_at_secs: NOW - 400,
                last_activity_at_secs: NOW - 300,
                expires_at_secs: NOW + 86_400,
                submitted_at_secs: Some(NOW - 300),
            },
        );

        entry.episodes.insert(
            "ep-bridge-1".to_owned(),
            EntryEpisodeRecord {
                episode_id: "ep-bridge-1".to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                subject_id: SUBJECT_APPLICANT_2.to_owned(),
                entry_generation: 1,
                frozen_policy_id: "pol-alpha-1".to_owned(),
                frozen_policy_revision: 1,
                frozen_entry_mode: EntryMode::Strict,
                submission_id: Some("sub-bridge-1".to_owned()),
                submission_state: Some("SUBMITTED".to_owned()),
                submission_ttl_expires_at_secs: Some(NOW + 86_400),
                local_decision: EntryLocalDecision::Pending,
                route_classification: RouteClassification::ManagedStrict,
                recovery_action: Some(RecoveryAction::Complete),
                telegram_observation: ObservationPresence::Unknown,
                channel_read_observed: false,
                discussion_member_observed: ObservationPresence::Unknown,
                created_at_secs: NOW - 350,
                updated_at_secs: NOW - 300,
            },
        );

        entry.guard_queries.insert(
            "gq-bridge-1".to_owned(),
            GuardQueryRecord {
                query_id: "gq-bridge-1".to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                community_id: "comm-alpha".to_owned(),
                subject_id: SUBJECT_APPLICANT_2.to_owned(),
                episode_id: "ep-bridge-1".to_owned(),
                entry_generation: 1,
                state: GuardQueryState::Active,
                created_at_secs: NOW - 60,
                webapp_deadline_secs: NOW - 50,
                query_expires_at_secs: NOW + 240,
                answered_at_secs: None,
                answer_action: None,
                operation_id: None,
            },
        );

        // Onboarding restriction (MUST be lifted on APPROVE)
        entry.restrictions.insert(
            "rst-onb-1".to_owned(),
            ModerationRestrictionRecord {
                id: "rst-onb-1".to_owned(),
                version: 1,
                created_at_secs: NOW - 200,
                updated_at_secs: NOW - 200,
                tenant_id: "proj-alpha".to_owned(),
                subject_id: SUBJECT_APPLICANT_2.to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                rule_version_id: None,
                cause: RestrictionCause::Onboarding,
                reason_class: "ONBOARDING_PENDING".to_owned(),
                reason: "Awaiting onboarding approval".to_owned(),
                dimensions: RestrictionDimensions {
                    send_messages: false,
                    send_media: false,
                    join: true,
                },
                expires_at_secs: None,
                state: RestrictionState::InForce,
                apply_operation_id: "op-apply-onb".to_owned(),
                lift_operation_id: None,
            },
        );

        // Independent MANUAL sanction (MUST remain IN_FORCE on APPROVE!)
        entry.restrictions.insert(
            "rst-manual-1".to_owned(),
            ModerationRestrictionRecord {
                id: "rst-manual-1".to_owned(),
                version: 1,
                created_at_secs: NOW - 150,
                updated_at_secs: NOW - 150,
                tenant_id: "proj-alpha".to_owned(),
                subject_id: SUBJECT_APPLICANT_2.to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                rule_version_id: None,
                cause: RestrictionCause::Manual,
                reason_class: "MANUAL_SANCTION".to_owned(),
                reason: "Independent moderator mute".to_owned(),
                dimensions: RestrictionDimensions {
                    send_messages: false,
                    send_media: false,
                    join: false,
                },
                expires_at_secs: None,
                state: RestrictionState::InForce,
                apply_operation_id: "op-apply-man".to_owned(),
                lift_operation_id: None,
            },
        );

        // Scheduled reminder (MUST be cancelled on APPROVE) + Admitted reminder (MUST stay ADMITTED)
        entry.reminders.insert(
            "rem-sched-1".to_owned(),
            OnboardingReminderRecord {
                id: "rem-sched-1".to_owned(),
                version: 1,
                created_at_secs: NOW - 180,
                updated_at_secs: NOW - 180,
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                subject_id: SUBJECT_APPLICANT_2.to_owned(),
                membership_id: "mem-app-2".to_owned(),
                episode_id: "ep-bridge-1".to_owned(),
                entry_generation: 1,
                policy_revision: 1,
                notice_kind: "ONBOARDING_REMINDER".to_owned(),
                first_received_at_secs: NOW - 180,
                next_due_at_secs: NOW + 3_420,
                deadline_secs: NOW + 86_400,
                last_admitted_at_secs: None,
                operation_id: None,
                delivery_channel: ReminderDeliveryChannel::Dm,
                dm_available: true,
                state: ReminderState::Scheduled,
                cancel_reason: None,
            },
        );
        entry.reminders.insert(
            "rem-admitted-1".to_owned(),
            OnboardingReminderRecord {
                id: "rem-admitted-1".to_owned(),
                version: 2,
                created_at_secs: NOW - 500,
                updated_at_secs: NOW - 400,
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                subject_id: SUBJECT_APPLICANT_2.to_owned(),
                membership_id: "mem-app-2".to_owned(),
                episode_id: "ep-bridge-1".to_owned(),
                entry_generation: 1,
                policy_revision: 1,
                notice_kind: "ONBOARDING_REMINDER".to_owned(),
                first_received_at_secs: NOW - 500,
                next_due_at_secs: NOW - 400,
                deadline_secs: NOW + 86_400,
                last_admitted_at_secs: Some(NOW - 400),
                operation_id: Some("op-rem-old".to_owned()),
                delivery_channel: ReminderDeliveryChannel::Dm,
                dm_available: true,
                state: ReminderState::Admitted,
                cancel_reason: None,
            },
        );

        (entry, onboarding)
    }

    #[test]
    fn approve_syncs_episode_guard_lifts_only_onboarding_cancels_reminders_and_never_fakes_present()
    {
        let (mut entry, mut onboarding) = seed_bridge_fixture();
        let req = sample_request("areq-bridge-1", 2, None);

        let sync = sync_decision_with_entry(
            &mut entry,
            &mut onboarding,
            &req,
            AccessDecision::Approve,
            false,
            ADMIN_ID,
            "Verified application",
            "corr-bridge-1",
            NOW,
        );

        // 1. NEVER fakes telegram_observation = PRESENT from local APPROVE!
        assert_eq!(sync.telegram_observation, "UNKNOWN");
        assert_eq!(
            observe_telegram_presence(
                &entry,
                "proj-alpha",
                RESOURCE_ALPHA_PRIMARY,
                SUBJECT_APPLICANT_2
            ),
            "UNKNOWN"
        );
        assert_eq!(
            entry.episodes["ep-bridge-1"].telegram_observation,
            ObservationPresence::Unknown
        );
        assert_eq!(
            entry.episodes["ep-bridge-1"].local_decision,
            EntryLocalDecision::Approved
        );
        assert!(entry.episodes["ep-bridge-1"].recovery_action.is_none());

        // 2. GuardQuery synced to Approved
        let gq = &entry.guard_queries["gq-bridge-1"];
        assert_eq!(gq.state, GuardQueryState::Approved);
        assert_eq!(gq.answered_at_secs, Some(NOW));
        assert_eq!(gq.operation_id.as_deref(), Some(sync.operation_id.as_str()));

        // 3. ONLY ONBOARDING restriction lifted; independent MANUAL sanction stays IN_FORCE
        assert_eq!(sync.lifted_restriction_ids, vec!["rst-onb-1".to_owned()]);
        assert_eq!(entry.restrictions["rst-onb-1"].state, RestrictionState::Lifted);
        assert_eq!(entry.restrictions["rst-onb-1"].version, 2);
        assert_eq!(
            entry.restrictions["rst-onb-1"].lift_operation_id.as_deref(),
            Some(sync.operation_id.as_str())
        );
        assert_eq!(
            entry.restrictions["rst-manual-1"].state,
            RestrictionState::InForce
        );
        assert_eq!(entry.restrictions["rst-manual-1"].version, 1);

        // 4. Scheduled reminder cancelled; Admitted history untouched
        assert_eq!(sync.cancelled_reminder_count, 1);
        assert_eq!(
            entry.reminders["rem-sched-1"].state,
            ReminderState::Cancelled
        );
        assert_eq!(
            entry.reminders["rem-sched-1"].cancel_reason.as_deref(),
            Some("ACCESS_APPROVED")
        );
        assert_eq!(
            entry.reminders["rem-admitted-1"].state,
            ReminderState::Admitted
        );

        // 5. Durable EntryOperationRecord recorded and readable via lookup_linked_operation_summary
        let op = &entry.operations[&sync.operation_id];
        assert_eq!(op.command_id, "CR-07.request.decide.v1");
        assert_eq!(op.state, EntryOperationState::Queued);
        assert!(op.dispatched_at_secs.is_none());
        assert_eq!(op.telegram_observation, ObservationPresence::Unknown);
        assert_eq!(op.local_decision_ref.as_deref(), Some("areq-bridge-1"));

        let summary = lookup_linked_operation_summary(&entry, Some(&sync.operation_id))
            .expect("operation summary");
        assert_eq!(summary["operation_id"], sync.operation_id);
        assert_eq!(summary["state"], "QUEUED");

        // 6. SubmissionState remains valid Submitted (never mutated to invalid state)
        assert_eq!(
            onboarding.submissions["sub-bridge-1"].state,
            SubmissionState::Submitted
        );
    }

    #[test]
    fn owner_override_cancels_unsent_queued_op_and_preserves_confirmed_op_and_expired_guard() {
        let (mut entry, mut onboarding) = seed_bridge_fixture();

        // Expire guard query before decision so bridge MUST leave it immutable.
        entry.guard_queries.get_mut("gq-bridge-1").expect("gq").query_expires_at_secs = NOW - 1;

        // First: initial APPROVE creates an unsent QUEUED op
        let req1 = sample_request("areq-ovr-1", 2, None);
        let first = sync_decision_with_entry(
            &mut entry,
            &mut onboarding,
            &req1,
            AccessDecision::Approve,
            false,
            ADMIN_ID,
            "Initial approve",
            "corr-ovr-1",
            NOW,
        );
        assert_eq!(entry.guard_queries["gq-bridge-1"].state, GuardQueryState::Active);
        assert!(entry.guard_queries["gq-bridge-1"].answered_at_secs.is_none());

        // Second: Owner overrides APPROVE -> DECLINE while prior op is still unsent QUEUED
        let req2 = sample_request("areq-ovr-1", 3, Some(&first.operation_id));
        let second = sync_decision_with_entry(
            &mut entry,
            &mut onboarding,
            &req2,
            AccessDecision::Decline,
            true,
            OWNER_ID,
            "Owner override to decline",
            "corr-ovr-2",
            NOW + 10,
        );
        assert_ne!(second.operation_id, first.operation_id);
        assert_eq!(
            entry.operations[&first.operation_id].state,
            EntryOperationState::Cancelled
        );
        assert_eq!(
            entry.operations[&first.operation_id].reason_code.as_deref(),
            Some("SUPERSEDED_BY_OWNER_OVERRIDE")
        );
        assert_eq!(
            entry.operations[&second.operation_id].command_id,
            "CR-07.request.override.v1"
        );
        assert_eq!(
            entry.episodes["ep-bridge-1"].local_decision,
            EntryLocalDecision::Declined
        );

        // Third: mark second op CONFIRMED, then override again -> CONFIRMED op MUST NOT be rewritten!
        {
            let op2 = entry.operations.get_mut(&second.operation_id).expect("op2");
            op2.state = EntryOperationState::Confirmed;
            op2.dispatched_at_secs = Some(NOW + 15);
        }
        let req3 = sample_request("areq-ovr-1", 4, Some(&second.operation_id));
        let third = sync_decision_with_entry(
            &mut entry,
            &mut onboarding,
            &req3,
            AccessDecision::Approve,
            true,
            OWNER_ID,
            "Owner re-approves after review",
            "corr-ovr-3",
            NOW + 20,
        );
        assert_eq!(
            entry.operations[&second.operation_id].state,
            EntryOperationState::Confirmed
        );
        assert_eq!(
            entry.operations[&third.operation_id].state,
            EntryOperationState::Queued
        );
    }
}
