//! DEV-28 Wave 2 (S4 ownership): Confirmed `LEFT_ABSENT -> PRESENT` entry generation
//! tracking, retry/expiry vs reentry separation, and `REUSED_FORM` eligibility.
//!
//! Initial Wave 1 compileable stub scaffolded by S1; S4 owns full implementation in Wave 2.
#![allow(dead_code, unused_variables)]

use super::model::{
    EntryGenerationEventKind, EntryGenerationRecord, OnboardingError, OnboardingState,
};
use serde_json::Value;

/// Records a trusted synthetic admission observation (`INITIAL_PRESENT`, `LEFT_ABSENT`,
/// `REENTER_PRESENT`, etc.), advancing `entry_generation` strictly on confirmed
/// `LEFT_ABSENT -> PRESENT` transitions and never on app opens or duplicates.
/// Returns `Ok((mutated, record))`.
pub fn record_admission_observation(
    onboarding: &mut OnboardingState,
    tenant_id: &str,
    community_id: &str,
    subject_id: &str,
    kind: EntryGenerationEventKind,
    dedup_key: Option<&str>,
    now_secs: i64,
) -> Result<(bool, EntryGenerationRecord), OnboardingError> {
    Err(OnboardingError::invalid_state("DEV28_WAVE2_S4_STUB"))
}

/// Returns the latest active `entry_generation` (`>= 1`) for `(tenant_id, community_id, subject_id)`.
pub fn current_entry_generation(
    onboarding: &OnboardingState,
    tenant_id: &str,
    community_id: &str,
    subject_id: &str,
) -> u64 {
    let key = OnboardingState::entry_generation_key(tenant_id, community_id, subject_id);
    onboarding
        .entry_generations
        .get(&key)
        .and_then(|list| list.iter().map(|r| r.entry_generation).max())
        .unwrap_or(1)
}

/// Computes `(confirmed_reentry_numerator, known_history_generation_denominator)` for `[from_secs, to_secs)`.
pub fn confirmed_reentry_stats(
    onboarding: &OnboardingState,
    tenant_id: &str,
    community_id: Option<&str>,
    from_secs: i64,
    to_secs: i64,
) -> (u64, u64) {
    let _ = (onboarding, tenant_id, community_id, from_secs, to_secs);
    (0, 0)
}

/// Handles `POST /v2/testing/attribution-event` (`kind: "REENTRY_OBSERVATION"`).
pub fn handle_testing_reentry_observation(
    onboarding: &mut OnboardingState,
    payload: &Value,
    now_secs: i64,
) -> Result<Value, OnboardingError> {
    Err(OnboardingError::invalid_state("DEV28_WAVE2_S4_STUB"))
}
