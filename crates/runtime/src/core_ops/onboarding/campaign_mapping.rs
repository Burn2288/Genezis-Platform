//! DEV-28 Wave 2 (S3 ownership): Versioned `CampaignMappingRevision` publish/activate/resolve,
//! historical revision immutability, inert inactive rows, and canonical `CR-05.source.read.v1`
//! `quality` classification (`OBSERVED` | `SELF_REPORTED` | `CONFLICT` | `UNKNOWN`).
//!
//! Initial Wave 1 compileable stub scaffolded by S1; S3 owns full implementation in Wave 2.
#![allow(dead_code, unused_variables)]

use super::model::{
    CampaignMappingRevisionRecord, CampaignRouteRule, ChoiceKind, OnboardingError, OnboardingState,
};
use serde_json::Value;

/// Publishes and activates a new immutable `CampaignMappingRevisionRecord` for `(tenant_id, community_id)`
/// without retroactively altering historical touches bound to older revisions.
pub fn publish_and_activate_mapping(
    onboarding: &mut OnboardingState,
    tenant_id: &str,
    community_id: &str,
    mapping_id: &str,
    routes: Vec<CampaignRouteRule>,
    effective_at_secs: i64,
    now_secs: i64,
) -> Result<CampaignMappingRevisionRecord, OnboardingError> {
    Err(OnboardingError::invalid_state("DEV28_WAVE2_S3_STUB"))
}

/// Resolves an `observed_invite` against the currently active `CampaignMappingRevisionRecord`
/// for `(tenant_id, community_id)`, returning `Some((campaign_id, revision, category_tag))`.
pub fn resolve_active_campaign(
    onboarding: &OnboardingState,
    tenant_id: &str,
    community_id: &str,
    observed_invite: &str,
) -> Option<(String, u64, String)> {
    let _ = (onboarding, tenant_id, community_id, observed_invite);
    None
}

/// Canonical `CR-05.source.read.v1` evidence quality classifier
/// (`"OBSERVED"` | `"SELF_REPORTED"` | `"CONFLICT"` | `"UNKNOWN"`).
pub fn classify_evidence_quality(
    observed_invite: Option<&str>,
    campaign_id: Option<&str>,
    observed_category_tag: Option<&str>,
    self_report_choice_kind: Option<ChoiceKind>,
    self_report_category_tag: Option<&str>,
) -> &'static str {
    let _ = (
        observed_invite,
        campaign_id,
        observed_category_tag,
        self_report_choice_kind,
        self_report_category_tag,
    );
    "UNKNOWN"
}

/// Handles `POST /v2/testing/attribution-event` (`kind: "CAMPAIGN_MAPPING_PUBLISH"`).
pub fn handle_testing_campaign_mapping_publish(
    onboarding: &mut OnboardingState,
    payload: &Value,
    now_secs: i64,
) -> Result<Value, OnboardingError> {
    Err(OnboardingError::invalid_state("DEV28_WAVE2_S3_STUB"))
}
