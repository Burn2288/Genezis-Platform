//! DEV-29 Wave 2 (S2 ownership): Unified `CR-01.resource.update.v1` + atomic
//! `IP-entry-policy.write.v1`, fail-closed `STRICT` prerequisites validation, and
//! frozen entry policy snapshots on `CR-04.onboarding.start.v1`.
//!
//! Initial Wave 1 seam stub scaffolded by S1 (preserves DEV-26 `CR-01.resource.update.v1`
//! delegation immediately); S2 owns full implementation in Wave 2.
#![allow(dead_code, unused_variables)]

use super::{
    EntryContext, EntryOutcome, map_management_error,
    model::{EntryControlState, EntryError},
};
use crate::{
    authority::model::AuthorityState,
    core_ops::{
        management_ops::{self, ManagementOpsState},
        onboarding::model::OnboardingState,
    },
    mfa::step_up::StepUpState,
};
use serde_json::Value;

/// Unified handler for `CR-01.resource.update.v1`: preserves DEV-26 name updates and
/// handles DEV-29 `entry_mode` / `initial_space_ids` / `expected_policy_revision` updates
/// atomically with `IP-entry-policy.write.v1`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn handle_resource_update_unified(
    authority: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
    onboarding: &mut OnboardingState,
    entry: &mut EntryControlState,
    ctx: &EntryContext<'_>,
    req_val: &Value,
) -> Result<EntryOutcome, EntryError> {
    let actor = ctx.as_actor_context();
    let out = management_ops::handle_resource_update(authority, mgmt, step_up, &actor, req_val)
        .map_err(map_management_error)?;
    Ok(EntryOutcome {
        envelope: out.envelope,
        mutated: out.mutated,
    })
}

/// Freezes the current published `EntryPolicyRecord` snapshot onto an `EntryEpisodeRecord`
/// whenever `CR-04.onboarding.start.v1` succeeds inside the same PostgreSQL UOW.
pub fn sync_frozen_policy_on_onboarding_start(
    entry: &mut EntryControlState,
    onboarding: &OnboardingState,
    subject_id: &str,
    req_val: &Value,
    start_envelope: &Value,
    now_secs: i64,
) {
    let _ = (entry, onboarding, subject_id, req_val, start_envelope, now_secs);
}
