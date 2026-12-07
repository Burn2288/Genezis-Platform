//! DEV-28 Wave 2 (S3): Versioned `CampaignMappingRevision` publish/activate/resolve,
//! historical revision immutability, inert inactive rows, and canonical `CR-05.source.read.v1`
//! `quality` classification (`OBSERVED` | `SELF_REPORTED` | `CONFLICT` | `UNKNOWN`).
//!
//! Security & domain invariants:
//! - Rejects raw URLs (`http://`, `https://`, `t.me/`, `tg://`, `://`, query params)
//!   and raw bot token patterns (`^\d+:[A-Za-z0-9_-]{20,}$` / synthetic test tokens)
//!   inside `observed_invite`, `route_fingerprint`, `campaign_id`, and `category_tag`.
//! - Computes deterministic domain-separated SHA-256 `bundle_sha256` over canonical
//!   sorted route rules.
//! - Historical revisions and prior attribution touches bound to older revisions remain
//!   100% immutable when a new revision activates.
//! - Future (`effective_at_secs > now_secs`) or unactivated (`activate: false`) rows stay
//!   strictly `active: false` and NEVER overwrite `active_campaign_mapping_refs`.
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains, zero ambient clock calls).

use super::model::{
    ActiveCampaignMappingRef, CampaignMappingRevisionRecord, CampaignRouteRule, ChoiceKind,
    OnboardingError, OnboardingState, is_valid_opaque_id,
};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

const MAX_CAMPAIGN_ROUTES: usize = 1000;
const CAMPAIGN_BUNDLE_DOMAIN: &[u8] = b"DEV28_CAMPAIGN_MAPPING_BUNDLE_V1\0";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TestingCampaignMappingPublishPayload {
    #[serde(default)]
    kind: Option<String>,
    tenant_id: String,
    community_id: String,
    mapping_id: String,
    routes: Vec<CampaignRouteRule>,
    #[serde(default)]
    effective_at_secs: Option<i64>,
    #[serde(default)]
    activate: Option<bool>,
}

fn encode_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn looks_like_telegram_bot_token(value: &str) -> bool {
    let trimmed = value.trim();
    let Some((left, right)) = trimmed.split_once(':') else {
        return false;
    };
    !left.is_empty()
        && left.bytes().all(|b| b.is_ascii_digit())
        && right.len() >= 20
        && right
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn contains_raw_url_or_secret_leak(value: &str) -> bool {
    let trimmed = value.trim();
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains("http://")
        || lower.contains("https://")
        || lower.contains("tg://")
        || lower.contains("t.me/")
        || lower.contains("://")
        || trimmed.contains('?')
        || lower.contains("_test:")
    {
        return true;
    }
    if looks_like_telegram_bot_token(trimmed) {
        return true;
    }
    for token in trimmed.split_whitespace() {
        if looks_like_telegram_bot_token(token) {
            return true;
        }
    }
    false
}

fn compute_bundle_sha256(routes: &[CampaignRouteRule]) -> String {
    let mut canonical: Vec<&CampaignRouteRule> = routes.iter().collect();
    canonical.sort_by(|a, b| {
        a.route_fingerprint
            .cmp(&b.route_fingerprint)
            .then_with(|| a.observed_invite.cmp(&b.observed_invite))
            .then_with(|| a.campaign_id.cmp(&b.campaign_id))
            .then_with(|| a.category_tag.cmp(&b.category_tag))
    });

    let canonical_json = json!(
        canonical
            .into_iter()
            .map(|r| json!({
                "campaign_id": r.campaign_id,
                "category_tag": r.category_tag,
                "observed_invite": r.observed_invite,
                "route_fingerprint": r.route_fingerprint,
            }))
            .collect::<Vec<Value>>()
    );
    let serialized = serde_json::to_vec(&canonical_json).unwrap_or_default();

    let mut hasher = Sha256::new();
    hasher.update(CAMPAIGN_BUNDLE_DOMAIN);
    hasher.update(&serialized);
    encode_hex(&hasher.finalize())
}

fn validate_and_normalize_routes(
    routes: Vec<CampaignRouteRule>,
) -> Result<Vec<CampaignRouteRule>, OnboardingError> {
    if routes.is_empty() || routes.len() > MAX_CAMPAIGN_ROUTES {
        return Err(OnboardingError::invalid_request_field(
            "CAMPAIGN_ROUTES_COUNT_INVALID",
            "routes",
            "RANGE",
        ));
    }

    let mut seen_fingerprints: BTreeSet<String> = BTreeSet::new();
    let mut seen_invites: BTreeSet<String> = BTreeSet::new();
    let mut normalized = Vec::with_capacity(routes.len());

    for (idx, rule) in routes.into_iter().enumerate() {
        let fp = rule.route_fingerprint.trim().to_owned();
        let invite = rule.observed_invite.trim().to_owned();
        let camp = rule.campaign_id.trim().to_owned();
        let tag = rule.category_tag.trim().to_owned();

        if !is_valid_opaque_id(&fp) {
            return Err(OnboardingError::invalid_request_field(
                "INVALID_ROUTE_FINGERPRINT",
                format!("routes[{idx}].route_fingerprint"),
                "FORMAT",
            ));
        }
        if !is_valid_opaque_id(&invite) {
            return Err(OnboardingError::invalid_request_field(
                "INVALID_OBSERVED_INVITE",
                format!("routes[{idx}].observed_invite"),
                "FORMAT",
            ));
        }
        if !is_valid_opaque_id(&camp) {
            return Err(OnboardingError::invalid_request_field(
                "INVALID_CAMPAIGN_ID",
                format!("routes[{idx}].campaign_id"),
                "FORMAT",
            ));
        }
        if !is_valid_opaque_id(&tag) {
            return Err(OnboardingError::invalid_request_field(
                "INVALID_CATEGORY_TAG",
                format!("routes[{idx}].category_tag"),
                "FORMAT",
            ));
        }

        if contains_raw_url_or_secret_leak(&fp) {
            return Err(OnboardingError::invalid_request_field(
                "RAW_URL_OR_TOKEN_FORBIDDEN",
                format!("routes[{idx}].route_fingerprint"),
                "FORMAT",
            ));
        }
        if contains_raw_url_or_secret_leak(&invite) {
            return Err(OnboardingError::invalid_request_field(
                "RAW_URL_OR_TOKEN_FORBIDDEN",
                format!("routes[{idx}].observed_invite"),
                "FORMAT",
            ));
        }
        if contains_raw_url_or_secret_leak(&camp) {
            return Err(OnboardingError::invalid_request_field(
                "RAW_URL_OR_TOKEN_FORBIDDEN",
                format!("routes[{idx}].campaign_id"),
                "FORMAT",
            ));
        }
        if contains_raw_url_or_secret_leak(&tag) {
            return Err(OnboardingError::invalid_request_field(
                "RAW_URL_OR_TOKEN_FORBIDDEN",
                format!("routes[{idx}].category_tag"),
                "FORMAT",
            ));
        }

        if !seen_fingerprints.insert(fp.clone()) {
            return Err(OnboardingError::invalid_request_field(
                "DUPLICATE_ROUTE_FINGERPRINT",
                format!("routes[{idx}].route_fingerprint"),
                "FORMAT",
            ));
        }
        if !seen_invites.insert(invite.clone()) {
            return Err(OnboardingError::invalid_request_field(
                "DUPLICATE_OBSERVED_INVITE",
                format!("routes[{idx}].observed_invite"),
                "FORMAT",
            ));
        }

        normalized.push(CampaignRouteRule {
            route_fingerprint: fp,
            observed_invite: invite,
            campaign_id: camp,
            category_tag: tag,
        });
    }

    Ok(normalized)
}

#[allow(clippy::too_many_arguments)]
fn publish_mapping_internal(
    onboarding: &mut OnboardingState,
    tenant_id: &str,
    community_id: &str,
    mapping_id: &str,
    routes: Vec<CampaignRouteRule>,
    effective_at_secs: i64,
    now_secs: i64,
    activate_requested: bool,
) -> Result<CampaignMappingRevisionRecord, OnboardingError> {
    let tenant = tenant_id.trim();
    let community = community_id.trim();
    let mapping = mapping_id.trim();

    if !is_valid_opaque_id(tenant) {
        return Err(OnboardingError::invalid_request_field(
            "INVALID_TENANT_ID",
            "tenant_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(community) {
        return Err(OnboardingError::invalid_request_field(
            "INVALID_COMMUNITY_ID",
            "community_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(mapping) || contains_raw_url_or_secret_leak(mapping) {
        return Err(OnboardingError::invalid_request_field(
            "INVALID_MAPPING_ID",
            "mapping_id",
            "FORMAT",
        ));
    }

    if let Some(comm_rec) = onboarding.communities.get(community) {
        if comm_rec.tenant_id != tenant {
            return Err(OnboardingError::not_found("COMMUNITY_NOT_FOUND"));
        }
    } else if !onboarding.communities.is_empty() {
        return Err(OnboardingError::not_found("COMMUNITY_NOT_FOUND"));
    }

    // Ensure an existing mapping_id cannot be reused across a different tenant/community.
    for existing in onboarding.campaign_mappings.values() {
        if existing.mapping_id == mapping
            && (existing.tenant_id != tenant || existing.community_id != community)
        {
            return Err(OnboardingError::forbidden("MAPPING_SCOPE_MISMATCH"));
        }
    }

    let normalized_routes = validate_and_normalize_routes(routes)?;
    let bundle_sha256 = compute_bundle_sha256(&normalized_routes);

    let max_revision = onboarding
        .campaign_mappings
        .values()
        .filter(|r| r.mapping_id == mapping)
        .map(|r| r.revision)
        .max()
        .unwrap_or(0);
    let new_revision = max_revision.saturating_add(1);

    let max_config_version = onboarding
        .campaign_mappings
        .values()
        .filter(|r| r.tenant_id == tenant && r.community_id == community)
        .map(|r| r.config_version)
        .max()
        .unwrap_or(0);
    let new_config_version = max_config_version.saturating_add(1);

    // Future-dated (`effective_at_secs > now_secs`) or `activate: false` rows MUST remain inert.
    let should_activate = activate_requested && effective_at_secs <= now_secs;

    if should_activate {
        for rec in onboarding.campaign_mappings.values_mut() {
            if rec.tenant_id == tenant && rec.community_id == community && rec.active {
                rec.active = false;
            }
        }
    }

    let record = CampaignMappingRevisionRecord {
        mapping_id: mapping.to_owned(),
        tenant_id: tenant.to_owned(),
        community_id: community.to_owned(),
        revision: new_revision,
        bundle_sha256: bundle_sha256.clone(),
        effective_at_secs,
        config_version: new_config_version,
        active: should_activate,
        routes: normalized_routes,
        created_at_secs: now_secs,
    };

    onboarding.campaign_mappings.insert(
        OnboardingState::campaign_mapping_key(mapping, new_revision),
        record.clone(),
    );

    if should_activate {
        onboarding.active_campaign_mapping_refs.insert(
            community.to_owned(),
            ActiveCampaignMappingRef {
                mapping_id: mapping.to_owned(),
                revision: new_revision,
                bundle_sha256,
                activated_at_secs: now_secs,
            },
        );
        onboarding.bump_analytics_watermark(now_secs, "CAMPAIGN_MAPPING_ACTIVATED");
    }

    Ok(record)
}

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
    publish_mapping_internal(
        onboarding,
        tenant_id,
        community_id,
        mapping_id,
        routes,
        effective_at_secs,
        now_secs,
        true,
    )
}

/// Resolves an `observed_invite` against the currently active `CampaignMappingRevisionRecord`
/// for `(tenant_id, community_id)`, returning `Some((campaign_id, revision, category_tag))`.
pub fn resolve_active_campaign(
    onboarding: &OnboardingState,
    tenant_id: &str,
    community_id: &str,
    observed_invite: &str,
) -> Option<(String, u64, String)> {
    let needle = observed_invite.trim();
    if needle.is_empty() {
        return None;
    }

    let active_ref = onboarding.active_campaign_mapping_refs.get(community_id)?;
    let key = OnboardingState::campaign_mapping_key(&active_ref.mapping_id, active_ref.revision);
    let rec = onboarding.campaign_mappings.get(&key)?;

    if rec.tenant_id != tenant_id
        || rec.community_id != community_id
        || !rec.active
        || rec.bundle_sha256 != active_ref.bundle_sha256
    {
        return None;
    }

    for rule in &rec.routes {
        if rule.observed_invite == needle || rule.route_fingerprint == needle {
            return Some((
                rule.campaign_id.clone(),
                rec.revision,
                rule.category_tag.clone(),
            ));
        }
    }

    None
}

fn non_empty_trimmed(val: Option<&str>) -> Option<&str> {
    match val {
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed)
            }
        }
        None => None,
    }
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
    let obs_invite = non_empty_trimmed(observed_invite);
    let obs_campaign = non_empty_trimmed(campaign_id);
    let obs_tag = non_empty_trimmed(observed_category_tag);
    let self_tag = non_empty_trimmed(self_report_category_tag);

    // Deterministic comparability applies ONLY when observed has a category_tag AND
    // self-report is ChoiceKind::Known with a comparable category_tag.
    // ChoiceKind::Unknown and ChoiceKind::Other are non-comparable (never CONFLICT).
    if self_report_choice_kind == Some(ChoiceKind::Known) {
        if let Some(obs_cat) = obs_tag {
            if let Some(self_cat) = self_tag {
                if obs_cat.eq_ignore_ascii_case(self_cat) {
                    return "OBSERVED";
                }
                return "CONFLICT";
            }
        }
    }

    if obs_invite.is_some() || obs_campaign.is_some() {
        return "OBSERVED";
    }

    match self_report_choice_kind {
        Some(ChoiceKind::Known) | Some(ChoiceKind::Other) => "SELF_REPORTED",
        Some(ChoiceKind::Unknown) | None => "UNKNOWN",
    }
}

/// Handles `POST /v2/testing/attribution-event` (`kind: "CAMPAIGN_MAPPING_PUBLISH"`).
pub fn handle_testing_campaign_mapping_publish(
    onboarding: &mut OnboardingState,
    payload: &Value,
    now_secs: i64,
) -> Result<Value, OnboardingError> {
    let parsed: TestingCampaignMappingPublishPayload = serde_json::from_value(payload.clone())
        .map_err(|_| OnboardingError::invalid_request("INVALID_CAMPAIGN_MAPPING_PUBLISH_PAYLOAD"))?;
    let _ = &parsed.kind;

    let effective_at_secs = parsed.effective_at_secs.unwrap_or(now_secs);
    let activate_requested = parsed.activate.unwrap_or(true);

    let record = publish_mapping_internal(
        onboarding,
        &parsed.tenant_id,
        &parsed.community_id,
        &parsed.mapping_id,
        parsed.routes,
        effective_at_secs,
        now_secs,
        activate_requested,
    )?;

    Ok(json!({
        "mapping_id": record.mapping_id,
        "tenant_id": record.tenant_id,
        "community_id": record.community_id,
        "revision": record.revision,
        "config_version": record.config_version,
        "bundle_sha256": record.bundle_sha256,
        "effective_at_secs": record.effective_at_secs,
        "active": record.active,
        "routes_count": record.routes.len(),
        "analytics_watermark_epoch": onboarding.analytics_watermark_epoch,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core_ops::onboarding::model::{
        AttributionTouchHistoryRecord, DEV27_SEED_TS_SECS, ensure_synthetic_dev27_fixtures,
    };
    use crate::mfa::MfaState;

    fn seeded_onboarding() -> OnboardingState {
        let mut mfa = MfaState::default();
        ensure_synthetic_dev27_fixtures(&mut mfa);
        mfa.onboarding
    }

    #[test]
    fn inactive_future_row_remains_strictly_inert_and_preserves_active_ref() {
        let mut ob = seeded_onboarding();
        let now = DEV27_SEED_TS_SECS + 100;
        let orig_ref = ob
            .active_campaign_mapping_refs
            .get("comm-gamma")
            .expect("seeded gamma ref")
            .clone();

        let future_rec = publish_and_activate_mapping(
            &mut ob,
            "proj-alpha",
            "comm-gamma",
            "map-gamma",
            vec![CampaignRouteRule {
                route_fingerprint: "fp-invite-gamma-future".to_owned(),
                observed_invite: "invite-gamma-future".to_owned(),
                campaign_id: "camp-gamma-future".to_owned(),
                category_tag: "member_referral".to_owned(),
            }],
            now + 3600,
            now,
        )
        .expect("future revision stores cleanly as inactive");

        assert_eq!(future_rec.revision, 2);
        assert!(!future_rec.active);
        assert_eq!(
            ob.active_campaign_mapping_refs.get("comm-gamma"),
            Some(&orig_ref)
        );
        assert!(
            ob.campaign_mappings[&OnboardingState::campaign_mapping_key("map-gamma", 1)].active
        );

        // Resolution MUST still match r1 and MUST NOT resolve inactive future r2
        assert_eq!(
            resolve_active_campaign(&ob, "proj-alpha", "comm-gamma", "invite-gamma-synth-01"),
            Some((
                "camp-gamma-synth-01".to_owned(),
                1,
                "telegram_channel".to_owned()
            ))
        );
        assert!(
            resolve_active_campaign(&ob, "proj-alpha", "comm-gamma", "invite-gamma-future")
                .is_none()
        );
    }

    #[test]
    fn v2_activation_preserves_historical_revision_and_prior_touches_immutably() {
        let mut ob = seeded_onboarding();
        let now = DEV27_SEED_TS_SECS + 500;

        // Record a historical touch bound to revision 1 before v2 activates
        let historical_touch = AttributionTouchHistoryRecord {
            evidence_id: "ev-touch-000001".to_owned(),
            tenant_id: "proj-alpha".to_owned(),
            community_id: "comm-gamma".to_owned(),
            subject_id: "subj-dev25-applicant".to_owned(),
            submission_id: Some("sub-hist-1".to_owned()),
            entry_generation: 1,
            dedup_key: "synthetic:ctrl:ev-touch-000001".to_owned(),
            observed_invite: Some("invite-gamma-synth-01".to_owned()),
            campaign_id: Some("camp-gamma-synth-01".to_owned()),
            campaign_revision: Some(1),
            observed_category_tag: Some("telegram_channel".to_owned()),
            observed_synthetic: true,
            provenance: "SERVER_MATCHED".to_owned(),
            observed_at_secs: Some(DEV27_SEED_TS_SECS + 10),
            accepted_at_secs: DEV27_SEED_TS_SECS + 15,
            self_report: None,
            is_reused_form: false,
        };
        ob.touch_history.push(historical_touch.clone());

        let r1_before =
            ob.campaign_mappings[&OnboardingState::campaign_mapping_key("map-gamma", 1)].clone();

        // Activate v2 remapping the same invite to a different campaign
        let r2 = publish_and_activate_mapping(
            &mut ob,
            "proj-alpha",
            "comm-gamma",
            "map-gamma",
            vec![CampaignRouteRule {
                route_fingerprint: "fp-invite-gamma-v2".to_owned(),
                observed_invite: "invite-gamma-synth-01".to_owned(),
                campaign_id: "camp-gamma-v2".to_owned(),
                category_tag: "member_referral".to_owned(),
            }],
            now,
            now,
        )
        .expect("v2 activation must succeed");

        assert_eq!(r2.revision, 2);
        assert!(r2.active);
        assert_eq!(r2.bundle_sha256.len(), 64);

        // Historical revision r1 routes & digest remain 100% immutable (only active -> false)
        let r1_after =
            &ob.campaign_mappings[&OnboardingState::campaign_mapping_key("map-gamma", 1)];
        assert!(!r1_after.active);
        assert_eq!(r1_after.routes, r1_before.routes);
        assert_eq!(r1_after.bundle_sha256, r1_before.bundle_sha256);

        // Historical touch MUST NOT be retroactively rewritten
        assert_eq!(ob.touch_history[0], historical_touch);

        // New resolution uses active v2 (both by observed_invite and by route_fingerprint)
        assert_eq!(
            resolve_active_campaign(&ob, "proj-alpha", "comm-gamma", "invite-gamma-synth-01"),
            Some(("camp-gamma-v2".to_owned(), 2, "member_referral".to_owned()))
        );
        assert_eq!(
            resolve_active_campaign(&ob, "proj-alpha", "comm-gamma", "fp-invite-gamma-v2"),
            Some(("camp-gamma-v2".to_owned(), 2, "member_referral".to_owned()))
        );
        // Cross-tenant isolation: wrong tenant resolves to None
        assert!(
            resolve_active_campaign(&ob, "proj-beta", "comm-gamma", "invite-gamma-synth-01")
                .is_none()
        );
    }

    #[test]
    fn duplicate_route_fingerprint_and_url_or_bot_token_leaks_are_rejected() {
        let mut ob = seeded_onboarding();
        let now = DEV27_SEED_TS_SECS + 200;

        // Duplicate route_fingerprint -> 400 INVALID_REQUEST
        let dup_err = publish_and_activate_mapping(
            &mut ob,
            "proj-alpha",
            "comm-gamma",
            "map-gamma",
            vec![
                CampaignRouteRule {
                    route_fingerprint: "fp-dup".to_owned(),
                    observed_invite: "inv-a".to_owned(),
                    campaign_id: "camp-a".to_owned(),
                    category_tag: "telegram_channel".to_owned(),
                },
                CampaignRouteRule {
                    route_fingerprint: "fp-dup".to_owned(),
                    observed_invite: "inv-b".to_owned(),
                    campaign_id: "camp-b".to_owned(),
                    category_tag: "member_referral".to_owned(),
                },
            ],
            now,
            now,
        )
        .expect_err("duplicate route_fingerprint must fail");
        assert_eq!(dup_err.status, 400);
        assert_eq!(dup_err.detail_code, "DUPLICATE_ROUTE_FINGERPRINT");

        // Raw URL leak -> 400 INVALID_REQUEST
        let url_err = publish_and_activate_mapping(
            &mut ob,
            "proj-alpha",
            "comm-gamma",
            "map-gamma",
            vec![CampaignRouteRule {
                route_fingerprint: "fp-url".to_owned(),
                observed_invite: "https://t.me/+secretInvite".to_owned(),
                campaign_id: "camp-url".to_owned(),
                category_tag: "telegram_channel".to_owned(),
            }],
            now,
            now,
        )
        .expect_err("raw URL in observed_invite must fail");
        assert_eq!(url_err.status, 400);
        assert_eq!(url_err.detail_code, "RAW_URL_OR_TOKEN_FORBIDDEN");

        // Bot token pattern leak -> 400 INVALID_REQUEST
        let tok_err = publish_and_activate_mapping(
            &mut ob,
            "proj-alpha",
            "comm-gamma",
            "map-gamma",
            vec![CampaignRouteRule {
                route_fingerprint: "123456:ABCDEFGHIJKLMNOPQRSTUVWXYZ".to_owned(),
                observed_invite: "inv-tok".to_owned(),
                campaign_id: "camp-tok".to_owned(),
                category_tag: "telegram_channel".to_owned(),
            }],
            now,
            now,
        )
        .expect_err("bot token pattern must fail");
        assert_eq!(tok_err.status, 400);
        assert_eq!(tok_err.detail_code, "RAW_URL_OR_TOKEN_FORBIDDEN");
    }

    #[test]
    fn evidence_quality_classifies_observed_self_reported_conflict_and_unknown() {
        // Matching comparable observed + Known self-report -> OBSERVED
        assert_eq!(
            classify_evidence_quality(
                Some("invite-1"),
                Some("camp-1"),
                Some("telegram_channel"),
                Some(ChoiceKind::Known),
                Some("telegram_channel"),
            ),
            "OBSERVED"
        );

        // Mismatching comparable observed + Known self-report -> CONFLICT
        assert_eq!(
            classify_evidence_quality(
                Some("invite-1"),
                Some("camp-1"),
                Some("telegram_channel"),
                Some(ChoiceKind::Known),
                Some("member_referral"),
            ),
            "CONFLICT"
        );

        // Observed + non-comparable ChoiceKind::Other / Unknown -> OBSERVED (NEVER CONFLICT)
        assert_eq!(
            classify_evidence_quality(
                Some("invite-1"),
                Some("camp-1"),
                Some("telegram_channel"),
                Some(ChoiceKind::Other),
                None,
            ),
            "OBSERVED"
        );
        assert_eq!(
            classify_evidence_quality(
                Some("invite-1"),
                Some("camp-1"),
                Some("telegram_channel"),
                Some(ChoiceKind::Unknown),
                None,
            ),
            "OBSERVED"
        );

        // No observed + Known / Other self-report -> SELF_REPORTED
        assert_eq!(
            classify_evidence_quality(
                None,
                None,
                None,
                Some(ChoiceKind::Known),
                Some("telegram_channel"),
            ),
            "SELF_REPORTED"
        );
        assert_eq!(
            classify_evidence_quality(None, None, None, Some(ChoiceKind::Other), None),
            "SELF_REPORTED"
        );

        // No observed + Unknown or None -> UNKNOWN
        assert_eq!(
            classify_evidence_quality(None, None, None, Some(ChoiceKind::Unknown), None),
            "UNKNOWN"
        );
        assert_eq!(classify_evidence_quality(None, None, None, None, None), "UNKNOWN");
    }

    #[test]
    fn testing_endpoint_handles_inactive_flag_and_active_publish() {
        let mut ob = seeded_onboarding();
        let now = DEV27_SEED_TS_SECS + 300;

        let inactive_res = handle_testing_campaign_mapping_publish(
            &mut ob,
            &json!({
                "kind": "CAMPAIGN_MAPPING_PUBLISH",
                "tenant_id": "proj-alpha",
                "community_id": "comm-gamma",
                "mapping_id": "map-gamma",
                "activate": false,
                "routes": [{
                    "route_fingerprint": "fp-staged-only",
                    "observed_invite": "invite-staged-only",
                    "campaign_id": "camp-staged-only",
                    "category_tag": "telegram_channel"
                }]
            }),
            now,
        )
        .expect("inactive staged mapping succeeds");
        assert_eq!(inactive_res["revision"], 2);
        assert_eq!(inactive_res["active"], false);
        assert!(
            resolve_active_campaign(&ob, "proj-alpha", "comm-gamma", "invite-staged-only")
                .is_none()
        );

        let active_res = handle_testing_campaign_mapping_publish(
            &mut ob,
            &json!({
                "kind": "CAMPAIGN_MAPPING_PUBLISH",
                "tenant_id": "proj-alpha",
                "community_id": "comm-gamma",
                "mapping_id": "map-gamma",
                "routes": [{
                    "route_fingerprint": "fp-active-r3",
                    "observed_invite": "invite-active-r3",
                    "campaign_id": "camp-active-r3",
                    "category_tag": "member_referral"
                }]
            }),
            now,
        )
        .expect("active publish succeeds");
        assert_eq!(active_res["revision"], 3);
        assert_eq!(active_res["active"], true);
        assert_eq!(
            resolve_active_campaign(&ob, "proj-alpha", "comm-gamma", "invite-active-r3"),
            Some(("camp-active-r3".to_owned(), 3, "member_referral".to_owned()))
        );
    }
}
