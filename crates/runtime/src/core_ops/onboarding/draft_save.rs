//! DEV-27 Wave 2 (S6): Onboarding Durable Draft Save & Sliding 7d Expiry
//! (`CR-04.onboarding.draft.save.v1`).
//!
//! Security & consistency invariants:
//! - Strictly tenant-scoped, owner-checked (`submission.subject_id == ctx.subject_id`),
//!   and role-free capability-gated (`OnboardingCapability::SubmissionSelf`).
//! - Idempotency checked BEFORE mutating: identical replay returns the stored original
//!   ACK (`version`, `last_activity_at`, `expires_at`) without extending expiry or
//!   mutating state; mismatched payload returns `409 IDEMPOTENCY_CONFLICT`.
//! - Validates `answer` strictly against the submission's FROZEN `(form_id, form_version)`
//!   record via `model::validate_source_answer` (NFC+trim, blank -> `None`, `1..=120`
//!   scalars on `OTHER` only, forbidden on `KNOWN`/`UNKNOWN`, HTML/control rejected).
//! - Uses caller-supplied `ctx.now_secs` only; zero ambient clock calls.
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains).

use super::{
    OnboardingContext, OnboardingOutcome, SecurityReferencesInput, WireScopeSelector,
    check_idempotency, ensure_not_bootstrap, format_utc_rfc3339, push_audit_event, push_event,
    record_commit_receipt, sha256_payload_hex, store_idempotency, wrap_ok,
    model::{
        DEFAULT_SUBMISSION_TTL_SECS, OnboardingCapability, OnboardingError, OnboardingState,
        SourceAnswer, SubmissionState, has_capability, is_valid_opaque_id, validate_source_answer,
    },
};
use serde::Deserialize;
use serde_json::{Value, json};

const COMMAND_ID: &str = "CR-04.onboarding.draft.save.v1";
const AUDIT_OPERATION: &str = "dev27.onboarding.draft.save.v1";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct OnboardingDraftSaveInput {
    submission_id: String,
    form_version: u64,
    #[serde(default)]
    answer: Option<SourceAnswer>,
    accepted_rules: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct OnboardingDraftSaveRequest {
    request_id: String,
    scope: WireScopeSelector,
    input: OnboardingDraftSaveInput,
    idempotency_key: String,
    expected_version: u64,
    #[serde(default)]
    security_references: Option<SecurityReferencesInput>,
}

/// Handles `CR-04.onboarding.draft.save.v1`:
/// owner-checked, capability-gated, CAS-guarded durable draft save with sliding
/// `expires_at = now + 7d` (`DEFAULT_SUBMISSION_TTL_SECS`).
pub fn handle_onboarding_draft_save(
    onboarding: &mut OnboardingState,
    ctx: &mut OnboardingContext<'_>,
    req_val: &Value,
) -> Result<OnboardingOutcome, OnboardingError> {
    ensure_not_bootstrap(ctx)?;

    let req: OnboardingDraftSaveRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| OnboardingError::invalid_request("INVALID_ONBOARDING_DRAFT_SAVE_REQUEST"))?;
    let _ = &req.security_references;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(OnboardingError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.idempotency_key) {
        return Err(OnboardingError::invalid_request_field(
            "IDEMPOTENCY_KEY_INVALID",
            "idempotency_key",
            "FORMAT",
        ));
    }
    if req.expected_version < 1 {
        return Err(OnboardingError::invalid_request_field(
            "EXPECTED_VERSION_INVALID",
            "expected_version",
            "RANGE",
        ));
    }
    if !is_valid_opaque_id(&req.input.submission_id) {
        return Err(OnboardingError::invalid_request_field(
            "SUBMISSION_ID_INVALID",
            "input.submission_id",
            "FORMAT",
        ));
    }
    if req.input.form_version < 1 {
        return Err(OnboardingError::invalid_request_field(
            "FORM_VERSION_INVALID",
            "input.form_version",
            "RANGE",
        ));
    }

    let (tenant_id, _scope_resource_id) = req.scope.require_tenant_scope()?;

    let existing = onboarding
        .submissions
        .get(&req.input.submission_id)
        .ok_or(OnboardingError::not_found("SUBMISSION_NOT_FOUND"))?;

    if existing.tenant_id != tenant_id {
        return Err(OnboardingError::not_found("SUBMISSION_NOT_FOUND"));
    }
    if let Some(ref scope_comm) = req.scope.community_id {
        if scope_comm != &existing.community_id {
            return Err(OnboardingError::not_found("SUBMISSION_NOT_FOUND"));
        }
    }
    if existing.subject_id != ctx.subject_id {
        return Err(OnboardingError::forbidden("SUBMISSION_OWNER_MISMATCH"));
    }

    let community_id = existing.community_id.clone();
    if !has_capability(
        onboarding,
        ctx.subject_id,
        &tenant_id,
        &community_id,
        OnboardingCapability::SubmissionSelf,
    ) {
        return Err(OnboardingError::forbidden("SUBMISSION_SELF_FORBIDDEN"));
    }

    // Check idempotency BEFORE expiry/CAS checks and BEFORE mutating so identical
    // replays return the stored original ACK without renewing `expires_at` or
    // colliding with the bumped submission version.
    let payload_for_idem = json!({
        "tenant_id": tenant_id,
        "expected_version": req.expected_version,
        "submission_id": req.input.submission_id,
        "form_version": req.input.form_version,
        "answer": req.input.answer,
        "accepted_rules": req.input.accepted_rules,
    });
    let payload_sha = sha256_payload_hex(COMMAND_ID, &payload_for_idem);
    if let Some(stored) = check_idempotency(
        onboarding,
        COMMAND_ID,
        ctx.subject_id,
        &req.idempotency_key,
        &payload_sha,
    )? {
        return Ok(OnboardingOutcome::read_only(wrap_ok(
            &req.request_id,
            stored,
            ctx.correlation_id,
        )));
    }

    // Re-borrow immutable snapshot for state, expiry, version, and frozen-form checks.
    let sub_snapshot = onboarding
        .submissions
        .get(&req.input.submission_id)
        .ok_or(OnboardingError::not_found("SUBMISSION_NOT_FOUND"))?;

    match sub_snapshot.state {
        SubmissionState::InProgress => {
            if ctx.now_secs >= sub_snapshot.expires_at_secs {
                return Err(OnboardingError::invalid_state("SUBMISSION_EXPIRED"));
            }
        }
        SubmissionState::Submitted => {
            return Err(OnboardingError::invalid_state(
                "SUBMISSION_ALREADY_SUBMITTED",
            ));
        }
        SubmissionState::Expired => {
            return Err(OnboardingError::invalid_state("SUBMISSION_EXPIRED"));
        }
    }

    if req.input.form_version != sub_snapshot.form_version {
        return Err(OnboardingError::version_conflict("FORM_VERSION_MISMATCH"));
    }
    if req.expected_version != sub_snapshot.version {
        return Err(OnboardingError::version_conflict(
            "SUBMISSION_VERSION_CONFLICT",
        ));
    }

    let frozen_form_id = sub_snapshot.form_id.clone();
    let frozen_form_version = sub_snapshot.form_version;

    let validated_answer = match req.input.answer.as_ref() {
        Some(raw_answer) => {
            let form_ver = onboarding
                .get_form_version(&frozen_form_id, frozen_form_version)
                .ok_or(OnboardingError::not_found("FROZEN_FORM_VERSION_NOT_FOUND"))?;
            Some(validate_source_answer(raw_answer, &form_ver.choices)?)
        }
        None => None,
    };

    let submission_id = req.input.submission_id.clone();
    let new_expires_at_secs = ctx.now_secs.saturating_add(DEFAULT_SUBMISSION_TTL_SECS);
    let new_version = {
        let sub_mut = onboarding
            .submissions
            .get_mut(&submission_id)
            .ok_or(OnboardingError::not_found("SUBMISSION_NOT_FOUND"))?;
        sub_mut.version = sub_mut.version.saturating_add(1);
        sub_mut.answer = validated_answer;
        sub_mut.accepted_rules = req.input.accepted_rules;
        sub_mut.rules_accepted_at_secs = if req.input.accepted_rules {
            Some(ctx.now_secs)
        } else {
            None
        };
        sub_mut.last_activity_at_secs = ctx.now_secs;
        sub_mut.expires_at_secs = new_expires_at_secs;
        sub_mut.version
    };

    let last_activity_at = format_utc_rfc3339(ctx.now_secs);
    let expires_at = format_utc_rfc3339(new_expires_at_secs);
    let result = json!({
        "submission_id": submission_id,
        "version": new_version,
        "state": "IN_PROGRESS",
        "last_activity_at": last_activity_at,
        "expires_at": expires_at,
    });

    store_idempotency(
        onboarding,
        COMMAND_ID,
        ctx.subject_id,
        &req.idempotency_key,
        payload_sha,
        result.clone(),
        ctx.now_secs,
    );
    record_commit_receipt(
        onboarding,
        COMMAND_ID,
        ctx,
        &tenant_id,
        &submission_id,
        new_version,
    );
    push_audit_event(
        onboarding,
        ctx,
        AUDIT_OPERATION,
        &tenant_id,
        &submission_id,
        "COMMITTED",
    );
    push_event(
        onboarding,
        COMMAND_ID,
        &tenant_id,
        &community_id,
        &submission_id,
        ctx,
        result.clone(),
    );

    Ok(OnboardingOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core_ops::onboarding::model::{
        ChoiceKind, DEV27_SEED_TS_SECS, FormChoiceRecord, FormVersionRecord, FormVersionState,
        LocalizedText, OnboardingSubmissionRecord, SUBJECT_APPLICANT_2,
        ensure_synthetic_dev27_fixtures, serialize_form_text,
    };

    fn seeded_state_with_submission(
        state: SubmissionState,
        created_at: i64,
        expires_at: i64,
    ) -> OnboardingState {
        let mut mfa = crate::mfa::MfaState::default();
        ensure_synthetic_dev27_fixtures(&mut mfa);
        let mut ob = mfa.onboarding;
        ob.submissions.insert(
            "sub-alpha-1".to_owned(),
            OnboardingSubmissionRecord {
                submission_id: "sub-alpha-1".to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                subject_id: "subj-dev25-applicant".to_owned(),
                form_id: "form-alpha-v1".to_owned(),
                form_version: 1,
                rules_version: 1,
                entry_generation: 1,
                state,
                version: 1,
                answer: None,
                accepted_rules: false,
                rules_accepted_at_secs: None,
                initial_space_policy_id: "isp-alpha".to_owned(),
                initial_space_policy_revision: 1,
                expiry_reason: None,
                created_at_secs: created_at,
                last_activity_at_secs: created_at,
                expires_at_secs: expires_at,
                submitted_at_secs: if state == SubmissionState::Submitted {
                    Some(created_at + 10)
                } else {
                    None
                },
            },
        );
        ob
    }

    fn make_ctx(subject_id: &'static str, now_secs: i64) -> OnboardingContext<'static> {
        OnboardingContext {
            subject_id,
            provider_subject: "92504",
            audience_bot_id: "bot-dev25-alpha",
            session_id: "sess-draft-test",
            session_purpose: "STANDARD",
            session_expires_at_secs: now_secs + 3600,
            locale: "ru",
            correlation_id: "corr-draft-test",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
            audit_events: Vec::new(),
        }
    }

    #[test]
    fn valid_draft_save_updates_answer_rules_version_and_sliding_expiry() {
        let t0 = DEV27_SEED_TS_SECS;
        let t1 = t0 + 120;
        let mut ob = seeded_state_with_submission(
            SubmissionState::InProgress,
            t0,
            t0 + DEFAULT_SUBMISSION_TTL_SECS,
        );
        let mut ctx = make_ctx("subj-dev25-applicant", t1);

        let req = json!({
            "request_id": "req-1",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "idempotency_key": "idem-save-1",
            "expected_version": 1,
            "input": {
                "submission_id": "sub-alpha-1",
                "form_version": 1,
                "answer": {
                    "choice_id": "ch-other",
                    "other_text": "  Поисковик и\u{0306}з сети  "
                },
                "accepted_rules": true
            }
        });

        let out = handle_onboarding_draft_save(&mut ob, &mut ctx, &req)
            .expect("valid draft save must succeed");
        assert!(out.mutated);
        assert_eq!(out.envelope["result"]["submission_id"], "sub-alpha-1");
        assert_eq!(out.envelope["result"]["version"], 2);
        assert_eq!(out.envelope["result"]["state"], "IN_PROGRESS");
        assert_eq!(
            out.envelope["result"]["last_activity_at"],
            format_utc_rfc3339(t1)
        );
        assert_eq!(
            out.envelope["result"]["expires_at"],
            format_utc_rfc3339(t1 + DEFAULT_SUBMISSION_TTL_SECS)
        );

        let saved = &ob.submissions["sub-alpha-1"];
        assert_eq!(saved.version, 2);
        assert!(saved.accepted_rules);
        assert_eq!(saved.rules_accepted_at_secs, Some(t1));
        assert_eq!(saved.last_activity_at_secs, t1);
        assert_eq!(saved.expires_at_secs, t1 + DEFAULT_SUBMISSION_TTL_SECS);
        let ans = saved.answer.as_ref().expect("answer stored");
        assert_eq!(ans.choice_id, "ch-other");
        assert_eq!(ans.other_text.as_deref(), Some("Поисковик йз сети"));
        assert_eq!(ob.commit_receipts.len(), 1);
        assert_eq!(ob.audit_events.len(), 1);
        assert_eq!(ob.audit_events[0].command_id, AUDIT_OPERATION);
        assert_eq!(ob.events.len(), 1);
        assert_eq!(ctx.audit_events.len(), 1);
    }

    #[test]
    fn other_text_bounds_blank_normalization_and_known_unknown_rejection() {
        let t0 = DEV27_SEED_TS_SECS;
        let mut ob = seeded_state_with_submission(
            SubmissionState::InProgress,
            t0,
            t0 + DEFAULT_SUBMISSION_TTL_SECS,
        );
        let mut ctx = make_ctx("subj-dev25-applicant", t0 + 30);

        // Blank other_text on OTHER normalizes to None
        let req_blank = json!({
            "request_id": "req-blank",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "idempotency_key": "idem-blank",
            "expected_version": 1,
            "input": {
                "submission_id": "sub-alpha-1",
                "form_version": 1,
                "answer": { "choice_id": "ch-other", "other_text": "   \n  " },
                "accepted_rules": false
            }
        });
        let out_blank =
            handle_onboarding_draft_save(&mut ob, &mut ctx, &req_blank).expect("blank normalizes");
        assert_eq!(out_blank.envelope["result"]["version"], 2);
        assert!(
            ob.submissions["sub-alpha-1"]
                .answer
                .as_ref()
                .expect("ans")
                .other_text
                .is_none()
        );

        // Exact 120 scalars on OTHER succeeds
        let exact_120 = "я".repeat(120);
        let req_120 = json!({
            "request_id": "req-120",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "idempotency_key": "idem-120",
            "expected_version": 2,
            "input": {
                "submission_id": "sub-alpha-1",
                "form_version": 1,
                "answer": { "choice_id": "ch-other", "other_text": exact_120 },
                "accepted_rules": false
            }
        });
        handle_onboarding_draft_save(&mut ob, &mut ctx, &req_120).expect("120 scalars allowed");
        assert_eq!(ob.submissions["sub-alpha-1"].version, 3);

        // 121 scalars rejected
        let over_120 = "я".repeat(121);
        let req_121 = json!({
            "request_id": "req-121",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "idempotency_key": "idem-121",
            "expected_version": 3,
            "input": {
                "submission_id": "sub-alpha-1",
                "form_version": 1,
                "answer": { "choice_id": "ch-other", "other_text": over_120 },
                "accepted_rules": false
            }
        });
        let err_121 = handle_onboarding_draft_save(&mut ob, &mut ctx, &req_121)
            .expect_err("121 scalars must fail");
        assert_eq!(err_121.status, 400);
        assert_eq!(err_121.detail_code, "OTHER_TEXT_TOO_LONG");

        // KNOWN with non-empty other_text rejected
        let req_known = json!({
            "request_id": "req-known-bad",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "idempotency_key": "idem-known-bad",
            "expected_version": 3,
            "input": {
                "submission_id": "sub-alpha-1",
                "form_version": 1,
                "answer": { "choice_id": "ch-telegram-channel", "other_text": "not allowed" },
                "accepted_rules": false
            }
        });
        let err_known = handle_onboarding_draft_save(&mut ob, &mut ctx, &req_known)
            .expect_err("other_text forbidden on KNOWN");
        assert_eq!(err_known.status, 400);
        assert_eq!(err_known.detail_code, "OTHER_TEXT_FORBIDDEN_FOR_KIND");

        // UNKNOWN with non-empty other_text rejected
        let req_unknown = json!({
            "request_id": "req-unknown-bad",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "idempotency_key": "idem-unknown-bad",
            "expected_version": 3,
            "input": {
                "submission_id": "sub-alpha-1",
                "form_version": 1,
                "answer": { "choice_id": "ch-unknown", "other_text": "also forbidden" },
                "accepted_rules": false
            }
        });
        let err_unknown = handle_onboarding_draft_save(&mut ob, &mut ctx, &req_unknown)
            .expect_err("other_text forbidden on UNKNOWN");
        assert_eq!(err_unknown.status, 400);
        assert_eq!(err_unknown.detail_code, "OTHER_TEXT_FORBIDDEN_FOR_KIND");

        // HTML tags rejected
        let req_html = json!({
            "request_id": "req-html",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "idempotency_key": "idem-html",
            "expected_version": 3,
            "input": {
                "submission_id": "sub-alpha-1",
                "form_version": 1,
                "answer": { "choice_id": "ch-other", "other_text": "<script>x</script>" },
                "accepted_rules": false
            }
        });
        let err_html = handle_onboarding_draft_save(&mut ob, &mut ctx, &req_html)
            .expect_err("HTML must be rejected");
        assert_eq!(err_html.status, 400);
        assert_eq!(err_html.detail_code, "OTHER_TEXT_FORBIDDEN_CHARS");
    }

    #[test]
    fn cas_conflict_and_frozen_form_version_enforcement() {
        let t0 = DEV27_SEED_TS_SECS;
        let mut ob = seeded_state_with_submission(
            SubmissionState::InProgress,
            t0,
            t0 + DEFAULT_SUBMISSION_TTL_SECS,
        );

        // Publish a newer v2 form with an extra choice `ch-v2-only` while sub-alpha-1 stays frozen on v1.
        let v2_text = serialize_form_text("H2", "I2", "Q2?", "R2.");
        ob.forms.insert(
            OnboardingState::form_version_key("form-alpha-v1", 2),
            FormVersionRecord {
                form_id: "form-alpha-v1".to_owned(),
                community_id: "comm-alpha".to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                version: 2,
                state: FormVersionState::Published,
                rules_text: v2_text.clone(),
                rules_i18n: LocalizedText {
                    ru: v2_text,
                    en: None,
                },
                choices: vec![
                    FormChoiceRecord {
                        choice_id: "ch-v2-only".to_owned(),
                        label: "Новый вариант".to_owned(),
                        kind: ChoiceKind::Known,
                        label_i18n: None,
                    },
                    FormChoiceRecord {
                        choice_id: "ch-other".to_owned(),
                        label: "Другое".to_owned(),
                        kind: ChoiceKind::Other,
                        label_i18n: None,
                    },
                    FormChoiceRecord {
                        choice_id: "ch-unknown".to_owned(),
                        label: "Неизвестно".to_owned(),
                        kind: ChoiceKind::Unknown,
                        label_i18n: None,
                    },
                ],
                rules_version: Some(1),
                created_at_secs: t0 + 5,
                updated_at_secs: t0 + 5,
                published_at_secs: Some(t0 + 5),
                retired_at_secs: None,
            },
        );

        let mut ctx = make_ctx("subj-dev25-applicant", t0 + 10);

        // Wrong CAS expected_version -> 409 VERSION_CONFLICT
        let req_cas = json!({
            "request_id": "req-cas",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "idempotency_key": "idem-cas",
            "expected_version": 9,
            "input": {
                "submission_id": "sub-alpha-1",
                "form_version": 1,
                "accepted_rules": false
            }
        });
        let err_cas = handle_onboarding_draft_save(&mut ob, &mut ctx, &req_cas)
            .expect_err("stale expected_version must conflict");
        assert_eq!(err_cas.status, 409);
        assert_eq!(err_cas.code, "VERSION_CONFLICT");

        // Wrong form_version (2 instead of frozen 1) -> 409 VERSION_CONFLICT
        let req_fv = json!({
            "request_id": "req-fv",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "idempotency_key": "idem-fv",
            "expected_version": 1,
            "input": {
                "submission_id": "sub-alpha-1",
                "form_version": 2,
                "accepted_rules": false
            }
        });
        let err_fv = handle_onboarding_draft_save(&mut ob, &mut ctx, &req_fv)
            .expect_err("non-frozen form_version must fail");
        assert_eq!(err_fv.status, 409);
        assert_eq!(err_fv.code, "VERSION_CONFLICT");

        // Choice from v2 cannot be saved against v1 frozen submission
        let req_v2_choice = json!({
            "request_id": "req-v2-choice",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "idempotency_key": "idem-v2-choice",
            "expected_version": 1,
            "input": {
                "submission_id": "sub-alpha-1",
                "form_version": 1,
                "answer": { "choice_id": "ch-v2-only" },
                "accepted_rules": false
            }
        });
        let err_v2 = handle_onboarding_draft_save(&mut ob, &mut ctx, &req_v2_choice)
            .expect_err("v2-only choice must fail against v1 frozen form");
        assert_eq!(err_v2.status, 400);
        assert_eq!(err_v2.detail_code, "ANSWER_CHOICE_NOT_FOUND");
    }

    #[test]
    fn idempotent_replay_does_not_extend_expiry_and_payload_mismatch_conflicts() {
        let t0 = DEV27_SEED_TS_SECS;
        let t1 = t0 + 100;
        let t2 = t0 + 5000;
        let mut ob = seeded_state_with_submission(
            SubmissionState::InProgress,
            t0,
            t0 + DEFAULT_SUBMISSION_TTL_SECS,
        );

        let req = json!({
            "request_id": "req-idem-1",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "idempotency_key": "idem-replay-key",
            "expected_version": 1,
            "input": {
                "submission_id": "sub-alpha-1",
                "form_version": 1,
                "answer": { "choice_id": "ch-telegram-channel" },
                "accepted_rules": false
            }
        });

        let mut ctx1 = make_ctx("subj-dev25-applicant", t1);
        let first = handle_onboarding_draft_save(&mut ob, &mut ctx1, &req)
            .expect("initial save succeeds");
        assert!(first.mutated);
        let orig_expires = ob.submissions["sub-alpha-1"].expires_at_secs;
        assert_eq!(orig_expires, t1 + DEFAULT_SUBMISSION_TTL_SECS);

        // Replay exact same key & payload much later at t2: returns original ACK,
        // mutated == false, and does NOT extend expires_at_secs.
        let mut ctx2 = make_ctx("subj-dev25-applicant", t2);
        let replay = handle_onboarding_draft_save(&mut ob, &mut ctx2, &req)
            .expect("identical replay succeeds");
        assert!(!replay.mutated);
        assert_eq!(replay.envelope["result"], first.envelope["result"]);
        assert_eq!(ob.submissions["sub-alpha-1"].expires_at_secs, orig_expires);
        assert_eq!(ob.submissions["sub-alpha-1"].version, 2);

        // Reuse same idempotency_key with changed payload -> 409 IDEMPOTENCY_CONFLICT
        let req_diff = json!({
            "request_id": "req-idem-2",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "idempotency_key": "idem-replay-key",
            "expected_version": 1,
            "input": {
                "submission_id": "sub-alpha-1",
                "form_version": 1,
                "answer": { "choice_id": "ch-friend-referral" },
                "accepted_rules": true
            }
        });
        let err_conflict = handle_onboarding_draft_save(&mut ob, &mut ctx2, &req_diff)
            .expect_err("different payload must conflict");
        assert_eq!(err_conflict.status, 409);
        assert_eq!(err_conflict.code, "IDEMPOTENCY_CONFLICT");
    }

    #[test]
    fn foreign_owner_and_expired_or_submitted_states_are_rejected() {
        let t0 = DEV27_SEED_TS_SECS;
        let mut ob = seeded_state_with_submission(
            SubmissionState::InProgress,
            t0,
            t0 + DEFAULT_SUBMISSION_TTL_SECS,
        );

        let req = json!({
            "request_id": "req-foreign",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "idempotency_key": "idem-foreign",
            "expected_version": 1,
            "input": {
                "submission_id": "sub-alpha-1",
                "form_version": 1,
                "accepted_rules": true
            }
        });

        // Foreign subject denied with 403 FORBIDDEN
        let mut foreign_ctx = make_ctx(SUBJECT_APPLICANT_2, t0 + 10);
        let err_foreign = handle_onboarding_draft_save(&mut ob, &mut foreign_ctx, &req)
            .expect_err("foreign subject must be rejected");
        assert_eq!(err_foreign.status, 403);
        assert_eq!(err_foreign.detail_code, "SUBMISSION_OWNER_MISMATCH");

        // Expired by clock (now >= expires_at_secs) rejected with 409 INVALID_STATE
        let mut expired_ctx = make_ctx("subj-dev25-applicant", t0 + DEFAULT_SUBMISSION_TTL_SECS);
        let err_exp = handle_onboarding_draft_save(&mut ob, &mut expired_ctx, &req)
            .expect_err("expired submission must be rejected");
        assert_eq!(err_exp.status, 409);
        assert_eq!(err_exp.detail_code, "SUBMISSION_EXPIRED");

        // Already SUBMITTED rejected with 409 INVALID_STATE
        let mut ob_sub = seeded_state_with_submission(
            SubmissionState::Submitted,
            t0,
            t0 + DEFAULT_SUBMISSION_TTL_SECS,
        );
        let mut ctx_ok = make_ctx("subj-dev25-applicant", t0 + 20);
        let err_sub = handle_onboarding_draft_save(&mut ob_sub, &mut ctx_ok, &req)
            .expect_err("submitted attempt must be read-only");
        assert_eq!(err_sub.status, 409);
        assert_eq!(err_sub.detail_code, "SUBMISSION_ALREADY_SUBMITTED");
    }
}
