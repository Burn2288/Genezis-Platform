//! DEV-35 Wave 2 (S4 ownership): `CR-18.detectors.projection.v1` unified read-only
//! Detectors & Newcomer/Raid Protection workspace projection.
//!
//! Security & architectural invariants:
//! - Strictly read-only (`detectors.read`): never mutates persisted state.
//! - Rejects `BOOTSTRAP_RESTRICTED` sessions (`403 FORBIDDEN`), revoked memberships (`403`),
//!   unauthorized members (`403`), and foreign tenants / foreign resources (`404 NOT_FOUND`).
//! - Privacy invariant: `flood_windows` strictly expose `message_text_hash` (SHA-256 digest)
//!   and NEVER store or emit raw message text.
//! - Localized `anti_profanity_ru` and `anti_profanity_en` policies expose raw tokens verbatim
//!   without translating when UI locale switches.
//! - Uses caller-supplied UTC `ctx.now_secs` / `input.now_ms` only; zero ambient clock calls,
//!   zero let-chains, zero reserved Rust 2024 `gen` identifiers.

use super::{
    DetectorsContext, DetectorsOutcome, DetectorsSecurityReferencesInput, DetectorsWireScope,
    authz, format_utc_rfc3339, format_utc_rfc3339_ms, wrap_ok,
    model::{
        AntiFloodPolicyRecord, AntiProfanityPolicyRecord, AntiSpamPolicyRecord,
        DetectorAuditEntry, DetectorCapability, DetectorReviewItemRecord, DetectorsError,
        DetectorsState, FloodWindowRecord, NON_CLAIM_NOTICE_EN, NewcomerEpisodeRecord,
        PolicyLocale, ProtectionCoverage, ProtectionModeRecord, ProtectionModeState,
        ProtectionPolicyRecord, SuppressionStateRecord, is_valid_opaque_id,
    },
};
use crate::{
    authority::model::AuthorityState,
    core_ops::{
        entry::model::{
            EntryControlState, RESOURCE_ALPHA_PRIMARY, RESOURCE_BETA_PRIMARY, ResourceEntryMeta,
        },
        management_ops::ManagementOpsState,
    },
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct DetectorsProjectionInput {
    #[serde(default)]
    resource_id: Option<String>,
    #[serde(default)]
    subject_id: Option<String>,
    #[serde(default)]
    now_ms: Option<i64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DetectorsProjectionRequest {
    request_id: String,
    scope: DetectorsWireScope,
    #[serde(default)]
    input: DetectorsProjectionInput,
    #[serde(default)]
    security_references: Option<DetectorsSecurityReferencesInput>,
}

fn anti_spam_to_wire(pol: &AntiSpamPolicyRecord) -> Value {
    json!({
        "policy_id": pol.policy_id,
        "version": pol.version,
        "tenant_id": pol.tenant_id,
        "community_id": pol.community_id,
        "resource_id": pol.resource_id,
        "denied_links": pol.denied_links,
        "text_exceptions": pol.text_exceptions,
        "subject_allowlist": pol.subject_allowlist,
        "action_intent": pol.action_intent,
        "updated_at": format_utc_rfc3339(pol.updated_at_secs),
    })
}

fn anti_profanity_to_wire(pol: &AntiProfanityPolicyRecord) -> Value {
    json!({
        "policy_id": pol.policy_id,
        "version": pol.version,
        "tenant_id": pol.tenant_id,
        "community_id": pol.community_id,
        "resource_id": pol.resource_id,
        "policy_locale": pol.policy_locale.as_str(),
        "prohibited_tokens": pol.prohibited_tokens,
        "quoted_context_exempt": pol.quoted_context_exempt,
        "action_intent": pol.action_intent,
        "updated_at": format_utc_rfc3339(pol.updated_at_secs),
    })
}

fn anti_flood_to_wire(pol: &AntiFloodPolicyRecord) -> Value {
    json!({
        "policy_id": pol.policy_id,
        "version": pol.version,
        "tenant_id": pol.tenant_id,
        "community_id": pol.community_id,
        "resource_id": pol.resource_id,
        "window_ms": pol.window_ms,
        "threshold": pol.threshold,
        "max_items": pol.max_items,
        "notice_cooldown_seconds": pol.notice_cooldown_seconds,
        "updated_at": format_utc_rfc3339(pol.updated_at_secs),
    })
}

fn protection_policy_to_wire(pol: &ProtectionPolicyRecord) -> Value {
    json!({
        "policy_id": pol.policy_id,
        "version": pol.version,
        "tenant_id": pol.tenant_id,
        "community_id": pol.community_id,
        "resource_id": pol.resource_id,
        "default_duration_seconds": pol.default_duration_seconds,
        "min_duration_seconds": pol.min_duration_seconds,
        "max_duration_seconds": pol.max_duration_seconds,
        "max_facts_per_minute": pol.max_facts_per_minute,
        "max_facts_total": pol.max_facts_total,
        "updated_at": format_utc_rfc3339(pol.updated_at_secs),
    })
}

fn protection_mode_to_wire(mode: &ProtectionModeRecord, effective_expired: bool) -> Value {
    let effective_state = if effective_expired && mode.state == ProtectionModeState::Active {
        ProtectionModeState::Expired
    } else {
        mode.state
    };
    json!({
        "mode_id": mode.mode_id,
        "version": mode.version,
        "generation": mode.generation,
        "tenant_id": mode.tenant_id,
        "community_id": mode.community_id,
        "resource_id": mode.resource_id,
        "state": effective_state.as_str(),
        "reason_code": mode.reason_code.as_str(),
        "coverage": mode.coverage.as_str(),
        "activated_at_ms": mode.activated_at_ms,
        "activated_at": format_utc_rfc3339_ms(mode.activated_at_ms),
        "expires_at_ms": mode.expires_at_ms,
        "expires_at": format_utc_rfc3339_ms(mode.expires_at_ms),
        "stopped_at_ms": mode.stopped_at_ms,
        "stopped_at": mode.stopped_at_ms.map(format_utc_rfc3339_ms),
        "facts_emitted_total": mode.facts_emitted_total,
        "facts_emitted_in_minute": mode.facts_emitted_in_minute,
        "activated_by": mode.activated_by,
        "stopped_by": mode.stopped_by,
        "effective_expired": effective_expired,
    })
}

fn inactive_protection_mode_wire(tenant_id: &str, community_id: &str, resource_id: &str) -> Value {
    json!({
        "mode_id": Value::Null,
        "version": 0,
        "generation": 0,
        "tenant_id": tenant_id,
        "community_id": community_id,
        "resource_id": resource_id,
        "state": ProtectionModeState::Inactive.as_str(),
        "reason_code": Value::Null,
        "coverage": ProtectionCoverage::ObservedOnly.as_str(),
        "activated_at_ms": Value::Null,
        "activated_at": Value::Null,
        "expires_at_ms": Value::Null,
        "expires_at": Value::Null,
        "stopped_at_ms": Value::Null,
        "stopped_at": Value::Null,
        "facts_emitted_total": 0,
        "facts_emitted_in_minute": 0,
        "activated_by": Value::Null,
        "stopped_by": Value::Null,
        "effective_expired": false,
    })
}

/// Computes read-only effective expiration for an `ACTIVE` protection mode against either
/// an explicit caller `now_ms` or post-activation `newcomer_episodes` recorded on the same
/// `(tenant_id, resource_id)` without mutating state. Independent `flood_windows` clocks
/// are never consulted.
fn is_mode_effectively_expired(
    detectors: &DetectorsState,
    mode: &ProtectionModeRecord,
    explicit_now_ms: Option<i64>,
) -> bool {
    if mode.state != ProtectionModeState::Active {
        return mode.state == ProtectionModeState::Expired;
    }
    if let Some(caller_ms) = explicit_now_ms {
        return caller_ms >= mode.expires_at_ms;
    }
    let latest_newcomer_ms = detectors
        .newcomer_episodes
        .values()
        .filter(|e| {
            e.tenant_id == mode.tenant_id
                && e.resource_id == mode.resource_id
                && e.updated_at_ms >= mode.activated_at_ms
        })
        .map(|e| e.updated_at_ms)
        .max();
    if let Some(ts_ms) = latest_newcomer_ms {
        return ts_ms >= mode.expires_at_ms;
    }
    false
}

fn flood_window_to_wire(win: &FloodWindowRecord) -> Value {
    // Privacy invariant: strictly emit SHA-256 `message_text_hash` only, NEVER raw message text.
    let items: Vec<Value> = win
        .items
        .iter()
        .map(|it| {
            json!({
                "provider_message_key": it.provider_message_key,
                "message_text_hash": it.message_text_hash,
                "first_received_at_ms": it.first_received_at_ms,
                "first_received_at": format_utc_rfc3339_ms(it.first_received_at_ms),
            })
        })
        .collect();
    json!({
        "window_key": win.window_key,
        "tenant_id": win.tenant_id,
        "community_id": win.community_id,
        "resource_id": win.resource_id,
        "subject_id": win.subject_id,
        "binding_epoch": win.binding_epoch,
        "watermark_at_ms": win.watermark_at_ms,
        "watermark_at": format_utc_rfc3339_ms(win.watermark_at_ms),
        "threshold_active": win.threshold_active,
        "episode_version": win.episode_version,
        "count": win.items.len(),
        "items": items,
    })
}

fn suppression_to_wire(rec: &SuppressionStateRecord) -> Value {
    json!({
        "suppression_key": rec.suppression_key,
        "tenant_id": rec.tenant_id,
        "community_id": rec.community_id,
        "subject_id": rec.subject_id,
        "notice_kind": rec.notice_kind,
        "last_accepted_at_ms": rec.last_accepted_at_ms,
        "last_accepted_at": rec.last_accepted_at_ms.map(format_utc_rfc3339_ms),
        "next_eligible_at_ms": rec.next_eligible_at_ms,
        "next_eligible_at": format_utc_rfc3339_ms(rec.next_eligible_at_ms),
        "suppressed_count": rec.suppressed_count,
    })
}

fn newcomer_episode_to_wire(ep: &NewcomerEpisodeRecord) -> Value {
    json!({
        "episode_key": ep.episode_key,
        "tenant_id": ep.tenant_id,
        "community_id": ep.community_id,
        "resource_id": ep.resource_id,
        "subject_id": ep.subject_id,
        "history_known": ep.history_known,
        "first_provider_join_event_key": ep.first_provider_join_event_key,
        "observed_join_at_ms": ep.observed_join_at_ms,
        "observed_join_at": ep.observed_join_at_ms.map(format_utc_rfc3339_ms),
        "newcomer_until_ms": ep.newcomer_until_ms,
        "newcomer_until": ep.newcomer_until_ms.map(format_utc_rfc3339_ms),
        "seen_join_events_count": ep.seen_join_event_keys.len(),
        "last_review_mode_id": ep.last_review_mode_id,
        "last_review_item_id": ep.last_review_item_id,
        "updated_at_ms": ep.updated_at_ms,
        "updated_at": format_utc_rfc3339_ms(ep.updated_at_ms),
    })
}

fn review_item_to_wire(item: &DetectorReviewItemRecord) -> Value {
    json!({
        "review_item_id": item.review_item_id,
        "version": item.version,
        "tenant_id": item.tenant_id,
        "community_id": item.community_id,
        "resource_id": item.resource_id,
        "subject_id": item.subject_id,
        "source_kind": item.source_kind,
        "policy_id": item.policy_id,
        "policy_locale": item.policy_locale.map(|l| l.as_str()),
        "matched_token_or_domain": item.matched_token_or_domain,
        "action_intent": item.action_intent,
        "decision": item.decision.as_str(),
        "decision_reason": item.decision_reason,
        "decided_by": item.decided_by,
        "created_at_ms": item.created_at_ms,
        "created_at": format_utc_rfc3339_ms(item.created_at_ms),
        "updated_at_ms": item.updated_at_ms,
        "updated_at": format_utc_rfc3339_ms(item.updated_at_ms),
    })
}

fn audit_to_wire(item: &DetectorAuditEntry) -> Value {
    json!({
        "id": item.id,
        "at_secs": item.at_secs,
        "at": format_utc_rfc3339(item.at_secs),
        "tenant_id": item.tenant_id,
        "resource_id": item.resource_id,
        "actor_id": item.actor_id,
        "command_id": item.command_id,
        "target_id": item.target_id,
        "outcome_state": item.outcome_state,
        "summary": item.summary,
    })
}

/// Handles `CR-18.detectors.projection.v1` (`detectors.read`, strictly read-only session).
pub fn handle_detectors_projection(
    authority: &AuthorityState,
    mgmt: &ManagementOpsState,
    entry: &EntryControlState,
    detectors: &DetectorsState,
    ctx: &DetectorsContext<'_>,
    req_val: &Value,
) -> Result<DetectorsOutcome, DetectorsError> {
    let req: DetectorsProjectionRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| DetectorsError::invalid_request("INVALID_DETECTORS_PROJECTION_REQUEST"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(DetectorsError::invalid_request_field(
            "INVALID_REQUEST_ID",
            "request_id",
            "FORMAT",
        ));
    }
    if let Some(ref rid) = req.input.resource_id {
        if !is_valid_opaque_id(rid) {
            return Err(DetectorsError::invalid_request_field(
                "INVALID_RESOURCE_ID",
                "input.resource_id",
                "FORMAT",
            ));
        }
    }
    if let Some(ref sid) = req.input.subject_id {
        if !is_valid_opaque_id(sid) {
            return Err(DetectorsError::invalid_request_field(
                "INVALID_SUBJECT_ID",
                "input.subject_id",
                "FORMAT",
            ));
        }
    }
    let _sec_refs = &req.security_references;
    let (tenant_id, scope_res_id) = req.scope.require_tenant_scope()?;

    authz::require_session_detector_capability(
        authority,
        detectors,
        ctx,
        &tenant_id,
        DetectorCapability::DetectorsRead,
    )?;

    // Collect tenant-scoped resource metadata from `entry.resource_meta` plus seeded detector policies.
    let mut tenant_meta: Vec<&ResourceEntryMeta> = entry
        .resource_meta
        .values()
        .filter(|m| m.tenant_id == tenant_id)
        .collect();
    tenant_meta.sort_by(|a, b| a.resource_id.cmp(&b.resource_id));

    let mut known_tenant_resource_ids: BTreeSet<String> = BTreeSet::new();
    for meta in &tenant_meta {
        known_tenant_resource_ids.insert(meta.resource_id.clone());
    }
    for pol in detectors
        .anti_spam_policies
        .values()
        .filter(|p| p.tenant_id == tenant_id)
    {
        known_tenant_resource_ids.insert(pol.resource_id.clone());
    }

    let resources_json: Vec<Value> = known_tenant_resource_ids
        .iter()
        .map(|rid| {
            let meta = entry.resource_meta.get(rid);
            let display_name = mgmt
                .resources
                .get(rid)
                .filter(|r| !r.name.is_empty() && r.name.is_ascii())
                .map(|r| r.name.as_str())
                .unwrap_or(rid.as_str());
            let resource_type = meta
                .map(|m| m.resource_kind.as_str())
                .unwrap_or("SUPERGROUP");
            json!({
                "resource_id": rid,
                "name": display_name,
                "resource_type": resource_type,
            })
        })
        .collect();

    // Resolve requested resource_id; reject unknown or foreign resources with 404.
    let requested_res = req
        .input
        .resource_id
        .as_deref()
        .or(scope_res_id.as_deref());
    let resource_id = match requested_res {
        Some(rid) => {
            if !known_tenant_resource_ids.contains(rid) {
                return Err(DetectorsError::not_found("RESOURCE_NOT_FOUND"));
            }
            rid.to_owned()
        }
        None => {
            if known_tenant_resource_ids.contains(RESOURCE_ALPHA_PRIMARY) {
                RESOURCE_ALPHA_PRIMARY.to_owned()
            } else if known_tenant_resource_ids.contains(RESOURCE_BETA_PRIMARY) {
                RESOURCE_BETA_PRIMARY.to_owned()
            } else if let Some(first) = known_tenant_resource_ids.iter().next() {
                first.clone()
            } else if tenant_id == "proj-beta" {
                RESOURCE_BETA_PRIMARY.to_owned()
            } else {
                RESOURCE_ALPHA_PRIMARY.to_owned()
            }
        }
    };

    let community_id = entry
        .policies
        .get(&resource_id)
        .filter(|p| p.tenant_id == tenant_id)
        .map(|p| p.community_id.clone())
        .or_else(|| {
            detectors
                .anti_spam_policies
                .get(&resource_id)
                .filter(|p| p.tenant_id == tenant_id)
                .map(|p| p.community_id.clone())
        })
        .or_else(|| {
            entry
                .resource_meta
                .get(&resource_id)
                .filter(|m| m.tenant_id == tenant_id)
                .and_then(|m| m.community_id.clone())
        })
        .unwrap_or_else(|| {
            if tenant_id == "proj-beta" {
                "comm-beta".to_owned()
            } else {
                "comm-alpha".to_owned()
            }
        });

    // All 5 scoped policies (preserving raw RU/EN profanity tokens verbatim).
    let anti_spam_json = detectors
        .anti_spam_policies
        .get(&resource_id)
        .filter(|p| p.tenant_id == tenant_id)
        .map(anti_spam_to_wire)
        .unwrap_or(Value::Null);
    let anti_profanity_ru_json = detectors
        .anti_profanity_policies
        .get(&DetectorsState::profanity_key(&resource_id, PolicyLocale::Ru))
        .filter(|p| p.tenant_id == tenant_id)
        .map(anti_profanity_to_wire)
        .unwrap_or(Value::Null);
    let anti_profanity_en_json = detectors
        .anti_profanity_policies
        .get(&DetectorsState::profanity_key(&resource_id, PolicyLocale::En))
        .filter(|p| p.tenant_id == tenant_id)
        .map(anti_profanity_to_wire)
        .unwrap_or(Value::Null);
    let anti_flood_json = detectors
        .flood_policy
        .get(&resource_id)
        .filter(|p| p.tenant_id == tenant_id)
        .map(anti_flood_to_wire)
        .unwrap_or(Value::Null);
    let protection_policy_json = detectors
        .protection_policy
        .get(&resource_id)
        .filter(|p| p.tenant_id == tenant_id)
        .map(protection_policy_to_wire)
        .unwrap_or(Value::Null);

    let policies_json = json!({
        "anti_spam": anti_spam_json,
        "anti_profanity_ru": anti_profanity_ru_json,
        "anti_profanity_en": anti_profanity_en_json,
        "anti_flood": anti_flood_json,
        "protection": protection_policy_json,
    });

    // Current protection mode with read-only effective expiration check.
    let protection_mode_json = match detectors
        .protection_modes
        .get(&resource_id)
        .filter(|m| m.tenant_id == tenant_id)
    {
        Some(mode) => {
            let eff_exp = is_mode_effectively_expired(detectors, mode, req.input.now_ms);
            protection_mode_to_wire(mode, eff_exp)
        }
        None => inactive_protection_mode_wire(&tenant_id, &community_id, &resource_id),
    };

    let protection_history_json: Vec<Value> = detectors
        .protection_history
        .iter()
        .filter(|m| m.tenant_id == tenant_id && m.resource_id == resource_id)
        .map(|m| {
            let is_exp = m.state == ProtectionModeState::Expired;
            protection_mode_to_wire(m, is_exp)
        })
        .collect();

    let subject_filter = req.input.subject_id.as_deref();

    // Flood windows (privacy invariant: strictly message_text_hash only, zero raw text).
    let mut matching_windows: Vec<&FloodWindowRecord> = detectors
        .flood_windows
        .values()
        .filter(|w| w.tenant_id == tenant_id && w.resource_id == resource_id)
        .filter(|w| match subject_filter {
            Some(sid) => w.subject_id == sid,
            None => true,
        })
        .collect();
    matching_windows.sort_by(|a, b| a.window_key.cmp(&b.window_key));
    let flood_windows_json: Vec<Value> = matching_windows
        .into_iter()
        .map(flood_window_to_wire)
        .collect();

    // Suppression states (FLOOD and PROTECTION kept strictly separate by notice_kind).
    let mut matching_suppressions: Vec<&SuppressionStateRecord> = detectors
        .suppression_states
        .values()
        .filter(|s| s.tenant_id == tenant_id && s.community_id == community_id)
        .filter(|s| match subject_filter {
            Some(sid) => s.subject_id == sid,
            None => true,
        })
        .collect();
    matching_suppressions.sort_by(|a, b| {
        a.notice_kind
            .cmp(&b.notice_kind)
            .then_with(|| a.subject_id.cmp(&b.subject_id))
            .then_with(|| a.suppression_key.cmp(&b.suppression_key))
    });
    let suppression_states_json: Vec<Value> = matching_suppressions
        .into_iter()
        .map(suppression_to_wire)
        .collect();

    // Newcomer episodes scoped to `(tenant_id, resource_id)`.
    let mut matching_episodes: Vec<&NewcomerEpisodeRecord> = detectors
        .newcomer_episodes
        .values()
        .filter(|e| e.tenant_id == tenant_id && e.resource_id == resource_id)
        .filter(|e| match subject_filter {
            Some(sid) => e.subject_id == sid,
            None => true,
        })
        .collect();
    matching_episodes.sort_by(|a, b| a.episode_key.cmp(&b.episode_key));
    let newcomer_episodes_json: Vec<Value> = matching_episodes
        .into_iter()
        .map(newcomer_episode_to_wire)
        .collect();

    // Detector review items scoped to `(tenant_id, resource_id)`.
    let mut matching_reviews: Vec<&DetectorReviewItemRecord> = detectors
        .review_items
        .values()
        .filter(|r| r.tenant_id == tenant_id && r.resource_id == resource_id)
        .filter(|r| match subject_filter {
            Some(sid) => r.subject_id == sid,
            None => true,
        })
        .collect();
    matching_reviews.sort_by(|a, b| {
        a.created_at_ms
            .cmp(&b.created_at_ms)
            .then_with(|| a.review_item_id.cmp(&b.review_item_id))
    });
    let review_items_json: Vec<Value> = matching_reviews
        .into_iter()
        .map(review_item_to_wire)
        .collect();

    // Audit log scoped to `(tenant_id, resource_id)`, append order (newest last).
    let audit_log_json: Vec<Value> = detectors
        .audit_log
        .iter()
        .filter(|a| a.tenant_id == tenant_id && a.resource_id == resource_id)
        .map(audit_to_wire)
        .collect();

    let permitted_actions = authz::permitted_actions_for_subject(
        authority,
        detectors,
        &tenant_id,
        ctx.subject_id,
        ctx.now_secs,
    );

    let result = json!({
        "tenant_id": tenant_id,
        "community_id": community_id,
        "resource_id": resource_id,
        "state_version": detectors.version.max(1),
        "resources": resources_json,
        "policies": policies_json,
        "protection_mode": protection_mode_json,
        "protection_history": protection_history_json,
        "flood_windows": flood_windows_json,
        "suppression_states": suppression_states_json,
        "newcomer_episodes": newcomer_episodes_json,
        "review_items": review_items_json,
        "audit_log": audit_log_json,
        "permitted_actions": permitted_actions,
        "non_claim_notice": NON_CLAIM_NOTICE_EN,
    });

    Ok(DetectorsOutcome::read_only(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        authority::model::{Membership, Role, Status},
        core_ops::{
            detectors::{
                model::{
                    DEV35_SEED_TS_SECS, FloodWindowItem, POLICY_ALPHA_FLOOD_ID,
                    POLICY_ALPHA_PROFANITY_EN_ID, POLICY_ALPHA_PROFANITY_RU_ID,
                    POLICY_ALPHA_PROTECTION_ID, POLICY_ALPHA_SPAM_ID, ProtectionReasonCode,
                },
                sha256_message_text_hex,
            },
            entry::model::{DEV29_SEED_TS_SECS, seed_dev29_fixtures},
            onboarding::model::OnboardingState,
        },
    };

    fn seeded() -> (
        AuthorityState,
        ManagementOpsState,
        EntryControlState,
        DetectorsState,
    ) {
        let mut authority = AuthorityState::default();
        authority.memberships.insert(
            "mem-alpha-member".to_owned(),
            Membership {
                id: "mem-alpha-member".to_owned(),
                subject_id: "subj-dev25-member".to_owned(),
                project_id: "proj-alpha".to_owned(),
                role: Role::Member,
                epoch: 1,
                version: 1,
                status: Status::Active,
            },
        );
        let mut mgmt = ManagementOpsState::default();
        let mut onboarding = OnboardingState::default();
        let mut entry = EntryControlState::default();
        seed_dev29_fixtures(&mut entry, &mut mgmt, &mut onboarding, DEV29_SEED_TS_SECS);
        let mut detectors = DetectorsState::default();
        detectors.seed_synthetic_dev35(DEV35_SEED_TS_SECS);
        (authority, mgmt, entry, detectors)
    }

    fn make_ctx(subject_id: &'static str, now_secs: i64) -> DetectorsContext<'static> {
        DetectorsContext {
            subject_id,
            session_id: "sess-det-proj-1",
            session_purpose: "STANDARD",
            session_expires_at_secs: now_secs + 3600,
            audience_bot_id: "bot-dev25-alpha",
            locale: "en",
            correlation_id: "corr-det-proj",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }

    #[test]
    fn owner_and_mod_projection_returns_all_5_policies_non_claim_and_distinct_caps() {
        let (auth, mgmt, entry, detectors) = seeded();
        let now = DEV35_SEED_TS_SECS + 60;

        let owner_ctx = make_ctx("subj-dev25-owner", now);
        let out = handle_detectors_projection(
            &auth,
            &mgmt,
            &entry,
            &detectors,
            &owner_ctx,
            &json!({
                "request_id": "req-det-proj-owner",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {},
            }),
        )
        .expect("owner projection must succeed");
        assert!(!out.mutated);

        let res = &out.envelope["result"];
        assert_eq!(res["tenant_id"], "proj-alpha");
        assert_eq!(res["community_id"], "comm-alpha");
        assert_eq!(res["resource_id"], RESOURCE_ALPHA_PRIMARY);
        assert_eq!(res["state_version"], 1);
        assert_eq!(res["policies"]["anti_spam"]["policy_id"], POLICY_ALPHA_SPAM_ID);
        assert_eq!(
            res["policies"]["anti_profanity_ru"]["policy_id"],
            POLICY_ALPHA_PROFANITY_RU_ID
        );
        assert_eq!(
            res["policies"]["anti_profanity_en"]["policy_id"],
            POLICY_ALPHA_PROFANITY_EN_ID
        );
        assert_eq!(res["policies"]["anti_flood"]["policy_id"], POLICY_ALPHA_FLOOD_ID);
        assert_eq!(
            res["policies"]["protection"]["policy_id"],
            POLICY_ALPHA_PROTECTION_ID
        );
        assert_eq!(res["protection_mode"]["state"], "INACTIVE");
        assert_eq!(res["permitted_actions"].as_array().unwrap().len(), 5);
        assert_eq!(res["non_claim_notice"], NON_CLAIM_NOTICE_EN);
        assert!(
            !res["resources"]
                .as_array()
                .unwrap()
                .iter()
                .any(|r| r["resource_id"] == RESOURCE_BETA_PRIMARY)
        );

        // Moderator gets strictly 3 read/evaluate/review capabilities (no policy/protection manage)
        let mod_ctx = make_ctx("subj-dev25-mod", now);
        let mod_out = handle_detectors_projection(
            &auth,
            &mgmt,
            &entry,
            &detectors,
            &mod_ctx,
            &json!({
                "request_id": "req-det-proj-mod",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "resource_id": RESOURCE_ALPHA_PRIMARY },
            }),
        )
        .expect("mod projection must succeed");
        assert_eq!(
            mod_out.envelope["result"]["permitted_actions"],
            json!(["detectors.read", "detectors.evaluate", "detectors.review"])
        );
    }

    #[test]
    fn rbac_member_403_foreign_404_and_foreign_resource_404() {
        let (auth, mgmt, entry, detectors) = seeded();
        let now = DEV35_SEED_TS_SECS + 120;

        let member_ctx = make_ctx("subj-dev25-member", now);
        let mem_err = handle_detectors_projection(
            &auth,
            &mgmt,
            &entry,
            &detectors,
            &member_ctx,
            &json!({
                "request_id": "req-det-proj-mem",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {},
            }),
        )
        .expect_err("member lacks detectors.read");
        assert_eq!(mem_err.status, 403);

        let foreign_ctx = make_ctx("subj-dev25-foreign", now);
        let for_err = handle_detectors_projection(
            &auth,
            &mgmt,
            &entry,
            &detectors,
            &foreign_ctx,
            &json!({
                "request_id": "req-det-proj-for",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {},
            }),
        )
        .expect_err("foreign owner must be isolated with 404");
        assert_eq!(for_err.status, 404);

        let owner_ctx = make_ctx("subj-dev25-owner", now);
        let cross_res_err = handle_detectors_projection(
            &auth,
            &mgmt,
            &entry,
            &detectors,
            &owner_ctx,
            &json!({
                "request_id": "req-det-proj-cross",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "resource_id": RESOURCE_BETA_PRIMARY },
            }),
        )
        .expect_err("cross-tenant resource must fail with 404");
        assert_eq!(cross_res_err.status, 404);
        assert_eq!(cross_res_err.detail_code, "RESOURCE_NOT_FOUND");
    }

    #[test]
    fn privacy_invariant_zero_raw_text_in_flood_projection_and_effective_mode_expiry() {
        let (auth, mgmt, entry, mut detectors) = seeded();
        let base_ms = DEV35_SEED_TS_SECS * 1000;
        let secret_raw_text = "SUPER_SECRET_USER_MESSAGE_BODY_42";
        let hash = sha256_message_text_hex(secret_raw_text);

        let win_key =
            DetectorsState::flood_window_key("proj-alpha", RESOURCE_ALPHA_PRIMARY, "subj-flood-1");
        detectors.flood_windows.insert(
            win_key.clone(),
            FloodWindowRecord {
                window_key: win_key,
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                subject_id: "subj-flood-1".to_owned(),
                binding_epoch: 1,
                watermark_at_ms: base_ms + 5_000,
                threshold_active: false,
                episode_version: 0,
                items: vec![FloodWindowItem {
                    provider_message_key: "m1".to_owned(),
                    message_text_hash: hash.clone(),
                    first_received_at_ms: base_ms + 5_000,
                }],
            },
        );

        // Separate FLOOD and PROTECTION suppression states
        let s_flood_key =
            DetectorsState::suppression_key("proj-alpha", "comm-alpha", "subj-flood-1", "FLOOD");
        detectors.suppression_states.insert(
            s_flood_key.clone(),
            SuppressionStateRecord {
                suppression_key: s_flood_key,
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                subject_id: "subj-flood-1".to_owned(),
                notice_kind: "FLOOD".to_owned(),
                last_accepted_at_ms: Some(base_ms),
                next_eligible_at_ms: base_ms + 86_400_000,
                suppressed_count: 1,
            },
        );
        let s_prot_key = DetectorsState::suppression_key(
            "proj-alpha",
            "comm-alpha",
            "subj-flood-1",
            "PROTECTION",
        );
        detectors.suppression_states.insert(
            s_prot_key.clone(),
            SuppressionStateRecord {
                suppression_key: s_prot_key,
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                subject_id: "subj-flood-1".to_owned(),
                notice_kind: "PROTECTION".to_owned(),
                last_accepted_at_ms: Some(base_ms),
                next_eligible_at_ms: base_ms + 86_400_000,
                suppressed_count: 0,
            },
        );

        // Active protection mode: expires at base_ms + 900_000 (exclusive)
        detectors.protection_modes.insert(
            RESOURCE_ALPHA_PRIMARY.to_owned(),
            ProtectionModeRecord {
                mode_id: "pmode-1".to_owned(),
                version: 1,
                generation: 1,
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                state: ProtectionModeState::Active,
                reason_code: ProtectionReasonCode::ManualRaid,
                coverage: ProtectionCoverage::ObservedOnly,
                activated_at_ms: base_ms,
                expires_at_ms: base_ms + 900_000,
                stopped_at_ms: None,
                facts_emitted_total: 0,
                minute_bucket: 0,
                facts_emitted_in_minute: 0,
                activated_by: "subj-dev25-owner".to_owned(),
                stopped_by: None,
            },
        );

        let owner_ctx = make_ctx("subj-dev25-owner", DEV35_SEED_TS_SECS + 10);

        // Before expiry (now_ms = base_ms + 899_999) -> ACTIVE, zero raw text in JSON
        let active_out = handle_detectors_projection(
            &auth,
            &mgmt,
            &entry,
            &detectors,
            &owner_ctx,
            &json!({
                "request_id": "req-det-priv-1",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "now_ms": base_ms + 899_999 },
            }),
        )
        .expect("projection before expiry succeeds");
        let encoded = serde_json::to_string(&active_out.envelope).unwrap();
        assert!(!encoded.contains(secret_raw_text));
        assert!(encoded.contains(&hash));
        assert_eq!(active_out.envelope["result"]["protection_mode"]["state"], "ACTIVE");
        assert_eq!(
            active_out.envelope["result"]["suppression_states"]
                .as_array()
                .unwrap()
                .len(),
            2
        );

        // At exact expiry boundary (now_ms = base_ms + 900_000) -> read-only effective EXPIRED
        let exp_out = handle_detectors_projection(
            &auth,
            &mgmt,
            &entry,
            &detectors,
            &owner_ctx,
            &json!({
                "request_id": "req-det-priv-2",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "now_ms": base_ms + 900_000 },
            }),
        )
        .expect("projection at expiry boundary succeeds");
        assert!(!exp_out.mutated);
        assert_eq!(exp_out.envelope["result"]["protection_mode"]["state"], "EXPIRED");
        assert_eq!(
            exp_out.envelope["result"]["protection_mode"]["effective_expired"],
            true
        );
        // Stored state remains strictly unmutated
        assert_eq!(
            detectors.protection_modes[RESOURCE_ALPHA_PRIMARY].state,
            ProtectionModeState::Active
        );
    }

    #[test]
    fn future_flood_watermark_never_expires_active_protection_mode() {
        let (auth, mgmt, entry, mut detectors) = seeded();
        // C05 anti-flood synthetic clock (2026-12-16T00:00:00Z) ahead of C06 protection mode2
        let flood_future_ms: i64 = 1_797_379_200_000;
        // C06 mode2 activated at 2026-12-14T13:00:00Z, expires at 2026-12-14T13:10:00Z
        let mode2_start_ms: i64 = 1_797_253_200_000;
        let mode2_expires_ms: i64 = mode2_start_ms + 600_000;

        let win_key =
            DetectorsState::flood_window_key("proj-alpha", RESOURCE_ALPHA_PRIMARY, "subj-flood-c05");
        detectors.flood_windows.insert(
            win_key.clone(),
            FloodWindowRecord {
                window_key: win_key,
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                subject_id: "subj-flood-c05".to_owned(),
                binding_epoch: 1,
                watermark_at_ms: flood_future_ms,
                threshold_active: true,
                episode_version: 1,
                items: Vec::new(),
            },
        );

        // Pre-activation newcomer episode from earlier mode1 (2026-12-14T12:15:00Z < mode2_start_ms)
        let ep1_key =
            DetectorsState::newcomer_key("proj-alpha", RESOURCE_ALPHA_PRIMARY, "subj-old-newcomer");
        detectors.newcomer_episodes.insert(
            ep1_key.clone(),
            NewcomerEpisodeRecord {
                episode_key: ep1_key,
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                subject_id: "subj-old-newcomer".to_owned(),
                history_known: true,
                first_provider_join_event_key: Some("join-old-1".to_owned()),
                observed_join_at_ms: Some(mode2_start_ms - 3_600_000),
                newcomer_until_ms: Some(mode2_start_ms + 82_800_000),
                seen_join_event_keys: BTreeSet::new(),
                last_review_mode_id: Some("pmode-1".to_owned()),
                last_review_item_id: None,
                updated_at_ms: mode2_start_ms - 2_700_000,
            },
        );

        detectors.protection_modes.insert(
            RESOURCE_ALPHA_PRIMARY.to_owned(),
            ProtectionModeRecord {
                mode_id: "pmode-2".to_owned(),
                version: 1,
                generation: 2,
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                state: ProtectionModeState::Active,
                reason_code: ProtectionReasonCode::ManualRaid,
                coverage: ProtectionCoverage::ObservedOnly,
                activated_at_ms: mode2_start_ms,
                expires_at_ms: mode2_expires_ms,
                stopped_at_ms: None,
                facts_emitted_total: 0,
                minute_bucket: 0,
                facts_emitted_in_minute: 0,
                activated_by: "subj-dev25-owner".to_owned(),
                stopped_by: None,
            },
        );

        let owner_ctx = make_ctx("subj-dev25-owner", DEV35_SEED_TS_SECS + 10);

        // With input.now_ms omitted, future flood watermark MUST NOT expire active protection mode2
        let active_out = handle_detectors_projection(
            &auth,
            &mgmt,
            &entry,
            &detectors,
            &owner_ctx,
            &json!({
                "request_id": "req-det-c06-active",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {},
            }),
        )
        .expect("projection with future flood watermark must succeed");
        assert_eq!(
            active_out.envelope["result"]["protection_mode"]["state"],
            "ACTIVE"
        );
        assert_eq!(
            active_out.envelope["result"]["protection_mode"]["effective_expired"],
            false
        );

        // Explicit now_ms >= expires_at_ms still projects EXPIRED read-only
        let explicit_exp = handle_detectors_projection(
            &auth,
            &mgmt,
            &entry,
            &detectors,
            &owner_ctx,
            &json!({
                "request_id": "req-det-c06-explicit-exp",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "now_ms": mode2_expires_ms },
            }),
        )
        .expect("explicit now_ms expiry check succeeds");
        assert_eq!(
            explicit_exp.envelope["result"]["protection_mode"]["state"],
            "EXPIRED"
        );
        assert_eq!(
            explicit_exp.envelope["result"]["protection_mode"]["effective_expired"],
            true
        );

        // Post-activation newcomer episode updated at >= expires_at_ms also projects EXPIRED read-only
        let ep2_key =
            DetectorsState::newcomer_key("proj-alpha", RESOURCE_ALPHA_PRIMARY, "subj-post-newcomer");
        detectors.newcomer_episodes.insert(
            ep2_key.clone(),
            NewcomerEpisodeRecord {
                episode_key: ep2_key,
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                subject_id: "subj-post-newcomer".to_owned(),
                history_known: true,
                first_provider_join_event_key: Some("join-post-1".to_owned()),
                observed_join_at_ms: Some(mode2_expires_ms),
                newcomer_until_ms: Some(mode2_expires_ms + 86_400_000),
                seen_join_event_keys: BTreeSet::new(),
                last_review_mode_id: None,
                last_review_item_id: None,
                updated_at_ms: mode2_expires_ms,
            },
        );
        let post_ep_exp = handle_detectors_projection(
            &auth,
            &mgmt,
            &entry,
            &detectors,
            &owner_ctx,
            &json!({
                "request_id": "req-det-c06-post-ep-exp",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {},
            }),
        )
        .expect("post-activation newcomer episode expiry check succeeds");
        assert_eq!(
            post_ep_exp.envelope["result"]["protection_mode"]["state"],
            "EXPIRED"
        );
        assert_eq!(
            post_ep_exp.envelope["result"]["protection_mode"]["effective_expired"],
            true
        );
    }
}
