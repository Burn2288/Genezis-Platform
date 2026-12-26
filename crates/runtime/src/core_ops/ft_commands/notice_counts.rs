//! Read-only delivery counts. No inference about reading, admission or enforcement.
use super::*;
use crate::core_ops::migration::{
    model::{MigrationPlanRecord, MigrationState},
    sha256_payload_hex,
};
use std::collections::BTreeSet;

fn notice_key(plan: &MigrationPlanRecord, subject: &str) -> String {
    sha256_payload_hex(
        "FT.migration.notice",
        &json!([plan.tenant_id, plan.migration_id, subject]),
    )
}

/// One bucket per sealed member: not requested, reserved, sent, unknown.
/// The fifth count is the acknowledged subset of sent, never another bucket.
/// Reject an inconsistent snapshot rather than reporting a missing request.
pub(super) fn counts(
    state: &MigrationState,
    plan: &MigrationPlanRecord,
    t: &Target,
    now: i64,
) -> Result<[u64; 5]> {
    if plan.tenant_id != t.project_id
        || plan.resource_id != t.resource_id
        || plan.binding_epoch == 0
        || plan.binding_epoch != t.binding_epoch
        || plan.migration_id.is_empty()
        || state.plans.get(&plan.migration_id) != Some(plan)
        || !(1..=9_007_199_254_740_991).contains(&plan.version)
        || !(1..=100).contains(&plan.known_count)
        || plan.created_at_secs <= 0
        || plan.updated_at_secs < plan.created_at_secs
        || plan.updated_at_secs > now
    {
        return Err(DENIED);
    }

    let mut members = BTreeMap::new();
    let mut positions = BTreeSet::new();
    let mut sources = BTreeSet::new();
    for (id, row) in &state.cohorts {
        if row.plan_id != plan.migration_id {
            continue;
        }
        let user = row
            .subject_id
            .strip_prefix("subj-tg-")
            .and_then(|s| s.parse::<u64>().ok())
            .ok_or(CONFLICT)?;
        if id.is_empty()
            || id != &row.cohort_id
            || row.tenant_id != plan.tenant_id
            || !(1..=9_007_199_254_740_991).contains(&user)
            || crate::core_ops::telegram_auth::telegram_subject_id(user) != row.subject_id
            || !(1..=plan.known_count).contains(&row.snapshot_ordinal)
            || !positions.insert(row.snapshot_ordinal)
            || row.source_observation_id.trim().is_empty()
            || !sources.insert(&row.source_observation_id)
            || members
                .insert(notice_key(plan, &row.subject_id), &row.subject_id)
                .is_some()
        {
            return Err(CONFLICT);
        }
    }
    if members.len() as u64 != plan.known_count {
        return Err(CONFLICT);
    }

    let mut totals = [0u64; 5];
    let mut updates = BTreeSet::new();
    for (key, job) in &state.ft_notices {
        if job.migration_id != plan.migration_id && !members.contains_key(key) {
            continue;
        }
        let pin = &job.coordinates;
        if job.migration_id != plan.migration_id
            || members.remove(key) != Some(&job.subject_id)
            || pin.project_id != t.project_id
            || pin.resource_id != t.resource_id
            || pin.binding_id != t.binding_id
            || pin.bot_id != t.bot_id
            || pin.provider_chat_id != t.chat_id.to_string()
            || pin.binding_epoch != t.binding_epoch
            || pin.binding_version != t.binding_version
            || pin.credential_epoch != t.credential_epoch
            || pin.custody_receipt_id.is_empty()
            || pin.resource_version == 0
            || !(2..=plan.version).contains(&job.plan_version)
            || job.update_id <= 0
            || !updates.insert(job.update_id)
            || (job.plan_version == plan.version && job.sent_at <= plan.updated_at_secs)
            || (job.plan_version < plan.version
                && job.attempted_at.unwrap_or(job.reserved_at) > plan.updated_at_secs)
            || job.sent_at <= plan.created_at_secs
            || job.sent_at < plan.notice_at
            || job.reserved_at < job.sent_at
            || job.reserved_at - job.sent_at >= 300
            || job.reserved_at >= plan.deadline_at
            || job.reserved_at > now
        {
            return Err(CONFLICT);
        }
        if let Some(ack) = &job.acknowledgement {
            if job.update_id >= ack.update_id
                || !updates.insert(ack.update_id)
                || job.confirmed_at.is_none_or(|at| at > ack.sent_at)
                || ack.sent_at > ack.recorded_at
                || ack.recorded_at > now
                || ack.recorded_at >= plan.deadline_at
                || ack.recorded_at.abs_diff(ack.sent_at) >= 300
            {
                return Err(CONFLICT);
            }
        }
        let Some(attempt) = job.attempted_at else {
            if job.confirmed_at.is_some() || job.message_id.is_some() {
                return Err(CONFLICT);
            }
            totals[1] += 1;
            continue;
        };
        if attempt < job.reserved_at
            || attempt > now
            || attempt >= plan.deadline_at
            || attempt - job.sent_at >= 300
        {
            return Err(CONFLICT);
        }
        match (job.confirmed_at, job.message_id) {
            (None, None) => totals[3] += 1,
            (Some(at), Some(message)) if message > 0 && (attempt..=now).contains(&at) => {
                totals[2] += 1;
                totals[4] += u64::from(job.acknowledgement.is_some());
            }
            _ => return Err(CONFLICT),
        }
    }
    // Updates are unique per bot. Message numbers are scoped to a private
    // chat, so the same number for two different recipients is legitimate.
    if state.ft_notices.values().any(|other| {
        other.migration_id != plan.migration_id
            && other.coordinates.bot_id == t.bot_id
            && (updates.contains(&other.update_id)
                || other
                    .acknowledgement
                    .as_ref()
                    .is_some_and(|a| updates.contains(&a.update_id)))
    }) {
        return Err(CONFLICT);
    }
    totals[0] = members.len() as u64;
    Ok(totals)
}

#[test]
fn ft_migration_notice_counts_require_bound_receipts() {
    use crate::{
        core_ops::migration::model::{FtAcknowledgement, FtNotice, MigrationCohortRecord},
        event_inbox::shared::IngressCoordinates,
    };
    let t = Target {
        project_id: "ft-project-1".into(),
        resource_id: "group".into(),
        binding_id: "b".into(),
        bot_id: "9".into(),
        chat_id: -42,
        ownership_epoch: 1,
        binding_epoch: 2,
        binding_version: 3,
        credential_epoch: 1,
    };
    let plan = MigrationPlanRecord {
        tenant_id: t.project_id.clone(),
        resource_id: t.resource_id.clone(),
        migration_id: "plan".into(),
        binding_epoch: 2,
        version: 3,
        known_count: 4,
        created_at_secs: 1,
        updated_at_secs: 25,
        notice_at: 10,
        deadline_at: 2_000_000,
        ..Default::default()
    };
    let mut state = MigrationState::default();
    state.plans.insert(plan.migration_id.clone(), plan.clone());
    for i in 1..=4 {
        let subject = format!("subj-tg-{i}");
        let id = format!("row-{i}");
        state.cohorts.insert(
            id.clone(),
            MigrationCohortRecord {
                cohort_id: id,
                subject_id: subject.clone(),
                plan_id: plan.migration_id.clone(),
                tenant_id: t.project_id.clone(),
                snapshot_ordinal: i,
                source_observation_id: format!("obs-{i}"),
                ..Default::default()
            },
        );
        if i == 1 {
            continue;
        }
        state.ft_notices.insert(
            notice_key(&plan, &subject),
            FtNotice {
                coordinates: IngressCoordinates {
                    project_id: t.project_id.clone(),
                    resource_id: t.resource_id.clone(),
                    binding_id: t.binding_id.clone(),
                    bot_id: t.bot_id.clone(),
                    provider_chat_id: "-42".into(),
                    binding_epoch: 2,
                    binding_version: 3,
                    credential_epoch: 1,
                    custody_receipt_id: "receipt".into(),
                    resource_version: 1,
                },
                migration_id: plan.migration_id.clone(),
                subject_id: subject,
                plan_version: 2,
                update_id: i as i64,
                sent_at: 11,
                reserved_at: 12,
                attempted_at: (i != 2).then_some(13),
                confirmed_at: (i == 3).then_some(14),
                message_id: (i == 3).then_some(1),
                acknowledgement: None,
            },
        );
    }
    let read = |s: &MigrationState| counts(s, &plan, &t, 30);
    assert_eq!(read(&state), Ok([1, 1, 1, 1, 0]));
    let key = notice_key(&plan, "subj-tg-3");
    let original = state.ft_notices[&key].clone();
    for case in 0..6 {
        let mut bad = original.clone();
        match case {
            0 => bad.message_id = Some(0),
            1 => bad.confirmed_at = Some(12),
            2 => bad.coordinates.binding_epoch += 1,
            3 => bad.update_id = 4,
            4 => bad.attempted_at = None,
            _ => bad.subject_id = "subj-tg-4".into(),
        }
        state.ft_notices.insert(key.clone(), bad);
        assert!(read(&state).is_err());
    }
    state.ft_notices.insert(key, original.clone());
    state
        .ft_notices
        .insert("duplicate".into(), original.clone());
    assert!(read(&state).is_err());
    state.ft_notices.remove("duplicate");
    let mut other = original;
    other.migration_id = "other".into();
    other.update_id = 55;
    state.ft_notices.insert("unrelated".into(), other);
    assert_eq!(read(&state), Ok([1, 1, 1, 1, 0]));
    let key = notice_key(&plan, "subj-tg-3");
    let ack = |update_id, sent_at, recorded_at| {
        Some(FtAcknowledgement {
            update_id,
            sent_at,
            recorded_at,
        })
    };
    let mut checked = state.clone();
    checked.ft_notices.get_mut(&key).unwrap().acknowledgement = ack(5, 14, 14);
    assert_eq!(read(&checked), Ok([1, 1, 1, 1, 1]));
    for (update, sent, recorded, now) in [
        (1, 14, 14, 30),
        (3, 14, 14, 30),
        (4, 14, 14, 30),
        (55, 14, 14, 30),
        (5, 13, 14, 30),
        (5, 16, 15, 30),
        (5, 15, 31, 30),
        (5, 14, 314, 314),
        (5, plan.deadline_at - 1, plan.deadline_at, plan.deadline_at),
    ] {
        checked.ft_notices.get_mut(&key).unwrap().acknowledgement = ack(update, sent, recorded);
        assert_eq!(counts(&checked, &plan, &t, now), Err(CONFLICT));
    }
    checked.ft_notices.get_mut(&key).unwrap().acknowledgement = ack(56, 14, 313);
    assert_eq!(counts(&checked, &plan, &t, 313), Ok([1, 1, 1, 1, 1]));
    for update in [3, 56] {
        checked
            .ft_notices
            .get_mut("unrelated")
            .unwrap()
            .acknowledgement = ack(update, 14, 15);
        assert_eq!(counts(&checked, &plan, &t, 313), Err(CONFLICT));
    }
    checked
        .ft_notices
        .get_mut("unrelated")
        .unwrap()
        .coordinates
        .bot_id = "other-bot".into();
    assert_eq!(counts(&checked, &plan, &t, 313), Ok([1, 1, 1, 1, 1]));
    for subject in ["subj-tg-2", "subj-tg-4"] {
        let mut invalid = state.clone();
        invalid
            .ft_notices
            .get_mut(&notice_key(&plan, subject))
            .unwrap()
            .acknowledgement = ack(5, 14, 14);
        assert_eq!(read(&invalid), Err(CONFLICT));
    }
    state.cohorts.get_mut("row-4").unwrap().snapshot_ordinal = 1;
    assert!(read(&state).is_err());
}
