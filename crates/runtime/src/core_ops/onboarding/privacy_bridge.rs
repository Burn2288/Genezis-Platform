//! DEV-28 Wave 2 (S6): `CR-13.submission.delete.v1`, DEV-22 5-lane sealed
//! watermark (`>=37d`) & tombstone synchronization, immediate privacy read/analytics denial.
//!
//! Security & privacy invariants:
//! - Strictly tenant-scoped, rejecting `BOOTSTRAP_RESTRICTED` sessions, cross-tenant probes
//!   (`404 NOT_FOUND`), and unauthorized actors (`403 FORBIDDEN`).
//! - Authorized ONLY for `OnboardingCapability::SubmissionPrivacyAgent` or owner self with
//!   `OnboardingCapability::SubmissionSelf`.
//! - Delegates to DEV-22 `crate::privacy::correction::record_onboarding_privacy_action` to
//!   seal all 5 canonical consumer lanes with `>=37d` retention, emit a non-reidentifying
//!   `TombstoneMarker`, and leave `CorrectionJob` in `APPLYING` with `ConsumerLane::Restore`
//!   pending until `confirm_onboarding_restore_barrier` runs.
//! - Immediately clears `OnboardingSubmissionRecord.answer`, `AttributionTouchRecord.self_report`,
//!   and matching `touch_history[].self_report` while preserving structural operational history
//!   (`observed_invite`, `campaign_id`, `entry_generation`) and NEVER modifying `AuthorityState`,
//!   operational identity, memberships, or independent capability grants.
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains, zero ambient clock calls).

use super::{
    OnboardingContext, OnboardingOutcome, SecurityReferencesInput, WireScopeSelector,
    check_idempotency, ensure_not_bootstrap, push_audit_event, push_event, record_commit_receipt,
    sha256_payload_hex, store_idempotency, wrap_ok,
    model::{
        CorrectionHistoryRecord, OnboardingCapability, OnboardingError, OnboardingState,
        SubmissionPrivacyStatus, has_capability, is_valid_opaque_id,
    },
};
use crate::{
    authority::model::AuthorityState,
    privacy::{
        correction::{
            record_onboarding_privacy_action, upsert_onboarding_submission_privacy,
            watermark_id_for_correction,
        },
        model::{CorrectionActionKind, PrivacyError, PrivacyState},
    },
};
use serde::Deserialize;
use serde_json::{Value, json};

const COMMAND_ID: &str = "CR-13.submission.delete.v1";
const AUDIT_COMMAND_ID: &str = "dev28.submission.delete.v1";
const EVENT_TYPE: &str = "CR-13.submission.delete.v1";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SubmissionDeleteInput {
    submission_id: String,
    #[serde(default)]
    reason_code: Option<String>,
    #[serde(default)]
    confirmation_ref: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SubmissionDeleteRequest {
    request_id: String,
    scope: WireScopeSelector,
    input: SubmissionDeleteInput,
    idempotency_key: String,
    expected_version: u64,
    #[serde(default, rename = "security_references")]
    _security_references: Option<SecurityReferencesInput>,
}

fn map_privacy_error(err: PrivacyError) -> OnboardingError {
    match err {
        PrivacyError::InvalidRequest => OnboardingError::invalid_request("PRIVACY_INVALID_REQUEST"),
        PrivacyError::Unauthenticated => {
            OnboardingError::unauthenticated("PRIVACY_UNAUTHENTICATED")
        }
        PrivacyError::Forbidden | PrivacyError::WrongRealm | PrivacyError::PurposeDenied => {
            OnboardingError::forbidden("PRIVACY_ACTION_FORBIDDEN")
        }
        PrivacyError::NotFound => OnboardingError::not_found("SUBMISSION_NOT_FOUND"),
        PrivacyError::VersionConflict => {
            OnboardingError::version_conflict("PRIVACY_VERSION_CONFLICT")
        }
        PrivacyError::IdempotencyConflict => {
            OnboardingError::idempotency_conflict("PRIVACY_IDEMPOTENCY_CONFLICT")
        }
        PrivacyError::InvalidState => OnboardingError::invalid_state("SUBMISSION_ALREADY_DELETED"),
        _ => OnboardingError::invalid_state("PRIVACY_ACTION_FAILED"),
    }
}

/// Handles `CR-13.submission.delete.v1` (`DELETION_PENDING`, sealed 5-lane watermark `>=37d`,
/// non-reidentifying tombstone, immediate hiding from reads and active analytics).
pub(crate) fn handle_submission_delete(
    onboarding: &mut OnboardingState,
    privacy: &mut PrivacyState,
    authority: &AuthorityState,
    ctx: &mut OnboardingContext<'_>,
    req_val: &Value,
) -> Result<OnboardingOutcome, OnboardingError> {
    ensure_not_bootstrap(ctx)?;

    let req: SubmissionDeleteRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| OnboardingError::invalid_request("SUBMISSION_DELETE_REQUEST_INVALID"))?;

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
    if let Some(ref rc) = req.input.reason_code {
        if !is_valid_opaque_id(rc) {
            return Err(OnboardingError::invalid_request_field(
                "REASON_CODE_INVALID",
                "input.reason_code",
                "FORMAT",
            ));
        }
    }
    if let Some(ref cref) = req.input.confirmation_ref {
        if !is_valid_opaque_id(cref) {
            return Err(OnboardingError::invalid_request_field(
                "CONFIRMATION_REF_INVALID",
                "input.confirmation_ref",
                "FORMAT",
            ));
        }
    }

    let (tenant_id, _resource_id) = req.scope.require_tenant_scope()?;

    let (sub_tenant_id, community_id, sub_subject_id, sub_version, prev_answer) = {
        let Some(sub) = onboarding.submissions.get(&req.input.submission_id) else {
            return Err(OnboardingError::not_found("SUBMISSION_NOT_FOUND"));
        };
        (
            sub.tenant_id.clone(),
            sub.community_id.clone(),
            sub.subject_id.clone(),
            sub.version,
            sub.answer.clone(),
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

    let is_privacy_agent = has_capability(
        onboarding,
        ctx.subject_id,
        &tenant_id,
        &community_id,
        OnboardingCapability::SubmissionPrivacyAgent,
    );
    let is_owner_self = sub_subject_id == ctx.subject_id
        && has_capability(
            onboarding,
            ctx.subject_id,
            &tenant_id,
            &community_id,
            OnboardingCapability::SubmissionSelf,
        );
    if !is_privacy_agent && !is_owner_self {
        return Err(OnboardingError::forbidden("SUBMISSION_DELETE_FORBIDDEN"));
    }

    // Check idempotency BEFORE CAS / already-deleted checks so authorized identical replays
    // return the original committed receipt without mutating or undeleting.
    let payload_digest = sha256_payload_hex(
        COMMAND_ID,
        &json!({
            "tenant_id": tenant_id,
            "expected_version": req.expected_version,
            "submission_id": req.input.submission_id,
            "reason_code": req.input.reason_code,
            "confirmation_ref": req.input.confirmation_ref,
        }),
    );
    if let Some(stored) = check_idempotency(
        onboarding,
        COMMAND_ID,
        ctx.subject_id,
        &req.idempotency_key,
        &payload_digest,
    )? {
        return Ok(OnboardingOutcome::read_only(wrap_ok(
            &req.request_id,
            stored,
            ctx.correlation_id,
        )));
    }

    if req.expected_version != sub_version {
        return Err(OnboardingError::version_conflict(
            "SUBMISSION_VERSION_CONFLICT",
        ));
    }
    if is_submission_hidden_by_privacy(onboarding, privacy, &req.input.submission_id) {
        return Err(OnboardingError::invalid_state("SUBMISSION_ALREADY_DELETED"));
    }

    let submission_id = req.input.submission_id.clone();
    sync_submission_to_privacy(onboarding, privacy, &submission_id, ctx.now_secs)?;

    let choice_id = prev_answer
        .as_ref()
        .map(|a| a.choice_id.as_str())
        .unwrap_or("UNSET");
    let (correction_id, _target_revision) = record_onboarding_privacy_action(
        privacy,
        authority,
        &tenant_id,
        &submission_id,
        ctx.subject_id,
        &sub_subject_id,
        choice_id,
        CorrectionActionKind::Delete,
        ctx.now_secs,
        req.input.reason_code.as_deref(),
    )
    .map_err(map_privacy_error)?;

    let privacy_watermark_id = watermark_id_for_correction(privacy, &correction_id)
        .unwrap_or_default()
        .to_owned();

    let new_version = req.expected_version.saturating_add(1);
    if let Some(sub_mut) = onboarding.submissions.get_mut(&submission_id) {
        sub_mut.answer = None;
        sub_mut.version = new_version;
        sub_mut.last_activity_at_secs = ctx.now_secs;
    }

    // Clear self-reported answer on attribution touch while preserving structural
    // observed route / campaign / generation evidence.
    if let Some(touch) = onboarding.attribution_touches.get_mut(&submission_id) {
        touch.self_report = None;
        touch.self_reported_at_secs = None;
    }
    for row in onboarding.touch_history.iter_mut() {
        if row.submission_id.as_deref() == Some(submission_id.as_str()) {
            row.self_report = None;
        }
    }

    {
        let ext = onboarding.ensure_sub_ext_mut(&submission_id);
        ext.deletion_status = SubmissionPrivacyStatus::DeletionPending;
        ext.deleted_at_secs = Some(ctx.now_secs);
        ext.last_correction_id = Some(correction_id.clone());
        ext.is_suppressed_excluded = true;
    }

    onboarding.correction_records.insert(
        correction_id.clone(),
        CorrectionHistoryRecord {
            correction_id: correction_id.clone(),
            submission_id: submission_id.clone(),
            tenant_id: tenant_id.clone(),
            community_id: community_id.clone(),
            subject_id: sub_subject_id.clone(),
            action_kind: "DELETE".to_owned(),
            prev_answer,
            new_answer: None,
            reason_code: req.input.reason_code.clone(),
            actor_subject_id: ctx.subject_id.to_owned(),
            recorded_at_secs: ctx.now_secs,
            privacy_watermark_id: privacy_watermark_id.clone(),
            version: new_version,
        },
    );

    let analytics_epoch =
        onboarding.bump_analytics_watermark(ctx.now_secs, "SUBMISSION_DELETED");

    let result_val = json!({
        "submission_id": submission_id,
        "version": new_version,
        "state": SubmissionPrivacyStatus::DeletionPending.as_str(),
        "correction_id": correction_id,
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
        &submission_id,
        new_version,
    );
    push_audit_event(
        onboarding,
        ctx,
        AUDIT_COMMAND_ID,
        &tenant_id,
        &submission_id,
        SubmissionPrivacyStatus::DeletionPending.as_str(),
    );
    push_event(
        onboarding,
        EVENT_TYPE,
        &tenant_id,
        &community_id,
        &submission_id,
        ctx,
        json!({
            "submission_id": submission_id,
            "version": new_version,
            "state": SubmissionPrivacyStatus::DeletionPending.as_str(),
            "correction_id": correction_id,
            "privacy_watermark_id": privacy_watermark_id,
            "analytics_watermark_epoch": analytics_epoch,
        }),
    );

    Ok(OnboardingOutcome::mutated(wrap_ok(
        &req.request_id,
        result_val,
        ctx.correlation_id,
    )))
}

/// Hydrates/syncs an existing `OnboardingSubmissionRecord` into `PrivacyState::submissions`.
pub(crate) fn sync_submission_to_privacy(
    onboarding: &OnboardingState,
    privacy: &mut PrivacyState,
    submission_id: &str,
    now_secs: i64,
) -> Result<(), OnboardingError> {
    let Some(sub) = onboarding.submissions.get(submission_id) else {
        return Err(OnboardingError::not_found("SUBMISSION_NOT_FOUND"));
    };
    let choice_id = sub
        .answer
        .as_ref()
        .map(|a| a.choice_id.as_str())
        .unwrap_or("UNSET");
    upsert_onboarding_submission_privacy(
        privacy,
        &sub.tenant_id,
        &sub.submission_id,
        &sub.subject_id,
        choice_id,
        now_secs,
    )
    .map_err(map_privacy_error)
}

/// Returns `true` if `submission_id` is hidden by DEV-28/DEV-22 deletion state.
pub(crate) fn is_submission_hidden_by_privacy(
    onboarding: &OnboardingState,
    privacy: &PrivacyState,
    submission_id: &str,
) -> bool {
    if onboarding.is_submission_deleted(submission_id) {
        return true;
    }
    privacy.submissions.get(submission_id).is_some_and(|s| {
        matches!(
            s.state,
            crate::privacy::model::SubmissionState::DeletionPending
                | crate::privacy::model::SubmissionState::Deleted
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core_ops::onboarding::model::{
            AttributionTouchHistoryRecord, AttributionTouchRecord, DEFAULT_SUBMISSION_TTL_SECS,
            DEV27_SEED_TS_SECS, OnboardingSubmissionRecord, SUBJECT_APPLICANT_2, SourceAnswer,
            SubmissionState, ensure_synthetic_dev27_fixtures, grant_capabilities,
        },
        mfa::MfaState,
        privacy::{
            correction::confirm_onboarding_restore_barrier,
            model::{
                CorrectionJobStatus, SubmissionState as PrivacySubmissionState, WatermarkState,
            },
            register::{CANONICAL_LANES, ConsumerLane, RETENTION_PRIVACY_LEDGER_MIN_SECS},
        },
    };

    fn make_ctx(subject_id: &'static str, now_secs: i64) -> OnboardingContext<'static> {
        OnboardingContext {
            subject_id,
            provider_subject: "92504",
            audience_bot_id: "bot-dev25-alpha",
            session_id: "sess-del-test",
            session_purpose: "STANDARD",
            session_expires_at_secs: now_secs + 3600,
            locale: "ru",
            correlation_id: "corr-del-1",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
            audit_events: Vec::new(),
        }
    }

    fn seed_submitted_with_touch(ob: &mut OnboardingState, submission_id: &str, subject_id: &str) {
        let t0 = DEV27_SEED_TS_SECS;
        let ans = SourceAnswer {
            choice_id: "ch-other".to_owned(),
            other_text: Some("Private personal note".to_owned()),
        };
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
                entry_generation: 2,
                state: SubmissionState::Submitted,
                version: 2,
                answer: Some(ans.clone()),
                accepted_rules: true,
                rules_accepted_at_secs: Some(t0 + 50),
                initial_space_policy_id: "isp-alpha".to_owned(),
                initial_space_policy_revision: 1,
                expiry_reason: None,
                created_at_secs: t0,
                last_activity_at_secs: t0 + 50,
                expires_at_secs: t0 + DEFAULT_SUBMISSION_TTL_SECS,
                submitted_at_secs: Some(t0 + 50),
            },
        );
        ob.attribution_touches.insert(
            submission_id.to_owned(),
            AttributionTouchRecord {
                touch_id: "touch-del-1".to_owned(),
                submission_id: submission_id.to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                subject_id: subject_id.to_owned(),
                observed_invite: Some("inv-alpha-01".to_owned()),
                campaign_id: Some("camp-alpha-01".to_owned()),
                campaign_revision: Some(1),
                observed_synthetic: true,
                observed_at_secs: Some(t0),
                self_report: Some(ans.clone()),
                self_reported_at_secs: Some(t0 + 50),
                created_at_secs: t0,
            },
        );
        ob.touch_history.push(AttributionTouchHistoryRecord {
            evidence_id: "ev-del-1".to_owned(),
            tenant_id: "proj-alpha".to_owned(),
            community_id: "comm-alpha".to_owned(),
            subject_id: subject_id.to_owned(),
            entry_generation: 2,
            submission_id: Some(submission_id.to_owned()),
            dedup_key: "submit:proj-alpha:sub-del-1:g2".to_owned(),
            observed_invite: Some("inv-alpha-01".to_owned()),
            campaign_id: Some("camp-alpha-01".to_owned()),
            campaign_revision: Some(1),
            observed_category_tag: Some("tg".to_owned()),
            observed_synthetic: true,
            provenance: "OBSERVED_SYNTHETIC_AND_SELF_REPORT".to_owned(),
            observed_at_secs: Some(t0),
            accepted_at_secs: t0 + 50,
            self_report: Some(ans),
            is_reused_form: false,
        });
    }

    fn delete_request(
        tenant_id: &str,
        submission_id: &str,
        expected_version: u64,
        idem_key: &str,
        reason_code: Option<&str>,
    ) -> Value {
        let mut input = json!({
            "submission_id": submission_id,
        });
        if let Some(rc) = reason_code {
            input["reason_code"] = json!(rc);
        }
        json!({
            "request_id": "req-del-1",
            "idempotency_key": idem_key,
            "expected_version": expected_version,
            "scope": {
                "kind": "TENANT",
                "tenant_id": tenant_id
            },
            "input": input
        })
    }

    #[test]
    fn delete_seals_5_lane_watermark_tombstone_hides_immediately_and_confirms_restore_barrier() {
        let mut mfa = MfaState::default();
        ensure_synthetic_dev27_fixtures(&mut mfa);
        seed_submitted_with_touch(&mut mfa.onboarding, "sub-del-1", "subj-dev25-applicant");

        let grants_before = mfa.onboarding.grants.clone();
        let authority_before = mfa.authority.clone();
        let now = DEV27_SEED_TS_SECS + 300;
        let mut ctx = make_ctx("subj-dev25-applicant", now);
        let req = delete_request(
            "proj-alpha",
            "sub-del-1",
            2,
            "idem-del-1",
            Some("USER_PRIVACY_DELETE"),
        );

        let out = handle_submission_delete(
            &mut mfa.onboarding,
            &mut mfa.privacy,
            &mfa.authority,
            &mut ctx,
            &req,
        )
        .expect("owner self delete must succeed");
        assert!(out.mutated);
        assert_eq!(out.envelope["result"]["submission_id"], "sub-del-1");
        assert_eq!(out.envelope["result"]["version"], 3);
        assert_eq!(out.envelope["result"]["state"], "DELETION_PENDING");
        let corr_id = out.envelope["result"]["correction_id"]
            .as_str()
            .expect("correction_id")
            .to_owned();

        // Immediate privacy hiding
        assert!(is_submission_hidden_by_privacy(
            &mfa.onboarding,
            &mfa.privacy,
            "sub-del-1"
        ));
        assert!(mfa.onboarding.is_submission_deleted("sub-del-1"));

        // Onboarding state scrubbed while observed operational history & grants remain intact
        let sub = &mfa.onboarding.submissions["sub-del-1"];
        assert_eq!(sub.version, 3);
        assert!(sub.answer.is_none());

        let touch = &mfa.onboarding.attribution_touches["sub-del-1"];
        assert!(touch.self_report.is_none());
        assert!(touch.self_reported_at_secs.is_none());
        assert_eq!(touch.observed_invite.as_deref(), Some("inv-alpha-01"));
        assert_eq!(touch.campaign_id.as_deref(), Some("camp-alpha-01"));
        assert_eq!(touch.campaign_revision, Some(1));

        let hist = &mfa.onboarding.touch_history[0];
        assert!(hist.self_report.is_none());
        assert_eq!(hist.observed_invite.as_deref(), Some("inv-alpha-01"));
        assert_eq!(hist.campaign_id.as_deref(), Some("camp-alpha-01"));
        assert_eq!(hist.entry_generation, 2);

        let ext = mfa.onboarding.sub_ext("sub-del-1").expect("sub_ext");
        assert_eq!(ext.deletion_status, SubmissionPrivacyStatus::DeletionPending);
        assert_eq!(ext.deleted_at_secs, Some(now));
        assert_eq!(ext.last_correction_id.as_deref(), Some(corr_id.as_str()));
        assert!(ext.is_suppressed_excluded);
        assert_eq!(mfa.onboarding.last_recalc_reason, "SUBMISSION_DELETED");
        assert!(mfa.onboarding.analytics_watermark_epoch >= 1);

        // Operational identity, capabilities, and AuthorityState remain completely untouched
        assert_eq!(mfa.onboarding.grants, grants_before);
        assert_eq!(mfa.authority, authority_before);

        // DEV-22 5-lane sealed watermark >= 37d & non-reidentifying tombstone
        let wm_id = watermark_id_for_correction(&mfa.privacy, &corr_id)
            .expect("watermark attached")
            .to_owned();
        let wm = &mfa.privacy.watermarks[&wm_id];
        assert!(wm.sealed);
        assert_eq!(wm.state, WatermarkState::Pending);
        assert_eq!(wm.required_consumers.len(), CANONICAL_LANES.len());
        assert!(wm.retention_until >= now + RETENTION_PRIVACY_LEDGER_MIN_SECS);
        assert_eq!(mfa.privacy.tombstones.len(), 1);
        let tomb = mfa.privacy.tombstones.values().next().expect("tombstone");
        assert_eq!(tomb.watermark_id, wm_id);
        assert!(!tomb.target_id_hash.contains("Private personal note"));
        assert!(!tomb.target_id_hash.contains("subj-dev25-applicant"));

        // Correction job remains APPLYING with pending Restore lane until restore barrier confirms
        let job_before = &mfa.privacy.correction_jobs[&corr_id];
        assert_eq!(job_before.status, CorrectionJobStatus::Applying);
        assert_eq!(job_before.remaining_consumers, vec![ConsumerLane::Restore]);
        assert_eq!(
            mfa.privacy.submissions["sub-del-1"].state,
            PrivacySubmissionState::DeletionPending
        );

        // Confirm restore barrier -> job CONFIRMED, remaining_consumers empty, privacy submission DELETED
        let confirmed =
            confirm_onboarding_restore_barrier(&mut mfa.privacy, Some(&corr_id), now + 60)
                .expect("confirm restore barrier");
        assert_eq!(confirmed, vec!["sub-del-1".to_owned()]);
        let job_after = &mfa.privacy.correction_jobs[&corr_id];
        assert_eq!(job_after.status, CorrectionJobStatus::Confirmed);
        assert!(job_after.remaining_consumers.is_empty());
        assert_eq!(mfa.privacy.watermarks[&wm_id].state, WatermarkState::Confirmed);
        assert_eq!(
            mfa.privacy.submissions["sub-del-1"].state,
            PrivacySubmissionState::Deleted
        );
    }

    #[test]
    fn delete_replays_idempotently_and_rejects_duplicate_or_unauthorized_attempts() {
        let mut mfa = MfaState::default();
        ensure_synthetic_dev27_fixtures(&mut mfa);
        seed_submitted_with_touch(&mut mfa.onboarding, "sub-del-2", "subj-dev25-applicant");

        let now = DEV27_SEED_TS_SECS + 100;
        let req = delete_request("proj-alpha", "sub-del-2", 2, "idem-del-2", Some("GDPR"));

        // Unauthorized foreign actor denied 403
        let mut foreign_ctx = make_ctx(SUBJECT_APPLICANT_2, now);
        let err_unauth = handle_submission_delete(
            &mut mfa.onboarding,
            &mut mfa.privacy,
            &mfa.authority,
            &mut foreign_ctx,
            &req,
        )
        .expect_err("foreign actor must be forbidden");
        assert_eq!(err_unauth.status, 403);
        assert_eq!(err_unauth.detail_code, "SUBMISSION_DELETE_FORBIDDEN");

        // Cross-tenant probe denied 404
        let cross_req = delete_request("proj-beta", "sub-del-2", 2, "idem-cross", None);
        let mut owner_ctx = make_ctx("subj-dev25-applicant", now);
        let err_cross = handle_submission_delete(
            &mut mfa.onboarding,
            &mut mfa.privacy,
            &mfa.authority,
            &mut owner_ctx,
            &cross_req,
        )
        .expect_err("cross-tenant delete must return 404");
        assert_eq!(err_cross.status, 404);

        // Authorized privacy agent deletes cleanly
        grant_capabilities(
            &mut mfa.onboarding,
            "proj-alpha",
            "comm-alpha",
            "subj-privacy-agent",
            &[OnboardingCapability::SubmissionPrivacyAgent],
        );
        let mut agent_ctx = make_ctx("subj-privacy-agent", now);
        let first = handle_submission_delete(
            &mut mfa.onboarding,
            &mut mfa.privacy,
            &mfa.authority,
            &mut agent_ctx,
            &req,
        )
        .expect("privacy agent delete succeeds");
        assert!(first.mutated);

        // Identical idempotent replay succeeds without mutating or undeleting
        let replay = handle_submission_delete(
            &mut mfa.onboarding,
            &mut mfa.privacy,
            &mfa.authority,
            &mut agent_ctx,
            &req,
        )
        .expect("idempotent replay succeeds");
        assert!(!replay.mutated);
        assert_eq!(replay.envelope["result"], first.envelope["result"]);
        assert!(is_submission_hidden_by_privacy(
            &mfa.onboarding,
            &mfa.privacy,
            "sub-del-2"
        ));

        // Fresh key + stale expected_version -> 409 VERSION_CONFLICT without undeleting
        let stale_req = delete_request("proj-alpha", "sub-del-2", 2, "idem-del-stale", None);
        let err_cas = handle_submission_delete(
            &mut mfa.onboarding,
            &mut mfa.privacy,
            &mfa.authority,
            &mut agent_ctx,
            &stale_req,
        )
        .expect_err("stale expected_version must conflict");
        assert_eq!(err_cas.status, 409);
        assert_eq!(err_cas.code, "VERSION_CONFLICT");

        // Fresh key + current version (3) -> 409 INVALID_STATE (already deleted) without undeleting
        let dup_req = delete_request("proj-alpha", "sub-del-2", 3, "idem-del-dup", None);
        let err_dup = handle_submission_delete(
            &mut mfa.onboarding,
            &mut mfa.privacy,
            &mfa.authority,
            &mut agent_ctx,
            &dup_req,
        )
        .expect_err("second delete on deleted submission must fail");
        assert_eq!(err_dup.status, 409);
        assert_eq!(err_dup.code, "INVALID_STATE");
        assert_eq!(err_dup.detail_code, "SUBMISSION_ALREADY_DELETED");
        assert!(is_submission_hidden_by_privacy(
            &mfa.onboarding,
            &mfa.privacy,
            "sub-del-2"
        ));
    }
}
