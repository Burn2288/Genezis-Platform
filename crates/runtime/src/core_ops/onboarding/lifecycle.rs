//! DEV-27/DEV-28 (S4 ownership in DEV-28): Onboarding Start, Idempotent Resume,
//! Frozen Form Read, Confirmed Entry Generation Binding & `REUSED_FORM` Receipt Creation
//! (`CR-04.onboarding.start.v1`, `CR-04.onboarding.resume.v1`, `CR-04.form.read.v1`).
//!
//! Security & architectural invariants:
//! - Role-free capability checks only (`OnboardingCapability::OnboardingSelf` / `SubmissionSelf`).
//! - `entry_generation` is derived strictly from `reentry::current_entry_generation(...)`;
//!   retrying after `TTL_EXPIRED` or `POLICY_REPLACED` stays in the SAME confirmed
//!   `entry_generation` and increments `SubmissionExtRecord::attempt_seq` instead.
//! - `REUSED_FORM` triggers ONLY when `ReentryPolicy::IfRulesChanged` holds, a newer
//!   confirmed `entry_generation > existing.entry_generation` exists, the prior non-deleted
//!   `SUBMITTED` submission matches current `(form_id, form_version, rules_version)`, and
//!   `!community.mandatory_rules_replacement` — emitting a fresh `v1` `SUBMITTED` receipt
//!   conforming strictly to `CR-04.onboarding.start.v1.schema.json` and preserving prior
//!   `first_touch` history.
//! - `CR-04.onboarding.resume.v1` NEVER increments `version`, `entry_generation`, or `expires_at`.
//! - `CR-04.form.read.v1` strictly enforces tenant + subject ownership, privacy deletion hiding,
//!   and reads the EXACT frozen `(form_id, form_version)` bound to `submission_id`.
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains, zero ambient clock calls).

use super::{
    OnboardingContext, OnboardingOutcome, SecurityReferencesInput, WireScopeSelector,
    check_idempotency, ensure_not_bootstrap, format_utc_rfc3339, fresh_id, push_audit_event,
    push_event, record_commit_receipt, sha256_payload_hex, store_idempotency, wrap_ok,
    model::{
        AttributionTouchHistoryRecord, AttributionTouchRecord, DEFAULT_SUBMISSION_TTL_SECS,
        OnboardingCapability, OnboardingError, OnboardingState, OnboardingSubmissionRecord,
        ReentryPolicy, SubmissionState, has_capability, is_valid_opaque_id, resolve_choice_label,
        resolve_localized_text,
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

fn latest_visible_submission_id_for_scope(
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
                && !onboarding.is_submission_deleted(&s.submission_id)
        })
        .max_by_key(|s| {
            let attempt_seq = onboarding
                .sub_ext(&s.submission_id)
                .map(|e| e.attempt_seq)
                .unwrap_or(0);
            (
                s.entry_generation,
                s.created_at_secs,
                attempt_seq,
                s.submission_id.as_str(),
            )
        })
        .map(|s| s.submission_id.clone())
}

fn count_attempts_in_generation(
    onboarding: &OnboardingState,
    tenant_id: &str,
    community_id: &str,
    subject_id: &str,
    generation: u64,
) -> u64 {
    onboarding
        .submissions
        .values()
        .filter(|s| {
            s.tenant_id == tenant_id
                && s.community_id == community_id
                && s.subject_id == subject_id
                && s.entry_generation == generation
        })
        .count() as u64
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

fn resolve_observed_route_for_generation(
    onboarding: &OnboardingState,
    tenant_id: &str,
    community_id: &str,
    subject_id: &str,
    generation: u64,
    now_secs: i64,
) -> (
    Option<String>,
    Option<String>,
    Option<u64>,
    Option<String>,
    bool,
    Option<i64>,
) {
    // Prefer an explicit observed touch recorded for this confirmed generation in touch_history.
    let latest_gen_touch = onboarding
        .touch_history
        .iter()
        .filter(|t| {
            t.tenant_id == tenant_id
                && t.community_id == community_id
                && t.subject_id == subject_id
                && t.entry_generation == generation
                && (t.observed_invite.is_some() || t.campaign_id.is_some())
        })
        .max_by_key(|t| (t.accepted_at_secs, t.evidence_id.as_str()));

    if let Some(t) = latest_gen_touch {
        return (
            t.observed_invite.clone(),
            t.campaign_id.clone(),
            t.campaign_revision,
            t.observed_category_tag.clone(),
            t.observed_synthetic,
            t.observed_at_secs.or(Some(t.accepted_at_secs)),
        );
    }

    match onboarding.lookup_observed_route(community_id, subject_id) {
        Some(route) => {
            let has_observed = route.observed_invite.is_some() || route.campaign_id.is_some();
            (
                route.observed_invite.clone(),
                route.campaign_id.clone(),
                route.campaign_revision,
                None,
                route.observed_synthetic,
                if has_observed { Some(now_secs) } else { None },
            )
        }
        None => (None, None, None, None, false, None),
    }
}

/// Handles `CR-04.onboarding.start.v1` (creates frozen `IN_PROGRESS` attempt or
/// `REUSED_FORM` v1 `SUBMITTED` receipt on confirmed reentry + atomic `AttributionTouchRecord`).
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

    let confirmed_gen = super::reentry::current_entry_generation(
        onboarding,
        &tenant_id,
        &community_id,
        ctx.subject_id,
    );

    let mut reuse_source: Option<OnboardingSubmissionRecord> = None;

    if let Some(existing_id) = latest_visible_submission_id_for_scope(
        onboarding,
        &tenant_id,
        &community_id,
        ctx.subject_id,
    ) {
        if let Some(existing_clone) = onboarding.submissions.get(&existing_id).cloned() {
            match existing_clone.state {
                SubmissionState::InProgress => {
                    if ctx.now_secs >= existing_clone.expires_at_secs {
                        if let Some(existing_mut) = onboarding.submissions.get_mut(&existing_id) {
                            existing_mut.state = SubmissionState::Expired;
                            if existing_mut.expiry_reason.is_none() {
                                existing_mut.expiry_reason = Some("TTL_EXPIRED".to_owned());
                            }
                        }
                    } else if confirmed_gen > existing_clone.entry_generation {
                        if let Some(existing_mut) = onboarding.submissions.get_mut(&existing_id) {
                            existing_mut.state = SubmissionState::Expired;
                            if existing_mut.expiry_reason.is_none() {
                                existing_mut.expiry_reason =
                                    Some("SUPERSEDED_BY_REENTRY".to_owned());
                            }
                        }
                    } else {
                        let snapshot = submission_attempt_result(&existing_clone);
                        return Ok(OnboardingOutcome::read_only(wrap_ok(
                            &req.request_id,
                            snapshot,
                            ctx.correlation_id,
                        )));
                    }
                }
                SubmissionState::Submitted => {
                    if confirmed_gen <= existing_clone.entry_generation {
                        return Err(OnboardingError::invalid_state(
                            "SUBMISSION_ALREADY_SUBMITTED",
                        ));
                    }
                    let same_form_and_rules = existing_clone.form_id == current_form_id
                        && existing_clone.form_version == current_form_version
                        && existing_clone.rules_version == current_rules_version
                        && existing_clone.accepted_rules
                        && existing_clone.answer.is_some();

                    if comm.reentry_policy == ReentryPolicy::IfRulesChanged
                        && !comm.mandatory_rules_replacement
                        && same_form_and_rules
                    {
                        reuse_source = Some(existing_clone);
                    }
                    // Otherwise (`EveryConfirmedReentry` or rules/form changed), open a fresh
                    // `IN_PROGRESS` submission for `confirmed_gen`.
                }
                SubmissionState::Expired => {}
            }
        }
    }

    // Ensure an EntryGenerationRecord exists for `confirmed_gen` (keeps confirmed_present=false
    // unless already confirmed via `reentry::record_admission_observation`).
    super::reentry::ensure_generation_record(
        onboarding,
        &tenant_id,
        &community_id,
        ctx.subject_id,
        confirmed_gen,
        ctx.now_secs,
    );

    // Branch A: `REUSED_FORM` (confirmed reentry + unchanged form/rules + IfRulesChanged policy).
    if let Some(existing) = reuse_source {
        let submission_id = fresh_id(onboarding, "sub-onb");
        let expires_at_secs = ctx.now_secs.saturating_add(DEFAULT_SUBMISSION_TTL_SECS);
        let reused_submission = OnboardingSubmissionRecord {
            submission_id: submission_id.clone(),
            tenant_id: tenant_id.clone(),
            community_id: community_id.clone(),
            subject_id: ctx.subject_id.to_owned(),
            form_id: current_form_id.clone(),
            form_version: current_form_version,
            rules_version: current_rules_version,
            entry_generation: confirmed_gen,
            state: SubmissionState::Submitted,
            version: 1,
            answer: existing.answer.clone(),
            accepted_rules: true,
            rules_accepted_at_secs: existing.rules_accepted_at_secs.or(Some(ctx.now_secs)),
            initial_space_policy_id: comm.initial_space_policy_id.clone(),
            initial_space_policy_revision: comm.initial_space_policy_revision,
            expiry_reason: None,
            created_at_secs: ctx.now_secs,
            last_activity_at_secs: ctx.now_secs,
            expires_at_secs,
            submitted_at_secs: Some(ctx.now_secs),
        };
        onboarding
            .submissions
            .insert(submission_id.clone(), reused_submission);

        {
            let ext = onboarding.ensure_sub_ext_mut(&submission_id);
            ext.attempt_seq = 1;
            ext.reused_from_submission_id = Some(existing.submission_id.clone());
        }

        let (
            observed_invite,
            campaign_id,
            campaign_revision,
            observed_category_tag,
            observed_synthetic,
            observed_at_secs,
        ) = resolve_observed_route_for_generation(
            onboarding,
            &tenant_id,
            &community_id,
            ctx.subject_id,
            confirmed_gen,
            ctx.now_secs,
        );

        let touch_id = fresh_id(onboarding, "touch-onb");
        onboarding.attribution_touches.insert(
            submission_id.clone(),
            AttributionTouchRecord {
                touch_id,
                submission_id: submission_id.clone(),
                tenant_id: tenant_id.clone(),
                community_id: community_id.clone(),
                subject_id: ctx.subject_id.to_owned(),
                observed_invite: observed_invite.clone(),
                campaign_id: campaign_id.clone(),
                campaign_revision,
                observed_synthetic,
                observed_at_secs,
                self_report: existing.answer.clone(),
                self_reported_at_secs: Some(ctx.now_secs),
                created_at_secs: ctx.now_secs,
            },
        );

        let provenance = if campaign_id.is_some() {
            "SERVER_MATCHED"
        } else if observed_invite.is_some() {
            "OBSERVED_CONTEXT"
        } else {
            "SELF_REPORTED"
        };
        let update_key = format!("reused-form-{submission_id}");
        match super::touch_history::record_observed_route(
            onboarding,
            &tenant_id,
            &community_id,
            ctx.subject_id,
            confirmed_gen,
            "onboarding_reused_form",
            &community_id,
            &update_key,
            observed_invite.as_deref(),
            campaign_id.as_deref(),
            campaign_revision,
            observed_category_tag.as_deref(),
            observed_synthetic,
            provenance,
            observed_at_secs,
            ctx.now_secs,
        ) {
            Ok((true, Some(hist))) => {
                if let Some(entry) = onboarding
                    .touch_history
                    .iter_mut()
                    .rev()
                    .find(|t| t.evidence_id == hist.evidence_id)
                {
                    entry.submission_id = Some(submission_id.clone());
                    entry.self_report = existing.answer.clone();
                    entry.is_reused_form = true;
                }
            }
            Ok(_) => {}
            Err(err) if err.detail_code == "DEV28_WAVE2_S2_STUB" => {
                let seq = onboarding.next_seq();
                onboarding.touch_history.push(AttributionTouchHistoryRecord {
                    evidence_id: format!("ev-touch-{seq:06}"),
                    tenant_id: tenant_id.clone(),
                    community_id: community_id.clone(),
                    subject_id: ctx.subject_id.to_owned(),
                    entry_generation: confirmed_gen,
                    submission_id: Some(submission_id.clone()),
                    dedup_key: format!("onboarding_reused_form:{community_id}:{update_key}"),
                    observed_invite,
                    campaign_id,
                    campaign_revision,
                    observed_category_tag,
                    observed_synthetic,
                    provenance: provenance.to_owned(),
                    observed_at_secs,
                    accepted_at_secs: ctx.now_secs,
                    self_report: existing.answer.clone(),
                    is_reused_form: true,
                });
            }
            Err(err) => return Err(err),
        }

        onboarding.bump_analytics_watermark(ctx.now_secs, "REUSED_FORM");

        // Strictly matches `CR-04.onboarding.start.v1.schema.json` REUSED_FORM branch.
        let result = json!({
            "admission_mode": "REUSED_FORM",
            "submission_id": submission_id,
            "version": 1,
            "form_version": current_form_version,
            "state": "SUBMITTED",
            "next_action": "NONE",
            "entry_generation": confirmed_gen,
            "reused_from_submission_id": existing.submission_id,
            "initial_space_policy_id": comm.initial_space_policy_id,
            "initial_space_policy_revision": comm.initial_space_policy_revision,
        });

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
            "REUSED_FORM",
        );
        push_event(
            onboarding,
            "onboarding.attempt.reused_form",
            &tenant_id,
            &community_id,
            &submission_id,
            ctx,
            json!({
                "form_id": current_form_id,
                "form_version": current_form_version,
                "rules_version": current_rules_version,
                "entry_generation": confirmed_gen,
                "reused_from_submission_id": existing.submission_id,
            }),
        );

        return Ok(OnboardingOutcome::mutated(wrap_ok(
            &req.request_id,
            result,
            ctx.correlation_id,
        )));
    }

    // Branch B: Fresh `IN_PROGRESS` attempt bound to `confirmed_gen` (retrying after
    // `TTL_EXPIRED` or `POLICY_REPLACED` keeps the SAME `confirmed_gen` and bumps `attempt_seq`).
    let attempt_seq = count_attempts_in_generation(
        onboarding,
        &tenant_id,
        &community_id,
        ctx.subject_id,
        confirmed_gen,
    )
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
        entry_generation: confirmed_gen,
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
    onboarding.ensure_sub_ext_mut(&submission_id).attempt_seq = attempt_seq;

    // Atomic initial AttributionTouchRecord (ZERO AccessGrant created).
    let (
        observed_invite,
        campaign_id,
        campaign_revision,
        _observed_category_tag,
        observed_synthetic,
        observed_at_secs,
    ) = resolve_observed_route_for_generation(
        onboarding,
        &tenant_id,
        &community_id,
        ctx.subject_id,
        confirmed_gen,
        ctx.now_secs,
    );
    let touch_id = fresh_id(onboarding, "touch-onb");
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

    onboarding.bump_analytics_watermark(ctx.now_secs, "ATTEMPT_STARTED");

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
            "entry_generation": confirmed_gen,
            "attempt_seq": attempt_seq,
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
/// Respects privacy deletion hiding (`is_submission_deleted`).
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
        // Never serve a deleted submission from idempotency cache.
        let cached_deleted = prev
            .get("submission_id")
            .and_then(Value::as_str)
            .is_some_and(|sid| onboarding.is_submission_deleted(sid));
        if cached_deleted {
            return Err(OnboardingError::not_found("SUBMISSION_DELETED"));
        }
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

    let Some(sub_id) = latest_visible_submission_id_for_scope(
        onboarding,
        &tenant_id,
        &community_id,
        ctx.subject_id,
    ) else {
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
    if onboarding.is_submission_deleted(&sub.submission_id) {
        return Err(OnboardingError::not_found("SUBMISSION_DELETED"));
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

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) fn personal_application_command(command: &str, req: &Value) -> bool {
    match command {
        "CR-04.onboarding.projection.v1" => req["input"]["view"] == "SELF",
        "CR-13.submission.correct.v1" | "CR-13.submission.delete.v1" => true,
        CMD_ONBOARDING_START | CMD_ONBOARDING_RESUME | "CR-04.form.read.v1"
        | "CR-04.onboarding.draft.save.v1" | "CR-05.source.submit.v1" => true,
        _ => false,
    }
}

/// The linked tenant actor comes from ft_scoped_actor in the authenticated UOW.
/// Editor authority and a project selector alone do not establish membership.
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) fn dispatch_personal_application(
    command: &str,
    state: &mut crate::mfa::MfaState,
    actor: &crate::mfa::shared::VerifiedActor,
    ctx: &mut OnboardingContext<'_>,
    req: &Value,
) -> Result<OnboardingOutcome, OnboardingError> {
    use crate::core_ops::ft_projects;
    let denied = || OnboardingError::forbidden("FT_PROJECT_SESSION_REQUIRED");
    let tenant = actor.tenant_id().ok_or_else(denied)?;
    if !personal_application_command(command, req)
        || actor.subject_id() != ctx.subject_id
        || actor.audience() != ctx.audience_bot_id
        || ctx.session_expires_at_secs <= ctx.now_secs
        || !ft_projects::is_personal_project(state, tenant)
        || ft_projects::verify_personal(state, ctx.subject_id, tenant, ctx.audience_bot_id, ctx.now_secs).is_err()
    {
        return Err(denied());
    }
    let community = state.ux_home.projects.get(tenant).ok_or_else(denied)?.community_id.clone();
    let expected_scope = if matches!(command, "CR-13.submission.correct.v1" | "CR-13.submission.delete.v1") {
        json!({"kind":"TENANT","tenant_id":tenant,"community_id":community})
    } else {
        json!({"kind":"TENANT","tenant_id":tenant})
    };
    if req["scope"] != expected_scope {
        return Err(denied());
    }
    if !state.onboarding.communities.get(&community)
        .is_some_and(|c| c.tenant_id == tenant && c.community_id == community)
    {
        return Err(denied());
    }
    dispatch_member(command, state, ctx, req, tenant, &community)
}

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
fn dispatch_member(
    command: &str,
    state: &mut crate::mfa::MfaState,
    ctx: &mut OnboardingContext<'_>,
    req: &Value,
    tenant: &str,
    community: &str,
) -> Result<OnboardingOutcome, OnboardingError> {
    let input = &req["input"];
    if matches!(command, "CR-13.submission.correct.v1" | "CR-13.submission.delete.v1")
        && input.get("submission_id").is_none()
    {
        return Err(OnboardingError::not_found("APPLICATION_NOT_FOUND"));
    }
    if input.get("community_id").is_some_and(|cid| cid != community)
        || input.get("submission_id").is_some_and(|id| {
            !id.as_str().and_then(|id| state.onboarding.submissions.get(id)).is_some_and(|s| {
                s.subject_id == ctx.subject_id && s.tenant_id == tenant && s.community_id == community
            })
        })
    {
        return Err(OnboardingError::not_found("APPLICATION_NOT_FOUND"));
    }
    // Map live FT membership only for this call. Restore the exact prior record
    // before the UOW can persist either the submission or an error.
    let key = OnboardingState::grant_key(tenant, community, ctx.subject_id);
    let prior = state.onboarding.grants.get(&key).cloned();
    let cap = match command {
        CMD_ONBOARDING_START | CMD_ONBOARDING_RESUME =>
            OnboardingCapability::OnboardingSelf,
        // SELF accepts SubmissionSelf. Use the same scoped capability as submit
        // so the author can see their available corrections and history.
        "CR-04.onboarding.projection.v1" => OnboardingCapability::SubmissionSelf,
        _ => OnboardingCapability::SubmissionSelf,
    };
    super::model::grant_capabilities(&mut state.onboarding, tenant, community, ctx.subject_id, &[cap]);
    let result = super::dispatch_onboarding_contract(command, state, ctx, req);
    if let Some(original) = prior {
        state.onboarding.grants.insert(key, original);
    } else {
        state.onboarding.grants.remove(&key);
    }
    result
}

/// Called only in the authenticated invitation UOW, after checking the active
/// project and the invitation recipient. The caller rolls back on any error.
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) fn applicant_action(
    state: &mut crate::mfa::MfaState, subject: &str, tenant: &str, community: &str,
    now: i64, command: &str, request: &Value,
) -> std::result::Result<Value, ()> {
    use crate::core_ops::{access_queue, entry, spaces};
    const SELF: &str = "CR-04.onboarding.projection.v1";
    const SUBMIT: &str = "CR-05.source.submit.v1";

    let request_id = request["request_id"].as_str().ok_or(())?;
    if now <= 0 || [subject, tenant, community, request_id].iter()
        .any(|id| id.trim().is_empty() || !is_valid_opaque_id(id))
        || request.as_object().ok_or(())?.keys().any(|k|
            !matches!(k.as_str(), "request_id" | "input" | "idempotency_key" | "expected_version"))
        || !state.onboarding.communities.get(community)
            .is_some_and(|c| c.tenant_id == tenant && c.community_id == community)
    {
        return Err(());
    }
    let mut req = request.clone();
    let input = req["input"].as_object_mut().ok_or(())?;
    match command {
        SELF | CMD_ONBOARDING_START | CMD_ONBOARDING_RESUME => {
            if input.get("community_id").is_some_and(|id| id != community)
                || (command == SELF && input.get("view").is_some_and(|v| v != "SELF"))
            {
                return Err(());
            }
            input.insert("community_id".into(), json!(community));
            if command == SELF {
                input.insert("view".into(), json!("SELF"));
            }
        }
        "CR-04.form.read.v1" | "CR-04.onboarding.draft.save.v1" | SUBMIT => {}
        _ => return Err(()),
    }
    req["scope"] = json!({"kind":"TENANT","tenant_id":tenant});
    // These six handlers require only the verified subject. No session credential
    // or reusable authorization is minted for an invited applicant.
    let mut ctx = OnboardingContext {
        subject_id: subject, provider_subject: "", audience_bot_id: "", session_id: "",
        session_purpose: "STANDARD", session_expires_at_secs: now.checked_add(1).ok_or(())?,
        locale: "ru", correlation_id: request_id, now_secs: now,
        idempotency_key: request.get("idempotency_key").and_then(Value::as_str),
        expected_version: request.get("expected_version").and_then(Value::as_u64),
        security_references: None, audit_events: Vec::new(),
    };
    // The queue's legacy fallback is a fixture resource. Never use it for an
    // invitation. A personal project may have connected its group after setup.
    let primary = state.onboarding.communities[community].primary_resource_id.clone()
        .or_else(|| state.ux_home.communities.get(community)
            .filter(|c| c.tenant_id == tenant).and_then(|c| c.primary_resource_id.clone()));
    if command == SUBMIT && primary.as_deref().is_none_or(|id| !is_valid_opaque_id(id))
        && !state.entry.policies.values().any(|p| p.tenant_id == tenant && p.community_id == community
            && p.state == entry::model::EntryPolicyState::Published)
        && !state.entry.resource_meta.values().any(|m| m.tenant_id == tenant
            && m.community_id.as_deref() == Some(community))
    {
        return Err(());
    }
    let mut out = dispatch_member(command, state, &mut ctx, &req, tenant, community).map_err(|_| ())?;
    match command {
        CMD_ONBOARDING_START if out.mutated => {
            entry::policy::sync_frozen_policy_on_onboarding_start(
                &mut state.entry, &state.onboarding, subject, &req, &out.envelope, now,
            );
        }
        SUBMIT if out.mutated => {
            if let Some(id) = primary.as_deref() {
                req["scope"]["resource_id"] = json!(id);
            }
            let queue = &mut state.access_queue;
            let key = access_queue::model::AccessQueueState::subject_cap_key(tenant, subject);
            let prior = queue.subject_capabilities.get(&key).cloned();
            let enqueued = access_queue::queue::enqueue_from_onboarding_submission(
                queue, &state.onboarding, &state.entry, subject, &req, &out.envelope, now,
            );
            // Auto-enqueue normally grants AccessSelf. Invitation scope ends here.
            if let Some(original) = prior {
                queue.subject_capabilities.insert(key, original);
            } else {
                queue.subject_capabilities.remove(&key);
            }
            let row = queue.requests.get(&enqueued.ok_or(())?).ok_or(())?;
            if row.tenant_id != tenant || row.community_id != community || row.subject_id != subject
                || row.submission_id.as_deref() != req["input"]["submission_id"].as_str()
                || primary.as_ref().is_some_and(|id| id != &row.resource_id)
            {
                return Err(());
            }
        }
        SELF => {
            access_queue::status_projection::attach_decision_status_to_self_projection(
                &state.access_queue, &state.entry, subject, &req, &mut out.envelope,
            );
            let own = &mut out.envelope["result"]["self"];
            if own["decision_state"] == "APPROVED" {
                if let Some(id) = own["submission_id"].as_str() {
                    let mut matches = state.access_queue.requests.values().filter(|r|
                        r.tenant_id == tenant && r.community_id == community && r.subject_id == subject
                        && r.submission_id.as_deref() == Some(id)
                        && r.kind == access_queue::model::AccessRequestKind::Join);
                    if let (Some(row), None) = (matches.next(), matches.next()) {
                        let check = state.ft_projects.group_check(state, row, now);
                        if !check.is_null() { own["decision_group_check"] = check; }
                    }
                }
            }
            spaces::admission_bridge::attach_grants_to_self_projection(
                &state.spaces, &state.entry, subject, &req, &mut out.envelope,
            );
        }
        _ => {}
    }
    out.envelope.get_mut("result").map(Value::take).ok_or(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core_ops::onboarding::{
        model::{
            ChoiceKind, DEV27_SEED_TS_SECS, EntryGenerationEventKind, FormChoiceRecord,
            FormVersionRecord, FormVersionState, LocalizedText, RulesVersionRecord,
            SUBJECT_APPLICANT_2, SourceAnswer, SubmissionPrivacyStatus,
            ensure_synthetic_dev27_fixtures, serialize_form_text,
        },
        reentry::record_admission_observation,
    };

    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    #[test]
    fn personal_member_application_v5() {
        let mut state = crate::mfa::MfaState::default();
        let now = DEV27_SEED_TS_SECS + 100;
        let tenant = "proj-alpha";
        let cid = "comm-gamma";
        let mut ctx = make_ctx("member-ft", "ru", now);
        let ob = &mut state.onboarding;
        *ob = seeded_state();
        publish_gamma_v1(ob, now);
        let mut form = ob.get_form_version("form-gamma", 1).unwrap().clone();
        form.version = 5;
        ob.forms.insert(OnboardingState::form_version_key("form-gamma", 5), form);
        ob.communities.get_mut(cid).unwrap().current_form_version = Some(5);
        let grants = ob.grants.clone();
        let projection = "CR-04.onboarding.projection.v1";
        let read = json!({"scope":{"kind":"TENANT","tenant_id":tenant},"request_id":"self-read",
            "input":{"community_id":cid,"view":"SELF"}});
        assert!(super::super::dispatch_onboarding_contract(projection, &mut state, &mut ctx, &read).is_err());
        assert!(!personal_application_command(projection, &json!({"input":{"view":"EDITOR"}})));
        let mut call = |cmd: &str, req: Value| {
            let out = dispatch_member(cmd, &mut state, &mut ctx, &req, tenant, cid).unwrap();
            assert_eq!(state.onboarding.grants, grants);
            out.envelope["result"].clone()
        };
        assert_eq!(call(projection, read.clone())["self"]["state"], "NOT_STARTED");
        let start = call(CMD_ONBOARDING_START, start_req(tenant, cid, "ft-start"));
        let id = start["submission_id"].as_str().unwrap();
        let frozen = form_read_req(tenant, id);
        assert_eq!(call("CR-04.form.read.v1", frozen.clone())["version"], 5);
        call("CR-04.onboarding.draft.save.v1", json!({
            "scope":read["scope"],"request_id":"draft","idempotency_key":"ft-save",
            "expected_version":start["version"],"input":{"submission_id":id,"form_version":5,
            "answer":{"choice_id":"g-known","other_text":null},"accepted_rules":false}
        }));
        let draft = call(projection, read.clone());
        assert_eq!(draft["self"]["answer"]["choice_id"], "g-known");
        call("CR-05.source.submit.v1", json!({
            "scope":read["scope"],"request_id":"submit","idempotency_key":"ft-submit",
            "expected_version":draft["self"]["version"],"input":{"submission_id":id,"form_version":5,
            "answer":{"choice_id":"g-known","other_text":null},"rules_version":1,"accepted_rules":true}
        }));
        let submitted = call(projection, read.clone());
        assert_eq!(submitted["self"]["source_controls"]["can_correct"], true);
        let correct = "CR-13.submission.correct.v1";
        let delete = "CR-13.submission.delete.v1";
        let correction = json!({
            "scope":{"kind":"TENANT","tenant_id":tenant,"community_id":cid},
            "request_id":"correct","idempotency_key":"ft-correct",
            "expected_version":submitted["self"]["version"],"input":{"submission_id":id,
            "answer":{"choice_id":"g-other","other_text":"Other source"},"reason_code":"USER_CORRECTION"}
        });
        assert!(personal_application_command(correct, &correction));
        call(correct, correction.clone());
        let updated = call(projection, read.clone());
        assert_eq!(updated["self"]["answer"]["choice_id"], "g-other");
        assert_eq!(updated["self"]["source_controls"]["history"][0]["action"], "CORRECT");
        let removal = json!({
            "scope":correction["scope"],"request_id":"delete","idempotency_key":"ft-delete",
            "expected_version":updated["self"]["version"],
            "input":{"submission_id":id,"reason_code":"USER_DELETE"}
        });
        assert!(personal_application_command(delete, &removal));
        assert_eq!(call(delete, removal.clone())["state"], "DELETION_PENDING");
        let hidden = call(projection, read);
        assert!(hidden["self"]["answer"].is_null());
        assert_eq!(hidden["self"]["source_controls"]["can_correct"], false);
        ctx.subject_id = "different-member";
        for (cmd, body) in [(correct, correction), (delete, removal)] {
            assert!(dispatch_member(cmd, &mut state, &mut ctx, &body, tenant, cid).is_err());
        }
        assert!(dispatch_member("CR-04.form.read.v1", &mut state, &mut ctx, &frozen, tenant, cid).is_err());
        assert_eq!(state.onboarding.grants, grants);
    }

    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    #[test]
    fn applicant_action_scoped_submit() {
        let mut state = crate::mfa::MfaState::default();
        let now = DEV27_SEED_TS_SECS + 100;
        state.onboarding = seeded_state();
        publish_gamma_v1(&mut state.onboarding, now);
        let grants = state.onboarding.grants.clone();
        let access = state.access_queue.subject_capabilities.clone();
        let call = |s: &mut crate::mfa::MfaState, subject, cmd, req: Value|
            applicant_action(s, subject, "proj-alpha", "comm-gamma", now, cmd, &req);
        let user = "invited";
        let projection = "CR-04.onboarding.projection.v1";
        let read = json!({"request_id":"read","input":{"view":"SELF"}});
        for invalid in [
            json!({"request_id":"read","input":{"view":"EDITOR"}}),
            json!({"request_id":"read","input":{"community_id":"comm-alpha"}}),
            json!({"request_id":"read","input":{},"scope":{"kind":"TENANT","tenant_id":"proj-alpha"}}),
        ] {
            assert!(call(&mut state, user, projection, invalid).is_err());
        }
        assert!(call(&mut state, user, "CR-13.submission.delete.v1", read.clone()).is_err());
        assert_eq!(call(&mut state, user, projection, read).unwrap()["self"]["state"], "NOT_STARTED");
        let start = call(&mut state, user, CMD_ONBOARDING_START, json!({
            "request_id":"start","input":{},"expected_version":1,"idempotency_key":"invited-start"
        })).unwrap();
        let submit = json!({"request_id":"submit","idempotency_key":"invited-submit",
            "expected_version":start["version"],"input":{"submission_id":start["submission_id"],
            "form_version":1,"answer":{"choice_id":"g-known","other_text":null},
            "rules_version":1,"accepted_rules":true}});
        let cmd = "CR-05.source.submit.v1";
        assert!(call(&mut state, "other", cmd, submit.clone()).is_err());
        for _ in 0..2 {
            assert_eq!(call(&mut state, user, cmd, submit.clone()).unwrap()["state"], "SUBMITTED");
        }
        assert_eq!(state.access_queue.requests.len(), 1);
        let row = state.access_queue.requests.values().next().unwrap();
        assert_eq!(row.subject_id, user);
        assert_eq!(row.submission_id.as_deref(), start["submission_id"].as_str());
        assert_eq!(row.community_id, "comm-gamma");
        assert_eq!(state.onboarding.grants, grants);
        assert_eq!(state.access_queue.subject_capabilities, access);
    }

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
            correlation_id: "corr-s4-test",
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

        let err = handle_onboarding_start(
            &mut ob,
            &mut ctx,
            &start_req("proj-alpha", "comm-gamma", "idem-unconf"),
        )
        .expect_err("unconfigured community must fail");
        assert_eq!(err.status, 503);
        assert_eq!(err.code, "TEMPORARILY_UNAVAILABLE");
        assert_eq!(err.detail_code, "COMMUNITY_FORM_UNCONFIGURED");

        publish_gamma_v1(&mut ob, now);
        let out = handle_onboarding_start(
            &mut ob,
            &mut ctx,
            &start_req("proj-alpha", "comm-gamma", "idem-g1"),
        )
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
        assert_eq!(
            touch.observed_invite.as_deref(),
            Some("invite-gamma-synth-01")
        );
        assert_eq!(touch.campaign_id.as_deref(), Some("camp-gamma-synth-01"));
        assert!(touch.observed_synthetic);
        assert_eq!(touch.observed_at_secs, Some(now));
        assert!(touch.self_report.is_none());

        let out2 = handle_onboarding_start(
            &mut ob,
            &mut ctx,
            &start_req("proj-alpha", "comm-gamma", "idem-g2"),
        )
        .expect("existing active attempt returned");
        assert!(!out2.mutated);
        assert_eq!(out2.envelope["result"]["submission_id"], sub_id);
        assert_eq!(out2.envelope["result"]["version"], 1);
        assert_eq!(ob.submissions.len(), 1);

        let out_alpha = handle_onboarding_start(
            &mut ob,
            &mut ctx,
            &start_req("proj-alpha", "comm-alpha", "idem-a1"),
        )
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

        let ru_v2 = serialize_form_text(
            "Заголовок v2",
            "Введение v2",
            "Вопрос v2?",
            "Новые правила v2.",
        );
        let en_v2 =
            serialize_form_text("Heading v2", "Intro v2", "Question v2?", "New rules v2.");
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
        assert_eq!(
            read_v1.envelope["result"]["choices"][0]["label"],
            "Gamma Channel"
        );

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
    fn resume_preserves_version_and_retry_after_expiry_keeps_same_entry_generation() {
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

        // Fresh retry after TTL_EXPIRED keeps the SAME entry_generation = 1 and increments attempt_seq = 2!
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
        assert_eq!(ob.submissions[&sub_id_2].entry_generation, 1);
        assert_eq!(ob.sub_ext(&sub_id_2).expect("sub2 ext").attempt_seq, 2);
    }

    #[test]
    fn confirmed_reentry_with_unchanged_rules_emits_reused_form_v1_and_preserves_first_touch() {
        let mut ob = seeded_state();
        let now = DEV27_SEED_TS_SECS + 200;
        publish_gamma_v1(&mut ob, now);

        // Confirm gen 1 presence and seed an explicit first touch in touch_history.
        record_admission_observation(
            &mut ob,
            "proj-alpha",
            "comm-gamma",
            "subj-dev25-applicant",
            EntryGenerationEventKind::InitialPresent,
            Some("dedup-g1-present"),
            now,
        )
        .expect("gen 1 present");

        ob.touch_history.push(AttributionTouchHistoryRecord {
            evidence_id: "ev-touch-000001".to_owned(),
            tenant_id: "proj-alpha".to_owned(),
            community_id: "comm-gamma".to_owned(),
            subject_id: "subj-dev25-applicant".to_owned(),
            entry_generation: 1,
            submission_id: None,
            dedup_key: "tg:bind1:first".to_owned(),
            observed_invite: Some("invite-first-gen1".to_owned()),
            campaign_id: Some("camp-first".to_owned()),
            campaign_revision: Some(1),
            observed_category_tag: Some("tg_channel".to_owned()),
            observed_synthetic: true,
            provenance: "SERVER_MATCHED".to_owned(),
            observed_at_secs: Some(now),
            accepted_at_secs: now,
            self_report: None,
            is_reused_form: false,
        });

        let mut ctx1 = make_ctx("subj-dev25-applicant", "ru", now + 5);
        let started = handle_onboarding_start(
            &mut ob,
            &mut ctx1,
            &start_req("proj-alpha", "comm-gamma", "idem-rf-1"),
        )
        .expect("start gen 1");
        let first_sub_id = started.envelope["result"]["submission_id"]
            .as_str()
            .expect("first sub id")
            .to_owned();

        // Mark first submission as SUBMITTED.
        if let Some(sub) = ob.submissions.get_mut(&first_sub_id) {
            sub.state = SubmissionState::Submitted;
            sub.version = 2;
            sub.answer = Some(SourceAnswer {
                choice_id: "g-known".to_owned(),
                other_text: None,
            });
            sub.accepted_rules = true;
            sub.rules_accepted_at_secs = Some(now + 10);
            sub.submitted_at_secs = Some(now + 10);
        }

        // Calling start again WITHOUT confirmed reentry MUST fail 409 SUBMISSION_ALREADY_SUBMITTED.
        let err_dup = handle_onboarding_start(
            &mut ob,
            &mut ctx1,
            &start_req("proj-alpha", "comm-gamma", "idem-rf-dup"),
        )
        .expect_err("duplicate start without reentry must fail");
        assert_eq!(err_dup.status, 409);
        assert_eq!(err_dup.detail_code, "SUBMISSION_ALREADY_SUBMITTED");

        // Confirmed LEFT_ABSENT -> REENTER_PRESENT advances generation to 2.
        record_admission_observation(
            &mut ob,
            "proj-alpha",
            "comm-gamma",
            "subj-dev25-applicant",
            EntryGenerationEventKind::LeftAbsent,
            Some("dedup-g1-left"),
            now + 20,
        )
        .expect("left absent");
        record_admission_observation(
            &mut ob,
            "proj-alpha",
            "comm-gamma",
            "subj-dev25-applicant",
            EntryGenerationEventKind::ReenterPresent,
            Some("dedup-g2-reenter"),
            now + 30,
        )
        .expect("reenter gen 2");

        // Start on gen 2 with unchanged form/rules & IfRulesChanged policy -> REUSED_FORM!
        let mut ctx2 = make_ctx("subj-dev25-applicant", "ru", now + 40);
        let reused = handle_onboarding_start(
            &mut ob,
            &mut ctx2,
            &start_req("proj-alpha", "comm-gamma", "idem-rf-reenter"),
        )
        .expect("reused form succeeds");
        assert!(reused.mutated);
        let r = &reused.envelope["result"];
        assert_eq!(r["admission_mode"], "REUSED_FORM");
        assert_eq!(r["version"], 1);
        assert_eq!(r["form_version"], 1);
        assert_eq!(r["state"], "SUBMITTED");
        assert_eq!(r["next_action"], "NONE");
        assert_eq!(r["entry_generation"], 2);
        assert_eq!(r["reused_from_submission_id"], first_sub_id);
        assert_eq!(r["initial_space_policy_id"], "isp-gamma");
        assert_eq!(r["initial_space_policy_revision"], 1);

        let reused_sub_id = r["submission_id"].as_str().expect("reused sub id");
        assert_ne!(reused_sub_id, first_sub_id);
        assert_eq!(
            ob.sub_ext(reused_sub_id)
                .and_then(|e| e.reused_from_submission_id.as_deref()),
            Some(first_sub_id.as_str())
        );

        // Earlier first_touch in touch_history remains 100% preserved!
        assert_eq!(ob.touch_history[0].evidence_id, "ev-touch-000001");
        assert_eq!(
            ob.touch_history[0].observed_invite.as_deref(),
            Some("invite-first-gen1")
        );
        assert!(!ob.touch_history[0].is_reused_form);
        assert!(ob.touch_history.iter().any(|t| t.is_reused_form));
    }

    #[test]
    fn form_read_and_resume_respect_privacy_deletion_and_foreign_isolation() {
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

        let ctx_other_app = make_ctx(SUBJECT_APPLICANT_2, "ru", now);
        let err_subj = handle_form_read(&ob, &ctx_other_app, &form_read_req("proj-alpha", &sub_id))
            .expect_err("foreign subject must be rejected");
        assert_eq!(err_subj.status, 403);
        assert_eq!(err_subj.detail_code, "SUBMISSION_OWNERSHIP_FORBIDDEN");

        let ctx_foreign = make_ctx("subj-dev25-foreign", "en", now);
        let err_tenant = handle_form_read(&ob, &ctx_foreign, &form_read_req("proj-beta", &sub_id))
            .expect_err("foreign tenant must receive NOT_FOUND");
        assert_eq!(err_tenant.status, 404);
        assert_eq!(err_tenant.code, "NOT_FOUND");

        // Mark submission DELETION_PENDING -> form.read & resume must hide it (404).
        ob.ensure_sub_ext_mut(&sub_id).deletion_status = SubmissionPrivacyStatus::DeletionPending;
        let err_del_read = handle_form_read(&ob, &ctx1, &form_read_req("proj-alpha", &sub_id))
            .expect_err("deleted submission must be hidden on form.read");
        assert_eq!(err_del_read.status, 404);
        assert_eq!(err_del_read.detail_code, "SUBMISSION_DELETED");

        let err_del_resume = handle_onboarding_resume(
            &mut ob,
            &mut ctx1,
            &resume_req("proj-alpha", "comm-alpha", "idem-del-res", 1),
        )
        .expect_err("deleted submission must not be resumed");
        assert_eq!(err_del_resume.status, 404);
    }
}
