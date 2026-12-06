//! DEV-27 Wave 2 (S5 ownership): Onboarding Start, Idempotent Resume & Frozen Form Read
//! (`CR-04.onboarding.start.v1`, `CR-04.onboarding.resume.v1`, `CR-04.form.read.v1`).
//!
//! Security & architectural invariants:
//! - Role-free capability checks only (`OnboardingCapability::OnboardingSelf` / `SubmissionSelf`).
//! - Server-derived monotonic `entry_generation` assigned exclusively on new attempt creation.
//! - Atomic `AttributionTouchRecord` created in the same mutation as `OnboardingSubmissionRecord`
//!   using declared synthetic observed routes only (never fabricating observed attribution, never
//!   creating `AccessGrant`s).
//! - `CR-04.onboarding.resume.v1` NEVER increments `version`, `entry_generation`, or `expires_at`.
//! - `CR-04.form.read.v1` strictly enforces tenant + subject ownership and reads the EXACT frozen
//!   `(form_id, form_version)` bound to `submission_id`.
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains, zero ambient clock calls).

use super::{
    OnboardingContext, OnboardingOutcome, SecurityReferencesInput, WireScopeSelector,
    check_idempotency, ensure_not_bootstrap, format_utc_rfc3339, fresh_id, push_audit_event,
    push_event, record_commit_receipt, sha256_payload_hex, store_idempotency, wrap_ok,
    model::{
        AttributionTouchRecord, DEFAULT_SUBMISSION_TTL_SECS, OnboardingCapability, OnboardingError,
        OnboardingState, OnboardingSubmissionRecord, SubmissionState, has_capability,
        is_valid_opaque_id, resolve_choice_label, resolve_localized_text,
    },
};
use serde::Deserialize;
use serde_json::{Value, json};

const CMD_ONBOARDING_START: &str = "CR-04.onboarding.start.v1";
const CMD_ONBOARDING_RESUME: &str = "CR-04.onboarding.resume.v1";
const AUDIT_ONBOARDING_START: &str = "dev27.onboarding.start.v1";
const AUDIT_ONBOARDING_RESUME: &str = "dev27.onboarding.resume.v1";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OnboardingCommunityInput {
    community_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OnboardingLifecycleRequest {
    request_id: String,
    scope: WireScopeSelector,
    input: OnboardingCommunityInput,
    idempotency_key: String,
    expected_version: u64,
    #[serde(default)]
    security_references: Option<SecurityReferencesInput>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FormReadInput {
    submission_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FormReadRequest {
    request_id: String,
    scope: WireScopeSelector,
    input: FormReadInput,
    #[serde(default)]
    security_references: Option<SecurityReferencesInput>,
}

fn validate_lifecycle_request(
    req: &OnboardingLifecycleRequest,
) -> Result<(String, String), OnboardingError> {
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
    if !is_valid_opaque_id(&req.input.community_id) {
        return Err(OnboardingError::invalid_request_field(
            "INVALID_COMMUNITY_ID",
            "input.community_id",
            "FORMAT",
        ));
    }
    let (tenant_id, _resource_id) = req.scope.require_tenant_scope()?;
    if let Some(ref scope_cid) = req.scope.community_id {
        if scope_cid != &req.input.community_id {
            return Err(OnboardingError::invalid_request_field(
                "SCOPE_COMMUNITY_MISMATCH",
                "input.community_id",
                "FORMAT",
            ));
        }
    }
    let _ = &req.security_references;
    Ok((tenant_id, req.input.community_id.clone()))
}

fn latest_submission_id_for_scope(
    onboarding: &OnboardingState,
    tenant_id: &str,
    community_id: &str,
    subject_id: &str,
) -> Option<String> {
    onboarding
        .submissions
        .values()
        .filter(|s| {
            s.tenant_id == tenant_id
                && s.community_id == community_id
                && s.subject_id == subject_id
        })
        .max_by_key(|s| (s.entry_generation, s.created_at_secs))
        .map(|s| s.submission_id.clone())
}

fn next_action_for_state(state: SubmissionState) -> &'static str {
    match state {
        SubmissionState::InProgress => "COMPLETE",
        SubmissionState::Submitted => "SUPPORT",
        SubmissionState::Expired => "UNAVAILABLE",
    }
}

fn submission_attempt_result(sub: &OnboardingSubmissionRecord) -> Value {
    json!({
        "submission_id": sub.submission_id,
        "form_version": sub.form_version,
        "version": sub.version,
        "state": sub.state.as_str(),
        "next_action": next_action_for_state(sub.state),
        "initial_space_policy_id": sub.initial_space_policy_id,
        "initial_space_policy_revision": sub.initial_space_policy_revision,
        "last_activity_at": format_utc_rfc3339(sub.last_activity_at_secs),
        "expires_at": format_utc_rfc3339(sub.expires_at_secs),
    })
}

/// Handles `CR-04.onboarding.start.v1` (creates frozen attempt + atomic `AttributionTouchRecord`).
pub fn handle_onboarding_start(
    onboarding: &mut OnboardingState,
    ctx: &mut OnboardingContext<'_>,
    req_val: &Value,
) -> Result<OnboardingOutcome, OnboardingError> {
    ensure_not_bootstrap(ctx)?;
    let req: OnboardingLifecycleRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| OnboardingError::invalid_request("INVALID_ONBOARDING_START_REQUEST"))?;
    let (tenant_id, community_id) = validate_lifecycle_request(&req)?;

    let payload_sha = sha256_payload_hex(
        CMD_ONBOARDING_START,
        &json!({
            "tenant_id": &tenant_id,
            "community_id": &community_id,
            "expected_version": req.expected_version,
        }),
    );
    if let Some(prev) = check_idempotency(
        onboarding,
        CMD_ONBOARDING_START,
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

    let Some(comm) = onboarding.communities.get(&community_id).cloned() else {
        return Err(OnboardingError::not_found("COMMUNITY_NOT_FOUND"));
    };
    if comm.tenant_id != tenant_id {
        return Err(OnboardingError::not_found("COMMUNITY_NOT_FOUND"));
    }

    if !has_capability(
        onboarding,
        ctx.subject_id,
        &tenant_id,
        &community_id,
        OnboardingCapability::OnboardingSelf,
    ) {
        return Err(OnboardingError::forbidden("ONBOARDING_SELF_FORBIDDEN"));
    }

    let (Some(current_form_id), Some(current_form_version), Some(current_rules_version)) = (
        comm.current_form_id.clone(),
        comm.current_form_version,
        comm.current_rules_version,
    ) else {
        return Err(OnboardingError::unavailable("COMMUNITY_FORM_UNCONFIGURED"));
    };
    if onboarding
        .get_form_version(&current_form_id, current_form_version)
        .is_none()
    {
        return Err(OnboardingError::unavailable("COMMUNITY_FORM_UNCONFIGURED"));
    }

    if let Some(existing_id) =
        latest_submission_id_for_scope(onboarding, &tenant_id, &community_id, ctx.subject_id)
    {
        if let Some(existing) = onboarding.submissions.get_mut(&existing_id) {
            match existing.state {
                SubmissionState::InProgress => {
                    if ctx.now_secs >= existing.expires_at_secs {
                        existing.state = SubmissionState::Expired;
                        if existing.expiry_reason.is_none() {
                            existing.expiry_reason = Some("TTL_EXPIRED".to_owned());
                        }
                    } else {
                        let snapshot = submission_attempt_result(existing);
                        return Ok(OnboardingOutcome::read_only(wrap_ok(
                            &req.request_id,
                            snapshot,
                            ctx.correlation_id,
                        )));
                    }
                }
                SubmissionState::Submitted => {
                    return Err(OnboardingError::invalid_state(
                        "SUBMISSION_ALREADY_SUBMITTED",
                    ));
                }
                SubmissionState::Expired => {}
            }
        }
    }

    let entry_generation = onboarding
        .submissions
        .values()
        .filter(|s| {
            s.tenant_id == tenant_id
                && s.community_id == community_id
                && s.subject_id == ctx.subject_id
        })
        .map(|s| s.entry_generation)
        .max()
        .unwrap_or(0)
        .saturating_add(1);

    let submission_id = fresh_id(onboarding, "sub-onb");
    let expires_at_secs = ctx.now_secs.saturating_add(DEFAULT_SUBMISSION_TTL_SECS);
    let submission = OnboardingSubmissionRecord {
        submission_id: submission_id.clone(),
        tenant_id: tenant_id.clone(),
        community_id: community_id.clone(),
        subject_id: ctx.subject_id.to_owned(),
        form_id: current_form_id.clone(),
        form_version: current_form_version,
        rules_version: current_rules_version,
        entry_generation,
        state: SubmissionState::InProgress,
        version: 1,
        answer: None,
        accepted_rules: false,
        rules_accepted_at_secs: None,
        initial_space_policy_id: comm.initial_space_policy_id.clone(),
        initial_space_policy_revision: comm.initial_space_policy_revision,
        expiry_reason: None,
        created_at_secs: ctx.now_secs,
        last_activity_at_secs: ctx.now_secs,
        expires_at_secs,
        submitted_at_secs: None,
    };

    let result = submission_attempt_result(&submission);
    onboarding
        .submissions
        .insert(submission_id.clone(), submission);

    // Atomic initial AttributionTouchRecord (ZERO AccessGrant created).
    let observed_route = onboarding
        .lookup_observed_route(&community_id, ctx.subject_id)
        .cloned();
    let touch_id = fresh_id(onboarding, "touch-onb");
    let (observed_invite, campaign_id, campaign_revision, observed_synthetic, observed_at_secs) =
        match observed_route {
            Some(route) => {
                let has_observed =
                    route.observed_invite.is_some() || route.campaign_id.is_some();
                (
                    route.observed_invite,
                    route.campaign_id,
                    route.campaign_revision,
                    route.observed_synthetic,
                    if has_observed {
                        Some(ctx.now_secs)
                    } else {
                        None
                    },
                )
            }
            None => (None, None, None, false, None),
        };

    onboarding.attribution_touches.insert(
        submission_id.clone(),
        AttributionTouchRecord {
            touch_id,
            submission_id: submission_id.clone(),
            tenant_id: tenant_id.clone(),
            community_id: community_id.clone(),
            subject_id: ctx.subject_id.to_owned(),
            observed_invite,
            campaign_id,
            campaign_revision,
            observed_synthetic,
            observed_at_secs,
            self_report: None,
            self_reported_at_secs: None,
            created_at_secs: ctx.now_secs,
        },
    );

    store_idempotency(
        onboarding,
        CMD_ONBOARDING_START,
        ctx.subject_id,
        &req.idempotency_key,
        payload_sha,
        result.clone(),
        ctx.now_secs,
    );
    let _receipt_id = record_commit_receipt(
        onboarding,
        CMD_ONBOARDING_START,
        ctx,
        &tenant_id,
        &submission_id,
        1,
    );
    push_audit_event(
        onboarding,
        ctx,
        AUDIT_ONBOARDING_START,
        &tenant_id,
        &submission_id,
        "STARTED",
    );
    push_event(
        onboarding,
        "onboarding.attempt.started",
        &tenant_id,
        &community_id,
        &submission_id,
        ctx,
        json!({
            "form_id": current_form_id,
            "form_version": current_form_version,
            "rules_version": current_rules_version,
            "entry_generation": entry_generation,
        }),
    );

    Ok(OnboardingOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

/// Handles `CR-04.onboarding.resume.v1`.
/// MUST NEVER increment `version`, create a new `entry_generation`, or extend `expires_at`.
pub fn handle_onboarding_resume(
    onboarding: &mut OnboardingState,
    ctx: &mut OnboardingContext<'_>,
    req_val: &Value,
) -> Result<OnboardingOutcome, OnboardingError> {
    ensure_not_bootstrap(ctx)?;
    let req: OnboardingLifecycleRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| OnboardingError::invalid_request("INVALID_ONBOARDING_RESUME_REQUEST"))?;
    let (tenant_id, community_id) = validate_lifecycle_request(&req)?;

    let payload_sha = sha256_payload_hex(
        CMD_ONBOARDING_RESUME,
        &json!({
            "tenant_id": &tenant_id,
            "community_id": &community_id,
            "expected_version": req.expected_version,
        }),
    );
    if let Some(prev) = check_idempotency(
        onboarding,
        CMD_ONBOARDING_RESUME,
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

    let Some(comm) = onboarding.communities.get(&community_id) else {
        return Err(OnboardingError::not_found("COMMUNITY_NOT_FOUND"));
    };
    if comm.tenant_id != tenant_id {
        return Err(OnboardingError::not_found("COMMUNITY_NOT_FOUND"));
    }

    if !has_capability(
        onboarding,
        ctx.subject_id,
        &tenant_id,
        &community_id,
        OnboardingCapability::OnboardingSelf,
    ) {
        return Err(OnboardingError::forbidden("ONBOARDING_SELF_FORBIDDEN"));
    }

    let Some(sub_id) =
        latest_submission_id_for_scope(onboarding, &tenant_id, &community_id, ctx.subject_id)
    else {
        return Err(OnboardingError::not_found("SUBMISSION_NOT_FOUND"));
    };

    let (result, expired_now, sub_version) = {
        let Some(sub) = onboarding.submissions.get_mut(&sub_id) else {
            return Err(OnboardingError::not_found("SUBMISSION_NOT_FOUND"));
        };
        let mut transitioned = false;
        if sub.state == SubmissionState::InProgress && ctx.now_secs >= sub.expires_at_secs {
            sub.state = SubmissionState::Expired;
            if sub.expiry_reason.is_none() {
                sub.expiry_reason = Some("TTL_EXPIRED".to_owned());
            }
            transitioned = true;
        }
        (submission_attempt_result(sub), transitioned, sub.version)
    };

    store_idempotency(
        onboarding,
        CMD_ONBOARDING_RESUME,
        ctx.subject_id,
        &req.idempotency_key,
        payload_sha,
        result.clone(),
        ctx.now_secs,
    );

    if expired_now {
        let _receipt_id = record_commit_receipt(
            onboarding,
            CMD_ONBOARDING_RESUME,
            ctx,
            &tenant_id,
            &sub_id,
            sub_version,
        );
        push_audit_event(
            onboarding,
            ctx,
            AUDIT_ONBOARDING_RESUME,
            &tenant_id,
            &sub_id,
            "EXPIRED_ON_RESUME",
        );
        push_event(
            onboarding,
            "onboarding.attempt.expired",
            &tenant_id,
            &community_id,
            &sub_id,
            ctx,
            json!({ "reason": "TTL_EXPIRED" }),
        );
    } else {
        push_audit_event(
            onboarding,
            ctx,
            AUDIT_ONBOARDING_RESUME,
            &tenant_id,
            &sub_id,
            "RESUMED",
        );
    }

    Ok(OnboardingOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

/// Handles `CR-04.form.read.v1` (reads the exact frozen `FormVersion` bound to `submission_id`).
pub fn handle_form_read(
    onboarding: &OnboardingState,
    ctx: &OnboardingContext<'_>,
    req_val: &Value,
) -> Result<OnboardingOutcome, OnboardingError> {
    ensure_not_bootstrap(ctx)?;
    let req: FormReadRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| OnboardingError::invalid_request("INVALID_FORM_READ_REQUEST"))?;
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
    if !has_capability(
        onboarding,
        ctx.subject_id,
        &tenant_id,
        &sub.community_id,
        OnboardingCapability::SubmissionSelf,
    ) {
        return Err(OnboardingError::forbidden("SUBMISSION_SELF_FORBIDDEN"));
    }
    if sub.subject_id != ctx.subject_id {
        return Err(OnboardingError::forbidden("SUBMISSION_OWNERSHIP_FORBIDDEN"));
    }

    let Some(form_ver) = onboarding.get_form_version(&sub.form_id, sub.form_version) else {
        return Err(OnboardingError::not_found("FROZEN_FORM_VERSION_NOT_FOUND"));
    };

    let (rules_text, resolved_locale, locale_fallback) =
        resolve_localized_text(&form_ver.rules_i18n, ctx.locale);

    let choices_json: Vec<Value> = form_ver
        .choices
        .iter()
        .map(|c| {
            json!({
                "choice_id": c.choice_id,
                "label": resolve_choice_label(c, ctx.locale),
                "kind": c.kind.as_str(),
            })
        })
        .collect();

    let result = json!({
        "form_id": form_ver.form_id,
        "version": form_ver.version,
        "rules_text": rules_text,
        "choices": choices_json,
        "locale": resolved_locale,
        "locale_fallback": locale_fallback,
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
    use crate::core_ops::onboarding::model::{
        ChoiceKind, DEV27_SEED_TS_SECS, FormChoiceRecord, FormVersionRecord, FormVersionState,
        LocalizedText, RulesVersionRecord, SUBJECT_APPLICANT_2, ensure_synthetic_dev27_fixtures,
        serialize_form_text,
    };

    fn seeded_state() -> OnboardingState {
        let mut mfa = crate::mfa::MfaState::default();
        ensure_synthetic_dev27_fixtures(&mut mfa);
        mfa.onboarding
    }

    fn make_ctx<'a>(
        subject_id: &'a str,
        locale: &'a str,
        now_secs: i64,
    ) -> OnboardingContext<'a> {
        OnboardingContext {
            subject_id,
            provider_subject: "92501",
            audience_bot_id: "bot-dev25-alpha",
            session_id: "sess-test-1",
            session_purpose: "STANDARD",
            session_expires_at_secs: now_secs + 3600,
            locale,
            correlation_id: "corr-s5-test",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
            audit_events: Vec::new(),
        }
    }

    fn start_req(tenant_id: &str, community_id: &str, idem: &str) -> Value {
        json!({
            "request_id": format!("req-start-{idem}"),
            "scope": { "kind": "TENANT", "tenant_id": tenant_id },
            "input": { "community_id": community_id },
            "idempotency_key": idem,
            "expected_version": 1,
        })
    }

    fn resume_req(tenant_id: &str, community_id: &str, idem: &str, expected_ver: u64) -> Value {
        json!({
            "request_id": format!("req-resume-{idem}"),
            "scope": { "kind": "TENANT", "tenant_id": tenant_id },
            "input": { "community_id": community_id },
            "idempotency_key": idem,
            "expected_version": expected_ver,
        })
    }

    fn form_read_req(tenant_id: &str, submission_id: &str) -> Value {
        json!({
            "request_id": "req-form-read-1",
            "scope": { "kind": "TENANT", "tenant_id": tenant_id },
            "input": { "submission_id": submission_id },
        })
    }

    fn publish_gamma_v1(ob: &mut OnboardingState, now: i64) {
        let ru_v1 = serialize_form_text(
            "Заголовок Gamma v1",
            "Введение Gamma v1",
            "Откуда вы узнали о Gamma?",
            "Правила Gamma ревизия 1.",
        );
        let en_v1 = serialize_form_text(
            "Gamma Heading v1",
            "Gamma Intro v1",
            "How did you hear about Gamma?",
            "Gamma Rules rev 1.",
        );
        let i18n_v1 = LocalizedText {
            ru: ru_v1.clone(),
            en: Some(en_v1),
        };
        ob.forms.insert(
            OnboardingState::form_version_key("form-gamma", 1),
            FormVersionRecord {
                form_id: "form-gamma".to_owned(),
                community_id: "comm-gamma".to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                version: 1,
                state: FormVersionState::Published,
                rules_text: ru_v1.clone(),
                rules_i18n: i18n_v1.clone(),
                choices: vec![
                    FormChoiceRecord {
                        choice_id: "g-known".to_owned(),
                        label: "Канал Gamma".to_owned(),
                        kind: ChoiceKind::Known,
                        label_i18n: Some(LocalizedText {
                            ru: "Канал Gamma".to_owned(),
                            en: Some("Gamma Channel".to_owned()),
                        }),
                    },
                    FormChoiceRecord {
                        choice_id: "g-other".to_owned(),
                        label: "Другое".to_owned(),
                        kind: ChoiceKind::Other,
                        label_i18n: Some(LocalizedText {
                            ru: "Другое".to_owned(),
                            en: Some("Other".to_owned()),
                        }),
                    },
                    FormChoiceRecord {
                        choice_id: "g-unknown".to_owned(),
                        label: "Неизвестно".to_owned(),
                        kind: ChoiceKind::Unknown,
                        label_i18n: Some(LocalizedText {
                            ru: "Неизвестно".to_owned(),
                            en: Some("Unknown".to_owned()),
                        }),
                    },
                ],
                rules_version: Some(1),
                created_at_secs: now,
                updated_at_secs: now,
                published_at_secs: Some(now),
                retired_at_secs: None,
            },
        );
        ob.rules_versions.insert(
            OnboardingState::rules_version_key("comm-gamma", 1),
            RulesVersionRecord {
                community_id: "comm-gamma".to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                rules_version: 1,
                form_id: "form-gamma".to_owned(),
                form_version: 1,
                rules_text: ru_v1,
                rules_i18n: i18n_v1,
                rules_body_ru: "Правила Gamma ревизия 1.".to_owned(),
                rules_body_en: Some("Gamma Rules rev 1.".to_owned()),
                published_at_secs: now,
            },
        );
        if let Some(c) = ob.communities.get_mut("comm-gamma") {
            c.current_form_id = Some("form-gamma".to_owned());
            c.current_form_version = Some(1);
            c.current_rules_version = Some(1);
        }
    }

    #[test]
    fn start_rejects_unconfigured_and_creates_frozen_attempt_with_atomic_touch() {
        let mut ob = seeded_state();
        let now = DEV27_SEED_TS_SECS + 100;
        let mut ctx = make_ctx("subj-dev25-applicant", "ru", now);

        // Unconfigured comm-gamma must fail with 503 TEMPORARILY_UNAVAILABLE
        let err = handle_onboarding_start(&mut ob, &mut ctx, &start_req("proj-alpha", "comm-gamma", "idem-unconf"))
            .expect_err("unconfigured community must fail");
        assert_eq!(err.status, 503);
        assert_eq!(err.code, "TEMPORARILY_UNAVAILABLE");
        assert_eq!(err.detail_code, "COMMUNITY_FORM_UNCONFIGURED");

        // Publish comm-gamma v1 and start -> creates IN_PROGRESS v1 + observed synthetic touch
        publish_gamma_v1(&mut ob, now);
        let out = handle_onboarding_start(&mut ob, &mut ctx, &start_req("proj-alpha", "comm-gamma", "idem-g1"))
            .expect("published community start must succeed");
        assert!(out.mutated);
        let res = &out.envelope["result"];
        let sub_id = res["submission_id"].as_str().expect("submission_id").to_owned();
        assert_eq!(res["form_version"], 1);
        assert_eq!(res["version"], 1);
        assert_eq!(res["state"], "IN_PROGRESS");
        assert_eq!(res["next_action"], "COMPLETE");
        assert_eq!(res["initial_space_policy_id"], "isp-gamma");
        assert_eq!(res["initial_space_policy_revision"], 1);

        let touch = ob
            .attribution_touches
            .get(&sub_id)
            .expect("atomic touch must exist");
        assert_eq!(touch.observed_invite.as_deref(), Some("invite-gamma-synth-01"));
        assert_eq!(touch.campaign_id.as_deref(), Some("camp-gamma-synth-01"));
        assert!(touch.observed_synthetic);
        assert_eq!(touch.observed_at_secs, Some(now));
        assert!(touch.self_report.is_none());

        // Second start with new idempotency key returns existing frozen snapshot read-only without duplicate
        let out2 = handle_onboarding_start(&mut ob, &mut ctx, &start_req("proj-alpha", "comm-gamma", "idem-g2"))
            .expect("existing active attempt returned");
        assert!(!out2.mutated);
        assert_eq!(out2.envelope["result"]["submission_id"], sub_id);
        assert_eq!(out2.envelope["result"]["version"], 1);
        assert_eq!(ob.submissions.len(), 1);

        // Start on comm-alpha creates touch with observed fields = None / false
        let out_alpha = handle_onboarding_start(&mut ob, &mut ctx, &start_req("proj-alpha", "comm-alpha", "idem-a1"))
            .expect("comm-alpha start");
        let alpha_sub_id = out_alpha.envelope["result"]["submission_id"]
            .as_str()
            .expect("alpha sub id");
        let alpha_touch = ob
            .attribution_touches
            .get(alpha_sub_id)
            .expect("alpha touch");
        assert!(alpha_touch.observed_invite.is_none());
        assert!(alpha_touch.campaign_id.is_none());
        assert!(!alpha_touch.observed_synthetic);
        assert!(alpha_touch.observed_at_secs.is_none());
    }

    #[test]
    fn frozen_form_refs_survive_subsequent_publish_and_localize_cleanly() {
        let mut ob = seeded_state();
        let now = DEV27_SEED_TS_SECS + 100;
        publish_gamma_v1(&mut ob, now);

        let mut ctx_ru = make_ctx("subj-dev25-applicant", "ru", now);
        let started = handle_onboarding_start(
            &mut ob,
            &mut ctx_ru,
            &start_req("proj-alpha", "comm-gamma", "idem-freeze-1"),
        )
        .expect("start v1");
        let sub_v1 = started.envelope["result"]["submission_id"]
            .as_str()
            .expect("sub_v1")
            .to_owned();

        // Publish v2 with different rules & choices and advance community current pointer
        let ru_v2 = serialize_form_text("Заголовок v2", "Введение v2", "Вопрос v2?", "Новые правила v2.");
        let en_v2 = serialize_form_text("Heading v2", "Intro v2", "Question v2?", "New rules v2.");
        ob.forms.insert(
            OnboardingState::form_version_key("form-gamma", 2),
            FormVersionRecord {
                form_id: "form-gamma".to_owned(),
                community_id: "comm-gamma".to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                version: 2,
                state: FormVersionState::Published,
                rules_text: ru_v2.clone(),
                rules_i18n: LocalizedText {
                    ru: ru_v2,
                    en: Some(en_v2),
                },
                choices: vec![
                    FormChoiceRecord {
                        choice_id: "g-v2-other".to_owned(),
                        label: "Иное v2".to_owned(),
                        kind: ChoiceKind::Other,
                        label_i18n: None,
                    },
                    FormChoiceRecord {
                        choice_id: "g-v2-unknown".to_owned(),
                        label: "Неизвестно v2".to_owned(),
                        kind: ChoiceKind::Unknown,
                        label_i18n: None,
                    },
                ],
                rules_version: Some(2),
                created_at_secs: now + 10,
                updated_at_secs: now + 10,
                published_at_secs: Some(now + 10),
                retired_at_secs: None,
            },
        );
        if let Some(c) = ob.communities.get_mut("comm-gamma") {
            c.current_form_version = Some(2);
            c.current_rules_version = Some(2);
        }

        // Reading frozen form for sub_v1 MUST still return v1 (EN localized)
        let ctx_en = make_ctx("subj-dev25-applicant", "en", now + 20);
        let read_v1 = handle_form_read(&ob, &ctx_en, &form_read_req("proj-alpha", &sub_v1))
            .expect("frozen v1 form read");
        assert!(!read_v1.mutated);
        assert_eq!(read_v1.envelope["result"]["form_id"], "form-gamma");
        assert_eq!(read_v1.envelope["result"]["version"], 1);
        assert_eq!(read_v1.envelope["result"]["locale"], "en");
        assert_eq!(read_v1.envelope["result"]["locale_fallback"], false);
        assert!(
            read_v1.envelope["result"]["rules_text"]
                .as_str()
                .unwrap_or("")
                .contains("Gamma Rules rev 1.")
        );
        assert_eq!(read_v1.envelope["result"]["choices"][0]["label"], "Gamma Channel");

        // Second applicant starting now receives v2
        let mut ctx_app2 = make_ctx(SUBJECT_APPLICANT_2, "ru", now + 30);
        let started_v2 = handle_onboarding_start(
            &mut ob,
            &mut ctx_app2,
            &start_req("proj-alpha", "comm-gamma", "idem-app2"),
        )
        .expect("app2 starts v2");
        assert_eq!(started_v2.envelope["result"]["form_version"], 2);
    }

    #[test]
    fn resume_preserves_version_and_expiry_and_detects_ttl_expiration() {
        let mut ob = seeded_state();
        let now = DEV27_SEED_TS_SECS + 500;
        let mut ctx = make_ctx("subj-dev25-applicant", "ru", now);

        let started = handle_onboarding_start(
            &mut ob,
            &mut ctx,
            &start_req("proj-alpha", "comm-alpha", "idem-res-1"),
        )
        .expect("start alpha");
        let sub_id = started.envelope["result"]["submission_id"]
            .as_str()
            .expect("sub id")
            .to_owned();
        let orig_expires = started.envelope["result"]["expires_at"]
            .as_str()
            .expect("expires")
            .to_owned();
        let orig_last_act = started.envelope["result"]["last_activity_at"]
            .as_str()
            .expect("last_act")
            .to_owned();

        // Resume 1 hour later: version, entry_generation, last_activity_at, expires_at MUST NOT change
        let mut ctx_later = make_ctx("subj-dev25-applicant", "ru", now + 3600);
        let resumed = handle_onboarding_resume(
            &mut ob,
            &mut ctx_later,
            &resume_req("proj-alpha", "comm-alpha", "idem-res-2", 1),
        )
        .expect("resume active");
        assert_eq!(resumed.envelope["result"]["submission_id"], sub_id);
        assert_eq!(resumed.envelope["result"]["version"], 1);
        assert_eq!(resumed.envelope["result"]["state"], "IN_PROGRESS");
        assert_eq!(resumed.envelope["result"]["next_action"], "COMPLETE");
        assert_eq!(resumed.envelope["result"]["expires_at"], orig_expires);
        assert_eq!(resumed.envelope["result"]["last_activity_at"], orig_last_act);
        assert_eq!(ob.submissions[&sub_id].entry_generation, 1);

        // Advance past TTL: resume marks EXPIRED without bumping version/expiry
        let past_ttl = now + DEFAULT_SUBMISSION_TTL_SECS + 10;
        let mut ctx_expired = make_ctx("subj-dev25-applicant", "ru", past_ttl);
        let resumed_exp = handle_onboarding_resume(
            &mut ob,
            &mut ctx_expired,
            &resume_req("proj-alpha", "comm-alpha", "idem-res-3", 1),
        )
        .expect("resume detects expiry");
        assert_eq!(resumed_exp.envelope["result"]["state"], "EXPIRED");
        assert_eq!(resumed_exp.envelope["result"]["next_action"], "UNAVAILABLE");
        assert_eq!(resumed_exp.envelope["result"]["version"], 1);
        assert_eq!(resumed_exp.envelope["result"]["expires_at"], orig_expires);
        assert_eq!(
            ob.submissions[&sub_id].expiry_reason.as_deref(),
            Some("TTL_EXPIRED")
        );

        // Fresh start after expiry creates entry_generation = 2, version = 1
        let restarted = handle_onboarding_start(
            &mut ob,
            &mut ctx_expired,
            &start_req("proj-alpha", "comm-alpha", "idem-res-4"),
        )
        .expect("restart after expiry");
        let sub_id_2 = restarted.envelope["result"]["submission_id"]
            .as_str()
            .expect("sub2")
            .to_owned();
        assert_ne!(sub_id_2, sub_id);
        assert_eq!(restarted.envelope["result"]["state"], "IN_PROGRESS");
        assert_eq!(restarted.envelope["result"]["version"], 1);
        assert_eq!(ob.submissions[&sub_id_2].entry_generation, 2);
    }

    #[test]
    fn form_read_rejects_foreign_subject_and_foreign_tenant() {
        let mut ob = seeded_state();
        let now = DEV27_SEED_TS_SECS + 100;
        let mut ctx1 = make_ctx("subj-dev25-applicant", "ru", now);

        let started = handle_onboarding_start(
            &mut ob,
            &mut ctx1,
            &start_req("proj-alpha", "comm-alpha", "idem-iso-1"),
        )
        .expect("applicant 1 start");
        let sub_id = started.envelope["result"]["submission_id"]
            .as_str()
            .expect("sub id")
            .to_owned();

        // Different applicant in same tenant MUST receive 403 FORBIDDEN
        let ctx_other_app = make_ctx(SUBJECT_APPLICANT_2, "ru", now);
        let err_subj = handle_form_read(&ob, &ctx_other_app, &form_read_req("proj-alpha", &sub_id))
            .expect_err("foreign subject must be rejected");
        assert_eq!(err_subj.status, 403);
        assert_eq!(err_subj.detail_code, "SUBMISSION_OWNERSHIP_FORBIDDEN");

        // Foreign tenant MUST receive 404 NOT_FOUND without leaking existence
        let ctx_foreign = make_ctx("subj-dev25-foreign", "en", now);
        let err_tenant = handle_form_read(&ob, &ctx_foreign, &form_read_req("proj-beta", &sub_id))
            .expect_err("foreign tenant must receive NOT_FOUND");
        assert_eq!(err_tenant.status, 404);
        assert_eq!(err_tenant.code, "NOT_FOUND");
    }
}
