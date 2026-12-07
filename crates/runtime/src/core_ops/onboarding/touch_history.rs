//! DEV-28 Wave 2 (S2 ownership): Durable observed route evidence, provider event
//! deduplication (`(provider, binding_id, update_key)`), deterministic first/last
//! touch projection ordered by `(accepted_at_secs, evidence_id)`, and provenance separation.
//!
//! Security & architectural invariants:
//! - Server-side deduplication via `dedup_key = "{provider}:{binding_id}:{update_key}"`
//!   in `OnboardingState::event_dedup_keys`. Duplicate deliveries return `Ok((false, None))`
//!   without creating a touch, modifying `accepted_at_secs`, bumping `entry_generation`,
//!   or inflating analytics denominators.
//! - First/last touch projection is a pure derived query over `OnboardingState::touch_history`
//!   ordered strictly by `(accepted_at_secs, evidence_id)` — never browser arrival order
//!   or bare `observed_at_secs`.
//! - `handle_testing_observed_route` NEVER trusts client-supplied `campaign_id`,
//!   `campaign_revision`, or `observed_category_tag`; campaign resolution executes strictly
//!   server-side through `campaign_mapping::resolve_active_campaign`.
//! - Rejects raw URL/token leaks in observed route identifiers.
//! - Uses caller-supplied timestamps (`accepted_at_secs` / `now_secs`) only; zero ambient
//!   wall-clock calls. Rust 1.85.0 compatible (edition 2024, zero let-chains).

use super::{
    campaign_mapping::resolve_active_campaign,
    format_utc_rfc3339,
    model::{
        AttributionTouchHistoryRecord, OnboardingError, OnboardingState, is_valid_opaque_id,
    },
    reentry::current_entry_generation,
};
use serde::Deserialize;
use serde_json::{Value, json};

const PROVENANCE_OBSERVED_CONTEXT: &str = "OBSERVED_CONTEXT";
const PROVENANCE_SERVER_MATCHED: &str = "SERVER_MATCHED";
const PROVENANCE_SELF_REPORTED: &str = "SELF_REPORTED";
const PROVENANCE_UNKNOWN: &str = "UNKNOWN";

// ============================================================================
// Validation, Normalization & Leak-Prevention Helpers
// ============================================================================

fn contains_raw_url_or_secret(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    if lower.contains("http://")
        || lower.contains("https://")
        || lower.contains("tg://")
        || lower.contains("://")
        || lower.contains("t.me/")
    {
        return true;
    }
    if let Some((prefix, suffix)) = value.split_once(':') {
        if !prefix.is_empty()
            && prefix.chars().all(|c| c.is_ascii_digit())
            && suffix.len() >= 20
        {
            return true;
        }
    }
    false
}

fn validate_optional_route_field(
    raw: Option<&str>,
    field_name: &'static str,
    detail_code: &'static str,
) -> Result<Option<String>, OnboardingError> {
    let Some(val) = raw else {
        return Ok(None);
    };
    let trimmed = val.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if !is_valid_opaque_id(trimmed) {
        return Err(OnboardingError::invalid_request_field(
            detail_code,
            field_name,
            "FORMAT",
        ));
    }
    if contains_raw_url_or_secret(trimmed) {
        return Err(OnboardingError::invalid_request_field(
            "RAW_URL_OR_SECRET_FORBIDDEN",
            field_name,
            "URL_OR_TOKEN_FORBIDDEN",
        ));
    }
    Ok(Some(trimmed.to_owned()))
}

fn normalize_provenance(
    raw: &str,
    has_observed_invite: bool,
    has_campaign: bool,
) -> &'static str {
    let requested = match raw.trim().to_ascii_uppercase().as_str() {
        "SERVER_MATCHED" => Some(PROVENANCE_SERVER_MATCHED),
        "OBSERVED_CONTEXT" => Some(PROVENANCE_OBSERVED_CONTEXT),
        "SELF_REPORTED" => Some(PROVENANCE_SELF_REPORTED),
        "UNKNOWN" => Some(PROVENANCE_UNKNOWN),
        _ => None,
    };

    match requested {
        Some(PROVENANCE_SELF_REPORTED) => PROVENANCE_SELF_REPORTED,
        Some(PROVENANCE_SERVER_MATCHED) => {
            if has_campaign {
                PROVENANCE_SERVER_MATCHED
            } else if has_observed_invite {
                PROVENANCE_OBSERVED_CONTEXT
            } else {
                PROVENANCE_UNKNOWN
            }
        }
        Some(PROVENANCE_OBSERVED_CONTEXT) => {
            if has_observed_invite || has_campaign {
                PROVENANCE_OBSERVED_CONTEXT
            } else {
                PROVENANCE_UNKNOWN
            }
        }
        Some(PROVENANCE_UNKNOWN) => PROVENANCE_UNKNOWN,
        None => {
            if has_campaign {
                PROVENANCE_SERVER_MATCHED
            } else if has_observed_invite {
                PROVENANCE_OBSERVED_CONTEXT
            } else {
                PROVENANCE_UNKNOWN
            }
        }
        Some(_) => PROVENANCE_UNKNOWN,
    }
}

fn format_dedup_key(provider: &str, binding_id: &str, update_key: &str) -> String {
    format!("{provider}:{binding_id}:{update_key}")
}

#[derive(Clone, Debug, Deserialize)]
struct TestingObservedRoutePayload {
    #[serde(default)]
    kind: Option<String>,
    tenant_id: String,
    community_id: String,
    subject_id: String,
    provider: String,
    binding_id: String,
    update_key: String,
    #[serde(default)]
    observed_invite: Option<String>,
    #[serde(default)]
    observed_synthetic: Option<bool>,
    #[serde(default)]
    observed_at_secs: Option<i64>,
    #[serde(default)]
    accepted_at_secs: Option<i64>,
    #[serde(default)]
    entry_generation: Option<u64>,
    #[serde(default)]
    provenance: Option<String>,
}

// ============================================================================
// Public Contract & Domain Helpers (Exact S1 Signatures Preserved)
// ============================================================================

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
    if !is_valid_opaque_id(tenant_id) {
        return Err(OnboardingError::invalid_request_field(
            "TENANT_ID_INVALID",
            "tenant_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(community_id) {
        return Err(OnboardingError::invalid_request_field(
            "COMMUNITY_ID_INVALID",
            "community_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(subject_id) {
        return Err(OnboardingError::invalid_request_field(
            "SUBJECT_ID_INVALID",
            "subject_id",
            "FORMAT",
        ));
    }
    if entry_generation < 1 {
        return Err(OnboardingError::invalid_request_field(
            "ENTRY_GENERATION_INVALID",
            "entry_generation",
            "MIN_1",
        ));
    }
    if !is_valid_opaque_id(provider) {
        return Err(OnboardingError::invalid_request_field(
            "PROVIDER_INVALID",
            "provider",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(binding_id) {
        return Err(OnboardingError::invalid_request_field(
            "BINDING_ID_INVALID",
            "binding_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(update_key) {
        return Err(OnboardingError::invalid_request_field(
            "UPDATE_KEY_INVALID",
            "update_key",
            "FORMAT",
        ));
    }
    if accepted_at_secs <= 0 {
        return Err(OnboardingError::invalid_request_field(
            "ACCEPTED_AT_INVALID",
            "accepted_at_secs",
            "POSITIVE_REQUIRED",
        ));
    }
    if let Some(obs_ts) = observed_at_secs {
        if obs_ts <= 0 {
            return Err(OnboardingError::invalid_request_field(
                "OBSERVED_AT_INVALID",
                "observed_at_secs",
                "POSITIVE_REQUIRED",
            ));
        }
    }

    let clean_invite =
        validate_optional_route_field(observed_invite, "observed_invite", "OBSERVED_INVITE_INVALID")?;
    let clean_campaign_id =
        validate_optional_route_field(campaign_id, "campaign_id", "CAMPAIGN_ID_INVALID")?;
    let clean_category_tag = validate_optional_route_field(
        observed_category_tag,
        "observed_category_tag",
        "CATEGORY_TAG_INVALID",
    )?;

    if let Some(rev) = campaign_revision {
        if rev < 1 {
            return Err(OnboardingError::invalid_request_field(
                "CAMPAIGN_REVISION_INVALID",
                "campaign_revision",
                "MIN_1",
            ));
        }
    }
    let effective_campaign_revision = if clean_campaign_id.is_some() {
        campaign_revision
    } else {
        None
    };

    let normalized_provenance = normalize_provenance(
        provenance,
        clean_invite.is_some(),
        clean_campaign_id.is_some(),
    );

    let dedup_key = format_dedup_key(provider, binding_id, update_key);
    if !onboarding.event_dedup_keys.insert(dedup_key.clone()) {
        return Ok((false, None));
    }

    let seq = onboarding.next_seq();
    let evidence_id = format!("ev-touch-{seq:06}");

    let record = AttributionTouchHistoryRecord {
        evidence_id,
        tenant_id: tenant_id.to_owned(),
        community_id: community_id.to_owned(),
        subject_id: subject_id.to_owned(),
        entry_generation,
        submission_id: None,
        dedup_key,
        observed_invite: clean_invite,
        campaign_id: clean_campaign_id,
        campaign_revision: effective_campaign_revision,
        observed_category_tag: clean_category_tag,
        observed_synthetic,
        provenance: normalized_provenance.to_owned(),
        observed_at_secs,
        accepted_at_secs,
        self_report: None,
        is_reused_form: false,
    };

    onboarding.touch_history.push(record.clone());
    Ok((true, Some(record)))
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
    if tenant_id.is_empty() || community_id.is_empty() || subject_id.is_empty() {
        return (None, None);
    }
    let first = onboarding
        .touch_history
        .iter()
        .filter(|t| {
            t.tenant_id == tenant_id
                && t.community_id == community_id
                && t.subject_id == subject_id
        })
        .min_by_key(|t| (t.accepted_at_secs, t.evidence_id.as_str()));
    let last = onboarding
        .touch_history
        .iter()
        .filter(|t| {
            t.tenant_id == tenant_id
                && t.community_id == community_id
                && t.subject_id == subject_id
        })
        .max_by_key(|t| (t.accepted_at_secs, t.evidence_id.as_str()));
    (first, last)
}

/// Handles `POST /v2/testing/attribution-event` (`kind: "OBSERVED_ROUTE"`).
///
/// Never trusts client-supplied `campaign_id`, `campaign_revision`, or
/// `observed_category_tag`; resolves campaign metadata strictly server-side via
/// `campaign_mapping::resolve_active_campaign`.
pub fn handle_testing_observed_route(
    onboarding: &mut OnboardingState,
    payload: &Value,
    now_secs: i64,
) -> Result<Value, OnboardingError> {
    let req = serde_json::from_value::<TestingObservedRoutePayload>(payload.clone())
        .map_err(|_| OnboardingError::invalid_request("OBSERVED_ROUTE_PAYLOAD_INVALID"))?;

    if let Some(ref kind) = req.kind {
        if kind != "OBSERVED_ROUTE" {
            return Err(OnboardingError::invalid_request_field(
                "INVALID_EVENT_KIND",
                "kind",
                "OBSERVED_ROUTE_REQUIRED",
            ));
        }
    }

    if !is_valid_opaque_id(&req.tenant_id) {
        return Err(OnboardingError::invalid_request_field(
            "TENANT_ID_INVALID",
            "tenant_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.community_id) {
        return Err(OnboardingError::invalid_request_field(
            "COMMUNITY_ID_INVALID",
            "community_id",
            "FORMAT",
        ));
    }
    if !onboarding.communities.is_empty() {
        let valid_comm = onboarding
            .communities
            .get(&req.community_id)
            .is_some_and(|c| c.tenant_id == req.tenant_id);
        if !valid_comm {
            return Err(OnboardingError::not_found("COMMUNITY_NOT_FOUND"));
        }
    }

    let clean_invite = validate_optional_route_field(
        req.observed_invite.as_deref(),
        "observed_invite",
        "OBSERVED_INVITE_INVALID",
    )?;

    // Strictly server-side campaign resolution — client overrides are ignored.
    let resolved_campaign: Option<(String, u64, String)> = match clean_invite.as_deref() {
        Some(invite) => {
            resolve_active_campaign(onboarding, &req.tenant_id, &req.community_id, invite)
        }
        None => None,
    };

    let (campaign_id, campaign_revision, observed_category_tag, provenance) =
        match resolved_campaign {
            Some((cid, rev, cat_tag)) => (
                Some(cid),
                Some(rev),
                Some(cat_tag),
                PROVENANCE_SERVER_MATCHED,
            ),
            None => {
                let fallback_prov = match req.provenance.as_deref() {
                    Some(raw) => normalize_provenance(raw, clean_invite.is_some(), false),
                    None => {
                        if clean_invite.is_some() {
                            PROVENANCE_OBSERVED_CONTEXT
                        } else {
                            PROVENANCE_UNKNOWN
                        }
                    }
                };
                (None, None, None, fallback_prov)
            }
        };

    let entry_generation = match req.entry_generation {
        Some(gen_val) => gen_val,
        None => current_entry_generation(
            onboarding,
            &req.tenant_id,
            &req.community_id,
            &req.subject_id,
        ),
    };
    let accepted_at_secs = req.accepted_at_secs.unwrap_or(now_secs);
    let observed_synthetic = req.observed_synthetic.unwrap_or(true);
    let dedup_key = format_dedup_key(&req.provider, &req.binding_id, &req.update_key);

    let (inserted, rec_opt) = record_observed_route(
        onboarding,
        &req.tenant_id,
        &req.community_id,
        &req.subject_id,
        entry_generation,
        &req.provider,
        &req.binding_id,
        &req.update_key,
        clean_invite.as_deref(),
        campaign_id.as_deref(),
        campaign_revision,
        observed_category_tag.as_deref(),
        observed_synthetic,
        provenance,
        req.observed_at_secs,
        accepted_at_secs,
    )?;

    if inserted {
        let Some(rec) = rec_opt else {
            return Err(OnboardingError::invalid_state("TOUCH_RECORD_MISSING"));
        };
        Ok(json!({
            "inserted": true,
            "deduplicated": false,
            "evidence_id": rec.evidence_id,
            "accepted_at": format_utc_rfc3339(rec.accepted_at_secs),
            "observed_at": rec.observed_at_secs.map(format_utc_rfc3339),
            "campaign_id": rec.campaign_id,
            "campaign_revision": rec.campaign_revision,
            "observed_synthetic": rec.observed_synthetic,
        }))
    } else {
        let existing = onboarding
            .touch_history
            .iter()
            .find(|t| t.dedup_key == dedup_key);
        Ok(json!({
            "inserted": false,
            "deduplicated": true,
            "evidence_id": existing.map(|t| t.evidence_id.as_str()),
            "accepted_at": existing.map(|t| format_utc_rfc3339(t.accepted_at_secs)),
            "observed_at": existing.and_then(|t| t.observed_at_secs.map(format_utc_rfc3339)),
            "campaign_id": existing.and_then(|t| t.campaign_id.as_deref()),
            "campaign_revision": existing.and_then(|t| t.campaign_revision),
            "observed_synthetic": existing.map(|t| t.observed_synthetic).unwrap_or(observed_synthetic),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core_ops::onboarding::model::{DEV27_SEED_TS_SECS, ensure_synthetic_dev27_fixtures},
        mfa::MfaState,
    };

    fn seeded_onboarding() -> OnboardingState {
        let mut state = MfaState::default();
        let _ = ensure_synthetic_dev27_fixtures(&mut state);
        state.onboarding
    }

    #[test]
    fn record_observed_route_deduplicates_five_deliveries_to_single_touch() {
        let mut ob = seeded_onboarding();
        let base_ts = DEV27_SEED_TS_SECS + 100;

        let (inserted_1, rec_1) = record_observed_route(
            &mut ob,
            "proj-alpha",
            "comm-analytics",
            "subj-dedup-1",
            1,
            "telegram",
            "bind-alpha-1",
            "upd-9001",
            Some("invite-analytics-tg"),
            Some("camp-analytics-tg"),
            Some(1),
            Some("telegram_channel"),
            true,
            "SERVER_MATCHED",
            Some(base_ts - 5),
            base_ts,
        )
        .expect("initial observed route records cleanly");

        assert!(inserted_1);
        let first_rec = rec_1.expect("inserted touch returned");
        assert_eq!(first_rec.evidence_id, "ev-touch-000001");
        assert_eq!(first_rec.dedup_key, "telegram:bind-alpha-1:upd-9001");
        assert_eq!(first_rec.accepted_at_secs, base_ts);
        assert_eq!(first_rec.observed_at_secs, Some(base_ts - 5));
        assert_eq!(first_rec.provenance, "SERVER_MATCHED");
        let counter_after_first = ob.counter;

        // Deliver the exact same (provider, binding_id, update_key) 4 more times with newer timestamps
        for offset in 1..=4 {
            let (ins, rec) = record_observed_route(
                &mut ob,
                "proj-alpha",
                "comm-analytics",
                "subj-dedup-1",
                1,
                "telegram",
                "bind-alpha-1",
                "upd-9001",
                Some("invite-analytics-tg"),
                Some("camp-analytics-tg"),
                Some(1),
                Some("telegram_channel"),
                true,
                "SERVER_MATCHED",
                Some(base_ts + offset * 10),
                base_ts + offset * 10,
            )
            .expect("duplicate delivery succeeds idempotently");
            assert!(!ins);
            assert!(rec.is_none());
        }

        assert_eq!(ob.touch_history.len(), 1);
        assert_eq!(ob.touch_history[0].accepted_at_secs, base_ts);
        assert_eq!(ob.touch_history[0].evidence_id, "ev-touch-000001");
        assert_eq!(ob.counter, counter_after_first);
        assert!(ob.entry_generations.is_empty());
    }

    #[test]
    fn first_last_for_scope_uses_deterministic_accepted_at_and_evidence_id_tie_breaker() {
        let mut ob = seeded_onboarding();
        let t_early = DEV27_SEED_TS_SECS + 200;
        let t_tie = DEV27_SEED_TS_SECS + 500;

        // Insert a later accepted_at touch FIRST (simulating out-of-order arrival)
        let (_, rec_tie_a) = record_observed_route(
            &mut ob,
            "proj-alpha",
            "comm-analytics",
            "subj-order-1",
            1,
            "telegram",
            "bind-alpha-1",
            "upd-tie-a",
            Some("invite-b"),
            None,
            None,
            None,
            true,
            "OBSERVED_CONTEXT",
            Some(t_early - 50), // earlier observed_at must NOT override accepted_at
            t_tie,
        )
        .expect("tie_a recorded");
        let rec_tie_a = rec_tie_a.expect("tie_a present");

        // Insert an earlier accepted_at touch SECOND (must become `first`)
        let (_, rec_earliest) = record_observed_route(
            &mut ob,
            "proj-alpha",
            "comm-analytics",
            "subj-order-1",
            1,
            "telegram",
            "bind-alpha-1",
            "upd-earliest",
            Some("invite-a"),
            None,
            None,
            None,
            true,
            "OBSERVED_CONTEXT",
            Some(t_tie + 100), // later observed_at must NOT override accepted_at
            t_early,
        )
        .expect("earliest recorded");
        let rec_earliest = rec_earliest.expect("earliest present");

        // Insert another touch with the exact same `t_tie` accepted_at -> larger evidence_id wins `last`
        let (_, rec_tie_b) = record_observed_route(
            &mut ob,
            "proj-alpha",
            "comm-analytics",
            "subj-order-1",
            2,
            "telegram",
            "bind-alpha-1",
            "upd-tie-b",
            Some("invite-c"),
            None,
            None,
            None,
            true,
            "OBSERVED_CONTEXT",
            Some(t_early - 100),
            t_tie,
        )
        .expect("tie_b recorded");
        let rec_tie_b = rec_tie_b.expect("tie_b present");

        // Noise touch for another subject in the same community must be excluded
        let _ = record_observed_route(
            &mut ob,
            "proj-alpha",
            "comm-analytics",
            "subj-other",
            1,
            "telegram",
            "bind-alpha-1",
            "upd-other",
            Some("invite-other"),
            None,
            None,
            None,
            true,
            "OBSERVED_CONTEXT",
            None,
            t_early - 10,
        )
        .expect("other subject recorded");

        let (first, last) =
            first_last_for_scope(&ob, "proj-alpha", "comm-analytics", "subj-order-1");
        let first = first.expect("first touch found");
        let last = last.expect("last touch found");

        assert_eq!(first.evidence_id, rec_earliest.evidence_id);
        assert_eq!(first.accepted_at_secs, t_early);
        assert_eq!(last.evidence_id, rec_tie_b.evidence_id);
        assert!(rec_tie_b.evidence_id > rec_tie_a.evidence_id);
        assert_eq!(last.accepted_at_secs, t_tie);

        // Unrelated scope returns (None, None)
        let (none_first, none_last) =
            first_last_for_scope(&ob, "proj-beta", "comm-analytics", "subj-order-1");
        assert!(none_first.is_none());
        assert!(none_last.is_none());
    }

    #[test]
    fn provenance_and_url_leak_guards_separate_unknown_observed_and_server_matched() {
        let mut ob = seeded_onboarding();
        let ts = DEV27_SEED_TS_SECS + 300;

        // 1. Unknown route downgrades even if caller requested SERVER_MATCHED
        let (ins_unk, rec_unk) = record_observed_route(
            &mut ob,
            "proj-alpha",
            "comm-analytics",
            "subj-prov-1",
            1,
            "telegram",
            "bind-1",
            "upd-unk",
            None,
            None,
            None,
            None,
            true,
            "SERVER_MATCHED",
            None,
            ts,
        )
        .expect("unknown route recorded");
        assert!(ins_unk);
        let rec_unk = rec_unk.expect("unknown record");
        assert_eq!(rec_unk.provenance, "UNKNOWN");
        assert!(rec_unk.observed_invite.is_none());
        assert!(rec_unk.campaign_id.is_none());

        // 2. Observed invite without campaign -> OBSERVED_CONTEXT
        let (_, rec_obs) = record_observed_route(
            &mut ob,
            "proj-alpha",
            "comm-analytics",
            "subj-prov-1",
            1,
            "telegram",
            "bind-1",
            "upd-obs",
            Some("invite-unmapped-01"),
            None,
            None,
            None,
            true,
            "SERVER_MATCHED",
            Some(ts - 1),
            ts + 1,
        )
        .expect("observed-only route recorded");
        assert_eq!(rec_obs.expect("obs record").provenance, "OBSERVED_CONTEXT");

        // 3. Server-matched route preserves SERVER_MATCHED & campaign fields
        let (_, rec_srv) = record_observed_route(
            &mut ob,
            "proj-alpha",
            "comm-analytics",
            "subj-prov-1",
            1,
            "telegram",
            "bind-1",
            "upd-srv",
            Some("invite-analytics-tg"),
            Some("camp-analytics-tg"),
            Some(1),
            Some("telegram_channel"),
            true,
            "SERVER_MATCHED",
            Some(ts),
            ts + 2,
        )
        .expect("server-matched route recorded");
        let rec_srv = rec_srv.expect("server record");
        assert_eq!(rec_srv.provenance, "SERVER_MATCHED");
        assert_eq!(rec_srv.campaign_id.as_deref(), Some("camp-analytics-tg"));
        assert_eq!(rec_srv.campaign_revision, Some(1));
        assert_eq!(
            rec_srv.observed_category_tag.as_deref(),
            Some("telegram_channel")
        );

        // 4. Raw URL in observed_invite rejected without poisoning dedup set
        let err = record_observed_route(
            &mut ob,
            "proj-alpha",
            "comm-analytics",
            "subj-prov-1",
            1,
            "telegram",
            "bind-1",
            "upd-url-leak",
            Some("https://t.me/+secretInvite"),
            None,
            None,
            None,
            true,
            "OBSERVED_CONTEXT",
            None,
            ts + 3,
        )
        .expect_err("raw URL must be rejected");
        assert_eq!(err.status, 400);
        assert_eq!(err.detail_code, "RAW_URL_OR_SECRET_FORBIDDEN");
        assert!(!ob.event_dedup_keys.contains("telegram:bind-1:upd-url-leak"));
    }

    #[test]
    fn testing_handler_ignores_client_campaign_override_and_deduplicates_replays() {
        let mut ob = seeded_onboarding();
        let now = DEV27_SEED_TS_SECS + 400;

        let payload = json!({
            "kind": "OBSERVED_ROUTE",
            "tenant_id": "proj-alpha",
            "community_id": "comm-analytics",
            "subject_id": "subj-handler-1",
            "provider": "telegram",
            "binding_id": "bind-alpha-1",
            "update_key": "upd-handler-1",
            "observed_invite": "invite-analytics-tg",
            "campaign_id": "spoofed-client-campaign",
            "campaign_revision": 999,
            "observed_synthetic": true,
            "observed_at_secs": now - 10,
            "accepted_at_secs": now
        });

        let expected_server_camp =
            resolve_active_campaign(&ob, "proj-alpha", "comm-analytics", "invite-analytics-tg");

        let res1 = handle_testing_observed_route(&mut ob, &payload, now)
            .expect("first testing observed route succeeds");
        assert_eq!(res1["inserted"], true);
        assert_eq!(res1["deduplicated"], false);
        assert_ne!(res1["campaign_id"], "spoofed-client-campaign");
        assert_eq!(
            res1["campaign_id"].as_str(),
            expected_server_camp.as_ref().map(|(c, _, _)| c.as_str())
        );
        assert_eq!(
            res1["campaign_revision"].as_u64(),
            expected_server_camp.as_ref().map(|(_, r, _)| *r)
        );
        let original_evidence_id = res1["evidence_id"]
            .as_str()
            .expect("evidence_id string")
            .to_owned();
        let original_accepted_at = res1["accepted_at"]
            .as_str()
            .expect("accepted_at string")
            .to_owned();

        // Replay with a newer accepted_at_secs -> deduplicated cleanly, original evidence_id & accepted_at preserved
        let mut replay_payload = payload.clone();
        replay_payload["accepted_at_secs"] = json!(now + 60);
        let res2 = handle_testing_observed_route(&mut ob, &replay_payload, now + 60)
            .expect("duplicate testing observed route succeeds");
        assert_eq!(res2["inserted"], false);
        assert_eq!(res2["deduplicated"], true);
        assert_eq!(res2["evidence_id"], original_evidence_id);
        assert_eq!(res2["accepted_at"], original_accepted_at);
        assert_eq!(ob.touch_history.len(), 1);

        // Unknown observed route (no invite) records UNKNOWN provenance cleanly
        let unknown_payload = json!({
            "kind": "OBSERVED_ROUTE",
            "tenant_id": "proj-alpha",
            "community_id": "comm-analytics",
            "subject_id": "subj-handler-2",
            "provider": "telegram",
            "binding_id": "bind-alpha-1",
            "update_key": "upd-handler-unk"
        });
        let res_unk = handle_testing_observed_route(&mut ob, &unknown_payload, now + 5)
            .expect("unknown route succeeds");
        assert_eq!(res_unk["inserted"], true);
        assert!(res_unk["campaign_id"].is_null());
        assert_eq!(ob.touch_history[1].provenance, "UNKNOWN");

        // Cross-tenant community rejected fail-closed with 404
        let cross_payload = json!({
            "kind": "OBSERVED_ROUTE",
            "tenant_id": "proj-alpha",
            "community_id": "comm-beta",
            "subject_id": "subj-handler-3",
            "provider": "telegram",
            "binding_id": "bind-alpha-1",
            "update_key": "upd-handler-cross"
        });
        let err = handle_testing_observed_route(&mut ob, &cross_payload, now + 10)
            .expect_err("cross-tenant community must fail");
        assert_eq!(err.status, 404);
        assert_eq!(err.detail_code, "COMMUNITY_NOT_FOUND");
    }
}
