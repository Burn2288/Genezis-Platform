//! DEV-33 Wave 2 (S2 ownership): `FC-MOD-SIGNALS` -- `CR-08.moderation.signals.read.v1`
//! and `CR-08.moderation.signal.record.v1` (strictly separating `TELEGRAM_BOT_FLAG`,
//! `CONFIRMED_VIOLATION`, `SUSPICION`, and `UNKNOWN_OBSERVATION`, rejecting prohibited
//! weak bases `NAME_SCRIPT_ONLY | LANGUAGE_ONLY | SILENCE_ONLY | MISSING_MEMBERSHIP_ROW`
//! paired with confirmed/bot proofs).
//!
//! Security & architectural invariants:
//! - Strictly rejects `BOOTSTRAP_RESTRICTED` sessions (`403 FORBIDDEN`) and blank subjects
//!   (`401 UNAUTHENTICATED`).
//! - Role-free capability authorization via `authz::require_moderation_capability`
//!   (`ModerationSignalsRead` / `ModerationRestrict`); foreign tenants and cross-tenant
//!   resources fail closed with `404 NOT_FOUND`.
//! - Prohibited non-evidentiary bases (`NAME_SCRIPT_ONLY`, `LANGUAGE_ONLY`, `SILENCE_ONLY`,
//!   `MISSING_MEMBERSHIP_ROW`) MUST NEVER prove a bot or violation (`400 INVALID_SIGNAL_EVIDENCE_BASIS`).
//! - `SUSPICION` and `UNKNOWN_OBSERVATION` NEVER produce `violation_proved=true` or `bot_proved=true`.
//! - Uses caller-supplied UTC `ctx.now_secs` only; zero ambient wall-clock calls.
//! - Strictly ASCII English strings across all responses, audit summaries, and fixtures.
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains, zero reserved `gen` identifiers).

use super::{
    ModerationContext, ModerationError, ModerationOutcome, ModerationSecurityReferencesInput,
    ModerationWireScope, authz, check_idempotency, ensure_not_bootstrap, format_utc_rfc3339,
    fresh_id, parse_rfc3339_utc_z, record_commit_receipt, sha256_payload_hex, store_idempotency,
    wrap_ok,
};
use super::model::{
    MAX_MODERATION_TEXT_LEN, ModerationAuditEntry, ModerationCapability, ModerationSignalKind,
    ModerationSignalRecord, ModerationState, SignalEvidenceBasis, is_valid_opaque_id,
};
use crate::{
    authority::model::AuthorityState,
    core_ops::entry::model::{EntryControlState, RESOURCE_ALPHA_PRIMARY},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;

const CMD_SIGNAL_RECORD: &str = "CR-08.moderation.signal.record.v1";

// ============================================================================
// Strict Wire Deserializers (`deny_unknown_fields`)
// ============================================================================

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireSignalsReadInput {
    #[serde(default)]
    resource_id: Option<String>,
    #[serde(default)]
    subject_id: Option<String>,
    #[serde(default)]
    kind: Option<ModerationSignalKind>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireSignalsReadRequest {
    request_id: String,
    scope: ModerationWireScope,
    #[serde(default)]
    input: Option<WireSignalsReadInput>,
    #[serde(default)]
    security_references: Option<ModerationSecurityReferencesInput>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireSignalRecordInput {
    resource_id: String,
    subject_id: String,
    kind: ModerationSignalKind,
    provenance: String,
    evidence_basis: SignalEvidenceBasis,
    source_event_id: String,
    observed_at: String,
    watermark_at: String,
    #[serde(default)]
    telegram_is_bot: Option<bool>,
    summary: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireSignalRecordRequest {
    request_id: String,
    scope: ModerationWireScope,
    input: WireSignalRecordInput,
    #[serde(default)]
    idempotency_key: Option<String>,
    #[serde(default)]
    expected_version: Option<u64>,
    #[serde(default)]
    security_references: Option<ModerationSecurityReferencesInput>,
}

// ============================================================================
// Validation & Serialization Helpers
// ============================================================================

fn validate_security_references(
    sec_refs: Option<&ModerationSecurityReferencesInput>,
) -> Result<(), ModerationError> {
    let Some(refs) = sec_refs else {
        return Ok(());
    };
    if let Some(ref pid) = refs.proof_id {
        if !is_valid_opaque_id(pid) {
            return Err(ModerationError::invalid_request_field(
                "PROOF_ID_INVALID",
                "security_references.proof_id",
                "FORMAT",
            ));
        }
    }
    if let Some(ref jit) = refs.jit_id {
        if !is_valid_opaque_id(jit) {
            return Err(ModerationError::invalid_request_field(
                "JIT_ID_INVALID",
                "security_references.jit_id",
                "FORMAT",
            ));
        }
    }
    if let Some(ref ids) = refs.approval_ids {
        if ids.is_empty() || ids.len() > 2 {
            return Err(ModerationError::invalid_request_field(
                "APPROVAL_IDS_INVALID",
                "security_references.approval_ids",
                "RANGE",
            ));
        }
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        for id in ids {
            if !is_valid_opaque_id(id) || !seen.insert(id.as_str()) {
                return Err(ModerationError::invalid_request_field(
                    "APPROVAL_IDS_INVALID",
                    "security_references.approval_ids",
                    "FORMAT",
                ));
            }
        }
    }
    Ok(())
}

fn validate_signal_text(
    raw: &str,
    field: &'static str,
    detail_range: &'static str,
    detail_format: &'static str,
) -> Result<String, ModerationError> {
    let trimmed = raw.trim();
    let count = trimmed.chars().count();
    if count == 0 || count > MAX_MODERATION_TEXT_LEN {
        return Err(ModerationError::invalid_request_field(
            detail_range,
            field,
            "RANGE",
        ));
    }
    if trimmed.chars().any(char::is_control) || trimmed.contains('<') || trimmed.contains('>') {
        return Err(ModerationError::invalid_request_field(
            detail_format,
            field,
            "FORMAT",
        ));
    }
    Ok(trimmed.to_owned())
}

fn serialize_signal(rec: &ModerationSignalRecord) -> Value {
    json!({
        "signal_id": rec.id,
        "version": rec.version,
        "resource_id": rec.resource_id,
        "subject_id": rec.subject_id,
        "kind": rec.kind.as_str(),
        "provenance": rec.provenance,
        "evidence_basis": rec.evidence_basis.as_str(),
        "source_event_id": rec.source_event_id,
        "observed_at": format_utc_rfc3339(rec.observed_at_secs),
        "watermark_at": format_utc_rfc3339(rec.watermark_at_secs),
        "telegram_is_bot": rec.telegram_is_bot,
        "violation_proved": rec.violation_proved,
        "bot_proved": rec.bot_proved,
        "summary": rec.summary,
    })
}

fn resolve_default_resource_id(entry: &EntryControlState, tenant_id: &str) -> String {
    if tenant_id == "proj-alpha" {
        if let Some(meta) = entry.resource_meta.get(RESOURCE_ALPHA_PRIMARY) {
            if meta.tenant_id == tenant_id {
                return RESOURCE_ALPHA_PRIMARY.to_owned();
            }
        }
    }
    for (rid, meta) in &entry.resource_meta {
        if meta.tenant_id == tenant_id {
            return rid.clone();
        }
    }
    if tenant_id == "proj-alpha" {
        RESOURCE_ALPHA_PRIMARY.to_owned()
    } else {
        String::new()
    }
}

// ============================================================================
// Public Contract Entrypoints
// ============================================================================

/// Handles `CR-08.moderation.signals.read.v1` (`moderation.signals.read`).
pub fn handle_signals_read(
    authority: &AuthorityState,
    entry: &EntryControlState,
    moderation: &ModerationState,
    ctx: &ModerationContext<'_>,
    req_val: &Value,
) -> Result<ModerationOutcome, ModerationError> {
    ensure_not_bootstrap(ctx)?;
    if ctx.subject_id.is_empty() {
        return Err(ModerationError::unauthenticated("SUBJECT_REQUIRED"));
    }

    let req = serde_json::from_value::<WireSignalsReadRequest>(req_val.clone())
        .map_err(|_| ModerationError::invalid_request("SIGNALS_READ_SCHEMA_INVALID"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(ModerationError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }

    let (tenant_id, scope_res_id) = req.scope.require_tenant_scope()?;
    validate_security_references(req.security_references.as_ref())?;

    let input = req.input.unwrap_or_default();
    if let Some(ref rid) = input.resource_id {
        if !is_valid_opaque_id(rid) {
            return Err(ModerationError::invalid_request_field(
                "RESOURCE_ID_INVALID",
                "input.resource_id",
                "FORMAT",
            ));
        }
        if let Some(ref srid) = scope_res_id {
            if srid != rid {
                return Err(ModerationError::invalid_request_field(
                    "SCOPE_RESOURCE_MISMATCH",
                    "input.resource_id",
                    "FORMAT",
                ));
            }
        }
    }
    if let Some(ref sid) = input.subject_id {
        if !is_valid_opaque_id(sid) {
            return Err(ModerationError::invalid_request_field(
                "SUBJECT_ID_INVALID",
                "input.subject_id",
                "FORMAT",
            ));
        }
    }

    authz::require_moderation_capability(
        authority,
        moderation,
        &tenant_id,
        ctx.subject_id,
        ModerationCapability::ModerationSignalsRead,
        ctx.now_secs,
    )?;

    let explicit_rid = input.resource_id.or(scope_res_id);
    let resolved_resource_id = match explicit_rid {
        Some(rid) => {
            let Some(meta) = entry.resource_meta.get(&rid) else {
                return Err(ModerationError::not_found("RESOURCE_NOT_FOUND"));
            };
            if meta.tenant_id != tenant_id {
                return Err(ModerationError::not_found("RESOURCE_NOT_FOUND"));
            }
            rid
        }
        None => resolve_default_resource_id(entry, &tenant_id),
    };

    let mut matching: Vec<&ModerationSignalRecord> = moderation
        .signals
        .values()
        .filter(|sig| {
            if sig.tenant_id != tenant_id || sig.resource_id != resolved_resource_id {
                return false;
            }
            if let Some(ref filter_sid) = input.subject_id {
                if sig.subject_id != *filter_sid {
                    return false;
                }
            }
            if let Some(filter_kind) = input.kind {
                if sig.kind != filter_kind {
                    return false;
                }
            }
            true
        })
        .collect();
    matching.sort_by(|a, b| a.id.cmp(&b.id));

    let signals: Vec<Value> = matching.into_iter().map(serialize_signal).collect();

    Ok(ModerationOutcome::read_only(wrap_ok(
        &req.request_id,
        json!({
            "resource_id": resolved_resource_id,
            "signals": signals,
        }),
        ctx.correlation_id,
    )))
}

/// Handles `CR-08.moderation.signal.record.v1` (`moderation.restrict`, CAS + idempotency).
pub fn handle_signal_record(
    authority: &AuthorityState,
    entry: &EntryControlState,
    moderation: &mut ModerationState,
    ctx: &ModerationContext<'_>,
    req_val: &Value,
) -> Result<ModerationOutcome, ModerationError> {
    ensure_not_bootstrap(ctx)?;
    if ctx.subject_id.is_empty() {
        return Err(ModerationError::unauthenticated("SUBJECT_REQUIRED"));
    }

    let req = serde_json::from_value::<WireSignalRecordRequest>(req_val.clone())
        .map_err(|_| ModerationError::invalid_request("SIGNAL_RECORD_SCHEMA_INVALID"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(ModerationError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }

    let effective_idem_key = req
        .idempotency_key
        .as_deref()
        .or(ctx.idempotency_key)
        .ok_or_else(|| {
            ModerationError::invalid_request_field(
                "IDEMPOTENCY_KEY_REQUIRED",
                "idempotency_key",
                "REQUIRED",
            )
        })?;
    if !is_valid_opaque_id(effective_idem_key) {
        return Err(ModerationError::invalid_request_field(
            "IDEMPOTENCY_KEY_INVALID",
            "idempotency_key",
            "FORMAT",
        ));
    }

    let effective_expected_version = req
        .expected_version
        .or(ctx.expected_version)
        .ok_or_else(|| {
            ModerationError::invalid_request_field(
                "EXPECTED_VERSION_REQUIRED",
                "expected_version",
                "REQUIRED",
            )
        })?;
    if effective_expected_version < 1 {
        return Err(ModerationError::invalid_request_field(
            "EXPECTED_VERSION_RANGE",
            "expected_version",
            "RANGE",
        ));
    }

    let (tenant_id, scope_res_id) = req.scope.require_tenant_scope()?;
    validate_security_references(req.security_references.as_ref())?;

    if !is_valid_opaque_id(&req.input.resource_id) {
        return Err(ModerationError::invalid_request_field(
            "RESOURCE_ID_INVALID",
            "input.resource_id",
            "FORMAT",
        ));
    }
    if let Some(ref srid) = scope_res_id {
        if *srid != req.input.resource_id {
            return Err(ModerationError::invalid_request_field(
                "SCOPE_RESOURCE_MISMATCH",
                "input.resource_id",
                "FORMAT",
            ));
        }
    }
    if !is_valid_opaque_id(&req.input.subject_id) {
        return Err(ModerationError::invalid_request_field(
            "SUBJECT_ID_INVALID",
            "input.subject_id",
            "FORMAT",
        ));
    }

    authz::require_moderation_capability(
        authority,
        moderation,
        &tenant_id,
        ctx.subject_id,
        ModerationCapability::ModerationRestrict,
        ctx.now_secs,
    )?;

    let Some(meta) = entry.resource_meta.get(&req.input.resource_id) else {
        return Err(ModerationError::not_found("RESOURCE_NOT_FOUND"));
    };
    if meta.tenant_id != tenant_id {
        return Err(ModerationError::not_found("RESOURCE_NOT_FOUND"));
    }

    let observed_at_secs = parse_rfc3339_utc_z(&req.input.observed_at).map_err(|_| {
        ModerationError::invalid_request_field("OBSERVED_AT_INVALID", "input.observed_at", "FORMAT")
    })?;
    let watermark_at_secs = parse_rfc3339_utc_z(&req.input.watermark_at).map_err(|_| {
        ModerationError::invalid_request_field(
            "WATERMARK_AT_INVALID",
            "input.watermark_at",
            "FORMAT",
        )
    })?;

    let provenance = validate_signal_text(
        &req.input.provenance,
        "input.provenance",
        "PROVENANCE_RANGE",
        "PROVENANCE_FORMAT",
    )?;
    let source_event_id = validate_signal_text(
        &req.input.source_event_id,
        "input.source_event_id",
        "SOURCE_EVENT_ID_RANGE",
        "SOURCE_EVENT_ID_FORMAT",
    )?;
    let summary = validate_signal_text(
        &req.input.summary,
        "input.summary",
        "SUMMARY_RANGE",
        "SUMMARY_FORMAT",
    )?;

    // CRITICAL FC-MOD-SIGNALS INVARIANTS:
    // Name script, language, silence, or missing membership rows MUST NEVER prove a violation or bot.
    if req.input.evidence_basis.is_prohibited_proof_basis()
        && (req.input.kind == ModerationSignalKind::ConfirmedViolation
            || req.input.kind == ModerationSignalKind::TelegramBotFlag
            || req.input.telegram_is_bot == Some(true))
    {
        return Err(ModerationError::invalid_request_field(
            "INVALID_SIGNAL_EVIDENCE_BASIS",
            "input.evidence_basis",
            "FORMAT",
        ));
    }

    if req.input.kind == ModerationSignalKind::TelegramBotFlag
        && req.input.telegram_is_bot != Some(true)
    {
        return Err(ModerationError::invalid_request_field(
            "INVALID_TELEGRAM_BOT_FLAG",
            "input.telegram_is_bot",
            "FORMAT",
        ));
    }

    if req.input.kind != ModerationSignalKind::TelegramBotFlag
        && req.input.telegram_is_bot == Some(true)
    {
        return Err(ModerationError::invalid_request_field(
            "INVALID_TELEGRAM_BOT_FLAG",
            "input.telegram_is_bot",
            "FORMAT",
        ));
    }

    let telegram_is_bot = req.input.kind == ModerationSignalKind::TelegramBotFlag;
    let bot_proved = req.input.kind == ModerationSignalKind::TelegramBotFlag
        && req.input.evidence_basis == SignalEvidenceBasis::TelegramIsBotTrue;
    let violation_proved = req.input.kind == ModerationSignalKind::ConfirmedViolation
        && !req.input.evidence_basis.is_prohibited_proof_basis();

    // Pre-CAS idempotency check: identical replay returns stored receipt cleanly.
    let idem_payload = json!({
        "tenant_id": tenant_id,
        "resource_id": req.input.resource_id,
        "subject_id": req.input.subject_id,
        "kind": req.input.kind.as_str(),
        "provenance": provenance,
        "evidence_basis": req.input.evidence_basis.as_str(),
        "source_event_id": source_event_id,
        "observed_at_secs": observed_at_secs,
        "watermark_at_secs": watermark_at_secs,
        "telegram_is_bot": telegram_is_bot,
        "summary": summary,
        "expected_version": effective_expected_version,
    });
    let payload_sha256 = sha256_payload_hex(CMD_SIGNAL_RECORD, &idem_payload);
    if let Some(stored) = check_idempotency(
        moderation,
        CMD_SIGNAL_RECORD,
        ctx.subject_id,
        effective_idem_key,
        &payload_sha256,
    )? {
        return Ok(ModerationOutcome::read_only(wrap_ok(
            &req.request_id,
            stored,
            ctx.correlation_id,
        )));
    }

    // Optimistic concurrency (CAS) check against aggregate moderation.version.
    if effective_expected_version != moderation.version {
        return Err(ModerationError::version_conflict(
            "MODERATION_VERSION_CONFLICT",
        ));
    }

    let community_id = entry
        .policies
        .get(&req.input.resource_id)
        .filter(|p| p.tenant_id == tenant_id)
        .map(|p| p.community_id.clone())
        .or_else(|| meta.community_id.clone())
        .unwrap_or_else(|| {
            if tenant_id == "proj-alpha" {
                "comm-alpha".to_owned()
            } else if tenant_id == "proj-beta" {
                "comm-beta".to_owned()
            } else {
                format!("comm-{tenant_id}")
            }
        });

    moderation.version = moderation.version.saturating_add(1);
    let new_version = moderation.version;
    let signal_id = fresh_id(moderation, "sig-mod");

    let record = ModerationSignalRecord {
        id: signal_id.clone(),
        version: 1,
        created_at_secs: ctx.now_secs,
        updated_at_secs: ctx.now_secs,
        tenant_id: tenant_id.clone(),
        community_id,
        resource_id: req.input.resource_id.clone(),
        subject_id: req.input.subject_id.clone(),
        kind: req.input.kind,
        provenance,
        evidence_basis: req.input.evidence_basis,
        source_event_id,
        observed_at_secs,
        watermark_at_secs,
        telegram_is_bot,
        violation_proved,
        bot_proved,
        summary,
    };
    let signal_wire = serialize_signal(&record);
    moderation.signals.insert(signal_id.clone(), record);

    let audit_id = fresh_id(moderation, "aud-mod");
    moderation.audit_log.push(ModerationAuditEntry {
        id: audit_id,
        at_secs: ctx.now_secs,
        tenant_id: tenant_id.clone(),
        resource_id: req.input.resource_id,
        actor_id: ctx.subject_id.to_owned(),
        subject_id: req.input.subject_id,
        command_id: CMD_SIGNAL_RECORD.to_owned(),
        target_id: signal_id.clone(),
        outcome_state: req.input.kind.as_str().to_owned(),
        summary: format!(
            "Recorded {} signal ({})",
            req.input.kind.as_str(),
            req.input.evidence_basis.as_str()
        ),
    });

    let _receipt_id = record_commit_receipt(
        moderation,
        CMD_SIGNAL_RECORD,
        ctx,
        &tenant_id,
        &signal_id,
        new_version,
    );

    let result = json!({
        "signal": signal_wire,
        "version": new_version,
    });

    store_idempotency(
        moderation,
        CMD_SIGNAL_RECORD,
        ctx.subject_id,
        effective_idem_key,
        payload_sha256,
        result.clone(),
        ctx.now_secs,
    );

    Ok(ModerationOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core_ops::{
            browser_session::ensure_synthetic_dev25_fixtures,
            entry::model::RESOURCE_BETA_PRIMARY,
            moderation::model::{
                DEV33_SEED_TS_SECS, SEED_SIGNAL_BOT_1, SEED_SIGNAL_SUSP_1, SEED_SIGNAL_UNK_1,
                SEED_SIGNAL_VIOL_1, SUBJECT_SPAMMER, SUBJECT_SUSPECT,
            },
        },
        mfa::MfaState,
    };

    fn seeded_mfa() -> MfaState {
        let mut state = MfaState::default();
        let _ = ensure_synthetic_dev25_fixtures(&mut state);
        state
    }

    fn make_ctx(subject_id: &'static str, now_secs: i64) -> ModerationContext<'static> {
        ModerationContext {
            subject_id,
            session_id: "sess-s2-dev33",
            session_purpose: "STANDARD",
            session_expires_at_secs: now_secs + 900,
            audience_bot_id: "bot-dev25-alpha",
            locale: "en",
            correlation_id: "corr-s2-dev33",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }

    #[test]
    fn signals_read_returns_filtered_signals_and_enforces_tenant_and_capability_isolation() {
        let state = seeded_mfa();
        let now = DEV33_SEED_TS_SECS + 30;
        let mod_ctx = make_ctx("subj-dev25-mod", now);

        // 1. Default read returns all 4 seeded signals on res-alpha-1 sorted by signal_id.
        let read_all = json!({
            "request_id": "req-sig-read-all",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" }
        });
        let out = handle_signals_read(
            &state.authority,
            &state.entry,
            &state.moderation,
            &mod_ctx,
            &read_all,
        )
        .expect("mod reads all seeded signals");
        assert!(!out.mutated);
        assert_eq!(out.envelope["result"]["resource_id"], RESOURCE_ALPHA_PRIMARY);
        let arr = out.envelope["result"]["signals"]
            .as_array()
            .expect("signals array");
        assert_eq!(arr.len(), 4);
        let ids: Vec<&str> = arr
            .iter()
            .filter_map(|item| item["signal_id"].as_str())
            .collect();
        assert_eq!(
            ids,
            vec![
                SEED_SIGNAL_BOT_1,
                SEED_SIGNAL_SUSP_1,
                SEED_SIGNAL_UNK_1,
                SEED_SIGNAL_VIOL_1,
            ]
        );
        assert_eq!(arr[0].as_object().expect("signal obj").len(), 14);

        // 2. Filtered read by subject_id and kind returns exact matching signal.
        let read_filtered = json!({
            "request_id": "req-sig-read-filt",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "subject_id": SUBJECT_SPAMMER,
                "kind": "CONFIRMED_VIOLATION"
            }
        });
        let filt_out = handle_signals_read(
            &state.authority,
            &state.entry,
            &state.moderation,
            &mod_ctx,
            &read_filtered,
        )
        .expect("filtered read succeeds");
        let filt_arr = filt_out.envelope["result"]["signals"]
            .as_array()
            .expect("filtered array");
        assert_eq!(filt_arr.len(), 1);
        assert_eq!(filt_arr[0]["signal_id"], SEED_SIGNAL_VIOL_1);
        assert_eq!(filt_arr[0]["violation_proved"], true);
        assert_eq!(filt_arr[0]["bot_proved"], false);

        // 3. Member without ModerationSignalsRead -> 403 FORBIDDEN.
        let member_ctx = make_ctx("subj-dev25-member", now);
        let mem_err = handle_signals_read(
            &state.authority,
            &state.entry,
            &state.moderation,
            &member_ctx,
            &read_all,
        )
        .expect_err("member cannot read moderation signals");
        assert_eq!(mem_err.status, 403);
        assert_eq!(mem_err.code, "FORBIDDEN");

        // 4. Foreign tenant owner probing proj-alpha -> 404 NOT_FOUND.
        let foreign_ctx = make_ctx("subj-dev25-foreign", now);
        let foreign_err = handle_signals_read(
            &state.authority,
            &state.entry,
            &state.moderation,
            &foreign_ctx,
            &read_all,
        )
        .expect_err("foreign tenant must be isolated with 404");
        assert_eq!(foreign_err.status, 404);
        assert_eq!(foreign_err.code, "NOT_FOUND");

        // 5. Cross-tenant resource probe (res-beta-1 under proj-alpha) -> 404 NOT_FOUND.
        let cross_res = json!({
            "request_id": "req-sig-cross-res",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "resource_id": RESOURCE_BETA_PRIMARY }
        });
        let cross_err = handle_signals_read(
            &state.authority,
            &state.entry,
            &state.moderation,
            &mod_ctx,
            &cross_res,
        )
        .expect_err("foreign resource must return 404");
        assert_eq!(cross_err.status, 404);
        assert_eq!(cross_err.code, "NOT_FOUND");
    }

    #[test]
    fn signal_record_rejects_prohibited_proof_bases_and_invalid_bot_flag() {
        let mut state = seeded_mfa();
        let now = DEV33_SEED_TS_SECS + 60;
        let owner_ctx = make_ctx("subj-dev25-owner", now);
        let observed_at = format_utc_rfc3339(now - 10);
        let watermark_at = format_utc_rfc3339(now);

        let prohibited_bases = [
            "NAME_SCRIPT_ONLY",
            "LANGUAGE_ONLY",
            "SILENCE_ONLY",
            "MISSING_MEMBERSHIP_ROW",
        ];

        for (idx, basis) in prohibited_bases.iter().enumerate() {
            // Prohibited basis + CONFIRMED_VIOLATION -> 400 INVALID_SIGNAL_EVIDENCE_BASIS
            let viol_req = json!({
                "request_id": format!("req-prohib-viol-{idx}"),
                "idempotency_key": format!("idem-prohib-viol-{idx}"),
                "expected_version": 1,
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "subject_id": SUBJECT_SUSPECT,
                    "kind": "CONFIRMED_VIOLATION",
                    "provenance": "heuristic.check.v1",
                    "evidence_basis": basis,
                    "source_event_id": format!("evt-prohib-viol-{idx}"),
                    "observed_at": observed_at,
                    "watermark_at": watermark_at,
                    "summary": "Attempted violation proof from prohibited weak basis"
                }
            });
            let viol_err = handle_signal_record(
                &state.authority,
                &state.entry,
                &mut state.moderation,
                &owner_ctx,
                &viol_req,
            )
            .expect_err("prohibited basis must fail with CONFIRMED_VIOLATION");
            assert_eq!(viol_err.status, 400);
            assert_eq!(viol_err.detail_code, "INVALID_SIGNAL_EVIDENCE_BASIS");

            // Prohibited basis + TELEGRAM_BOT_FLAG -> 400 INVALID_SIGNAL_EVIDENCE_BASIS
            let bot_req = json!({
                "request_id": format!("req-prohib-bot-{idx}"),
                "idempotency_key": format!("idem-prohib-bot-{idx}"),
                "expected_version": 1,
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "subject_id": SUBJECT_SUSPECT,
                    "kind": "TELEGRAM_BOT_FLAG",
                    "provenance": "heuristic.bot.v1",
                    "evidence_basis": basis,
                    "source_event_id": format!("evt-prohib-bot-{idx}"),
                    "observed_at": observed_at,
                    "watermark_at": watermark_at,
                    "telegram_is_bot": true,
                    "summary": "Attempted bot flag from prohibited weak basis"
                }
            });
            let bot_err = handle_signal_record(
                &state.authority,
                &state.entry,
                &mut state.moderation,
                &owner_ctx,
                &bot_req,
            )
            .expect_err("prohibited basis must fail with TELEGRAM_BOT_FLAG");
            assert_eq!(bot_err.status, 400);
            assert_eq!(bot_err.detail_code, "INVALID_SIGNAL_EVIDENCE_BASIS");
        }

        // TELEGRAM_BOT_FLAG without telegram_is_bot=true -> 400 INVALID_TELEGRAM_BOT_FLAG
        let missing_bot_flag = json!({
            "request_id": "req-bot-flag-false",
            "idempotency_key": "idem-bot-flag-false",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "subject_id": SUBJECT_SUSPECT,
                "kind": "TELEGRAM_BOT_FLAG",
                "provenance": "telegram.getChatMember",
                "evidence_basis": "TELEGRAM_IS_BOT_TRUE",
                "source_event_id": "evt-bot-flag-false",
                "observed_at": observed_at,
                "watermark_at": watermark_at,
                "telegram_is_bot": false,
                "summary": "Bot flag missing telegram_is_bot=true"
            }
        });
        let flag_err = handle_signal_record(
            &state.authority,
            &state.entry,
            &mut state.moderation,
            &owner_ctx,
            &missing_bot_flag,
        )
        .expect_err("TELEGRAM_BOT_FLAG requires telegram_is_bot=true");
        assert_eq!(flag_err.status, 400);
        assert_eq!(flag_err.detail_code, "INVALID_TELEGRAM_BOT_FLAG");

        // Non-TELEGRAM_BOT_FLAG with telegram_is_bot=true -> 400 INVALID_TELEGRAM_BOT_FLAG
        let wrong_kind_bot_flag = json!({
            "request_id": "req-susp-bot-true",
            "idempotency_key": "idem-susp-bot-true",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "subject_id": SUBJECT_SUSPECT,
                "kind": "SUSPICION",
                "provenance": "detector.heuristic.v1",
                "evidence_basis": "HEURISTIC_PATTERN",
                "source_event_id": "evt-susp-bot-true",
                "observed_at": observed_at,
                "watermark_at": watermark_at,
                "telegram_is_bot": true,
                "summary": "Suspicion must never carry telegram_is_bot=true"
            }
        });
        let wrong_flag_err = handle_signal_record(
            &state.authority,
            &state.entry,
            &mut state.moderation,
            &owner_ctx,
            &wrong_kind_bot_flag,
        )
        .expect_err("non-bot signal must reject telegram_is_bot=true");
        assert_eq!(wrong_flag_err.status, 400);
        assert_eq!(wrong_flag_err.detail_code, "INVALID_TELEGRAM_BOT_FLAG");

        // Aggregate version remains untouched at 1 after all rejected writes.
        assert_eq!(state.moderation.version, 1);
    }

    #[test]
    fn signal_record_allows_suspicion_with_silence_only_unproved_and_enforces_cas_idempotency_and_rbac() {
        let mut state = seeded_mfa();
        let now = DEV33_SEED_TS_SECS + 90;
        let owner_ctx = make_ctx("subj-dev25-owner", now);
        let observed_at = format_utc_rfc3339(now - 5);
        let watermark_at = format_utc_rfc3339(now);

        // 1. SUSPICION with SILENCE_ONLY is allowed, and strictly sets violation_proved=false, bot_proved=false.
        let susp_req = json!({
            "request_id": "req-susp-silence-1",
            "idempotency_key": "idem-susp-silence-1",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "subject_id": SUBJECT_SUSPECT,
                "kind": "SUSPICION",
                "provenance": "moderator.observation.v1",
                "evidence_basis": "SILENCE_ONLY",
                "source_event_id": "evt-susp-silence-1",
                "observed_at": observed_at,
                "watermark_at": watermark_at,
                "summary": "Account has been quiet; observation recorded without proving violation"
            }
        });
        let out = handle_signal_record(
            &state.authority,
            &state.entry,
            &mut state.moderation,
            &owner_ctx,
            &susp_req,
        )
        .expect("SUSPICION with SILENCE_ONLY succeeds");
        assert!(out.mutated);
        assert_eq!(out.envelope["result"]["version"], 2);
        assert_eq!(state.moderation.version, 2);
        let sig = &out.envelope["result"]["signal"];
        assert_eq!(sig["kind"], "SUSPICION");
        assert_eq!(sig["evidence_basis"], "SILENCE_ONLY");
        assert_eq!(sig["telegram_is_bot"], false);
        assert_eq!(sig["violation_proved"], false);
        assert_eq!(sig["bot_proved"], false);
        let sig_id = sig["signal_id"].as_str().expect("signal_id").to_owned();
        assert!(state.moderation.signals.contains_key(&sig_id));
        assert!(
            state
                .moderation
                .audit_log
                .iter()
                .any(|entry| entry.target_id == sig_id && entry.command_id == CMD_SIGNAL_RECORD)
        );

        // 2. Idempotent replay with same key & payload returns stored receipt (even though version is now 2).
        let replay = handle_signal_record(
            &state.authority,
            &state.entry,
            &mut state.moderation,
            &owner_ctx,
            &susp_req,
        )
        .expect("idempotent replay succeeds");
        assert!(!replay.mutated);
        assert_eq!(replay.envelope["result"]["signal"]["signal_id"], sig_id);
        assert_eq!(replay.envelope["result"]["version"], 2);

        // 3. Same idempotency_key with changed payload -> 409 IDEMPOTENCY_CONFLICT.
        let conflict_req = json!({
            "request_id": "req-susp-silence-conflict",
            "idempotency_key": "idem-susp-silence-1",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "subject_id": SUBJECT_SUSPECT,
                "kind": "SUSPICION",
                "provenance": "moderator.observation.v1",
                "evidence_basis": "SILENCE_ONLY",
                "source_event_id": "evt-susp-silence-different",
                "observed_at": observed_at,
                "watermark_at": watermark_at,
                "summary": "Different payload under reused idempotency key"
            }
        });
        let conflict_err = handle_signal_record(
            &state.authority,
            &state.entry,
            &mut state.moderation,
            &owner_ctx,
            &conflict_req,
        )
        .expect_err("mismatched idempotency payload must return 409");
        assert_eq!(conflict_err.status, 409);
        assert_eq!(conflict_err.code, "IDEMPOTENCY_CONFLICT");

        // 4. Stale expected_version (1 != current 2) -> 409 VERSION_CONFLICT.
        let stale_cas_req = json!({
            "request_id": "req-stale-cas",
            "idempotency_key": "idem-stale-cas",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "subject_id": SUBJECT_SUSPECT,
                "kind": "UNKNOWN_OBSERVATION",
                "provenance": "telegram.event_stream.gap",
                "evidence_basis": "INCOMPLETE_EVENT_LOG",
                "source_event_id": "evt-stale-cas",
                "observed_at": observed_at,
                "watermark_at": watermark_at,
                "summary": "Observation gap with stale version"
            }
        });
        let cas_err = handle_signal_record(
            &state.authority,
            &state.entry,
            &mut state.moderation,
            &owner_ctx,
            &stale_cas_req,
        )
        .expect_err("stale CAS version must fail with 409");
        assert_eq!(cas_err.status, 409);
        assert_eq!(cas_err.code, "VERSION_CONFLICT");

        // 5. Member without ModerationRestrict -> 403 FORBIDDEN; foreign tenant -> 404 NOT_FOUND.
        let member_ctx = make_ctx("subj-dev25-member", now);
        let mem_err = handle_signal_record(
            &state.authority,
            &state.entry,
            &mut state.moderation,
            &member_ctx,
            &stale_cas_req,
        )
        .expect_err("member cannot record moderation signal");
        assert_eq!(mem_err.status, 403);
        assert_eq!(mem_err.code, "FORBIDDEN");

        let foreign_ctx = make_ctx("subj-dev25-foreign", now);
        let foreign_err = handle_signal_record(
            &state.authority,
            &state.entry,
            &mut state.moderation,
            &foreign_ctx,
            &stale_cas_req,
        )
        .expect_err("foreign tenant must be isolated with 404");
        assert_eq!(foreign_err.status, 404);
        assert_eq!(foreign_err.code, "NOT_FOUND");
    }
}
