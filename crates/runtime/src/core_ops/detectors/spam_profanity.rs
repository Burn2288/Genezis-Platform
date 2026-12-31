//! DEV-35 Wave 2 (S2 ownership): `FC-MOD-ANTI-SPAM` & `FC-MOD-ANTI-PROFANITY` --
//! `CR-18.rule.evaluate.v1`, `CR-18.detectors.policy.update.v1`, and
//! `CR-18.detectors.review.decide.v1`.
//!
//! Security & architectural invariants:
//! - Strictly rejects `BOOTSTRAP_RESTRICTED` sessions (`403 FORBIDDEN`) and blank subjects
//!   (`401 UNAUTHENTICATED`).
//! - Role-free capability authorization via `authz::require_session_detector_capability`:
//!   `mod` holds `read`/`evaluate`/`review` ONLY (`403` on `policy.update` and
//!   `review.decide` with `add_subject_exception=true`); `member` receives `403`;
//!   foreign tenants and cross-tenant resources fail closed with `404`.
//! - `ANTI_SPAM` respects `subject_allowlist` -> `text_exceptions` -> `denied_links`
//!   and emits at most ONE `REVIEW` item per unique `idempotency_key`/`event_id` (NEVER auto-ban).
//! - `ANTI_PROFANITY` evaluates verbatim raw tokens from the exact selected `policy_locale`
//!   (`RU` or `EN`) and NEVER translates tokens when UI locale (`ctx.locale`) changes;
//!   `context_exempt=true` or quoted-only context yields `NO_MATCH` (`QUOTED_CONTEXT_EXEMPT`).
//! - Uses caller-supplied UTC `ctx.now_secs` / `input.now_ms` only; zero ambient wall-clock calls.
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains, zero reserved `gen` identifiers).

use super::{
    DetectorsContext, DetectorsOutcome, DetectorsSecurityReferencesInput, DetectorsWireScope,
    authz, check_idempotency, fresh_id, push_audit_entry, record_commit_receipt,
    sha256_payload_hex, store_idempotency, wrap_ok,
};
use super::model::{
    DetectorCapability, DetectorPolicyKind, DetectorReviewItemRecord, DetectorsError,
    DetectorsState, EvaluationOutcomeState, MAX_DETECTOR_TEXT_LEN, PolicyLocale,
    ReviewItemDecision, RuleEvaluationRecord, is_valid_opaque_id,
};
use crate::{
    authority::model::AuthorityState,
    core_ops::entry::model::EntryControlState,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;

const CMD_RULE_EVALUATE: &str = "CR-18.rule.evaluate.v1";
const CMD_POLICY_UPDATE: &str = "CR-18.detectors.policy.update.v1";
const CMD_REVIEW_DECIDE: &str = "CR-18.detectors.review.decide.v1";
const MAX_POLICY_TOKEN_LEN: usize = 256;

// ============================================================================
// Strict Wire Deserializers (`deny_unknown_fields`)
// ============================================================================

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireRuleEvaluateInput {
    policy_kind: DetectorPolicyKind,
    #[serde(default)]
    policy_locale: Option<PolicyLocale>,
    resource_id: String,
    subject_id: String,
    event_id: String,
    message_text: String,
    #[serde(default)]
    has_link: Option<bool>,
    #[serde(default)]
    context_exempt: Option<bool>,
    now_ms: i64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireRuleEvaluateRequest {
    request_id: String,
    scope: DetectorsWireScope,
    input: WireRuleEvaluateInput,
    #[serde(default)]
    idempotency_key: Option<String>,
    #[serde(default)]
    expected_version: Option<u64>,
    #[serde(default)]
    security_references: Option<DetectorsSecurityReferencesInput>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WirePolicyUpdateInput {
    resource_id: String,
    policy_kind: DetectorPolicyKind,
    #[serde(default)]
    policy_locale: Option<PolicyLocale>,
    #[serde(default)]
    add_allowlist_subject: Option<String>,
    #[serde(default)]
    add_text_exception: Option<String>,
    #[serde(default)]
    add_denied_token: Option<String>,
    #[serde(default)]
    quoted_context_exempt: Option<bool>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WirePolicyUpdateRequest {
    request_id: String,
    scope: DetectorsWireScope,
    input: WirePolicyUpdateInput,
    #[serde(default)]
    idempotency_key: Option<String>,
    #[serde(default)]
    expected_version: Option<u64>,
    #[serde(default)]
    security_references: Option<DetectorsSecurityReferencesInput>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireReviewDecideInput {
    review_item_id: String,
    decision: ReviewItemDecision,
    reason: String,
    #[serde(default)]
    add_subject_exception: Option<bool>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireReviewDecideRequest {
    request_id: String,
    scope: DetectorsWireScope,
    input: WireReviewDecideInput,
    #[serde(default)]
    idempotency_key: Option<String>,
    #[serde(default)]
    expected_version: Option<u64>,
    #[serde(default)]
    security_references: Option<DetectorsSecurityReferencesInput>,
}

// ============================================================================
// Validation & Matching Helpers
// ============================================================================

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

fn validate_policy_token(
    raw: &str,
    field: &'static str,
    detail: &'static str,
) -> Result<String, DetectorsError> {
    let trimmed = raw.trim();
    let count = trimmed.chars().count();
    if count == 0 || count > MAX_POLICY_TOKEN_LEN {
        return Err(DetectorsError::invalid_request_field(detail, field, "RANGE"));
    }
    if trimmed.chars().any(char::is_control) || trimmed.contains('<') || trimmed.contains('>') {
        return Err(DetectorsError::invalid_request_field(detail, field, "FORMAT"));
    }
    Ok(trimmed.to_owned())
}

fn validate_reason_text(raw: &str, field: &'static str) -> Result<String, DetectorsError> {
    let trimmed = raw.trim();
    let count = trimmed.chars().count();
    if count == 0 || count > MAX_DETECTOR_TEXT_LEN {
        return Err(DetectorsError::invalid_request_field(
            "REASON_RANGE",
            field,
            "RANGE",
        ));
    }
    if trimmed
        .chars()
        .any(|c| c.is_control() && c != '\n' && c != '\r' && c != '\t')
        || trimmed.contains('<')
        || trimmed.contains('>')
    {
        return Err(DetectorsError::invalid_request_field(
            "REASON_FORMAT",
            field,
            "FORMAT",
        ));
    }
    Ok(trimmed.to_owned())
}

fn validate_message_text(raw: &str) -> Result<(), DetectorsError> {
    let count = raw.chars().count();
    if count == 0 || count > MAX_DETECTOR_TEXT_LEN {
        return Err(DetectorsError::invalid_request_field(
            "MESSAGE_TEXT_RANGE",
            "input.message_text",
            "RANGE",
        ));
    }
    if raw
        .chars()
        .any(|c| c.is_control() && c != '\n' && c != '\r' && c != '\t')
    {
        return Err(DetectorsError::invalid_request_field(
            "MESSAGE_TEXT_FORMAT",
            "input.message_text",
            "FORMAT",
        ));
    }
    Ok(())
}

fn ensure_resource_owned_by_tenant(
    entry: &EntryControlState,
    detectors: &DetectorsState,
    tenant_id: &str,
    resource_id: &str,
) -> Result<(), DetectorsError> {
    if let Some(meta) = entry.resource_meta.get(resource_id) {
        if meta.tenant_id != tenant_id {
            return Err(DetectorsError::not_found("RESOURCE_NOT_FOUND"));
        }
        return Ok(());
    }
    if !entry.resource_meta.is_empty() {
        return Err(DetectorsError::not_found("RESOURCE_NOT_FOUND"));
    }
    if let Some(pol) = detectors.anti_spam_policies.get(resource_id) {
        if pol.tenant_id == tenant_id {
            return Ok(());
        }
    }
    Err(DetectorsError::not_found("RESOURCE_NOT_FOUND"))
}

/// Strips explicitly quoted segments (`"..."` and `\u{00AB}...\u{00BB}`) from text.
fn strip_quoted_segments(text: &str) -> (String, bool) {
    let mut outside = String::with_capacity(text.len());
    let mut in_double = false;
    let mut in_guillemet = false;
    let mut saw_closed_quote = false;
    let mut pending_quote_buf = String::new();

    for ch in text.chars() {
        if in_double {
            if ch == '"' {
                in_double = false;
                saw_closed_quote = true;
                pending_quote_buf.clear();
                outside.push(' ');
            } else {
                pending_quote_buf.push(ch);
            }
        } else if in_guillemet {
            if ch == '\u{00BB}' {
                in_guillemet = false;
                saw_closed_quote = true;
                pending_quote_buf.clear();
                outside.push(' ');
            } else {
                pending_quote_buf.push(ch);
            }
        } else if ch == '"' {
            in_double = true;
            pending_quote_buf.clear();
            pending_quote_buf.push(ch);
        } else if ch == '\u{00AB}' {
            in_guillemet = true;
            pending_quote_buf.clear();
            pending_quote_buf.push(ch);
        } else {
            outside.push(ch);
        }
    }

    // Unclosed quote is NOT treated as a valid quotation exemption.
    if in_double || in_guillemet {
        outside.push_str(&pending_quote_buf);
    }
    (outside, saw_closed_quote)
}

/// Returns `true` iff every occurrence of `token` in `text` appears strictly inside
/// closed quotation marks (`"..."` or guillemets).
fn is_token_only_quoted(text: &str, token: &str) -> bool {
    let token_lower = token.to_lowercase();
    if token_lower.is_empty() {
        return false;
    }
    let (outside, saw_closed_quote) = strip_quoted_segments(text);
    if !saw_closed_quote {
        return false;
    }
    !outside.to_lowercase().contains(&token_lower)
}

fn serialize_eval_result(rec: &RuleEvaluationRecord, state_version: u64) -> Value {
    json!({
        "evaluation_id": rec.evaluation_id,
        "state": rec.state.as_str(),
        "policy_kind": rec.policy_kind.as_str(),
        "policy_locale": rec.policy_locale.map(PolicyLocale::as_str),
        "exemption_reason": rec.exemption_reason,
        "matched_rule_id": rec.matched_rule_id,
        "matched_token_or_domain": rec.matched_token_or_domain,
        "action_intent": rec.action_intent,
        "review_item_id": rec.review_item_id,
        "state_version": state_version,
    })
}

// ============================================================================
// Public Contract Entrypoints
// ============================================================================

/// `CR-18.rule.evaluate.v1` handler (Anti-Spam & Localized Anti-Profanity `RU`/`EN`).
pub fn handle_rule_evaluate(
    authority: &AuthorityState,
    entry: &EntryControlState,
    detectors: &mut DetectorsState,
    ctx: &DetectorsContext<'_>,
    req_val: &Value,
) -> Result<DetectorsOutcome, DetectorsError> {
    let req = serde_json::from_value::<WireRuleEvaluateRequest>(req_val.clone())
        .map_err(|_| DetectorsError::invalid_request("RULE_EVALUATE_SCHEMA_INVALID"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(DetectorsError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }

    let effective_idem_key = req
        .idempotency_key
        .as_deref()
        .or(ctx.idempotency_key)
        .ok_or_else(|| {
            DetectorsError::invalid_request_field(
                "IDEMPOTENCY_KEY_REQUIRED",
                "idempotency_key",
                "REQUIRED",
            )
        })?;
    if !is_valid_opaque_id(effective_idem_key) {
        return Err(DetectorsError::invalid_request_field(
            "IDEMPOTENCY_KEY_INVALID",
            "idempotency_key",
            "FORMAT",
        ));
    }

    let effective_expected_version = req
        .expected_version
        .or(ctx.expected_version)
        .ok_or_else(|| {
            DetectorsError::invalid_request_field(
                "EXPECTED_VERSION_REQUIRED",
                "expected_version",
                "REQUIRED",
            )
        })?;
    if effective_expected_version < 1 {
        return Err(DetectorsError::invalid_request_field(
            "EXPECTED_VERSION_RANGE",
            "expected_version",
            "RANGE",
        ));
    }

    let (tenant_id, scope_res_id) = req.scope.require_tenant_scope()?;
    validate_security_references(req.security_references.as_ref())?;

    if !is_valid_opaque_id(&req.input.resource_id) {
        return Err(DetectorsError::invalid_request_field(
            "RESOURCE_ID_INVALID",
            "input.resource_id",
            "FORMAT",
        ));
    }
    if let Some(ref srid) = scope_res_id {
        if *srid != req.input.resource_id {
            return Err(DetectorsError::invalid_request_field(
                "SCOPE_RESOURCE_MISMATCH",
                "input.resource_id",
                "FORMAT",
            ));
        }
    }
    if !is_valid_opaque_id(&req.input.subject_id) {
        return Err(DetectorsError::invalid_request_field(
            "SUBJECT_ID_INVALID",
            "input.subject_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.input.event_id) {
        return Err(DetectorsError::invalid_request_field(
            "EVENT_ID_INVALID",
            "input.event_id",
            "FORMAT",
        ));
    }
    if req.input.now_ms < 0 {
        return Err(DetectorsError::invalid_request_field(
            "NOW_MS_INVALID",
            "input.now_ms",
            "RANGE",
        ));
    }
    validate_message_text(&req.input.message_text)?;

    authz::require_session_detector_capability(
        authority,
        detectors,
        ctx,
        &tenant_id,
        DetectorCapability::DetectorsEvaluate,
    )?;

    ensure_resource_owned_by_tenant(entry, detectors, &tenant_id, &req.input.resource_id)?;

    let effective_locale: Option<PolicyLocale> = match req.input.policy_kind {
        DetectorPolicyKind::AntiSpam => None,
        DetectorPolicyKind::AntiProfanity => Some(req.input.policy_locale.unwrap_or(PolicyLocale::Ru)),
    };

    // 1. Pre-mutation idempotency check by `idempotency_key`.
    let idem_payload = json!({
        "tenant_id": tenant_id,
        "policy_kind": req.input.policy_kind.as_str(),
        "policy_locale": effective_locale.map(PolicyLocale::as_str),
        "resource_id": req.input.resource_id,
        "subject_id": req.input.subject_id,
        "event_id": req.input.event_id,
        "message_text": req.input.message_text,
        "has_link": req.input.has_link,
        "context_exempt": req.input.context_exempt,
        "now_ms": req.input.now_ms,
    });
    let payload_sha256 = sha256_payload_hex(CMD_RULE_EVALUATE, &idem_payload);
    if let Some(stored) = check_idempotency(
        detectors,
        CMD_RULE_EVALUATE,
        ctx.subject_id,
        effective_idem_key,
        &payload_sha256,
    )? {
        return Ok(DetectorsOutcome::read_only(wrap_ok(
            &req.request_id,
            stored,
            ctx.correlation_id,
        )));
    }

    // 2. Deduplication by `event_id` for the same `(tenant, resource, policy_kind, policy_locale)`
    //    so retries with a new idempotency_key never duplicate review items.
    if let Some(existing_eval) = detectors.rule_evaluations.values().find(|ev| {
        ev.tenant_id == tenant_id
            && ev.resource_id == req.input.resource_id
            && ev.policy_kind == req.input.policy_kind
            && ev.policy_locale == effective_locale
            && ev.event_id == req.input.event_id
    }) {
        let cached = serialize_eval_result(existing_eval, detectors.version);
        return Ok(DetectorsOutcome::read_only(wrap_ok(
            &req.request_id,
            cached,
            ctx.correlation_id,
        )));
    }

    let text_lower = req.input.message_text.to_lowercase();
    let (
        matched_rule_id,
        community_id,
        outcome_state,
        exemption_reason,
        matched_token_or_domain,
        action_intent,
    ) = match req.input.policy_kind {
        DetectorPolicyKind::AntiSpam => {
            let Some(policy) = detectors
                .anti_spam_policies
                .get(&req.input.resource_id)
                .filter(|p| p.tenant_id == tenant_id)
            else {
                return Err(DetectorsError::not_found("ANTI_SPAM_POLICY_NOT_FOUND"));
            };
            let rule_id = policy.policy_id.clone();
            let comm_id = policy.community_id.clone();

            if policy
                .subject_allowlist
                .iter()
                .any(|s| s == &req.input.subject_id)
            {
                (
                    rule_id,
                    comm_id,
                    EvaluationOutcomeState::NoMatch,
                    Some("SUBJECT_ALLOWLIST".to_owned()),
                    None,
                    None,
                )
            } else if policy
                .text_exceptions
                .iter()
                .any(|ex| !ex.is_empty() && text_lower.contains(&ex.to_lowercase()))
            {
                (
                    rule_id,
                    comm_id,
                    EvaluationOutcomeState::NoMatch,
                    Some("TEXT_EXCEPTION".to_owned()),
                    None,
                    None,
                )
            } else if let Some(denied) = policy
                .denied_links
                .iter()
                .find(|dl| !dl.is_empty() && text_lower.contains(&dl.to_lowercase()))
            {
                (
                    rule_id,
                    comm_id,
                    EvaluationOutcomeState::Match,
                    None,
                    Some(denied.clone()),
                    Some("REVIEW".to_owned()),
                )
            } else {
                (
                    rule_id,
                    comm_id,
                    EvaluationOutcomeState::NoMatch,
                    None,
                    None,
                    None,
                )
            }
        }
        DetectorPolicyKind::AntiProfanity => {
            let locale = effective_locale.unwrap_or(PolicyLocale::Ru);
            let prof_key = DetectorsState::profanity_key(&req.input.resource_id, locale);
            let Some(policy) = detectors
                .anti_profanity_policies
                .get(&prof_key)
                .filter(|p| p.tenant_id == tenant_id)
            else {
                return Err(DetectorsError::not_found("ANTI_PROFANITY_POLICY_NOT_FOUND"));
            };
            let rule_id = policy.policy_id.clone();
            let comm_id = policy.community_id.clone();

            if req.input.context_exempt == Some(true) {
                (
                    rule_id,
                    comm_id,
                    EvaluationOutcomeState::NoMatch,
                    Some("QUOTED_CONTEXT_EXEMPT".to_owned()),
                    None,
                    None,
                )
            } else if let Some(tok) = policy
                .prohibited_tokens
                .iter()
                .find(|t| !t.is_empty() && text_lower.contains(&t.to_lowercase()))
            {
                if policy.quoted_context_exempt && is_token_only_quoted(&req.input.message_text, tok)
                {
                    (
                        rule_id,
                        comm_id,
                        EvaluationOutcomeState::NoMatch,
                        Some("QUOTED_CONTEXT_EXEMPT".to_owned()),
                        None,
                        None,
                    )
                } else {
                    (
                        rule_id,
                        comm_id,
                        EvaluationOutcomeState::Match,
                        None,
                        Some(tok.clone()),
                        Some("REVIEW".to_owned()),
                    )
                }
            } else {
                (
                    rule_id,
                    comm_id,
                    EvaluationOutcomeState::NoMatch,
                    None,
                    None,
                    None,
                )
            }
        }
    };

    detectors.version = detectors.version.saturating_add(1);
    let new_state_version = detectors.version;

    let review_item_id: Option<String> = if outcome_state == EvaluationOutcomeState::Match {
        let rev_id = fresh_id(detectors, "rev-det");
        let review_rec = DetectorReviewItemRecord {
            review_item_id: rev_id.clone(),
            version: 1,
            tenant_id: tenant_id.clone(),
            community_id,
            resource_id: req.input.resource_id.clone(),
            subject_id: req.input.subject_id.clone(),
            source_kind: req.input.policy_kind.as_str().to_owned(),
            policy_id: matched_rule_id.clone(),
            policy_locale: effective_locale,
            matched_token_or_domain: matched_token_or_domain.clone(),
            action_intent: "REVIEW".to_owned(),
            decision: ReviewItemDecision::Pending,
            decision_reason: None,
            decided_by: None,
            created_at_ms: req.input.now_ms,
            updated_at_ms: req.input.now_ms,
        };
        detectors.review_items.insert(rev_id.clone(), review_rec);
        Some(rev_id)
    } else {
        None
    };

    let evaluation_id = fresh_id(detectors, "eval-det");
    let eval_rec = RuleEvaluationRecord {
        evaluation_id: evaluation_id.clone(),
        tenant_id: tenant_id.clone(),
        resource_id: req.input.resource_id.clone(),
        subject_id: req.input.subject_id,
        event_id: req.input.event_id,
        policy_kind: req.input.policy_kind,
        policy_locale: effective_locale,
        state: outcome_state,
        exemption_reason,
        matched_rule_id: matched_rule_id.clone(),
        matched_token_or_domain,
        action_intent,
        review_item_id,
        evaluated_at_ms: req.input.now_ms,
    };
    let result = serialize_eval_result(&eval_rec, new_state_version);
    detectors.rule_evaluations.insert(evaluation_id.clone(), eval_rec);

    push_audit_entry(
        detectors,
        ctx,
        &tenant_id,
        &req.input.resource_id,
        CMD_RULE_EVALUATE,
        &evaluation_id,
        outcome_state.as_str(),
        format!(
            "Evaluated {} policy {}: {}",
            req.input.policy_kind.as_str(),
            matched_rule_id,
            outcome_state.as_str()
        ),
    );
    let _receipt_id = record_commit_receipt(
        detectors,
        CMD_RULE_EVALUATE,
        ctx,
        &tenant_id,
        &evaluation_id,
        new_state_version,
    );
    store_idempotency(
        detectors,
        CMD_RULE_EVALUATE,
        ctx.subject_id,
        effective_idem_key,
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

/// `CR-18.detectors.policy.update.v1` handler (owner/admin `detectors.policy.manage`, CAS).
pub fn handle_policy_update(
    authority: &AuthorityState,
    entry: &EntryControlState,
    detectors: &mut DetectorsState,
    ctx: &DetectorsContext<'_>,
    req_val: &Value,
) -> Result<DetectorsOutcome, DetectorsError> {
    let req = serde_json::from_value::<WirePolicyUpdateRequest>(req_val.clone())
        .map_err(|_| DetectorsError::invalid_request("POLICY_UPDATE_SCHEMA_INVALID"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(DetectorsError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }

    let effective_idem_key = req
        .idempotency_key
        .as_deref()
        .or(ctx.idempotency_key)
        .ok_or_else(|| {
            DetectorsError::invalid_request_field(
                "IDEMPOTENCY_KEY_REQUIRED",
                "idempotency_key",
                "REQUIRED",
            )
        })?;
    if !is_valid_opaque_id(effective_idem_key) {
        return Err(DetectorsError::invalid_request_field(
            "IDEMPOTENCY_KEY_INVALID",
            "idempotency_key",
            "FORMAT",
        ));
    }

    let effective_expected_version = req
        .expected_version
        .or(ctx.expected_version)
        .ok_or_else(|| {
            DetectorsError::invalid_request_field(
                "EXPECTED_VERSION_REQUIRED",
                "expected_version",
                "REQUIRED",
            )
        })?;
    if effective_expected_version < 1 {
        return Err(DetectorsError::invalid_request_field(
            "EXPECTED_VERSION_RANGE",
            "expected_version",
            "RANGE",
        ));
    }

    let (tenant_id, scope_res_id) = req.scope.require_tenant_scope()?;
    validate_security_references(req.security_references.as_ref())?;

    if !is_valid_opaque_id(&req.input.resource_id) {
        return Err(DetectorsError::invalid_request_field(
            "RESOURCE_ID_INVALID",
            "input.resource_id",
            "FORMAT",
        ));
    }
    if let Some(ref srid) = scope_res_id {
        if *srid != req.input.resource_id {
            return Err(DetectorsError::invalid_request_field(
                "SCOPE_RESOURCE_MISMATCH",
                "input.resource_id",
                "FORMAT",
            ));
        }
    }

    if req.input.add_allowlist_subject.is_none()
        && req.input.add_text_exception.is_none()
        && req.input.add_denied_token.is_none()
        && req.input.quoted_context_exempt.is_none()
    {
        return Err(DetectorsError::invalid_request("EMPTY_POLICY_UPDATE"));
    }

    let allowlist_subject = match req.input.add_allowlist_subject {
        Some(ref s) => {
            if !is_valid_opaque_id(s) {
                return Err(DetectorsError::invalid_request_field(
                    "ALLOWLIST_SUBJECT_INVALID",
                    "input.add_allowlist_subject",
                    "FORMAT",
                ));
            }
            Some(s.clone())
        }
        None => None,
    };
    let text_exception = match req.input.add_text_exception {
        Some(ref s) => Some(validate_policy_token(
            s,
            "input.add_text_exception",
            "TEXT_EXCEPTION_INVALID",
        )?),
        None => None,
    };
    let denied_token = match req.input.add_denied_token {
        Some(ref s) => Some(validate_policy_token(
            s,
            "input.add_denied_token",
            "DENIED_TOKEN_INVALID",
        )?),
        None => None,
    };

    authz::require_session_detector_capability(
        authority,
        detectors,
        ctx,
        &tenant_id,
        DetectorCapability::DetectorsPolicyManage,
    )?;

    ensure_resource_owned_by_tenant(entry, detectors, &tenant_id, &req.input.resource_id)?;

    let effective_locale = match req.input.policy_kind {
        DetectorPolicyKind::AntiSpam => None,
        DetectorPolicyKind::AntiProfanity => Some(req.input.policy_locale.unwrap_or(PolicyLocale::Ru)),
    };

    let idem_payload = json!({
        "tenant_id": tenant_id,
        "resource_id": req.input.resource_id,
        "policy_kind": req.input.policy_kind.as_str(),
        "policy_locale": effective_locale.map(PolicyLocale::as_str),
        "add_allowlist_subject": allowlist_subject,
        "add_text_exception": text_exception,
        "add_denied_token": denied_token,
        "quoted_context_exempt": req.input.quoted_context_exempt,
        "expected_version": effective_expected_version,
    });
    let payload_sha256 = sha256_payload_hex(CMD_POLICY_UPDATE, &idem_payload);
    if let Some(stored) = check_idempotency(
        detectors,
        CMD_POLICY_UPDATE,
        ctx.subject_id,
        effective_idem_key,
        &payload_sha256,
    )? {
        return Ok(DetectorsOutcome::read_only(wrap_ok(
            &req.request_id,
            stored,
            ctx.correlation_id,
        )));
    }

    // Strict CAS check against aggregate detectors.version.
    if effective_expected_version != detectors.version {
        return Err(DetectorsError::version_conflict(
            "DETECTORS_VERSION_CONFLICT",
        ));
    }

    let (policy_id, policy_version) = match req.input.policy_kind {
        DetectorPolicyKind::AntiSpam => {
            let Some(policy) = detectors.anti_spam_policies.get_mut(&req.input.resource_id) else {
                return Err(DetectorsError::not_found("ANTI_SPAM_POLICY_NOT_FOUND"));
            };
            if policy.tenant_id != tenant_id {
                return Err(DetectorsError::not_found("ANTI_SPAM_POLICY_NOT_FOUND"));
            }
            if let Some(sub) = allowlist_subject {
                if !policy.subject_allowlist.iter().any(|existing| existing == &sub) {
                    policy.subject_allowlist.push(sub);
                }
            }
            if let Some(exc) = text_exception {
                if !policy.text_exceptions.iter().any(|existing| existing == &exc) {
                    policy.text_exceptions.push(exc);
                }
            }
            if let Some(tok) = denied_token {
                if !policy.denied_links.iter().any(|existing| existing == &tok) {
                    policy.denied_links.push(tok);
                }
            }
            policy.version = policy.version.saturating_add(1);
            policy.updated_at_secs = ctx.now_secs;
            (policy.policy_id.clone(), policy.version)
        }
        DetectorPolicyKind::AntiProfanity => {
            let locale = effective_locale.unwrap_or(PolicyLocale::Ru);
            let prof_key = DetectorsState::profanity_key(&req.input.resource_id, locale);
            let Some(policy) = detectors.anti_profanity_policies.get_mut(&prof_key) else {
                return Err(DetectorsError::not_found("ANTI_PROFANITY_POLICY_NOT_FOUND"));
            };
            if policy.tenant_id != tenant_id {
                return Err(DetectorsError::not_found("ANTI_PROFANITY_POLICY_NOT_FOUND"));
            }
            if let Some(tok) = denied_token {
                if !policy
                    .prohibited_tokens
                    .iter()
                    .any(|existing| existing == &tok)
                {
                    policy.prohibited_tokens.push(tok);
                }
            }
            if let Some(exempt) = req.input.quoted_context_exempt {
                policy.quoted_context_exempt = exempt;
            }
            policy.version = policy.version.saturating_add(1);
            policy.updated_at_secs = ctx.now_secs;
            (policy.policy_id.clone(), policy.version)
        }
    };

    detectors.version = detectors.version.saturating_add(1);
    let new_state_version = detectors.version;

    push_audit_entry(
        detectors,
        ctx,
        &tenant_id,
        &req.input.resource_id,
        CMD_POLICY_UPDATE,
        &policy_id,
        "UPDATED",
        format!(
            "Updated {} policy {} to v{}",
            req.input.policy_kind.as_str(),
            policy_id,
            policy_version
        ),
    );
    let _receipt_id = record_commit_receipt(
        detectors,
        CMD_POLICY_UPDATE,
        ctx,
        &tenant_id,
        &policy_id,
        new_state_version,
    );

    let result = json!({
        "policy_id": policy_id,
        "policy_kind": req.input.policy_kind.as_str(),
        "version": policy_version,
        "state_version": new_state_version,
    });

    store_idempotency(
        detectors,
        CMD_POLICY_UPDATE,
        ctx.subject_id,
        effective_idem_key,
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

/// `CR-18.detectors.review.decide.v1` handler (`detectors.review`; `add_subject_exception` requires `detectors.policy.manage`).
pub fn handle_review_decide(
    authority: &AuthorityState,
    detectors: &mut DetectorsState,
    ctx: &DetectorsContext<'_>,
    req_val: &Value,
) -> Result<DetectorsOutcome, DetectorsError> {
    let req = serde_json::from_value::<WireReviewDecideRequest>(req_val.clone())
        .map_err(|_| DetectorsError::invalid_request("REVIEW_DECIDE_SCHEMA_INVALID"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(DetectorsError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }

    let effective_idem_key = req
        .idempotency_key
        .as_deref()
        .or(ctx.idempotency_key)
        .ok_or_else(|| {
            DetectorsError::invalid_request_field(
                "IDEMPOTENCY_KEY_REQUIRED",
                "idempotency_key",
                "REQUIRED",
            )
        })?;
    if !is_valid_opaque_id(effective_idem_key) {
        return Err(DetectorsError::invalid_request_field(
            "IDEMPOTENCY_KEY_INVALID",
            "idempotency_key",
            "FORMAT",
        ));
    }

    let effective_expected_version = req
        .expected_version
        .or(ctx.expected_version)
        .ok_or_else(|| {
            DetectorsError::invalid_request_field(
                "EXPECTED_VERSION_REQUIRED",
                "expected_version",
                "REQUIRED",
            )
        })?;
    if effective_expected_version < 1 {
        return Err(DetectorsError::invalid_request_field(
            "EXPECTED_VERSION_RANGE",
            "expected_version",
            "RANGE",
        ));
    }

    let (tenant_id, _scope_res_id) = req.scope.require_tenant_scope()?;
    validate_security_references(req.security_references.as_ref())?;

    if !is_valid_opaque_id(&req.input.review_item_id) {
        return Err(DetectorsError::invalid_request_field(
            "REVIEW_ITEM_ID_INVALID",
            "input.review_item_id",
            "FORMAT",
        ));
    }
    if !matches!(
        req.input.decision,
        ReviewItemDecision::Confirmed | ReviewItemDecision::FalsePositive
    ) {
        return Err(DetectorsError::invalid_request_field(
            "INVALID_REVIEW_DECISION",
            "input.decision",
            "FORMAT",
        ));
    }
    let reason = validate_reason_text(&req.input.reason, "input.reason")?;
    let add_subject_exception = req.input.add_subject_exception.unwrap_or(false);

    authz::require_session_detector_capability(
        authority,
        detectors,
        ctx,
        &tenant_id,
        DetectorCapability::DetectorsReview,
    )?;
    if add_subject_exception {
        authz::require_session_detector_capability(
            authority,
            detectors,
            ctx,
            &tenant_id,
            DetectorCapability::DetectorsPolicyManage,
        )?;
    }

    let idem_payload = json!({
        "tenant_id": tenant_id,
        "review_item_id": req.input.review_item_id,
        "decision": req.input.decision.as_str(),
        "reason": reason,
        "add_subject_exception": add_subject_exception,
        "expected_version": effective_expected_version,
    });
    let payload_sha256 = sha256_payload_hex(CMD_REVIEW_DECIDE, &idem_payload);
    if let Some(stored) = check_idempotency(
        detectors,
        CMD_REVIEW_DECIDE,
        ctx.subject_id,
        effective_idem_key,
        &payload_sha256,
    )? {
        return Ok(DetectorsOutcome::read_only(wrap_ok(
            &req.request_id,
            stored,
            ctx.correlation_id,
        )));
    }

    let Some(existing) = detectors.review_items.get(&req.input.review_item_id) else {
        return Err(DetectorsError::not_found("REVIEW_ITEM_NOT_FOUND"));
    };
    if existing.tenant_id != tenant_id {
        return Err(DetectorsError::not_found("REVIEW_ITEM_NOT_FOUND"));
    }

    if effective_expected_version != detectors.version {
        return Err(DetectorsError::version_conflict(
            "DETECTORS_VERSION_CONFLICT",
        ));
    }

    if existing.decision != ReviewItemDecision::Pending {
        return Err(DetectorsError::invalid_state(
            "REVIEW_ITEM_ALREADY_DECIDED",
        ));
    }

    if add_subject_exception && (existing.source_kind == super::group_burst::KIND || existing.source_kind.starts_with("SHIELD_")) {
        return Err(DetectorsError::invalid_request("GROUP_REVIEW_HAS_NO_SUBJECT"));
    }
    let item_resource_id = existing.resource_id.clone();
    let item_subject_id = existing.subject_id.clone();
    let now_ms = ctx.now_secs.saturating_mul(1_000);

    let item_version = {
        let item = detectors
            .review_items
            .get_mut(&req.input.review_item_id)
            .ok_or_else(|| DetectorsError::not_found("REVIEW_ITEM_NOT_FOUND"))?;
        item.decision = req.input.decision;
        item.decision_reason = Some(reason);
        item.decided_by = Some(ctx.subject_id.to_owned());
        item.version = item.version.saturating_add(1);
        item.updated_at_ms = now_ms;
        item.version
    };

    let mut subject_allowlisted = false;
    if add_subject_exception {
        if let Some(policy) = detectors.anti_spam_policies.get_mut(&item_resource_id) {
            if policy.tenant_id == tenant_id {
                if !policy
                    .subject_allowlist
                    .iter()
                    .any(|existing_sub| existing_sub == &item_subject_id)
                {
                    policy.subject_allowlist.push(item_subject_id.clone());
                }
                policy.version = policy.version.saturating_add(1);
                policy.updated_at_secs = ctx.now_secs;
                subject_allowlisted = true;
            }
        }
    }

    detectors.version = detectors.version.saturating_add(1);
    let new_state_version = detectors.version;

    push_audit_entry(
        detectors,
        ctx,
        &tenant_id,
        &item_resource_id,
        CMD_REVIEW_DECIDE,
        &req.input.review_item_id,
        req.input.decision.as_str(),
        format!(
            "Review item {} decided {} (allowlisted={})",
            req.input.review_item_id,
            req.input.decision.as_str(),
            subject_allowlisted
        ),
    );
    let _receipt_id = record_commit_receipt(
        detectors,
        CMD_REVIEW_DECIDE,
        ctx,
        &tenant_id,
        &req.input.review_item_id,
        new_state_version,
    );

    let result = json!({
        "review_item_id": req.input.review_item_id,
        "decision": req.input.decision.as_str(),
        "version": item_version,
        "subject_allowlisted": subject_allowlisted,
        "state_version": new_state_version,
    });

    store_idempotency(
        detectors,
        CMD_REVIEW_DECIDE,
        ctx.subject_id,
        effective_idem_key,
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core_ops::{
            browser_session::ensure_synthetic_dev25_fixtures,
            detectors::model::{DEV35_SEED_TS_SECS, POLICY_ALPHA_PROFANITY_EN_ID, POLICY_ALPHA_PROFANITY_RU_ID, POLICY_ALPHA_SPAM_ID},
            entry::model::{RESOURCE_ALPHA_PRIMARY, RESOURCE_BETA_PRIMARY},
        },
        mfa::MfaState,
    };

    fn seeded_mfa() -> MfaState {
        let mut state = MfaState::default();
        let _ = ensure_synthetic_dev25_fixtures(&mut state);
        state
    }

    fn make_ctx(
        subject_id: &'static str,
        locale: &'static str,
        now_secs: i64,
    ) -> DetectorsContext<'static> {
        DetectorsContext {
            subject_id,
            session_id: "sess-s2-dev35",
            session_purpose: "STANDARD",
            session_expires_at_secs: now_secs + 900,
            audience_bot_id: "bot-dev25-alpha",
            locale,
            correlation_id: "corr-s2-dev35",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }

    #[test]
    fn anti_spam_enforces_allowlist_text_exception_denied_link_dedup_and_review_decide() {
        let mut state = seeded_mfa();
        let now = DEV35_SEED_TS_SECS + 60;
        let now_ms = now * 1_000;
        let owner_ctx = make_ctx("subj-dev25-owner", "en", now);
        let mod_ctx = make_ctx("subj-dev25-mod", "en", now);

        // 1. Allowlisted subject -> NO_MATCH (SUBJECT_ALLOWLIST) even with denied link.
        let allow_req = json!({
            "request_id": "req-spam-allow",
            "idempotency_key": "idem-spam-allow",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "policy_kind": "ANTI_SPAM",
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "subject_id": "subj-alpha-trusted",
                "event_id": "evt-spam-allow-1",
                "message_text": "Check http://promo-spam.invalid now",
                "has_link": true,
                "now_ms": now_ms
            }
        });
        let allow_out = handle_rule_evaluate(
            &state.authority,
            &state.entry,
            &mut state.detectors,
            &owner_ctx,
            &allow_req,
        )
        .expect("allowlist evaluation succeeds");
        assert_eq!(allow_out.envelope["result"]["state"], "NO_MATCH");
        assert_eq!(
            allow_out.envelope["result"]["exemption_reason"],
            "SUBJECT_ALLOWLIST"
        );
        assert!(allow_out.envelope["result"]["review_item_id"].is_null());

        // 2. Explicit text exception -> NO_MATCH (TEXT_EXCEPTION).
        let exc_req = json!({
            "request_id": "req-spam-exc",
            "idempotency_key": "idem-spam-exc",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "policy_kind": "ANTI_SPAM",
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "subject_id": "subj-user-42",
                "event_id": "evt-spam-exc-1",
                "message_text": "Read docs.genezis.example/guide and promo-spam.invalid",
                "has_link": true,
                "now_ms": now_ms + 1_000
            }
        });
        let exc_out = handle_rule_evaluate(
            &state.authority,
            &state.entry,
            &mut state.detectors,
            &owner_ctx,
            &exc_req,
        )
        .expect("text exception evaluation succeeds");
        assert_eq!(exc_out.envelope["result"]["state"], "NO_MATCH");
        assert_eq!(
            exc_out.envelope["result"]["exemption_reason"],
            "TEXT_EXCEPTION"
        );
        assert!(exc_out.envelope["result"]["review_item_id"].is_null());

        // 3. Denied link -> MATCH + ONE REVIEW item (never auto-ban).
        let match_req = json!({
            "request_id": "req-spam-match",
            "idempotency_key": "idem-spam-match",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "policy_kind": "ANTI_SPAM",
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "subject_id": "subj-user-99",
                "event_id": "evt-spam-match-1",
                "message_text": "Visit http://promo-spam.invalid/free",
                "has_link": true,
                "now_ms": now_ms + 2_000
            }
        });
        let match_out = handle_rule_evaluate(
            &state.authority,
            &state.entry,
            &mut state.detectors,
            &mod_ctx,
            &match_req,
        )
        .expect("denied link evaluation succeeds");
        assert!(match_out.mutated);
        let match_res = &match_out.envelope["result"];
        assert_eq!(match_res["state"], "MATCH");
        assert_eq!(match_res["matched_rule_id"], POLICY_ALPHA_SPAM_ID);
        assert_eq!(match_res["matched_token_or_domain"], "promo-spam.invalid");
        assert_eq!(match_res["action_intent"], "REVIEW");
        let review_id = match_res["review_item_id"]
            .as_str()
            .expect("review_item_id")
            .to_owned();
        assert_eq!(state.detectors.review_items.len(), 1);

        // 4. Retry with same idempotency_key AND retry with different key + same event_id -> 0 duplicate reviews.
        let replay = handle_rule_evaluate(
            &state.authority,
            &state.entry,
            &mut state.detectors,
            &mod_ctx,
            &match_req,
        )
        .expect("idempotency replay succeeds");
        assert!(!replay.mutated);
        assert_eq!(replay.envelope["result"]["review_item_id"], review_id);
        assert_eq!(state.detectors.review_items.len(), 1);

        let mut dup_event_req = match_req.clone();
        dup_event_req["idempotency_key"] = json!("idem-spam-match-retry-2");
        let dup_event_out = handle_rule_evaluate(
            &state.authority,
            &state.entry,
            &mut state.detectors,
            &mod_ctx,
            &dup_event_req,
        )
        .expect("event_id dedup succeeds");
        assert!(!dup_event_out.mutated);
        assert_eq!(dup_event_out.envelope["result"]["review_item_id"], review_id);
        assert_eq!(state.detectors.review_items.len(), 1);

        // 5. Moderator CANNOT pass add_subject_exception=true -> 403 FORBIDDEN.
        let current_ver = state.detectors.version;
        let mod_exc_req = json!({
            "request_id": "req-rev-mod-exc",
            "idempotency_key": "idem-rev-mod-exc",
            "expected_version": current_ver,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "review_item_id": review_id,
                "decision": "FALSE_POSITIVE",
                "reason": "Moderator attempting allowlist addition",
                "add_subject_exception": true
            }
        });
        let mod_exc_err = handle_review_decide(
            &state.authority,
            &mut state.detectors,
            &mod_ctx,
            &mod_exc_req,
        )
        .expect_err("mod cannot add subject exception");
        assert_eq!(mod_exc_err.status, 403);
        assert_eq!(mod_exc_err.code, "FORBIDDEN");

        // 6. Owner decides FALSE_POSITIVE with add_subject_exception=true -> subject allowlisted.
        let owner_decide_req = json!({
            "request_id": "req-rev-owner-fp",
            "idempotency_key": "idem-rev-owner-fp",
            "expected_version": current_ver,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "review_item_id": review_id,
                "decision": "FALSE_POSITIVE",
                "reason": "Verified partner link exception",
                "add_subject_exception": true
            }
        });
        let decide_out = handle_review_decide(
            &state.authority,
            &mut state.detectors,
            &owner_ctx,
            &owner_decide_req,
        )
        .expect("owner review decide succeeds");
        assert!(decide_out.mutated);
        assert_eq!(decide_out.envelope["result"]["decision"], "FALSE_POSITIVE");
        assert_eq!(decide_out.envelope["result"]["subject_allowlisted"], true);
        assert!(
            state.detectors.anti_spam_policies[RESOURCE_ALPHA_PRIMARY]
                .subject_allowlist
                .iter()
                .any(|s| s == "subj-user-99")
        );

        // 7. Subsequent message from newly allowlisted subj-user-99 -> NO_MATCH (SUBJECT_ALLOWLIST).
        let after_req = json!({
            "request_id": "req-spam-after-allow",
            "idempotency_key": "idem-spam-after-allow",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "policy_kind": "ANTI_SPAM",
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "subject_id": "subj-user-99",
                "event_id": "evt-spam-after-allow-2",
                "message_text": "promo-spam.invalid",
                "has_link": true,
                "now_ms": now_ms + 5_000
            }
        });
        let after_out = handle_rule_evaluate(
            &state.authority,
            &state.entry,
            &mut state.detectors,
            &owner_ctx,
            &after_req,
        )
        .expect("post-allowlist eval succeeds");
        assert_eq!(after_out.envelope["result"]["state"], "NO_MATCH");
        assert_eq!(
            after_out.envelope["result"]["exemption_reason"],
            "SUBJECT_ALLOWLIST"
        );
    }

    #[test]
    fn anti_profanity_isolates_ru_en_policy_tokens_from_ui_locale_and_honors_quoted_context() {
        let mut state = seeded_mfa();
        let now = DEV35_SEED_TS_SECS + 120;
        let now_ms = now * 1_000;
        // UI locale is "en", but policy_locale="RU" MUST still match raw RU token verbatim!
        let en_ui_ctx = make_ctx("subj-dev25-owner", "en", now);
        let ru_token = state.detectors.anti_profanity_policies
            [&DetectorsState::profanity_key(RESOURCE_ALPHA_PRIMARY, PolicyLocale::Ru)]
        .prohibited_tokens[0]
            .clone();

        // 1. Raw RU token matches under RU policy even when UI locale is EN.
        let ru_match_req = json!({
            "request_id": "req-prof-ru-match",
            "idempotency_key": "idem-prof-ru-match",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "policy_kind": "ANTI_PROFANITY",
                "policy_locale": "RU",
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "subject_id": "subj-prof-1",
                "event_id": "evt-prof-ru-1",
                "message_text": format!("message containing {ru_token} unquoted"),
                "now_ms": now_ms
            }
        });
        let ru_out = handle_rule_evaluate(
            &state.authority,
            &state.entry,
            &mut state.detectors,
            &en_ui_ctx,
            &ru_match_req,
        )
        .expect("RU profanity match succeeds under EN UI");
        assert_eq!(ru_out.envelope["result"]["state"], "MATCH");
        assert_eq!(
            ru_out.envelope["result"]["matched_rule_id"],
            POLICY_ALPHA_PROFANITY_RU_ID
        );
        assert_eq!(ru_out.envelope["result"]["policy_locale"], "RU");
        assert_eq!(ru_out.envelope["result"]["matched_token_or_domain"], ru_token);
        assert_eq!(ru_out.envelope["result"]["action_intent"], "REVIEW");
        assert!(ru_out.envelope["result"]["review_item_id"].is_string());

        // 2. Same RU token does NOT match EN policy (strict locale isolation).
        let en_miss_req = json!({
            "request_id": "req-prof-en-miss",
            "idempotency_key": "idem-prof-en-miss",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "policy_kind": "ANTI_PROFANITY",
                "policy_locale": "EN",
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "subject_id": "subj-prof-1",
                "event_id": "evt-prof-en-miss-1",
                "message_text": format!("message containing {ru_token} unquoted"),
                "now_ms": now_ms + 1_000
            }
        });
        let en_miss_out = handle_rule_evaluate(
            &state.authority,
            &state.entry,
            &mut state.detectors,
            &en_ui_ctx,
            &en_miss_req,
        )
        .expect("EN policy ignores RU token");
        assert_eq!(en_miss_out.envelope["result"]["state"], "NO_MATCH");
        assert_eq!(
            en_miss_out.envelope["result"]["matched_rule_id"],
            POLICY_ALPHA_PROFANITY_EN_ID
        );

        // 3. Quoted RU token -> NO_MATCH (QUOTED_CONTEXT_EXEMPT).
        let quoted_req = json!({
            "request_id": "req-prof-quoted",
            "idempotency_key": "idem-prof-quoted",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "policy_kind": "ANTI_PROFANITY",
                "policy_locale": "RU",
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "subject_id": "subj-prof-1",
                "event_id": "evt-prof-quoted-1",
                "message_text": format!("Discussing \"{ru_token}\" in moderation rules"),
                "now_ms": now_ms + 2_000
            }
        });
        let quoted_out = handle_rule_evaluate(
            &state.authority,
            &state.entry,
            &mut state.detectors,
            &en_ui_ctx,
            &quoted_req,
        )
        .expect("quoted context exempt succeeds");
        assert_eq!(quoted_out.envelope["result"]["state"], "NO_MATCH");
        assert_eq!(
            quoted_out.envelope["result"]["exemption_reason"],
            "QUOTED_CONTEXT_EXEMPT"
        );
        assert!(quoted_out.envelope["result"]["review_item_id"].is_null());

        // 4. EN token matches under EN policy even when UI locale is RU.
        let ru_ui_ctx = make_ctx("subj-dev25-owner", "ru", now);
        let en_match_req = json!({
            "request_id": "req-prof-en-match",
            "idempotency_key": "idem-prof-en-match",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "policy_kind": "ANTI_PROFANITY",
                "policy_locale": "EN",
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "subject_id": "subj-prof-2",
                "event_id": "evt-prof-en-match-1",
                "message_text": "Plain text badword_synth message",
                "now_ms": now_ms + 3_000
            }
        });
        let en_match_out = handle_rule_evaluate(
            &state.authority,
            &state.entry,
            &mut state.detectors,
            &ru_ui_ctx,
            &en_match_req,
        )
        .expect("EN token matches EN policy under RU UI");
        assert_eq!(en_match_out.envelope["result"]["state"], "MATCH");
        assert_eq!(
            en_match_out.envelope["result"]["matched_token_or_domain"],
            "badword_synth"
        );
    }

    #[test]
    fn policy_update_enforces_cas_409_rbac_403_and_tenant_isolation_404() {
        let mut state = seeded_mfa();
        let now = DEV35_SEED_TS_SECS + 180;
        let owner_ctx = make_ctx("subj-dev25-owner", "en", now);
        let mod_ctx = make_ctx("subj-dev25-mod", "en", now);
        let foreign_ctx = make_ctx("subj-dev25-foreign", "en", now);

        let update_req = json!({
            "request_id": "req-pol-upd-1",
            "idempotency_key": "idem-pol-upd-1",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "policy_kind": "ANTI_SPAM",
                "add_text_exception": "help.genezis.example",
                "add_denied_token": "phish-bad.invalid"
            }
        });

        // 1. Moderator lacks DetectorsPolicyManage -> 403 FORBIDDEN.
        let mod_err = handle_policy_update(
            &state.authority,
            &state.entry,
            &mut state.detectors,
            &mod_ctx,
            &update_req,
        )
        .expect_err("mod cannot update policy");
        assert_eq!(mod_err.status, 403);
        assert_eq!(mod_err.code, "FORBIDDEN");

        // 2. Foreign owner (proj-beta) targeting proj-alpha -> 404 NOT_FOUND.
        let foreign_err = handle_policy_update(
            &state.authority,
            &state.entry,
            &mut state.detectors,
            &foreign_ctx,
            &update_req,
        )
        .expect_err("foreign tenant must receive 404");
        assert_eq!(foreign_err.status, 404);
        assert_eq!(foreign_err.code, "NOT_FOUND");

        // 3. Cross-tenant resource probe (res-beta-1 under proj-alpha) -> 404 NOT_FOUND.
        let mut cross_req = update_req.clone();
        cross_req["input"]["resource_id"] = json!(RESOURCE_BETA_PRIMARY);
        let cross_err = handle_policy_update(
            &state.authority,
            &state.entry,
            &mut state.detectors,
            &owner_ctx,
            &cross_req,
        )
        .expect_err("foreign resource must receive 404");
        assert_eq!(cross_err.status, 404);
        assert_eq!(cross_err.code, "NOT_FOUND");

        // 4. Owner updates policy cleanly (state_version 1 -> 2, policy version 1 -> 2).
        let upd_out = handle_policy_update(
            &state.authority,
            &state.entry,
            &mut state.detectors,
            &owner_ctx,
            &update_req,
        )
        .expect("owner updates anti-spam policy");
        assert!(upd_out.mutated);
        assert_eq!(upd_out.envelope["result"]["policy_id"], POLICY_ALPHA_SPAM_ID);
        assert_eq!(upd_out.envelope["result"]["version"], 2);
        assert_eq!(upd_out.envelope["result"]["state_version"], 2);

        // 5. Stale CAS (expected_version 1 != current 2) -> 409 VERSION_CONFLICT.
        let mut stale_req = update_req.clone();
        stale_req["idempotency_key"] = json!("idem-pol-upd-stale");
        let cas_err = handle_policy_update(
            &state.authority,
            &state.entry,
            &mut state.detectors,
            &owner_ctx,
            &stale_req,
        )
        .expect_err("stale CAS must return 409");
        assert_eq!(cas_err.status, 409);
        assert_eq!(cas_err.code, "VERSION_CONFLICT");
    }
}
