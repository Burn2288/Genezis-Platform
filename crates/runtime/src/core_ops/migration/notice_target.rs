//! Read-only selection. Caller verifies a direct /migration_notice from the
//! private chat owner and owns replay protection and delivery.
use super::{
    authz,
    model::{
        CandidateVerification, CohortItemState, MAX_MIGRATION_TEXT_LEN, MigrationCapability,
        MigrationPlanRecord, MigrationPlanState,
    },
    volunteers,
};
use crate::{
    core_ops::{entry::model::EntryPolicyState, ft_projects, telegram_auth},
    event_inbox::shared::IngressCoordinates,
    mfa::MfaState,
};

fn instruction(ru: &str, en: &str) -> Option<String> {
    let (ru, en) = (ru.trim(), en.trim());
    for part in [ru, en] {
        if part.is_empty()
            || part.chars().count() > MAX_MIGRATION_TEXT_LEN
            || part.chars().any(|c| {
                matches!(c, '<' | '>') || (c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
            })
        {
            return None;
        }
    }
    let text = format!("{ru}\n\n{en}");
    (text.encode_utf16().count() <= 4096).then_some(text)
}

fn running<'a>(
    state: &'a MfaState,
    pin: &IngressCoordinates,
    sent_at: i64,
    now: i64,
) -> Option<&'a MigrationPlanRecord> {
    let mut plans = state.migration.plans.iter().filter(|(_, p)| {
        p.tenant_id == pin.project_id
            && p.resource_id == pin.resource_id
            && matches!(
                p.state,
                MigrationPlanState::Running | MigrationPlanState::Paused
            )
    });
    let (id, plan) = plans.next()?;
    if plans.next().is_some()
        || plan.state != MigrationPlanState::Running
        || id.is_empty()
        || id != &plan.migration_id
        || plan.version < 2
        || plan.binding_epoch != pin.binding_epoch
        || pin.binding_epoch == 0
        || plan.created_at_secs <= 0
        || plan.updated_at_secs < plan.created_at_secs
        || sent_at <= plan.updated_at_secs
        || sent_at < plan.notice_at
        || now >= plan.deadline_at
        || sent_at <= 0
        || !(0..300).contains(&now.checked_sub(sent_at)?)
    {
        return None;
    }
    Some(plan)
}

pub(super) fn target(
    state: &MfaState,
    pin: &IngressCoordinates,
    chat: i64,
    update_id: i64,
    sent_at: i64,
    now: i64,
) -> Option<(String, String, u64, String)> {
    if chat <= 0 || update_id <= 0 || !pin.project_id.starts_with("ft-project-") {
        return None;
    }
    let plan = running(state, pin, sent_at, now)?;
    let project = &pin.project_id;
    let owner = &state.authority.projects.get(project)?.owner_subject_id;
    let audience = &state.byob.bindings.get(&pin.binding_id)?.audience;
    ft_projects::verify_personal(state, owner, project, audience, now).ok()?;
    authz::require_migration_capability(
        &state.authority,
        &state.migration,
        project,
        owner,
        MigrationCapability::MigrationManage,
        now,
    )
    .ok()?;

    let binding = state.management_ops.bindings.get(&pin.binding_id)?;
    let policy = state.entry.policies.get(&pin.resource_id)?;
    if binding.binding_id != pin.binding_id
        || binding.project_id != *project
        || binding.binding_state != "ACTIVE"
        || binding.bot_id != pin.bot_id
        || binding.binding_epoch != pin.binding_epoch
        || binding.version != pin.binding_version
        || binding.credential_epoch != pin.credential_epoch
        || binding.custody_receipt_id != pin.custody_receipt_id
        || policy.state != EntryPolicyState::Published
        || policy.tenant_id != *project
        || policy.resource_id != pin.resource_id
        || policy.community_id != plan.community_id
        || policy.id.is_empty()
        || policy.id != plan.entry_policy_id
        || policy.policy_revision == 0
        || policy.policy_revision != plan.entry_policy_revision
    {
        return None;
    }

    let subject = telegram_auth::telegram_subject_id(chat as u64);
    let candidates = volunteers::current(state, project, audience, now);
    let mut matches = candidates
        .values()
        .filter(|c| c.subject_id == subject && c.resource_id == pin.resource_id);
    let candidate = matches.next()?;
    if matches.next().is_some()
        || candidate.verification != CandidateVerification::VerifiedEligible
        || candidate.tenant_id != *project
        || candidate.community_id != plan.community_id
        || candidate.source_observation_id.is_empty()
    {
        return None;
    }
    let choice = state.migration.ft_choices.get(&candidate.candidate_id)?;
    if &choice.coordinates != pin
        || choice.update_id >= update_id
        || choice.sent_at >= sent_at
        || choice.sent_at > plan.created_at_secs
    {
        return None;
    }
    let rows = state.migration.cohorts_for_plan(&plan.migration_id);
    if rows.len() as u64 != plan.known_count {
        return None;
    }
    let mut own = rows.into_iter().filter(|row| row.subject_id == subject);
    let row = own.next()?;
    if own.next().is_some()
        || row.tenant_id != *project
        || row.source_observation_id != candidate.source_observation_id
        || row.snapshot_ordinal == 0
        || row.snapshot_ordinal > plan.known_count
        || row.state != CohortItemState::Pending
        || row.operation_id.is_some()
    {
        return None;
    }
    Some((
        plan.migration_id.clone(),
        subject,
        plan.version,
        instruction(&plan.instruction_ru, &plan.instruction_en)?,
    ))
}

#[test]
fn ft_migration_notice_window_and_plain_text() {
    let pin = IngressCoordinates {
        project_id: "ft-project-test".into(),
        resource_id: "group".into(),
        binding_epoch: 1,
        binding_id: "binding".into(),
        binding_version: 1,
        credential_epoch: 1,
        custody_receipt_id: "receipt".into(),
        bot_id: "9".into(),
        resource_version: 1,
        provider_chat_id: "-42".into(),
    };
    let mut state = MfaState::default();
    let mut plan = MigrationPlanRecord {
        migration_id: "plan".into(),
        tenant_id: pin.project_id.clone(),
        resource_id: pin.resource_id.clone(),
        binding_epoch: 1,
        version: 2,
        state: MigrationPlanState::Running,
        created_at_secs: 1,
        updated_at_secs: 10,
        notice_at: 20,
        deadline_at: 400,
        ..Default::default()
    };
    state
        .migration
        .plans
        .insert(plan.migration_id.clone(), plan.clone());
    for (sent, now, ok) in [
        (20, 319, true),
        (20, 320, false),
        (19, 20, false),
        (21, 20, false),
        (399, 400, false),
    ] {
        assert_eq!(running(&state, &pin, sent, now).is_some(), ok);
    }
    plan.migration_id = "other".into();
    state
        .migration
        .plans
        .insert(plan.migration_id.clone(), plan);
    assert!(running(&state, &pin, 20, 20).is_none());
    assert_eq!(instruction("Один", "One").as_deref(), Some("Один\n\nOne"));
    assert!(instruction("<b>Текст</b>", "Text").is_none());
    assert!(instruction(&"😀".repeat(2046), "OK").is_some());
    assert!(instruction(&"😀".repeat(2047), "OK").is_none());
}
