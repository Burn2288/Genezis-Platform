//! DEV-27 Wave 2 (S2 ownership): Community Home & Tenant Presentation Settings
//! (`CR-01.settings.read.v1`, `CR-01.settings.update.v1`).
//!
//! Security & architectural invariants:
//! - Strictly conforms to Frozen D2 schemas `CR-01.settings.read.v1.schema.json`
//!   and `CR-01.settings.update.v1.schema.json` (`additionalProperties: false`).
//! - Role-free authorization: NEVER derives permission from role labels; checks
//!   explicit `OnboardingCapability::HomeRead` / `OnboardingCapability::SettingsConfigure`.
//! - Fail-closed tenant & community isolation: foreign or unknown communities return
//!   `404 NOT_FOUND` (`COMMUNITY_NOT_FOUND`) without leaking existence.
//! - Mutations require `OnboardingCapability::SettingsConfigure`, CAS `expected_version`,
//!   idempotency ledger verification, and a fresh single-use intent-bound Step-Up proof
//!   verified via `verify_and_consume_step_up_proof` (reusing accepted DEV-26
//!   `management_ops::consume_step_up_proof_shared`).
//! - Description updates NEVER alter capability grants or authority permissions.
//! - Uses caller-supplied `ctx.now_secs` only; zero ambient wall-clock calls.
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains).

use super::{
    OnboardingContext, OnboardingOutcome, SecurityReferencesInput, check_idempotency,
    ensure_not_bootstrap, push_audit_event, push_event, record_commit_receipt, sha256_payload_hex,
    store_idempotency, verify_and_consume_step_up_proof, wrap_ok,
};
use super::model::{
    MAX_DESCRIPTION_LEN, OnboardingCapability, OnboardingError, OnboardingState,
    contains_html_or_forbidden_control, has_capability, has_tenant_capability, is_valid_opaque_id,
    normalize_nfc_trim, scalar_len,
};
use crate::{core_ops::management_ops::ManagementOpsState, mfa::step_up::StepUpState};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;

const CMD_SETTINGS_UPDATE: &str = "CR-01.settings.update.v1";
const EV_COMMUNITY_HOME_UPDATED: &str = "EV.settings.community_home.updated.v1";
const EV_TENANT_PRESENTATION_UPDATED: &str = "EV.settings.tenant_presentation.updated.v1";

// ============================================================================
// Strict Wire Deserializers (`deny_unknown_fields` per Frozen D2 schemas)
// ============================================================================

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireTenantScope {
    kind: String,
    tenant_id: String,
    #[serde(default)]
    resource_id: Option<String>,
}

impl WireTenantScope {
    fn validate(&self) -> Result<(String, Option<String>), OnboardingError> {
        if self.kind != "TENANT" {
            return Err(OnboardingError::invalid_request_field(
                "TENANT_SCOPE_REQUIRED",
                "scope.kind",
                "TENANT_REQUIRED",
            ));
        }
        if !is_valid_opaque_id(&self.tenant_id) {
            return Err(OnboardingError::invalid_request_field(
                "TENANT_ID_INVALID",
                "scope.tenant_id",
                "FORMAT",
            ));
        }
        if let Some(ref rid) = self.resource_id {
            if !is_valid_opaque_id(rid) {
                return Err(OnboardingError::invalid_request_field(
                    "RESOURCE_ID_INVALID",
                    "scope.resource_id",
                    "FORMAT",
                ));
            }
        }
        Ok((self.tenant_id.clone(), self.resource_id.clone()))
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireSettingsReadInput {
    #[serde(default)]
    community_id: Option<String>,
    #[serde(default)]
    view: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireSettingsReadRequest {
    request_id: String,
    scope: WireTenantScope,
    input: WireSettingsReadInput,
    #[serde(default)]
    security_references: Option<SecurityReferencesInput>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireSettingsUpdateRequest {
    request_id: String,
    scope: WireTenantScope,
    input: Value,
    idempotency_key: String,
    expected_version: u64,
    #[serde(default)]
    security_references: Option<SecurityReferencesInput>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireCommunityHomeInput {
    intent: String,
    community_id: String,
    description: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireTenantPresentationInput {
    intent: String,
    locale: String,
}

enum ParsedSettingsUpdateIntent {
    CommunityHome {
        community_id: String,
        description: String,
    },
    TenantPresentation {
        locale: &'static str,
    },
}

fn validate_security_references(
    sec_refs: Option<&SecurityReferencesInput>,
) -> Result<(), OnboardingError> {
    let Some(refs) = sec_refs else {
        return Ok(());
    };
    if let Some(ref pid) = refs.proof_id {
        if !is_valid_opaque_id(pid) {
            return Err(OnboardingError::invalid_request_field(
                "PROOF_ID_INVALID",
                "security_references.proof_id",
                "FORMAT",
            ));
        }
    }
    if let Some(ref jit) = refs.jit_id {
        if !is_valid_opaque_id(jit) {
            return Err(OnboardingError::invalid_request_field(
                "JIT_ID_INVALID",
                "security_references.jit_id",
                "FORMAT",
            ));
        }
    }
    if let Some(ref ids) = refs.approval_ids {
        if ids.is_empty() || ids.len() > 2 {
            return Err(OnboardingError::invalid_request_field(
                "APPROVAL_IDS_INVALID",
                "security_references.approval_ids",
                "RANGE",
            ));
        }
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        for id in ids {
            if !is_valid_opaque_id(id) || !seen.insert(id.as_str()) {
                return Err(OnboardingError::invalid_request_field(
                    "APPROVAL_IDS_INVALID",
                    "security_references.approval_ids",
                    "FORMAT",
                ));
            }
        }
    }
    Ok(())
}

fn canonical_locale(raw: &str) -> &'static str {
    if raw == "en" { "en" } else { "ru" }
}

fn parse_update_intent(input: &Value) -> Result<ParsedSettingsUpdateIntent, OnboardingError> {
    let Some(obj) = input.as_object() else {
        return Err(OnboardingError::invalid_request_field(
            "SETTINGS_INPUT_INVALID",
            "input",
            "OBJECT_REQUIRED",
        ));
    };
    let Some(intent_str) = obj.get("intent").and_then(Value::as_str) else {
        return Err(OnboardingError::invalid_request_field(
            "SETTINGS_INTENT_REQUIRED",
            "input.intent",
            "REQUIRED",
        ));
    };

    match intent_str {
        "COMMUNITY_HOME" => {
            let parsed = serde_json::from_value::<WireCommunityHomeInput>(input.clone()).map_err(
                |_| {
                    OnboardingError::invalid_request_field(
                        "COMMUNITY_HOME_INPUT_INVALID",
                        "input",
                        "SCHEMA_MISMATCH",
                    )
                },
            )?;
            let _ = parsed.intent;
            if !is_valid_opaque_id(&parsed.community_id) {
                return Err(OnboardingError::invalid_request_field(
                    "COMMUNITY_ID_INVALID",
                    "input.community_id",
                    "FORMAT",
                ));
            }
            if contains_html_or_forbidden_control(&parsed.description) {
                return Err(OnboardingError::invalid_request_field(
                    "DESCRIPTION_FORBIDDEN_CHARS",
                    "input.description",
                    "HTML_OR_CONTROL_CHAR_FORBIDDEN",
                ));
            }
            let normalized = normalize_nfc_trim(&parsed.description);
            let len = scalar_len(&normalized);
            if len == 0 || len > MAX_DESCRIPTION_LEN {
                return Err(OnboardingError::invalid_request_field(
                    "DESCRIPTION_LENGTH_INVALID",
                    "input.description",
                    "LENGTH_1_TO_1024",
                ));
            }
            Ok(ParsedSettingsUpdateIntent::CommunityHome {
                community_id: parsed.community_id,
                description: normalized,
            })
        }
        "TENANT_PRESENTATION" => {
            let parsed = serde_json::from_value::<WireTenantPresentationInput>(input.clone())
                .map_err(|_| {
                    OnboardingError::invalid_request_field(
                        "TENANT_PRESENTATION_INPUT_INVALID",
                        "input",
                        "SCHEMA_MISMATCH",
                    )
                })?;
            let _ = parsed.intent;
            let locale = match parsed.locale.as_str() {
                "ru" => "ru",
                "en" => "en",
                _ => {
                    return Err(OnboardingError::invalid_request_field(
                        "LOCALE_INVALID",
                        "input.locale",
                        "RU_OR_EN_REQUIRED",
                    ));
                }
            };
            Ok(ParsedSettingsUpdateIntent::TenantPresentation { locale })
        }
        "DETECTOR_EXCEPTIONS" => Err(OnboardingError::invalid_state(
            "SETTINGS_INTENT_UNSUPPORTED",
        )),
        _ => Err(OnboardingError::not_found("UNKNOWN_SETTINGS_INTENT")),
    }
}

fn subject_has_any_tenant_access(
    onboarding: &OnboardingState,
    subject_id: &str,
    tenant_id: &str,
) -> bool {
    if subject_id.is_empty() || tenant_id.is_empty() {
        return false;
    }
    onboarding.grants.values().any(|g| {
        g.tenant_id == tenant_id && g.subject_id == subject_id && !g.capabilities.is_empty()
    })
}

// ============================================================================
// Public Contract Handlers
// ============================================================================

/// Handles `CR-01.settings.read.v1` (`SETTINGS` view).
///
/// Strictly enforces tenant scope isolation and explicit role-free capabilities:
/// - Foreign or nonexistent community returns `404 NOT_FOUND` (`COMMUNITY_NOT_FOUND`).
/// - Caller without tenant access returns `404 NOT_FOUND` without enumerating existence.
/// - Caller in-tenant lacking `HomeRead`/`SettingsConfigure` returns `403 FORBIDDEN`.
pub fn handle_settings_read(
    onboarding: &OnboardingState,
    ctx: &OnboardingContext<'_>,
    req_val: &Value,
) -> Result<OnboardingOutcome, OnboardingError> {
    ensure_not_bootstrap(ctx)?;
    if ctx.subject_id.is_empty() {
        return Err(OnboardingError::unauthenticated("SUBJECT_REQUIRED"));
    }

    let req = serde_json::from_value::<WireSettingsReadRequest>(req_val.clone())
        .map_err(|_| OnboardingError::invalid_request("SETTINGS_READ_SCHEMA_INVALID"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(OnboardingError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }
    let (tenant_id, _resource_id) = req.scope.validate()?;
    validate_security_references(req.security_references.as_ref())?;

    if let Some(ref view) = req.input.view {
        match view.as_str() {
            "SETTINGS" => {}
            "DETECTOR_EXCEPTIONS" => {
                return Err(OnboardingError::invalid_state("SETTINGS_VIEW_UNSUPPORTED"));
            }
            _ => {
                return Err(OnboardingError::invalid_request_field(
                    "SETTINGS_VIEW_INVALID",
                    "input.view",
                    "SETTINGS_REQUIRED",
                ));
            }
        }
    }

    if let Some(ref cid) = req.input.community_id {
        if !is_valid_opaque_id(cid) {
            return Err(OnboardingError::invalid_request_field(
                "COMMUNITY_ID_INVALID",
                "input.community_id",
                "FORMAT",
            ));
        }
    }

    let has_tenant_access = subject_has_any_tenant_access(onboarding, ctx.subject_id, &tenant_id);
    let Some(tenant_pres) = onboarding.tenant_presentation.get(&tenant_id) else {
        return Err(OnboardingError::not_found("COMMUNITY_NOT_FOUND"));
    };
    if !has_tenant_access {
        return Err(OnboardingError::not_found("COMMUNITY_NOT_FOUND"));
    }

    let community_json = match req.input.community_id.as_deref() {
        Some(cid) => {
            let Some(comm) = onboarding
                .communities
                .get(cid)
                .filter(|c| c.tenant_id == tenant_id)
            else {
                return Err(OnboardingError::not_found("COMMUNITY_NOT_FOUND"));
            };
            let can_read = has_capability(
                onboarding,
                ctx.subject_id,
                &tenant_id,
                cid,
                OnboardingCapability::HomeRead,
            ) || has_capability(
                onboarding,
                ctx.subject_id,
                &tenant_id,
                cid,
                OnboardingCapability::SettingsConfigure,
            );
            if !can_read {
                return Err(OnboardingError::forbidden("SETTINGS_READ_FORBIDDEN"));
            }
            json!({
                "community_id": comm.community_id,
                "version": comm.version.max(1),
                "description": comm.description,
            })
        }
        None => {
            let can_read_tenant = has_tenant_capability(
                onboarding,
                ctx.subject_id,
                &tenant_id,
                OnboardingCapability::HomeRead,
            ) || has_tenant_capability(
                onboarding,
                ctx.subject_id,
                &tenant_id,
                OnboardingCapability::SettingsConfigure,
            );
            if !can_read_tenant {
                return Err(OnboardingError::forbidden("SETTINGS_READ_FORBIDDEN"));
            }
            Value::Null
        }
    };

    let result = json!({
        "locale": canonical_locale(&tenant_pres.locale),
        "timezone": tenant_pres.timezone,
        "version": tenant_pres.version.max(1),
        "community": community_json,
        "view": "SETTINGS",
    });

    Ok(OnboardingOutcome::read_only(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

/// Handles `CR-01.settings.update.v1` (`COMMUNITY_HOME` and `TENANT_PRESENTATION` intents).
///
/// Enforces:
/// 1. Strict schema & input validation (NFC+trim, no HTML/control chars, bounded length).
/// 2. Tenant isolation (`404 NOT_FOUND` on foreign/nonexistent target).
/// 3. Explicit role-free `OnboardingCapability::SettingsConfigure` (`403 FORBIDDEN`).
/// 4. Idempotency replay/conflict ledger BEFORE Step-Up consumption and mutation.
/// 5. Optimistic concurrency (`expected_version == current_version`, else `409 VERSION_CONFLICT`).
/// 6. Fresh single-use intent-bound Step-Up proof for `CR-01.settings.update.v1` bound to
///    `target_id` (`community_id` for `COMMUNITY_HOME`, `tenant_id` for `TENANT_PRESENTATION`).
/// 7. Atomic state update, commit receipt, idempotency record, audit event, and domain event
///    with ZERO side effects on capability grants.
pub fn handle_settings_update(
    onboarding: &mut OnboardingState,
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
    ctx: &mut OnboardingContext<'_>,
    req_val: &Value,
) -> Result<OnboardingOutcome, OnboardingError> {
    ensure_not_bootstrap(ctx)?;
    if ctx.subject_id.is_empty() {
        return Err(OnboardingError::unauthenticated("SUBJECT_REQUIRED"));
    }

    let req = serde_json::from_value::<WireSettingsUpdateRequest>(req_val.clone())
        .map_err(|_| OnboardingError::invalid_request("SETTINGS_UPDATE_SCHEMA_INVALID"))?;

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
            "MIN_1",
        ));
    }
    let (tenant_id, resource_id) = req.scope.validate()?;
    validate_security_references(req.security_references.as_ref())?;

    let intent = parse_update_intent(&req.input)?;

    match intent {
        ParsedSettingsUpdateIntent::CommunityHome {
            community_id,
            description,
        } => {
            let has_tenant_access =
                subject_has_any_tenant_access(onboarding, ctx.subject_id, &tenant_id);
            let Some(comm_ref) = onboarding
                .communities
                .get(&community_id)
                .filter(|c| c.tenant_id == tenant_id)
            else {
                return Err(OnboardingError::not_found("COMMUNITY_NOT_FOUND"));
            };
            if !has_tenant_access {
                return Err(OnboardingError::not_found("COMMUNITY_NOT_FOUND"));
            }
            let current_version = comm_ref.version;
            let fallback_locale = comm_ref.default_locale.clone();

            if !has_capability(
                onboarding,
                ctx.subject_id,
                &tenant_id,
                &community_id,
                OnboardingCapability::SettingsConfigure,
            ) {
                return Err(OnboardingError::forbidden("SETTINGS_CONFIGURE_REQUIRED"));
            }

            let canonical_payload = json!({
                "tenant_id": tenant_id,
                "resource_id": resource_id,
                "expected_version": req.expected_version,
                "intent": "COMMUNITY_HOME",
                "community_id": community_id,
                "description": description,
            });
            let payload_sha256 = sha256_payload_hex(CMD_SETTINGS_UPDATE, &canonical_payload);
            if let Some(replayed) = check_idempotency(
                onboarding,
                CMD_SETTINGS_UPDATE,
                ctx.subject_id,
                &req.idempotency_key,
                &payload_sha256,
            )? {
                return Ok(OnboardingOutcome::read_only(wrap_ok(
                    &req.request_id,
                    replayed,
                    ctx.correlation_id,
                )));
            }

            if req.expected_version != current_version {
                return Err(OnboardingError::version_conflict(
                    "COMMUNITY_VERSION_CONFLICT",
                ));
            }

            let consumed_proof_id = verify_and_consume_step_up_proof(
                mgmt,
                step_up,
                req.security_references.as_ref(),
                ctx,
                &tenant_id,
                CMD_SETTINGS_UPDATE,
                Some(&community_id),
                true,
            )?;

            let new_version = {
                let Some(comm_mut) = onboarding.communities.get_mut(&community_id) else {
                    return Err(OnboardingError::not_found("COMMUNITY_NOT_FOUND"));
                };
                comm_mut.description = description;
                comm_mut.version = comm_mut.version.saturating_add(1).max(2);
                comm_mut.updated_at_secs = ctx.now_secs;
                comm_mut.version
            };

            let effective_locale = onboarding
                .tenant_presentation
                .get(&tenant_id)
                .map(|t| canonical_locale(&t.locale))
                .unwrap_or_else(|| canonical_locale(&fallback_locale));

            let result = json!({
                "locale": effective_locale,
                "version": new_version,
            });

            store_idempotency(
                onboarding,
                CMD_SETTINGS_UPDATE,
                ctx.subject_id,
                &req.idempotency_key,
                payload_sha256,
                result.clone(),
                ctx.now_secs,
            );
            let receipt_id = record_commit_receipt(
                onboarding,
                CMD_SETTINGS_UPDATE,
                ctx,
                &tenant_id,
                &community_id,
                new_version,
            );
            push_audit_event(
                onboarding,
                ctx,
                CMD_SETTINGS_UPDATE,
                &tenant_id,
                &community_id,
                "COMMITTED",
            );
            push_event(
                onboarding,
                EV_COMMUNITY_HOME_UPDATED,
                &tenant_id,
                &community_id,
                &community_id,
                ctx,
                json!({
                    "intent": "COMMUNITY_HOME",
                    "community_id": community_id,
                    "version": new_version,
                    "proof_id": consumed_proof_id,
                    "receipt_id": receipt_id,
                }),
            );

            Ok(OnboardingOutcome::mutated(wrap_ok(
                &req.request_id,
                result,
                ctx.correlation_id,
            )))
        }
        ParsedSettingsUpdateIntent::TenantPresentation { locale } => {
            let has_tenant_access =
                subject_has_any_tenant_access(onboarding, ctx.subject_id, &tenant_id);
            let Some(tenant_ref) = onboarding.tenant_presentation.get(&tenant_id) else {
                return Err(OnboardingError::not_found("COMMUNITY_NOT_FOUND"));
            };
            if !has_tenant_access {
                return Err(OnboardingError::not_found("COMMUNITY_NOT_FOUND"));
            }
            let current_version = tenant_ref.version;

            if !has_tenant_capability(
                onboarding,
                ctx.subject_id,
                &tenant_id,
                OnboardingCapability::SettingsConfigure,
            ) {
                return Err(OnboardingError::forbidden("SETTINGS_CONFIGURE_REQUIRED"));
            }

            let canonical_payload = json!({
                "tenant_id": tenant_id,
                "resource_id": resource_id,
                "expected_version": req.expected_version,
                "intent": "TENANT_PRESENTATION",
                "locale": locale,
            });
            let payload_sha256 = sha256_payload_hex(CMD_SETTINGS_UPDATE, &canonical_payload);
            if let Some(replayed) = check_idempotency(
                onboarding,
                CMD_SETTINGS_UPDATE,
                ctx.subject_id,
                &req.idempotency_key,
                &payload_sha256,
            )? {
                return Ok(OnboardingOutcome::read_only(wrap_ok(
                    &req.request_id,
                    replayed,
                    ctx.correlation_id,
                )));
            }

            if req.expected_version != current_version {
                return Err(OnboardingError::version_conflict(
                    "TENANT_PRESENTATION_VERSION_CONFLICT",
                ));
            }

            let consumed_proof_id = verify_and_consume_step_up_proof(
                mgmt,
                step_up,
                req.security_references.as_ref(),
                ctx,
                &tenant_id,
                CMD_SETTINGS_UPDATE,
                Some(&tenant_id),
                true,
            )?;

            let new_version = {
                let Some(tenant_mut) = onboarding.tenant_presentation.get_mut(&tenant_id) else {
                    return Err(OnboardingError::not_found("COMMUNITY_NOT_FOUND"));
                };
                tenant_mut.locale = locale.to_owned();
                tenant_mut.version = tenant_mut.version.saturating_add(1).max(2);
                tenant_mut.updated_at_secs = ctx.now_secs;
                tenant_mut.version
            };

            let result = json!({
                "locale": locale,
                "version": new_version,
            });

            store_idempotency(
                onboarding,
                CMD_SETTINGS_UPDATE,
                ctx.subject_id,
                &req.idempotency_key,
                payload_sha256,
                result.clone(),
                ctx.now_secs,
            );
            let receipt_id = record_commit_receipt(
                onboarding,
                CMD_SETTINGS_UPDATE,
                ctx,
                &tenant_id,
                &tenant_id,
                new_version,
            );
            push_audit_event(
                onboarding,
                ctx,
                CMD_SETTINGS_UPDATE,
                &tenant_id,
                &tenant_id,
                "COMMITTED",
            );
            push_event(
                onboarding,
                EV_TENANT_PRESENTATION_UPDATED,
                &tenant_id,
                "",
                &tenant_id,
                ctx,
                json!({
                    "intent": "TENANT_PRESENTATION",
                    "tenant_id": tenant_id,
                    "locale": locale,
                    "version": new_version,
                    "proof_id": consumed_proof_id,
                    "receipt_id": receipt_id,
                }),
            );

            Ok(OnboardingOutcome::mutated(wrap_ok(
                &req.request_id,
                result,
                ctx.correlation_id,
            )))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core_ops::onboarding::{
            model::{DEV27_SEED_TS_SECS, ensure_synthetic_dev27_fixtures},
            seed_synchronized_step_up_proof_for_test,
        },
        mfa::{MfaState, step_up::ProofStatus as StepUpProofStatus},
    };

    fn seeded_state() -> MfaState {
        let mut state = MfaState::default();
        let seeded = ensure_synthetic_dev27_fixtures(&mut state);
        assert!(seeded);
        state
    }

    fn make_ctx(subject_id: &'static str, now_secs: i64) -> OnboardingContext<'static> {
        OnboardingContext {
            subject_id,
            provider_subject: "92501",
            audience_bot_id: "bot-dev25-alpha",
            session_id: "sess-s2-1",
            session_purpose: "STANDARD",
            session_expires_at_secs: now_secs + 900,
            locale: "ru",
            correlation_id: "corr-s2-test",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
            audit_events: Vec::new(),
        }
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
            "sess-s2-1",
            tenant_id,
            command_id,
            target_id,
            now_secs,
            now_secs + 300,
        );
    }

    #[test]
    fn settings_read_returns_community_and_hides_foreign_communities() {
        let state = seeded_state();
        let owner_ctx = make_ctx("subj-dev25-owner", DEV27_SEED_TS_SECS + 10);

        let req = json!({
            "request_id": "req-set-read-1",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "community_id": "comm-alpha", "view": "SETTINGS" }
        });
        let outcome =
            handle_settings_read(&state.onboarding, &owner_ctx, &req).expect("read succeeds");
        assert!(!outcome.mutated);
        let res = &outcome.envelope["result"];
        assert_eq!(res["locale"], "ru");
        assert_eq!(res["timezone"], "UTC");
        assert_eq!(res["version"], 1);
        assert_eq!(res["view"], "SETTINGS");
        assert_eq!(res["community"]["community_id"], "comm-alpha");
        assert_eq!(res["community"]["version"], 1);
        assert!(res["community"]["description"].as_str().unwrap_or("").len() > 5);

        // Read without community_id returns community = null
        let req_tenant_only = json!({
            "request_id": "req-set-read-2",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "view": "SETTINGS" }
        });
        let tenant_only = handle_settings_read(&state.onboarding, &owner_ctx, &req_tenant_only)
            .expect("tenant-only read succeeds");
        assert!(tenant_only.envelope["result"]["community"].is_null());

        // Cross-tenant community returns 404 without leaking existence
        let req_cross = json!({
            "request_id": "req-set-read-3",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "community_id": "comm-beta", "view": "SETTINGS" }
        });
        let err_cross = handle_settings_read(&state.onboarding, &owner_ctx, &req_cross)
            .expect_err("foreign community must return 404");
        assert_eq!(err_cross.status, 404);
        assert_eq!(err_cross.detail_code, "COMMUNITY_NOT_FOUND");

        // Foreign subject trying to read proj-alpha gets 404
        let foreign_ctx = make_ctx("subj-dev25-foreign", DEV27_SEED_TS_SECS + 10);
        let err_foreign = handle_settings_read(&state.onboarding, &foreign_ctx, &req)
            .expect_err("foreign subject must return 404");
        assert_eq!(err_foreign.status, 404);
    }

    #[test]
    fn community_home_update_enforces_step_up_cas_idempotency_and_zero_grant_mutation() {
        let mut state = seeded_state();
        let now = DEV27_SEED_TS_SECS + 60;
        let grants_before = state.onboarding.grants.clone();

        // 1. Admin lacks SettingsConfigure -> 403 FORBIDDEN (role label never grants it)
        let mut admin_ctx = make_ctx("subj-dev25-admin", now);
        seed_step_up(
            &mut state.management_ops,
            &mut state.step_up,
            "proof-admin-1",
            "subj-dev25-admin",
            "proj-alpha",
            CMD_SETTINGS_UPDATE,
            "comm-gamma",
            now,
        );
        let admin_req = json!({
            "request_id": "req-upd-admin",
            "idempotency_key": "idem-upd-admin",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "intent": "COMMUNITY_HOME",
                "community_id": "comm-gamma",
                "description": "Attempted admin edit"
            },
            "security_references": { "proof_id": "proof-admin-1" }
        });
        let admin_err = handle_settings_update(
            &mut state.onboarding,
            &mut state.management_ops,
            &mut state.step_up,
            &mut admin_ctx,
            &admin_req,
        )
        .expect_err("admin without SettingsConfigure must be forbidden");
        assert_eq!(admin_err.status, 403);
        assert_eq!(admin_err.detail_code, "SETTINGS_CONFIGURE_REQUIRED");

        // 2. Owner without Step-Up proof -> 403 STEP_UP_PROOF_REQUIRED
        let mut owner_ctx = make_ctx("subj-dev25-owner", now);
        let no_proof_req = json!({
            "request_id": "req-upd-noproof",
            "idempotency_key": "idem-upd-1",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "intent": "COMMUNITY_HOME",
                "community_id": "comm-gamma",
                "description": "  Официальное описание сообщества  "
            }
        });
        let no_proof_err = handle_settings_update(
            &mut state.onboarding,
            &mut state.management_ops,
            &mut state.step_up,
            &mut owner_ctx,
            &no_proof_req,
        )
        .expect_err("missing step-up proof must fail");
        assert_eq!(no_proof_err.status, 403);
        assert_eq!(no_proof_err.detail_code, "STEP_UP_PROOF_REQUIRED");

        // 3. Proof bound to wrong target (comm-alpha instead of comm-gamma) -> 403
        seed_step_up(
            &mut state.management_ops,
            &mut state.step_up,
            "proof-wrong-target",
            "subj-dev25-owner",
            "proj-alpha",
            CMD_SETTINGS_UPDATE,
            "comm-alpha",
            now,
        );
        let wrong_target_req = json!({
            "request_id": "req-upd-wrong-target",
            "idempotency_key": "idem-upd-1",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "intent": "COMMUNITY_HOME",
                "community_id": "comm-gamma",
                "description": "Updated staging hub"
            },
            "security_references": { "proof_id": "proof-wrong-target" }
        });
        let wrong_target_err = handle_settings_update(
            &mut state.onboarding,
            &mut state.management_ops,
            &mut state.step_up,
            &mut owner_ctx,
            &wrong_target_req,
        )
        .expect_err("wrong target proof must fail");
        assert_eq!(wrong_target_err.status, 403);
        assert_eq!(wrong_target_err.detail_code, "STEP_UP_PROOF_TARGET_MISMATCH");

        // 4. Stale expected_version -> 409 VERSION_CONFLICT without burning valid proof
        seed_step_up(
            &mut state.management_ops,
            &mut state.step_up,
            "proof-owner-gamma-1",
            "subj-dev25-owner",
            "proj-alpha",
            CMD_SETTINGS_UPDATE,
            "comm-gamma",
            now,
        );
        let stale_req = json!({
            "request_id": "req-upd-stale",
            "idempotency_key": "idem-upd-stale",
            "expected_version": 9,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "intent": "COMMUNITY_HOME",
                "community_id": "comm-gamma",
                "description": "Stale version write"
            },
            "security_references": { "proof_id": "proof-owner-gamma-1" }
        });
        let stale_err = handle_settings_update(
            &mut state.onboarding,
            &mut state.management_ops,
            &mut state.step_up,
            &mut owner_ctx,
            &stale_req,
        )
        .expect_err("stale expected_version must conflict");
        assert_eq!(stale_err.status, 409);
        assert_eq!(stale_err.code, "VERSION_CONFLICT");
        assert_eq!(state.management_ops.proofs["proof-owner-gamma-1"].state, "ACTIVE");
        assert_eq!(
            state.step_up.proofs["proof-owner-gamma-1"].state,
            StepUpProofStatus::Active
        );

        // 5. Authorized update with matching Step-Up proof & Cyrillic combining NFC sequence
        let ok_req = json!({
            "request_id": "req-upd-ok-1",
            "idempotency_key": "idem-upd-ok-1",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "intent": "COMMUNITY_HOME",
                "community_id": "comm-gamma",
                "description": "  Новыи\u{0306} центр сообщества GENEZIS  "
            },
            "security_references": { "proof_id": "proof-owner-gamma-1" }
        });
        let ok = handle_settings_update(
            &mut state.onboarding,
            &mut state.management_ops,
            &mut state.step_up,
            &mut owner_ctx,
            &ok_req,
        )
        .expect("authorized update succeeds");
        assert!(ok.mutated);
        assert_eq!(ok.envelope["result"]["locale"], "ru");
        assert_eq!(ok.envelope["result"]["version"], 2);
        assert_eq!(
            state.onboarding.communities["comm-gamma"].description,
            "Новый центр сообщества GENEZIS"
        );
        assert_eq!(state.onboarding.communities["comm-gamma"].version, 2);
        assert_eq!(state.onboarding.communities["comm-gamma"].updated_at_secs, now);
        assert_eq!(state.management_ops.proofs["proof-owner-gamma-1"].state, "CONSUMED");
        assert_eq!(
            state.step_up.proofs["proof-owner-gamma-1"].state,
            StepUpProofStatus::Bound
        );
        assert!(state.step_up.proofs["proof-owner-gamma-1"].bound_at.is_some());
        assert_eq!(
            state.step_up.proofs["proof-owner-gamma-1"]
                .mutation_receipt_id
                .as_deref(),
            Some("corr-s2-test")
        );
        assert_eq!(state.onboarding.grants, grants_before);
        assert_eq!(state.onboarding.commit_receipts.len(), 1);
        assert_eq!(state.onboarding.audit_events.len(), 1);
        assert_eq!(state.onboarding.events.len(), 1);

        // 6. Identical idempotency replay returns stored result without mutation or proof re-use error
        let replay = handle_settings_update(
            &mut state.onboarding,
            &mut state.management_ops,
            &mut state.step_up,
            &mut owner_ctx,
            &ok_req,
        )
        .expect("idempotent replay succeeds");
        assert!(!replay.mutated);
        assert_eq!(replay.envelope["result"]["version"], 2);
        assert_eq!(state.onboarding.commit_receipts.len(), 1);

        // 7. Same idempotency key with different payload -> 409 IDEMPOTENCY_CONFLICT
        let mismatch_req = json!({
            "request_id": "req-upd-mismatch",
            "idempotency_key": "idem-upd-ok-1",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "intent": "COMMUNITY_HOME",
                "community_id": "comm-gamma",
                "description": "Different description under same idempotency key"
            },
            "security_references": { "proof_id": "proof-owner-gamma-1" }
        });
        let mismatch_err = handle_settings_update(
            &mut state.onboarding,
            &mut state.management_ops,
            &mut state.step_up,
            &mut owner_ctx,
            &mismatch_req,
        )
        .expect_err("different payload with same idempotency key must conflict");
        assert_eq!(mismatch_err.status, 409);
        assert_eq!(mismatch_err.code, "IDEMPOTENCY_CONFLICT");

        // 8. Reusing consumed Step-Up proof on a new key & version 2 fails with 409 INVALID_STATE
        let reuse_proof_req = json!({
            "request_id": "req-upd-reuse-proof",
            "idempotency_key": "idem-upd-ok-2",
            "expected_version": 2,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "intent": "COMMUNITY_HOME",
                "community_id": "comm-gamma",
                "description": "Second edit attempting proof replay"
            },
            "security_references": { "proof_id": "proof-owner-gamma-1" }
        });
        let reuse_err = handle_settings_update(
            &mut state.onboarding,
            &mut state.management_ops,
            &mut state.step_up,
            &mut owner_ctx,
            &reuse_proof_req,
        )
        .expect_err("consumed proof replay must fail");
        assert_eq!(reuse_err.status, 409);
        assert_eq!(reuse_err.detail_code, "STEP_UP_PROOF_ALREADY_CONSUMED");
    }

    #[test]
    fn tenant_presentation_update_and_validation_guards() {
        let mut state = seeded_state();
        let now = DEV27_SEED_TS_SECS + 120;
        let mut owner_ctx = make_ctx("subj-dev25-owner", now);

        // HTML angle brackets rejected with 400 INVALID_REQUEST
        let html_req = json!({
            "request_id": "req-html",
            "idempotency_key": "idem-html",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "intent": "COMMUNITY_HOME",
                "community_id": "comm-alpha",
                "description": "<script>alert(1)</script>"
            }
        });
        let html_err = handle_settings_update(
            &mut state.onboarding,
            &mut state.management_ops,
            &mut state.step_up,
            &mut owner_ctx,
            &html_req,
        )
        .expect_err("HTML tags must be rejected");
        assert_eq!(html_err.status, 400);
        assert_eq!(html_err.detail_code, "DESCRIPTION_FORBIDDEN_CHARS");

        // DETECTOR_EXCEPTIONS returns 409 INVALID_STATE safely
        let det_req = json!({
            "request_id": "req-det",
            "idempotency_key": "idem-det",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "intent": "DETECTOR_EXCEPTIONS",
                "reason": "test"
            }
        });
        let det_err = handle_settings_update(
            &mut state.onboarding,
            &mut state.management_ops,
            &mut state.step_up,
            &mut owner_ctx,
            &det_req,
        )
        .expect_err("unsupported intent must fail safely");
        assert_eq!(det_err.status, 409);
        assert_eq!(det_err.code, "INVALID_STATE");

        // TENANT_PRESENTATION updates locale from ru -> en with tenant-bound Step-Up proof
        seed_step_up(
            &mut state.management_ops,
            &mut state.step_up,
            "proof-tenant-pres-1",
            "subj-dev25-owner",
            "proj-alpha",
            CMD_SETTINGS_UPDATE,
            "proj-alpha",
            now,
        );
        let pres_req = json!({
            "request_id": "req-pres-1",
            "idempotency_key": "idem-pres-1",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "intent": "TENANT_PRESENTATION",
                "locale": "en"
            },
            "security_references": { "proof_id": "proof-tenant-pres-1" }
        });
        let pres_ok = handle_settings_update(
            &mut state.onboarding,
            &mut state.management_ops,
            &mut state.step_up,
            &mut owner_ctx,
            &pres_req,
        )
        .expect("tenant presentation update succeeds");
        assert!(pres_ok.mutated);
        assert_eq!(pres_ok.envelope["result"]["locale"], "en");
        assert_eq!(pres_ok.envelope["result"]["version"], 2);
        assert_eq!(state.onboarding.tenant_presentation["proj-alpha"].locale, "en");
        assert_eq!(state.onboarding.tenant_presentation["proj-alpha"].version, 2);
        assert_eq!(
            state.step_up.proofs["proof-tenant-pres-1"].state,
            StepUpProofStatus::Bound
        );
    }
}
