//! The caller verifies the private reply, pinned bot and confirmed notice in
//! the same transaction. This witness attests instruction receipt only.
use super::{
    model::{
        CohortItemState, MigrationCohortRecord, MigrationPhase, MigrationPlanRecord,
        MigrationPlanState,
    },
    sha256_payload_hex,
};
use crate::core_ops::entry::model::{
    EntryCommitReceipt, EntryControlState, EntryOperationRecord, EntryOperationState,
    ObservationPresence,
};
use serde_json::json;

const NOTICE: &str = "CR-06.migration.notice";

pub(super) fn record(
    entry: &mut EntryControlState,
    plan: &MigrationPlanRecord,
    row: &MigrationCohortRecord,
    update: i64,
    reply: i64,
    now: i64,
) -> Option<String> {
    if update <= 0
        || reply <= 0
        || now <= 0
        || now < plan.notice_at
        || now >= plan.deadline_at
        || plan.state != MigrationPlanState::Running
        || plan.phase == Some(MigrationPhase::Enforcing)
        || !plan.tenant_id.starts_with("ft-project-")
        || plan.binding_epoch == 0
        || plan.version < 2
        || plan.resource_id.is_empty()
        || plan.migration_id.is_empty()
        || row.tenant_id != plan.tenant_id
        || row.plan_id != plan.migration_id
        || row.state != CohortItemState::Pending
        || row.operation_id.is_some()
        || row.snapshot_ordinal == 0
        || row.snapshot_ordinal > plan.known_count
        || row.cohort_id.is_empty()
        || row.subject_id.is_empty()
    {
        return None;
    }
    let decision_version = plan.version.checked_add(1)?;
    // Update IDs belong to the bot stream. Message IDs belong to a private chat.
    // Neither deduplication key depends on a mutable plan version or clock.
    let scope = json!([plan.tenant_id, plan.resource_id, plan.binding_epoch]);
    let receipt_id = format!(
        "ack-update-{}",
        sha256_payload_hex("FT.migration.ack.update", &json!([scope, update]))
    );
    let id = format!(
        "op-ack-{}",
        sha256_payload_hex(
            "FT.migration.ack.reply",
            &json!([scope, row.subject_id, reply])
        )
    );
    if entry.operations.contains_key(&id)
        || entry
            .commit_receipts
            .iter()
            .any(|r| r.receipt_id == receipt_id || r.target_id == id)
        || entry.operations.values().any(|op| {
            op.command_id == NOTICE
                && op.tenant_id == plan.tenant_id
                && op.intent_id == plan.migration_id
                && op.cause_root_id.as_ref() == Some(&row.cohort_id)
        })
    {
        return None;
    }
    let witness = sha256_payload_hex(
        "FT.migration.ack.witness",
        &json!([
            scope,
            plan.migration_id,
            plan.version,
            row.cohort_id,
            row.subject_id,
            update,
            reply
        ]),
    );
    entry.operations.insert(
        id.clone(),
        EntryOperationRecord {
            id: id.clone(),
            version: 1,
            created_at_secs: now,
            updated_at_secs: now,
            tenant_id: plan.tenant_id.clone(),
            resource_id: plan.resource_id.clone(),
            actor_id: row.subject_id.clone(),
            intent_id: plan.migration_id.clone(),
            command_id: NOTICE.into(),
            decision_version,
            binding_epoch: plan.binding_epoch,
            cause_root_id: Some(row.cohort_id.clone()),
            local_decision_ref: Some(row.cohort_id.clone()),
            reason_code: Some("MIGRATION_NOTICE_ACKNOWLEDGED".into()),
            state: EntryOperationState::Confirmed,
            observed_at_secs: now,
            telegram_observation: ObservationPresence::Present,
            summary: "Volunteer acknowledged the migration instruction".into(),
            ..Default::default()
        },
    );
    entry.commit_receipts.push(EntryCommitReceipt {
        receipt_id,
        command_id: NOTICE.into(),
        subject_id: row.subject_id.clone(),
        tenant_id: plan.tenant_id.clone(),
        target_id: id.clone(),
        version: 1,
        correlation_id: witness,
        recorded_at_secs: now,
    });
    Some(id)
}

#[test]
fn ack_entry_requires_unique_reply_and_independent_receipt() {
    use super::model::{MigrationCheckpointRecord, MigrationCommitReceipt, MigrationState};
    let mut entry = EntryControlState::default();
    let mut plan = MigrationPlanRecord {
        migration_id: "plan".into(),
        tenant_id: "ft-project-a".into(),
        resource_id: "group".into(),
        state: MigrationPlanState::Running,
        binding_epoch: 1,
        version: 2,
        known_count: 1,
        notice_at: 10,
        deadline_at: 100,
        ..Default::default()
    };
    let mut row = MigrationCohortRecord {
        tenant_id: plan.tenant_id.clone(),
        plan_id: plan.migration_id.clone(),
        cohort_id: "c".into(),
        subject_id: "volunteer".into(),
        snapshot_ordinal: 1,
        state: CohortItemState::Pending,
        ..Default::default()
    };
    let id = record(&mut entry, &plan, &row, 42, 7, 20).unwrap();
    assert_eq!(entry.operations[&id].actor_id, row.subject_id);
    let saved = entry.clone();
    for (update, reply) in [(42, 7), (43, 7), (42, 8), (43, 8)] {
        assert!(record(&mut entry, &plan, &row, update, reply, 21).is_none());
    }
    assert_eq!(entry, saved);
    let mut m = MigrationState::default();
    plan.version = 3;
    plan.completed_count = 1;
    plan.last_committed_ordinal = 1;
    row.state = CohortItemState::Confirmed;
    row.external_observation = "PRESENT".into();
    row.operation_id = Some(id);
    m.cohorts.insert(row.cohort_id.clone(), row);
    m.checkpoints.insert(
        "cp".into(),
        MigrationCheckpointRecord {
            checkpoint_id: "cp".into(),
            tenant_id: plan.tenant_id.clone(),
            plan_id: plan.migration_id.clone(),
            version: 3,
            completed_count: 1,
            last_committed_ordinal: 1,
            commit_id: "step".into(),
            created_at_secs: 20,
            ..Default::default()
        },
    );
    m.commit_receipts.push(MigrationCommitReceipt {
        receipt_id: "step".into(),
        command_id: "CR-06.migration.step.v1".into(),
        tenant_id: plan.tenant_id.clone(),
        target_id: plan.migration_id.clone(),
        version: 3,
        recorded_at_secs: 20,
        ..Default::default()
    });
    assert!(super::reader::finish_reconciled(&m, &entry, &plan));
    entry.commit_receipts.clear();
    assert!(!super::reader::finish_reconciled(&m, &entry, &plan));
}
