//! DEV-28 Wave 2 (S2 ownership): Durable observed route evidence, provider event
//! deduplication (`(provider, binding_id, update_key)`), deterministic first/last
//! touch projection ordered by `(accepted_at_secs, evidence_id)`, and provenance separation.
//!
//! Initial Wave 1 compileable stub scaffolded by S1; S2 owns full implementation in Wave 2.
#![allow(dead_code, unused_variables)]

use super::model::{AttributionTouchHistoryRecord, OnboardingError, OnboardingState};
use serde_json::Value;

/// Records a durable server-verified observed route touch if `(provider, binding_id, update_key)`
/// has not already been deduplicated in `onboarding.event_dedup_keys`.
/// Returns `Ok((inserted, record_opt))`.
#[allow(clippy::too_many_arguments)]
pub fn record_observed_route(
    onboarding: &mut OnboardingState,
    tenant_id: &str,
    community_id: &str,
    subject_id: &str,
    entry_generation: u64,
    provider: &str,
    binding_id: &str,
    update_key: &str,
    observed_invite: Option<&str>,
    campaign_id: Option<&str>,
    campaign_revision: Option<u64>,
    observed_category_tag: Option<&str>,
    observed_synthetic: bool,
    provenance: &str,
    observed_at_secs: Option<i64>,
    accepted_at_secs: i64,
) -> Result<(bool, Option<AttributionTouchHistoryRecord>), OnboardingError> {
    Err(OnboardingError::invalid_state("DEV28_WAVE2_S2_STUB"))
}

/// Pure derived first/last touch query over `onboarding.touch_history` ordered
/// deterministically by `(accepted_at_secs, evidence_id)`.
pub fn first_last_for_scope<'a>(
    onboarding: &'a OnboardingState,
    tenant_id: &str,
    community_id: &str,
    subject_id: &str,
) -> (
    Option<&'a AttributionTouchHistoryRecord>,
    Option<&'a AttributionTouchHistoryRecord>,
) {
    (None, None)
}

/// Handles `POST /v2/testing/attribution-event` (`kind: "OBSERVED_ROUTE"`).
pub fn handle_testing_observed_route(
    onboarding: &mut OnboardingState,
    payload: &Value,
    now_secs: i64,
) -> Result<Value, OnboardingError> {
    Err(OnboardingError::invalid_state("DEV28_WAVE2_S2_STUB"))
}
