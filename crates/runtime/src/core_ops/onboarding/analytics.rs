//! DEV-28 Wave 2 (S7 ownership): Live Traffic Attribution & Cohort Analytics engine
//! (`CR-05.analytics.read.v1`, `CR-04.onboarding.projection.v1` `view: "ANALYTICS"`,
//! `FIRST_ADMISSION_ATTEMPT_COHORT`, `FROZEN_FORM_VERSION_NO_INFERRED_MERGE`,
//! small-group + complement suppression `min_group_size=3`, and control cohort seeder).
//!
//! Security & domain invariants:
//! - Strictly enforces `OnboardingCapability::SourceAggregateRead` (`source.aggregate.read`).
//!   Cross-tenant reads are rejected fail-closed (`404 NOT_FOUND` / `403 FORBIDDEN`).
//! - Never reads or emits personal answers (`other_text` never creates sub-groups or appears
//!   in output) and immediately excludes deleted / deletion-pending submissions via
//!   `privacy_bridge::is_submission_hidden_by_privacy`.
//! - Snapshot cursor pinning: encodes `(community_scope, from, to, as_of, offset, watermark_epoch)`
//!   within `<= 128` bytes and rejects filter changes or watermark drift with `409 VERSION_CONFLICT`.
//! - Small-group + complement suppression (`min_group_size = 3`): prevents exact arithmetic
//!   reconstruction of suppressed counts via totals or pagination.
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains, zero ambient clocks).

use super::{
    OnboardingContext, OnboardingOutcome, SecurityReferencesInput, WireScopeSelector,
    campaign_mapping, ensure_not_bootstrap, format_utc_rfc3339,
    model::{
        AttributionTouchHistoryRecord, AttributionTouchRecord, CampaignRouteRule, ChoiceKind,
        DEFAULT_SUBMISSION_TTL_SECS, EntryGenerationEventKind, FormChoiceRecord, FormVersionRecord,
        FormVersionState, LocalizedText, OnboardingCapability, OnboardingError, OnboardingState,
        OnboardingSubmissionRecord, RulesVersionRecord, SourceAnswer, SubmissionState,
        has_capability, has_tenant_capability, is_valid_opaque_id, resolve_choice_label,
        serialize_form_text,
    },
    privacy_bridge, reentry, touch_history, wrap_ok,
};
use crate::privacy::model::PrivacyState;
use crate::core_ops::access_queue::model::{AccessQueueState, AccessRequestKind, AccessRequestState};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::DateTime;
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

mod touches;
#[cfg(all(test, feature = "ft-provisioning", target_os = "linux"))]
mod live_reentry_tests;

const POPULATION_NAME: &str = "FIRST_ADMISSION_ATTEMPT_COHORT";
const MEANING_SOURCE: &str = "FROZEN_FORM_VERSION_NO_INFERRED_MERGE";
const DEFAULT_PAGE_LIMIT: usize = 25;
const MAX_PAGE_LIMIT: usize = 100;
const DEFAULT_PROJECTION_WINDOW_SECS: i64 = 30 * 24 * 60 * 60;

// ============================================================================
// Wire Request & Cursor Types
// ============================================================================

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct AnalyticsPageInput {
    #[serde(default)]
    limit: Option<u64>,
    #[serde(default)]
    cursor: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AnalyticsReadInput {
    from: String,
    to: String,
    #[serde(default)]
    as_of: Option<String>,
    #[serde(default)]
    page: Option<AnalyticsPageInput>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AnalyticsReadRequest {
    request_id: String,
    scope: WireScopeSelector,
    input: AnalyticsReadInput,
    #[serde(default, rename = "security_references")]
    _security_references: Option<SecurityReferencesInput>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct AnalyticsProjectionInput {
    #[serde(default)]
    community_id: Option<String>,
    #[serde(default)]
    view: Option<String>,
    #[serde(default)]
    from: Option<String>,
    #[serde(default)]
    to: Option<String>,
    #[serde(default)]
    as_of: Option<String>,
    #[serde(default)]
    page: Option<AnalyticsPageInput>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AnalyticsProjectionRequest {
    request_id: String,
    scope: WireScopeSelector,
    #[serde(default)]
    input: AnalyticsProjectionInput,
    #[serde(default, rename = "security_references")]
    _security_references: Option<SecurityReferencesInput>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct DecodedCursor {
    comm_token: String,
    from_secs: i64,
    to_secs: i64,
    as_of_secs: i64,
    offset: usize,
    watermark_epoch: u64,
}

fn short_hash_hex(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    let digest = hasher.finalize();
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(16);
    for &b in &digest[..8] {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn community_cursor_token(community_id: Option<&str>) -> String {
    match community_id {
        None => "*".to_owned(),
        Some(cid) => {
            if cid.len() <= 32 && !cid.contains('|') {
                cid.to_owned()
            } else {
                format!("h:{}", short_hash_hex(cid))
            }
        }
    }
}

fn encode_cursor(
    community_id: Option<&str>,
    from_secs: i64,
    to_secs: i64,
    as_of_secs: i64,
    offset: usize,
    watermark_epoch: u64,
) -> String {
    let comm_token = community_cursor_token(community_id);
    let raw = format!(
        "v1|{comm_token}|{from_secs}|{to_secs}|{as_of_secs}|{offset}|{watermark_epoch}"
    );
    URL_SAFE_NO_PAD.encode(raw.as_bytes())
}

fn decode_cursor(cursor: &str) -> Result<DecodedCursor, OnboardingError> {
    if cursor.is_empty() || cursor.len() > 128 {
        return Err(OnboardingError::invalid_request_field(
            "ANALYTICS_CURSOR_INVALID",
            "input.page.cursor",
            "FORMAT",
        ));
    }
    let decoded_bytes = URL_SAFE_NO_PAD.decode(cursor.as_bytes()).map_err(|_| {
        OnboardingError::invalid_request_field(
            "ANALYTICS_CURSOR_INVALID",
            "input.page.cursor",
            "FORMAT",
        )
    })?;
    let raw = String::from_utf8(decoded_bytes).map_err(|_| {
        OnboardingError::invalid_request_field(
            "ANALYTICS_CURSOR_INVALID",
            "input.page.cursor",
            "FORMAT",
        )
    })?;
    let parts: Vec<&str> = raw.split('|').collect();
    if parts.len() != 7 || parts[0] != "v1" {
        return Err(OnboardingError::invalid_request_field(
            "ANALYTICS_CURSOR_INVALID",
            "input.page.cursor",
            "FORMAT",
        ));
    }
    let from_secs = parts[2].parse::<i64>().map_err(|_| {
        OnboardingError::invalid_request_field(
            "ANALYTICS_CURSOR_INVALID",
            "input.page.cursor",
            "FORMAT",
        )
    })?;
    let to_secs = parts[3].parse::<i64>().map_err(|_| {
        OnboardingError::invalid_request_field(
            "ANALYTICS_CURSOR_INVALID",
            "input.page.cursor",
            "FORMAT",
        )
    })?;
    let as_of_secs = parts[4].parse::<i64>().map_err(|_| {
        OnboardingError::invalid_request_field(
            "ANALYTICS_CURSOR_INVALID",
            "input.page.cursor",
            "FORMAT",
        )
    })?;
    let offset = parts[5].parse::<usize>().map_err(|_| {
        OnboardingError::invalid_request_field(
            "ANALYTICS_CURSOR_INVALID",
            "input.page.cursor",
            "FORMAT",
        )
    })?;
    let watermark_epoch = parts[6].parse::<u64>().map_err(|_| {
        OnboardingError::invalid_request_field(
            "ANALYTICS_CURSOR_INVALID",
            "input.page.cursor",
            "FORMAT",
        )
    })?;

    Ok(DecodedCursor {
        comm_token: parts[1].to_owned(),
        from_secs,
        to_secs,
        as_of_secs,
        offset,
        watermark_epoch,
    })
}

fn parse_utc_rfc3339_z(raw: &str, field: &str) -> Result<i64, OnboardingError> {
    if !raw.ends_with('Z') {
        return Err(OnboardingError::invalid_request_field(
            "TIMESTAMP_UTC_Z_REQUIRED",
            field,
            "FORMAT",
        ));
    }
    DateTime::parse_from_rfc3339(raw)
        .map(|dt| dt.timestamp())
        .map_err(|_| OnboardingError::invalid_request_field("TIMESTAMP_INVALID", field, "FORMAT"))
}

// ============================================================================
// Authoritative Cohort Analytics Computation Engine (Single Pass)
// ============================================================================

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
struct SourceGroupKey {
    form_id: String,
    form_version: u64,
    choice_id: Option<String>,
    campaign_id: Option<String>,
    campaign_revision: Option<u64>,
}

#[derive(Clone, Debug)]
struct ComputedSourceGroup {
    form_id: String,
    form_version: u64,
    choice_id: Option<String>,
    choice_label: Option<String>,
    campaign_id: Option<String>,
    campaign_revision: Option<u64>,
    completed_count: u64,
    unknown_count: u64,
    suppressed: bool,
}

impl ComputedSourceGroup {
    fn to_schema_json(&self) -> Value {
        json!({
            "form_id": self.form_id,
            "form_version": self.form_version,
            "choice_id": self.choice_id,
            "choice_label": self.choice_label,
            "campaign_id": self.campaign_id,
            "campaign_revision": self.campaign_revision,
            "completed_count": self.completed_count,
            "unknown_count": self.unknown_count,
            "suppressed": self.suppressed,
            "meaning_source": MEANING_SOURCE,
        })
    }
}

#[derive(Clone, Debug)]
struct RateMetric {
    numerator: u64,
    denominator: u64,
    suppressed: bool,
}

impl RateMetric {
    fn to_json(&self) -> Value {
        json!({
            "numerator": self.numerator,
            "denominator": self.denominator,
            "suppressed": self.suppressed,
        })
    }
}

#[derive(Clone, Debug)]
struct DiscrepancyMetric {
    numerator: u64,
    denominator: u64,
    excluded_non_comparable_count: u64,
    suppressed: bool,
}

impl DiscrepancyMetric {
    fn to_json(&self) -> Value {
        json!({
            "numerator": self.numerator,
            "denominator": self.denominator,
            "excluded_non_comparable_count": self.excluded_non_comparable_count,
            "suppressed": self.suppressed,
        })
    }
}

#[derive(Clone, Debug)]
struct ComputedAnalytics {
    admissions: Value,
    eligible_count: u64,
    answered_count: u64,
    unknown_count: u64,
    suppressed: bool,
    from_secs: i64,
    to_secs: i64,
    as_of_secs: i64,
    snapshot_watermark_secs: i64,
    read_at_secs: i64,
    coverage_complete: bool,
    source_groups_page: Vec<ComputedSourceGroup>,
    next_cursor: Option<String>,
    observed_coverage: RateMetric,
    campaign_coverage: RateMetric,
    discrepancy_rate: DiscrepancyMetric,
    confirmed_reentry_rate: RateMetric,
    suppressed_groups_count: u64,
    zero_denominator: bool,
    deleted_excluded_count: u64,
    analytics_watermark_epoch: u64,
    last_recalc_reason: String,
    display_timezone: String,
}

struct ObservedEvidence {
    has_observed: bool,
    campaign_id: Option<String>,
    campaign_revision: Option<u64>,
    observed_category_tag: Option<String>,
}

fn resolve_self_report_category_tag(choice: &FormChoiceRecord) -> Option<String> {
    if choice.kind != ChoiceKind::Known {
        return None;
    }
    match choice.choice_id.as_str() {
        "ch-tg" | "ch-telegram-channel" => Some("telegram_channel".to_owned()),
        "ch-yt" | "ch-youtube" => Some("youtube".to_owned()),
        "ch-partner" => Some("partner".to_owned()),
        "ch-friend-referral" => Some("member_referral".to_owned()),
        "ch-beta-direct" => Some("direct_invite".to_owned()),
        other => {
            let trimmed = other.strip_prefix("ch-").unwrap_or(other).trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.replace('-', "_"))
            }
        }
    }
}

fn lookup_historical_category_tag(
    onboarding: &OnboardingState,
    tenant_id: &str,
    community_id: &str,
    observed_invite: Option<&str>,
    campaign_id: Option<&str>,
    campaign_revision: Option<u64>,
) -> Option<String> {
    let cid = campaign_id?;
    let rev = campaign_revision?;
    for mapping in onboarding.campaign_mappings.values() {
        if mapping.tenant_id != tenant_id
            || mapping.community_id != community_id
            || mapping.revision != rev
        {
            continue;
        }
        for route in &mapping.routes {
            if route.campaign_id != cid {
                continue;
            }
            if let Some(inv) = observed_invite {
                if route.observed_invite == inv && !route.category_tag.is_empty() {
                    return Some(route.category_tag.clone());
                }
            } else if !route.category_tag.is_empty() {
                return Some(route.category_tag.clone());
            }
        }
    }
    None
}

fn resolve_observed_evidence_for_submission(
    onboarding: &OnboardingState,
    sub: &OnboardingSubmissionRecord,
    as_of_secs: i64,
) -> ObservedEvidence {
    // 1. Prefer durable DEV-28 touch_history ordered deterministically by
    //    (accepted_at_secs, evidence_id) within the submission's generation <= as_of.
    let mut matching_history: Vec<&AttributionTouchHistoryRecord> = onboarding
        .touch_history
        .iter()
        .filter(|h| {
            h.tenant_id == sub.tenant_id
                && h.community_id == sub.community_id
                && h.subject_id == sub.subject_id
                && h.entry_generation == sub.entry_generation
                && h.accepted_at_secs <= as_of_secs
                && (h.observed_invite.is_some() || h.campaign_id.is_some())
        })
        .collect();
    matching_history.sort_by(|a, b| {
        a.accepted_at_secs
            .cmp(&b.accepted_at_secs)
            .then_with(|| a.evidence_id.cmp(&b.evidence_id))
    });

    if let Some(hist) = matching_history.last() {
        let cat = hist.observed_category_tag.clone().or_else(|| {
            lookup_historical_category_tag(
                onboarding,
                &sub.tenant_id,
                &sub.community_id,
                hist.observed_invite.as_deref(),
                hist.campaign_id.as_deref(),
                hist.campaign_revision,
            )
        });
        return ObservedEvidence {
            has_observed: true,
            campaign_id: hist.campaign_id.clone(),
            campaign_revision: hist.campaign_revision,
            observed_category_tag: cat,
        };
    }

    // 2. Fallback to DEV-27 attribution_touches record bound to submission_id.
    if let Some(touch) = onboarding.attribution_touches.get(&sub.submission_id) {
        if touch.tenant_id == sub.tenant_id
            && touch.community_id == sub.community_id
            && touch.subject_id == sub.subject_id
            && (touch.observed_invite.is_some() || touch.campaign_id.is_some())
        {
            let cat = lookup_historical_category_tag(
                onboarding,
                &sub.tenant_id,
                &sub.community_id,
                touch.observed_invite.as_deref(),
                touch.campaign_id.as_deref(),
                touch.campaign_revision,
            );
            return ObservedEvidence {
                has_observed: true,
                campaign_id: touch.campaign_id.clone(),
                campaign_revision: touch.campaign_revision,
                observed_category_tag: cat,
            };
        }
    }

    ObservedEvidence {
        has_observed: false,
        campaign_id: None,
        campaign_revision: None,
        observed_category_tag: None,
    }
}

fn fallback_confirmed_reentry_stats(
    onboarding: &OnboardingState,
    tenant_id: &str,
    allowed_communities: &BTreeSet<String>,
    from_secs: i64,
    to_secs: i64,
) -> (u64, u64) {
    let mut reentry_num: u64 = 0;
    let mut known_den: u64 = 0;

    for records in onboarding.entry_generations.values() {
        let mut sorted: Vec<_> = records
            .iter()
            .filter(|r| {
                r.tenant_id == tenant_id
                    && allowed_communities.contains(&r.community_id)
                    && r.confirmed_present
            })
            .collect();
        sorted.sort_by_key(|r| (r.entry_generation, r.created_at_secs));

        let mut seen_earlier_confirmed = false;
        for rec in sorted {
            let ts = rec.entered_at_secs.unwrap_or(rec.created_at_secs);
            let in_window = ts >= from_secs && ts < to_secs;
            if in_window {
                known_den = known_den.saturating_add(1);
                if seen_earlier_confirmed || rec.entry_generation > 1 {
                    reentry_num = reentry_num.saturating_add(1);
                }
            }
            seen_earlier_confirmed = true;
        }
    }

    (reentry_num, known_den)
}

fn resolve_allowed_communities(
    onboarding: &OnboardingState,
    subject_id: &str,
    tenant_id: &str,
    community_filter: Option<&str>,
) -> Result<BTreeSet<String>, OnboardingError> {
    if let Some(cid) = community_filter {
        if !is_valid_opaque_id(cid) {
            return Err(OnboardingError::invalid_request_field(
                "COMMUNITY_ID_INVALID",
                "scope.resource_id",
                "FORMAT",
            ));
        }
        let Some(comm) = onboarding.communities.get(cid) else {
            return Err(OnboardingError::not_found("COMMUNITY_NOT_FOUND"));
        };
        if comm.tenant_id != tenant_id {
            return Err(OnboardingError::not_found("COMMUNITY_NOT_FOUND"));
        }
        if !has_capability(
            onboarding,
            subject_id,
            tenant_id,
            cid,
            OnboardingCapability::SourceAggregateRead,
        ) {
            return Err(OnboardingError::forbidden("SOURCE_AGGREGATE_READ_REQUIRED"));
        }
        let mut set = BTreeSet::new();
        set.insert(cid.to_owned());
        return Ok(set);
    }

    if !has_tenant_capability(
        onboarding,
        subject_id,
        tenant_id,
        OnboardingCapability::SourceAggregateRead,
    ) {
        return Err(OnboardingError::forbidden("SOURCE_AGGREGATE_READ_REQUIRED"));
    }

    let mut set = BTreeSet::new();
    for comm in onboarding.communities.values() {
        if comm.tenant_id == tenant_id
            && has_capability(
                onboarding,
                subject_id,
                tenant_id,
                &comm.community_id,
                OnboardingCapability::SourceAggregateRead,
            )
        {
            set.insert(comm.community_id.clone());
        }
    }
    Ok(set)
}

#[allow(clippy::too_many_arguments)]
fn compute_cohort_analytics(
    queue: Option<&AccessQueueState>,
    onboarding: &OnboardingState,
    privacy: &PrivacyState,
    ctx: &OnboardingContext<'_>,
    tenant_id: &str,
    community_filter: Option<&str>,
    from_secs: i64,
    to_secs: i64,
    explicit_as_of: Option<i64>,
    page_opt: Option<&AnalyticsPageInput>,
) -> Result<ComputedAnalytics, OnboardingError> {
    let allowed_communities =
        resolve_allowed_communities(onboarding, ctx.subject_id, tenant_id, community_filter)?;

    let limit = match page_opt.and_then(|p| p.limit) {
        Some(v) => {
            if v < 1 || v > MAX_PAGE_LIMIT as u64 {
                return Err(OnboardingError::invalid_request_field(
                    "ANALYTICS_PAGE_LIMIT_INVALID",
                    "input.page.limit",
                    "RANGE",
                ));
            }
            v as usize
        }
        None => DEFAULT_PAGE_LIMIT,
    };

    let current_watermark_epoch = onboarding.analytics_watermark_epoch;
    let expected_comm_token = community_cursor_token(community_filter);

    let (as_of_secs, offset) = match page_opt.and_then(|p| p.cursor.as_deref()) {
        Some(cursor_str) => {
            let decoded = decode_cursor(cursor_str)?;
            if decoded.comm_token != expected_comm_token
                || decoded.from_secs != from_secs
                || decoded.to_secs != to_secs
                || decoded.watermark_epoch != current_watermark_epoch
            {
                return Err(OnboardingError::version_conflict(
                    "ANALYTICS_SNAPSHOT_STALE",
                ));
            }
            if let Some(req_as_of) = explicit_as_of {
                if req_as_of != decoded.as_of_secs {
                    return Err(OnboardingError::version_conflict(
                        "ANALYTICS_SNAPSHOT_STALE",
                    ));
                }
            }
            (decoded.as_of_secs, decoded.offset)
        }
        None => (explicit_as_of.unwrap_or(ctx.now_secs), 0usize),
    };

    if from_secs >= to_secs {
        return Err(OnboardingError::invalid_request_field(
            "ANALYTICS_WINDOW_INVALID",
            "input.from",
            "RANGE",
        ));
    }
    if to_secs > as_of_secs {
        return Err(OnboardingError::invalid_request_field(
            "ANALYTICS_AS_OF_BEFORE_TO",
            "input.as_of",
            "RANGE",
        ));
    }

    // 1. Group submissions by unique FIRST_ADMISSION_ATTEMPT_COHORT episode
    //    (community_id, subject_id, entry_generation).
    let mut episodes: BTreeMap<(String, String, u64), Vec<&OnboardingSubmissionRecord>> =
        BTreeMap::new();
    let mut deleted_excluded_count: u64 = 0;
    let mut hidden_entries = BTreeSet::new();

    for sub in onboarding.submissions.values() {
        if sub.tenant_id != tenant_id || !allowed_communities.contains(&sub.community_id) {
            continue;
        }
        let is_deleted =
            privacy_bridge::is_submission_hidden_by_privacy(onboarding, privacy, &sub.submission_id);
        let in_window = sub.created_at_secs >= from_secs && sub.created_at_secs < to_secs;
        if is_deleted && sub.entry_generation == 1 {
            hidden_entries.insert((&sub.community_id, &sub.subject_id));
        }
        if is_deleted && in_window {
            deleted_excluded_count = deleted_excluded_count.saturating_add(1);
        }
        episodes
            .entry((
                sub.community_id.clone(),
                sub.subject_id.clone(),
                sub.entry_generation,
            ))
            .or_default()
            .push(sub);
    }

    let mut raw_eligible_count: u64 = 0;
    let mut active_answered_subs: Vec<&OnboardingSubmissionRecord> = Vec::new();

    for subs in episodes.values() {
        let Some(first_created_at) = subs.iter().map(|s| s.created_at_secs).min() else {
            continue;
        };
        if first_created_at < from_secs || first_created_at >= to_secs {
            continue;
        }
        raw_eligible_count = raw_eligible_count.saturating_add(1);

        // Pick latest effective non-deleted SUBMITTED record accepted <= as_of_secs.
        let mut valid_submitted: Vec<&OnboardingSubmissionRecord> = subs
            .iter()
            .copied()
            .filter(|s| {
                s.state == SubmissionState::Submitted
                    && s.answer.is_some()
                    && !privacy_bridge::is_submission_hidden_by_privacy(
                        onboarding,
                        privacy,
                        &s.submission_id,
                    )
                    && s.submitted_at_secs.unwrap_or(s.last_activity_at_secs) <= as_of_secs
            })
            .collect();
        valid_submitted.sort_by(|a, b| {
            let ta = a.submitted_at_secs.unwrap_or(a.last_activity_at_secs);
            let tb = b.submitted_at_secs.unwrap_or(b.last_activity_at_secs);
            ta.cmp(&tb)
                .then_with(|| a.version.cmp(&b.version))
                .then_with(|| a.submission_id.cmp(&b.submission_id))
        });

        if let Some(effective) = valid_submitted.last() {
            active_answered_subs.push(*effective);
        }
    }

    // 2. Compute raw source groups & extended coverage / discrepancy metrics
    //    strictly in one pass over active non-deleted submitted cohort answers.
    let raw_answered_count = active_answered_subs.len() as u64;
    let mut raw_unknown_count: u64 = 0;
    let mut raw_observed_num: u64 = 0;
    let mut raw_campaign_num: u64 = 0;
    let mut raw_discrepancy_num: u64 = 0;
    let mut raw_comparable_den: u64 = 0;
    let mut raw_excluded_non_comparable: u64 = 0;

    let mut group_map: BTreeMap<SourceGroupKey, (Option<String>, u64, u64)> = BTreeMap::new();

    for sub in &active_answered_subs {
        let Some(ref answer) = sub.answer else {
            continue;
        };
        let frozen_choice = onboarding
            .get_form_version(&sub.form_id, sub.form_version)
            .and_then(|fv| fv.choices.iter().find(|c| c.choice_id == answer.choice_id));

        let is_unknown = frozen_choice.is_some_and(|c| c.kind == ChoiceKind::Unknown);
        if is_unknown {
            raw_unknown_count = raw_unknown_count.saturating_add(1);
        }
        let choice_label = frozen_choice.map(|c| resolve_choice_label(c, ctx.locale));
        let self_cat = frozen_choice.and_then(resolve_self_report_category_tag);

        let obs = resolve_observed_evidence_for_submission(onboarding, sub, as_of_secs);
        if obs.has_observed {
            raw_observed_num = raw_observed_num.saturating_add(1);
        }
        if obs.campaign_id.is_some() && obs.campaign_revision.is_some() {
            raw_campaign_num = raw_campaign_num.saturating_add(1);
        }

        match (obs.observed_category_tag.as_deref(), self_cat.as_deref()) {
            (Some(obs_tag), Some(s_tag)) if !obs_tag.is_empty() && !s_tag.is_empty() => {
                raw_comparable_den = raw_comparable_den.saturating_add(1);
                if !obs_tag.eq_ignore_ascii_case(s_tag) {
                    raw_discrepancy_num = raw_discrepancy_num.saturating_add(1);
                }
            }
            _ => {
                raw_excluded_non_comparable = raw_excluded_non_comparable.saturating_add(1);
            }
        }

        let key = SourceGroupKey {
            form_id: sub.form_id.clone(),
            form_version: sub.form_version,
            choice_id: Some(answer.choice_id.clone()),
            campaign_id: obs.campaign_id,
            campaign_revision: obs.campaign_revision,
        };
        let entry = group_map.entry(key).or_insert((choice_label, 0, 0));
        entry.1 = entry.1.saturating_add(1);
        if is_unknown {
            entry.2 = entry.2.saturating_add(1);
        }
    }

    // 3. Confirmed reentry stats (delegates to S4 reentry::confirmed_reentry_stats with
    //    deterministic direct scan fallback over EntryGenerationRecord).
    let (reentry_num, reentry_den) = {
        let (n, d) = reentry::confirmed_reentry_stats(
            onboarding,
            tenant_id,
            community_filter,
            from_secs,
            to_secs,
        );
        if d > 0 {
            (n, d)
        } else {
            fallback_confirmed_reentry_stats(
                onboarding,
                tenant_id,
                &allowed_communities,
                from_secs,
                to_secs,
            )
        }
    };

    // 4. Small-group & complement suppression (`min_group_size = 3`).
    let policy_enabled = onboarding.suppression_policy.enabled;
    let min_k = if policy_enabled {
        onboarding.suppression_policy.min_group_size.max(1)
    } else {
        0
    };

    let zero_denominator = raw_eligible_count == 0 && raw_answered_count == 0;
    let mut top_suppressed = policy_enabled
        && ((raw_eligible_count > 0 && raw_eligible_count < min_k)
            || (raw_answered_count > 0 && raw_answered_count < min_k));

    let mut all_groups: Vec<ComputedSourceGroup> = group_map
        .into_iter()
        .map(|(k, (label, completed, unknown))| ComputedSourceGroup {
            form_id: k.form_id,
            form_version: k.form_version,
            choice_id: k.choice_id,
            choice_label: label,
            campaign_id: k.campaign_id,
            campaign_revision: k.campaign_revision,
            completed_count: completed,
            unknown_count: unknown,
            suppressed: false,
        })
        .collect();

    if !top_suppressed && policy_enabled && !all_groups.is_empty() {
        // Primary small-group pass: mark every group with 0 < completed_count < min_k.
        let mut suppressed_count = 0usize;
        for g in &mut all_groups {
            if g.completed_count > 0 && g.completed_count < min_k {
                g.suppressed = true;
                suppressed_count += 1;
            }
        }

        // Complement suppression: if exactly 1 group is suppressed, subtracting visible
        // groups from `answered_count` would reconstruct its exact hidden count.
        // Suppress the next smallest non-zero visible group (or top-level slice if none).
        if suppressed_count == 1 {
            let next_smallest_idx = all_groups
                .iter()
                .enumerate()
                .filter(|(_, g)| !g.suppressed && g.completed_count > 0)
                .min_by_key(|(_, g)| {
                    (
                        g.completed_count,
                        g.form_id.clone(),
                        g.form_version,
                        g.choice_id.clone(),
                        g.campaign_id.clone(),
                    )
                })
                .map(|(idx, _)| idx);

            if let Some(idx) = next_smallest_idx {
                all_groups[idx].suppressed = true;
            } else {
                top_suppressed = true;
            }
        }
    }

    // B28-01 Issue B (06_ONBOARDING.md:177): on a top-level suppressed slice, clear all
    // source groups so zero group rows, zero cursor, and zero group-count hints are emitted.
    if top_suppressed {
        all_groups.clear();
    }

    // Zero suppressed group counts as protocol placeholders, mask nullable identifying
    // fields (B28-01 Issue D), and track visible unknowns.
    let mut suppressed_groups_count: u64 = 0;
    let mut visible_unknown_sum: u64 = 0;
    for g in &mut all_groups {
        if g.suppressed {
            suppressed_groups_count = suppressed_groups_count.saturating_add(1);
            g.choice_id = None;
            g.choice_label = None;
            g.campaign_id = None;
            g.campaign_revision = None;
            g.completed_count = 0;
            g.unknown_count = 0;
        } else {
            visible_unknown_sum = visible_unknown_sum.saturating_add(g.unknown_count);
        }
    }

    let (eligible_count, answered_count, unknown_count) = if top_suppressed {
        (0, 0, 0)
    } else {
        // B28-01 Issue D: never leak a suppressed UNKNOWN group's exact count even when
        // mixed with visible (>= min_k) UNKNOWN groups.
        let hidden_unknown = raw_unknown_count.saturating_sub(visible_unknown_sum);
        let safe_unknown = if policy_enabled && hidden_unknown > 0 && hidden_unknown < min_k {
            visible_unknown_sum
        } else {
            raw_unknown_count
        };
        (raw_eligible_count, raw_answered_count, safe_unknown)
    };

    // Extended rate metrics respect the same small-group floor.
    let make_rate = |num: u64, den: u64| -> RateMetric {
        if top_suppressed || (policy_enabled && den > 0 && den < min_k) {
            RateMetric {
                numerator: 0,
                denominator: 0,
                suppressed: true,
            }
        } else {
            RateMetric {
                numerator: num,
                denominator: den,
                suppressed: false,
            }
        }
    };

    let observed_coverage = make_rate(raw_observed_num, raw_answered_count);
    let campaign_coverage = make_rate(raw_campaign_num, raw_answered_count);
    // B28-01 Issue A: always zero excluded_non_comparable_count when discrepancy_rate is
    // suppressed so answered_count - excluded_non_comparable_count cannot reconstruct den.
    let discrepancy_rate = if top_suppressed
        || (policy_enabled && raw_comparable_den > 0 && raw_comparable_den < min_k)
    {
        DiscrepancyMetric {
            numerator: 0,
            denominator: 0,
            excluded_non_comparable_count: 0,
            suppressed: true,
        }
    } else {
        DiscrepancyMetric {
            numerator: raw_discrepancy_num,
            denominator: raw_comparable_den,
            excluded_non_comparable_count: raw_excluded_non_comparable,
            suppressed: false,
        }
    };
    // B28-01 Issue C: enforce top_suppressed guard on confirmed_reentry_rate as well.
    let confirmed_reentry_rate =
        if top_suppressed || (policy_enabled && reentry_den > 0 && reentry_den < min_k) {
            RateMetric {
                numerator: 0,
                denominator: 0,
                suppressed: true,
            }
        } else {
            RateMetric {
                numerator: reentry_num,
                denominator: reentry_den,
                suppressed: false,
            }
        };

    // 5. Paginate deterministic source_groups with snapshot-pinned cursor.
    let (page_slice, next_cursor) = if top_suppressed {
        (Vec::new(), None)
    } else {
        let total_groups = all_groups.len();
        let slice = if offset >= total_groups {
            Vec::new()
        } else {
            let end = offset.saturating_add(limit).min(total_groups);
            all_groups[offset..end].to_vec()
        };
        let cursor = if offset.saturating_add(limit) < total_groups {
            Some(encode_cursor(
                community_filter,
                from_secs,
                to_secs,
                as_of_secs,
                offset.saturating_add(limit),
                current_watermark_epoch,
            ))
        } else {
            None
        };
        (slice, cursor)
    };

    let snapshot_watermark_secs = if onboarding.analytics_watermark_at_secs > 0 {
        onboarding.analytics_watermark_at_secs
    } else {
        as_of_secs
    };
    let display_timezone = onboarding
        .tenant_presentation
        .get(tenant_id)
        .map(|tp| tp.timezone.clone())
        .unwrap_or_else(|| "UTC".to_owned());
    let last_recalc_reason = if onboarding.last_recalc_reason.is_empty() {
        "LIVE_QUERY".to_owned()
    } else {
        onboarding.last_recalc_reason.clone()
    };

    // Decisions belong to the same effective submissions as the source breakdown.
    // Never infer a Telegram join from approval or an opened application.
    let admissions = queue.filter(|_| !top_suppressed).map(|queue| {
        let small = |n: u64| n > 0 && n < min_k;
        let mut first = BTreeSet::new();
        let mut observed = false;
        for entry in onboarding.entry_generations.values().flatten() {
            if entry.tenant_id != tenant_id || !allowed_communities.contains(&entry.community_id)
                || hidden_entries.contains(&(&entry.community_id, &entry.subject_id))
                || entry.synthetic_adapter || !entry.confirmed_present || entry.entry_generation != 1 {
                continue;
            }
            let Some(at) = entry.entered_at_secs.filter(|at| *at <= as_of_secs) else { continue };
            observed = true;
            if at >= from_secs && at < to_secs {
                first.insert((&entry.community_id, &entry.subject_id));
            }
        }
        let members = first.len() as u64;
        let mut requests = BTreeMap::new();
        for (id, r) in &queue.requests {
            if r.tenant_id != tenant_id || !allowed_communities.contains(&r.community_id)
                || r.kind != AccessRequestKind::Join || r.created_at_secs > as_of_secs {
                continue;
            }
            let Some(sub) = r.submission_id.as_deref() else { continue };
            let key = (r.community_id.as_str(), r.subject_id.as_str(), sub);
            requests.entry(key).and_modify(|slot| *slot = None)
                .or_insert((id == &r.id && r.version > 0 && is_valid_opaque_id(id)).then_some(r));
        }
        let (mut linked, mut approved, mut declined) = (0u64, 0u64, 0u64);
        for sub in &active_answered_subs {
            let key = (sub.community_id.as_str(), sub.subject_id.as_str(), sub.submission_id.as_str());
            let Some(Some(r)) = requests.get(&key) else { continue };
            let decision = if r.updated_at_secs <= as_of_secs {
                Some(r.state)
            } else {
                r.history.iter().filter(|h| h.created_at_secs <= as_of_secs)
                    .max_by_key(|h| h.version_after).map(|h| h.to_state)
            };
            if decision.is_some() { linked += 1; }
            match decision {
                Some(AccessRequestState::Approved) => approved += 1,
                Some(AccessRequestState::Declined) => declined += 1,
                _ => {}
            }
        }
        // Hide both outcomes if either one or their complement could identify a small group.
        // A form (including policy reuse) need not have a join request.
        // Only a known queue state at the snapshot can establish a zero.
        let visible = linked > 0 && !small(linked)
            && !small(approved) && !small(declined)
            && !small(linked.saturating_sub(approved + declined))
            && !small(raw_answered_count.saturating_sub(approved + declined));
        json!({
            "new_members": (observed && !small(members)).then_some(members),
            "submitted": (visible && !small(raw_answered_count.saturating_sub(linked))).then_some(linked),
            "approved": visible.then_some(approved),
            "declined": visible.then_some(declined),
        })
    }).unwrap_or(Value::Null);

    Ok(ComputedAnalytics {
        admissions,
        eligible_count,
        answered_count,
        unknown_count,
        suppressed: top_suppressed,
        from_secs,
        to_secs,
        as_of_secs,
        snapshot_watermark_secs,
        read_at_secs: ctx.now_secs,
        coverage_complete: true,
        source_groups_page: page_slice,
        next_cursor,
        observed_coverage,
        campaign_coverage,
        discrepancy_rate,
        confirmed_reentry_rate,
        suppressed_groups_count,
        zero_denominator,
        deleted_excluded_count,
        analytics_watermark_epoch: current_watermark_epoch,
        last_recalc_reason,
        display_timezone,
    })
}

// ============================================================================
// Public Contract Handlers
// ============================================================================

/// Handles `CR-05.analytics.read.v1` (strictly requires `source.aggregate.read`).
/// Emits strictly closed schema-valid JSON matching `CR-05.analytics.read.v1.schema.json`.
pub(crate) fn handle_analytics_read(
    onboarding: &OnboardingState,
    privacy: &PrivacyState,
    ctx: &OnboardingContext<'_>,
    req_val: &Value,
) -> Result<OnboardingOutcome, OnboardingError> {
    ensure_not_bootstrap(ctx)?;
    if ctx.subject_id.is_empty() {
        return Err(OnboardingError::unauthenticated("SUBJECT_REQUIRED"));
    }

    let req: AnalyticsReadRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| OnboardingError::invalid_request("ANALYTICS_READ_REQUEST_INVALID"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(OnboardingError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }

    let (tenant_id, resource_id) = req.scope.require_tenant_scope()?;
    let community_filter = resource_id.as_deref().or(req.scope.community_id.as_deref());

    let from_secs = parse_utc_rfc3339_z(&req.input.from, "input.from")?;
    let to_secs = parse_utc_rfc3339_z(&req.input.to, "input.to")?;
    let explicit_as_of = match req.input.as_of.as_deref() {
        Some(raw) => Some(parse_utc_rfc3339_z(raw, "input.as_of")?),
        None => None,
    };

    let computed = compute_cohort_analytics(
        None,
        onboarding,
        privacy,
        ctx,
        &tenant_id,
        community_filter,
        from_secs,
        to_secs,
        explicit_as_of,
        req.input.page.as_ref(),
    )?;

    let source_groups_json: Vec<Value> = computed
        .source_groups_page
        .iter()
        .map(ComputedSourceGroup::to_schema_json)
        .collect();

    // STRICTLY closed schema output per CR-05.analytics.read.v1.schema.json (ZERO extra fields).
    let result = json!({
        "eligible_count": computed.eligible_count,
        "answered_count": computed.answered_count,
        "unknown_count": computed.unknown_count,
        "suppressed": computed.suppressed,
        "coverage_start": format_utc_rfc3339(computed.from_secs),
        "as_of": format_utc_rfc3339(computed.as_of_secs),
        "population": POPULATION_NAME,
        "snapshot_watermark": format_utc_rfc3339(computed.snapshot_watermark_secs),
        "source_groups": source_groups_json,
        "next_cursor": computed.next_cursor,
        "coverage_complete": computed.coverage_complete,
        "read_at": format_utc_rfc3339(computed.read_at_secs),
    });

    Ok(OnboardingOutcome::read_only(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

/// Handles `CR-04.onboarding.projection.v1` (`view: "ANALYTICS"`, strictly requires `source.aggregate.read`).
/// Runs the exact same `compute_cohort_analytics` pass and exposes extended coverage & discrepancy
/// metrics with zero PII.
pub(crate) fn handle_analytics_projection(
    queue: &AccessQueueState,
    onboarding: &OnboardingState,
    privacy: &PrivacyState,
    ctx: &OnboardingContext<'_>,
    req_val: &Value,
) -> Result<OnboardingOutcome, OnboardingError> {
    ensure_not_bootstrap(ctx)?;
    if ctx.subject_id.is_empty() {
        return Err(OnboardingError::unauthenticated("SUBJECT_REQUIRED"));
    }

    let req: AnalyticsProjectionRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| OnboardingError::invalid_request("ANALYTICS_PROJECTION_REQUEST_INVALID"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(OnboardingError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }
    if req.input.view.as_deref() != Some("ANALYTICS") {
        return Err(OnboardingError::invalid_request_field(
            "ANALYTICS_VIEW_REQUIRED",
            "input.view",
            "FORMAT",
        ));
    }

    let (tenant_id, resource_id) = req.scope.require_tenant_scope()?;
    let community_filter = req
        .input
        .community_id
        .as_deref()
        .or(resource_id.as_deref())
        .or(req.scope.community_id.as_deref());

    let explicit_as_of = match req.input.as_of.as_deref() {
        Some(raw) => Some(parse_utc_rfc3339_z(raw, "input.as_of")?),
        None => None,
    };
    let effective_as_of_default = explicit_as_of.unwrap_or(ctx.now_secs);
    let to_secs = match req.input.to.as_deref() {
        Some(raw) => parse_utc_rfc3339_z(raw, "input.to")?,
        None => effective_as_of_default,
    };
    let from_secs = match req.input.from.as_deref() {
        Some(raw) => parse_utc_rfc3339_z(raw, "input.from")?,
        None => to_secs.saturating_sub(DEFAULT_PROJECTION_WINDOW_SECS),
    };

    let computed = compute_cohort_analytics(
        Some(queue),
        onboarding,
        privacy,
        ctx,
        &tenant_id,
        community_filter,
        from_secs,
        to_secs,
        explicit_as_of,
        req.input.page.as_ref(),
    )?;

    let source_groups_json: Vec<Value> = computed
        .source_groups_page
        .iter()
        .map(ComputedSourceGroup::to_schema_json)
        .collect();

    let result = json!({
        "view": "ANALYTICS",
        "self": Value::Null,
        "editor": Value::Null,
        "analytics": {
            "admissions": computed.admissions,
            "campaign_touches": community_filter.filter(|_| !computed.suppressed).map(|cid|
                touches::breakdown(onboarding, privacy, &tenant_id, cid,
                    computed.from_secs, computed.to_secs, computed.as_of_secs)),
            "tenant_id": tenant_id,
            "community_id": community_filter,
            "population": POPULATION_NAME,
            "coverage_start": format_utc_rfc3339(computed.from_secs),
            "coverage_end": format_utc_rfc3339(computed.to_secs),
            "as_of": format_utc_rfc3339(computed.as_of_secs),
            "snapshot_watermark": format_utc_rfc3339(computed.snapshot_watermark_secs),
            "read_at": format_utc_rfc3339(computed.read_at_secs),
            "coverage_complete": computed.coverage_complete,
            "eligible_count": computed.eligible_count,
            "answered_count": computed.answered_count,
            "unknown_count": computed.unknown_count,
            "suppressed": computed.suppressed,
            "source_groups": source_groups_json,
            "next_cursor": computed.next_cursor,
            "observed_coverage": computed.observed_coverage.to_json(),
            "campaign_coverage": computed.campaign_coverage.to_json(),
            "discrepancy_rate": computed.discrepancy_rate.to_json(),
            "confirmed_reentry_rate": computed.confirmed_reentry_rate.to_json(),
            "suppressed_groups_count": computed.suppressed_groups_count,
            "zero_denominator": computed.zero_denominator,
            "suppression_policy": {
                "enabled": onboarding.suppression_policy.enabled,
                "min_group_size": onboarding.suppression_policy.min_group_size,
                "synthetic_policy": onboarding.suppression_policy.synthetic_policy,
            },
            "suppression_policy_active": onboarding.suppression_policy.enabled,
            "deleted_excluded_count": computed.deleted_excluded_count,
            "analytics_watermark_epoch": computed.analytics_watermark_epoch,
            "correction_watermark_epoch": computed.analytics_watermark_epoch,
            "last_recalc_reason": computed.last_recalc_reason,
            "display_timezone": computed.display_timezone,
        },
    });

    Ok(OnboardingOutcome::read_only(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

// ============================================================================
// Control Cohort Seeder (`POST /v2/testing/attribution-event`, `SEED_CONTROL_COHORT`)
// ============================================================================

fn analytics_form_choices(v2_labels: bool) -> Vec<FormChoiceRecord> {
    let tg_ru = if v2_labels {
        "Telegram-канал (v2)"
    } else {
        "Telegram-канал"
    };
    let tg_en = if v2_labels {
        "Telegram Channel (v2)"
    } else {
        "Telegram Channel"
    };
    vec![
        FormChoiceRecord {
            choice_id: "ch-tg".to_owned(),
            label: tg_ru.to_owned(),
            kind: ChoiceKind::Known,
            label_i18n: Some(LocalizedText {
                ru: tg_ru.to_owned(),
                en: Some(tg_en.to_owned()),
            }),
        },
        FormChoiceRecord {
            choice_id: "ch-yt".to_owned(),
            label: "YouTube".to_owned(),
            kind: ChoiceKind::Known,
            label_i18n: Some(LocalizedText {
                ru: "YouTube".to_owned(),
                en: Some("YouTube".to_owned()),
            }),
        },
        FormChoiceRecord {
            choice_id: "ch-partner".to_owned(),
            label: "Партнёр".to_owned(),
            kind: ChoiceKind::Known,
            label_i18n: Some(LocalizedText {
                ru: "Партнёр".to_owned(),
                en: Some("Partner".to_owned()),
            }),
        },
        FormChoiceRecord {
            choice_id: "ch-other".to_owned(),
            label: "Другой источник".to_owned(),
            kind: ChoiceKind::Other,
            label_i18n: Some(LocalizedText {
                ru: "Другой источник".to_owned(),
                en: Some("Other Source".to_owned()),
            }),
        },
        FormChoiceRecord {
            choice_id: "ch-unknown".to_owned(),
            label: "Затрудняюсь ответить".to_owned(),
            kind: ChoiceKind::Unknown,
            label_i18n: Some(LocalizedText {
                ru: "Затрудняюсь ответить".to_owned(),
                en: Some("Unknown".to_owned()),
            }),
        },
    ]
}

fn analytics_control_routes() -> Vec<CampaignRouteRule> {
    vec![
        CampaignRouteRule {
            route_fingerprint: "fp-ctrl-invite-analytics-tg".to_owned(),
            observed_invite: "invite-analytics-tg".to_owned(),
            campaign_id: "camp-analytics-tg".to_owned(),
            category_tag: "telegram_channel".to_owned(),
        },
        CampaignRouteRule {
            route_fingerprint: "fp-ctrl-invite-analytics-yt".to_owned(),
            observed_invite: "invite-analytics-yt".to_owned(),
            campaign_id: "camp-analytics-yt".to_owned(),
            category_tag: "youtube".to_owned(),
        },
        CampaignRouteRule {
            route_fingerprint: "fp-ctrl-invite-analytics-partner".to_owned(),
            observed_invite: "invite-analytics-partner".to_owned(),
            campaign_id: "camp-analytics-partner".to_owned(),
            category_tag: "partner".to_owned(),
        },
    ]
}

/// Handles `POST /v2/testing/attribution-event` (`kind: "SEED_CONTROL_COHORT"`).
///
/// Executes genuine domain mutations inside `OnboardingState` + `PrivacyState`
/// (`campaign_mapping::publish_and_activate_mapping`, `reentry::record_admission_observation`,
/// `touch_history::record_observed_route`, real `FormVersionRecord` / `OnboardingSubmissionRecord` /
/// `AttributionTouchRecord`, and `privacy_bridge::sync_submission_to_privacy`) without ever
/// precomputing or writing analytics caches.
pub(crate) fn handle_testing_seed_control_cohort(
    onboarding: &mut OnboardingState,
    privacy: &mut PrivacyState,
    payload: &Value,
    now_secs: i64,
) -> Result<Value, OnboardingError> {
    let tenant_id = payload
        .get("tenant_id")
        .and_then(Value::as_str)
        .unwrap_or("proj-alpha");
    if !is_valid_opaque_id(tenant_id) {
        return Err(OnboardingError::invalid_request_field(
            "TENANT_ID_INVALID",
            "tenant_id",
            "FORMAT",
        ));
    }

    let anchor_secs = payload
        .get("anchor_ts_secs")
        .and_then(Value::as_i64)
        .unwrap_or(now_secs);
    let t0 = anchor_secs.saturating_sub(3600);
    let t1 = anchor_secs;

    // 1. Seed published form-analytics-v1 (v1 & v2) on comm-analytics so cross-version
    //    FROZEN_FORM_VERSION_NO_INFERRED_MERGE can be verified alongside 10/7/4 & 1/3.
    let v1_ru = serialize_form_text(
        "Анкета трафика Analytics v1",
        "Выберите основной источник перехода в сообщество.",
        "Откуда вы узнали о нашем сообществе?",
        "Соблюдайте правила сообщества и политику атрибуции.",
    );
    let v1_en = serialize_form_text(
        "Analytics Traffic Survey v1",
        "Select how you discovered this community.",
        "How did you hear about our community?",
        "Respect community rules and attribution privacy policy.",
    );
    let v2_ru = serialize_form_text(
        "Анкета трафика Analytics v2",
        "Обновлённая формулировка анкеты для проверки версий формы.",
        "Какой канал привёл вас в сообщество?",
        "Соблюдайте правила сообщества и политику атрибуции.",
    );
    let v2_en = serialize_form_text(
        "Analytics Traffic Survey v2",
        "Updated form version to verify non-merged version groups.",
        "Which channel brought you to the community?",
        "Respect community rules and attribution privacy policy.",
    );

    onboarding.forms.insert(
        OnboardingState::form_version_key("form-analytics-v1", 1),
        FormVersionRecord {
            form_id: "form-analytics-v1".to_owned(),
            community_id: "comm-analytics".to_owned(),
            tenant_id: tenant_id.to_owned(),
            version: 1,
            state: FormVersionState::Retired,
            rules_text: v1_ru.clone(),
            rules_i18n: LocalizedText {
                ru: v1_ru.clone(),
                en: Some(v1_en.clone()),
            },
            choices: analytics_form_choices(false),
            rules_version: Some(1),
            created_at_secs: t0 - 600,
            updated_at_secs: t0 - 600,
            published_at_secs: Some(t0 - 600),
            retired_at_secs: Some(t0 + 400),
        },
    );
    onboarding.forms.insert(
        OnboardingState::form_version_key("form-analytics-v1", 2),
        FormVersionRecord {
            form_id: "form-analytics-v1".to_owned(),
            community_id: "comm-analytics".to_owned(),
            tenant_id: tenant_id.to_owned(),
            version: 2,
            state: FormVersionState::Published,
            rules_text: v2_ru.clone(),
            rules_i18n: LocalizedText {
                ru: v2_ru.clone(),
                en: Some(v2_en.clone()),
            },
            choices: analytics_form_choices(true),
            rules_version: Some(1),
            created_at_secs: t0 + 400,
            updated_at_secs: t0 + 400,
            published_at_secs: Some(t0 + 400),
            retired_at_secs: None,
        },
    );
    onboarding
        .rules_versions
        .entry(OnboardingState::rules_version_key("comm-analytics", 1))
        .or_insert_with(|| RulesVersionRecord {
            community_id: "comm-analytics".to_owned(),
            tenant_id: tenant_id.to_owned(),
            rules_version: 1,
            form_id: "form-analytics-v1".to_owned(),
            form_version: 1,
            rules_text: v1_ru.clone(),
            rules_i18n: LocalizedText {
                ru: v1_ru,
                en: Some(v1_en),
            },
            rules_body_ru: "Соблюдайте правила сообщества и политику атрибуции.".to_owned(),
            rules_body_en: Some(
                "Respect community rules and attribution privacy policy.".to_owned(),
            ),
            published_at_secs: t0 - 600,
        });
    if let Some(comm) = onboarding.communities.get_mut("comm-analytics") {
        comm.current_form_id = Some("form-analytics-v1".to_owned());
        comm.current_form_version = Some(2);
        comm.current_rules_version = Some(1);
    }

    // 2. Publish & activate real immutable CampaignMappingRevision via S3 module.
    let active_mapping = campaign_mapping::publish_and_activate_mapping(
        onboarding,
        tenant_id,
        "comm-analytics",
        "map-analytics",
        analytics_control_routes(),
        t0 - 300,
        t0 - 300,
    )?;
    let map_rev = active_mapping.revision;

    // 3. Seed 12 first-attempt episodes on comm-analytics inside [t0, t1):
    //    - 10 valid SUBMITTED submissions:
    //        * 7 with verified observed routes -> 7/10 = 70%
    //        * 4 matched to active campaign map-analytics -> 4/10 = 40%
    //        * 3 deterministically comparable (observed, self_report) pairs with 1 mismatch -> 1/3
    //        * 7 non-comparable (1 UNKNOWN, 3 OTHER with distinct other_text, 3 unobserved v2)
    //    - 2 unsubmitted IN_PROGRESS attempts (including 1 prior expired retry in same gen 1)
    //      -> Completion = 10 / 12
    struct ControlRow {
        sub_id: &'static str,
        subj_id: &'static str,
        form_ver: u64,
        submitted: bool,
        choice_id: Option<&'static str>,
        other_text: Option<&'static str>,
        observed_invite: Option<&'static str>,
        campaign_id: Option<&'static str>,
        obs_cat: Option<&'static str>,
        offset_secs: i64,
        update_key: &'static str,
    }

    let rows: [ControlRow; 12] = [
        ControlRow {
            sub_id: "sub-ctrl-01",
            subj_id: "subj-ctrl-01",
            form_ver: 1,
            submitted: true,
            choice_id: Some("ch-tg"),
            other_text: None,
            observed_invite: Some("invite-analytics-tg"),
            campaign_id: Some("camp-analytics-tg"),
            obs_cat: Some("telegram_channel"),
            offset_secs: 60,
            update_key: "upd-ctrl-01",
        },
        ControlRow {
            sub_id: "sub-ctrl-02",
            subj_id: "subj-ctrl-02",
            form_ver: 1,
            submitted: true,
            choice_id: Some("ch-tg"),
            other_text: None,
            observed_invite: Some("invite-analytics-tg"),
            campaign_id: Some("camp-analytics-tg"),
            obs_cat: Some("telegram_channel"),
            offset_secs: 120,
            update_key: "upd-ctrl-02",
        },
        ControlRow {
            sub_id: "sub-ctrl-03",
            subj_id: "subj-ctrl-03",
            form_ver: 1,
            submitted: true,
            choice_id: Some("ch-tg"),
            other_text: None,
            observed_invite: Some("invite-analytics-yt"),
            campaign_id: Some("camp-analytics-yt"),
            obs_cat: Some("youtube"),
            offset_secs: 180,
            update_key: "upd-ctrl-03",
        },
        ControlRow {
            sub_id: "sub-ctrl-04",
            subj_id: "subj-ctrl-04",
            form_ver: 1,
            submitted: true,
            choice_id: Some("ch-unknown"),
            other_text: None,
            observed_invite: Some("invite-analytics-tg"),
            campaign_id: Some("camp-analytics-tg"),
            obs_cat: Some("telegram_channel"),
            offset_secs: 240,
            update_key: "upd-ctrl-04",
        },
        ControlRow {
            sub_id: "sub-ctrl-05",
            subj_id: "subj-ctrl-05",
            form_ver: 1,
            submitted: true,
            choice_id: Some("ch-other"),
            other_text: Some("Подкаст о сообществах"),
            observed_invite: Some("invite-unmapped-organic-05"),
            campaign_id: None,
            obs_cat: None,
            offset_secs: 300,
            update_key: "upd-ctrl-05",
        },
        ControlRow {
            sub_id: "sub-ctrl-06",
            subj_id: "subj-ctrl-06",
            form_ver: 1,
            submitted: true,
            choice_id: Some("ch-other"),
            other_text: Some("Коллега на митапе"),
            observed_invite: Some("invite-unmapped-organic-06"),
            campaign_id: None,
            obs_cat: None,
            offset_secs: 360,
            update_key: "upd-ctrl-06",
        },
        ControlRow {
            sub_id: "sub-ctrl-07",
            subj_id: "subj-ctrl-07",
            form_ver: 1,
            submitted: true,
            choice_id: Some("ch-other"),
            other_text: Some("Каталог сообществ"),
            observed_invite: Some("invite-unmapped-organic-07"),
            campaign_id: None,
            obs_cat: None,
            offset_secs: 420,
            update_key: "upd-ctrl-07",
        },
        ControlRow {
            sub_id: "sub-ctrl-08",
            subj_id: "subj-ctrl-08",
            form_ver: 2,
            submitted: true,
            choice_id: Some("ch-tg"),
            other_text: None,
            observed_invite: None,
            campaign_id: None,
            obs_cat: None,
            offset_secs: 480,
            update_key: "upd-ctrl-08",
        },
        ControlRow {
            sub_id: "sub-ctrl-09",
            subj_id: "subj-ctrl-09",
            form_ver: 2,
            submitted: true,
            choice_id: Some("ch-tg"),
            other_text: None,
            observed_invite: None,
            campaign_id: None,
            obs_cat: None,
            offset_secs: 540,
            update_key: "upd-ctrl-09",
        },
        ControlRow {
            sub_id: "sub-ctrl-10",
            subj_id: "subj-ctrl-10",
            form_ver: 2,
            submitted: true,
            choice_id: Some("ch-tg"),
            other_text: None,
            observed_invite: None,
            campaign_id: None,
            obs_cat: None,
            offset_secs: 600,
            update_key: "upd-ctrl-10",
        },
        ControlRow {
            sub_id: "sub-ctrl-11",
            subj_id: "subj-ctrl-11",
            form_ver: 2,
            submitted: false,
            choice_id: None,
            other_text: None,
            observed_invite: None,
            campaign_id: None,
            obs_cat: None,
            offset_secs: 660,
            update_key: "upd-ctrl-11",
        },
        ControlRow {
            sub_id: "sub-ctrl-12",
            subj_id: "subj-ctrl-12",
            form_ver: 2,
            submitted: false,
            choice_id: None,
            other_text: None,
            observed_invite: None,
            campaign_id: None,
            obs_cat: None,
            offset_secs: 720,
            update_key: "upd-ctrl-12",
        },
    ];

    let mut dedup_5x_inserted_count: u64 = 0;

    for (idx, row) in rows.iter().enumerate() {
        let created_ts = t0 + row.offset_secs;
        let submitted_ts = created_ts + 30;
        let gen_dedup = format!("gen-init-{}", row.subj_id);
        let _ = reentry::record_admission_observation(
            onboarding,
            tenant_id,
            "comm-analytics",
            row.subj_id,
            EntryGenerationEventKind::InitialPresent,
            Some(&gen_dedup),
            created_ts,
        )?;

        if row.observed_invite.is_some() {
            let camp_rev = row.campaign_id.map(|_| map_rev);
            let repeat_count = if idx == 0 { 5 } else { 1 };
            for _ in 0..repeat_count {
                let (inserted, _) = touch_history::record_observed_route(
                    onboarding,
                    tenant_id,
                    "comm-analytics",
                    row.subj_id,
                    1,
                    "synthetic_tg",
                    "bind-analytics-1",
                    row.update_key,
                    row.observed_invite,
                    row.campaign_id,
                    camp_rev,
                    row.obs_cat,
                    true,
                    "OBSERVED_SERVER",
                    Some(created_ts - 5),
                    created_ts,
                )?;
                if idx == 0 && inserted {
                    dedup_5x_inserted_count = dedup_5x_inserted_count.saturating_add(1);
                }
            }
        }

        let answer = row.choice_id.map(|cid| SourceAnswer {
            choice_id: cid.to_owned(),
            other_text: row.other_text.map(str::to_owned),
        });

        onboarding.submissions.insert(
            row.sub_id.to_owned(),
            OnboardingSubmissionRecord {
                submission_id: row.sub_id.to_owned(),
                tenant_id: tenant_id.to_owned(),
                community_id: "comm-analytics".to_owned(),
                subject_id: row.subj_id.to_owned(),
                form_id: "form-analytics-v1".to_owned(),
                form_version: row.form_ver,
                rules_version: 1,
                entry_generation: 1,
                state: if row.submitted {
                    SubmissionState::Submitted
                } else {
                    SubmissionState::InProgress
                },
                version: if row.submitted { 2 } else { 1 },
                answer: answer.clone(),
                accepted_rules: row.submitted,
                rules_accepted_at_secs: if row.submitted {
                    Some(submitted_ts)
                } else {
                    None
                },
                initial_space_policy_id: "isp-analytics".to_owned(),
                initial_space_policy_revision: 1,
                expiry_reason: None,
                created_at_secs: created_ts,
                last_activity_at_secs: if row.submitted {
                    submitted_ts
                } else {
                    created_ts
                },
                expires_at_secs: created_ts + DEFAULT_SUBMISSION_TTL_SECS,
                submitted_at_secs: if row.submitted {
                    Some(submitted_ts)
                } else {
                    None
                },
            },
        );

        onboarding.attribution_touches.insert(
            row.sub_id.to_owned(),
            AttributionTouchRecord {
                touch_id: format!("touch-{}", row.sub_id),
                submission_id: row.sub_id.to_owned(),
                tenant_id: tenant_id.to_owned(),
                community_id: "comm-analytics".to_owned(),
                subject_id: row.subj_id.to_owned(),
                observed_invite: row.observed_invite.map(str::to_owned),
                campaign_id: row.campaign_id.map(str::to_owned),
                campaign_revision: row.campaign_id.map(|_| map_rev),
                observed_synthetic: row.observed_invite.is_some(),
                observed_at_secs: row.observed_invite.map(|_| created_ts - 5),
                self_report: answer,
                self_reported_at_secs: if row.submitted {
                    Some(submitted_ts)
                } else {
                    None
                },
                created_at_secs: created_ts,
            },
        );

        if row.submitted {
            privacy_bridge::sync_submission_to_privacy(
                onboarding,
                privacy,
                row.sub_id,
                submitted_ts,
            )?;
        }
    }

    // Scenario B: add a prior EXPIRED retry attempt in the SAME entry_generation=1 for subj-ctrl-11
    // so retries inside the same generation are verified NOT to double-count eligible_count.
    onboarding.submissions.insert(
        "sub-ctrl-11-retry0".to_owned(),
        OnboardingSubmissionRecord {
            submission_id: "sub-ctrl-11-retry0".to_owned(),
            tenant_id: tenant_id.to_owned(),
            community_id: "comm-analytics".to_owned(),
            subject_id: "subj-ctrl-11".to_owned(),
            form_id: "form-analytics-v1".to_owned(),
            form_version: 2,
            rules_version: 1,
            entry_generation: 1,
            state: SubmissionState::Expired,
            version: 1,
            answer: None,
            accepted_rules: false,
            rules_accepted_at_secs: None,
            initial_space_policy_id: "isp-analytics".to_owned(),
            initial_space_policy_revision: 1,
            expiry_reason: Some("TTL_EXPIRED".to_owned()),
            created_at_secs: t0 + 650,
            last_activity_at_secs: t0 + 650,
            expires_at_secs: t0 + 655,
            submitted_at_secs: None,
        },
    );

    // 4. Seed 3 confirmed reentry observations (LEFT_ABSENT -> REENTER_PRESENT) on comm-analytics.
    for (idx, subj) in ["subj-ctrl-01", "subj-ctrl-02", "subj-ctrl-03"]
        .iter()
        .enumerate()
    {
        let left_ts = t0 + 1200 + (idx as i64 * 60);
        let reenter_ts = left_ts + 30;
        let left_key = format!("gen-left-ctrl-{idx}");
        let reenter_key = format!("gen-reenter-ctrl-{idx}");
        let _ = reentry::record_admission_observation(
            onboarding,
            tenant_id,
            "comm-analytics",
            subj,
            EntryGenerationEventKind::LeftAbsent,
            Some(&left_key),
            left_ts,
        )?;
        let _ = reentry::record_admission_observation(
            onboarding,
            tenant_id,
            "comm-analytics",
            subj,
            EntryGenerationEventKind::ReenterPresent,
            Some(&reenter_key),
            reenter_ts,
        )?;
    }

    // 5. Seed comm-small with 2 valid submitted submissions (< min_group_size=3 -> suppressed).
    for (idx, (sid, subj)) in [
        ("sub-small-01", "subj-small-01"),
        ("sub-small-02", "subj-small-02"),
    ]
    .iter()
    .enumerate()
    {
        let ts = t0 + 900 + (idx as i64 * 30);
        let ans = SourceAnswer {
            choice_id: "ch-telegram-channel".to_owned(),
            other_text: None,
        };
        onboarding.submissions.insert(
            (*sid).to_owned(),
            OnboardingSubmissionRecord {
                submission_id: (*sid).to_owned(),
                tenant_id: tenant_id.to_owned(),
                community_id: "comm-small".to_owned(),
                subject_id: (*subj).to_owned(),
                form_id: "form-small-v1".to_owned(),
                form_version: 1,
                rules_version: 1,
                entry_generation: 1,
                state: SubmissionState::Submitted,
                version: 2,
                answer: Some(ans.clone()),
                accepted_rules: true,
                rules_accepted_at_secs: Some(ts + 10),
                initial_space_policy_id: "isp-small".to_owned(),
                initial_space_policy_revision: 1,
                expiry_reason: None,
                created_at_secs: ts,
                last_activity_at_secs: ts + 10,
                expires_at_secs: ts + DEFAULT_SUBMISSION_TTL_SECS,
                submitted_at_secs: Some(ts + 10),
            },
        );
        onboarding.attribution_touches.insert(
            (*sid).to_owned(),
            AttributionTouchRecord {
                touch_id: format!("touch-{sid}"),
                submission_id: (*sid).to_owned(),
                tenant_id: tenant_id.to_owned(),
                community_id: "comm-small".to_owned(),
                subject_id: (*subj).to_owned(),
                observed_invite: None,
                campaign_id: None,
                campaign_revision: None,
                observed_synthetic: false,
                observed_at_secs: None,
                self_report: Some(ans),
                self_reported_at_secs: Some(ts + 10),
                created_at_secs: ts,
            },
        );
        privacy_bridge::sync_submission_to_privacy(onboarding, privacy, sid, ts + 10)?;
    }

    // 6. Keep comm-empty strictly empty (zero attempts -> zero denominator).
    let epoch = onboarding.bump_analytics_watermark(now_secs, "SEED_CONTROL_COHORT");

    Ok(json!({
        "seeded": true,
        "tenant_id": tenant_id,
        "window_from": format_utc_rfc3339(t0),
        "window_to": format_utc_rfc3339(t1),
        "as_of": format_utc_rfc3339(t1),
        "comm_analytics_episodes": 12,
        "comm_analytics_submitted": 10,
        "comm_analytics_reentries": 3,
        "comm_small_submitted": 2,
        "comm_empty_submitted": 0,
        "mapping_revision": map_rev,
        "dedup_5x_inserted_count": dedup_5x_inserted_count,
        "analytics_watermark_epoch": epoch,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core_ops::onboarding::model::{
            CampaignMappingRevisionRecord, EntryGenerationRecord, SUBJECT_ANALYTICS_ADMIN,
            SUBJECT_PRIVACY_AGENT, SubmissionPrivacyStatus, ensure_synthetic_dev27_fixtures,
        },
        mfa::MfaState,
    };

    const T0: i64 = 1_796_558_400; // 2026-12-06T12:00:00Z
    const T1: i64 = T0 + 3600; // 2026-12-06T13:00:00Z

    fn make_ctx(subject_id: &'static str, now_secs: i64) -> OnboardingContext<'static> {
        OnboardingContext {
            subject_id,
            provider_subject: "92800",
            audience_bot_id: "bot-dev25-alpha",
            session_id: "sess-analytics-test",
            session_purpose: "STANDARD",
            session_expires_at_secs: now_secs + 3600,
            locale: "ru",
            correlation_id: "corr-analytics-test",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
            audit_events: Vec::new(),
        }
    }

    /// Populates the exact 10/7/4, 1/3 discrepancy, 10/12 completion, v1 vs v2,
    /// OTHER/UNKNOWN, retry-in-same-gen, 3 confirmed reentries, comm-small (2),
    /// and comm-empty (0) domain records directly on MfaState so analytics unit tests
    /// verify the real computation engine independently of Wave 2 peer stubs.
    fn seed_control_domain_records(mfa: &mut MfaState) {
        ensure_synthetic_dev27_fixtures(mfa);
        let ob = &mut mfa.onboarding;

        // Publish form-analytics-v1 v1 & v2
        let txt = serialize_form_text("Заголовок", "Вступление", "Вопрос?", "Правила.");
        for (ver, is_v2, state) in [
            (1u64, false, FormVersionState::Retired),
            (2u64, true, FormVersionState::Published),
        ] {
            ob.forms.insert(
                OnboardingState::form_version_key("form-analytics-v1", ver),
                FormVersionRecord {
                    form_id: "form-analytics-v1".to_owned(),
                    community_id: "comm-analytics".to_owned(),
                    tenant_id: "proj-alpha".to_owned(),
                    version: ver,
                    state,
                    rules_text: txt.clone(),
                    rules_i18n: LocalizedText {
                        ru: txt.clone(),
                        en: Some(txt.clone()),
                    },
                    choices: analytics_form_choices(is_v2),
                    rules_version: Some(1),
                    created_at_secs: T0 - 600,
                    updated_at_secs: T0 - 600,
                    published_at_secs: Some(T0 - 600),
                    retired_at_secs: None,
                },
            );
        }

        // Campaign mapping map-analytics r1
        ob.campaign_mappings.insert(
            OnboardingState::campaign_mapping_key("map-analytics", 1),
            CampaignMappingRevisionRecord {
                mapping_id: "map-analytics".to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-analytics".to_owned(),
                revision: 1,
                bundle_sha256: "test-sha".to_owned(),
                effective_at_secs: T0 - 300,
                config_version: 1,
                active: true,
                routes: analytics_control_routes(),
                created_at_secs: T0 - 300,
            },
        );

        let specs: [(&str, &str, u64, bool, Option<&str>, Option<&str>, Option<&str>, Option<&str>, Option<&str>, i64); 12] = [
            ("sub-c1", "subj-c1", 1, true, Some("ch-tg"), None, Some("invite-analytics-tg"), Some("camp-analytics-tg"), Some("telegram_channel"), 60),
            ("sub-c2", "subj-c2", 1, true, Some("ch-tg"), None, Some("invite-analytics-tg"), Some("camp-analytics-tg"), Some("telegram_channel"), 120),
            ("sub-c3", "subj-c3", 1, true, Some("ch-tg"), None, Some("invite-analytics-yt"), Some("camp-analytics-yt"), Some("youtube"), 180),
            ("sub-c4", "subj-c4", 1, true, Some("ch-unknown"), None, Some("invite-analytics-tg"), Some("camp-analytics-tg"), Some("telegram_channel"), 240),
            ("sub-c5", "subj-c5", 1, true, Some("ch-other"), Some("Подкаст A"), Some("invite-org-5"), None, None, 300),
            ("sub-c6", "subj-c6", 1, true, Some("ch-other"), Some("Митап B"), Some("invite-org-6"), None, None, 360),
            ("sub-c7", "subj-c7", 1, true, Some("ch-other"), Some("Поиск C"), Some("invite-org-7"), None, None, 420),
            ("sub-c8", "subj-c8", 2, true, Some("ch-tg"), None, None, None, None, 480),
            ("sub-c9", "subj-c9", 2, true, Some("ch-tg"), None, None, None, None, 540),
            ("sub-c10", "subj-c10", 2, true, Some("ch-tg"), None, None, None, None, 600),
            ("sub-c11", "subj-c11", 2, false, None, None, None, None, None, 660),
            ("sub-c12", "subj-c12", 2, false, None, None, None, None, None, 720),
        ];

        for (sid, subj, fv, submitted, ch, other, inv, camp, cat, off) in specs {
            let created = T0 + off;
            let ans = ch.map(|c| SourceAnswer {
                choice_id: c.to_owned(),
                other_text: other.map(str::to_owned),
            });
            ob.submissions.insert(
                sid.to_owned(),
                OnboardingSubmissionRecord {
                    submission_id: sid.to_owned(),
                    tenant_id: "proj-alpha".to_owned(),
                    community_id: "comm-analytics".to_owned(),
                    subject_id: subj.to_owned(),
                    form_id: "form-analytics-v1".to_owned(),
                    form_version: fv,
                    rules_version: 1,
                    entry_generation: 1,
                    state: if submitted {
                        SubmissionState::Submitted
                    } else {
                        SubmissionState::InProgress
                    },
                    version: if submitted { 2 } else { 1 },
                    answer: ans,
                    accepted_rules: submitted,
                    rules_accepted_at_secs: if submitted { Some(created + 20) } else { None },
                    initial_space_policy_id: "isp-analytics".to_owned(),
                    initial_space_policy_revision: 1,
                    expiry_reason: None,
                    created_at_secs: created,
                    last_activity_at_secs: created + 20,
                    expires_at_secs: created + DEFAULT_SUBMISSION_TTL_SECS,
                    submitted_at_secs: if submitted { Some(created + 20) } else { None },
                },
            );
            if inv.is_some() {
                ob.touch_history.push(AttributionTouchHistoryRecord {
                    evidence_id: format!("ev-{sid}"),
                    tenant_id: "proj-alpha".to_owned(),
                    community_id: "comm-analytics".to_owned(),
                    subject_id: subj.to_owned(),
                    entry_generation: 1,
                    submission_id: Some(sid.to_owned()),
                    dedup_key: format!("dk-{sid}"),
                    observed_invite: inv.map(str::to_owned),
                    campaign_id: camp.map(str::to_owned),
                    campaign_revision: camp.map(|_| 1),
                    observed_category_tag: cat.map(str::to_owned),
                    observed_synthetic: true,
                    provenance: "OBSERVED_SERVER".to_owned(),
                    observed_at_secs: Some(created - 5),
                    accepted_at_secs: created,
                    self_report: None,
                    is_reused_form: false,
                });
            }
            let gk = OnboardingState::entry_generation_key("proj-alpha", "comm-analytics", subj);
            ob.entry_generations
                .entry(gk)
                .or_default()
                .push(EntryGenerationRecord {
                    generation_id: format!("gen1-{subj}"),
                    tenant_id: "proj-alpha".to_owned(),
                    community_id: "comm-analytics".to_owned(),
                    subject_id: subj.to_owned(),
                    entry_generation: 1,
                    status: "INITIAL_PRESENT".to_owned(),
                    confirmed_present: true,
                    left_at_secs: None,
                    entered_at_secs: Some(created),
                    created_at_secs: created,
                    synthetic_adapter: true,
                    dedup_key: None,
                });
        }

        // Scenario B: retry in same entry_generation=1 for subj-c11
        ob.submissions.insert(
            "sub-c11-retry0".to_owned(),
            OnboardingSubmissionRecord {
                submission_id: "sub-c11-retry0".to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-analytics".to_owned(),
                subject_id: "subj-c11".to_owned(),
                form_id: "form-analytics-v1".to_owned(),
                form_version: 2,
                rules_version: 1,
                entry_generation: 1,
                state: SubmissionState::Expired,
                version: 1,
                answer: None,
                accepted_rules: false,
                rules_accepted_at_secs: None,
                initial_space_policy_id: "isp-analytics".to_owned(),
                initial_space_policy_revision: 1,
                expiry_reason: Some("TTL_EXPIRED".to_owned()),
                created_at_secs: T0 + 650,
                last_activity_at_secs: T0 + 650,
                expires_at_secs: T0 + 655,
                submitted_at_secs: None,
            },
        );

        // Scenario C: 3 confirmed reentries (gen 2)
        for (i, subj) in ["subj-c1", "subj-c2", "subj-c3"].iter().enumerate() {
            let gk = OnboardingState::entry_generation_key("proj-alpha", "comm-analytics", subj);
            ob.entry_generations
                .entry(gk)
                .or_default()
                .push(EntryGenerationRecord {
                    generation_id: format!("gen2-{subj}"),
                    tenant_id: "proj-alpha".to_owned(),
                    community_id: "comm-analytics".to_owned(),
                    subject_id: (*subj).to_owned(),
                    entry_generation: 2,
                    status: "REENTER_PRESENT".to_owned(),
                    confirmed_present: true,
                    left_at_secs: Some(T0 + 1100 + i as i64 * 30),
                    entered_at_secs: Some(T0 + 1120 + i as i64 * 30),
                    created_at_secs: T0 + 1120 + i as i64 * 30,
                    synthetic_adapter: true,
                    dedup_key: None,
                });
        }

        // Scenario J: comm-small with 2 submissions (< 3)
        for (i, (sid, subj)) in [("sub-sm1", "subj-sm1"), ("sub-sm2", "subj-sm2")]
            .iter()
            .enumerate()
        {
            let ts = T0 + 800 + i as i64 * 20;
            ob.submissions.insert(
                (*sid).to_owned(),
                OnboardingSubmissionRecord {
                    submission_id: (*sid).to_owned(),
                    tenant_id: "proj-alpha".to_owned(),
                    community_id: "comm-small".to_owned(),
                    subject_id: (*subj).to_owned(),
                    form_id: "form-small-v1".to_owned(),
                    form_version: 1,
                    rules_version: 1,
                    entry_generation: 1,
                    state: SubmissionState::Submitted,
                    version: 2,
                    answer: Some(SourceAnswer {
                        choice_id: "ch-telegram-channel".to_owned(),
                        other_text: None,
                    }),
                    accepted_rules: true,
                    rules_accepted_at_secs: Some(ts + 5),
                    initial_space_policy_id: "isp-small".to_owned(),
                    initial_space_policy_revision: 1,
                    expiry_reason: None,
                    created_at_secs: ts,
                    last_activity_at_secs: ts + 5,
                    expires_at_secs: ts + DEFAULT_SUBMISSION_TTL_SECS,
                    submitted_at_secs: Some(ts + 5),
                },
            );
        }

        ob.bump_analytics_watermark(T1, "TEST_SEED");
    }

    #[test]
    fn admissions_require_linked_queue_evidence_in_the_project_cohort() {
        use crate::core_ops::access_queue::queue::enqueue_from_onboarding_submission;
        let mut mfa = MfaState::default();
        seed_control_domain_records(&mut mfa);
        let ctx = make_ctx(SUBJECT_ANALYTICS_ADMIN, T1);
        let read = |state: &MfaState, from| {
            let req = json!({
                "request_id": "req-linked",
                "scope": {"kind":"TENANT", "tenant_id":"proj-alpha"},
                "input": {"view":"ANALYTICS", "community_id":"comm-analytics",
                    "from":format_utc_rfc3339(from), "to":format_utc_rfc3339(T1),
                    "as_of":format_utc_rfc3339(T1)}
            });
            let out = handle_analytics_projection(&state.access_queue, &state.onboarding,
                &state.privacy, &ctx, &req).unwrap();
            out.envelope["result"]["analytics"]["admissions"].clone()
        };
        assert_eq!(read(&mfa, T0), json!({"submitted":null,"approved":null,"declined":null,"new_members":null}));
        for i in 1..=6 {
            let sid = format!("sub-c{i}");
            let sub = &mfa.onboarding.submissions[&sid];
            enqueue_from_onboarding_submission(&mut mfa.access_queue, &mfa.onboarding,
                &mfa.entry, &sub.subject_id, &json!({"input":{"submission_id":sid}}),
                &json!({"result":{"submission_id":sid}}), sub.submitted_at_secs.unwrap()).unwrap();
        }
        assert_eq!(read(&mfa, T0)["approved"], 0);
        for r in mfa.access_queue.requests.values_mut() {
            r.state = if matches!(r.submission_id.as_deref(), Some("sub-c1" | "sub-c2" | "sub-c3")) {
                AccessRequestState::Approved
            } else {
                AccessRequestState::Declined
            };
        }
        assert_eq!(read(&mfa, T0), json!({"submitted":6,"approved":3,"declined":3,"new_members":null}));
        assert!(read(&mfa, T0 + 361)["approved"].is_null());
    }

    #[test]
    fn control_cohort_computes_exact_10_7_4_and_1_3_and_10_12_without_merging_versions() {
        let mut mfa = MfaState::default();
        seed_control_domain_records(&mut mfa);
        let ctx = make_ctx(SUBJECT_ANALYTICS_ADMIN, T1);

        // 1. Canonical CR-05.analytics.read.v1 (strictly closed schema)
        let read_req = json!({
            "request_id": "req-an-1",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha", "resource_id": "comm-analytics" },
            "input": {
                "from": format_utc_rfc3339(T0),
                "to": format_utc_rfc3339(T1),
                "as_of": format_utc_rfc3339(T1)
            }
        });
        let read_out = handle_analytics_read(&mfa.onboarding, &mfa.privacy, &ctx, &read_req)
            .expect("analytics read must succeed");
        assert!(!read_out.mutated);
        let res = &read_out.envelope["result"];
        assert_eq!(res["eligible_count"], 12);
        assert_eq!(res["answered_count"], 10);
        assert_eq!(res["suppressed"], false);
        assert_eq!(res["population"], POPULATION_NAME);

        // Verify strictly closed schema keys (no undeclared properties)
        let obj = res.as_object().expect("result object");
        let allowed_keys: BTreeSet<&str> = [
            "eligible_count",
            "answered_count",
            "unknown_count",
            "suppressed",
            "coverage_start",
            "as_of",
            "population",
            "snapshot_watermark",
            "source_groups",
            "next_cursor",
            "coverage_complete",
            "read_at",
        ]
        .into_iter()
        .collect();
        for key in obj.keys() {
            assert!(
                allowed_keys.contains(key.as_str()),
                "unexpected schema key: {key}"
            );
        }

        // Verify v1 vs v2 NOT merged & OTHER grouped without splitting on other_text
        let groups = res["source_groups"].as_array().expect("groups array");
        let v2_tg = groups
            .iter()
            .find(|g| g["form_version"] == 2 && g["choice_id"] == "ch-tg")
            .expect("v2 ch-tg group");
        assert_eq!(v2_tg["completed_count"], 3);
        assert_eq!(v2_tg["suppressed"], false);
        assert_eq!(v2_tg["meaning_source"], MEANING_SOURCE);

        let v1_other = groups
            .iter()
            .find(|g| g["form_version"] == 1 && g["choice_id"] == "ch-other")
            .expect("v1 ch-other unified group");
        assert_eq!(v1_other["completed_count"], 3);
        assert_eq!(v1_other["suppressed"], false);

        // Small v1 groups (< 3) MUST be suppressed with placeholder 0 AND masked nullable
        // identifying fields so (choice_id, campaign_id) cannot cross-reveal hidden counts.
        let suppressed_rows: Vec<&Value> = groups
            .iter()
            .filter(|g| g["suppressed"] == true)
            .collect();
        assert_eq!(suppressed_rows.len(), 3);
        for g in suppressed_rows {
            assert_eq!(g["form_version"], 1);
            assert!(g["choice_id"].is_null());
            assert!(g["choice_label"].is_null());
            assert!(g["campaign_id"].is_null());
            assert!(g["campaign_revision"].is_null());
            assert_eq!(g["completed_count"], 0);
            assert_eq!(g["unknown_count"], 0);
            assert_eq!(g["meaning_source"], MEANING_SOURCE);
        }
        // Top-level unknown_count must not leak suppressed 1-row unknown group
        assert_eq!(res["unknown_count"], 0);

        // 2. Companion CR-04.onboarding.projection.v1 view=ANALYTICS
        let proj_req = json!({
            "request_id": "req-an-proj-1",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "view": "ANALYTICS",
                "community_id": "comm-analytics",
                "from": format_utc_rfc3339(T0),
                "to": format_utc_rfc3339(T1),
                "as_of": format_utc_rfc3339(T1)
            }
        });
        let proj_out = handle_analytics_projection(&mfa.access_queue, &mfa.onboarding, &mfa.privacy, &ctx, &proj_req)
            .expect("analytics projection must succeed");
        let an = &proj_out.envelope["result"]["analytics"];
        assert_eq!(an["eligible_count"], 12);
        assert_eq!(an["answered_count"], 10);
        assert_eq!(an["observed_coverage"]["numerator"], 7);
        assert_eq!(an["observed_coverage"]["denominator"], 10);
        assert_eq!(an["observed_coverage"]["suppressed"], false);
        assert_eq!(an["campaign_coverage"]["numerator"], 4);
        assert_eq!(an["campaign_coverage"]["denominator"], 10);
        assert_eq!(an["campaign_coverage"]["suppressed"], false);
        assert_eq!(an["discrepancy_rate"]["numerator"], 1);
        assert_eq!(an["discrepancy_rate"]["denominator"], 3);
        assert_eq!(an["discrepancy_rate"]["excluded_non_comparable_count"], 7);
        assert_eq!(an["discrepancy_rate"]["suppressed"], false);
        assert_eq!(an["confirmed_reentry_rate"]["numerator"], 3);
        assert_eq!(an["confirmed_reentry_rate"]["denominator"], 15);
        assert_eq!(an["zero_denominator"], false);
    }

    #[test]
    fn small_group_complement_suppression_prevents_subtraction_leak() {
        let mut mfa = MfaState::default();
        ensure_synthetic_dev27_fixtures(&mut mfa);

        // Seed 6 submissions on comm-alpha: 5 in ch-telegram-channel + 1 in ch-other
        // Primary suppresses ch-other (1 < 3); complement MUST ALSO suppress ch-telegram-channel (5)
        // so an attacker cannot compute 6 - 5 = 1!
        for i in 0..6 {
            let sid = format!("sub-comp-{i}");
            let subj = format!("subj-comp-{i}");
            let choice = if i == 0 {
                "ch-other"
            } else {
                "ch-telegram-channel"
            };
            mfa.onboarding.submissions.insert(
                sid.clone(),
                OnboardingSubmissionRecord {
                    submission_id: sid,
                    tenant_id: "proj-alpha".to_owned(),
                    community_id: "comm-alpha".to_owned(),
                    subject_id: subj,
                    form_id: "form-alpha-v1".to_owned(),
                    form_version: 1,
                    rules_version: 1,
                    entry_generation: 1,
                    state: SubmissionState::Submitted,
                    version: 2,
                    answer: Some(SourceAnswer {
                        choice_id: choice.to_owned(),
                        other_text: None,
                    }),
                    accepted_rules: true,
                    rules_accepted_at_secs: Some(T0 + 60),
                    initial_space_policy_id: "isp-alpha".to_owned(),
                    initial_space_policy_revision: 1,
                    expiry_reason: None,
                    created_at_secs: T0 + 30 + i,
                    last_activity_at_secs: T0 + 60,
                    expires_at_secs: T0 + DEFAULT_SUBMISSION_TTL_SECS,
                    submitted_at_secs: Some(T0 + 60),
                },
            );
        }

        let ctx = make_ctx(SUBJECT_ANALYTICS_ADMIN, T1);
        let req = json!({
            "request_id": "req-comp",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha", "resource_id": "comm-alpha" },
            "input": {
                "from": format_utc_rfc3339(T0),
                "to": format_utc_rfc3339(T1),
                "as_of": format_utc_rfc3339(T1)
            }
        });
        let out = handle_analytics_read(&mfa.onboarding, &mfa.privacy, &ctx, &req)
            .expect("complement suppression read");
        let groups = out.envelope["result"]["source_groups"]
            .as_array()
            .expect("groups");
        assert_eq!(groups.len(), 2);
        assert!(groups.iter().all(|g| g["suppressed"] == true));
        assert!(groups.iter().all(|g| g["completed_count"] == 0));
        assert!(groups.iter().all(|g| g["choice_id"].is_null()));
        assert!(groups.iter().all(|g| g["choice_label"].is_null()));
        assert!(groups.iter().all(|g| g["campaign_id"].is_null()));
        assert!(groups.iter().all(|g| g["campaign_revision"].is_null()));
    }

    #[test]
    fn small_cohort_and_empty_cohort_and_cursor_conflict_and_deletion_and_authz() {
        let mut mfa = MfaState::default();
        seed_control_domain_records(&mut mfa);
        let ctx = make_ctx(SUBJECT_ANALYTICS_ADMIN, T1);

        // Scenario J: comm-small (< 3) -> top-level suppressed=true, counts=0
        let small_req = json!({
            "request_id": "req-small",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha", "resource_id": "comm-small" },
            "input": { "from": format_utc_rfc3339(T0), "to": format_utc_rfc3339(T1) }
        });
        let small_out = handle_analytics_read(&mfa.onboarding, &mfa.privacy, &ctx, &small_req)
            .expect("comm-small");
        assert_eq!(small_out.envelope["result"]["suppressed"], true);
        assert_eq!(small_out.envelope["result"]["eligible_count"], 0);
        assert_eq!(small_out.envelope["result"]["answered_count"], 0);

        // Scenario I: comm-empty (0 attempts) -> zero_denominator=true, suppressed=false
        let empty_req = json!({
            "request_id": "req-empty",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "view": "ANALYTICS",
                "community_id": "comm-empty",
                "from": format_utc_rfc3339(T0),
                "to": format_utc_rfc3339(T1)
            }
        });
        let empty_out =
            handle_analytics_projection(&mfa.access_queue, &mfa.onboarding, &mfa.privacy, &ctx, &empty_req)
                .expect("comm-empty");
        let empty_an = &empty_out.envelope["result"]["analytics"];
        assert_eq!(empty_an["eligible_count"], 0);
        assert_eq!(empty_an["answered_count"], 0);
        assert_eq!(empty_an["suppressed"], false);
        assert_eq!(empty_an["zero_denominator"], true);

        // Pagination cursor + watermark bump -> 409 VERSION_CONFLICT
        let page1_req = json!({
            "request_id": "req-p1",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha", "resource_id": "comm-analytics" },
            "input": {
                "from": format_utc_rfc3339(T0),
                "to": format_utc_rfc3339(T1),
                "as_of": format_utc_rfc3339(T1),
                "page": { "limit": 2 }
            }
        });
        let page1_out = handle_analytics_read(&mfa.onboarding, &mfa.privacy, &ctx, &page1_req)
            .expect("page 1");
        let cursor = page1_out.envelope["result"]["next_cursor"]
            .as_str()
            .expect("cursor present")
            .to_owned();
        assert!(cursor.len() <= 128);

        // Valid page 2 succeeds
        let page2_req = json!({
            "request_id": "req-p2",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha", "resource_id": "comm-analytics" },
            "input": {
                "from": format_utc_rfc3339(T0),
                "to": format_utc_rfc3339(T1),
                "as_of": format_utc_rfc3339(T1),
                "page": { "limit": 2, "cursor": cursor.clone() }
            }
        });
        assert!(handle_analytics_read(&mfa.onboarding, &mfa.privacy, &ctx, &page2_req).is_ok());

        // Cursor filter drift (changed `from` or changed community) -> 409 VERSION_CONFLICT
        let drift_from_req = json!({
            "request_id": "req-p2-drift-from",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha", "resource_id": "comm-analytics" },
            "input": {
                "from": format_utc_rfc3339(T0 + 60),
                "to": format_utc_rfc3339(T1),
                "as_of": format_utc_rfc3339(T1),
                "page": { "limit": 2, "cursor": cursor.clone() }
            }
        });
        let err_drift_from =
            handle_analytics_read(&mfa.onboarding, &mfa.privacy, &ctx, &drift_from_req)
                .expect_err("cursor with changed from must conflict");
        assert_eq!(err_drift_from.status, 409);
        assert_eq!(err_drift_from.code, "VERSION_CONFLICT");

        let drift_comm_req = json!({
            "request_id": "req-p2-drift-comm",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha", "resource_id": "comm-small" },
            "input": {
                "from": format_utc_rfc3339(T0),
                "to": format_utc_rfc3339(T1),
                "as_of": format_utc_rfc3339(T1),
                "page": { "limit": 2, "cursor": cursor }
            }
        });
        let err_drift_comm =
            handle_analytics_read(&mfa.onboarding, &mfa.privacy, &ctx, &drift_comm_req)
                .expect_err("cursor with changed community must conflict");
        assert_eq!(err_drift_comm.status, 409);
        assert_eq!(err_drift_comm.code, "VERSION_CONFLICT");

        // Scenario G: correcting sub-c3's self-report from ch-tg -> ch-yt removes the discrepancy (1/3 -> 0/3)
        // while preserving observed_invite / touch_history and bumping watermark.
        mfa.onboarding
            .submissions
            .get_mut("sub-c3")
            .expect("sub-c3")
            .answer = Some(SourceAnswer {
            choice_id: "ch-yt".to_owned(),
            other_text: None,
        });
        mfa.onboarding
            .bump_analytics_watermark(T1 + 5, "SUBMISSION_CORRECTED");

        let after_corr_proj = json!({
            "request_id": "req-after-corr",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "view": "ANALYTICS",
                "community_id": "comm-analytics",
                "from": format_utc_rfc3339(T0),
                "to": format_utc_rfc3339(T1),
                "as_of": format_utc_rfc3339(T1)
            }
        });
        let after_corr_out =
            handle_analytics_projection(&mfa.access_queue, &mfa.onboarding, &mfa.privacy, &ctx, &after_corr_proj)
                .expect("post-correction analytics");
        let after_corr_an = &after_corr_out.envelope["result"]["analytics"];
        assert_eq!(after_corr_an["discrepancy_rate"]["numerator"], 0);
        assert_eq!(after_corr_an["discrepancy_rate"]["denominator"], 3);
        assert_eq!(after_corr_an["observed_coverage"]["numerator"], 7);
        assert_eq!(after_corr_an["campaign_coverage"]["numerator"], 4);

        // Scenario H: deleting a submission bumps watermark -> stale cursor gets 409 VERSION_CONFLICT
        // and fresh read immediately excludes deleted submission from answered_count (10 -> 9).
        mfa.onboarding
            .ensure_sub_ext_mut("sub-c8")
            .deletion_status = SubmissionPrivacyStatus::DeletionPending;
        mfa.onboarding.bump_analytics_watermark(T1 + 10, "SUBMISSION_DELETED");

        let stale_err = handle_analytics_read(&mfa.onboarding, &mfa.privacy, &ctx, &page2_req)
            .expect_err("stale cursor after watermark bump must fail 409");
        assert_eq!(stale_err.status, 409);
        assert_eq!(stale_err.code, "VERSION_CONFLICT");
        assert_eq!(stale_err.detail_code, "ANALYTICS_SNAPSHOT_STALE");

        let fresh_after_del =
            handle_analytics_read(&mfa.onboarding, &mfa.privacy, &ctx, &page1_req)
                .expect("fresh read after delete");
        assert_eq!(fresh_after_del.envelope["result"]["eligible_count"], 12);
        assert_eq!(fresh_after_del.envelope["result"]["answered_count"], 9);

        // Scenario K: privacy_agent lacks SourceAggregateRead -> 403 FORBIDDEN; cross-tenant -> 404
        let priv_ctx = make_ctx(SUBJECT_PRIVACY_AGENT, T1);
        let deny_priv = handle_analytics_read(&mfa.onboarding, &mfa.privacy, &priv_ctx, &page1_req)
            .expect_err("privacy agent must be denied aggregate analytics");
        assert_eq!(deny_priv.status, 403);

        let cross_tenant_req = json!({
            "request_id": "req-xtenant",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha", "resource_id": "comm-beta" },
            "input": { "from": format_utc_rfc3339(T0), "to": format_utc_rfc3339(T1) }
        });
        let deny_xt = handle_analytics_read(&mfa.onboarding, &mfa.privacy, &ctx, &cross_tenant_req)
            .expect_err("cross-tenant community must fail 404");
        assert_eq!(deny_xt.status, 404);

        // Invalid interval from >= to -> 400 INVALID_REQUEST
        let bad_win = json!({
            "request_id": "req-bad-win",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha", "resource_id": "comm-analytics" },
            "input": { "from": format_utc_rfc3339(T1), "to": format_utc_rfc3339(T0) }
        });
        let err_win = handle_analytics_read(&mfa.onboarding, &mfa.privacy, &ctx, &bad_win)
            .expect_err("from >= to must fail");
        assert_eq!(err_win.status, 400);
    }

    #[test]
    fn b28_01_suppression_consistency_closes_issues_a_b_c_d() {
        let mut mfa = MfaState::default();
        seed_control_domain_records(&mut mfa);
        let ctx = make_ctx(SUBJECT_ANALYTICS_ADMIN, T1);

        // 1. Issue B & C: comm-small (top_suppressed == true) with page.limit = 1 AND >= 3
        //    entry_generations on comm-small MUST emit source_groups=[], next_cursor=null,
        //    suppressed_groups_count=0, and confirmed_reentry_rate.suppressed=true.
        for i in 0..3 {
            let subj = format!("subj-sm-gen-{i}");
            let gk = OnboardingState::entry_generation_key("proj-alpha", "comm-small", &subj);
            mfa.onboarding
                .entry_generations
                .entry(gk)
                .or_default()
                .push(EntryGenerationRecord {
                    generation_id: format!("gen-sm-{i}"),
                    tenant_id: "proj-alpha".to_owned(),
                    community_id: "comm-small".to_owned(),
                    subject_id: subj,
                    entry_generation: 1,
                    status: "INITIAL_PRESENT".to_owned(),
                    confirmed_present: true,
                    left_at_secs: None,
                    entered_at_secs: Some(T0 + 100 + i * 10),
                    created_at_secs: T0 + 100 + i * 10,
                    synthetic_adapter: true,
                    dedup_key: None,
                });
        }

        let small_read_req = json!({
            "request_id": "req-b28-small-read",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha", "resource_id": "comm-small" },
            "input": {
                "from": format_utc_rfc3339(T0),
                "to": format_utc_rfc3339(T1),
                "as_of": format_utc_rfc3339(T1),
                "page": { "limit": 1 }
            }
        });
        let small_read =
            handle_analytics_read(&mfa.onboarding, &mfa.privacy, &ctx, &small_read_req)
                .expect("comm-small read");
        assert_eq!(small_read.envelope["result"]["suppressed"], true);
        assert_eq!(
            small_read.envelope["result"]["source_groups"]
                .as_array()
                .expect("arr")
                .len(),
            0
        );
        assert!(small_read.envelope["result"]["next_cursor"].is_null());

        let small_proj_req = json!({
            "request_id": "req-b28-small-proj",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "view": "ANALYTICS",
                "community_id": "comm-small",
                "from": format_utc_rfc3339(T0),
                "to": format_utc_rfc3339(T1),
                "as_of": format_utc_rfc3339(T1),
                "page": { "limit": 1 }
            }
        });
        let small_proj =
            handle_analytics_projection(&mfa.access_queue, &mfa.onboarding, &mfa.privacy, &ctx, &small_proj_req)
                .expect("comm-small projection");
        let small_an = &small_proj.envelope["result"]["analytics"];
        assert_eq!(small_an["suppressed"], true);
        assert_eq!(small_an["source_groups"].as_array().expect("arr").len(), 0);
        assert!(small_an["next_cursor"].is_null());
        assert_eq!(small_an["suppressed_groups_count"], 0);
        assert_eq!(small_an["confirmed_reentry_rate"]["suppressed"], true);
        assert_eq!(small_an["confirmed_reentry_rate"]["numerator"], 0);
        assert_eq!(small_an["confirmed_reentry_rate"]["denominator"], 0);

        // 2. Issue A: comm-analytics post-deletion of comparable submission sub-c2
        //    (answered_count=9, raw_comparable_den=2 < 3) MUST suppress discrepancy_rate AND
        //    zero excluded_non_comparable_count so 9 - 7 = 2 cannot reconstruct hidden den.
        mfa.onboarding
            .ensure_sub_ext_mut("sub-c2")
            .deletion_status = SubmissionPrivacyStatus::DeletionPending;
        mfa.onboarding
            .bump_analytics_watermark(T1 + 20, "SUBMISSION_DELETED");

        let post_del_req = json!({
            "request_id": "req-b28-post-del",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "view": "ANALYTICS",
                "community_id": "comm-analytics",
                "from": format_utc_rfc3339(T0),
                "to": format_utc_rfc3339(T1),
                "as_of": format_utc_rfc3339(T1)
            }
        });
        let post_del =
            handle_analytics_projection(&mfa.access_queue, &mfa.onboarding, &mfa.privacy, &ctx, &post_del_req)
                .expect("post-del projection");
        let post_del_an = &post_del.envelope["result"]["analytics"];
        assert_eq!(post_del_an["suppressed"], false);
        assert_eq!(post_del_an["answered_count"], 9);
        assert_eq!(post_del_an["discrepancy_rate"]["suppressed"], true);
        assert_eq!(post_del_an["discrepancy_rate"]["numerator"], 0);
        assert_eq!(post_del_an["discrepancy_rate"]["denominator"], 0);
        assert_eq!(
            post_del_an["discrepancy_rate"]["excluded_non_comparable_count"],
            0
        );

        // 3. Issue D (unknown_count): mixed visible UNKNOWN group (3 on v2) + suppressed UNKNOWN
        //    group (1 on v1) MUST report unknown_count == 3 (visible_unknown_sum), NOT 4.
        let mut mfa_unk = MfaState::default();
        seed_control_domain_records(&mut mfa_unk);
        for i in 0..3 {
            let sid = format!("sub-unk-v2-{i}");
            let subj = format!("subj-unk-v2-{i}");
            mfa_unk.onboarding.submissions.insert(
                sid.clone(),
                OnboardingSubmissionRecord {
                    submission_id: sid,
                    tenant_id: "proj-alpha".to_owned(),
                    community_id: "comm-analytics".to_owned(),
                    subject_id: subj,
                    form_id: "form-analytics-v1".to_owned(),
                    form_version: 2,
                    rules_version: 1,
                    entry_generation: 1,
                    state: SubmissionState::Submitted,
                    version: 2,
                    answer: Some(SourceAnswer {
                        choice_id: "ch-unknown".to_owned(),
                        other_text: None,
                    }),
                    accepted_rules: true,
                    rules_accepted_at_secs: Some(T0 + 700 + i),
                    initial_space_policy_id: "isp-analytics".to_owned(),
                    initial_space_policy_revision: 1,
                    expiry_reason: None,
                    created_at_secs: T0 + 680 + i,
                    last_activity_at_secs: T0 + 700 + i,
                    expires_at_secs: T0 + DEFAULT_SUBMISSION_TTL_SECS,
                    submitted_at_secs: Some(T0 + 700 + i),
                },
            );
        }

        let mixed_unk_req = json!({
            "request_id": "req-b28-mixed-unk",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha", "resource_id": "comm-analytics" },
            "input": {
                "from": format_utc_rfc3339(T0),
                "to": format_utc_rfc3339(T1),
                "as_of": format_utc_rfc3339(T1)
            }
        });
        let mixed_unk =
            handle_analytics_read(&mfa_unk.onboarding, &mfa_unk.privacy, &ctx, &mixed_unk_req)
                .expect("mixed unknown read");
        assert_eq!(mixed_unk.envelope["result"]["suppressed"], false);
        assert_eq!(mixed_unk.envelope["result"]["unknown_count"], 3);
    }
}
