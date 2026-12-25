//! DEV-28 Wave 2 (S5 ownership): `CR-05.source.read.v1`, `CR-13.submission.correct.v1`,
//! and `CR-13.correction.read.v1` with strict `source.answer.read` vs `source.aggregate.read`
//! isolation, frozen `FormVersion` choice validation, and DEV-22 watermark synchronization.
//!
//! Security & architectural invariants:
//! - Strictly rejects `BOOTSTRAP_RESTRICTED` sessions (`403 FORBIDDEN`).
//! - `CR-05.source.read.v1` requires explicit `OnboardingCapability::SourceAnswerRead` and
//!   denies `source.aggregate.read`-only holders (`analytics_only_admin`, `owner` without
//!   `SourceAnswerRead`) with `403 FORBIDDEN` (`CAPABILITY_REQUIRED`).
//! - Deleted / `DELETION_PENDING` submissions are immediately hidden (`404 NOT_FOUND` on read,
//!   `409 INVALID_STATE` on correction).
//! - `CR-13.submission.correct.v1` validates strictly against the **frozen** `(form_id, form_version)`,
//!   enforces `1..=120` Unicode scalars on `OTHER`, rejects non-empty `other_text` on `KNOWN`/`UNKNOWN`,
//!   enforces CAS `expected_version`, preserves `observed_invite`/`campaign_id`/`campaign_revision`/
//!   `first_touch`/`entry_generation`/grants/membership, syncs DEV-22 sealed 5-lane watermark, and
//!   bumps `analytics_watermark_epoch`.
//! - `CR-13.correction.read.v1` returns honest `APPLYING` + `["restore_barrier"]` until confirmed,
//!   and NEVER exposes removed or corrected answer text.
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains, zero ambient clock calls).

use super::{
    OnboardingContext, OnboardingOutcome, SecurityReferencesInput, WireScopeSelector,
    check_idempotency, ensure_not_bootstrap, push_audit_event, push_event, record_commit_receipt,
    sha256_payload_hex, store_idempotency, wrap_ok,
    model::{
        AttributionTouchHistoryRecord, ChoiceKind, CorrectionHistoryRecord, OnboardingCapability,
        OnboardingError, OnboardingState, OnboardingSubmissionRecord, SourceAnswer,
        SubmissionState, has_capability, has_tenant_capability, is_valid_opaque_id,
        validate_source_answer,
    },
};
use crate::{
    authority::model::AuthorityState,
    privacy::{
        correction::{record_onboarding_privacy_action, watermark_id_for_correction},
        model::{
            CorrectionActionKind, CorrectionJobStatus, PrivacyError, PrivacyState, WatermarkState,
        },
        register::ConsumerLane,
    },
};
use serde::Deserialize;
use serde_json::{Value, json};

const CMD_SUBMISSION_CORRECT: &str = "CR-13.submission.correct.v1";
const AUDIT_SUBMISSION_CORRECT: &str = "dev28.submission.correct.v1";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SourceReadInput {
    submission_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SourceReadRequest {
    request_id: String,
    scope: WireScopeSelector,
    input: SourceReadInput,
    #[serde(default)]
    security_references: Option<SecurityReferencesInput>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SubmissionCorrectInput {
    submission_id: String,
    answer: SourceAnswer,
    #[serde(default)]
    reason_code: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SubmissionCorrectRequest {
    request_id: String,
    scope: WireScopeSelector,
    input: SubmissionCorrectInput,
    idempotency_key: String,
    expected_version: u64,
    #[serde(default)]
    security_references: Option<SecurityReferencesInput>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CorrectionReadInput {
    correction_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CorrectionReadRequest {
    request_id: String,
    scope: WireScopeSelector,
    input: CorrectionReadInput,
    #[serde(default)]
    security_references: Option<SecurityReferencesInput>,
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
        PrivacyError::Expired => OnboardingError::challenge_expired("PRIVACY_EXPIRED"),
        _ => OnboardingError::invalid_state("PRIVACY_ACTION_INVALID_STATE"),
    }
}

fn latest_touch_history_index(
    history: &[AttributionTouchHistoryRecord],
    sub: &OnboardingSubmissionRecord,
) -> Option<usize> {
    let mut best: Option<(usize, i64, &str)> = None;
    for (idx, item) in history.iter().enumerate() {
        let same_scope = item.tenant_id == sub.tenant_id
            && item.community_id == sub.community_id
            && item.subject_id == sub.subject_id;
        if !same_scope {
            continue;
        }
        let matches_attempt = item.submission_id.as_deref() == Some(sub.submission_id.as_str())
            || item.entry_generation == sub.entry_generation;
        if !matches_attempt {
            continue;
        }
        let is_newer = match best {
            None => true,
            Some((_, best_ts, best_id)) => {
                (item.accepted_at_secs, item.evidence_id.as_str()) > (best_ts, best_id)
            }
        };
        if is_newer {
            best = Some((idx, item.accepted_at_secs, item.evidence_id.as_str()));
        }
    }
    best.map(|(idx, _, _)| idx)
}

pub(super) fn lookup_mapping_category_tag<'a>(
    onboarding: &'a OnboardingState,
    tenant_id: &str,
    community_id: &str,
    observed_invite: Option<&str>,
    campaign_id: Option<&str>,
    campaign_revision: Option<u64>,
) -> Option<&'a str> {
    for mapping in onboarding.campaign_mappings.values() {
        if mapping.tenant_id != tenant_id || mapping.community_id != community_id {
            continue;
        }
        if let Some(rev) = campaign_revision {
            if mapping.revision != rev {
                continue;
            }
        }
        for rule in &mapping.routes {
            if let Some(inv) = observed_invite {
                if rule.observed_invite == inv {
                    return Some(rule.category_tag.as_str());
                }
            }
            if let Some(cid) = campaign_id {
                if rule.campaign_id == cid {
                    return Some(rule.category_tag.as_str());
                }
            }
        }
    }
    None
}

pub(super) fn derive_self_report_category_tag(choice_id: &str, kind: ChoiceKind) -> Option<&str> {
    if kind != ChoiceKind::Known {
        return None;
    }
    match choice_id {
        "ch-telegram-channel" | "ch-tg" => Some("telegram_channel"),
        "ch-friend-referral" => Some("member_referral"),
        "ch-yt" => Some("youtube"),
        "ch-partner" => Some("partner"),
        other => Some(other),
    }
}

fn remaining_lane_projection_name(lane: ConsumerLane) -> &'static str {
    match lane {
        ConsumerLane::Source => "source",
        ConsumerLane::Projection => "projection",
        ConsumerLane::Jobs => "jobs",
        ConsumerLane::Cache => "cache",
        ConsumerLane::Restore => "restore_barrier",
    }
}

/// Handles `CR-05.source.read.v1` (strictly requires `source.answer.read`; rejects deleted submissions).
pub(crate) fn handle_source_read(
    onboarding: &OnboardingState,
    privacy: &PrivacyState,
    ctx: &OnboardingContext<'_>,
    req_val: &Value,
) -> Result<OnboardingOutcome, OnboardingError> {
    ensure_not_bootstrap(ctx)?;
    let req: SourceReadRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| OnboardingError::invalid_request("INVALID_SOURCE_READ_REQUEST"))?;
    if !is_valid_opaque_id(&req.request_id) {
        return Err(OnboardingError::invalid_request_field(
            "INVALID_REQUEST_ID",
            "request_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.input.submission_id) {
        return Err(OnboardingError::invalid_request_field(
            "INVALID_SUBMISSION_ID",
            "input.submission_id",
            "FORMAT",
        ));
    }
    let (tenant_id, _resource_id) = req.scope.require_tenant_scope()?;
    let _ = &req.security_references;

    let Some(sub) = onboarding.submissions.get(&req.input.submission_id) else {
        return Err(OnboardingError::not_found("SUBMISSION_NOT_FOUND"));
    };
    if sub.tenant_id != tenant_id {
        return Err(OnboardingError::not_found("SUBMISSION_NOT_FOUND"));
    }

    // Strict capability split: `source.aggregate.read` NEVER grants `CR-05.source.read.v1`.
    if !has_capability(
        onboarding,
        ctx.subject_id,
        &tenant_id,
        &sub.community_id,
        OnboardingCapability::SourceAnswerRead,
    ) {
        return Err(OnboardingError::forbidden("CAPABILITY_REQUIRED"));
    }

    // Cross-subject access requires `SubmissionPrivacyAgent` in addition to `SourceAnswerRead`.
    if sub.subject_id != ctx.subject_id
        && !has_capability(
            onboarding,
            ctx.subject_id,
            &tenant_id,
            &sub.community_id,
            OnboardingCapability::SubmissionPrivacyAgent,
        )
    {
        return Err(OnboardingError::forbidden("SUBMISSION_OWNERSHIP_FORBIDDEN"));
    }

    if super::privacy_bridge::is_submission_hidden_by_privacy(
        onboarding,
        privacy,
        &sub.submission_id,
    ) {
        return Err(OnboardingError::not_found("SUBMISSION_DELETED"));
    }

    if sub.state != SubmissionState::Submitted {
        return Err(OnboardingError::invalid_state("SUBMISSION_NOT_SUBMITTED"));
    }
    let Some(ref answer) = sub.answer else {
        return Err(OnboardingError::invalid_state("SUBMISSION_ANSWER_MISSING"));
    };

    let touch = onboarding.attribution_touches.get(&sub.submission_id);
    let latest_hist = latest_touch_history_index(&onboarding.touch_history, sub)
        .and_then(|idx| onboarding.touch_history.get(idx));

    let observed_invite = touch
        .and_then(|t| t.observed_invite.as_deref())
        .or_else(|| latest_hist.and_then(|h| h.observed_invite.as_deref()));
    let observed_campaign_id = touch
        .and_then(|t| t.campaign_id.as_deref())
        .or_else(|| latest_hist.and_then(|h| h.campaign_id.as_deref()));
    let observed_campaign_rev = touch
        .and_then(|t| t.campaign_revision)
        .or_else(|| latest_hist.and_then(|h| h.campaign_revision));
    let observed_category_tag = latest_hist
        .and_then(|h| h.observed_category_tag.as_deref())
        .or_else(|| {
            lookup_mapping_category_tag(
                onboarding,
                &sub.tenant_id,
                &sub.community_id,
                observed_invite,
                observed_campaign_id,
                observed_campaign_rev,
            )
        });

    let frozen_choice = onboarding
        .get_form_version(&sub.form_id, sub.form_version)
        .and_then(|fv| fv.choices.iter().find(|c| c.choice_id == answer.choice_id));
    let self_report_choice_kind = frozen_choice.map(|c| c.kind);
    let self_report_category_tag =
        frozen_choice.and_then(|c| derive_self_report_category_tag(&c.choice_id, c.kind));

    let quality = super::campaign_mapping::classify_evidence_quality(
        observed_invite,
        observed_campaign_id,
        observed_category_tag,
        self_report_choice_kind,
        self_report_category_tag,
    );

    let result = json!({
        "submission_id": sub.submission_id,
        "form_version": sub.form_version,
        "answer": answer,
        "observed_campaign_id": observed_campaign_id,
        "quality": quality,
    });

    Ok(OnboardingOutcome::read_only(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

/// Handles `CR-13.submission.correct.v1` (strictly requires owner `submission.self` or
/// `submission.self_or_privacy_agent`, CAS `expected_version`, frozen `FormVersion` choices,
/// and DEV-22 sealed 5-lane watermark).
pub(crate) fn handle_submission_correct(
    onboarding: &mut OnboardingState,
    privacy: &mut PrivacyState,
    authority: &AuthorityState,
    ctx: &mut OnboardingContext<'_>,
    req_val: &Value,
) -> Result<OnboardingOutcome, OnboardingError> {
    ensure_not_bootstrap(ctx)?;
    let req: SubmissionCorrectRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| OnboardingError::invalid_request("INVALID_SUBMISSION_CORRECT_REQUEST"))?;
    if !is_valid_opaque_id(&req.request_id) {
        return Err(OnboardingError::invalid_request_field(
            "INVALID_REQUEST_ID",
            "request_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.idempotency_key) {
        return Err(OnboardingError::invalid_request_field(
            "INVALID_IDEMPOTENCY_KEY",
            "idempotency_key",
            "FORMAT",
        ));
    }
    if req.expected_version < 1 {
        return Err(OnboardingError::invalid_request_field(
            "INVALID_EXPECTED_VERSION",
            "expected_version",
            "RANGE",
        ));
    }
    if !is_valid_opaque_id(&req.input.submission_id) {
        return Err(OnboardingError::invalid_request_field(
            "INVALID_SUBMISSION_ID",
            "input.submission_id",
            "FORMAT",
        ));
    }
    if let Some(ref rc) = req.input.reason_code {
        if !is_valid_opaque_id(rc) {
            return Err(OnboardingError::invalid_request_field(
                "INVALID_REASON_CODE",
                "input.reason_code",
                "FORMAT",
            ));
        }
    }
    let (tenant_id, _resource_id) = req.scope.require_tenant_scope()?;
    let _ = &req.security_references;

    let Some(sub_snap) = onboarding.submissions.get(&req.input.submission_id).cloned() else {
        return Err(OnboardingError::not_found("SUBMISSION_NOT_FOUND"));
    };
    if sub_snap.tenant_id != tenant_id
        || req.scope.community_id.as_ref().is_some_and(|cid| cid != &sub_snap.community_id)
    {
        return Err(OnboardingError::not_found("SUBMISSION_NOT_FOUND"));
    }

    let is_privacy_agent = has_capability(
        onboarding,
        ctx.subject_id,
        &tenant_id,
        &sub_snap.community_id,
        OnboardingCapability::SubmissionPrivacyAgent,
    );
    let is_self_owner = sub_snap.subject_id == ctx.subject_id
        && has_capability(
            onboarding,
            ctx.subject_id,
            &tenant_id,
            &sub_snap.community_id,
            OnboardingCapability::SubmissionSelf,
        );
    if !is_privacy_agent && !is_self_owner {
        return Err(OnboardingError::forbidden("SUBMISSION_CORRECT_FORBIDDEN"));
    }

    // Immediate deletion guard (also prevents post-delete idempotency replay leakage).
    if super::privacy_bridge::is_submission_hidden_by_privacy(
        onboarding,
        privacy,
        &sub_snap.submission_id,
    ) {
        return Err(OnboardingError::invalid_state("SUBMISSION_DELETED"));
    }

    let payload_sha = sha256_payload_hex(
        CMD_SUBMISSION_CORRECT,
        &json!({
            "tenant_id": &tenant_id,
            "submission_id": &req.input.submission_id,
            "answer": &req.input.answer,
            "reason_code": &req.input.reason_code,
            "expected_version": req.expected_version,
        }),
    );
    if let Some(prev) = check_idempotency(
        onboarding,
        CMD_SUBMISSION_CORRECT,
        ctx.subject_id,
        &req.idempotency_key,
        &payload_sha,
    )? {
        return Ok(OnboardingOutcome::read_only(wrap_ok(
            &req.request_id,
            prev,
            ctx.correlation_id,
        )));
    }

    if sub_snap.state != SubmissionState::Submitted {
        return Err(OnboardingError::invalid_state("SUBMISSION_NOT_SUBMITTED"));
    }
    if let Some(ext) = onboarding.sub_ext(&sub_snap.submission_id) {
        if ext.reused_from_submission_id.is_some() {
            return Err(OnboardingError::invalid_state(
                "REUSED_FORM_NOT_CORRECTABLE_DIRECTLY",
            ));
        }
    }
    if req.expected_version != sub_snap.version {
        return Err(OnboardingError::version_conflict(
            "SUBMISSION_VERSION_CONFLICT",
        ));
    }

    // Validate strictly against the FROZEN `(sub.form_id, sub.form_version)` choices.
    let Some(form_ver) = onboarding.get_form_version(&sub_snap.form_id, sub_snap.form_version)
    else {
        return Err(OnboardingError::not_found("FROZEN_FORM_VERSION_NOT_FOUND"));
    };
    let normalized_answer = validate_source_answer(&req.input.answer, &form_ver.choices)?;
    let selected_choice = form_ver
        .choices
        .iter()
        .find(|c| c.choice_id == normalized_answer.choice_id)
        .ok_or_else(|| {
            OnboardingError::invalid_request_field(
                "ANSWER_CHOICE_NOT_FOUND",
                "input.answer.choice_id",
                "FORMAT",
            )
        })?;
    if selected_choice.kind == ChoiceKind::Other && normalized_answer.other_text.is_none() {
        return Err(OnboardingError::invalid_request_field(
            "OTHER_TEXT_REQUIRED",
            "input.answer.other_text",
            "REQUIRED",
        ));
    }

    let new_version = req
        .expected_version
        .checked_add(1)
        .ok_or_else(|| OnboardingError::invalid_state("VERSION_OVERFLOW"))?;

    // Sync into DEV-22 PrivacyState and seal 5-lane watermark + CorrectionJob.
    super::privacy_bridge::sync_submission_to_privacy(
        onboarding,
        privacy,
        &sub_snap.submission_id,
        ctx.now_secs,
    )?;
    let (correction_id, _privacy_rev) = record_onboarding_privacy_action(
        privacy,
        authority,
        &tenant_id,
        &sub_snap.submission_id,
        ctx.subject_id,
        &sub_snap.subject_id,
        &normalized_answer.choice_id,
        CorrectionActionKind::Correct,
        ctx.now_secs,
        req.input.reason_code.as_deref(),
    )
    .map_err(map_privacy_error)?;
    let privacy_watermark_id = watermark_id_for_correction(privacy, &correction_id)
        .unwrap_or("")
        .to_owned();

    // Apply correction to OnboardingSubmissionRecord without altering frozen refs or grants.
    let prev_answer = sub_snap.answer.clone();
    if let Some(sub_mut) = onboarding.submissions.get_mut(&sub_snap.submission_id) {
        sub_mut.answer = Some(normalized_answer.clone());
        sub_mut.version = new_version;
        sub_mut.last_activity_at_secs = ctx.now_secs;
    }

    // Update self_report on AttributionTouchRecord WITHOUT touching observed route/campaign.
    if let Some(touch) = onboarding.attribution_touches.get_mut(&sub_snap.submission_id) {
        touch.self_report = Some(normalized_answer.clone());
        touch.self_reported_at_secs = Some(ctx.now_secs);
    }

    // Update self_report on last_touch in touch_history WITHOUT modifying first_touch or observed fields.
    if let Some(last_idx) = latest_touch_history_index(&onboarding.touch_history, &sub_snap) {
        if let Some(last_touch) = onboarding.touch_history.get_mut(last_idx) {
            last_touch.self_report = Some(normalized_answer.clone());
        }
    }

    onboarding.correction_records.insert(
        correction_id.clone(),
        CorrectionHistoryRecord {
            correction_id: correction_id.clone(),
            submission_id: sub_snap.submission_id.clone(),
            tenant_id: tenant_id.clone(),
            community_id: sub_snap.community_id.clone(),
            subject_id: sub_snap.subject_id.clone(),
            action_kind: "CORRECT".to_owned(),
            prev_answer,
            new_answer: Some(normalized_answer.clone()),
            reason_code: req.input.reason_code.clone(),
            actor_subject_id: ctx.subject_id.to_owned(),
            recorded_at_secs: ctx.now_secs,
            privacy_watermark_id,
            version: new_version,
        },
    );

    {
        let ext = onboarding.ensure_sub_ext_mut(&sub_snap.submission_id);
        ext.correction_count = ext.correction_count.saturating_add(1);
        ext.last_corrected_at_secs = Some(ctx.now_secs);
        ext.last_correction_id = Some(correction_id.clone());
    }

    let _watermark_epoch =
        onboarding.bump_analytics_watermark(ctx.now_secs, "CORRECTION_APPLIED");

    let result = json!({
        "submission_id": sub_snap.submission_id,
        "version": new_version,
        "state": "CORRECTED",
        "correction_id": correction_id,
    });

    store_idempotency(
        onboarding,
        CMD_SUBMISSION_CORRECT,
        ctx.subject_id,
        &req.idempotency_key,
        payload_sha,
        result.clone(),
        ctx.now_secs,
    );
    let _receipt_id = record_commit_receipt(
        onboarding,
        CMD_SUBMISSION_CORRECT,
        ctx,
        &tenant_id,
        &sub_snap.submission_id,
        new_version,
    );
    push_audit_event(
        onboarding,
        ctx,
        AUDIT_SUBMISSION_CORRECT,
        &tenant_id,
        &sub_snap.submission_id,
        "CORRECTED",
    );
    push_event(
        onboarding,
        "onboarding.submission.corrected",
        &tenant_id,
        &sub_snap.community_id,
        &sub_snap.submission_id,
        ctx,
        json!({
            "correction_id": correction_id,
            "version": new_version,
            "form_version": sub_snap.form_version,
            "choice_id": normalized_answer.choice_id,
        }),
    );

    Ok(OnboardingOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

/// Handles `CR-13.correction.read.v1` (returns honest `APPLYING` + `remaining_projections`
/// until restore barrier confirms; never leaks removed answer text).
pub(crate) fn handle_correction_read(
    onboarding: &OnboardingState,
    privacy: &PrivacyState,
    ctx: &OnboardingContext<'_>,
    req_val: &Value,
) -> Result<OnboardingOutcome, OnboardingError> {
    ensure_not_bootstrap(ctx)?;
    let req: CorrectionReadRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| OnboardingError::invalid_request("INVALID_CORRECTION_READ_REQUEST"))?;
    if !is_valid_opaque_id(&req.request_id) {
        return Err(OnboardingError::invalid_request_field(
            "INVALID_REQUEST_ID",
            "request_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.input.correction_id) {
        return Err(OnboardingError::invalid_request_field(
            "INVALID_CORRECTION_ID",
            "input.correction_id",
            "FORMAT",
        ));
    }
    let (tenant_id, _resource_id) = req.scope.require_tenant_scope()?;
    let _ = &req.security_references;

    let rec_opt = onboarding.correction_records.get(&req.input.correction_id);
    let job_opt = privacy.correction_jobs.get(&req.input.correction_id);

    if let Some(rec) = rec_opt {
        if rec.tenant_id != tenant_id {
            return Err(OnboardingError::not_found("CORRECTION_NOT_FOUND"));
        }
        let allowed = has_capability(
            onboarding,
            ctx.subject_id,
            &tenant_id,
            &rec.community_id,
            OnboardingCapability::SubmissionPrivacyAgent,
        ) || (rec.subject_id == ctx.subject_id
            && (has_capability(
                onboarding,
                ctx.subject_id,
                &tenant_id,
                &rec.community_id,
                OnboardingCapability::SubmissionSelf,
            ) || has_capability(
                onboarding,
                ctx.subject_id,
                &tenant_id,
                &rec.community_id,
                OnboardingCapability::HomeRead,
            )));
        if !allowed {
            return Err(OnboardingError::forbidden("CORRECTION_READ_FORBIDDEN"));
        }
    } else if let Some(job) = job_opt {
        if job.scope.tenant_id() != Some(tenant_id.as_str()) {
            return Err(OnboardingError::not_found("CORRECTION_NOT_FOUND"));
        }
        let allowed = job.owner_subject_id == ctx.subject_id
            || has_tenant_capability(
                onboarding,
                ctx.subject_id,
                &tenant_id,
                OnboardingCapability::SubmissionPrivacyAgent,
            );
        if !allowed {
            return Err(OnboardingError::forbidden("CORRECTION_READ_FORBIDDEN"));
        }
    } else {
        return Err(OnboardingError::not_found("CORRECTION_NOT_FOUND"));
    }

    let (state_str, version, remaining_projections): (&'static str, u64, Vec<&'static str>) =
        if let Some(job) = job_opt {
            let wm_confirmed = privacy
                .watermarks
                .get(&job.watermark_id)
                .is_some_and(|w| w.state == WatermarkState::Confirmed)
                || privacy
                    .restore_barrier
                    .applied_watermark_ids
                    .contains(&job.watermark_id);

            match job.status {
                CorrectionJobStatus::Confirmed => ("CONFIRMED", job.version.max(1), Vec::new()),
                CorrectionJobStatus::Failed => {
                    let rem: Vec<&'static str> = job
                        .remaining_consumers
                        .iter()
                        .copied()
                        .map(remaining_lane_projection_name)
                        .collect();
                    ("FAILED", job.version.max(1), rem)
                }
                CorrectionJobStatus::Accepted | CorrectionJobStatus::Applying => {
                    if wm_confirmed && job.remaining_consumers.is_empty() {
                        ("CONFIRMED", job.version.max(1), Vec::new())
                    } else {
                        let mut rem: Vec<&'static str> = job
                            .remaining_consumers
                            .iter()
                            .copied()
                            .map(remaining_lane_projection_name)
                            .collect();
                        if rem.is_empty() {
                            rem.push("restore_barrier");
                        }
                        ("APPLYING", job.version.max(1), rem)
                    }
                }
            }
        } else {
            let rec = rec_opt.expect("checked above");
            let wm_confirmed = privacy
                .watermarks
                .get(&rec.privacy_watermark_id)
                .is_some_and(|w| w.state == WatermarkState::Confirmed)
                || privacy
                    .restore_barrier
                    .applied_watermark_ids
                    .contains(&rec.privacy_watermark_id);
            if wm_confirmed {
                ("CONFIRMED", rec.version.max(1), Vec::new())
            } else {
                ("APPLYING", rec.version.max(1), vec!["restore_barrier"])
            }
        };

    // Strictly closed schema result — ZERO answer body or removed text included.
    let result = json!({
        "correction_id": req.input.correction_id,
        "state": state_str,
        "version": version,
        "remaining_projections": remaining_projections,
    });

    Ok(OnboardingOutcome::read_only(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core_ops::onboarding::model::{
            AttributionTouchRecord, DEV27_SEED_TS_SECS, FormChoiceRecord, FormVersionRecord,
            FormVersionState, LocalizedText, SUBJECT_ANALYTICS_ADMIN, SUBJECT_APPLICANT_2,
            SUBJECT_PRIVACY_AGENT, SubmissionPrivacyStatus, ensure_synthetic_dev27_fixtures,
            serialize_form_text,
        },
        privacy::correction::confirm_onboarding_restore_barrier,
    };

    fn seeded_mfa() -> crate::mfa::MfaState {
        let mut mfa = crate::mfa::MfaState::default();
        ensure_synthetic_dev27_fixtures(&mut mfa);
        mfa
    }

    fn make_ctx<'a>(subject_id: &'a str, now_secs: i64) -> OnboardingContext<'a> {
        OnboardingContext {
            subject_id,
            provider_subject: "92501",
            audience_bot_id: "bot-dev25-alpha",
            session_id: "sess-s5-dev28",
            session_purpose: "STANDARD",
            session_expires_at_secs: now_secs + 3600,
            locale: "ru",
            correlation_id: "corr-s5-dev28",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
            audit_events: Vec::new(),
        }
    }

    fn seed_submitted_alpha(
        mfa: &mut crate::mfa::MfaState,
        sub_id: &str,
        subject_id: &str,
        now: i64,
    ) {
        mfa.onboarding.submissions.insert(
            sub_id.to_owned(),
            OnboardingSubmissionRecord {
                submission_id: sub_id.to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                subject_id: subject_id.to_owned(),
                form_id: "form-alpha-v1".to_owned(),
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
                rules_accepted_at_secs: Some(now),
                initial_space_policy_id: "isp-alpha".to_owned(),
                initial_space_policy_revision: 1,
                expiry_reason: None,
                created_at_secs: now - 30,
                last_activity_at_secs: now,
                expires_at_secs: now + 604_800,
                submitted_at_secs: Some(now),
            },
        );
        mfa.onboarding.attribution_touches.insert(
            sub_id.to_owned(),
            AttributionTouchRecord {
                touch_id: format!("touch-{sub_id}"),
                submission_id: sub_id.to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                subject_id: subject_id.to_owned(),
                observed_invite: Some("invite-alpha-obs-01".to_owned()),
                campaign_id: Some("camp-alpha-obs-01".to_owned()),
                campaign_revision: Some(1),
                observed_synthetic: true,
                observed_at_secs: Some(now - 30),
                self_report: Some(SourceAnswer {
                    choice_id: "ch-telegram-channel".to_owned(),
                    other_text: None,
                }),
                self_reported_at_secs: Some(now),
                created_at_secs: now - 30,
            },
        );
        // First touch (earlier observed route) + last touch (later self-report)
        mfa.onboarding
            .touch_history
            .push(AttributionTouchHistoryRecord {
                evidence_id: format!("ev-first-{sub_id}"),
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                subject_id: subject_id.to_owned(),
                entry_generation: 1,
                submission_id: Some(sub_id.to_owned()),
                dedup_key: format!("dk-first-{sub_id}"),
                observed_invite: Some("invite-first-keep".to_owned()),
                campaign_id: Some("camp-first-keep".to_owned()),
                campaign_revision: Some(1),
                observed_category_tag: Some("telegram_channel".to_owned()),
                observed_synthetic: true,
                provenance: "OBSERVED_CONTEXT".to_owned(),
                observed_at_secs: Some(now - 30),
                accepted_at_secs: now - 30,
                self_report: None,
                is_reused_form: false,
            });
        mfa.onboarding
            .touch_history
            .push(AttributionTouchHistoryRecord {
                evidence_id: format!("ev-last-{sub_id}"),
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                subject_id: subject_id.to_owned(),
                entry_generation: 1,
                submission_id: Some(sub_id.to_owned()),
                dedup_key: format!("dk-last-{sub_id}"),
                observed_invite: Some("invite-alpha-obs-01".to_owned()),
                campaign_id: Some("camp-alpha-obs-01".to_owned()),
                campaign_revision: Some(1),
                observed_category_tag: Some("telegram_channel".to_owned()),
                observed_synthetic: true,
                provenance: "SELF_REPORTED".to_owned(),
                observed_at_secs: Some(now - 30),
                accepted_at_secs: now,
                self_report: Some(SourceAnswer {
                    choice_id: "ch-telegram-channel".to_owned(),
                    other_text: None,
                }),
                is_reused_form: false,
            });
    }

    fn source_read_req(tenant_id: &str, submission_id: &str) -> Value {
        json!({
            "request_id": "req-src-read-1",
            "scope": { "kind": "TENANT", "tenant_id": tenant_id },
            "input": { "submission_id": submission_id },
        })
    }

    fn correct_req(
        tenant_id: &str,
        submission_id: &str,
        choice_id: &str,
        other_text: Option<&str>,
        expected_version: u64,
        idem: &str,
    ) -> Value {
        let answer = match other_text {
            Some(txt) => json!({ "choice_id": choice_id, "other_text": txt }),
            None => json!({ "choice_id": choice_id }),
        };
        json!({
            "request_id": format!("req-corr-{idem}"),
            "scope": { "kind": "TENANT", "tenant_id": tenant_id },
            "input": {
                "submission_id": submission_id,
                "answer": answer,
                "reason_code": "USER_CORRECTION",
            },
            "idempotency_key": idem,
            "expected_version": expected_version,
        })
    }

    fn corr_read_req(tenant_id: &str, correction_id: &str) -> Value {
        json!({
            "request_id": "req-corr-read-1",
            "scope": { "kind": "TENANT", "tenant_id": tenant_id },
            "input": { "correction_id": correction_id },
        })
    }

    #[test]
    fn source_read_enforces_capability_split_cross_subject_and_post_delete_denial() {
        let mut mfa = seeded_mfa();
        let now = DEV27_SEED_TS_SECS + 100;
        seed_submitted_alpha(&mut mfa, "sub-alpha-1", "subj-dev25-applicant", now);

        // analytics_only_admin (has SourceAggregateRead ONLY) MUST be denied 403 CAPABILITY_REQUIRED
        let ctx_analyst = make_ctx(SUBJECT_ANALYTICS_ADMIN, now);
        let err_analyst = handle_source_read(
            &mfa.onboarding,
            &mfa.privacy,
            &ctx_analyst,
            &source_read_req("proj-alpha", "sub-alpha-1"),
        )
        .expect_err("analytics_only_admin must be denied");
        assert_eq!(err_analyst.status, 403);
        assert_eq!(err_analyst.detail_code, "CAPABILITY_REQUIRED");

        // owner (has SourceAggregateRead, NO SourceAnswerRead) MUST be denied 403 CAPABILITY_REQUIRED
        let ctx_owner = make_ctx("subj-dev25-owner", now);
        let err_owner = handle_source_read(
            &mfa.onboarding,
            &mfa.privacy,
            &ctx_owner,
            &source_read_req("proj-alpha", "sub-alpha-1"),
        )
        .expect_err("owner without SourceAnswerRead must be denied");
        assert_eq!(err_owner.status, 403);
        assert_eq!(err_owner.detail_code, "CAPABILITY_REQUIRED");

        // applicant_2 (has SourceAnswerRead for own only, NO PrivacyAgent) denied on applicant's submission
        let ctx_app2 = make_ctx(SUBJECT_APPLICANT_2, now);
        let err_app2 = handle_source_read(
            &mfa.onboarding,
            &mfa.privacy,
            &ctx_app2,
            &source_read_req("proj-alpha", "sub-alpha-1"),
        )
        .expect_err("cross-subject applicant must be denied");
        assert_eq!(err_app2.status, 403);
        assert_eq!(err_app2.detail_code, "SUBMISSION_OWNERSHIP_FORBIDDEN");

        // Foreign tenant denied 404 NOT_FOUND
        let ctx_foreign = make_ctx("subj-dev25-foreign", now);
        let err_foreign = handle_source_read(
            &mfa.onboarding,
            &mfa.privacy,
            &ctx_foreign,
            &source_read_req("proj-beta", "sub-alpha-1"),
        )
        .expect_err("foreign tenant must receive 404");
        assert_eq!(err_foreign.status, 404);

        // Owner applicant succeeds with strictly closed 5-field result
        let ctx_self = make_ctx("subj-dev25-applicant", now);
        let ok_self = handle_source_read(
            &mfa.onboarding,
            &mfa.privacy,
            &ctx_self,
            &source_read_req("proj-alpha", "sub-alpha-1"),
        )
        .expect("applicant reads own source answer");
        let res = &ok_self.envelope["result"];
        assert_eq!(res["submission_id"], "sub-alpha-1");
        assert_eq!(res["form_version"], 1);
        assert_eq!(res["answer"]["choice_id"], "ch-telegram-channel");
        assert_eq!(res["observed_campaign_id"], "camp-alpha-obs-01");
        assert!(matches!(
            res["quality"].as_str(),
            Some("OBSERVED" | "SELF_REPORTED" | "CONFLICT" | "UNKNOWN")
        ));

        // Privacy agent succeeds
        let ctx_agent = make_ctx(SUBJECT_PRIVACY_AGENT, now);
        let ok_agent = handle_source_read(
            &mfa.onboarding,
            &mfa.privacy,
            &ctx_agent,
            &source_read_req("proj-alpha", "sub-alpha-1"),
        )
        .expect("privacy_agent reads source answer");
        assert_eq!(ok_agent.envelope["result"]["submission_id"], "sub-alpha-1");

        // Post-delete read MUST fail immediately with 404 SUBMISSION_DELETED
        mfa.onboarding
            .ensure_sub_ext_mut("sub-alpha-1")
            .deletion_status = SubmissionPrivacyStatus::DeletionPending;
        let err_del = handle_source_read(
            &mfa.onboarding,
            &mfa.privacy,
            &ctx_self,
            &source_read_req("proj-alpha", "sub-alpha-1"),
        )
        .expect_err("deleted submission read must fail");
        assert_eq!(err_del.status, 404);
        assert_eq!(err_del.detail_code, "SUBMISSION_DELETED");
    }

    #[test]
    fn correction_enforces_frozen_form_other_cap_cas_preserves_observed_and_bumps_watermark() {
        let mut mfa = seeded_mfa();
        let now = DEV27_SEED_TS_SECS + 200;
        seed_submitted_alpha(&mut mfa, "sub-corr-1", "subj-dev25-applicant", now);

        // Publish a newer form v2 with choice "ch-v2-only" to prove frozen v1 enforcement!
        let v2_text = serialize_form_text("H2", "I2", "Q2", "R2");
        mfa.onboarding.forms.insert(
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
                        label: "Только в v2".to_owned(),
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
                rules_version: Some(2),
                created_at_secs: now + 5,
                updated_at_secs: now + 5,
                published_at_secs: Some(now + 5),
                retired_at_secs: None,
            },
        );
        if let Some(c) = mfa.onboarding.communities.get_mut("comm-alpha") {
            c.current_form_version = Some(2);
        }

        let mut ctx = make_ctx("subj-dev25-applicant", now + 10);

        // 1. Choice from newer v2 MUST be rejected against frozen v1
        let err_v2 = handle_submission_correct(
            &mut mfa.onboarding,
            &mut mfa.privacy,
            &mfa.authority,
            &mut ctx,
            &correct_req("proj-alpha", "sub-corr-1", "ch-v2-only", None, 2, "idem-v2"),
        )
        .expect_err("newer form version choice must be rejected");
        assert_eq!(err_v2.status, 400);
        assert_eq!(err_v2.detail_code, "ANSWER_CHOICE_NOT_FOUND");

        // 2. OTHER with missing or > 120 Unicode scalars other_text MUST fail 400
        let err_other_empty = handle_submission_correct(
            &mut mfa.onboarding,
            &mut mfa.privacy,
            &mfa.authority,
            &mut ctx,
            &correct_req("proj-alpha", "sub-corr-1", "ch-other", None, 2, "idem-empty"),
        )
        .expect_err("OTHER requires non-empty other_text");
        assert_eq!(err_other_empty.status, 400);
        assert_eq!(err_other_empty.detail_code, "OTHER_TEXT_REQUIRED");

        let too_long = "я".repeat(121);
        let err_other_long = handle_submission_correct(
            &mut mfa.onboarding,
            &mut mfa.privacy,
            &mfa.authority,
            &mut ctx,
            &correct_req(
                "proj-alpha",
                "sub-corr-1",
                "ch-other",
                Some(&too_long),
                2,
                "idem-121",
            ),
        )
        .expect_err("OTHER > 120 Unicode scalars must fail");
        assert_eq!(err_other_long.status, 400);
        assert_eq!(err_other_long.detail_code, "OTHER_TEXT_TOO_LONG");

        // 3. Stale expected_version MUST fail 409 VERSION_CONFLICT
        let err_cas = handle_submission_correct(
            &mut mfa.onboarding,
            &mut mfa.privacy,
            &mfa.authority,
            &mut ctx,
            &correct_req(
                "proj-alpha",
                "sub-corr-1",
                "ch-friend-referral",
                None,
                1,
                "idem-cas",
            ),
        )
        .expect_err("stale expected_version must conflict");
        assert_eq!(err_cas.status, 409);
        assert_eq!(err_cas.code, "VERSION_CONFLICT");

        // 4. Valid correction with exact 120 Unicode scalars OTHER succeeds, bumps version & watermark,
        //    preserves observed route & first_touch, and transitions APPLYING -> CONFIRMED after barrier!
        let exact_120 = "й".repeat(120);
        let prev_epoch = mfa.onboarding.analytics_watermark_epoch;
        let ok = handle_submission_correct(
            &mut mfa.onboarding,
            &mut mfa.privacy,
            &mfa.authority,
            &mut ctx,
            &correct_req(
                "proj-alpha",
                "sub-corr-1",
                "ch-other",
                Some(&exact_120),
                2,
                "idem-ok-1",
            ),
        )
        .expect("valid correction must succeed");
        assert!(ok.mutated);
        let res = &ok.envelope["result"];
        assert_eq!(res["submission_id"], "sub-corr-1");
        assert_eq!(res["version"], 3);
        assert_eq!(res["state"], "CORRECTED");
        let corr_id = res["correction_id"].as_str().expect("correction_id").to_owned();

        // Watermark bumped
        assert!(mfa.onboarding.analytics_watermark_epoch > prev_epoch);
        assert_eq!(mfa.onboarding.last_recalc_reason, "CORRECTION_APPLIED");

        // Observed route & first_touch strictly preserved
        let touch = &mfa.onboarding.attribution_touches["sub-corr-1"];
        assert_eq!(touch.observed_invite.as_deref(), Some("invite-alpha-obs-01"));
        assert_eq!(touch.campaign_id.as_deref(), Some("camp-alpha-obs-01"));
        assert_eq!(
            touch.self_report.as_ref().map(|a| a.choice_id.as_str()),
            Some("ch-other")
        );
        assert_eq!(mfa.onboarding.touch_history[0].self_report, None);
        assert_eq!(
            mfa.onboarding.touch_history[0].observed_invite.as_deref(),
            Some("invite-first-keep")
        );
        assert_eq!(
            mfa.onboarding.touch_history[1]
                .self_report
                .as_ref()
                .map(|a| a.choice_id.as_str()),
            Some("ch-other")
        );

        // CR-13.correction.read.v1 returns APPLYING + ["restore_barrier"] and ZERO answer text
        let read_applying = handle_correction_read(
            &mfa.onboarding,
            &mfa.privacy,
            &ctx,
            &corr_read_req("proj-alpha", &corr_id),
        )
        .expect("correction read applying");
        assert_eq!(read_applying.envelope["result"]["state"], "APPLYING");
        assert_eq!(
            read_applying.envelope["result"]["remaining_projections"],
            json!(["restore_barrier"])
        );
        assert!(!read_applying.envelope.to_string().contains(&exact_120));

        // After restore barrier confirmation -> CONFIRMED + []
        confirm_onboarding_restore_barrier(&mut mfa.privacy, Some(&corr_id), now + 20)
            .expect("confirm restore barrier");
        let read_confirmed = handle_correction_read(
            &mfa.onboarding,
            &mfa.privacy,
            &ctx,
            &corr_read_req("proj-alpha", &corr_id),
        )
        .expect("correction read confirmed");
        assert_eq!(read_confirmed.envelope["result"]["state"], "CONFIRMED");
        assert_eq!(
            read_confirmed.envelope["result"]["remaining_projections"],
            json!([])
        );

        // Post-delete correction rejected 409 INVALID_STATE
        mfa.onboarding
            .ensure_sub_ext_mut("sub-corr-1")
            .deletion_status = SubmissionPrivacyStatus::DeletionPending;
        let err_del = handle_submission_correct(
            &mut mfa.onboarding,
            &mut mfa.privacy,
            &mfa.authority,
            &mut ctx,
            &correct_req(
                "proj-alpha",
                "sub-corr-1",
                "ch-friend-referral",
                None,
                3,
                "idem-after-del",
            ),
        )
        .expect_err("correction after deletion must fail");
        assert_eq!(err_del.status, 409);
        assert_eq!(err_del.detail_code, "SUBMISSION_DELETED");
    }
}
