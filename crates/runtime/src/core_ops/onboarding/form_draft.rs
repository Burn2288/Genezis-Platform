//! DEV-27 Wave 2 (S3): Form Draft Save & Read-Only Preview
//! (`CR-04.form.draft.save.v1`, `CR-04.form.preview.v1`).
//!
//! Security & domain invariants:
//! - Strictly rejects `BOOTSTRAP_RESTRICTED` sessions (`403 FORBIDDEN`).
//! - Role-free explicit capability checks: `FormDraft` for `CR-04.form.draft.save.v1`,
//!   `FormPreview` for `CR-04.form.preview.v1`.
//! - Foreign tenant/community isolation: non-matching tenant or unknown community/form
//!   returns `404 NOT_FOUND` without leaking existence.
//! - Draft save NEVER mutates `CommunityConfigRecord::current_form_id`,
//!   `current_form_version`, `current_rules_version`, or any `PUBLISHED` version.
//! - Preview is strictly read-only (`&OnboardingState`, `OnboardingOutcome::read_only`).
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains, zero ambient clock calls).

use super::{
    OnboardingContext, OnboardingOutcome, SecurityReferencesInput, WireScopeSelector,
    check_idempotency, ensure_not_bootstrap, fresh_id, push_audit_event, push_event,
    record_commit_receipt, sha256_payload_hex, store_idempotency, wrap_ok,
};
use super::model::{
    FormChoiceRecord, FormVersionRecord, FormVersionState, LocalizedText, MAX_FORM_TEXT_LEN,
    OnboardingCapability, OnboardingError, OnboardingState, contains_html_or_forbidden_control,
    has_capability, is_valid_opaque_id, normalize_nfc_trim, parse_and_validate_form_text,
    resolve_choice_label, resolve_localized_text, scalar_len, validate_choices,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

const CMD_FORM_DRAFT_SAVE: &str = "CR-04.form.draft.save.v1";
const AUDIT_FORM_DRAFT_SAVE: &str = "dev27.form.draft.save.v1";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FormDraftSaveInput {
    community_id: String,
    write_mode: String,
    choices: Vec<FormChoiceRecord>,
    rules_text: String,
    #[serde(default)]
    rules_i18n: Option<LocalizedText>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FormDraftSaveRequest {
    request_id: String,
    scope: WireScopeSelector,
    input: FormDraftSaveInput,
    idempotency_key: String,
    expected_version: u64,
    #[serde(default)]
    security_references: Option<SecurityReferencesInput>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FormPreviewInput {
    form_id: String,
    form_version: u64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FormPreviewRequest {
    request_id: String,
    scope: WireScopeSelector,
    input: FormPreviewInput,
    #[serde(default)]
    security_references: Option<SecurityReferencesInput>,
}

fn serialize_localized_text_json(i18n: &LocalizedText) -> Value {
    match i18n.en.as_deref() {
        Some(en_val) if !en_val.is_empty() => json!({
            "ru": i18n.ru,
            "en": en_val,
        }),
        _ => json!({
            "ru": i18n.ru,
        }),
    }
}

fn serialize_choice_preview_json(choice: &FormChoiceRecord, resolved_locale: &str) -> Value {
    let label = resolve_choice_label(choice, resolved_locale);
    match choice.label_i18n.as_ref() {
        Some(i18n) => json!({
            "choice_id": choice.choice_id,
            "label": label,
            "kind": choice.kind.as_str(),
            "label_i18n": serialize_localized_text_json(i18n),
        }),
        None => json!({
            "choice_id": choice.choice_id,
            "label": label,
            "kind": choice.kind.as_str(),
        }),
    }
}

fn verify_historical_choice_immutability(
    onboarding: &OnboardingState,
    form_id: &str,
    new_choices: &[FormChoiceRecord],
) -> Result<(), OnboardingError> {
    let mut published_choice_kinds: BTreeMap<&str, super::model::ChoiceKind> = BTreeMap::new();
    for rec in onboarding.forms.values() {
        if rec.form_id != form_id {
            continue;
        }
        let was_published =
            rec.state == FormVersionState::Published || rec.published_at_secs.is_some();
        if !was_published {
            continue;
        }
        for prev in &rec.choices {
            published_choice_kinds.insert(prev.choice_id.as_str(), prev.kind);
        }
    }

    for choice in new_choices {
        if let Some(&prev_kind) = published_choice_kinds.get(choice.choice_id.as_str()) {
            if choice.kind != prev_kind {
                return Err(OnboardingError::invalid_state(
                    "HISTORICAL_CHOICE_KIND_IMMUTABLE",
                ));
            }
        }
    }
    Ok(())
}

/// Handles `CR-04.form.draft.save.v1` (`CREATE` / `UPDATE` draft versions with strict validation).
pub fn handle_form_draft_save(
    onboarding: &mut OnboardingState,
    ctx: &mut OnboardingContext<'_>,
    req_val: &Value,
) -> Result<OnboardingOutcome, OnboardingError> {
    ensure_not_bootstrap(ctx)?;

    let req: FormDraftSaveRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| OnboardingError::invalid_request("INVALID_FORM_DRAFT_SAVE_REQUEST"))?;
    let _ = &req.security_references;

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
    if let Some(ref scope_comm_id) = req.scope.community_id {
        if scope_comm_id != &req.input.community_id {
            return Err(OnboardingError::invalid_request_field(
                "COMMUNITY_SCOPE_MISMATCH",
                "scope.community_id",
                "FORMAT",
            ));
        }
    }

    let write_mode = match req.input.write_mode.as_str() {
        "CREATE" => "CREATE",
        "UPDATE" => "UPDATE",
        _ => {
            return Err(OnboardingError::invalid_request_field(
                "INVALID_WRITE_MODE",
                "input.write_mode",
                "FORMAT",
            ));
        }
    };

    // Foreign tenant/community isolation: never reveal unknown/foreign communities.
    let Some(community_snapshot) = onboarding.communities.get(&req.input.community_id).cloned()
    else {
        return Err(OnboardingError::not_found("COMMUNITY_NOT_FOUND"));
    };
    if community_snapshot.tenant_id != tenant_id {
        return Err(OnboardingError::not_found("COMMUNITY_NOT_FOUND"));
    }

    // Role-free explicit capability enforcement.
    if !has_capability(
        onboarding,
        ctx.subject_id,
        &tenant_id,
        &req.input.community_id,
        OnboardingCapability::FormDraft,
    ) {
        return Err(OnboardingError::forbidden("FORM_DRAFT_FORBIDDEN"));
    }

    // Check idempotency BEFORE mutating or failing on post-commit CAS state.
    let idem_payload = json!({
        "tenant_id": tenant_id,
        "community_id": req.input.community_id,
        "write_mode": write_mode,
        "expected_version": req.expected_version,
        "rules_text": req.input.rules_text,
        "rules_i18n": req.input.rules_i18n,
        "choices": req.input.choices,
    });
    let payload_sha = sha256_payload_hex(CMD_FORM_DRAFT_SAVE, &idem_payload);
    if let Some(prev) = check_idempotency(
        onboarding,
        CMD_FORM_DRAFT_SAVE,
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

    // Validate top-level rules_text hygiene & bounds.
    if contains_html_or_forbidden_control(&req.input.rules_text) {
        return Err(OnboardingError::invalid_request_field(
            "RULES_TEXT_FORBIDDEN_CHARS",
            "input.rules_text",
            "FORMAT",
        ));
    }
    let normalized_top_rules = normalize_nfc_trim(&req.input.rules_text);
    if normalized_top_rules.is_empty() {
        return Err(OnboardingError::invalid_request_field(
            "RULES_TEXT_EMPTY",
            "input.rules_text",
            "REQUIRED",
        ));
    }
    if scalar_len(&normalized_top_rules) > MAX_FORM_TEXT_LEN {
        return Err(OnboardingError::invalid_request_field(
            "RULES_TEXT_TOO_LONG",
            "input.rules_text",
            "RANGE",
        ));
    }

    // Require BOTH non-empty RU & EN text in rules_i18n.
    let Some(ref rules_i18n_input) = req.input.rules_i18n else {
        return Err(OnboardingError::invalid_request_field(
            "RULES_I18N_REQUIRED",
            "input.rules_i18n",
            "REQUIRED",
        ));
    };
    let Some(en_rules_raw) = rules_i18n_input.en.as_deref() else {
        return Err(OnboardingError::invalid_request_field(
            "RULES_I18N_EN_REQUIRED",
            "input.rules_i18n.en",
            "REQUIRED",
        ));
    };
    if contains_html_or_forbidden_control(en_rules_raw) {
        return Err(OnboardingError::invalid_request_field(
            "FORM_TEXT_FORBIDDEN_CHARS",
            "input.rules_i18n.en",
            "FORMAT",
        ));
    }
    if normalize_nfc_trim(en_rules_raw).is_empty() {
        return Err(OnboardingError::invalid_request_field(
            "RULES_I18N_EN_REQUIRED",
            "input.rules_i18n.en",
            "REQUIRED",
        ));
    }

    let (parsed_ru, parsed_en_opt) =
        parse_and_validate_form_text(&rules_i18n_input.ru, Some(en_rules_raw))?;
    let Some(parsed_en) = parsed_en_opt else {
        return Err(OnboardingError::invalid_request_field(
            "RULES_I18N_EN_REQUIRED",
            "input.rules_i18n.en",
            "REQUIRED",
        ));
    };

    // Validate choices (2..=12, exact 1 UNKNOWN, exact 1 OTHER, unique normalized labels, unique IDs)
    // AND require non-empty EN label on every choice.
    let normalized_choices = validate_choices(&req.input.choices)?;
    for (idx, choice) in normalized_choices.iter().enumerate() {
        let has_en = match choice.label_i18n.as_ref() {
            Some(i18n) => match i18n.en.as_deref() {
                Some(en_label) => !en_label.is_empty(),
                None => false,
            },
            None => false,
        };
        if !has_en {
            return Err(OnboardingError::invalid_request_field(
                "CHOICE_LABEL_EN_REQUIRED",
                format!("input.choices[{idx}].label_i18n.en"),
                "REQUIRED",
            ));
        }
    }

    let canonical_ru = parsed_ru.to_wire_text();
    let canonical_en = parsed_en.to_wire_text();
    let canonical_i18n = LocalizedText {
        ru: canonical_ru.clone(),
        en: Some(canonical_en),
    };

    // Inspect existing form records for this community.
    let existing_versions: Vec<(String, u64, FormVersionState)> = onboarding
        .forms
        .values()
        .filter(|f| f.community_id == req.input.community_id && f.tenant_id == tenant_id)
        .map(|f| (f.form_id.clone(), f.version, f.state))
        .collect();

    let (form_id, new_version, superseded_draft_version): (String, u64, Option<u64>) =
        if write_mode == "CREATE" {
            if req.expected_version != 1 {
                return Err(OnboardingError::version_conflict(
                    "CREATE_EXPECTED_VERSION_MUST_BE_ONE",
                ));
            }
            if !existing_versions.is_empty() || community_snapshot.current_form_id.is_some() {
                return Err(OnboardingError::invalid_state(
                    "FORM_ALREADY_EXISTS_USE_UPDATE",
                ));
            }
            let new_form_id = fresh_id(onboarding, "form");
            (new_form_id, 1, None)
        } else {
            if existing_versions.is_empty() {
                return Err(OnboardingError::invalid_state(
                    "FORM_NOT_FOUND_USE_CREATE",
                ));
            }

            let target_form_id =
                if let Some(active_draft) = onboarding.active_draft_for_community(&req.input.community_id) {
                    active_draft.form_id.clone()
                } else if let Some(ref cur_fid) = community_snapshot.current_form_id {
                    cur_fid.clone()
                } else {
                    existing_versions
                        .iter()
                        .max_by_key(|(_, ver, _)| *ver)
                        .map(|(fid, _, _)| fid.clone())
                        .ok_or_else(|| OnboardingError::invalid_state("FORM_NOT_FOUND_USE_CREATE"))?
                };

            let latest_for_form = onboarding
                .forms
                .values()
                .filter(|f| f.form_id == target_form_id && f.tenant_id == tenant_id)
                .max_by_key(|f| f.version)
                .map(|f| (f.version, f.state));

            let Some((latest_ver, latest_state)) = latest_for_form else {
                return Err(OnboardingError::invalid_state("FORM_NOT_FOUND_USE_CREATE"));
            };

            if req.expected_version != latest_ver {
                if let Some(targeted) =
                    onboarding.get_form_version(&target_form_id, req.expected_version)
                {
                    if targeted.state == FormVersionState::Published {
                        return Err(OnboardingError::invalid_state(
                            "CANNOT_EDIT_PUBLISHED_VERSION",
                        ));
                    }
                }
                return Err(OnboardingError::version_conflict("FORM_VERSION_CONFLICT"));
            }

            // Preserve historical ChoiceId immutability against ever-published versions.
            verify_historical_choice_immutability(
                onboarding,
                &target_form_id,
                &normalized_choices,
            )?;

            match latest_state {
                FormVersionState::Draft => {
                    let next_ver = latest_ver.saturating_add(1);
                    (target_form_id, next_ver, Some(latest_ver))
                }
                FormVersionState::Published => {
                    // Starting a fresh working DRAFT revision after a PUBLISHED version:
                    // leaves the PUBLISHED version 100% immutable!
                    let next_ver = latest_ver.saturating_add(1);
                    (target_form_id, next_ver, None)
                }
                FormVersionState::Retired => {
                    return Err(OnboardingError::invalid_state(
                        "CANNOT_EDIT_RETIRED_VERSION",
                    ));
                }
            }
        };

    // Mark superseded DRAFT (if any) as RETIRED without altering its historical payload.
    if let Some(prev_draft_ver) = superseded_draft_version {
        if let Some(prev_draft) = onboarding.get_form_version_mut(&form_id, prev_draft_ver) {
            if prev_draft.state == FormVersionState::Draft {
                prev_draft.state = FormVersionState::Retired;
                prev_draft.retired_at_secs = Some(ctx.now_secs);
                prev_draft.updated_at_secs = ctx.now_secs;
            }
        }
    }

    let record = FormVersionRecord {
        form_id: form_id.clone(),
        community_id: req.input.community_id.clone(),
        tenant_id: tenant_id.clone(),
        version: new_version,
        state: FormVersionState::Draft,
        rules_text: canonical_ru,
        rules_i18n: canonical_i18n,
        choices: normalized_choices,
        rules_version: None,
        created_at_secs: ctx.now_secs,
        updated_at_secs: ctx.now_secs,
        published_at_secs: None,
        retired_at_secs: None,
    };

    onboarding.forms.insert(
        OnboardingState::form_version_key(&form_id, new_version),
        record,
    );

    let result = json!({
        "form_id": form_id,
        "version": new_version,
        "state": "DRAFT",
        "write_mode": write_mode,
    });

    store_idempotency(
        onboarding,
        CMD_FORM_DRAFT_SAVE,
        ctx.subject_id,
        &req.idempotency_key,
        payload_sha,
        result.clone(),
        ctx.now_secs,
    );
    record_commit_receipt(
        onboarding,
        CMD_FORM_DRAFT_SAVE,
        ctx,
        &tenant_id,
        &form_id,
        new_version,
    );
    push_audit_event(
        onboarding,
        ctx,
        AUDIT_FORM_DRAFT_SAVE,
        &tenant_id,
        &form_id,
        "SUCCEEDED",
    );
    push_event(
        onboarding,
        "form.draft.saved",
        &tenant_id,
        &req.input.community_id,
        &form_id,
        ctx,
        json!({
            "form_id": form_id,
            "version": new_version,
            "state": "DRAFT",
            "write_mode": write_mode,
        }),
    );

    Ok(OnboardingOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

/// Handles `CR-04.form.preview.v1` (strictly read-only preview with zero side effects).
pub fn handle_form_preview(
    onboarding: &OnboardingState,
    ctx: &OnboardingContext<'_>,
    req_val: &Value,
) -> Result<OnboardingOutcome, OnboardingError> {
    ensure_not_bootstrap(ctx)?;

    let req: FormPreviewRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| OnboardingError::invalid_request("INVALID_FORM_PREVIEW_REQUEST"))?;
    let _ = &req.security_references;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(OnboardingError::invalid_request_field(
            "INVALID_REQUEST_ID",
            "request_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.input.form_id) {
        return Err(OnboardingError::invalid_request_field(
            "INVALID_FORM_ID",
            "input.form_id",
            "FORMAT",
        ));
    }
    if req.input.form_version < 1 {
        return Err(OnboardingError::invalid_request_field(
            "INVALID_FORM_VERSION",
            "input.form_version",
            "RANGE",
        ));
    }

    let (tenant_id, _resource_id) = req.scope.require_tenant_scope()?;

    let Some(form) = onboarding.get_form_version(&req.input.form_id, req.input.form_version) else {
        return Err(OnboardingError::not_found("FORM_VERSION_NOT_FOUND"));
    };
    if form.tenant_id != tenant_id {
        return Err(OnboardingError::not_found("FORM_VERSION_NOT_FOUND"));
    }
    if let Some(ref scope_comm_id) = req.scope.community_id {
        if scope_comm_id != &form.community_id {
            return Err(OnboardingError::not_found("FORM_VERSION_NOT_FOUND"));
        }
    }

    // Role-free explicit capability check.
    if !has_capability(
        onboarding,
        ctx.subject_id,
        &tenant_id,
        &form.community_id,
        OnboardingCapability::FormPreview,
    ) {
        return Err(OnboardingError::forbidden("FORM_PREVIEW_FORBIDDEN"));
    }

    let (resolved_rules_text, resolved_locale, locale_fallback) =
        resolve_localized_text(&form.rules_i18n, ctx.locale);

    let choices_json: Vec<Value> = form
        .choices
        .iter()
        .map(|choice| serialize_choice_preview_json(choice, resolved_locale))
        .collect();

    let result = json!({
        "form_id": form.form_id,
        "version": form.version,
        "rules_text": resolved_rules_text,
        "choices": choices_json,
        "locale": resolved_locale,
        "locale_fallback": locale_fallback,
        "rules_i18n": serialize_localized_text_json(&form.rules_i18n),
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
        ChoiceKind, DEV27_SEED_TS_SECS, ensure_synthetic_dev27_fixtures, serialize_form_text,
    };
    use crate::mfa::MfaState;

    fn make_ctx<'a>(subject_id: &'a str, locale: &'a str, now_secs: i64) -> OnboardingContext<'a> {
        OnboardingContext {
            subject_id,
            provider_subject: "92501",
            audience_bot_id: "bot-dev25-alpha",
            session_id: "sess-s3-test",
            session_purpose: "STANDARD",
            session_expires_at_secs: now_secs + 3600,
            locale,
            correlation_id: "corr-s3-test",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
            audit_events: Vec::new(),
        }
    }

    fn seeded_onboarding() -> OnboardingState {
        let mut mfa = MfaState::default();
        ensure_synthetic_dev27_fixtures(&mut mfa);
        mfa.onboarding
    }

    fn valid_choices_json() -> Value {
        json!([
            {
                "choice_id": "ch-tg",
                "label": "Telegram-канал",
                "kind": "KNOWN",
                "label_i18n": { "ru": "Telegram-канал", "en": "Telegram Channel" }
            },
            {
                "choice_id": "ch-other",
                "label": "Другое",
                "kind": "OTHER",
                "label_i18n": { "ru": "Другое", "en": "Other" }
            },
            {
                "choice_id": "ch-unknown",
                "label": "Не помню",
                "kind": "UNKNOWN",
                "label_i18n": { "ru": "Не помню", "en": "Do not remember" }
            }
        ])
    }

    fn valid_rules_ru() -> String {
        serialize_form_text(
            "Добро пожаловать в Gamma",
            "Заполните короткую анкету для вступления.",
            "Откуда вы узнали о сообществе?",
            "Соблюдайте правила сообщества и уважительный тон.",
        )
    }

    fn valid_rules_en() -> String {
        serialize_form_text(
            "Welcome to Gamma",
            "Complete this short questionnaire to join.",
            "How did you find our community?",
            "Follow community guidelines and respectful discussion rules.",
        )
    }

    fn draft_save_req(
        community_id: &str,
        write_mode: &str,
        expected_version: u64,
        idem_key: &str,
        choices: Value,
        rules_ru: &str,
        rules_en: Option<&str>,
    ) -> Value {
        let rules_i18n = match rules_en {
            Some(en) => json!({ "ru": rules_ru, "en": en }),
            None => json!({ "ru": rules_ru }),
        };
        json!({
            "request_id": format!("req-{idem_key}"),
            "idempotency_key": idem_key,
            "expected_version": expected_version,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "community_id": community_id,
                "write_mode": write_mode,
                "choices": choices,
                "rules_text": rules_ru,
                "rules_i18n": rules_i18n,
            }
        })
    }

    #[test]
    fn create_and_update_draft_with_cas_and_idempotency() {
        let mut ob = seeded_onboarding();
        let mut ctx = make_ctx("subj-dev25-admin", "ru", DEV27_SEED_TS_SECS + 60);

        let create_req = draft_save_req(
            "comm-gamma",
            "CREATE",
            1,
            "idem-create-1",
            valid_choices_json(),
            &valid_rules_ru(),
            Some(&valid_rules_en()),
        );
        let out = handle_form_draft_save(&mut ob, &mut ctx, &create_req)
            .expect("CREATE on unconfigured comm-gamma must succeed");
        assert!(out.mutated);
        let form_id = out.envelope["result"]["form_id"]
            .as_str()
            .expect("form_id")
            .to_owned();
        assert_eq!(out.envelope["result"]["version"], 1);
        assert_eq!(out.envelope["result"]["state"], "DRAFT");
        assert_eq!(out.envelope["result"]["write_mode"], "CREATE");

        // Published pointers MUST remain untouched (still UNCONFIGURED)
        assert!(!ob.communities["comm-gamma"].is_published());
        assert!(ob.communities["comm-gamma"].current_form_id.is_none());

        // Idempotent replay with same key & payload returns original result without mutating
        let replay = handle_form_draft_save(&mut ob, &mut ctx, &create_req)
            .expect("identical replay must succeed");
        assert!(!replay.mutated);
        assert_eq!(replay.envelope["result"]["form_id"], form_id);
        assert_eq!(replay.envelope["result"]["version"], 1);

        // Idempotency conflict on same key with modified payload
        let modified_create = draft_save_req(
            "comm-gamma",
            "CREATE",
            1,
            "idem-create-1",
            valid_choices_json(),
            &serialize_form_text("Другой", "Интро", "Вопрос?", "Правила."),
            Some(&valid_rules_en()),
        );
        let idem_err = handle_form_draft_save(&mut ob, &mut ctx, &modified_create)
            .expect_err("reused idempotency key with different payload must conflict");
        assert_eq!(idem_err.status, 409);
        assert_eq!(idem_err.code, "IDEMPOTENCY_CONFLICT");

        // Second CREATE on community with existing draft MUST fail
        let second_create = draft_save_req(
            "comm-gamma",
            "CREATE",
            1,
            "idem-create-2",
            valid_choices_json(),
            &valid_rules_ru(),
            Some(&valid_rules_en()),
        );
        let dup_create_err = handle_form_draft_save(&mut ob, &mut ctx, &second_create)
            .expect_err("second CREATE must be rejected");
        assert_eq!(dup_create_err.status, 409);
        assert_eq!(dup_create_err.code, "INVALID_STATE");

        // UPDATE with wrong expected_version fails with VERSION_CONFLICT
        let bad_cas = draft_save_req(
            "comm-gamma",
            "UPDATE",
            99,
            "idem-update-bad-cas",
            valid_choices_json(),
            &valid_rules_ru(),
            Some(&valid_rules_en()),
        );
        let cas_err = handle_form_draft_save(&mut ob, &mut ctx, &bad_cas)
            .expect_err("wrong expected_version must conflict");
        assert_eq!(cas_err.status, 409);
        assert_eq!(cas_err.code, "VERSION_CONFLICT");

        // UPDATE with expected_version == 1 advances draft to version 2
        let update_req = draft_save_req(
            "comm-gamma",
            "UPDATE",
            1,
            "idem-update-1",
            valid_choices_json(),
            &serialize_form_text(
                "Обновленный заголовок",
                "Обновленное введение",
                "Как вы нашли нас?",
                "Актуальные правила сообщества.",
            ),
            Some(&valid_rules_en()),
        );
        let out_v2 = handle_form_draft_save(&mut ob, &mut ctx, &update_req)
            .expect("UPDATE with expected_version=1 must succeed");
        assert!(out_v2.mutated);
        assert_eq!(out_v2.envelope["result"]["form_id"], form_id);
        assert_eq!(out_v2.envelope["result"]["version"], 2);
        assert_eq!(out_v2.envelope["result"]["state"], "DRAFT");
        assert_eq!(out_v2.envelope["result"]["write_mode"], "UPDATE");
        assert_eq!(
            ob.get_form_version(&form_id, 1).expect("v1 preserved").state,
            FormVersionState::Retired
        );
        assert_eq!(
            ob.get_form_version(&form_id, 2).expect("v2 draft").state,
            FormVersionState::Draft
        );
    }

    #[test]
    fn post_publish_update_creates_new_draft_while_preserving_published_immutability() {
        let mut ob = seeded_onboarding();
        let mut ctx = make_ctx("subj-dev25-owner", "ru", DEV27_SEED_TS_SECS + 120);

        // comm-alpha already has published form-alpha-v1 (v1)
        let orig_v1 = ob
            .get_form_version("form-alpha-v1", 1)
            .expect("seeded alpha v1")
            .clone();

        // CREATE on comm-alpha MUST be rejected
        let create_err = handle_form_draft_save(
            &mut ob,
            &mut ctx,
            &draft_save_req(
                "comm-alpha",
                "CREATE",
                1,
                "idem-alpha-create",
                valid_choices_json(),
                &valid_rules_ru(),
                Some(&valid_rules_en()),
            ),
        )
        .expect_err("CREATE on published community must fail");
        assert_eq!(create_err.status, 409);

        // UPDATE with expected_version == 1 (latest published version) creates v2 DRAFT
        let out_v2 = handle_form_draft_save(
            &mut ob,
            &mut ctx,
            &draft_save_req(
                "comm-alpha",
                "UPDATE",
                1,
                "idem-alpha-update-v2",
                valid_choices_json(),
                &valid_rules_ru(),
                Some(&valid_rules_en()),
            ),
        )
        .expect("UPDATE against latest published version creates new draft v2");
        assert_eq!(out_v2.envelope["result"]["form_id"], "form-alpha-v1");
        assert_eq!(out_v2.envelope["result"]["version"], 2);
        assert_eq!(out_v2.envelope["result"]["state"], "DRAFT");

        // Published v1 record and community pointer MUST be 100% immutable!
        assert_eq!(
            ob.get_form_version("form-alpha-v1", 1).expect("v1 still exists"),
            &orig_v1
        );
        assert_eq!(ob.communities["comm-alpha"].current_form_version, Some(1));

        // Now targeting published v1 directly while v2 DRAFT exists MUST fail with CANNOT_EDIT_PUBLISHED_VERSION
        let edit_pub_err = handle_form_draft_save(
            &mut ob,
            &mut ctx,
            &draft_save_req(
                "comm-alpha",
                "UPDATE",
                1,
                "idem-alpha-edit-v1-again",
                valid_choices_json(),
                &valid_rules_ru(),
                Some(&valid_rules_en()),
            ),
        )
        .expect_err("mutating published v1 directly must fail");
        assert_eq!(edit_pub_err.status, 409);
        assert_eq!(edit_pub_err.code, "INVALID_STATE");
        assert_eq!(edit_pub_err.detail_code, "CANNOT_EDIT_PUBLISHED_VERSION");

        // Reusing historical published choice_id "ch-other" with changed kind (KNOWN) MUST fail
        let mutated_kind_choices = json!([
            {
                "choice_id": "ch-other",
                "label": "Переименовано в KNOWN",
                "kind": "KNOWN",
                "label_i18n": { "ru": "Переименовано в KNOWN", "en": "Reassigned to KNOWN" }
            },
            {
                "choice_id": "ch-new-other",
                "label": "Другое",
                "kind": "OTHER",
                "label_i18n": { "ru": "Другое", "en": "Other" }
            },
            {
                "choice_id": "ch-unknown",
                "label": "Неизвестно",
                "kind": "UNKNOWN",
                "label_i18n": { "ru": "Неизвестно", "en": "Unknown" }
            }
        ]);
        let kind_err = handle_form_draft_save(
            &mut ob,
            &mut ctx,
            &draft_save_req(
                "comm-alpha",
                "UPDATE",
                2,
                "idem-alpha-choice-kind-mutate",
                mutated_kind_choices,
                &valid_rules_ru(),
                Some(&valid_rules_en()),
            ),
        )
        .expect_err("reassigning historical ChoiceId kind must fail");
        assert_eq!(kind_err.status, 409);
        assert_eq!(kind_err.detail_code, "HISTORICAL_CHOICE_KIND_IMMUTABLE");
    }

    #[test]
    fn validation_rejects_missing_en_html_bounds_duplicate_labels_and_missing_kinds() {
        let mut ob = seeded_onboarding();
        let mut ctx = make_ctx("subj-dev25-owner", "ru", DEV27_SEED_TS_SECS + 60);

        // 1. Missing EN in rules_i18n
        let no_en = draft_save_req(
            "comm-gamma",
            "CREATE",
            1,
            "idem-no-en",
            valid_choices_json(),
            &valid_rules_ru(),
            None,
        );
        assert_eq!(
            handle_form_draft_save(&mut ob, &mut ctx, &no_en)
                .expect_err("missing EN rules must fail")
                .status,
            400
        );

        // 2. HTML injection in rules
        let html_ru = serialize_form_text("<script>alert(1)</script>", "Intro", "Q?", "Rules");
        let html_req = draft_save_req(
            "comm-gamma",
            "CREATE",
            1,
            "idem-html",
            valid_choices_json(),
            &html_ru,
            Some(&valid_rules_en()),
        );
        assert_eq!(
            handle_form_draft_save(&mut ob, &mut ctx, &html_req)
                .expect_err("HTML must be rejected")
                .status,
            400
        );

        // 3. Heading > 100 scalars
        let long_heading = "А".repeat(101);
        let over_ru = serialize_form_text(&long_heading, "Intro", "Q?", "Rules");
        let over_req = draft_save_req(
            "comm-gamma",
            "CREATE",
            1,
            "idem-over-heading",
            valid_choices_json(),
            &over_ru,
            Some(&valid_rules_en()),
        );
        assert_eq!(
            handle_form_draft_save(&mut ob, &mut ctx, &over_req)
                .expect_err("heading > 100 must fail")
                .status,
            400
        );

        // 4. Duplicate normalized labels
        let dup_choices = json!([
            {
                "choice_id": "c1",
                "label": "Канал",
                "kind": "OTHER",
                "label_i18n": { "ru": "Канал", "en": "Channel" }
            },
            {
                "choice_id": "c2",
                "label": "канал",
                "kind": "UNKNOWN",
                "label_i18n": { "ru": "канал", "en": "Unknown" }
            }
        ]);
        let dup_req = draft_save_req(
            "comm-gamma",
            "CREATE",
            1,
            "idem-dup-label",
            dup_choices,
            &valid_rules_ru(),
            Some(&valid_rules_en()),
        );
        assert_eq!(
            handle_form_draft_save(&mut ob, &mut ctx, &dup_req)
                .expect_err("duplicate label must fail")
                .detail_code,
            "CHOICE_LABEL_DUPLICATE"
        );

        // 5. Missing OTHER choice
        let no_other = json!([
            {
                "choice_id": "c1",
                "label": "Канал",
                "kind": "KNOWN",
                "label_i18n": { "ru": "Канал", "en": "Channel" }
            },
            {
                "choice_id": "c2",
                "label": "Неизвестно",
                "kind": "UNKNOWN",
                "label_i18n": { "ru": "Неизвестно", "en": "Unknown" }
            }
        ]);
        let no_other_req = draft_save_req(
            "comm-gamma",
            "CREATE",
            1,
            "idem-no-other",
            no_other,
            &valid_rules_ru(),
            Some(&valid_rules_en()),
        );
        assert_eq!(
            handle_form_draft_save(&mut ob, &mut ctx, &no_other_req)
                .expect_err("missing OTHER must fail")
                .detail_code,
            "CHOICES_OTHER_COUNT_INVALID"
        );

        // 6. Missing EN label on a choice
        let missing_choice_en = json!([
            {
                "choice_id": "c1",
                "label": "Другое",
                "kind": "OTHER",
                "label_i18n": { "ru": "Другое" }
            },
            {
                "choice_id": "c2",
                "label": "Неизвестно",
                "kind": "UNKNOWN",
                "label_i18n": { "ru": "Неизвестно", "en": "Unknown" }
            }
        ]);
        let missing_choice_en_req = draft_save_req(
            "comm-gamma",
            "CREATE",
            1,
            "idem-no-choice-en",
            missing_choice_en,
            &valid_rules_ru(),
            Some(&valid_rules_en()),
        );
        assert_eq!(
            handle_form_draft_save(&mut ob, &mut ctx, &missing_choice_en_req)
                .expect_err("missing choice EN label must fail")
                .detail_code,
            "CHOICE_LABEL_EN_REQUIRED"
        );
    }

    #[test]
    fn preview_is_read_only_localized_and_enforces_capability_and_tenant_isolation() {
        let mut ob = seeded_onboarding();
        let before = ob.clone();

        // Preview in EN on seeded comm-alpha form-alpha-v1
        let ctx_en = make_ctx("subj-dev25-admin", "en", DEV27_SEED_TS_SECS + 10);
        let preview_req = json!({
            "request_id": "req-prev-1",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "form_id": "form-alpha-v1", "form_version": 1 }
        });
        let out = handle_form_preview(&ob, &ctx_en, &preview_req)
            .expect("admin with FormPreview must preview");
        assert!(!out.mutated);
        assert_eq!(out.envelope["result"]["form_id"], "form-alpha-v1");
        assert_eq!(out.envelope["result"]["version"], 1);
        assert_eq!(out.envelope["result"]["locale"], "en");
        assert_eq!(out.envelope["result"]["locale_fallback"], false);
        assert_eq!(
            out.envelope["result"]["choices"][0]["label"],
            "Telegram Channel"
        );
        assert!(out.envelope["result"]["rules_i18n"]["ru"].is_string());
        assert!(out.envelope["result"]["rules_i18n"]["en"].is_string());

        // Zero state mutations guaranteed
        assert_eq!(ob, before);

        // Applicant lacks FormPreview -> 403 FORBIDDEN
        let ctx_app = make_ctx("subj-dev25-applicant", "ru", DEV27_SEED_TS_SECS + 10);
        let forbidden = handle_form_preview(&ob, &ctx_app, &preview_req)
            .expect_err("applicant lacks FormPreview");
        assert_eq!(forbidden.status, 403);
        assert_eq!(forbidden.code, "FORBIDDEN");

        // Foreign tenant requesting form-alpha-v1 under proj-beta -> 404 NOT_FOUND
        let ctx_foreign = make_ctx("subj-dev25-foreign", "en", DEV27_SEED_TS_SECS + 10);
        let foreign_req = json!({
            "request_id": "req-prev-foreign",
            "scope": { "kind": "TENANT", "tenant_id": "proj-beta" },
            "input": { "form_id": "form-alpha-v1", "form_version": 1 }
        });
        let not_found = handle_form_preview(&ob, &ctx_foreign, &foreign_req)
            .expect_err("foreign tenant must get 404");
        assert_eq!(not_found.status, 404);
        assert_eq!(not_found.code, "NOT_FOUND");

        // Verify draft created on comm-gamma can be previewed cleanly without touching pointers
        let mut ctx_owner = make_ctx("subj-dev25-owner", "ru", DEV27_SEED_TS_SECS + 30);
        let created = handle_form_draft_save(
            &mut ob,
            &mut ctx_owner,
            &draft_save_req(
                "comm-gamma",
                "CREATE",
                1,
                "idem-gamma-prev",
                valid_choices_json(),
                &valid_rules_ru(),
                Some(&valid_rules_en()),
            ),
        )
        .expect("create draft");
        let fid = created.envelope["result"]["form_id"]
            .as_str()
            .expect("fid")
            .to_owned();
        let after_create = ob.clone();
        let prev_draft = handle_form_preview(
            &ob,
            &ctx_owner,
            &json!({
                "request_id": "req-prev-draft",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "form_id": fid, "form_version": 1 }
            }),
        )
        .expect("preview draft");
        assert!(!prev_draft.mutated);
        assert_eq!(prev_draft.envelope["result"]["locale"], "ru");
        assert_eq!(prev_draft.envelope["result"]["choices"][0]["kind"], ChoiceKind::Known.as_str());
        assert_eq!(ob, after_create);
    }
}
