//! DEV-35 Wave 2 (S8 ownership): `FC-MOD-ANTI-FLOOD` (`AF-RECEIVE-SLIDING-2`) —
//! `CR-18.flood.observe.v1` sliding window `(T - 10_000, T]`, deduplication by
//! `(tenant_id, resource_id, binding_epoch, provider_message_key)`, edit ignore,
//! backward clock monotonicity guard (`409 CLOCK_UNSAFE`), `max_items=128` overflow
//! pause, episode-scoped single `REVIEW` emission, and rolling 86_400s UTC
//! `SuppressionState` (`FLOOD`).
//!
//! Security & privacy invariants:
//! - NEVER persists raw `message_text` in `MessageDedupRecord`, `FloodWindowRecord`,
//!   `DetectorReviewItemRecord`, `DetectorAuditEntry`, or idempotency payload hashes
//!   (uses SHA-256 hex digest `sha256_message_text_hex` strictly).
//! - Rejects `BOOTSTRAP_RESTRICTED` sessions (`403 FORBIDDEN`) and enforces role-free
//!   `DetectorCapability::DetectorsEvaluate` (`403` member, `404` foreign tenant).
//! - Uses caller-supplied `observed_at_ms` / `ctx.now_secs` only; zero ambient clocks.
//! - Rust 1.85.0 (edition 2024) clean (zero let-chains, zero reserved `gen` identifiers).

use super::{
    DetectorsContext, DetectorsOutcome, DetectorsSecurityReferencesInput, DetectorsWireScope,
    authz, check_idempotency, ensure_not_bootstrap, fresh_id, push_audit_entry,
    record_commit_receipt, sha256_message_text_hex, sha256_payload_hex, store_idempotency,
    wrap_ok,
    model::{
        DEFAULT_FLOOD_MAX_ITEMS, DEFAULT_FLOOD_THRESHOLD, DEFAULT_FLOOD_WINDOW_MS,
        DEFAULT_NOTICE_COOLDOWN_MS, DetectorCapability, DetectorReviewItemRecord, DetectorsError,
        DetectorsState, FloodWindowItem, FloodWindowRecord, MAX_DETECTOR_TEXT_LEN,
        MessageDedupRecord, ReviewItemDecision, SuppressionStateRecord, is_valid_opaque_id,
    },
};
use crate::{
    authority::model::AuthorityState,
    core_ops::entry::model::EntryControlState,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;

const CMD_FLOOD_OBSERVE: &str = "CR-18.flood.observe.v1";
const NOTICE_KIND_FLOOD: &str = "FLOOD";
pub(super) const FLOOD_BINDING_EPOCH: u64 = 1;

// ============================================================================
// Strict Wire Request Deserializers (`deny_unknown_fields`)
// ============================================================================

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FloodObserveInput {
    resource_id: String,
    subject_id: String,
    provider_message_key: String,
    message_text: String,
    #[serde(default)]
    is_edit: bool,
    observed_at_ms: i64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FloodObserveRequest {
    request_id: String,
    scope: DetectorsWireScope,
    input: FloodObserveInput,
    idempotency_key: String,
    expected_version: u64,
    #[serde(default)]
    security_references: Option<DetectorsSecurityReferencesInput>,
}

fn validate_security_references(
    sec_refs: Option<&DetectorsSecurityReferencesInput>,
) -> Result<(), DetectorsError> {
    let Some(refs) = sec_refs else {
        return Ok(());
    };
    if let Some(ref pid) = refs.proof_id {
        if !is_valid_opaque_id(pid) {
            return Err(DetectorsError::invalid_request_field(
                "PROOF_ID_INVALID",
                "security_references.proof_id",
                "FORMAT",
            ));
        }
    }
    if let Some(ref jit) = refs.jit_id {
        if !is_valid_opaque_id(jit) {
            return Err(DetectorsError::invalid_request_field(
                "JIT_ID_INVALID",
                "security_references.jit_id",
                "FORMAT",
            ));
        }
    }
    if let Some(ref ids) = refs.approval_ids {
        if ids.is_empty() || ids.len() > 2 {
            return Err(DetectorsError::invalid_request_field(
                "APPROVAL_IDS_INVALID",
                "security_references.approval_ids",
                "RANGE",
            ));
        }
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        for id in ids {
            if !is_valid_opaque_id(id) || !seen.insert(id.as_str()) {
                return Err(DetectorsError::invalid_request_field(
                    "APPROVAL_IDS_INVALID",
                    "security_references.approval_ids",
                    "FORMAT",
                ));
            }
        }
    }
    Ok(())
}

fn find_episode_review_id(
    detectors: &DetectorsState,
    tenant_id: &str,
    resource_id: &str,
    subject_id: &str,
    episode_version: u64,
) -> Option<String> {
    let marker = format!("episode:{episode_version}");
    detectors
        .review_items
        .values()
        .find(|rev| {
            rev.tenant_id == tenant_id
                && rev.resource_id == resource_id
                && rev.subject_id == subject_id
                && rev.source_kind == "ANTI_FLOOD"
                && rev.matched_token_or_domain.as_deref() == Some(marker.as_str())
        })
        .map(|rev| rev.review_item_id.clone())
}

// ============================================================================
// `CR-18.flood.observe.v1` Sliding Window & Rolling 24h Suppression Handler
// ============================================================================

/// Handles `CR-18.flood.observe.v1` (`detectors.evaluate`, idempotent, privacy-preserving).
pub fn handle_flood_observe(
    authority: &AuthorityState,
    entry: &EntryControlState,
    detectors: &mut DetectorsState,
    ctx: &DetectorsContext<'_>,
    req_val: &Value,
) -> Result<DetectorsOutcome, DetectorsError> {
    ensure_not_bootstrap(ctx)?;
    let req: FloodObserveRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| DetectorsError::invalid_request("INVALID_FLOOD_OBSERVE_REQUEST"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(DetectorsError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.idempotency_key) {
        return Err(DetectorsError::invalid_request_field(
            "IDEMPOTENCY_KEY_INVALID",
            "idempotency_key",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.input.resource_id) {
        return Err(DetectorsError::invalid_request_field(
            "RESOURCE_ID_INVALID",
            "input.resource_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.input.subject_id) {
        return Err(DetectorsError::invalid_request_field(
            "SUBJECT_ID_INVALID",
            "input.subject_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.input.provider_message_key) {
        return Err(DetectorsError::invalid_request_field(
            "PROVIDER_MESSAGE_KEY_INVALID",
            "input.provider_message_key",
            "FORMAT",
        ));
    }
    if req.input.message_text.chars().count() > MAX_DETECTOR_TEXT_LEN {
        return Err(DetectorsError::invalid_request_field(
            "MESSAGE_TEXT_TOO_LONG",
            "input.message_text",
            "RANGE",
        ));
    }
    if req.input.observed_at_ms < 0 {
        return Err(DetectorsError::invalid_request_field(
            "OBSERVED_AT_MS_INVALID",
            "input.observed_at_ms",
            "RANGE",
        ));
    }
    if req.expected_version < 1 {
        return Err(DetectorsError::invalid_request_field(
            "EXPECTED_VERSION_INVALID",
            "expected_version",
            "RANGE",
        ));
    }
    validate_security_references(req.security_references.as_ref())?;

    let (tenant_id, scope_resource_id) = req.scope.require_tenant_scope()?;
    if let Some(ref srid) = scope_resource_id {
        if srid != &req.input.resource_id {
            return Err(DetectorsError::not_found("RESOURCE_SCOPE_MISMATCH"));
        }
    }

    authz::require_session_detector_capability(
        authority,
        detectors,
        ctx,
        &tenant_id,
        DetectorCapability::DetectorsEvaluate,
    )?;

    // Immediately hash raw `message_text` into a SHA-256 hex digest; never store raw text.
    let message_text_hash = sha256_message_text_hex(&req.input.message_text);

    // Pre-mutation idempotency check (using hashed text only).
    let canonical_payload = json!({
        "tenant_id": tenant_id,
        "scope_resource_id": scope_resource_id,
        "resource_id": req.input.resource_id,
        "subject_id": req.input.subject_id,
        "provider_message_key": req.input.provider_message_key,
        "message_text_hash": message_text_hash,
        "is_edit": req.input.is_edit,
        "observed_at_ms": req.input.observed_at_ms,
        "expected_version": req.expected_version,
    });
    let payload_sha256 = sha256_payload_hex(CMD_FLOOD_OBSERVE, &canonical_payload);
    if let Some(cached) = check_idempotency(
        detectors,
        CMD_FLOOD_OBSERVE,
        ctx.subject_id,
        &req.idempotency_key,
        &payload_sha256,
    )? {
        return Ok(DetectorsOutcome::read_only(wrap_ok(
            &req.request_id,
            cached,
            ctx.correlation_id,
        )));
    }

    // Verify flood policy & resource belong strictly to `tenant_id`.
    if let Some(meta) = entry.resource_meta.get(&req.input.resource_id) {
        if meta.tenant_id != tenant_id {
            return Err(DetectorsError::not_found("RESOURCE_NOT_FOUND"));
        }
    }
    let Some(policy) = detectors.flood_policy.get(&req.input.resource_id).cloned() else {
        return Err(DetectorsError::not_found("FLOOD_POLICY_NOT_FOUND"));
    };
    if policy.tenant_id != tenant_id {
        return Err(DetectorsError::not_found("FLOOD_POLICY_NOT_FOUND"));
    }

    let window_ms = if policy.window_ms > 0 {
        policy.window_ms
    } else {
        DEFAULT_FLOOD_WINDOW_MS
    };
    let threshold = if policy.threshold > 0 {
        policy.threshold
    } else {
        DEFAULT_FLOOD_THRESHOLD
    };
    let max_items = if policy.max_items > 0 {
        policy.max_items
    } else {
        DEFAULT_FLOOD_MAX_ITEMS
    };
    let notice_cooldown_ms = if policy.notice_cooldown_seconds > 0 {
        policy.notice_cooldown_seconds.saturating_mul(1_000)
    } else {
        DEFAULT_NOTICE_COOLDOWN_MS
    };

    let observed_at_ms = req.input.observed_at_ms;
    let window_start_exclusive_ms = observed_at_ms.saturating_sub(window_ms);
    let window_key =
        DetectorsState::flood_window_key(&tenant_id, &req.input.resource_id, &req.input.subject_id);
    let dedup_key = DetectorsState::message_dedup_key(
        &tenant_id,
        &req.input.resource_id,
        FLOOD_BINDING_EPOCH,
        &req.input.provider_message_key,
    );
    let suppression_key = DetectorsState::suppression_key(
        &tenant_id,
        &policy.community_id,
        &req.input.subject_id,
        NOTICE_KIND_FLOOD,
    );

    // 1. Edits are ignored without incrementing count or mutating the sliding window.
    if req.input.is_edit {
        let (count, watermark_at_ms, episode_version) = detectors
            .flood_windows
            .get(&window_key)
            .map(|w| (w.items.len() as u64, w.watermark_at_ms, w.episode_version))
            .unwrap_or((0, observed_at_ms, 0));
        let next_eligible_at_ms = detectors
            .suppression_states
            .get(&suppression_key)
            .map(|s| s.next_eligible_at_ms);
        let fact_id = fresh_id(detectors, "fact-flood");
        let state_version = detectors.version.max(1);

        let result = json!({
            "fact_id": fact_id,
            "fact_kind": "EDIT_IGNORED",
            "count": count,
            "threshold": threshold,
            "window_ms": window_ms,
            "window_start_exclusive_ms": window_start_exclusive_ms,
            "watermark_at_ms": watermark_at_ms,
            "episode_version": episode_version,
            "dedup_hit": false,
            "notification_eligible": false,
            "next_eligible_at_ms": next_eligible_at_ms,
            "review_item_id": Value::Null,
            "review_created": false,
            "state_version": state_version,
        });

        store_idempotency(
            detectors,
            CMD_FLOOD_OBSERVE,
            ctx.subject_id,
            &req.idempotency_key,
            payload_sha256,
            result.clone(),
            ctx.now_secs,
        );
        return Ok(DetectorsOutcome::mutated(wrap_ok(
            &req.request_id,
            result,
            ctx.correlation_id,
        )));
    }

    // 2. Deduplication by (tenant_id, resource_id, binding_epoch, provider_message_key).
    if let Some(existing_dedup) = detectors.message_dedup.get(&dedup_key).cloned() {
        let watermark_at_ms = detectors
            .flood_windows
            .get(&window_key)
            .map(|w| w.watermark_at_ms)
            .unwrap_or(existing_dedup.first_received_at_ms);
        let state_version = detectors.version.max(1);

        let result = json!({
            "fact_id": existing_dedup.cached_fact_id,
            "fact_kind": existing_dedup.cached_fact_kind,
            "count": existing_dedup.cached_count,
            "threshold": threshold,
            "window_ms": window_ms,
            "window_start_exclusive_ms": window_start_exclusive_ms,
            "watermark_at_ms": watermark_at_ms,
            "episode_version": existing_dedup.cached_episode_version,
            "dedup_hit": true,
            "notification_eligible": existing_dedup.cached_notification_eligible,
            "next_eligible_at_ms": existing_dedup.cached_next_eligible_at_ms,
            "review_item_id": existing_dedup.cached_review_item_id,
            "review_created": false,
            "state_version": state_version,
        });

        store_idempotency(
            detectors,
            CMD_FLOOD_OBSERVE,
            ctx.subject_id,
            &req.idempotency_key,
            payload_sha256,
            result.clone(),
            ctx.now_secs,
        );
        return Ok(DetectorsOutcome::mutated(wrap_ok(
            &req.request_id,
            result,
            ctx.correlation_id,
        )));
    }

    // 3. Monotonic clock guard on every NEW provider_message_key.
    if let Some(existing_win) = detectors.flood_windows.get(&window_key) {
        if observed_at_ms < existing_win.watermark_at_ms {
            return Err(DetectorsError::clock_unsafe("CLOCK_UNSAFE"));
        }
    }

    // 4. Sliding window eviction (T - window_ms, T] and bounded item insertion.
    let mut window = detectors
        .flood_windows
        .get(&window_key)
        .cloned()
        .unwrap_or_else(|| FloodWindowRecord {
            window_key: window_key.clone(),
            tenant_id: tenant_id.clone(),
            community_id: policy.community_id.clone(),
            resource_id: req.input.resource_id.clone(),
            subject_id: req.input.subject_id.clone(),
            binding_epoch: FLOOD_BINDING_EPOCH,
            watermark_at_ms: observed_at_ms,
            threshold_active: false,
            episode_version: 0,
            items: Vec::new(),
        });

    // Strictly evict items with first_received_at_ms <= observed_at_ms - window_ms
    // (so t = 10_000 excludes t = 0).
    window
        .items
        .retain(|item| item.first_received_at_ms > window_start_exclusive_ms);

    // Advance watermark monotonically.
    if observed_at_ms > window.watermark_at_ms {
        window.watermark_at_ms = observed_at_ms;
    }

    let fact_id = fresh_id(detectors, "fact-flood");
    let overflow_paused = window.items.len() >= max_items;

    let (fact_kind, count, episode_version, notification_eligible, next_eligible_at_ms, review_item_id, review_created) =
        if overflow_paused {
            let count_now = window.items.len() as u64;
            let next_elig = detectors
                .suppression_states
                .get(&suppression_key)
                .map(|s| s.next_eligible_at_ms);
            (
                "WINDOW_OVERFLOW_PAUSED",
                count_now,
                window.episode_version,
                false,
                next_elig,
                None,
                false,
            )
        } else {
            window.items.push(FloodWindowItem {
                provider_message_key: req.input.provider_message_key.clone(),
                message_text_hash: message_text_hash.clone(),
                first_received_at_ms: observed_at_ms,
            });
            let count_now = window.items.len() as u64;

            if count_now <= threshold {
                window.threshold_active = false;
                let next_elig = detectors
                    .suppression_states
                    .get(&suppression_key)
                    .map(|s| s.next_eligible_at_ms);
                (
                    "OBSERVED_BELOW_THRESHOLD",
                    count_now,
                    window.episode_version,
                    false,
                    next_elig,
                    None,
                    false,
                )
            } else if !window.threshold_active {
                // Crossing threshold (e.g. 5 -> 6): start a new episode, emit ONE REVIEW item,
                // and evaluate rolling 86_400s UTC SuppressionState.
                window.threshold_active = true;
                window.episode_version = window.episode_version.saturating_add(1);
                let ep_ver = window.episode_version;

                let rev_id = fresh_id(detectors, "rev-flood");
                detectors.review_items.insert(
                    rev_id.clone(),
                    DetectorReviewItemRecord {
                        review_item_id: rev_id.clone(),
                        version: 1,
                        tenant_id: tenant_id.clone(),
                        community_id: policy.community_id.clone(),
                        resource_id: req.input.resource_id.clone(),
                        subject_id: req.input.subject_id.clone(),
                        source_kind: "ANTI_FLOOD".to_owned(),
                        policy_id: policy.policy_id.clone(),
                        policy_locale: None,
                        matched_token_or_domain: Some(format!("episode:{ep_ver}")),
                        action_intent: "REVIEW".to_owned(),
                        decision: ReviewItemDecision::Pending,
                        decision_reason: None,
                        decided_by: None,
                        created_at_ms: observed_at_ms,
                        updated_at_ms: observed_at_ms,
                    },
                );

                let supp = detectors
                    .suppression_states
                    .entry(suppression_key.clone())
                    .or_insert_with(|| SuppressionStateRecord {
                        suppression_key: suppression_key.clone(),
                        tenant_id: tenant_id.clone(),
                        community_id: policy.community_id.clone(),
                        subject_id: req.input.subject_id.clone(),
                        notice_kind: NOTICE_KIND_FLOOD.to_owned(),
                        last_accepted_at_ms: None,
                        next_eligible_at_ms: 0,
                        suppressed_count: 0,
                    });

                let notif_eligible =
                    supp.last_accepted_at_ms.is_none() || observed_at_ms >= supp.next_eligible_at_ms;
                if notif_eligible {
                    supp.last_accepted_at_ms = Some(observed_at_ms);
                    supp.next_eligible_at_ms = observed_at_ms.saturating_add(notice_cooldown_ms);
                } else {
                    supp.suppressed_count = supp.suppressed_count.saturating_add(1);
                }
                let next_elig = Some(supp.next_eligible_at_ms);

                (
                    "FLOOD_THRESHOLD_EXCEEDED",
                    count_now,
                    ep_ver,
                    notif_eligible,
                    next_elig,
                    Some(rev_id),
                    true,
                )
            } else {
                // Continuing above threshold within the same episode: no second review created.
                let ep_ver = window.episode_version;
                let existing_rev = find_episode_review_id(
                    detectors,
                    &tenant_id,
                    &req.input.resource_id,
                    &req.input.subject_id,
                    ep_ver,
                );
                let next_elig = detectors
                    .suppression_states
                    .get(&suppression_key)
                    .map(|s| s.next_eligible_at_ms);
                (
                    "FLOOD_THRESHOLD_EXCEEDED",
                    count_now,
                    ep_ver,
                    false,
                    next_elig,
                    existing_rev,
                    false,
                )
            }
        };

    let final_watermark_ms = window.watermark_at_ms;
    detectors.flood_windows.insert(window_key, window);

    // Store privacy-preserving MessageDedupRecord (SHA-256 digest only, NEVER raw message_text).
    detectors.message_dedup.insert(
        dedup_key.clone(),
        MessageDedupRecord {
            dedup_key,
            tenant_id: tenant_id.clone(),
            resource_id: req.input.resource_id.clone(),
            subject_id: req.input.subject_id.clone(),
            binding_epoch: FLOOD_BINDING_EPOCH,
            provider_message_key: req.input.provider_message_key.clone(),
            message_text_hash,
            first_received_at_ms: observed_at_ms,
            cached_fact_id: fact_id.clone(),
            cached_fact_kind: fact_kind.to_owned(),
            cached_count: count,
            cached_episode_version: episode_version,
            cached_notification_eligible: notification_eligible,
            cached_next_eligible_at_ms: next_eligible_at_ms,
            cached_review_item_id: review_item_id.clone(),
        },
    );

    detectors.version = detectors.version.saturating_add(1).max(1);
    let state_version = detectors.version;

    let _receipt = record_commit_receipt(
        detectors,
        CMD_FLOOD_OBSERVE,
        ctx,
        &tenant_id,
        &fact_id,
        state_version,
    );
    let audit_summary = format!(
        "Anti-flood observation subject={} kind={} count={}/{} episode={} notif_eligible={}",
        req.input.subject_id, fact_kind, count, threshold, episode_version, notification_eligible
    );
    push_audit_entry(
        detectors,
        ctx,
        &tenant_id,
        &req.input.resource_id,
        CMD_FLOOD_OBSERVE,
        &fact_id,
        fact_kind,
        audit_summary,
    );

    let result = json!({
        "fact_id": fact_id,
        "fact_kind": fact_kind,
        "count": count,
        "threshold": threshold,
        "window_ms": window_ms,
        "window_start_exclusive_ms": window_start_exclusive_ms,
        "watermark_at_ms": final_watermark_ms,
        "episode_version": episode_version,
        "dedup_hit": false,
        "notification_eligible": notification_eligible,
        "next_eligible_at_ms": next_eligible_at_ms,
        "review_item_id": review_item_id,
        "review_created": review_created,
        "state_version": state_version,
    });

    store_idempotency(
        detectors,
        CMD_FLOOD_OBSERVE,
        ctx.subject_id,
        &req.idempotency_key,
        payload_sha256,
        result.clone(),
        ctx.now_secs,
    );

    Ok(DetectorsOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

// ============================================================================
// Unit Tests (`FC-MOD-ANTI-FLOOD` Sliding Window, Dedup, Clock & 24h Rolling)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        authority::model::{Membership, Role, Status},
        core_ops::{
            detectors::model::DEV35_SEED_TS_SECS,
            entry::model::RESOURCE_ALPHA_PRIMARY,
        },
    };

    const NOW_SECS: i64 = DEV35_SEED_TS_SECS + 100;
    const OWNER_ID: &str = "subj-dev25-owner";
    const MEMBER_ID: &str = "subj-dev25-member";
    const FOREIGN_ID: &str = "subj-dev25-foreign";
    const FLOOD_SUBJECT: &str = "subj-dev35-flooder-1";

    fn make_ctx(
        subject_id: &'static str,
        purpose: &'static str,
        now_secs: i64,
    ) -> DetectorsContext<'static> {
        DetectorsContext {
            subject_id,
            session_id: "sess-flood-test-1",
            session_purpose: purpose,
            session_expires_at_secs: now_secs + 3_600,
            audience_bot_id: "bot-dev25-alpha",
            locale: "en",
            correlation_id: "corr-flood-test-1",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }

    fn seeded() -> (AuthorityState, EntryControlState, DetectorsState) {
        let mut authority = AuthorityState::default();
        authority.memberships.insert(
            "mem-alpha-member-flood".to_owned(),
            Membership {
                id: "mem-alpha-member-flood".to_owned(),
                project_id: "proj-alpha".to_owned(),
                subject_id: MEMBER_ID.to_owned(),
                role: Role::Member,
                epoch: 1,
                version: 1,
                status: Status::Active,
            },
        );
        let entry = EntryControlState::default();
        let mut detectors = DetectorsState::default();
        detectors.seed_synthetic_dev35(DEV35_SEED_TS_SECS);
        (authority, entry, detectors)
    }

    #[allow(clippy::too_many_arguments)]
    fn flood_req(
        tenant_id: &str,
        resource_id: &str,
        subject_id: &str,
        msg_key: &str,
        text: &str,
        is_edit: bool,
        observed_at_ms: i64,
        idem: &str,
        expected_version: u64,
    ) -> Value {
        json!({
            "request_id": format!("req-flood-{idem}"),
            "scope": { "kind": "TENANT", "tenant_id": tenant_id },
            "input": {
                "resource_id": resource_id,
                "subject_id": subject_id,
                "provider_message_key": msg_key,
                "message_text": text,
                "is_edit": is_edit,
                "observed_at_ms": observed_at_ms,
            },
            "idempotency_key": idem,
            "expected_version": expected_version,
        })
    }

    #[test]
    fn flood_m1_to_m6_dedup_edit_identical_m7_and_no_raw_text_persisted() {
        let (authority, entry, mut detectors) = seeded();
        let ctx = make_ctx(OWNER_ID, "STANDARD", NOW_SECS);
        let secret_body = "RAW_SECRET_FLOOD_BODY_NEVER_PERSIST";

        // 1. m1..m5 at 0, 1000, 2000, 3000, 4000ms -> counts 1..5, below threshold.
        for i in 1u64..=5 {
            let req = flood_req(
                "proj-alpha",
                RESOURCE_ALPHA_PRIMARY,
                FLOOD_SUBJECT,
                &format!("m{i}"),
                secret_body,
                false,
                ((i - 1) * 1_000) as i64,
                &format!("idem-m{i}"),
                1,
            );
            let out = handle_flood_observe(&authority, &entry, &mut detectors, &ctx, &req)
                .expect("m1..m5 ok");
            let res = &out.envelope["result"];
            assert_eq!(res["fact_kind"], "OBSERVED_BELOW_THRESHOLD");
            assert_eq!(res["count"], i);
            assert_eq!(res["episode_version"], 0);
            assert_eq!(res["review_created"], false);
            assert_eq!(res["dedup_hit"], false);
        }
        assert!(detectors.review_items.is_empty());

        // 2. m6 at 5000ms crosses 5 -> 6: episode_version=1, 1 review created, notification_eligible=true.
        let req_m6 = flood_req(
            "proj-alpha",
            RESOURCE_ALPHA_PRIMARY,
            FLOOD_SUBJECT,
            "m6",
            secret_body,
            false,
            5_000,
            "idem-m6",
            1,
        );
        let out_m6 = handle_flood_observe(&authority, &entry, &mut detectors, &ctx, &req_m6)
            .expect("m6 triggers flood");
        let res_m6 = &out_m6.envelope["result"];
        assert_eq!(res_m6["fact_kind"], "FLOOD_THRESHOLD_EXCEEDED");
        assert_eq!(res_m6["count"], 6);
        assert_eq!(res_m6["episode_version"], 1);
        assert_eq!(res_m6["review_created"], true);
        assert_eq!(res_m6["notification_eligible"], true);
        assert_eq!(res_m6["next_eligible_at_ms"], 5_000 + 86_400_000);
        let review_id = res_m6["review_item_id"]
            .as_str()
            .expect("review created")
            .to_owned();
        assert_eq!(detectors.review_items.len(), 1);

        // 3. Duplicate provider_message_key m6 -> dedup_hit=true, 0 increment, 0 new review.
        let req_m6_dup = flood_req(
            "proj-alpha",
            RESOURCE_ALPHA_PRIMARY,
            FLOOD_SUBJECT,
            "m6",
            secret_body,
            false,
            5_100,
            "idem-m6-dup",
            1,
        );
        let out_dup = handle_flood_observe(&authority, &entry, &mut detectors, &ctx, &req_m6_dup)
            .expect("m6 duplicate deduped");
        let res_dup = &out_dup.envelope["result"];
        assert_eq!(res_dup["dedup_hit"], true);
        assert_eq!(res_dup["count"], 6);
        assert_eq!(res_dup["review_created"], false);
        assert_eq!(res_dup["fact_id"], res_m6["fact_id"]);
        assert_eq!(detectors.review_items.len(), 1);

        // 4. Edit event -> EDIT_IGNORED, 0 increment, 0 new review.
        let req_edit = flood_req(
            "proj-alpha",
            RESOURCE_ALPHA_PRIMARY,
            FLOOD_SUBJECT,
            "m6-edit",
            secret_body,
            true,
            5_200,
            "idem-edit",
            1,
        );
        let out_edit = handle_flood_observe(&authority, &entry, &mut detectors, &ctx, &req_edit)
            .expect("edit ignored");
        let res_edit = &out_edit.envelope["result"];
        assert_eq!(res_edit["fact_kind"], "EDIT_IGNORED");
        assert_eq!(res_edit["count"], 6);
        assert_eq!(res_edit["review_created"], false);
        assert_eq!(detectors.review_items.len(), 1);

        // 5. Distinct key m7 with IDENTICAL text -> count=7, same episode_version=1, review_created=false.
        let req_m7 = flood_req(
            "proj-alpha",
            RESOURCE_ALPHA_PRIMARY,
            FLOOD_SUBJECT,
            "m7",
            secret_body,
            false,
            5_500,
            "idem-m7",
            1,
        );
        let out_m7 = handle_flood_observe(&authority, &entry, &mut detectors, &ctx, &req_m7)
            .expect("m7 increments to 7");
        let res_m7 = &out_m7.envelope["result"];
        assert_eq!(res_m7["fact_kind"], "FLOOD_THRESHOLD_EXCEEDED");
        assert_eq!(res_m7["count"], 7);
        assert_eq!(res_m7["episode_version"], 1);
        assert_eq!(res_m7["dedup_hit"], false);
        assert_eq!(res_m7["review_created"], false);
        assert_eq!(res_m7["review_item_id"], review_id);
        assert_eq!(detectors.review_items.len(), 1);

        // 6. Privacy invariant: raw `message_text` NEVER appears anywhere in serialized DetectorsState!
        let serialized = serde_json::to_string(&detectors).expect("serialize detectors");
        assert!(
            !serialized.contains(secret_body),
            "raw message_text MUST NEVER be persisted in DetectorsState"
        );
    }

    #[test]
    fn sliding_window_boundary_10000_excludes_0_and_3_at_9900_plus_3_at_10100_triggers() {
        let (authority, entry, mut detectors) = seeded();
        let ctx = make_ctx(OWNER_ID, "STANDARD", NOW_SECS);

        // A. Boundary check: m0 at t=0, then m1 at t=10_000 excludes t=0 -> count=1!
        let r0 = flood_req(
            "proj-alpha",
            RESOURCE_ALPHA_PRIMARY,
            "subj-boundary",
            "b0",
            "hello",
            false,
            0,
            "idem-b0",
            1,
        );
        let o0 = handle_flood_observe(&authority, &entry, &mut detectors, &ctx, &r0)
            .expect("b0 ok");
        assert_eq!(o0.envelope["result"]["count"], 1);

        let r1 = flood_req(
            "proj-alpha",
            RESOURCE_ALPHA_PRIMARY,
            "subj-boundary",
            "b1",
            "hello",
            false,
            10_000,
            "idem-b1",
            1,
        );
        let o1 = handle_flood_observe(&authority, &entry, &mut detectors, &ctx, &r1)
            .expect("b1 at 10_000 ok");
        assert_eq!(o1.envelope["result"]["window_start_exclusive_ms"], 0);
        assert_eq!(
            o1.envelope["result"]["count"], 1,
            "t=10_000 must strictly exclude t=0"
        );

        // B. True sliding window: 3 messages at 9_900ms + 3 messages at 10_100ms -> count=6 -> FLOOD!
        for i in 1..=3 {
            let r = flood_req(
                "proj-alpha",
                RESOURCE_ALPHA_PRIMARY,
                "subj-sliding",
                &format!("s-early-{i}"),
                "msg",
                false,
                9_900,
                &format!("idem-s-early-{i}"),
                1,
            );
            let o = handle_flood_observe(&authority, &entry, &mut detectors, &ctx, &r)
                .expect("early ok");
            assert_eq!(o.envelope["result"]["count"], i);
        }
        for i in 1..=3 {
            let r = flood_req(
                "proj-alpha",
                RESOURCE_ALPHA_PRIMARY,
                "subj-sliding",
                &format!("s-late-{i}"),
                "msg",
                false,
                10_100,
                &format!("idem-s-late-{i}"),
                1,
            );
            let o = handle_flood_observe(&authority, &entry, &mut detectors, &ctx, &r)
                .expect("late ok");
            assert_eq!(o.envelope["result"]["count"], 3 + i);
            if i == 3 {
                assert_eq!(o.envelope["result"]["fact_kind"], "FLOOD_THRESHOLD_EXCEEDED");
                assert_eq!(o.envelope["result"]["episode_version"], 1);
                assert_eq!(o.envelope["result"]["review_created"], true);
            }
        }
    }

    #[test]
    fn clock_unsafe_rejects_backward_timestamp_and_midnight_rolling_24h_suppresses_0001z() {
        let (authority, entry, mut detectors) = seeded();
        let ctx = make_ctx(OWNER_ID, "STANDARD", NOW_SECS);

        // 2026-12-08T23:59:00.000Z in epoch ms
        let t_2359_ms: i64 = 1_796_774_340_000;
        // 2026-12-09T00:01:00.000Z (+120_000 ms later, crosses UTC midnight, still inside rolling 24h)
        let t_0001_ms: i64 = t_2359_ms + 120_000;
        // After full rolling 86_400s cooldown from 23:59:00Z
        let t_after_24h_ms: i64 = t_2359_ms + 86_400_000 + 1_000;

        // 1. Episode 1 at 23:59:00Z (6 messages -> notification_eligible=true)
        for i in 1..=6 {
            let r = flood_req(
                "proj-alpha",
                RESOURCE_ALPHA_PRIMARY,
                "subj-midnight",
                &format!("ep1-m{i}"),
                "burst1",
                false,
                t_2359_ms + i,
                &format!("idem-ep1-m{i}"),
                1,
            );
            let o = handle_flood_observe(&authority, &entry, &mut detectors, &ctx, &r)
                .expect("ep1 ok");
            if i == 6 {
                assert_eq!(o.envelope["result"]["fact_kind"], "FLOOD_THRESHOLD_EXCEEDED");
                assert_eq!(o.envelope["result"]["episode_version"], 1);
                assert_eq!(o.envelope["result"]["notification_eligible"], true);
            }
        }

        // 2. Backward clock skew on a NEW key -> 409 CLOCK_UNSAFE.
        let req_back = flood_req(
            "proj-alpha",
            RESOURCE_ALPHA_PRIMARY,
            "subj-midnight",
            "back-key-1",
            "skew",
            false,
            t_2359_ms,
            "idem-back-1",
            1,
        );
        let err_back = handle_flood_observe(&authority, &entry, &mut detectors, &ctx, &req_back)
            .expect_err("backward clock must fail with 409 CLOCK_UNSAFE");
        assert_eq!(err_back.status, 409);
        assert_eq!(err_back.detail_code, "CLOCK_UNSAFE");

        // 3. Episode 2 at 00:01:00Z (+2 min across midnight): previous window fully expired,
        // first message resets threshold_active=false, 6th message crosses 5->6 (episode_version=2),
        // creates new review, BUT rolling 24h suppression yields notification_eligible=false!
        for i in 1..=6 {
            let r = flood_req(
                "proj-alpha",
                RESOURCE_ALPHA_PRIMARY,
                "subj-midnight",
                &format!("ep2-m{i}"),
                "burst2",
                false,
                t_0001_ms + i,
                &format!("idem-ep2-m{i}"),
                1,
            );
            let o = handle_flood_observe(&authority, &entry, &mut detectors, &ctx, &r)
                .expect("ep2 ok");
            if i == 1 {
                assert_eq!(o.envelope["result"]["count"], 1);
                assert_eq!(o.envelope["result"]["fact_kind"], "OBSERVED_BELOW_THRESHOLD");
            }
            if i == 6 {
                assert_eq!(o.envelope["result"]["fact_kind"], "FLOOD_THRESHOLD_EXCEEDED");
                assert_eq!(o.envelope["result"]["episode_version"], 2);
                assert_eq!(o.envelope["result"]["review_created"], true);
                assert_eq!(
                    o.envelope["result"]["notification_eligible"], false,
                    "23:59Z -> 00:01Z must remain suppressed under rolling 86_400s cooldown"
                );
            }
        }

        let supp_key = DetectorsState::suppression_key(
            "proj-alpha",
            "comm-alpha",
            "subj-midnight",
            NOTICE_KIND_FLOOD,
        );
        assert_eq!(detectors.suppression_states[&supp_key].suppressed_count, 1);

        // 4. Episode 3 after rolling 86_400s expires -> notification_eligible=true again.
        for i in 1..=6 {
            let r = flood_req(
                "proj-alpha",
                RESOURCE_ALPHA_PRIMARY,
                "subj-midnight",
                &format!("ep3-m{i}"),
                "burst3",
                false,
                t_after_24h_ms + i,
                &format!("idem-ep3-m{i}"),
                1,
            );
            let o = handle_flood_observe(&authority, &entry, &mut detectors, &ctx, &r)
                .expect("ep3 ok");
            if i == 6 {
                assert_eq!(o.envelope["result"]["episode_version"], 3);
                assert_eq!(o.envelope["result"]["notification_eligible"], true);
            }
        }
    }

    #[test]
    fn flood_enforces_rbac_and_max_items_overflow_pause() {
        let (authority, entry, mut detectors) = seeded();
        let member_ctx = make_ctx(MEMBER_ID, "STANDARD", NOW_SECS);
        let foreign_ctx = make_ctx(FOREIGN_ID, "STANDARD", NOW_SECS);
        let boot_ctx = make_ctx(OWNER_ID, "BOOTSTRAP_RESTRICTED", NOW_SECS);
        let owner_ctx = make_ctx(OWNER_ID, "STANDARD", NOW_SECS);

        let req = flood_req(
            "proj-alpha",
            RESOURCE_ALPHA_PRIMARY,
            FLOOD_SUBJECT,
            "rbac-m1",
            "hi",
            false,
            1_000,
            "idem-rbac-1",
            1,
        );
        assert_eq!(
            handle_flood_observe(&authority, &entry, &mut detectors, &member_ctx, &req)
                .expect_err("member 403")
                .status,
            403
        );
        assert_eq!(
            handle_flood_observe(&authority, &entry, &mut detectors, &foreign_ctx, &req)
                .expect_err("foreign 404")
                .status,
            404
        );
        assert_eq!(
            handle_flood_observe(&authority, &entry, &mut detectors, &boot_ctx, &req)
                .expect_err("bootstrap 403")
                .status,
            403
        );

        // Configure small max_items=2 on a synthetic check to verify overflow pause without exceeding cap.
        detectors
            .flood_policy
            .get_mut(RESOURCE_ALPHA_PRIMARY)
            .expect("policy")
            .max_items = 2;
        for i in 1..=2 {
            let r = flood_req(
                "proj-alpha",
                RESOURCE_ALPHA_PRIMARY,
                "subj-cap",
                &format!("cap-{i}"),
                "x",
                false,
                2_000 + i,
                &format!("idem-cap-{i}"),
                1,
            );
            let o = handle_flood_observe(&authority, &entry, &mut detectors, &owner_ctx, &r)
                .expect("within cap");
            assert_eq!(o.envelope["result"]["count"], i);
        }
        let r3 = flood_req(
            "proj-alpha",
            RESOURCE_ALPHA_PRIMARY,
            "subj-cap",
            "cap-3",
            "x",
            false,
            2_003,
            "idem-cap-3",
            1,
        );
        let o3 = handle_flood_observe(&authority, &entry, &mut detectors, &owner_ctx, &r3)
            .expect("overflow paused cleanly");
        assert_eq!(o3.envelope["result"]["fact_kind"], "WINDOW_OVERFLOW_PAUSED");
        assert_eq!(o3.envelope["result"]["count"], 2);
    }
}
