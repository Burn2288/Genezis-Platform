//! FT receipt of a private instruction only. The caller authenticates the
//! reply and rolls back the entire UOW (including the entry receipt) on None.
use super::{fresh_id, model::*, reader};
use crate::core_ops::entry::model::EntryControlState;
use std::collections::BTreeSet;

pub(super) fn advance(
    migration: &mut MigrationState,
    entry: &EntryControlState,
    plan_id: &str,
    cohort_id: &str,
    operation_id: &str,
    now: i64,
) -> Option<()> {
    let mut plan = migration.plans.get(plan_id)?.clone();
    let op = entry.operations.get(operation_id)?;
    if plan.migration_id != plan_id
        || !plan.tenant_id.starts_with("ft-project-")
        || plan.state != MigrationPlanState::Running
        || plan.enforcement_authorized
        || plan.phase == Some(MigrationPhase::Enforcing)
        || plan.enforcement_receipt_id.is_some()
        || now < plan.updated_at_secs
        || now < plan.notice_at
        || now >= plan.deadline_at
        || op.command_id != "CR-06.migration.notice"
        || op.observed_at_secs < plan.notice_at
    {
        return None;
    }

    let prior = reader::verified_checkpoint(migration, &plan).cloned();
    let version = plan.version.checked_add(1)?;
    let watermark = plan
        .progress_watermark
        .parse::<u64>()
        .ok()?
        .checked_add(1)?;
    migration.next_seq.checked_add(2)?;
    let commit_id = fresh_id(migration, "rcpt-mig");
    let checkpoint_id = fresh_id(migration, "chk-mig");
    if migration.checkpoints.contains_key(&checkpoint_id)
        || entry
            .commit_receipts
            .iter()
            .any(|r| r.receipt_id == commit_id)
        || migration
            .commit_receipts
            .iter()
            .any(|r| r.receipt_id == commit_id)
    {
        return None;
    }

    let item = migration.cohorts.get_mut(cohort_id)?;
    if item.cohort_id != cohort_id
        || item.plan_id != plan_id
        || item.state != CohortItemState::Pending
        || item.operation_id.is_some()
    {
        return None;
    }
    item.state = CohortItemState::Confirmed;
    item.operation_id = Some(operation_id.into());
    item.external_observation = "PRESENT".into();
    item.updated_at_secs = now;

    let mut cp = MigrationCheckpointRecord {
        checkpoint_id,
        plan_id: plan_id.into(),
        tenant_id: plan.tenant_id.clone(),
        version,
        commit_id,
        created_at_secs: now,
        job_kind: "NOTICE".into(),
        ..Default::default()
    };
    let rows = migration.cohorts_for_plan(plan_id);
    if rows.len() as u64 != plan.known_count {
        return None;
    }
    let mut subjects = BTreeSet::new();
    let mut prefix = 0;
    for (idx, row) in rows.into_iter().enumerate() {
        let ordinal = idx as u64 + 1;
        if row.snapshot_ordinal != ordinal
            || row.tenant_id != plan.tenant_id
            || row.subject_id.is_empty()
            || !subjects.insert(&row.subject_id)
            || migration.cohorts.get(&row.cohort_id) != Some(row)
        {
            return None;
        }
        match row.state {
            CohortItemState::Pending if row.operation_id.is_none() => cp.pending_count += 1,
            CohortItemState::Confirmed => {
                // Validate even a reply beyond a gap against its receipt time
                // and version. Only the contiguous prefix is persisted below.
                let mut bound = if row.cohort_id == cohort_id {
                    cp.clone()
                } else {
                    prior.clone()?
                };
                bound.last_committed_ordinal = ordinal;
                if entry.operations.get(row.operation_id.as_ref()?)?.command_id
                    != "CR-06.migration.notice"
                    || !reader::terminal_receipt(migration, entry, &plan, row, &bound)
                {
                    return None;
                }
                cp.completed_count += 1;
                if cp.pending_count == 0 {
                    prefix = ordinal;
                }
            }
            _ => return None,
        }
    }
    if prefix < plan.last_committed_ordinal
        || plan.failed_count != 0
        || plan.completed_count.checked_add(1)? != cp.completed_count
        || plan.pending_count.checked_sub(1)? != cp.pending_count
    {
        return None;
    }
    cp.last_committed_ordinal = prefix;
    plan.version = version;
    plan.completed_count = cp.completed_count;
    plan.pending_count = cp.pending_count;
    plan.last_committed_ordinal = prefix;
    plan.progress_watermark = watermark.to_string();
    plan.observed_as_of = now;
    plan.updated_at_secs = now;
    let receipt = entry.commit_receipts.iter().find(|r| {
        r.tenant_id == plan.tenant_id && r.target_id == operation_id && r.version == op.version
    })?;
    migration.commit_receipts.push(MigrationCommitReceipt {
        receipt_id: cp.commit_id.clone(),
        command_id: "CR-06.migration.step.v1".into(),
        subject_id: receipt.subject_id.clone(),
        tenant_id: plan.tenant_id.clone(),
        target_id: plan_id.into(),
        version,
        correlation_id: receipt.correlation_id.clone(),
        recorded_at_secs: now,
    });
    migration.checkpoints.insert(cp.checkpoint_id.clone(), cp);
    migration.plans.insert(plan_id.into(), plan.clone());
    if reader::verified_checkpoint(migration, &plan)?.version != version
        || (plan.pending_count == 0 && !reader::finish_reconciled(migration, entry, &plan))
    {
        return None;
    }
    Some(())
}

#[test]
fn ack_progress_waits_for_the_gap_and_independent_receipts() {
    use crate::core_ops::entry::model::{
        EntryCommitReceipt, EntryOperationRecord, EntryOperationState, ObservationPresence,
    };
    let mut m = MigrationState::default();
    let mut e = EntryControlState::default();
    let tenant = "ft-project-test";
    m.plans.insert(
        "p".into(),
        MigrationPlanRecord {
            migration_id: "p".into(),
            tenant_id: tenant.into(),
            version: 2,
            resource_id: "g".into(),
            binding_epoch: 1,
            known_count: 2,
            pending_count: 2,
            progress_watermark: "1".into(),
            state: MigrationPlanState::Running,
            phase: Some(MigrationPhase::Grace),
            deadline_at: 100,
            ..Default::default()
        },
    );
    for n in 1..=2 {
        let id = format!("c{n}");
        m.cohorts.insert(
            id.clone(),
            MigrationCohortRecord {
                cohort_id: id.clone(),
                subject_id: format!("s{n}"),
                snapshot_ordinal: n,
                tenant_id: tenant.into(),
                plan_id: "p".into(),
                ..Default::default()
            },
        );
    }
    for (n, now) in [(2, 10), (1, 11)] {
        let id = format!("op{n}");
        let row = format!("c{n}");
        let cmd = "CR-06.migration.notice";
        e.operations.insert(
            id.clone(),
            EntryOperationRecord {
                id: id.clone(),
                tenant_id: tenant.into(),
                resource_id: "g".into(),
                binding_epoch: 1,
                intent_id: "p".into(),
                cause_root_id: Some(row.clone()),
                command_id: cmd.into(),
                version: 1,
                decision_version: m.plans["p"].version,
                observed_at_secs: now,
                state: EntryOperationState::Confirmed,
                telegram_observation: ObservationPresence::Present,
                ..Default::default()
            },
        );
        assert!(advance(&mut m.clone(), &e, "p", &row, &id, now).is_none());
        e.commit_receipts.push(EntryCommitReceipt {
            receipt_id: format!("r{n}"),
            command_id: cmd.into(),
            tenant_id: tenant.into(),
            target_id: id.clone(),
            version: 1,
            recorded_at_secs: now,
            ..Default::default()
        });
        advance(&mut m, &e, "p", &row, &id, now).unwrap();
        let plan = &m.plans["p"];
        assert_eq!(plan.last_committed_ordinal, if n == 2 { 0 } else { 2 });
        assert_eq!(reader::finish_reconciled(&m, &e, plan), n == 1);
        assert_eq!(plan.phase, Some(MigrationPhase::Grace));
        assert_eq!(plan.state, MigrationPlanState::Running);
        assert!(!plan.enforcement_authorized);
    }
    assert_eq!(m.plans["p"].progress_watermark, "3");
    assert_eq!(m.checkpoints.len(), 2);
}
