//! DEV-29 Wave 2 (S4 ownership): `FC-ENTRY-FLEXIBLE` + `CR-08.restriction.{apply,lift}.v1`
//! and `CR-04.entry.action.v1` (`COMPLETE_FLEXIBLE_ONBOARDING`): supergroup restriction
//! lifecycle, BasicGroup reject, and strict isolation from independent `MANUAL`/`SPAM`/`ABUSE`
//! sanctions.
//!
//! Initial Wave 1 seam stub scaffolded by S1; S4 owns full implementation in Wave 2.
#![allow(dead_code, unused_variables)]

use super::{
    EntryContext, EntryOutcome,
    model::{EntryControlState, EntryError},
};
use crate::{authority::model::AuthorityState, core_ops::onboarding::model::OnboardingState};
use serde_json::Value;

/// Handles `CR-08.restriction.apply.v1` (supergroup `can_restrict_members` only).
pub fn handle_restriction_apply(
    authority: &AuthorityState,
    entry: &mut EntryControlState,
    ctx: &EntryContext<'_>,
    req_val: &Value,
) -> Result<EntryOutcome, EntryError> {
    Err(EntryError::invalid_state("DEV29_WAVE2_S4_STUB"))
}

/// Handles `CR-08.restriction.lift.v1` (`IN_FORCE -> LIFTED` without touching independent sanctions).
pub fn handle_restriction_lift(
    authority: &AuthorityState,
    entry: &mut EntryControlState,
    ctx: &EntryContext<'_>,
    req_val: &Value,
) -> Result<EntryOutcome, EntryError> {
    Err(EntryError::invalid_state("DEV29_WAVE2_S4_STUB"))
}

/// Handles `CR-04.entry.action.v1` (`intent: "COMPLETE_FLEXIBLE_ONBOARDING"`).
pub fn handle_complete_flexible_onboarding(
    authority: &AuthorityState,
    onboarding: &mut OnboardingState,
    entry: &mut EntryControlState,
    ctx: &EntryContext<'_>,
    req_val: &Value,
) -> Result<EntryOutcome, EntryError> {
    Err(EntryError::invalid_state("DEV29_WAVE2_S4_STUB"))
}
