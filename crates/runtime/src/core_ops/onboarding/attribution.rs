//! DEV-27 Wave 2 (S8): Declared Read-Only Onboarding & Attribution Projection
//! (`CR-04.onboarding.projection.v1`).
//!
//! Security & domain invariants:
//! - Strictly read-only (`OnboardingOutcome::read_only`): NEVER mutates
//!   `OnboardingState`, `AuthorityState`, submission versions, pointers,
//!   expiration timestamps, or attribution records.
//! - Keeps observed route/campaign context (`observed_invite`, `campaign_id`,
//!   `campaign_revision`, `observed_synthetic`, `observed_at`) strictly separate
//!   from applicant `self_report` — NEVER promotes `self_report` into `observed`.
//! - Role-free capability evaluation: `view == "EDITOR"` derives `can_publish`
//!   strictly from BOTH `OnboardingCapability::FormPublish` AND live
//!   `AuthorityState` `Action::FormPublish` (`current_grant`), never role labels.
//! - Rejects cross-subject and cross-tenant `submission_id` access fail-closed.
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains, zero ambient clocks).

use super::{
    OnboardingContext, OnboardingOutcome, SecurityReferencesInput, WireScopeSelector,
    ensure_not_bootstrap, format_utc_rfc3339,
    model::{
        AttributionTouchHistoryRecord, AttributionTouchRecord, CommunityConfigRecord,
        OnboardingCapability, OnboardingError, OnboardingState, OnboardingSubmissionRecord,
        SubmissionPrivacyStatus, SubmissionState, has_capability, is_valid_opaque_id,
    },
    reentry, touch_history, wrap_ok,
};
use crate::{
    authority::model::{Action, AuthorityState, Scope},
    core_ops::home_projection,
};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectionInput {
    #[serde(default)]
    community_id: Option<String>,
    #[serde(default)]
    submission_id: Option<String>,
    #[serde(default)]
    view: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectionRequest {
    request_id: String,
    scope: WireScopeSelector,
    #[serde(default)]
    input: ProjectionInput,
    #[serde(default)]
    security_references: Option<SecurityReferencesInput>,
}

fn find_touch_for_submission<'a>(
    onboarding: &'a OnboardingState,
    sub: &OnboardingSubmissionRecord,
) -> Option<&'a AttributionTouchRecord> {
    let candidate = onboarding
        .attribution_touches
        .get(&sub.submission_id)
        .or_else(|| {
            onboarding
                .attribution_touches
                .values()
                .find(|t| t.submission_id == sub.submission_id)
        })?;
    if candidate.tenant_id == sub.tenant_id
        && candidate.community_id == sub.community_id
        && candidate.subject_id == sub.subject_id
    {
        Some(candidate)
    } else {
        None
    }
}

fn build_attribution_summary(touch: &AttributionTouchRecord, hide_self_report: bool) -> Value {
    let has_observed = touch.observed_invite.is_some() || touch.campaign_id.is_some();
    let has_self_report = !hide_self_report && touch.self_report.is_some();

    let observed_kind = if has_observed {
        "OBSERVED_CONTEXT"
    } else {
        "UNKNOWN"
    };

    let evidence_quality = match (has_observed, has_self_report) {
        (true, true) => "OBSERVED_AND_SELF_REPORTED",
        (true, false) => "OBSERVED_ONLY",
        (false, true) => "SELF_REPORTED_ONLY",
        (false, false) => "UNKNOWN",
    };

    let observed_at = touch.observed_at_secs.map(format_utc_rfc3339);
    let self_report = if hide_self_report {
        Value::Null
    } else {
        match touch.self_report.as_ref() {
            Some(ans) => serde_json::to_value(ans).unwrap_or(Value::Null),
            None => Value::Null,
        }
    };

    json!({
        "observed_kind": observed_kind,
        "observed_synthetic": touch.observed_synthetic,
        "observed_invite": touch.observed_invite,
        "campaign_id": touch.campaign_id,
        "campaign_revision": touch.campaign_revision,
        "observed_at": observed_at,
        "self_report": self_report,
        "evidence_quality": evidence_quality,
    })
}

fn serialize_touch_history_item(
    onboarding: &OnboardingState,
    item: &AttributionTouchHistoryRecord,
) -> Value {
    let hide_self_report = item
        .submission_id
        .as_deref()
        .is_some_and(|sid| onboarding.is_submission_deleted(sid));
    let self_report = if hide_self_report {
        Value::Null
    } else {
        match item.self_report.as_ref() {
            Some(ans) => serde_json::to_value(ans).unwrap_or(Value::Null),
            None => Value::Null,
        }
    };
    json!({
        "evidence_id": item.evidence_id,
        "entry_generation": item.entry_generation,
        "submission_id": item.submission_id,
        "observed_invite": item.observed_invite,
        "campaign_id": item.campaign_id,
        "campaign_revision": item.campaign_revision,
        "observed_category_tag": item.observed_category_tag,
        "observed_synthetic": item.observed_synthetic,
        "provenance": item.provenance,
        "observed_at": item.observed_at_secs.map(format_utc_rfc3339),
        "accepted_at": format_utc_rfc3339(item.accepted_at_secs),
        "self_report": self_report,
        "is_reused_form": item.is_reused_form,
    })
}

fn collect_touch_history_views(
    onboarding: &OnboardingState,
    tenant_id: &str,
    community_id: &str,
    subject_id: &str,
) -> (Vec<Value>, Value, Value) {
    let mut history: Vec<&AttributionTouchHistoryRecord> = onboarding
        .touch_history
        .iter()
        .filter(|h| {
            h.tenant_id == tenant_id
                && h.community_id == community_id
                && h.subject_id == subject_id
        })
        .collect();
    history.sort_by(|a, b| {
        a.accepted_at_secs
            .cmp(&b.accepted_at_secs)
            .then_with(|| a.evidence_id.cmp(&b.evidence_id))
    });

    let (first_ref, last_ref) =
        match touch_history::first_last_for_scope(onboarding, tenant_id, community_id, subject_id) {
            (None, None) if !history.is_empty() => (history.first().copied(), history.last().copied()),
            pair => pair,
        };

    let items: Vec<Value> = history
        .iter()
        .map(|h| serialize_touch_history_item(onboarding, h))
        .collect();
    let first_json = first_ref
        .map(|h| serialize_touch_history_item(onboarding, h))
        .unwrap_or(Value::Null);
    let last_json = last_ref
        .map(|h| serialize_touch_history_item(onboarding, h))
        .unwrap_or(Value::Null);

    (items, first_json, last_json)
}

fn build_self_projection(
    onboarding: &OnboardingState,
    tenant_id: &str,
    community_id: &str,
    subject_id: &str,
    sub_opt: Option<&OnboardingSubmissionRecord>,
    now_secs: i64,
) -> Value {
    let (touch_history_json, first_touch_json, last_touch_json) =
        collect_touch_history_views(onboarding, tenant_id, community_id, subject_id);
    let confirmed_entry_generation =
        reentry::current_entry_generation(onboarding, tenant_id, community_id, subject_id);

    let Some(sub) = sub_opt else {
        return json!({
            "submission_id": Value::Null,
            "state": "NOT_STARTED",
            "version": Value::Null,
            "form_id": Value::Null,
            "form_version": Value::Null,
            "rules_version": Value::Null,
            "answer": Value::Null,
            "accepted_rules": false,
            "expiry_reason": Value::Null,
            "last_activity_at": Value::Null,
            "expires_at": Value::Null,
            "submitted_at": Value::Null,
            "attribution": Value::Null,
            "touch_history": touch_history_json,
            "first_touch": first_touch_json,
            "last_touch": last_touch_json,
            "confirmed_entry_generation": confirmed_entry_generation,
            "reused_from_submission_id": Value::Null,
            "correction_id": Value::Null,
            "correction_state": Value::Null,
            "deletion_state": "NONE",
            "grant_state": "NONE",
            "decision_state": "NOT_ISSUED",
            "membership_observation": "UNKNOWN",
            "operation_state": "NONE",
        });
    };

    let ext = onboarding.sub_ext(&sub.submission_id);
    let deletion_status = ext
        .map(|e| e.deletion_status)
        .unwrap_or(SubmissionPrivacyStatus::Active);
    let is_deleted = onboarding.is_submission_deleted(&sub.submission_id)
        || deletion_status.is_deleted();

    let (effective_state, effective_expiry_reason) = if is_deleted {
        (deletion_status.as_str(), sub.expiry_reason.clone())
    } else if sub.state == SubmissionState::InProgress && now_secs >= sub.expires_at_secs {
        (
            SubmissionState::Expired.as_str(),
            sub.expiry_reason
                .clone()
                .or_else(|| Some("TTL_EXPIRED".to_owned())),
        )
    } else {
        (sub.state.as_str(), sub.expiry_reason.clone())
    };

    // Privacy invariant: NEVER expose deleted/deletion-pending answer text.
    let answer_json = if is_deleted {
        Value::Null
    } else {
        match sub.answer.as_ref() {
            Some(ans) => serde_json::to_value(ans).unwrap_or(Value::Null),
            None => Value::Null,
        }
    };

    let attribution_json = match find_touch_for_submission(onboarding, sub) {
        Some(touch) => build_attribution_summary(touch, is_deleted),
        None => Value::Null,
    };

    let reused_from_submission_id = ext.and_then(|e| e.reused_from_submission_id.clone());
    let correction_id = ext.and_then(|e| e.last_correction_id.clone());
    let correction_state: Option<&'static str> = match deletion_status {
        SubmissionPrivacyStatus::DeletionPending => Some("APPLYING"),
        SubmissionPrivacyStatus::Deleted => Some("CONFIRMED"),
        SubmissionPrivacyStatus::Active => {
            if correction_id.is_some()
                || onboarding
                    .correction_records
                    .values()
                    .any(|rec| rec.submission_id == sub.submission_id)
            {
                Some("CONFIRMED")
            } else {
                None
            }
        }
    };

    json!({
        "submission_id": sub.submission_id,
        "state": effective_state,
        "version": sub.version,
        "form_id": sub.form_id,
        "form_version": sub.form_version,
        "rules_version": sub.rules_version,
        "answer": answer_json,
        "accepted_rules": sub.accepted_rules,
        "expiry_reason": effective_expiry_reason,
        "last_activity_at": format_utc_rfc3339(sub.last_activity_at_secs),
        "expires_at": format_utc_rfc3339(sub.expires_at_secs),
        "submitted_at": sub.submitted_at_secs.map(format_utc_rfc3339),
        "attribution": attribution_json,
        "touch_history": touch_history_json,
        "first_touch": first_touch_json,
        "last_touch": last_touch_json,
        "confirmed_entry_generation": confirmed_entry_generation,
        "reused_from_submission_id": reused_from_submission_id,
        "correction_id": correction_id,
        "correction_state": correction_state,
        "deletion_state": deletion_status.as_str(),
        "grant_state": "NONE",
        "decision_state": "NOT_ISSUED",
        "membership_observation": "UNKNOWN",
        "operation_state": "NONE",
    })
}

fn require_scoped_community<'a>(
    onboarding: &'a OnboardingState,
    tenant_id: &str,
    community_id: &str,
) -> Result<&'a CommunityConfigRecord, OnboardingError> {
    if !is_valid_opaque_id(community_id) {
        return Err(OnboardingError::invalid_request_field(
            "COMMUNITY_ID_INVALID",
            "input.community_id",
            "FORMAT",
        ));
    }
    let Some(comm) = onboarding.communities.get(community_id) else {
        return Err(OnboardingError::not_found("COMMUNITY_NOT_FOUND"));
    };
    if comm.tenant_id != tenant_id {
        return Err(OnboardingError::not_found("COMMUNITY_NOT_FOUND"));
    }
    Ok(comm)
}

fn has_self_projection_capability(
    onboarding: &OnboardingState,
    subject_id: &str,
    tenant_id: &str,
    community_id: &str,
) -> bool {
    has_capability(
        onboarding,
        subject_id,
        tenant_id,
        community_id,
        OnboardingCapability::HomeRead,
    ) || has_capability(
        onboarding,
        subject_id,
        tenant_id,
        community_id,
        OnboardingCapability::OnboardingSelf,
    ) || has_capability(
        onboarding,
        subject_id,
        tenant_id,
        community_id,
        OnboardingCapability::SubmissionSelf,
    )
}

fn handle_self_view(
    onboarding: &OnboardingState,
    ctx: &OnboardingContext<'_>,
    tenant_id: &str,
    community_id_opt: Option<&str>,
    submission_id_opt: Option<&str>,
) -> Result<Value, OnboardingError> {
    if let Some(sub_id) = submission_id_opt {
        if !is_valid_opaque_id(sub_id) {
            return Err(OnboardingError::invalid_request_field(
                "SUBMISSION_ID_INVALID",
                "input.submission_id",
                "FORMAT",
            ));
        }

        let explicit_comm = match community_id_opt {
            Some(cid) => Some(require_scoped_community(onboarding, tenant_id, cid)?),
            None => None,
        };

        if let Some(comm) = explicit_comm {
            if !has_self_projection_capability(onboarding, ctx.subject_id, tenant_id, &comm.community_id)
            {
                return Err(OnboardingError::forbidden("ONBOARDING_PROJECTION_FORBIDDEN"));
            }
        }

        let Some(sub) = onboarding.submissions.get(sub_id) else {
            return Err(OnboardingError::not_found("SUBMISSION_NOT_FOUND"));
        };
        if sub.tenant_id != tenant_id {
            return Err(OnboardingError::not_found("SUBMISSION_NOT_FOUND"));
        }
        if let Some(comm) = explicit_comm {
            if sub.community_id != comm.community_id {
                return Err(OnboardingError::not_found("SUBMISSION_NOT_FOUND"));
            }
        }
        if sub.subject_id != ctx.subject_id {
            return Err(OnboardingError::forbidden("SUBMISSION_OWNERSHIP_MISMATCH"));
        }

        let comm = match explicit_comm {
            Some(c) => c,
            None => require_scoped_community(onboarding, tenant_id, &sub.community_id)?,
        };
        if !has_self_projection_capability(onboarding, ctx.subject_id, tenant_id, &comm.community_id)
        {
            return Err(OnboardingError::forbidden("ONBOARDING_PROJECTION_FORBIDDEN"));
        }

        return Ok(json!({
            "view": "SELF",
            "self": build_self_projection(
                onboarding,
                tenant_id,
                &comm.community_id,
                ctx.subject_id,
                Some(sub),
                ctx.now_secs,
            ),
            "editor": Value::Null,
        }));
    }

    let Some(cid) = community_id_opt else {
        return Err(OnboardingError::invalid_request_field(
            "COMMUNITY_ID_REQUIRED",
            "input.community_id",
            "REQUIRED",
        ));
    };
    let comm = require_scoped_community(onboarding, tenant_id, cid)?;
    if !has_self_projection_capability(onboarding, ctx.subject_id, tenant_id, &comm.community_id) {
        return Err(OnboardingError::forbidden("ONBOARDING_PROJECTION_FORBIDDEN"));
    }

    let latest_sub = onboarding
        .latest_submission_for_subject(&comm.community_id, ctx.subject_id)
        .filter(|s| s.tenant_id == tenant_id);

    Ok(json!({
        "view": "SELF",
        "self": build_self_projection(
            onboarding,
            tenant_id,
            &comm.community_id,
            ctx.subject_id,
            latest_sub,
            ctx.now_secs,
        ),
        "editor": Value::Null,
    }))
}

fn handle_editor_view(
    onboarding: &OnboardingState,
    authority: &AuthorityState,
    ctx: &OnboardingContext<'_>,
    tenant_id: &str,
    resource_id: Option<&str>,
    community_id_opt: Option<&str>,
) -> Result<Value, OnboardingError> {
    let Some(cid) = community_id_opt else {
        return Err(OnboardingError::invalid_request_field(
            "COMMUNITY_ID_REQUIRED",
            "input.community_id",
            "REQUIRED",
        ));
    };
    let comm = require_scoped_community(onboarding, tenant_id, cid)?;

    let can_configure_settings = has_capability(
        onboarding,
        ctx.subject_id,
        tenant_id,
        &comm.community_id,
        OnboardingCapability::SettingsConfigure,
    );
    let can_draft = has_capability(
        onboarding,
        ctx.subject_id,
        tenant_id,
        &comm.community_id,
        OnboardingCapability::FormDraft,
    );
    let can_preview = has_capability(
        onboarding,
        ctx.subject_id,
        tenant_id,
        &comm.community_id,
        OnboardingCapability::FormPreview,
    );
    let can_list_versions = has_capability(
        onboarding,
        ctx.subject_id,
        tenant_id,
        &comm.community_id,
        OnboardingCapability::FormConfigure,
    );
    let has_onboarding_publish = has_capability(
        onboarding,
        ctx.subject_id,
        tenant_id,
        &comm.community_id,
        OnboardingCapability::FormPublish,
    );

    let target_scope = match resource_id {
        Some(rid) => Scope::Resource {
            project_id: tenant_id.to_owned(),
            resource_id: rid.to_owned(),
        },
        None => Scope::Project {
            project_id: tenant_id.to_owned(),
        },
    };
    let has_authority_publish = home_projection::subject_has_action(
        authority,
        ctx.subject_id,
        &target_scope,
        Action::FormPublish,
        ctx.now_secs,
    );
    let can_publish = has_onboarding_publish && has_authority_publish;

    if !(can_configure_settings || can_draft || can_preview || can_list_versions || can_publish) {
        return Err(OnboardingError::forbidden("EDITOR_PROJECTION_FORBIDDEN"));
    }

    let can_start_onboarding = has_capability(
        onboarding,
        ctx.subject_id,
        tenant_id,
        &comm.community_id,
        OnboardingCapability::OnboardingSelf,
    );
    let can_submit = has_capability(
        onboarding,
        ctx.subject_id,
        tenant_id,
        &comm.community_id,
        OnboardingCapability::SubmissionSelf,
    );

    let active_draft = onboarding.active_draft_for_community(&comm.community_id);
    let active_form_id = active_draft
        .map(|d| d.form_id.as_str())
        .or(comm.current_form_id.as_deref());
    let active_draft_version = active_draft.map(|d| d.version);

    Ok(json!({
        "view": "EDITOR",
        "self": Value::Null,
        "editor": {
            "community_id": comm.community_id,
            "community_version": comm.version,
            "active_form_id": active_form_id,
            "active_draft_version": active_draft_version,
            "current_published_version": comm.current_form_version,
            "current_rules_version": comm.current_rules_version,
            "mandatory_rules_replacement": comm.mandatory_rules_replacement,
            "capabilities": {
                "can_configure_settings": can_configure_settings,
                "can_draft": can_draft,
                "can_preview": can_preview,
                "can_publish": can_publish,
                "can_list_versions": can_list_versions,
                "can_start_onboarding": can_start_onboarding,
                "can_submit": can_submit,
            },
        },
    }))
}

/// Handles `CR-04.onboarding.projection.v1` (strictly read-only applicant self-projection,
/// sanitized attribution evidence summary, and form editor capability/version projection).
pub fn handle_onboarding_projection(
    onboarding: &OnboardingState,
    authority: &AuthorityState,
    ctx: &OnboardingContext<'_>,
    req_val: &Value,
) -> Result<OnboardingOutcome, OnboardingError> {
    ensure_not_bootstrap(ctx)?;
    if ctx.subject_id.is_empty() {
        return Err(OnboardingError::unauthenticated("SUBJECT_REQUIRED"));
    }

    let req: ProjectionRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| OnboardingError::invalid_request("INVALID_PROJECTION_REQUEST"))?;
    let _ = &req.security_references;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(OnboardingError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }
    let (tenant_id, resource_id) = req.scope.require_tenant_scope()?;

    let community_id_opt = req
        .input
        .community_id
        .as_deref()
        .or(req.scope.community_id.as_deref());
    let view = req.input.view.as_deref().unwrap_or("SELF");

    let result = match view {
        "SELF" => handle_self_view(
            onboarding,
            ctx,
            &tenant_id,
            community_id_opt,
            req.input.submission_id.as_deref(),
        )?,
        "EDITOR" => handle_editor_view(
            onboarding,
            authority,
            ctx,
            &tenant_id,
            resource_id.as_deref(),
            community_id_opt,
        )?,
        _ => {
            return Err(OnboardingError::invalid_request_field(
                "PROJECTION_VIEW_INVALID",
                "input.view",
                "UNSUPPORTED_VIEW",
            ));
        }
    };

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
        authority::model::{CapabilityGrant, Membership, Project, ProjectStatus, Role, Status},
        core_ops::onboarding::model::{
            DEFAULT_SUBMISSION_TTL_SECS, DEV27_SEED_TS_SECS, FormVersionRecord, FormVersionState,
            LocalizedText, SUBJECT_APPLICANT_2, SourceAnswer, ensure_synthetic_dev27_fixtures,
        },
        mfa::MfaState,
    };
    use std::collections::BTreeSet;

    const NOW: i64 = DEV27_SEED_TS_SECS + 600;
    const OWNER_ID: &str = "subj-dev25-owner";
    const ADMIN_ID: &str = "subj-dev25-admin";
    const APPLICANT_ID: &str = "subj-dev25-applicant";
    const MEMBER_ID: &str = "subj-dev25-member";
    const FOREIGN_ID: &str = "subj-dev25-foreign";

    fn make_ctx(subject_id: &'static str, now_secs: i64) -> OnboardingContext<'static> {
        OnboardingContext {
            subject_id,
            provider_subject: "92500",
            audience_bot_id: "bot-dev25-alpha",
            session_id: "sess-attr-test",
            session_purpose: "STANDARD",
            session_expires_at_secs: now_secs + 3600,
            locale: "ru",
            correlation_id: "corr-attr-test-1",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
            audit_events: Vec::new(),
        }
    }

    fn seed_authority_for_alpha() -> AuthorityState {
        let mut authority = AuthorityState::default();
        authority.projects.insert(
            "proj-alpha".to_owned(),
            Project {
                id: "proj-alpha".to_owned(),
                owner_subject_id: OWNER_ID.to_owned(),
                ownership_epoch: 1,
                version: 1,
                status: ProjectStatus::Active,
            },
        );
        for (mid, sid, role) in [
            ("mem-owner", OWNER_ID, Role::Owner),
            ("mem-admin", ADMIN_ID, Role::Admin),
        ] {
            authority.memberships.insert(
                mid.to_owned(),
                Membership {
                    id: mid.to_owned(),
                    subject_id: sid.to_owned(),
                    project_id: "proj-alpha".to_owned(),
                    role,
                    epoch: 1,
                    version: 1,
                    status: Status::Active,
                },
            );
        }

        let owner_actions: BTreeSet<Action> = [Action::ProjectRead, Action::FormPublish]
            .into_iter()
            .collect();
        authority.grants.insert(
            "grant-owner-root".to_owned(),
            CapabilityGrant {
                id: "grant-owner-root".to_owned(),
                subject_id: OWNER_ID.to_owned(),
                scope: Scope::Project {
                    project_id: "proj-alpha".to_owned(),
                },
                actions: owner_actions,
                delegable: true,
                issuer_subject_id: OWNER_ID.to_owned(),
                parent_grant_id: None,
                issuer_epoch: 1,
                subject_epoch: 1,
                ownership_epoch: 1,
                version: 1,
                status: Status::Active,
                expires_at: Some(NOW + 3600),
            },
        );

        // Even when Admin holds AuthorityState Action::FormPublish, Admin lacks
        // OnboardingCapability::FormPublish in DEV-27 fixtures -> can_publish MUST be false.
        let admin_actions: BTreeSet<Action> = [Action::ProjectRead, Action::FormPublish]
            .into_iter()
            .collect();
        authority.grants.insert(
            "grant-admin".to_owned(),
            CapabilityGrant {
                id: "grant-admin".to_owned(),
                subject_id: ADMIN_ID.to_owned(),
                scope: Scope::Project {
                    project_id: "proj-alpha".to_owned(),
                },
                actions: admin_actions,
                delegable: false,
                issuer_subject_id: OWNER_ID.to_owned(),
                parent_grant_id: Some("grant-owner-root".to_owned()),
                issuer_epoch: 1,
                subject_epoch: 1,
                ownership_epoch: 1,
                version: 1,
                status: Status::Active,
                expires_at: Some(NOW + 3600),
            },
        );
        authority
    }

    fn seed_submission_and_touch(
        ob: &mut OnboardingState,
        submission_id: &str,
        community_id: &str,
        subject_id: &str,
        state: SubmissionState,
        self_report: Option<SourceAnswer>,
    ) {
        let route = ob.lookup_observed_route(community_id, subject_id).cloned();
        let has_route = route.is_some();

        ob.submissions.insert(
            submission_id.to_owned(),
            OnboardingSubmissionRecord {
                submission_id: submission_id.to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                community_id: community_id.to_owned(),
                subject_id: subject_id.to_owned(),
                form_id: format!("form-{community_id}-v1"),
                form_version: 1,
                rules_version: 1,
                entry_generation: 1,
                state,
                version: if state == SubmissionState::Submitted {
                    2
                } else {
                    1
                },
                answer: self_report.clone(),
                accepted_rules: state == SubmissionState::Submitted,
                rules_accepted_at_secs: if state == SubmissionState::Submitted {
                    Some(NOW)
                } else {
                    None
                },
                initial_space_policy_id: format!("isp-{community_id}"),
                initial_space_policy_revision: 1,
                expiry_reason: None,
                created_at_secs: NOW - 100,
                last_activity_at_secs: NOW - 50,
                expires_at_secs: NOW + DEFAULT_SUBMISSION_TTL_SECS,
                submitted_at_secs: if state == SubmissionState::Submitted {
                    Some(NOW)
                } else {
                    None
                },
            },
        );

        ob.attribution_touches.insert(
            submission_id.to_owned(),
            AttributionTouchRecord {
                touch_id: format!("touch-{submission_id}"),
                submission_id: submission_id.to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                community_id: community_id.to_owned(),
                subject_id: subject_id.to_owned(),
                observed_invite: route.as_ref().and_then(|r| r.observed_invite.clone()),
                campaign_id: route.as_ref().and_then(|r| r.campaign_id.clone()),
                campaign_revision: route.as_ref().and_then(|r| r.campaign_revision),
                observed_synthetic: route.as_ref().is_some_and(|r| r.observed_synthetic),
                observed_at_secs: if has_route { Some(NOW - 100) } else { None },
                self_report,
                self_reported_at_secs: if state == SubmissionState::Submitted {
                    Some(NOW)
                } else {
                    None
                },
                created_at_secs: NOW - 100,
            },
        );
    }

    #[test]
    fn self_projection_separates_observed_from_self_report_on_alpha_and_gamma() {
        let mut mfa = MfaState::default();
        ensure_synthetic_dev27_fixtures(&mut mfa);
        let authority = seed_authority_for_alpha();

        // comm-alpha: NO observed route -> observed_kind MUST stay UNKNOWN even after self-report!
        seed_submission_and_touch(
            &mut mfa.onboarding,
            "sub-alpha-1",
            "comm-alpha",
            APPLICANT_ID,
            SubmissionState::Submitted,
            Some(SourceAnswer {
                choice_id: "ch-other".to_owned(),
                other_text: Some("Friend shared invite link".to_owned()),
            }),
        );

        // comm-gamma: deterministic synthetic observed route -> OBSERVED_CONTEXT + observed_synthetic: true
        seed_submission_and_touch(
            &mut mfa.onboarding,
            "sub-gamma-1",
            "comm-gamma",
            APPLICANT_ID,
            SubmissionState::Submitted,
            Some(SourceAnswer {
                choice_id: "ch-telegram-channel".to_owned(),
                other_text: None,
            }),
        );

        let ctx = make_ctx(APPLICANT_ID, NOW);

        // Check comm-alpha (unobserved + self-reported)
        let alpha_req = json!({
            "request_id": "req-proj-alpha",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "community_id": "comm-alpha", "view": "SELF" }
        });
        let alpha_out =
            handle_onboarding_projection(&mfa.onboarding, &authority, &ctx, &alpha_req)
                .expect("alpha self projection");
        assert!(!alpha_out.mutated);
        let alpha_self = &alpha_out.envelope["result"]["self"];
        assert_eq!(alpha_self["submission_id"], "sub-alpha-1");
        assert_eq!(alpha_self["state"], "SUBMITTED");
        assert_eq!(alpha_self["grant_state"], "NONE");
        assert_eq!(alpha_self["decision_state"], "NOT_ISSUED");
        assert_eq!(alpha_self["membership_observation"], "UNKNOWN");
        assert_eq!(alpha_self["operation_state"], "NONE");
        assert_eq!(alpha_self["attribution"]["observed_kind"], "UNKNOWN");
        assert_eq!(alpha_self["attribution"]["observed_synthetic"], false);
        assert!(alpha_self["attribution"]["observed_invite"].is_null());
        assert!(alpha_self["attribution"]["campaign_id"].is_null());
        assert_eq!(
            alpha_self["attribution"]["self_report"]["choice_id"],
            "ch-other"
        );
        assert_eq!(
            alpha_self["attribution"]["self_report"]["other_text"],
            "Friend shared invite link"
        );
        assert_eq!(
            alpha_self["attribution"]["evidence_quality"],
            "SELF_REPORTED_ONLY"
        );

        // Check comm-gamma (synthetic observed + self-reported)
        let gamma_req = json!({
            "request_id": "req-proj-gamma",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "community_id": "comm-gamma", "submission_id": "sub-gamma-1" }
        });
        let gamma_out =
            handle_onboarding_projection(&mfa.onboarding, &authority, &ctx, &gamma_req)
                .expect("gamma self projection");
        assert!(!gamma_out.mutated);
        let gamma_attr = &gamma_out.envelope["result"]["self"]["attribution"];
        assert_eq!(gamma_attr["observed_kind"], "OBSERVED_CONTEXT");
        assert_eq!(gamma_attr["observed_synthetic"], true);
        assert_eq!(gamma_attr["observed_invite"], "invite-gamma-synth-01");
        assert_eq!(gamma_attr["campaign_id"], "camp-gamma-synth-01");
        assert_eq!(gamma_attr["campaign_revision"], 1);
        assert_eq!(gamma_attr["self_report"]["choice_id"], "ch-telegram-channel");
        assert_eq!(gamma_attr["evidence_quality"], "OBSERVED_AND_SELF_REPORTED");
    }

    #[test]
    fn self_projection_rejects_cross_subject_submission_and_computes_read_only_expiry() {
        let mut mfa = MfaState::default();
        ensure_synthetic_dev27_fixtures(&mut mfa);
        let authority = seed_authority_for_alpha();

        seed_submission_and_touch(
            &mut mfa.onboarding,
            "sub-alpha-inprog",
            "comm-alpha",
            APPLICANT_ID,
            SubmissionState::InProgress,
            None,
        );

        // Cross-subject read by APPLICANT_2 MUST fail closed
        let foreign_sub_ctx = make_ctx(SUBJECT_APPLICANT_2, NOW);
        let cross_req = json!({
            "request_id": "req-cross-sub",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "community_id": "comm-alpha", "submission_id": "sub-alpha-inprog" }
        });
        let err = handle_onboarding_projection(&mfa.onboarding, &authority, &foreign_sub_ctx, &cross_req)
            .expect_err("cross-subject submission must be rejected");
        assert_eq!(err.status, 403);
        assert_eq!(err.code, "FORBIDDEN");

        // Owner reading past expiry sees EXPIRED / TTL_EXPIRED read-only without mutating state
        let expired_ctx = make_ctx(APPLICANT_ID, NOW + DEFAULT_SUBMISSION_TTL_SECS + 10);
        let exp_req = json!({
            "request_id": "req-exp-check",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "community_id": "comm-alpha" }
        });
        let exp_out = handle_onboarding_projection(&mfa.onboarding, &authority, &expired_ctx, &exp_req)
            .expect("expired read-only projection");
        assert!(!exp_out.mutated);
        assert_eq!(exp_out.envelope["result"]["self"]["state"], "EXPIRED");
        assert_eq!(
            exp_out.envelope["result"]["self"]["expiry_reason"],
            "TTL_EXPIRED"
        );
        // Stored record remains untouched (strictly read-only).
        assert_eq!(
            mfa.onboarding.submissions["sub-alpha-inprog"].state,
            SubmissionState::InProgress
        );
    }

    #[test]
    fn editor_projection_evaluates_role_free_capabilities_and_draft_pointers() {
        let mut mfa = MfaState::default();
        ensure_synthetic_dev27_fixtures(&mut mfa);
        let mut authority = seed_authority_for_alpha();

        // Seed an active DRAFT on comm-gamma
        mfa.onboarding.forms.insert(
            OnboardingState::form_version_key("form-gamma-1", 1),
            FormVersionRecord {
                form_id: "form-gamma-1".to_owned(),
                community_id: "comm-gamma".to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                version: 1,
                state: FormVersionState::Draft,
                rules_text: "H\n\nI\n\nQ\n\nR".to_owned(),
                rules_i18n: LocalizedText {
                    ru: "H\n\nI\n\nQ\n\nR".to_owned(),
                    en: Some("H\n\nI\n\nQ\n\nR".to_owned()),
                },
                choices: Vec::new(),
                rules_version: None,
                created_at_secs: NOW,
                updated_at_secs: NOW,
                published_at_secs: None,
                retired_at_secs: None,
            },
        );

        let editor_req = json!({
            "request_id": "req-editor-gamma",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "community_id": "comm-gamma", "view": "EDITOR" }
        });

        // Owner holds BOTH OnboardingCapability::FormPublish and AuthorityState Action::FormPublish
        let owner_ctx = make_ctx(OWNER_ID, NOW);
        let owner_out =
            handle_onboarding_projection(&mfa.onboarding, &authority, &owner_ctx, &editor_req)
                .expect("owner editor projection");
        assert!(!owner_out.mutated);
        let owner_ed = &owner_out.envelope["result"]["editor"];
        assert_eq!(owner_ed["community_id"], "comm-gamma");
        assert_eq!(owner_ed["active_form_id"], "form-gamma-1");
        assert_eq!(owner_ed["active_draft_version"], 1);
        assert!(owner_ed["current_published_version"].is_null());
        assert_eq!(owner_ed["capabilities"]["can_configure_settings"], true);
        assert_eq!(owner_ed["capabilities"]["can_draft"], true);
        assert_eq!(owner_ed["capabilities"]["can_preview"], true);
        assert_eq!(owner_ed["capabilities"]["can_publish"], true);
        assert_eq!(owner_ed["capabilities"]["can_list_versions"], true);

        // Admin has FormDraft/FormPreview/FormConfigure but NOT OnboardingCapability::FormPublish
        let admin_ctx = make_ctx(ADMIN_ID, NOW);
        let admin_out =
            handle_onboarding_projection(&mfa.onboarding, &authority, &admin_ctx, &editor_req)
                .expect("admin editor projection");
        let admin_caps = &admin_out.envelope["result"]["editor"]["capabilities"];
        assert_eq!(admin_caps["can_draft"], true);
        assert_eq!(admin_caps["can_preview"], true);
        assert_eq!(admin_caps["can_list_versions"], true);
        assert_eq!(admin_caps["can_publish"], false);
        assert_eq!(admin_caps["can_configure_settings"], false);

        // Revoking Owner's AuthorityState Action::FormPublish immediately flips can_publish -> false
        authority
            .grants
            .get_mut("grant-owner-root")
            .expect("owner grant")
            .actions
            .remove(&Action::FormPublish);
        let owner_revoked_out =
            handle_onboarding_projection(&mfa.onboarding, &authority, &owner_ctx, &editor_req)
                .expect("owner editor projection after authority revocation");
        assert_eq!(
            owner_revoked_out.envelope["result"]["editor"]["capabilities"]["can_publish"],
            false
        );

        // Member & Foreign owner MUST be rejected with 403 FORBIDDEN on EDITOR view
        let member_ctx = make_ctx(MEMBER_ID, NOW);
        let member_err =
            handle_onboarding_projection(&mfa.onboarding, &authority, &member_ctx, &editor_req)
                .expect_err("member editor view rejected");
        assert_eq!(member_err.status, 403);

        let foreign_ctx = make_ctx(FOREIGN_ID, NOW);
        let foreign_err =
            handle_onboarding_projection(&mfa.onboarding, &authority, &foreign_ctx, &editor_req)
                .expect_err("foreign editor view rejected");
        assert_eq!(foreign_err.status, 403);
    }

    #[test]
    fn self_projection_scrubs_deleted_answers_and_exposes_touch_history_reentry_and_correction() {
        let mut mfa = MfaState::default();
        ensure_synthetic_dev27_fixtures(&mut mfa);
        let authority = seed_authority_for_alpha();

        seed_submission_and_touch(
            &mut mfa.onboarding,
            "sub-del-1",
            "comm-alpha",
            APPLICANT_ID,
            SubmissionState::Submitted,
            Some(SourceAnswer {
                choice_id: "ch-other".to_owned(),
                other_text: Some("Sensitive user answer to scrub".to_owned()),
            }),
        );
        mfa.onboarding.touch_history.push(AttributionTouchHistoryRecord {
            evidence_id: "ev-first-1".to_owned(),
            tenant_id: "proj-alpha".to_owned(),
            community_id: "comm-alpha".to_owned(),
            subject_id: APPLICANT_ID.to_owned(),
            entry_generation: 1,
            submission_id: Some("sub-del-1".to_owned()),
            dedup_key: "dk-1".to_owned(),
            observed_invite: Some("invite-first".to_owned()),
            campaign_id: Some("camp-1".to_owned()),
            campaign_revision: Some(1),
            observed_category_tag: Some("telegram_channel".to_owned()),
            observed_synthetic: true,
            provenance: "OBSERVED_SERVER".to_owned(),
            observed_at_secs: Some(NOW - 200),
            accepted_at_secs: NOW - 150,
            self_report: Some(SourceAnswer {
                choice_id: "ch-other".to_owned(),
                other_text: Some("Sensitive user answer to scrub".to_owned()),
            }),
            is_reused_form: false,
        });
        mfa.onboarding.touch_history.push(AttributionTouchHistoryRecord {
            evidence_id: "ev-last-2".to_owned(),
            tenant_id: "proj-alpha".to_owned(),
            community_id: "comm-alpha".to_owned(),
            subject_id: APPLICANT_ID.to_owned(),
            entry_generation: 2,
            submission_id: Some("sub-del-1".to_owned()),
            dedup_key: "dk-2".to_owned(),
            observed_invite: Some("invite-second".to_owned()),
            campaign_id: None,
            campaign_revision: None,
            observed_category_tag: None,
            observed_synthetic: true,
            provenance: "OBSERVED_SERVER".to_owned(),
            observed_at_secs: Some(NOW - 40),
            accepted_at_secs: NOW - 30,
            self_report: None,
            is_reused_form: true,
        });
        let gk = OnboardingState::entry_generation_key("proj-alpha", "comm-alpha", APPLICANT_ID);
        mfa.onboarding
            .entry_generations
            .entry(gk)
            .or_default()
            .push(crate::core_ops::onboarding::model::EntryGenerationRecord {
                generation_id: "gen-2".to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                subject_id: APPLICANT_ID.to_owned(),
                entry_generation: 2,
                status: "REENTER_PRESENT".to_owned(),
                confirmed_present: true,
                left_at_secs: Some(NOW - 60),
                entered_at_secs: Some(NOW - 40),
                created_at_secs: NOW - 40,
                synthetic_adapter: true,
                dedup_key: None,
            });
        {
            let ext = mfa.onboarding.ensure_sub_ext_mut("sub-del-1");
            ext.reused_from_submission_id = Some("sub-prev-0".to_owned());
            ext.last_correction_id = Some("corr-del-1".to_owned());
            ext.deletion_status = SubmissionPrivacyStatus::DeletionPending;
        }

        let ctx = make_ctx(APPLICANT_ID, NOW);
        let req = json!({
            "request_id": "req-del-self",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "community_id": "comm-alpha", "submission_id": "sub-del-1", "view": "SELF" }
        });
        let out = handle_onboarding_projection(&mfa.onboarding, &authority, &ctx, &req)
            .expect("deleted self projection");
        let self_val = &out.envelope["result"]["self"];

        // Privacy scrubbing: deleted answer MUST NOT appear anywhere in self projection
        assert_eq!(self_val["state"], "DELETION_PENDING");
        assert_eq!(self_val["deletion_state"], "DELETION_PENDING");
        assert!(self_val["answer"].is_null());
        assert!(self_val["attribution"]["self_report"].is_null());
        assert_eq!(self_val["decision_state"], "NOT_ISSUED");
        assert_eq!(self_val["confirmed_entry_generation"], 2);
        assert_eq!(self_val["reused_from_submission_id"], "sub-prev-0");
        assert_eq!(self_val["correction_id"], "corr-del-1");
        assert_eq!(self_val["correction_state"], "APPLYING");

        // Touch history preserves first/last order while scrubbing deleted self_report
        assert_eq!(self_val["first_touch"]["evidence_id"], "ev-first-1");
        assert!(self_val["first_touch"]["self_report"].is_null());
        assert_eq!(self_val["last_touch"]["evidence_id"], "ev-last-2");
        assert_eq!(self_val["touch_history"].as_array().expect("arr").len(), 2);
        let serialized = out.envelope.to_string();
        assert!(!serialized.contains("Sensitive user answer to scrub"));
    }
}
