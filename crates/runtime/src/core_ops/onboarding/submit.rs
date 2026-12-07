//! DEV-27 Wave 2 (S7 ownership): Atomic Source Submission (`INT-ONB-SOURCE-SUBMIT-v1` /
//! `CR-05.source.submit.v1`).
//!
//! Security & transactional invariants:
//! - Strictly rejects `BOOTSTRAP_RESTRICTED` sessions, foreign subjects, and callers lacking
//!   explicit role-free `OnboardingCapability::SubmissionSelf` on `(tenant_id, community_id)`.
//! - Checks idempotency BEFORE mutating: identical replay returns the original committed ACK
//!   without mutating state; mismatched payload returns `409 IDEMPOTENCY_CONFLICT`.
//! - Enforces `accepted_rules == true`, frozen `(form_version, rules_version)`, CAS
//!   `expected_version`, TTL expiry, and frozen `FormVersionRecord` choice/`other_text` rules.
//! - Atomically transitions `OnboardingSubmissionRecord` to `SUBMITTED` and copies the exact
//!   validated `SourceAnswer` into `AttributionTouchRecord::self_report` WITHOUT ever mutating
//!   `observed_invite`, `campaign_id`, `campaign_revision`, `observed_synthetic`, or
//!   `observed_at_secs`.
//! - NEVER creates an `AccessGrant`, `APPROVED` decision, or external Telegram effect.
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains, zero ambient clock calls).

use super::{
    OnboardingContext, OnboardingOutcome, SecurityReferencesInput, WireScopeSelector,
    check_idempotency, ensure_not_bootstrap, fresh_id, push_audit_event, push_event,
    record_commit_receipt, sha256_payload_hex, store_idempotency, wrap_ok,
    model::{
        AttributionTouchHistoryRecord, AttributionTouchRecord, OnboardingCapability,
        OnboardingError, OnboardingState, SourceAnswer, SubmissionState, has_capability,
        is_valid_opaque_id, validate_source_answer,
    },
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const COMMAND_ID: &str = "CR-05.source.submit.v1";
const AUDIT_COMMAND_ID: &str = "dev27.source.submit.v1";
const EVENT_TYPE: &str = "INT-ONB-SOURCE-SUBMIT-v1";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SourceSubmitRequest {
    request_id: String,
    scope: WireScopeSelector,
    input: SourceSubmitInput,
    idempotency_key: String,
    expected_version: u64,
    #[serde(default, rename = "security_references")]
    _security_references: Option<SecurityReferencesInput>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct SourceSubmitInput {
    submission_id: String,
    form_version: u64,
    answer: SourceAnswer,
    rules_version: u64,
    accepted_rules: bool,
}

/// Handles `CR-05.source.submit.v1` (`INT-ONB-SOURCE-SUBMIT-v1`):
/// atomically transitions the caller's own `IN_PROGRESS` onboarding submission to `SUBMITTED`
/// and records the validated `SourceAnswer` into `AttributionTouchRecord::self_report` while
/// strictly preserving all observed attribution fields and creating zero grants or external effects.
pub fn handle_source_submit(
    onboarding: &mut OnboardingState,
    ctx: &mut OnboardingContext<'_>,
    req_val: &Value,
) -> Result<OnboardingOutcome, OnboardingError> {
    ensure_not_bootstrap(ctx)?;

    let req: SourceSubmitRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| OnboardingError::invalid_request("SOURCE_SUBMIT_REQUEST_INVALID"))?;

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
    if req.input.rules_version < 1 {
        return Err(OnboardingError::invalid_request_field(
            "RULES_VERSION_INVALID",
            "input.rules_version",
            "RANGE",
        ));
    }

    let (tenant_id, _resource_id) = req.scope.require_tenant_scope()?;

    if onboarding.is_submission_deleted(&req.input.submission_id) {
        return Err(OnboardingError::not_found("SUBMISSION_DELETED"));
    }

    // Check idempotency BEFORE mutating state or rejecting an already-SUBMITTED replay.
    let payload_digest = sha256_payload_hex(
        COMMAND_ID,
        &json!({
            "tenant_id": tenant_id,
            "expected_version": req.expected_version,
            "input": &req.input,
        }),
    );
    if let Some(stored_result) = check_idempotency(
        onboarding,
        COMMAND_ID,
        ctx.subject_id,
        &req.idempotency_key,
        &payload_digest,
    )? {
        return Ok(OnboardingOutcome::read_only(wrap_ok(
            &req.request_id,
            stored_result,
            ctx.correlation_id,
        )));
    }

    if !req.input.accepted_rules {
        return Err(OnboardingError::invalid_request_field(
            "RULES_ACCEPTANCE_REQUIRED",
            "input.accepted_rules",
            "REQUIRED",
        ));
    }

    let (
        sub_tenant_id,
        community_id,
        sub_subject_id,
        sub_state,
        sub_expires_at_secs,
        sub_form_id,
        sub_form_version,
        sub_rules_version,
        sub_version,
        sub_entry_generation,
    ) = {
        let Some(sub) = onboarding.submissions.get(&req.input.submission_id) else {
            return Err(OnboardingError::not_found("SUBMISSION_NOT_FOUND"));
        };
        (
            sub.tenant_id.clone(),
            sub.community_id.clone(),
            sub.subject_id.clone(),
            sub.state,
            sub.expires_at_secs,
            sub.form_id.clone(),
            sub.form_version,
            sub.rules_version,
            sub.version,
            sub.entry_generation,
        )
    };

    if sub_tenant_id != tenant_id {
        return Err(OnboardingError::not_found("SUBMISSION_NOT_FOUND"));
    }
    if let Some(ref scope_comm) = req.scope.community_id {
        if scope_comm != &community_id {
            return Err(OnboardingError::not_found("SUBMISSION_COMMUNITY_MISMATCH"));
        }
    }

    let Some(comm) = onboarding.communities.get(&community_id) else {
        return Err(OnboardingError::not_found("COMMUNITY_NOT_FOUND"));
    };
    if comm.tenant_id != tenant_id {
        return Err(OnboardingError::not_found("COMMUNITY_TENANT_MISMATCH"));
    }

    if sub_subject_id != ctx.subject_id {
        return Err(OnboardingError::forbidden("SUBMISSION_SUBJECT_MISMATCH"));
    }

    if !has_capability(
        onboarding,
        ctx.subject_id,
        &tenant_id,
        &community_id,
        OnboardingCapability::SubmissionSelf,
    ) {
        return Err(OnboardingError::forbidden(
            "SUBMISSION_SELF_CAPABILITY_REQUIRED",
        ));
    }

    match sub_state {
        SubmissionState::Submitted => {
            return Err(OnboardingError::invalid_state(
                "SUBMISSION_ALREADY_SUBMITTED",
            ));
        }
        SubmissionState::Expired => {
            return Err(OnboardingError::invalid_state("SUBMISSION_EXPIRED"));
        }
        SubmissionState::InProgress => {
            if ctx.now_secs >= sub_expires_at_secs {
                if let Some(sub_mut) = onboarding.submissions.get_mut(&req.input.submission_id) {
                    sub_mut.state = SubmissionState::Expired;
                    if sub_mut.expiry_reason.is_none() {
                        sub_mut.expiry_reason = Some("TTL_EXPIRED".to_owned());
                    }
                }
                return Err(OnboardingError::invalid_state("SUBMISSION_EXPIRED"));
            }
        }
    }

    if req.input.form_version != sub_form_version {
        return Err(OnboardingError::version_conflict("FORM_VERSION_MISMATCH"));
    }
    if req.input.rules_version != sub_rules_version {
        return Err(OnboardingError::version_conflict("RULES_VERSION_MISMATCH"));
    }
    if req.expected_version != sub_version {
        return Err(OnboardingError::version_conflict(
            "SUBMISSION_VERSION_CONFLICT",
        ));
    }

    let validated_answer = {
        let Some(form_ver) = onboarding.get_form_version(&sub_form_id, sub_form_version) else {
            return Err(OnboardingError::not_found("FROZEN_FORM_VERSION_NOT_FOUND"));
        };
        validate_source_answer(&req.input.answer, &form_ver.choices)?
    };

    // Atomic single-transaction commit on OnboardingSubmission + AttributionTouch.
    // Zero AccessGrant, APPROVED decision, or external Telegram effect is created.
    let new_version = {
        let sub_mut = onboarding
            .submissions
            .get_mut(&req.input.submission_id)
            .ok_or_else(|| OnboardingError::not_found("SUBMISSION_NOT_FOUND"))?;
        sub_mut.state = SubmissionState::Submitted;
        sub_mut.version = sub_mut.version.saturating_add(1);
        sub_mut.answer = Some(validated_answer.clone());
        sub_mut.accepted_rules = true;
        sub_mut.rules_accepted_at_secs = Some(ctx.now_secs);
        sub_mut.submitted_at_secs = Some(ctx.now_secs);
        sub_mut.last_activity_at_secs = ctx.now_secs;
        sub_mut.version
    };

    if onboarding
        .attribution_touches
        .contains_key(&req.input.submission_id)
    {
        if let Some(touch) = onboarding
            .attribution_touches
            .get_mut(&req.input.submission_id)
        {
            // STRICT INVARIANT: NEVER overwrite observed_invite, campaign_id,
            // campaign_revision, observed_synthetic, or observed_at_secs.
            touch.self_report = Some(validated_answer.clone());
            touch.self_reported_at_secs = Some(ctx.now_secs);
        }
    } else {
        let touch_id = fresh_id(onboarding, "touch");
        onboarding.attribution_touches.insert(
            req.input.submission_id.clone(),
            AttributionTouchRecord {
                touch_id,
                submission_id: req.input.submission_id.clone(),
                tenant_id: tenant_id.clone(),
                community_id: community_id.clone(),
                subject_id: ctx.subject_id.to_owned(),
                observed_invite: None,
                campaign_id: None,
                campaign_revision: None,
                observed_synthetic: false,
                observed_at_secs: None,
                self_report: Some(validated_answer.clone()),
                self_reported_at_secs: Some(ctx.now_secs),
                created_at_secs: ctx.now_secs,
            },
        );
    }

    // Record or update durable DEV-28 AttributionTouchHistoryRecord for
    // `(submission_id, entry_generation)` while strictly preserving observed provenance.
    let mut updated_existing_history = false;
    for row in onboarding.touch_history.iter_mut() {
        if row.submission_id.as_deref() == Some(req.input.submission_id.as_str())
            && row.entry_generation == sub_entry_generation
        {
            row.self_report = Some(validated_answer.clone());
            row.accepted_at_secs = ctx.now_secs;
            updated_existing_history = true;
        }
    }
    if !updated_existing_history {
        let (
            obs_invite,
            obs_campaign_id,
            obs_campaign_rev,
            obs_synthetic,
            obs_at_secs,
        ) = match onboarding.attribution_touches.get(&req.input.submission_id) {
            Some(t) => (
                t.observed_invite.clone(),
                t.campaign_id.clone(),
                t.campaign_revision,
                t.observed_synthetic,
                t.observed_at_secs,
            ),
            None => (None, None, None, false, None),
        };
        let has_observed = obs_invite.is_some() || obs_campaign_id.is_some();
        let provenance = if has_observed {
            if obs_synthetic {
                "OBSERVED_SYNTHETIC_AND_SELF_REPORT".to_owned()
            } else {
                "OBSERVED_AND_SELF_REPORT".to_owned()
            }
        } else {
            "SELF_REPORT_ONLY".to_owned()
        };
        let evidence_id = fresh_id(onboarding, "ev-touch");
        onboarding.touch_history.push(AttributionTouchHistoryRecord {
            evidence_id,
            tenant_id: tenant_id.clone(),
            community_id: community_id.clone(),
            subject_id: ctx.subject_id.to_owned(),
            entry_generation: sub_entry_generation,
            submission_id: Some(req.input.submission_id.clone()),
            dedup_key: format!(
                "submit:{}:{}:g{}",
                tenant_id, req.input.submission_id, sub_entry_generation
            ),
            observed_invite: obs_invite,
            campaign_id: obs_campaign_id,
            campaign_revision: obs_campaign_rev,
            observed_category_tag: None,
            observed_synthetic: obs_synthetic,
            provenance,
            observed_at_secs: obs_at_secs,
            accepted_at_secs: ctx.now_secs,
            self_report: Some(validated_answer.clone()),
            is_reused_form: false,
        });
    }

    onboarding.bump_analytics_watermark(ctx.now_secs, "SUBMISSION_ACCEPTED");

    let result_val = json!({
        "submission_id": req.input.submission_id,
        "version": new_version,
        "state": SubmissionState::Submitted.as_str(),
    });

    store_idempotency(
        onboarding,
        COMMAND_ID,
        ctx.subject_id,
        &req.idempotency_key,
        payload_digest,
        result_val.clone(),
        ctx.now_secs,
    );
    record_commit_receipt(
        onboarding,
        COMMAND_ID,
        ctx,
        &tenant_id,
        &req.input.submission_id,
        new_version,
    );
    push_audit_event(
        onboarding,
        ctx,
        AUDIT_COMMAND_ID,
        &tenant_id,
        &req.input.submission_id,
        SubmissionState::Submitted.as_str(),
    );
    push_event(
        onboarding,
        EVENT_TYPE,
        &tenant_id,
        &community_id,
        &req.input.submission_id,
        ctx,
        json!({
            "submission_id": req.input.submission_id,
            "version": new_version,
            "state": SubmissionState::Submitted.as_str(),
            "form_id": sub_form_id,
            "form_version": sub_form_version,
            "rules_version": sub_rules_version,
            "entry_generation": sub_entry_generation,
            "choice_id": validated_answer.choice_id,
            "has_other_text": validated_answer.other_text.is_some(),
        }),
    );

    Ok(OnboardingOutcome::mutated(wrap_ok(
        &req.request_id,
        result_val,
        ctx.correlation_id,
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core_ops::onboarding::model::{
        DEFAULT_SUBMISSION_TTL_SECS, DEV27_SEED_TS_SECS, OnboardingSubmissionRecord,
        SUBJECT_APPLICANT_2, ensure_synthetic_dev27_fixtures, revoke_capability,
    };
    use crate::mfa::MfaState;

    fn make_ctx(subject_id: &'static str, now_secs: i64) -> OnboardingContext<'static> {
        OnboardingContext {
            subject_id,
            provider_subject: "92505",
            audience_bot_id: "bot-dev25-alpha",
            session_id: "sess-submit-test",
            session_purpose: "STANDARD",
            session_expires_at_secs: now_secs + 3600,
            locale: "ru",
            correlation_id: "corr-submit-1",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
            audit_events: Vec::new(),
        }
    }

    fn seed_submission(
        ob: &mut OnboardingState,
        submission_id: &str,
        subject_id: &str,
        with_observed_touch: bool,
    ) {
        let created = DEV27_SEED_TS_SECS;
        ob.submissions.insert(
            submission_id.to_owned(),
            OnboardingSubmissionRecord {
                submission_id: submission_id.to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                subject_id: subject_id.to_owned(),
                form_id: "form-alpha-v1".to_owned(),
                form_version: 1,
                rules_version: 1,
                entry_generation: 1,
                state: SubmissionState::InProgress,
                version: 1,
                answer: None,
                accepted_rules: false,
                rules_accepted_at_secs: None,
                initial_space_policy_id: "isp-alpha".to_owned(),
                initial_space_policy_revision: 1,
                expiry_reason: None,
                created_at_secs: created,
                last_activity_at_secs: created,
                expires_at_secs: created + DEFAULT_SUBMISSION_TTL_SECS,
                submitted_at_secs: None,
            },
        );
        if with_observed_touch {
            ob.attribution_touches.insert(
                submission_id.to_owned(),
                AttributionTouchRecord {
                    touch_id: "touch-seed-1".to_owned(),
                    submission_id: submission_id.to_owned(),
                    tenant_id: "proj-alpha".to_owned(),
                    community_id: "comm-alpha".to_owned(),
                    subject_id: subject_id.to_owned(),
                    observed_invite: Some("invite-gamma-synth-01".to_owned()),
                    campaign_id: Some("camp-gamma-synth-01".to_owned()),
                    campaign_revision: Some(3),
                    observed_synthetic: true,
                    observed_at_secs: Some(created),
                    self_report: None,
                    self_reported_at_secs: None,
                    created_at_secs: created,
                },
            );
        }
    }

    fn submit_request(
        submission_id: &str,
        idem_key: &str,
        expected_version: u64,
        form_version: u64,
        rules_version: u64,
        accepted_rules: bool,
        answer: Value,
    ) -> Value {
        json!({
            "request_id": "req-submit-1",
            "idempotency_key": idem_key,
            "expected_version": expected_version,
            "scope": {
                "kind": "TENANT",
                "tenant_id": "proj-alpha",
                "community_id": "comm-alpha"
            },
            "input": {
                "submission_id": submission_id,
                "form_version": form_version,
                "rules_version": rules_version,
                "accepted_rules": accepted_rules,
                "answer": answer
            }
        })
    }

    #[test]
    fn source_submit_transitions_atomically_and_preserves_observed_invite() {
        let mut mfa = MfaState::default();
        ensure_synthetic_dev27_fixtures(&mut mfa);
        let grants_before = mfa.onboarding.grants.clone();
        seed_submission(&mut mfa.onboarding, "sub-1", "subj-dev25-applicant", true);

        let now = DEV27_SEED_TS_SECS + 120;
        let mut ctx = make_ctx("subj-dev25-applicant", now);
        let req = submit_request(
            "sub-1",
            "idem-submit-1",
            1,
            1,
            1,
            true,
            json!({
                "choice_id": "ch-other",
                "other_text": "  Блог и\u{0306}з поиска  "
            }),
        );

        let outcome = handle_source_submit(&mut mfa.onboarding, &mut ctx, &req)
            .expect("valid submit must succeed");
        assert!(outcome.mutated);
        assert_eq!(outcome.envelope["result"]["submission_id"], "sub-1");
        assert_eq!(outcome.envelope["result"]["version"], 2);
        assert_eq!(outcome.envelope["result"]["state"], "SUBMITTED");

        let sub = &mfa.onboarding.submissions["sub-1"];
        assert_eq!(sub.state, SubmissionState::Submitted);
        assert_eq!(sub.version, 2);
        assert!(sub.accepted_rules);
        assert_eq!(sub.rules_accepted_at_secs, Some(now));
        assert_eq!(sub.submitted_at_secs, Some(now));
        assert_eq!(sub.last_activity_at_secs, now);
        assert_eq!(
            sub.answer,
            Some(SourceAnswer {
                choice_id: "ch-other".to_owned(),
                other_text: Some("Блог йз поиска".to_owned()),
            })
        );

        // Atomic self_report copy MUST NOT overwrite observed fields
        let touch = &mfa.onboarding.attribution_touches["sub-1"];
        assert_eq!(touch.observed_invite.as_deref(), Some("invite-gamma-synth-01"));
        assert_eq!(touch.campaign_id.as_deref(), Some("camp-gamma-synth-01"));
        assert_eq!(touch.campaign_revision, Some(3));
        assert!(touch.observed_synthetic);
        assert_eq!(touch.observed_at_secs, Some(DEV27_SEED_TS_SECS));
        assert_eq!(touch.self_report, sub.answer);
        assert_eq!(touch.self_reported_at_secs, Some(now));

        // Receipt, audit, and event written; zero capability/access grants modified
        assert_eq!(mfa.onboarding.commit_receipts.len(), 1);
        assert_eq!(mfa.onboarding.commit_receipts[0].command_id, COMMAND_ID);
        assert_eq!(mfa.onboarding.audit_events.len(), 1);
        assert_eq!(mfa.onboarding.audit_events[0].command_id, AUDIT_COMMAND_ID);
        assert_eq!(ctx.audit_events.len(), 1);
        assert_eq!(mfa.onboarding.events.len(), 1);
        assert_eq!(mfa.onboarding.events[0].event_type, EVENT_TYPE);
        assert_eq!(mfa.onboarding.grants, grants_before);
    }

    #[test]
    fn source_submit_inserts_unobserved_touch_when_missing_without_fabricating_observed() {
        let mut mfa = MfaState::default();
        ensure_synthetic_dev27_fixtures(&mut mfa);
        seed_submission(&mut mfa.onboarding, "sub-no-touch", "subj-dev25-applicant", false);

        let now = DEV27_SEED_TS_SECS + 60;
        let mut ctx = make_ctx("subj-dev25-applicant", now);
        let req = submit_request(
            "sub-no-touch",
            "idem-no-touch",
            1,
            1,
            1,
            true,
            json!({ "choice_id": "ch-telegram-channel" }),
        );

        let outcome = handle_source_submit(&mut mfa.onboarding, &mut ctx, &req)
            .expect("submit without prior touch must insert unobserved touch");
        assert!(outcome.mutated);

        let touch = &mfa.onboarding.attribution_touches["sub-no-touch"];
        assert!(touch.observed_invite.is_none());
        assert!(touch.campaign_id.is_none());
        assert!(touch.campaign_revision.is_none());
        assert!(!touch.observed_synthetic);
        assert!(touch.observed_at_secs.is_none());
        assert_eq!(
            touch.self_report,
            Some(SourceAnswer {
                choice_id: "ch-telegram-channel".to_owned(),
                other_text: None,
            })
        );
        assert_eq!(touch.self_reported_at_secs, Some(now));
    }

    #[test]
    fn source_submit_rejects_unaccepted_rules_and_invalid_answer_payloads() {
        let mut mfa = MfaState::default();
        ensure_synthetic_dev27_fixtures(&mut mfa);
        seed_submission(&mut mfa.onboarding, "sub-val", "subj-dev25-applicant", true);

        let now = DEV27_SEED_TS_SECS + 60;
        let mut ctx = make_ctx("subj-dev25-applicant", now);

        // accepted_rules=false denied
        let req_false = submit_request(
            "sub-val",
            "idem-false",
            1,
            1,
            1,
            false,
            json!({ "choice_id": "ch-telegram-channel" }),
        );
        let err_false = handle_source_submit(&mut mfa.onboarding, &mut ctx, &req_false)
            .expect_err("accepted_rules=false must fail");
        assert_eq!(err_false.status, 400);
        assert_eq!(err_false.code, "INVALID_REQUEST");
        assert_eq!(err_false.field_errors[0].field, "input.accepted_rules");

        // KNOWN choice with non-empty other_text denied
        let req_known_other = submit_request(
            "sub-val",
            "idem-known-other",
            1,
            1,
            1,
            true,
            json!({ "choice_id": "ch-telegram-channel", "other_text": "forbidden" }),
        );
        let err_known = handle_source_submit(&mut mfa.onboarding, &mut ctx, &req_known_other)
            .expect_err("other_text on KNOWN must fail");
        assert_eq!(err_known.status, 400);
        assert_eq!(err_known.detail_code, "OTHER_TEXT_FORBIDDEN_FOR_KIND");

        // Submission remains untouched IN_PROGRESS
        assert_eq!(
            mfa.onboarding.submissions["sub-val"].state,
            SubmissionState::InProgress
        );
        assert_eq!(mfa.onboarding.submissions["sub-val"].version, 1);
    }

    #[test]
    fn source_submit_rejects_stale_versions_and_cas_conflict() {
        let mut mfa = MfaState::default();
        ensure_synthetic_dev27_fixtures(&mut mfa);
        seed_submission(&mut mfa.onboarding, "sub-ver", "subj-dev25-applicant", true);

        let now = DEV27_SEED_TS_SECS + 60;
        let mut ctx = make_ctx("subj-dev25-applicant", now);

        let stale_form = submit_request(
            "sub-ver",
            "idem-fv",
            1,
            2,
            1,
            true,
            json!({ "choice_id": "ch-unknown" }),
        );
        let err_fv = handle_source_submit(&mut mfa.onboarding, &mut ctx, &stale_form)
            .expect_err("stale form_version must fail");
        assert_eq!(err_fv.status, 409);
        assert_eq!(err_fv.code, "VERSION_CONFLICT");

        let stale_rules = submit_request(
            "sub-ver",
            "idem-rv",
            1,
            1,
            2,
            true,
            json!({ "choice_id": "ch-unknown" }),
        );
        let err_rv = handle_source_submit(&mut mfa.onboarding, &mut ctx, &stale_rules)
            .expect_err("stale rules_version must fail");
        assert_eq!(err_rv.status, 409);
        assert_eq!(err_rv.code, "VERSION_CONFLICT");

        let cas_mismatch = submit_request(
            "sub-ver",
            "idem-cas",
            9,
            1,
            1,
            true,
            json!({ "choice_id": "ch-unknown" }),
        );
        let err_cas = handle_source_submit(&mut mfa.onboarding, &mut ctx, &cas_mismatch)
            .expect_err("CAS mismatch must fail");
        assert_eq!(err_cas.status, 409);
        assert_eq!(err_cas.code, "VERSION_CONFLICT");
        assert_eq!(err_cas.detail_code, "SUBMISSION_VERSION_CONFLICT");
    }

    #[test]
    fn source_submit_replays_idempotently_and_conflicts_on_payload_change() {
        let mut mfa = MfaState::default();
        ensure_synthetic_dev27_fixtures(&mut mfa);
        seed_submission(&mut mfa.onboarding, "sub-idem", "subj-dev25-applicant", true);

        let now = DEV27_SEED_TS_SECS + 90;
        let mut ctx = make_ctx("subj-dev25-applicant", now);
        let req = submit_request(
            "sub-idem",
            "idem-same-key",
            1,
            1,
            1,
            true,
            json!({ "choice_id": "ch-friend-referral" }),
        );

        let first = handle_source_submit(&mut mfa.onboarding, &mut ctx, &req)
            .expect("initial submit succeeds");
        assert!(first.mutated);
        assert_eq!(first.envelope["result"]["version"], 2);

        // Identical replay returns stored ACK without mutating or duplicating receipts
        let replay = handle_source_submit(&mut mfa.onboarding, &mut ctx, &req)
            .expect("identical idempotent replay succeeds");
        assert!(!replay.mutated);
        assert_eq!(replay.envelope["result"], first.envelope["result"]);
        assert_eq!(mfa.onboarding.commit_receipts.len(), 1);
        assert_eq!(mfa.onboarding.events.len(), 1);

        // Reusing same key with different payload -> 409 IDEMPOTENCY_CONFLICT
        let mutated_req = submit_request(
            "sub-idem",
            "idem-same-key",
            1,
            1,
            1,
            true,
            json!({ "choice_id": "ch-unknown" }),
        );
        let conflict = handle_source_submit(&mut mfa.onboarding, &mut ctx, &mutated_req)
            .expect_err("mismatched payload on same key must conflict");
        assert_eq!(conflict.status, 409);
        assert_eq!(conflict.code, "IDEMPOTENCY_CONFLICT");

        // Fresh key against already-SUBMITTED submission -> 409 INVALID_STATE
        let second_req = submit_request(
            "sub-idem",
            "idem-fresh-key",
            2,
            1,
            1,
            true,
            json!({ "choice_id": "ch-unknown" }),
        );
        let already = handle_source_submit(&mut mfa.onboarding, &mut ctx, &second_req)
            .expect_err("resubmitting submitted record must fail");
        assert_eq!(already.status, 409);
        assert_eq!(already.code, "INVALID_STATE");
        assert_eq!(already.detail_code, "SUBMISSION_ALREADY_SUBMITTED");
    }

    #[test]
    fn source_submit_denies_foreign_subject_missing_capability_and_expired_submission() {
        let mut mfa = MfaState::default();
        ensure_synthetic_dev27_fixtures(&mut mfa);
        seed_submission(&mut mfa.onboarding, "sub-sec", "subj-dev25-applicant", true);

        let now = DEV27_SEED_TS_SECS + 30;
        let req = submit_request(
            "sub-sec",
            "idem-foreign",
            1,
            1,
            1,
            true,
            json!({ "choice_id": "ch-unknown" }),
        );

        // Foreign subject denied
        let mut foreign_ctx = make_ctx(SUBJECT_APPLICANT_2, now);
        let err_foreign = handle_source_submit(&mut mfa.onboarding, &mut foreign_ctx, &req)
            .expect_err("foreign subject must be forbidden");
        assert_eq!(err_foreign.status, 403);
        assert_eq!(err_foreign.detail_code, "SUBMISSION_SUBJECT_MISMATCH");

        // Missing SubmissionSelf capability denied
        revoke_capability(
            &mut mfa.onboarding,
            "proj-alpha",
            "comm-alpha",
            "subj-dev25-applicant",
            OnboardingCapability::SubmissionSelf,
        );
        let mut owner_ctx = make_ctx("subj-dev25-applicant", now);
        let err_cap = handle_source_submit(&mut mfa.onboarding, &mut owner_ctx, &req)
            .expect_err("missing SubmissionSelf capability must be forbidden");
        assert_eq!(err_cap.status, 403);
        assert_eq!(err_cap.detail_code, "SUBMISSION_SELF_CAPABILITY_REQUIRED");

        // Re-grant capability and test expired submission
        crate::core_ops::onboarding::model::grant_capabilities(
            &mut mfa.onboarding,
            "proj-alpha",
            "comm-alpha",
            "subj-dev25-applicant",
            &[OnboardingCapability::SubmissionSelf],
        );
        let expired_now = DEV27_SEED_TS_SECS + DEFAULT_SUBMISSION_TTL_SECS;
        let mut expired_ctx = make_ctx("subj-dev25-applicant", expired_now);
        let err_exp = handle_source_submit(&mut mfa.onboarding, &mut expired_ctx, &req)
            .expect_err("expired submission must fail");
        assert_eq!(err_exp.status, 409);
        assert_eq!(err_exp.code, "INVALID_STATE");
        assert_eq!(err_exp.detail_code, "SUBMISSION_EXPIRED");
        assert_eq!(
            mfa.onboarding.submissions["sub-sec"].state,
            SubmissionState::Expired
        );
        assert_eq!(
            mfa.onboarding.submissions["sub-sec"].expiry_reason.as_deref(),
            Some("TTL_EXPIRED")
        );
    }

    #[test]
    fn source_submit_records_touch_history_bumps_watermark_and_rejects_deleted() {
        let mut mfa = MfaState::default();
        ensure_synthetic_dev27_fixtures(&mut mfa);
        seed_submission(&mut mfa.onboarding, "sub-dev28-1", "subj-dev25-applicant", true);

        let now = DEV27_SEED_TS_SECS + 150;
        let mut ctx = make_ctx("subj-dev25-applicant", now);
        let req = submit_request(
            "sub-dev28-1",
            "idem-dev28-submit-1",
            1,
            1,
            1,
            true,
            json!({ "choice_id": "ch-telegram-channel" }),
        );

        let out = handle_source_submit(&mut mfa.onboarding, &mut ctx, &req)
            .expect("submit succeeds and writes touch_history");
        assert!(out.mutated);
        assert_eq!(mfa.onboarding.last_recalc_reason, "SUBMISSION_ACCEPTED");
        assert!(mfa.onboarding.analytics_watermark_epoch >= 1);
        assert_eq!(mfa.onboarding.touch_history.len(), 1);
        let row = &mfa.onboarding.touch_history[0];
        assert_eq!(row.submission_id.as_deref(), Some("sub-dev28-1"));
        assert_eq!(row.entry_generation, 1);
        assert_eq!(row.accepted_at_secs, now);
        assert_eq!(row.observed_invite.as_deref(), Some("invite-gamma-synth-01"));
        assert_eq!(row.campaign_id.as_deref(), Some("camp-gamma-synth-01"));
        assert_eq!(
            row.self_report,
            Some(SourceAnswer {
                choice_id: "ch-telegram-channel".to_owned(),
                other_text: None,
            })
        );

        // Deleted submission MUST be rejected with 404 NOT_FOUND
        seed_submission(&mut mfa.onboarding, "sub-dev28-del", "subj-dev25-applicant", false);
        mfa.onboarding
            .ensure_sub_ext_mut("sub-dev28-del")
            .deletion_status =
            crate::core_ops::onboarding::model::SubmissionPrivacyStatus::DeletionPending;
        let del_req = submit_request(
            "sub-dev28-del",
            "idem-dev28-del-1",
            1,
            1,
            1,
            true,
            json!({ "choice_id": "ch-unknown" }),
        );
        let err_del = handle_source_submit(&mut mfa.onboarding, &mut ctx, &del_req)
            .expect_err("deleted submission must fail with 404");
        assert_eq!(err_del.status, 404);
        assert_eq!(err_del.detail_code, "SUBMISSION_DELETED");
    }
}
