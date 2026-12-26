//! Aggregate delivery status only. A sent notice does not imply it was read.
use super::*;
use crate::core_ops::{
    ft_projects,
    migration::{
        authz,
        model::{MigrationCapability, is_valid_opaque_id},
    },
};

const MAX_SAFE: u64 = (1 << 53) - 1;

fn valid_counts(total: u64, counts: [u64; 5]) -> bool {
    let [not_requested, reserved, sent, unknown, acknowledged] = counts;
    total <= MAX_SAFE
        && acknowledged <= sent
        && [not_requested, reserved, sent, unknown]
            .into_iter()
            .try_fold(0u64, u64::checked_add)
            == Some(total)
}

// The caller resolved t via tenant_target in this same locked snapshot.
pub(super) fn read(
    state: &MfaState,
    t: &Target,
    subject: &str,
    migration_id: &str,
    expected_version: u64,
    now: i64,
) -> Result<Value> {
    if !is_valid_opaque_id(migration_id) || !(1..=MAX_SAFE).contains(&expected_version) {
        return Err(INVALID);
    }
    let project = &t.project_id;
    if !project.starts_with("ft-project-") {
        return Err(DENIED);
    }
    check_owner(state, t, subject, now)?;
    let owner_epoch = state
        .authority
        .projects
        .get(project)
        .ok_or(DENIED)?
        .ownership_epoch;
    if owner_epoch == 0 || owner_epoch != t.ownership_epoch {
        return Err(DENIED);
    }
    let bot = state.byob.bindings.get(&t.binding_id).ok_or(DENIED)?;
    ft_projects::verify_personal(state, subject, project, &bot.audience, now)
        .map_err(|_| DENIED)?;
    authz::require_migration_capability(
        &state.authority,
        &state.migration,
        project,
        subject,
        MigrationCapability::MigrationRead,
        now,
    )
    .map_err(|_| DENIED)?;

    let home = state.ux_home.projects.get(project).ok_or(DENIED)?;
    let group = state
        .management_ops
        .resources
        .get(&t.resource_id)
        .ok_or(DENIED)?;
    let binding = state
        .management_ops
        .bindings
        .get(&t.binding_id)
        .ok_or(DENIED)?;
    let plan = state.migration.plans.get(migration_id).ok_or(DENIED)?;
    if plan.migration_id != migration_id
        || plan.tenant_id != *project
        || plan.resource_id != t.resource_id
        || plan.community_id.is_empty()
        || plan.community_id != home.community_id
        || plan.community_id != group.community_id
        || group.tenant_id != *project
        || group.resource_id != t.resource_id
        || t.binding_epoch == 0
        || plan.binding_epoch != t.binding_epoch
        || binding.binding_id != t.binding_id
        || binding.binding_state != "ACTIVE"
        || binding.project_id != *project
        || binding.primary_resource_id != t.resource_id
        || binding.bot_id != t.bot_id
        || binding.binding_epoch != t.binding_epoch
        || binding.version != t.binding_version
        || binding.credential_epoch != t.credential_epoch
        || binding.custody_receipt_id != bot.custody_receipt_id
        || bot.id != t.binding_id
        || bot.status != BindingStatus::Active
        || bot.project_id != *project
        || bot.primary_resource_id != t.resource_id
        || bot.bot_id != t.bot_id
        || bot.ownership_epoch != t.ownership_epoch
        || bot.epoch != t.binding_epoch
        || bot.version != t.binding_version
        || bot.credential_epoch != t.credential_epoch
    {
        return Err(DENIED);
    }
    if plan.version != expected_version {
        return Err(CONFLICT);
    }
    let counts = super::notice_counts::counts(&state.migration, plan, t, now)?;
    if !valid_counts(plan.known_count, counts) {
        return Err(CONFLICT);
    }
    let [not_requested, reserved, sent, unknown, acknowledged] = counts;
    Ok(json!({
        "project_id": project,
        "binding_id": t.binding_id,
        "resource_id": t.resource_id,
        "migration_id": plan.migration_id,
        "version": plan.version,
        "total": plan.known_count,
        "not_requested": not_requested,
        "reserved": reserved,
        "sent": sent,
        "acknowledged": acknowledged,
        "unknown": unknown,
    }))
}

#[test]
fn ft_migration_notice_summary_requires_exact_safe_total() {
    assert!(valid_counts(10, [1, 2, 3, 4, 3]));
    assert!(valid_counts(MAX_SAFE, [0, 0, 0, MAX_SAFE, 0]));
    assert!(!valid_counts(10, [1, 2, 3, 4, 4]));
    assert!(!valid_counts(9, [1, 2, 3, 4, 3]));
    assert!(!valid_counts(MAX_SAFE + 1, [MAX_SAFE, 1, 0, 0, 0]));
    assert!(!valid_counts(0, [u64::MAX, 1, 0, 0, 0]));
}
