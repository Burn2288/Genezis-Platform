//! DEV-27 Wave 2 (S4 ownership): Form Publish, Immutable Version History & RulesVersion Mapping
//! (`CR-04.form.publish.v1`, `CR-04.form.versions.list.v1`).
//!
//! Security & architectural invariants:
//! - Publishing requires BOTH explicit `OnboardingCapability::FormPublish` AND live
//!   `AuthorityState` `Action::FormPublish` (`home_projection::subject_has_action` ->
//!   `authority::policy::current_grant`), plus a fresh single-use intent-bound Step-Up
//!   proof bound to `("CR-04.form.publish.v1", Some(form_id))`.
//! - Drafts and published/retired versions are strictly immutable once published;
//!   publishing a draft at `expected_version == draft.version` retires prior `PUBLISHED`
//!   (and the consumed `DRAFT`) without mutating their historical fields, and stores a
//!   new immutable `PUBLISHED` record at `new_version = draft.version + 1` (`>= 2`).
//! - RulesVersion mapping: unchanged normalized `rules_body` reuses the current
//!   `rules_version` and keeps all existing `IN_PROGRESS` submissions untouched;
//!   materially changed `rules_body` on a subsequent publish creates `rules_version + 1`
//!   and transitions prior `IN_PROGRESS` submissions (`rules_version < new`) to
//!   `SubmissionState::Expired` (`expiry_reason = "POLICY_REPLACED"`). `SUBMITTED`
//!   attempts are never altered.
//! - Uses caller-supplied `ctx.now_secs` only; zero ambient clock calls, zero let-chains.

use super::{
    OnboardingContext, OnboardingOutcome, SecurityReferencesInput, WireScopeSelector,
    check_idempotency, ensure_not_bootstrap, format_utc_rfc3339, push_audit_event, push_event,
    record_commit_receipt, sha256_payload_hex, store_idempotency,
    verify_and_consume_step_up_proof, wrap_ok,
    model::{
        FormChoiceRecord, FormVersionRecord, FormVersionState, LocalizedText, MAX_FORM_TEXT_LEN,
        OnboardingCapability, OnboardingError, OnboardingState, RulesVersionRecord,
        SubmissionState, contains_html_or_forbidden_control, has_capability, has_tenant_capability,
        is_valid_opaque_id, normalize_nfc_trim, parse_and_validate_form_text, scalar_len,
        validate_choices,
    },
};
use crate::{
    authority::model::{Action, AuthorityState, Scope},
    core_ops::{home_projection, management_ops::ManagementOpsState},
    mfa::step_up::StepUpState,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

const DEFAULT_VERSIONS_LIMIT: usize = 25;
const MAX_VERSIONS_LIMIT: usize = 100;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FormPublishInput {
    community_id: String,
    form_id: String,
    choices: Vec<FormChoiceRecord>,
    rules_text: String,
    #[serde(default)]
    rules_i18n: Option<LocalizedText>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FormPublishRequest {
    request_id: String,
    scope: WireScopeSelector,
    input: FormPublishInput,
    idempotency_key: String,
    expected_version: u64,
    #[serde(default)]
    security_references: Option<SecurityReferencesInput>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FormVersionsListInput {
    form_id: String,
    #[serde(default)]
    after_version: Option<u64>,
    #[serde(default)]
    limit: Option<usize>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FormVersionsListRequest {
    request_id: String,
    scope: WireScopeSelector,
    input: FormVersionsListInput,
    #[serde(default)]
    security_references: Option<SecurityReferencesInput>,
}

/// Handles `CR-04.form.publish.v1` (requires `OnboardingCapability::FormPublish` +
/// live `AuthorityState` `Action::FormPublish` + fresh intent-bound Step-Up proof).
pub fn handle_form_publish(
    onboarding: &mut OnboardingState,
    authority: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
    ctx: &mut OnboardingContext<'_>,
    req_val: &Value,
) -> Result<OnboardingOutcome, OnboardingError> {
    publish(onboarding, authority, ctx, req_val, |req, ctx, tenant| {
        verify_and_consume_step_up_proof(
            mgmt, step_up, req.security_references.as_ref(), ctx, tenant,
            "CR-04.form.publish.v1", Some(&req.input.form_id), true,
        ).map(|_| ())
    })
}

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) fn personal_target(
    state: &OnboardingState, owner: &str, tenant: &str, community: &str, request: &Value,
) -> Option<(String, u64)> {
    let req: FormPublishRequest = serde_json::from_value(request.clone()).ok()?;
    let input = &req.input;
    if request["scope"] != json!({"kind":"TENANT","tenant_id":tenant})
        || input.community_id != community || req.expected_version == 0
        || !is_valid_opaque_id(&req.request_id) || !is_valid_opaque_id(&req.idempotency_key)
        || !is_valid_opaque_id(&input.form_id)
        || !has_capability(state, owner, tenant, community, OnboardingCapability::FormPublish)
    {
        return None;
    }
    let config = state.communities.get(community)?;
    let draft = state.get_form_version(&input.form_id, req.expected_version)?;
    // A committed request may read its receipt after the draft was retired.
    // The shared CAS below still requires a current draft for every new write.
    let replay = request.get("security_references").is_some();
    if config.tenant_id != tenant || config.community_id != community
        || draft.tenant_id != tenant || draft.community_id != community
        || draft.form_id != input.form_id || draft.version != req.expected_version
        || (!replay && (draft.state != FormVersionState::Draft ||
            state.forms.values().any(|v| v.form_id == input.form_id && v.version > draft.version)))
        || draft.rules_text != input.rules_text || input.rules_i18n.as_ref() != Some(&draft.rules_i18n)
        || draft.choices.len() != input.choices.len()
    {
        return None;
    }
    for (saved, choice) in draft.choices.iter().zip(&input.choices) {
        // Preview localizes the presentation label. Both stored translations,
        // order, IDs and choice kinds must still match the saved snapshot.
        if saved.choice_id != choice.choice_id || saved.kind != choice.kind
            || saved.label_i18n != choice.label_i18n
            || !(choice.label == saved.label || ["ru", "en"].iter().any(|locale|
                choice.label == super::model::resolve_choice_label(saved, locale)))
        {
            return None;
        }
    }
    Some((req.input.form_id, req.expected_version))
}

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) fn publish_personal(
    state: &mut crate::mfa::MfaState, ctx: &mut OnboardingContext<'_>, request: &Value,
    proof: crate::core_ops::ft_connection::Publication,
) -> Result<OnboardingOutcome, OnboardingError> {
    publish(&mut state.onboarding, &state.authority, ctx, request, |_, ctx, tenant| {
        proof.consume(&mut state.ft_projects.connection, ctx.subject_id, tenant, request)
            .map_err(|_| OnboardingError::forbidden("FT_PUBLICATION_PROOF_REQUIRED"))
    })
}

fn publish(
    onboarding: &mut OnboardingState,
    authority: &AuthorityState,
    ctx: &mut OnboardingContext<'_>,
    req_val: &Value,
    consume: impl FnOnce(&FormPublishRequest, &OnboardingContext<'_>, &str) -> Result<(), OnboardingError>,
) -> Result<OnboardingOutcome, OnboardingError> {
    ensure_not_bootstrap(ctx)?;

    let req: FormPublishRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| OnboardingError::invalid_request("INVALID_FORM_PUBLISH_REQUEST"))?;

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
    if !is_valid_opaque_id(&req.input.community_id) {
        return Err(OnboardingError::invalid_request_field(
            "COMMUNITY_ID_INVALID",
            "input.community_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.input.form_id) {
        return Err(OnboardingError::invalid_request_field(
            "FORM_ID_INVALID",
            "input.form_id",
            "FORMAT",
        ));
    }

    let (tenant_id, scope_res_id) = req.scope.require_tenant_scope()?;

    let community_matches_tenant = match onboarding.communities.get(&req.input.community_id) {
        Some(comm) => comm.tenant_id == tenant_id,
        None => false,
    };
    if !community_matches_tenant {
        return Err(OnboardingError::not_found("COMMUNITY_NOT_FOUND"));
    }

    // Dual role-free authorization: explicit OnboardingCapability::FormPublish AND
    // live DEV-12 AuthorityState Action::FormPublish via authority::policy::current_grant.
    if !has_capability(
        onboarding,
        ctx.subject_id,
        &tenant_id,
        &req.input.community_id,
        OnboardingCapability::FormPublish,
    ) {
        return Err(OnboardingError::forbidden("FORM_PUBLISH_FORBIDDEN"));
    }

    let target_scope = match scope_res_id.as_deref() {
        Some(rid) => Scope::Resource {
            project_id: tenant_id.clone(),
            resource_id: rid.to_owned(),
        },
        None => Scope::Project {
            project_id: tenant_id.clone(),
        },
    };
    if !home_projection::subject_has_action(
        authority,
        ctx.subject_id,
        &target_scope,
        Action::FormPublish,
        ctx.now_secs,
    ) {
        return Err(OnboardingError::forbidden(
            "FORM_PUBLISH_AUTHORITY_FORBIDDEN",
        ));
    }

    if contains_html_or_forbidden_control(&req.input.rules_text) {
        return Err(OnboardingError::invalid_request_field(
            "FORM_TEXT_FORBIDDEN_CHARS",
            "input.rules_text",
            "FORMAT",
        ));
    }
    if scalar_len(&normalize_nfc_trim(&req.input.rules_text)) > MAX_FORM_TEXT_LEN {
        return Err(OnboardingError::invalid_request_field(
            "FORM_TEXT_TOO_LONG",
            "input.rules_text",
            "RANGE",
        ));
    }

    let (ru_raw, en_raw) = match req.input.rules_i18n.as_ref() {
        Some(i18n) => (i18n.ru.as_str(), i18n.en.as_deref()),
        None => (req.input.rules_text.as_str(), None),
    };
    let (parsed_ru, parsed_en) = parse_and_validate_form_text(ru_raw, en_raw)?;
    let normalized_choices = validate_choices(&req.input.choices)?;

    let normalized_rules_i18n = LocalizedText {
        ru: parsed_ru.to_wire_text(),
        en: parsed_en.as_ref().map(|p| p.to_wire_text()),
    };
    let normalized_rules_text = normalized_rules_i18n.ru.clone();

    // Check idempotency ledger BEFORE consuming Step-Up proof or checking CAS so
    // exact retries of an already-committed publish return the stored receipt safely.
    let payload_sha = sha256_payload_hex(
        "CR-04.form.publish.v1",
        &json!({
            "tenant_id": tenant_id,
            "community_id": req.input.community_id,
            "form_id": req.input.form_id,
            "expected_version": req.expected_version,
            "rules_text": normalized_rules_text,
            "rules_i18n": normalized_rules_i18n,
            "choices": normalized_choices,
        }),
    );
    if let Some(prev) = check_idempotency(
        onboarding,
        "CR-04.form.publish.v1",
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

    // Locate all existing versions for `(tenant_id, community_id, form_id)` and verify
    // an active DRAFT matches `expected_version` and is the latest version of `form_id`.
    let mut max_form_version: Option<u64> = None;
    let mut latest_draft_version: Option<u64> = None;
    let mut historical_choice_kinds: BTreeMap<String, crate::core_ops::onboarding::model::ChoiceKind> =
        BTreeMap::new();

    for rec in onboarding.forms.values() {
        if rec.form_id != req.input.form_id {
            continue;
        }
        if rec.tenant_id != tenant_id || rec.community_id != req.input.community_id {
            return Err(OnboardingError::not_found("FORM_NOT_FOUND"));
        }
        max_form_version = Some(match max_form_version {
            Some(cur) => cur.max(rec.version),
            None => rec.version,
        });
        if rec.state == FormVersionState::Draft {
            latest_draft_version = Some(match latest_draft_version {
                Some(cur) => cur.max(rec.version),
                None => rec.version,
            });
        } else {
            for ch in &rec.choices {
                historical_choice_kinds
                    .entry(ch.choice_id.clone())
                    .or_insert(ch.kind);
            }
        }
    }

    let Some(max_ver) = max_form_version else {
        return Err(OnboardingError::not_found("FORM_NOT_FOUND"));
    };

    let draft_version = match onboarding.get_form_version(&req.input.form_id, req.expected_version) {
        Some(rec) => {
            if rec.tenant_id != tenant_id || rec.community_id != req.input.community_id {
                return Err(OnboardingError::not_found("FORM_NOT_FOUND"));
            }
            if rec.state != FormVersionState::Draft {
                if latest_draft_version.is_some() {
                    return Err(OnboardingError::version_conflict(
                        "FORM_DRAFT_VERSION_CONFLICT",
                    ));
                }
                return Err(OnboardingError::invalid_state("FORM_VERSION_NOT_DRAFT"));
            }
            if rec.version != max_ver {
                return Err(OnboardingError::version_conflict(
                    "FORM_DRAFT_VERSION_STALE",
                ));
            }
            rec.version
        }
        None => {
            if latest_draft_version.is_some() {
                return Err(OnboardingError::version_conflict(
                    "FORM_DRAFT_VERSION_CONFLICT",
                ));
            }
            return Err(OnboardingError::invalid_state("FORM_DRAFT_REQUIRED"));
        }
    };

    // Enforce historical ChoiceId immutability: reusing a historical published choice_id
    // with a different ChoiceKind is forbidden.
    for ch in &normalized_choices {
        if let Some(&prev_kind) = historical_choice_kinds.get(&ch.choice_id) {
            if prev_kind != ch.kind {
                return Err(OnboardingError::invalid_state("CHOICE_ID_KIND_IMMUTABLE"));
            }
        }
    }

    let new_version = draft_version
        .checked_add(1)
        .ok_or(OnboardingError::invalid_state("FORM_VERSION_OVERFLOW"))?;
    if onboarding
        .get_form_version(&req.input.form_id, new_version)
        .is_some()
    {
        return Err(OnboardingError::version_conflict(
            "FORM_VERSION_ALREADY_EXISTS",
        ));
    }

    // Consume fresh single-use intent-bound Step-Up proof only after all preconditions succeed.
    consume(&req, ctx, &tenant_id)?;

    // Determine RulesVersion mapping before mutating records.
    let new_rules_body_ru = parsed_ru.rules_body;
    let new_rules_body_en = parsed_en.map(|p| p.rules_body);
    let current_rules_ver_opt = onboarding
        .communities
        .get(&req.input.community_id)
        .and_then(|c| c.current_rules_version);
    let prev_rules = current_rules_ver_opt
        .and_then(|rv| onboarding.get_rules_version(&req.input.community_id, rv));

    let (resolved_rules_version, insert_new_rules, rules_materially_changed) = match prev_rules {
        Some(existing)
            if existing.rules_body_ru == new_rules_body_ru
                && existing.rules_body_en == new_rules_body_en =>
        {
            (existing.rules_version, false, false)
        }
        Some(existing) => (existing.rules_version.saturating_add(1), true, true),
        None => (1, true, false),
    };

    // Atomically retire prior PUBLISHED versions and the consumed DRAFT of this form
    // without modifying their historical choices, rules_text, rules_i18n, or rules_version.
    for rec in onboarding.forms.values_mut() {
        if rec.form_id == req.input.form_id
            && (rec.state == FormVersionState::Published || rec.state == FormVersionState::Draft)
        {
            rec.state = FormVersionState::Retired;
            rec.retired_at_secs = Some(ctx.now_secs);
            rec.updated_at_secs = ctx.now_secs;
        }
    }

    if insert_new_rules {
        onboarding.rules_versions.insert(
            OnboardingState::rules_version_key(&req.input.community_id, resolved_rules_version),
            RulesVersionRecord {
                community_id: req.input.community_id.clone(),
                tenant_id: tenant_id.clone(),
                rules_version: resolved_rules_version,
                form_id: req.input.form_id.clone(),
                form_version: new_version,
                rules_text: normalized_rules_text.clone(),
                rules_i18n: normalized_rules_i18n.clone(),
                rules_body_ru: new_rules_body_ru,
                rules_body_en: new_rules_body_en,
                published_at_secs: ctx.now_secs,
            },
        );
    }

    // Store new immutable PUBLISHED FormVersionRecord (`version >= 2`).
    onboarding.forms.insert(
        OnboardingState::form_version_key(&req.input.form_id, new_version),
        FormVersionRecord {
            form_id: req.input.form_id.clone(),
            community_id: req.input.community_id.clone(),
            tenant_id: tenant_id.clone(),
            version: new_version,
            state: FormVersionState::Published,
            rules_text: normalized_rules_text,
            rules_i18n: normalized_rules_i18n,
            choices: normalized_choices,
            rules_version: Some(resolved_rules_version),
            created_at_secs: ctx.now_secs,
            updated_at_secs: ctx.now_secs,
            published_at_secs: Some(ctx.now_secs),
            retired_at_secs: None,
        },
    );

    // Atomically advance the community's authoritative current published pointers.
    if let Some(comm) = onboarding.communities.get_mut(&req.input.community_id) {
        comm.current_form_id = Some(req.input.form_id.clone());
        comm.current_form_version = Some(new_version);
        comm.current_rules_version = Some(resolved_rules_version);
        comm.version = comm.version.saturating_add(1);
        comm.updated_at_secs = ctx.now_secs;
    }

    // Version isolation & policy replacement (C07):
    // - If `rules_version` incremented on a subsequent publish (rules body text materially
    //   changed), expire prior `IN_PROGRESS` submissions bound to older `rules_version`
    //   with `expiry_reason = "POLICY_REPLACED"`.
    // - If `rules_version` stayed unchanged, leave `IN_PROGRESS` submissions untouched
    //   on their frozen `(form_version, rules_version)`.
    // - NEVER touch `SUBMITTED` attempts.
    let mut expired_in_progress_count: u64 = 0;
    if rules_materially_changed {
        for sub in onboarding.submissions.values_mut() {
            if sub.tenant_id == tenant_id
                && sub.community_id == req.input.community_id
                && sub.state == SubmissionState::InProgress
                && sub.rules_version < resolved_rules_version
            {
                sub.state = SubmissionState::Expired;
                sub.expiry_reason = Some("POLICY_REPLACED".to_owned());
                sub.version = sub.version.saturating_add(1);
                expired_in_progress_count = expired_in_progress_count.saturating_add(1);
            }
        }
    }

    let result = json!({
        "form_id": req.input.form_id,
        "version": new_version,
    });
    store_idempotency(
        onboarding,
        "CR-04.form.publish.v1",
        ctx.subject_id,
        &req.idempotency_key,
        payload_sha,
        result.clone(),
        ctx.now_secs,
    );
    record_commit_receipt(
        onboarding,
        "CR-04.form.publish.v1",
        ctx,
        &tenant_id,
        &req.input.form_id,
        new_version,
    );
    push_audit_event(
        onboarding,
        ctx,
        "dev27.form.publish.v1",
        &tenant_id,
        &req.input.form_id,
        "PUBLISHED",
    );
    push_event(
        onboarding,
        "dev27.form.published.v1",
        &tenant_id,
        &req.input.community_id,
        &req.input.form_id,
        ctx,
        json!({
            "form_id": req.input.form_id,
            "form_version": new_version,
            "rules_version": resolved_rules_version,
            "rules_replaced": rules_materially_changed,
            "expired_in_progress_count": expired_in_progress_count,
        }),
    );

    Ok(OnboardingOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

/// Handles `CR-04.form.versions.list.v1` (strictly read-only, requires `form.configure`).
pub fn handle_form_versions_list(
    onboarding: &OnboardingState,
    ctx: &OnboardingContext<'_>,
    req_val: &Value,
) -> Result<OnboardingOutcome, OnboardingError> {
    ensure_not_bootstrap(ctx)?;

    let req: FormVersionsListRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| OnboardingError::invalid_request("INVALID_FORM_VERSIONS_LIST_REQUEST"))?;
    let _ = &req.security_references;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(OnboardingError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.input.form_id) {
        return Err(OnboardingError::invalid_request_field(
            "FORM_ID_INVALID",
            "input.form_id",
            "FORMAT",
        ));
    }
    if let Some(after) = req.input.after_version {
        if after < 1 {
            return Err(OnboardingError::invalid_request_field(
                "AFTER_VERSION_INVALID",
                "input.after_version",
                "RANGE",
            ));
        }
    }
    let limit = req.input.limit.unwrap_or(DEFAULT_VERSIONS_LIMIT);
    if limit < 1 || limit > MAX_VERSIONS_LIMIT {
        return Err(OnboardingError::invalid_request_field(
            "LIMIT_INVALID",
            "input.limit",
            "RANGE",
        ));
    }

    let (tenant_id, _scope_res_id) = req.scope.require_tenant_scope()?;

    let mut matching: Vec<&FormVersionRecord> = onboarding
        .forms
        .values()
        .filter(|f| f.form_id == req.input.form_id && f.tenant_id == tenant_id)
        .collect();

    if matching.is_empty() {
        if !has_tenant_capability(
            onboarding,
            ctx.subject_id,
            &tenant_id,
            OnboardingCapability::FormConfigure,
        ) {
            return Err(OnboardingError::forbidden("FORM_CONFIGURE_FORBIDDEN"));
        }
        return Err(OnboardingError::not_found("FORM_NOT_FOUND"));
    }

    let community_id = matching[0].community_id.as_str();
    if !has_capability(
        onboarding,
        ctx.subject_id,
        &tenant_id,
        community_id,
        OnboardingCapability::FormConfigure,
    ) {
        return Err(OnboardingError::forbidden("FORM_CONFIGURE_FORBIDDEN"));
    }

    matching.sort_by_key(|f| f.version);

    let lower_bound = req.input.after_version.unwrap_or(0);
    let filtered: Vec<&FormVersionRecord> = matching
        .into_iter()
        .filter(|f| f.version > lower_bound)
        .collect();

    let has_more = filtered.len() > limit;
    let page: &[&FormVersionRecord] = if has_more {
        &filtered[..limit]
    } else {
        &filtered[..]
    };

    let next_after_version = if has_more {
        page.last().map(|f| f.version)
    } else {
        None
    };

    let versions_json: Vec<Value> = page
        .iter()
        .map(|f| {
            json!({
                "version": f.version,
                "state": f.state.as_str(),
                "published_at": f.published_at_secs.map(format_utc_rfc3339),
            })
        })
        .collect();

    let result = json!({
        "form_id": req.input.form_id,
        "versions": versions_json,
        "next_after_version": next_after_version,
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
        authority::model::{
            CapabilityGrant, Membership, Project, ProjectStatus, Role, Status,
        },
        core_ops::onboarding::{
            model::{
                ChoiceKind, DEV27_SEED_TS_SECS, OnboardingSubmissionRecord, SourceAnswer,
                ensure_synthetic_dev27_fixtures, serialize_form_text,
            },
            seed_synchronized_step_up_proof_for_test,
        },
        mfa::{MfaState, step_up::ProofStatus as StepUpProofStatus},
    };
    use std::collections::BTreeSet;

    fn sample_choices(extra_known: Option<(&str, &str, &str)>) -> Vec<FormChoiceRecord> {
        let mut out = vec![
            FormChoiceRecord {
                choice_id: "ch-tg".to_owned(),
                label: "Telegram".to_owned(),
                kind: ChoiceKind::Known,
                label_i18n: Some(LocalizedText {
                    ru: "Telegram-канал".to_owned(),
                    en: Some("Telegram Channel".to_owned()),
                }),
            },
            FormChoiceRecord {
                choice_id: "ch-other".to_owned(),
                label: "Другое".to_owned(),
                kind: ChoiceKind::Other,
                label_i18n: Some(LocalizedText {
                    ru: "Другое".to_owned(),
                    en: Some("Other".to_owned()),
                }),
            },
            FormChoiceRecord {
                choice_id: "ch-unknown".to_owned(),
                label: "Неизвестно".to_owned(),
                kind: ChoiceKind::Unknown,
                label_i18n: Some(LocalizedText {
                    ru: "Неизвестно".to_owned(),
                    en: Some("Unknown".to_owned()),
                }),
            },
        ];
        if let Some((id, ru, en)) = extra_known {
            out.insert(
                1,
                FormChoiceRecord {
                    choice_id: id.to_owned(),
                    label: ru.to_owned(),
                    kind: ChoiceKind::Known,
                    label_i18n: Some(LocalizedText {
                        ru: ru.to_owned(),
                        en: Some(en.to_owned()),
                    }),
                },
            );
        }
        out
    }

    fn sample_rules_i18n(rules_ru: &str, rules_en: &str, heading_suffix: &str) -> LocalizedText {
        LocalizedText {
            ru: serialize_form_text(
                &format!("Заголовок {heading_suffix}"),
                "Вводное описание анкеты сообщества.",
                "Как вы узнали о нашем сообществе?",
                rules_ru,
            ),
            en: Some(serialize_form_text(
                &format!("Heading {heading_suffix}"),
                "Introductory description for community onboarding.",
                "How did you hear about our community?",
                rules_en,
            )),
        }
    }

    fn seed_authority_for_subject(
        authority: &mut AuthorityState,
        tenant_id: &str,
        subject_id: &str,
        role: Role,
        actions: &[Action],
    ) {
        authority
            .projects
            .entry(tenant_id.to_owned())
            .or_insert_with(|| Project {
                id: tenant_id.to_owned(),
                owner_subject_id: "subj-dev25-owner".to_owned(),
                ownership_epoch: 1,
                version: 1,
                status: ProjectStatus::Active,
            });
        let mem_id = format!("mem-{tenant_id}-{subject_id}");
        authority.memberships.insert(
            mem_id.clone(),
            Membership {
                id: mem_id,
                subject_id: subject_id.to_owned(),
                project_id: tenant_id.to_owned(),
                role,
                epoch: 1,
                version: 1,
                status: Status::Active,
            },
        );
        let mut act_set = BTreeSet::new();
        for &a in actions {
            act_set.insert(a);
        }
        let is_owner = subject_id == "subj-dev25-owner";
        let grant_id = format!("grant-{tenant_id}-{subject_id}");
        authority.grants.insert(
            grant_id.clone(),
            CapabilityGrant {
                id: grant_id,
                subject_id: subject_id.to_owned(),
                scope: Scope::Project {
                    project_id: tenant_id.to_owned(),
                },
                actions: act_set,
                delegable: is_owner,
                issuer_subject_id: "subj-dev25-owner".to_owned(),
                parent_grant_id: if is_owner {
                    None
                } else {
                    Some(format!("grant-{tenant_id}-subj-dev25-owner"))
                },
                issuer_epoch: 1,
                subject_epoch: 1,
                ownership_epoch: 1,
                version: 1,
                status: Status::Active,
                expires_at: None,
            },
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn seed_step_up(
        mgmt: &mut ManagementOpsState,
        step_up: &mut StepUpState,
        proof_id: &str,
        subject_id: &str,
        tenant_id: &str,
        command_id: &str,
        target_id: &str,
        now_secs: i64,
    ) {
        seed_synchronized_step_up_proof_for_test(
            mgmt,
            step_up,
            proof_id,
            subject_id,
            "sess-test",
            tenant_id,
            command_id,
            target_id,
            now_secs,
            now_secs + 300,
        );
    }

    fn seed_draft(
        onboarding: &mut OnboardingState,
        tenant_id: &str,
        community_id: &str,
        form_id: &str,
        version: u64,
        rules_i18n: &LocalizedText,
        choices: &[FormChoiceRecord],
        now_secs: i64,
    ) {
        onboarding.forms.insert(
            OnboardingState::form_version_key(form_id, version),
            FormVersionRecord {
                form_id: form_id.to_owned(),
                community_id: community_id.to_owned(),
                tenant_id: tenant_id.to_owned(),
                version,
                state: FormVersionState::Draft,
                rules_text: rules_i18n.ru.clone(),
                rules_i18n: rules_i18n.clone(),
                choices: choices.to_vec(),
                rules_version: None,
                created_at_secs: now_secs,
                updated_at_secs: now_secs,
                published_at_secs: None,
                retired_at_secs: None,
            },
        );
    }

    fn make_ctx(subject_id: &'static str, now_secs: i64) -> OnboardingContext<'static> {
        OnboardingContext {
            subject_id,
            provider_subject: "92501",
            audience_bot_id: "bot-alpha",
            session_id: "sess-test",
            session_purpose: "STANDARD",
            session_expires_at_secs: now_secs + 3600,
            locale: "ru",
            correlation_id: "corr-pub-test",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
            audit_events: Vec::new(),
        }
    }

    fn make_publish_req(
        tenant_id: &str,
        community_id: &str,
        form_id: &str,
        expected_version: u64,
        idempotency_key: &str,
        proof_id: Option<&str>,
        rules_i18n: &LocalizedText,
        choices: &[FormChoiceRecord],
    ) -> Value {
        let mut req = json!({
            "request_id": format!("req-{idempotency_key}"),
            "scope": { "kind": "TENANT", "tenant_id": tenant_id },
            "input": {
                "community_id": community_id,
                "form_id": form_id,
                "choices": choices,
                "rules_text": rules_i18n.ru,
                "rules_i18n": rules_i18n,
            },
            "idempotency_key": idempotency_key,
            "expected_version": expected_version,
        });
        if let Some(pid) = proof_id {
            req["security_references"] = json!({ "proof_id": pid });
        }
        req
    }

    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    #[test]
    fn personal_publication_device_v4_to_v5() {
        use crate::core_ops::ft_connection::tests::signed_publication;
        const OWNER: &str = "subj-dev25-owner";
        const SESSION: &str = "project-session";
        let now = DEV27_SEED_TS_SECS + 100;
        let mut mfa = MfaState::default();
        ensure_synthetic_dev27_fixtures(&mut mfa);
        seed_authority_for_subject(&mut mfa.authority, "proj-alpha", OWNER, Role::Owner, &[Action::FormPublish]);
        let rules = sample_rules_i18n("Правила.", "Rules.", "v4");
        let choices = sample_choices(None);
        let form = "form-device";
        seed_draft(&mut mfa.onboarding, "proj-alpha", "comm-gamma", form, 4, &rules, &choices, now);
        let mut req = make_publish_req("proj-alpha", "comm-gamma", form, 4, "device-4", None, &rules, &choices);
        let target = |r: &Value| personal_target(&mfa.onboarding, OWNER, "proj-alpha", "comm-gamma", r);
        assert_eq!(target(&req), Some((form.into(), 4)));
        let mut changed = req.clone();
        changed["input"]["rules_i18n"]["en"] = json!("Changed");
        assert!(target(&changed).is_none());
        changed = req.clone();
        changed["scope"]["tenant_id"] = json!("foreign");
        assert!(target(&changed).is_none());

        let bind = signed_publication(&mut mfa.ft_projects.connection, &mut req, now);
        let mut ctx = make_ctx(OWNER, now);
        for (session, time) in [("other-session", now), (SESSION, now + 120)] {
            assert!(publish_personal(&mut mfa, &mut ctx, &req, bind(&req, session, time)).is_err());
        }
        changed = req.clone();
        changed["idempotency_key"] = json!("another");
        assert!(publish_personal(&mut mfa, &mut ctx, &changed, bind(&changed, SESSION, now)).is_err());
        changed = req.clone();
        changed["expected_version"] = json!(3);
        assert!(publish_personal(&mut mfa, &mut ctx, &changed, bind(&changed, SESSION, now)).is_err());
        let grants = std::mem::take(&mut mfa.authority.grants);
        assert!(publish_personal(&mut mfa, &mut ctx, &req, bind(&req, SESSION, now)).is_err());
        mfa.authority.grants = grants;
        let outcome = publish_personal(&mut mfa, &mut ctx, &req, bind(&req, SESSION, now)).unwrap();
        assert!(outcome.mutated);
        assert_eq!(outcome.envelope["result"]["version"], 5);
        let published = mfa.onboarding.get_form_version(form, 5).unwrap();
        assert_eq!(published.state, FormVersionState::Published);
        assert_eq!(published.rules_i18n, rules);
        assert!(bind(&req, SESSION, now).consume(&mut mfa.ft_projects.connection, OWNER, "proj-alpha", &req).is_err());
        assert!(personal_target(&mfa.onboarding, OWNER, "proj-alpha", "comm-gamma", &req).is_some());
        let replay = publish_personal(&mut mfa, &mut ctx, &req, bind(&req, SESSION, now)).unwrap();
        assert!(!replay.mutated);
        assert_eq!(outcome.envelope["result"], replay.envelope["result"]);
    }

    #[test]
    fn publish_enforces_step_up_admin_denial_cas_and_updates_pointers_atomically() {
        let now = DEV27_SEED_TS_SECS + 100;
        let mut mfa = MfaState::default();
        ensure_synthetic_dev27_fixtures(&mut mfa);
        seed_authority_for_subject(
            &mut mfa.authority,
            "proj-alpha",
            "subj-dev25-owner",
            Role::Owner,
            &[Action::FormPublish],
        );
        // Admin has Action::FormPublish in AuthorityState, but lacks OnboardingCapability::FormPublish.
        seed_authority_for_subject(
            &mut mfa.authority,
            "proj-alpha",
            "subj-dev25-admin",
            Role::Admin,
            &[Action::FormPublish],
        );

        let rules_v1 = sample_rules_i18n("Правила v1.", "Rules v1.", "v1");
        let choices_v1 = sample_choices(None);
        seed_draft(
            &mut mfa.onboarding,
            "proj-alpha",
            "comm-gamma",
            "form-gamma-1",
            1,
            &rules_v1,
            &choices_v1,
            now,
        );

        // 1. Admin rejected 403 even with a valid Step-Up proof.
        seed_step_up(
            &mut mfa.management_ops,
            &mut mfa.step_up,
            "proof-admin",
            "subj-dev25-admin",
            "proj-alpha",
            "CR-04.form.publish.v1",
            "form-gamma-1",
            now,
        );
        let mut admin_ctx = make_ctx("subj-dev25-admin", now);
        let admin_req = make_publish_req(
            "proj-alpha",
            "comm-gamma",
            "form-gamma-1",
            1,
            "idem-admin",
            Some("proof-admin"),
            &rules_v1,
            &choices_v1,
        );
        let err_admin = handle_form_publish(
            &mut mfa.onboarding,
            &mfa.authority,
            &mut mfa.management_ops,
            &mut mfa.step_up,
            &mut admin_ctx,
            &admin_req,
        )
        .expect_err("admin lacks FormPublish");
        assert_eq!(err_admin.status, 403);
        assert_eq!(err_admin.code, "FORBIDDEN");

        // 2. Owner without Step-Up proof rejected 403.
        let mut owner_ctx = make_ctx("subj-dev25-owner", now);
        let no_proof_req = make_publish_req(
            "proj-alpha",
            "comm-gamma",
            "form-gamma-1",
            1,
            "idem-no-proof",
            None,
            &rules_v1,
            &choices_v1,
        );
        let err_no_proof = handle_form_publish(
            &mut mfa.onboarding,
            &mfa.authority,
            &mut mfa.management_ops,
            &mut mfa.step_up,
            &mut owner_ctx,
            &no_proof_req,
        )
        .expect_err("missing step-up must fail");
        assert_eq!(err_no_proof.status, 403);

        // 3. Stale CAS rejected 409 VERSION_CONFLICT without burning Step-Up proof.
        seed_step_up(
            &mut mfa.management_ops,
            &mut mfa.step_up,
            "proof-owner-1",
            "subj-dev25-owner",
            "proj-alpha",
            "CR-04.form.publish.v1",
            "form-gamma-1",
            now,
        );
        let stale_req = make_publish_req(
            "proj-alpha",
            "comm-gamma",
            "form-gamma-1",
            5,
            "idem-stale",
            Some("proof-owner-1"),
            &rules_v1,
            &choices_v1,
        );
        let err_cas = handle_form_publish(
            &mut mfa.onboarding,
            &mfa.authority,
            &mut mfa.management_ops,
            &mut mfa.step_up,
            &mut owner_ctx,
            &stale_req,
        )
        .expect_err("stale expected_version must conflict");
        assert_eq!(err_cas.status, 409);
        assert_eq!(err_cas.code, "VERSION_CONFLICT");
        assert_eq!(mfa.management_ops.proofs["proof-owner-1"].state, "ACTIVE");
        assert_eq!(
            mfa.step_up.proofs["proof-owner-1"].state,
            StepUpProofStatus::Active
        );

        // 4. Valid publish creates immutable v2 PUBLISHED, retires v1 DRAFT, updates community pointers.
        let ok_req = make_publish_req(
            "proj-alpha",
            "comm-gamma",
            "form-gamma-1",
            1,
            "idem-pub-1",
            Some("proof-owner-1"),
            &rules_v1,
            &choices_v1,
        );
        let out = handle_form_publish(
            &mut mfa.onboarding,
            &mfa.authority,
            &mut mfa.management_ops,
            &mut mfa.step_up,
            &mut owner_ctx,
            &ok_req,
        )
        .expect("valid publish succeeds");
        assert!(out.mutated);
        assert_eq!(out.envelope["result"]["form_id"], "form-gamma-1");
        assert_eq!(out.envelope["result"]["version"], 2);
        assert_eq!(mfa.management_ops.proofs["proof-owner-1"].state, "CONSUMED");
        assert_eq!(
            mfa.step_up.proofs["proof-owner-1"].state,
            StepUpProofStatus::Bound
        );
        assert!(mfa.step_up.proofs["proof-owner-1"].bound_at.is_some());
        assert_eq!(
            mfa.step_up.proofs["proof-owner-1"]
                .mutation_receipt_id
                .as_deref(),
            Some("corr-pub-test")
        );

        let comm = &mfa.onboarding.communities["comm-gamma"];
        assert_eq!(comm.current_form_id.as_deref(), Some("form-gamma-1"));
        assert_eq!(comm.current_form_version, Some(2));
        assert_eq!(comm.current_rules_version, Some(1));
        assert!(mfa.onboarding.active_draft_for_community("comm-gamma").is_none());
        assert_eq!(
            mfa.onboarding
                .get_form_version("form-gamma-1", 1)
                .expect("v1 preserved")
                .state,
            FormVersionState::Retired
        );
        assert_eq!(
            mfa.onboarding
                .get_form_version("form-gamma-1", 2)
                .expect("v2 published")
                .state,
            FormVersionState::Published
        );

        // 5. Idempotent replay returns identical stored receipt without mutating.
        let replay = handle_form_publish(
            &mut mfa.onboarding,
            &mfa.authority,
            &mut mfa.management_ops,
            &mut mfa.step_up,
            &mut owner_ctx,
            &ok_req,
        )
        .expect("identical replay succeeds");
        assert!(!replay.mutated);
        assert_eq!(replay.envelope["result"]["version"], 2);

        // 6. Reusing consumed Step-Up proof on a new draft fails with 409 INVALID_STATE.
        seed_draft(
            &mut mfa.onboarding,
            "proj-alpha",
            "comm-gamma",
            "form-gamma-1",
            3,
            &rules_v1,
            &choices_v1,
            now + 5,
        );
        let replay_proof_req = make_publish_req(
            "proj-alpha",
            "comm-gamma",
            "form-gamma-1",
            3,
            "idem-pub-reuse-proof",
            Some("proof-owner-1"),
            &rules_v1,
            &choices_v1,
        );
        let err_replay_proof = handle_form_publish(
            &mut mfa.onboarding,
            &mfa.authority,
            &mut mfa.management_ops,
            &mut mfa.step_up,
            &mut owner_ctx,
            &replay_proof_req,
        )
        .expect_err("replayed proof must be rejected");
        assert_eq!(err_replay_proof.status, 409);
        assert_eq!(err_replay_proof.code, "INVALID_STATE");
    }

    #[test]
    fn choice_only_publish_preserves_in_progress_while_rules_change_expires_policy_replaced() {
        let now = DEV27_SEED_TS_SECS + 200;
        let mut mfa = MfaState::default();
        ensure_synthetic_dev27_fixtures(&mut mfa);
        seed_authority_for_subject(
            &mut mfa.authority,
            "proj-alpha",
            "subj-dev25-owner",
            Role::Owner,
            &[Action::FormPublish],
        );

        let rules_same = sample_rules_i18n("Базовые правила.", "Base rules.", "v1");
        let choices_v1 = sample_choices(None);
        seed_draft(
            &mut mfa.onboarding,
            "proj-alpha",
            "comm-gamma",
            "form-gamma-iso",
            1,
            &rules_same,
            &choices_v1,
            now,
        );
        seed_step_up(
            &mut mfa.management_ops,
            &mut mfa.step_up,
            "proof-p1",
            "subj-dev25-owner",
            "proj-alpha",
            "CR-04.form.publish.v1",
            "form-gamma-iso",
            now,
        );
        let mut ctx = make_ctx("subj-dev25-owner", now);
        handle_form_publish(
            &mut mfa.onboarding,
            &mfa.authority,
            &mut mfa.management_ops,
            &mut mfa.step_up,
            &mut ctx,
            &make_publish_req(
                "proj-alpha",
                "comm-gamma",
                "form-gamma-iso",
                1,
                "idem-p1",
                Some("proof-p1"),
                &rules_same,
                &choices_v1,
            ),
        )
        .expect("publish v2");
        assert_eq!(mfa.step_up.proofs["proof-p1"].state, StepUpProofStatus::Bound);

        // Seed one IN_PROGRESS and one SUBMITTED attempt bound to (form v2, rules v1).
        mfa.onboarding.submissions.insert(
            "sub-inprog".to_owned(),
            OnboardingSubmissionRecord {
                submission_id: "sub-inprog".to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-gamma".to_owned(),
                subject_id: "subj-dev25-applicant".to_owned(),
                form_id: "form-gamma-iso".to_owned(),
                form_version: 2,
                rules_version: 1,
                entry_generation: 1,
                state: SubmissionState::InProgress,
                version: 1,
                answer: None,
                accepted_rules: false,
                rules_accepted_at_secs: None,
                initial_space_policy_id: "isp-gamma".to_owned(),
                initial_space_policy_revision: 1,
                expiry_reason: None,
                created_at_secs: now,
                last_activity_at_secs: now,
                expires_at_secs: now + 86_400,
                submitted_at_secs: None,
            },
        );
        mfa.onboarding.submissions.insert(
            "sub-done".to_owned(),
            OnboardingSubmissionRecord {
                submission_id: "sub-done".to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-gamma".to_owned(),
                subject_id: "sub-applicant-2".to_owned(),
                form_id: "form-gamma-iso".to_owned(),
                form_version: 2,
                rules_version: 1,
                entry_generation: 1,
                state: SubmissionState::Submitted,
                version: 2,
                answer: Some(SourceAnswer {
                    choice_id: "ch-tg".to_owned(),
                    other_text: None,
                }),
                accepted_rules: true,
                rules_accepted_at_secs: Some(now),
                initial_space_policy_id: "isp-gamma".to_owned(),
                initial_space_policy_revision: 1,
                expiry_reason: None,
                created_at_secs: now,
                last_activity_at_secs: now,
                expires_at_secs: now + 86_400,
                submitted_at_secs: Some(now),
            },
        );

        let submitted_before = mfa.onboarding.submissions["sub-done"].clone();
        // Publish v4 with NEW choice & heading, SAME rules body -> rules_version stays 1,
        // IN_PROGRESS submission stays IN_PROGRESS on frozen (v2, r1).
        let rules_same_body = sample_rules_i18n("Базовые правила.", "Base rules.", "v3");
        let choices_v3 = sample_choices(Some(("ch-friend", "От друга", "From a friend")));
        seed_draft(
            &mut mfa.onboarding,
            "proj-alpha",
            "comm-gamma",
            "form-gamma-iso",
            3,
            &rules_same_body,
            &choices_v3,
            now + 10,
        );
        seed_step_up(
            &mut mfa.management_ops,
            &mut mfa.step_up,
            "proof-p2",
            "subj-dev25-owner",
            "proj-alpha",
            "CR-04.form.publish.v1",
            "form-gamma-iso",
            now + 10,
        );
        let mut ctx2 = make_ctx("subj-dev25-owner", now + 10);
        let out2 = handle_form_publish(
            &mut mfa.onboarding,
            &mfa.authority,
            &mut mfa.management_ops,
            &mut mfa.step_up,
            &mut ctx2,
            &make_publish_req(
                "proj-alpha",
                "comm-gamma",
                "form-gamma-iso",
                3,
                "idem-p2",
                Some("proof-p2"),
                &rules_same_body,
                &choices_v3,
            ),
        )
        .expect("choice-only publish v4 succeeds");
        assert_eq!(mfa.step_up.proofs["proof-p2"].state, StepUpProofStatus::Bound);
        assert_eq!(out2.envelope["result"]["version"], 4);
        assert_eq!(mfa.onboarding.communities["comm-gamma"].current_rules_version, Some(1));
        assert_eq!(
            mfa.onboarding.submissions["sub-inprog"].state,
            SubmissionState::InProgress
        );
        assert_eq!(mfa.onboarding.submissions["sub-inprog"].form_version, 2);
        assert_eq!(mfa.onboarding.submissions["sub-inprog"].expiry_reason, None);
        // Historical v2 choices remain untouched!
        assert_eq!(
            mfa.onboarding
                .get_form_version("form-gamma-iso", 2)
                .expect("v2 intact")
                .choices
                .len(),
            3
        );

        // Publish v6 with MATERIALLY CHANGED rules body -> rules_version increments to 2,
        // IN_PROGRESS submission expires with POLICY_REPLACED, SUBMITTED stays SUBMITTED.
        let rules_changed = sample_rules_i18n(
            "Новые обязательные правила v2.",
            "New mandatory rules v2.",
            "v5",
        );
        seed_draft(
            &mut mfa.onboarding,
            "proj-alpha",
            "comm-gamma",
            "form-gamma-iso",
            5,
            &rules_changed,
            &choices_v3,
            now + 20,
        );
        seed_step_up(
            &mut mfa.management_ops,
            &mut mfa.step_up,
            "proof-p3",
            "subj-dev25-owner",
            "proj-alpha",
            "CR-04.form.publish.v1",
            "form-gamma-iso",
            now + 20,
        );
        let mut ctx3 = make_ctx("subj-dev25-owner", now + 20);
        let out3 = handle_form_publish(
            &mut mfa.onboarding,
            &mfa.authority,
            &mut mfa.management_ops,
            &mut mfa.step_up,
            &mut ctx3,
            &make_publish_req(
                "proj-alpha",
                "comm-gamma",
                "form-gamma-iso",
                5,
                "idem-p3",
                Some("proof-p3"),
                &rules_changed,
                &choices_v3,
            ),
        )
        .expect("rules-changed publish v6 succeeds");
        assert_eq!(mfa.step_up.proofs["proof-p3"].state, StepUpProofStatus::Bound);
        assert_eq!(out3.envelope["result"]["version"], 6);
        assert_eq!(mfa.onboarding.communities["comm-gamma"].current_rules_version, Some(2));
        assert_eq!(
            mfa.onboarding.submissions["sub-inprog"].state,
            SubmissionState::Expired
        );
        assert_eq!(
            mfa.onboarding.submissions["sub-inprog"].expiry_reason.as_deref(),
            Some("POLICY_REPLACED")
        );
        assert_eq!(
            mfa.onboarding.submissions["sub-done"].state,
            SubmissionState::Submitted
        );
        assert_eq!(mfa.onboarding.submissions["sub-done"].expiry_reason, None);
        assert_eq!(mfa.onboarding.submissions["sub-done"], submitted_before);

        // Check CR-04.form.versions.list.v1 pagination (admin has FormConfigure).
        let admin_ctx = make_ctx("subj-dev25-admin", now + 30);
        let page1 = handle_form_versions_list(
            &mfa.onboarding,
            &admin_ctx,
            &json!({
                "request_id": "req-list-1",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "form_id": "form-gamma-iso", "limit": 2 },
            }),
        )
        .expect("list page 1");
        assert!(!page1.mutated);
        let arr1 = page1.envelope["result"]["versions"].as_array().expect("versions");
        assert_eq!(arr1.len(), 2);
        assert_eq!(arr1[0]["version"], 1);
        assert_eq!(arr1[0]["state"], "RETIRED");
        assert!(arr1[0]["published_at"].is_null());
        assert_eq!(arr1[1]["version"], 2);
        assert_eq!(arr1[1]["state"], "RETIRED");
        assert!(arr1[1]["published_at"].is_string());
        let cursor1 = page1.envelope["result"]["next_after_version"]
            .as_u64()
            .expect("next_after_version");
        assert_eq!(cursor1, 2);

        let page2 = handle_form_versions_list(
            &mfa.onboarding,
            &admin_ctx,
            &json!({
                "request_id": "req-list-2",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "form_id": "form-gamma-iso", "after_version": cursor1, "limit": 10 },
            }),
        )
        .expect("list page 2");
        let arr2 = page2.envelope["result"]["versions"].as_array().expect("versions 2");
        assert_eq!(arr2.len(), 4); // v3, v4, v5, v6
        assert_eq!(arr2[3]["version"], 6);
        assert_eq!(arr2[3]["state"], "PUBLISHED");
        assert!(page2.envelope["result"]["next_after_version"].is_null());
    }

    #[test]
    fn choice_id_kind_immutability_is_enforced_across_published_versions() {
        let now = DEV27_SEED_TS_SECS + 300;
        let mut mfa = MfaState::default();
        ensure_synthetic_dev27_fixtures(&mut mfa);
        seed_authority_for_subject(
            &mut mfa.authority,
            "proj-alpha",
            "subj-dev25-owner",
            Role::Owner,
            &[Action::FormPublish],
        );

        // Attempt to publish a draft on form-alpha-v1 that repurposes ch-telegram-channel (KNOWN -> OTHER).
        let rules = sample_rules_i18n("Правила.", "Rules.", "bad");
        let bad_choices = vec![
            FormChoiceRecord {
                choice_id: "ch-telegram-channel".to_owned(),
                label: "Теперь другое".to_owned(),
                kind: ChoiceKind::Other,
                label_i18n: Some(LocalizedText {
                    ru: "Теперь другое".to_owned(),
                    en: Some("Now other".to_owned()),
                }),
            },
            FormChoiceRecord {
                choice_id: "ch-unknown".to_owned(),
                label: "Неизвестно".to_owned(),
                kind: ChoiceKind::Unknown,
                label_i18n: Some(LocalizedText {
                    ru: "Неизвестно".to_owned(),
                    en: Some("Unknown".to_owned()),
                }),
            },
        ];
        seed_draft(
            &mut mfa.onboarding,
            "proj-alpha",
            "comm-alpha",
            "form-alpha-v1",
            2,
            &rules,
            &bad_choices,
            now,
        );
        seed_step_up(
            &mut mfa.management_ops,
            &mut mfa.step_up,
            "proof-bad-choice",
            "subj-dev25-owner",
            "proj-alpha",
            "CR-04.form.publish.v1",
            "form-alpha-v1",
            now,
        );
        let mut ctx = make_ctx("subj-dev25-owner", now);
        let err = handle_form_publish(
            &mut mfa.onboarding,
            &mfa.authority,
            &mut mfa.management_ops,
            &mut mfa.step_up,
            &mut ctx,
            &make_publish_req(
                "proj-alpha",
                "comm-alpha",
                "form-alpha-v1",
                2,
                "idem-bad-choice",
                Some("proof-bad-choice"),
                &rules,
                &bad_choices,
            ),
        )
        .expect_err("repurposing historical choice_id kind must fail");
        assert_eq!(err.status, 409);
        assert_eq!(err.detail_code, "CHOICE_ID_KIND_IMMUTABLE");
        assert_eq!(
            mfa.step_up.proofs["proof-bad-choice"].state,
            StepUpProofStatus::Active
        );
    }
}
