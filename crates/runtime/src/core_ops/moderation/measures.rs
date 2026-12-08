//! DEV-33 Wave 2 (S5 ownership): `FC-MOD-MANUAL` -- `CR-08.moderation.external.set.v1`
//! (managing `ExternalRestrictionFact` readbacks with CAS + idempotency) and
//! `record_entry_restriction_audit` post-commit audit hook for unmodified Frozen D2
//! `CR-08.restriction.{apply,lift}.v1` in `entry/flexible.rs`.
//!
//! Security & architectural invariants:
//! - Strictly fail-closed: rejects `BOOTSTRAP_RESTRICTED` (`403`), foreign tenants (`404`),
//!   and callers lacking explicit `ModerationCapability::ModerationRestrict` (`403`).
//! - Pre-CAS idempotency check (`check_idempotency` / `store_idempotency`) and optimistic
//!   concurrency against `moderation.version` (`409 MODERATION_VERSION_CONFLICT`).
//! - Strictly ASCII English audit/status strings so EN locale renders zero Cyrillic.
//! - Uses caller-supplied UTC `ctx.now_secs` / `now_secs` only; zero ambient clock calls.
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains, zero reserved `gen` identifiers).

use super::{
    ModerationContext, ModerationError, ModerationOutcome, ModerationSecurityReferencesInput,
    ModerationWireScope, authz, check_idempotency, ensure_not_bootstrap, format_utc_rfc3339,
    fresh_id, record_commit_receipt, sha256_payload_hex, store_idempotency, wrap_ok,
    model::{
        ExternalReadbackState, ExternalRestrictionFact, MAX_MODERATION_TEXT_LEN,
        ModerationAuditEntry, ModerationCapability, ModerationState, is_valid_opaque_id,
    },
};
use crate::{authority::model::AuthorityState, core_ops::entry::model::EntryControlState};
use serde::Deserialize;
use serde_json::{Value, json};

const CMD_EXTERNAL_SET: &str = "CR-08.moderation.external.set.v1";

// ============================================================================
// Wire Input DTOs (`deny_unknown_fields`)
// ============================================================================

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ExternalFactSetEnvelope {
    request_id: String,
    scope: ModerationWireScope,
    input: ExternalFactSetInput,
    idempotency_key: String,
    expected_version: u64,
    #[serde(default)]
    #[allow(dead_code)]
    security_references: Option<ModerationSecurityReferencesInput>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ExternalFactSetInput {
    resource_id: String,
    subject_id: String,
    readback_state: String,
    reason: String,
}

// ============================================================================
// Validation Helpers
// ============================================================================

fn parse_external_readback_state(raw: &str) -> Result<ExternalReadbackState, ModerationError> {
    match raw.trim() {
        "CONFIRMED" => Ok(ExternalReadbackState::Confirmed),
        "ABSENT" => Ok(ExternalReadbackState::Absent),
        "UNKNOWN" => Ok(ExternalReadbackState::Unknown),
        _ => Err(ModerationError::invalid_request_field(
            "INVALID_EXTERNAL_READBACK_STATE",
            "input.readback_state",
            "FORMAT",
        )),
    }
}

fn validate_reason(raw: &str) -> Result<String, ModerationError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(ModerationError::invalid_request_field(
            "EXTERNAL_REASON_REQUIRED",
            "input.reason",
            "REQUIRED",
        ));
    }
    let count = trimmed.chars().count();
    if count > MAX_MODERATION_TEXT_LEN
        || trimmed.chars().any(|c| c.is_control() && c != '\n')
        || trimmed.contains('<')
        || trimmed.contains('>')
    {
        return Err(ModerationError::invalid_request_field(
            "EXTERNAL_REASON_INVALID",
            "input.reason",
            "FORMAT",
        ));
    }
    Ok(trimmed.to_owned())
}

// ============================================================================
// Public Contract Handler (`CR-08.moderation.external.set.v1`)
// ============================================================================

/// Handles `CR-08.moderation.external.set.v1` (`moderation.restrict`, CAS + idempotency).
pub fn handle_external_fact_set(
    authority: &AuthorityState,
    entry: &EntryControlState,
    moderation: &mut ModerationState,
    ctx: &ModerationContext<'_>,
    req_val: &Value,
) -> Result<ModerationOutcome, ModerationError> {
    ensure_not_bootstrap(ctx)?;

    let req: ExternalFactSetEnvelope = serde_json::from_value(req_val.clone())
        .map_err(|_| ModerationError::invalid_request("EXTERNAL_FACT_SET_SCHEMA_INVALID"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(ModerationError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.idempotency_key) {
        return Err(ModerationError::invalid_request_field(
            "IDEMPOTENCY_KEY_INVALID",
            "idempotency_key",
            "FORMAT",
        ));
    }
    if req.expected_version < 1 {
        return Err(ModerationError::invalid_request_field(
            "EXPECTED_VERSION_INVALID",
            "expected_version",
            "RANGE",
        ));
    }
    if !is_valid_opaque_id(&req.input.resource_id) {
        return Err(ModerationError::invalid_request_field(
            "RESOURCE_ID_INVALID",
            "input.resource_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.input.subject_id) {
        return Err(ModerationError::invalid_request_field(
            "SUBJECT_ID_INVALID",
            "input.subject_id",
            "FORMAT",
        ));
    }

    let readback_state = parse_external_readback_state(&req.input.readback_state)?;
    let clean_reason = validate_reason(&req.input.reason)?;

    let (tenant_id, scope_resource_id) = req.scope.require_tenant_scope()?;
    if let Some(ref srid) = scope_resource_id {
        if srid != &req.input.resource_id {
            return Err(ModerationError::invalid_request_field(
                "SCOPE_RESOURCE_MISMATCH",
                "scope.resource_id",
                "FORMAT",
            ));
        }
    }

    // Fail-closed capability & cross-tenant isolation check.
    authz::require_moderation_capability(
        authority,
        moderation,
        &tenant_id,
        ctx.subject_id,
        ModerationCapability::ModerationRestrict,
        ctx.now_secs,
    )?;

    // Verify target resource belongs to caller's tenant.
    let Some(res_meta) = entry.resource_meta.get(&req.input.resource_id) else {
        return Err(ModerationError::not_found("RESOURCE_NOT_FOUND"));
    };
    if res_meta.tenant_id != tenant_id {
        return Err(ModerationError::not_found("RESOURCE_NOT_FOUND"));
    }

    // Idempotency check BEFORE CAS check.
    let canonical_payload = json!({
        "tenant_id": tenant_id,
        "scope_resource_id": scope_resource_id,
        "resource_id": req.input.resource_id,
        "subject_id": req.input.subject_id,
        "readback_state": readback_state.as_str(),
        "reason": clean_reason,
        "expected_version": req.expected_version,
    });
    let payload_sha256 = sha256_payload_hex(CMD_EXTERNAL_SET, &canonical_payload);
    if let Some(cached) = check_idempotency(
        moderation,
        CMD_EXTERNAL_SET,
        ctx.subject_id,
        &req.idempotency_key,
        &payload_sha256,
    )? {
        return Ok(ModerationOutcome::read_only(wrap_ok(
            &req.request_id,
            cached,
            ctx.correlation_id,
        )));
    }

    // Optimistic concurrency check against `moderation.version`.
    if moderation.version != req.expected_version {
        return Err(ModerationError::version_conflict(
            "MODERATION_VERSION_CONFLICT",
        ));
    }

    // Upsert `ExternalRestrictionFact` matching `(tenant_id, resource_id, subject_id)`.
    let existing_id = moderation
        .external_facts
        .values()
        .find(|f| {
            f.tenant_id == tenant_id
                && f.resource_id == req.input.resource_id
                && f.subject_id == req.input.subject_id
        })
        .map(|f| f.id.clone());

    let fact_snap = if let Some(eid) = existing_id {
        let fact = moderation
            .external_facts
            .get_mut(&eid)
            .ok_or_else(|| ModerationError::unavailable("EXTERNAL_FACT_MISSING"))?;
        fact.version = fact.version.saturating_add(1);
        fact.readback_state = readback_state;
        fact.reason = clean_reason;
        fact.updated_at_secs = ctx.now_secs;
        fact.clone()
    } else {
        let new_id = fresh_id(moderation, "ext-mod");
        let new_fact = ExternalRestrictionFact {
            id: new_id.clone(),
            version: 1,
            tenant_id: tenant_id.clone(),
            resource_id: req.input.resource_id.clone(),
            subject_id: req.input.subject_id.clone(),
            readback_state,
            reason: clean_reason,
            updated_at_secs: ctx.now_secs,
        };
        moderation
            .external_facts
            .insert(new_id, new_fact.clone());
        new_fact
    };

    moderation.version = moderation.version.saturating_add(1);
    let new_mod_version = moderation.version;

    let audit_id = fresh_id(moderation, "aud-mod");
    moderation.audit_log.push(ModerationAuditEntry {
        id: audit_id,
        at_secs: ctx.now_secs,
        tenant_id: tenant_id.clone(),
        resource_id: fact_snap.resource_id.clone(),
        actor_id: ctx.subject_id.to_owned(),
        subject_id: fact_snap.subject_id.clone(),
        command_id: CMD_EXTERNAL_SET.to_owned(),
        target_id: fact_snap.id.clone(),
        outcome_state: fact_snap.readback_state.as_str().to_owned(),
        summary: format!(
            "External readback fact {} set to {} (v{}) for subject {}",
            fact_snap.id,
            fact_snap.readback_state.as_str(),
            fact_snap.version,
            fact_snap.subject_id
        ),
    });

    let _ = record_commit_receipt(
        moderation,
        CMD_EXTERNAL_SET,
        ctx,
        &tenant_id,
        &fact_snap.id,
        new_mod_version,
    );

    let result = json!({
        "fact": {
            "id": fact_snap.id,
            "version": fact_snap.version,
            "tenant_id": fact_snap.tenant_id,
            "resource_id": fact_snap.resource_id,
            "subject_id": fact_snap.subject_id,
            "readback_state": fact_snap.readback_state.as_str(),
            "reason": fact_snap.reason,
            "updated_at": format_utc_rfc3339(fact_snap.updated_at_secs),
        },
        "version": new_mod_version,
    });

    store_idempotency(
        moderation,
        CMD_EXTERNAL_SET,
        ctx.subject_id,
        &req.idempotency_key,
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

// ============================================================================
// Post-Commit Restriction Audit Hook (`CR-08.restriction.{apply,lift}.v1`)
// ============================================================================

/// Hook invoked inside `browser_session.rs::handle_entry_contract` whenever
/// `CR-08.restriction.apply.v1` or `CR-08.restriction.lift.v1` commits (`outcome.mutated`)
/// so `entry/flexible.rs` remains completely unmodified while `ModerationState::audit_log`
/// captures every restriction mutation atomically inside the same PostgreSQL UOW.
pub fn record_entry_restriction_audit(
    moderation: &mut ModerationState,
    entry: &EntryControlState,
    actor_id: &str,
    child_id: &str,
    envelope: &Value,
    now_secs: i64,
) {
    let Some(result_obj) = envelope.get("result") else {
        return;
    };
    let Some(restriction_id) = result_obj.get("restriction_id").and_then(Value::as_str) else {
        return;
    };
    let outcome_state = result_obj
        .get("state")
        .and_then(Value::as_str)
        .unwrap_or("UNKNOWN")
        .to_owned();
    let operation_id = result_obj
        .get("operation_id")
        .and_then(Value::as_str)
        .unwrap_or("none");

    let (tenant_id, resource_id, subject_id, summary) =
        if let Some(rec) = entry.restrictions.get(restriction_id) {
            (
                rec.tenant_id.clone(),
                rec.resource_id.clone(),
                rec.subject_id.clone(),
                format!(
                    "{} restriction={} cause={} state={} operation={}",
                    child_id,
                    restriction_id,
                    rec.cause.as_str(),
                    outcome_state,
                    operation_id
                ),
            )
        } else {
            (
                String::new(),
                String::new(),
                String::new(),
                format!(
                    "{} restriction={} state={} operation={}",
                    child_id, restriction_id, outcome_state, operation_id
                ),
            )
        };

    let audit_id = fresh_id(moderation, "aud-mod");
    moderation.audit_log.push(ModerationAuditEntry {
        id: audit_id,
        at_secs: now_secs,
        tenant_id,
        resource_id,
        actor_id: actor_id.to_owned(),
        subject_id,
        command_id: child_id.to_owned(),
        target_id: restriction_id.to_owned(),
        outcome_state,
        summary,
    });
}

// ============================================================================
// Unit Tests (`FC-MOD-MANUAL`)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core_ops::{
        entry::model::{
            DEV29_SEED_TS_SECS, ModerationRestrictionRecord, RESOURCE_ALPHA_PRIMARY,
            RESOURCE_BETA_PRIMARY, RestrictionCause, RestrictionDimensions, RestrictionState,
            seed_dev29_fixtures,
        },
        management_ops::ManagementOpsState,
        moderation::model::{DEV33_SEED_TS_SECS, seed_dev33_fixtures},
        onboarding::model::OnboardingState,
    };

    fn make_ctx(subject_id: &'static str, now_secs: i64) -> ModerationContext<'static> {
        ModerationContext {
            subject_id,
            session_id: "sess-s5-dev33",
            session_purpose: "STANDARD",
            session_expires_at_secs: now_secs + 900,
            audience_bot_id: "bot-dev25-alpha",
            locale: "en",
            correlation_id: "corr-s5-dev33",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }

    fn seeded_fixture() -> (AuthorityState, EntryControlState, ModerationState) {
        let authority = AuthorityState::default();
        let mut mgmt = ManagementOpsState::default();
        let mut onboarding = OnboardingState::default();
        let mut entry = EntryControlState::default();
        seed_dev29_fixtures(&mut entry, &mut mgmt, &mut onboarding, DEV29_SEED_TS_SECS);

        let mut moderation = ModerationState::default();
        seed_dev33_fixtures(&mut moderation, DEV33_SEED_TS_SECS);
        (authority, entry, moderation)
    }

    #[test]
    fn external_fact_upsert_transitions_confirmed_to_unknown_to_absent_and_records_audit() {
        let (authority, entry, mut moderation) = seeded_fixture();
        let t0 = DEV33_SEED_TS_SECS + 100;
        let mod_ctx = make_ctx("subj-dev25-mod", t0);

        // 1. Insert new CONFIRMED fact (moderation.version 1 -> 2, fact.version = 1)
        let r1 = handle_external_fact_set(
            &authority,
            &entry,
            &mut moderation,
            &mod_ctx,
            &json!({
                "request_id": "req-ext-1",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "subject_id": "subj-dev25-member",
                    "readback_state": "CONFIRMED",
                    "reason": "External admin mute observed via readback",
                },
                "idempotency_key": "idem-ext-1",
                "expected_version": 1,
            }),
        )
        .expect("CONFIRMED insert must succeed");
        assert!(r1.mutated);
        assert_eq!(r1.envelope["result"]["version"], 2);
        let fact_id = r1.envelope["result"]["fact"]["id"]
            .as_str()
            .expect("fact.id")
            .to_owned();
        assert!(fact_id.starts_with("ext-mod-"));
        assert_eq!(r1.envelope["result"]["fact"]["version"], 1);
        assert_eq!(r1.envelope["result"]["fact"]["readback_state"], "CONFIRMED");

        // 2. Upsert same (tenant, resource, subject) -> UNKNOWN (fact.version 1 -> 2, mod version 2 -> 3)
        let r2 = handle_external_fact_set(
            &authority,
            &entry,
            &mut moderation,
            &make_ctx("subj-dev25-mod", t0 + 10),
            &json!({
                "request_id": "req-ext-2",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "subject_id": "subj-dev25-member",
                    "readback_state": "UNKNOWN",
                    "reason": "Telegram getChatMember readback timed out",
                },
                "idempotency_key": "idem-ext-2",
                "expected_version": 2,
            }),
        )
        .expect("UNKNOWN upsert must succeed");
        assert_eq!(r2.envelope["result"]["version"], 3);
        assert_eq!(r2.envelope["result"]["fact"]["id"], fact_id);
        assert_eq!(r2.envelope["result"]["fact"]["version"], 2);
        assert_eq!(r2.envelope["result"]["fact"]["readback_state"], "UNKNOWN");

        // 3. Upsert -> ABSENT (fact.version 2 -> 3, mod version 3 -> 4)
        let r3 = handle_external_fact_set(
            &authority,
            &entry,
            &mut moderation,
            &make_ctx("subj-dev25-owner", t0 + 20),
            &json!({
                "request_id": "req-ext-3",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "subject_id": "subj-dev25-member",
                    "readback_state": "ABSENT",
                    "reason": "Confirmed external restriction cleared",
                },
                "idempotency_key": "idem-ext-3",
                "expected_version": 3,
            }),
        )
        .expect("ABSENT upsert must succeed");
        assert_eq!(r3.envelope["result"]["version"], 4);
        assert_eq!(r3.envelope["result"]["fact"]["id"], fact_id);
        assert_eq!(r3.envelope["result"]["fact"]["version"], 3);
        assert_eq!(r3.envelope["result"]["fact"]["readback_state"], "ABSENT");

        assert_eq!(moderation.version, 4);
        assert_eq!(moderation.audit_log.len(), 3);
        assert_eq!(moderation.commit_receipts.len(), 3);
        for entry_log in &moderation.audit_log {
            assert!(entry_log.summary.is_ascii());
        }
    }

    #[test]
    fn external_fact_rejects_none_and_invalid_readback_states_and_bad_reasons() {
        let (authority, entry, mut moderation) = seeded_fixture();
        let ctx = make_ctx("subj-dev25-owner", DEV33_SEED_TS_SECS + 50);

        for bad_state in ["NONE", "RESTRICTED", "", "confirmed"] {
            let err = handle_external_fact_set(
                &authority,
                &entry,
                &mut moderation,
                &ctx,
                &json!({
                    "request_id": "req-bad-state",
                    "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                    "input": {
                        "resource_id": RESOURCE_ALPHA_PRIMARY,
                        "subject_id": "subj-dev25-member",
                        "readback_state": bad_state,
                        "reason": "Valid reason",
                    },
                    "idempotency_key": "idem-bad-state",
                    "expected_version": 1,
                }),
            )
            .expect_err("NONE or invalid readback_state must be rejected");
            assert_eq!(err.status, 400);
            assert_eq!(err.detail_code, "INVALID_EXTERNAL_READBACK_STATE");
        }

        for bad_reason in ["", "   ", "<b>html</b>"] {
            let err = handle_external_fact_set(
                &authority,
                &entry,
                &mut moderation,
                &ctx,
                &json!({
                    "request_id": "req-bad-reason",
                    "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                    "input": {
                        "resource_id": RESOURCE_ALPHA_PRIMARY,
                        "subject_id": "subj-dev25-member",
                        "readback_state": "CONFIRMED",
                        "reason": bad_reason,
                    },
                    "idempotency_key": "idem-bad-reason",
                    "expected_version": 1,
                }),
            )
            .expect_err("blank or HTML reason must fail");
            assert_eq!(err.status, 400);
        }
        assert_eq!(moderation.version, 1);
    }

    #[test]
    fn external_fact_enforces_cas_409_and_idempotency_replay_vs_conflict() {
        let (authority, entry, mut moderation) = seeded_fixture();
        let ctx = make_ctx("subj-dev25-owner", DEV33_SEED_TS_SECS + 60);

        // Stale CAS expected_version=99 -> 409 MODERATION_VERSION_CONFLICT
        let cas_err = handle_external_fact_set(
            &authority,
            &entry,
            &mut moderation,
            &ctx,
            &json!({
                "request_id": "req-cas-err",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "subject_id": "subj-dev25-member",
                    "readback_state": "UNKNOWN",
                    "reason": "Stale version write",
                },
                "idempotency_key": "idem-cas-err",
                "expected_version": 99,
            }),
        )
        .expect_err("stale CAS version must return 409");
        assert_eq!(cas_err.status, 409);
        assert_eq!(cas_err.code, "VERSION_CONFLICT");
        assert_eq!(cas_err.detail_code, "MODERATION_VERSION_CONFLICT");
        assert_eq!(moderation.version, 1);

        // Valid write at expected_version=1
        let req = json!({
            "request_id": "req-idem-ok",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "subject_id": "subj-dev25-member",
                "readback_state": "CONFIRMED",
                "reason": "Observed Telegram mute",
            },
            "idempotency_key": "idem-shared-ext",
            "expected_version": 1,
        });
        let first = handle_external_fact_set(&authority, &entry, &mut moderation, &ctx, &req)
            .expect("first write succeeds");
        assert!(first.mutated);
        let audit_count = moderation.audit_log.len();

        // Exact replay AFTER version advanced to 2 still returns cached result (idempotency before CAS!)
        let replay = handle_external_fact_set(&authority, &entry, &mut moderation, &ctx, &req)
            .expect("idempotent replay must succeed");
        assert!(!replay.mutated);
        assert_eq!(replay.envelope["result"], first.envelope["result"]);
        assert_eq!(moderation.audit_log.len(), audit_count);

        // Payload mismatch under same idempotency_key -> 409 IDEMPOTENCY_CONFLICT
        let mismatch = handle_external_fact_set(
            &authority,
            &entry,
            &mut moderation,
            &ctx,
            &json!({
                "request_id": "req-idem-mismatch",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "subject_id": "subj-dev25-member",
                    "readback_state": "ABSENT",
                    "reason": "Different payload under same key",
                },
                "idempotency_key": "idem-shared-ext",
                "expected_version": 1,
            }),
        )
        .expect_err("payload mismatch must return 409 IDEMPOTENCY_CONFLICT");
        assert_eq!(mismatch.status, 409);
        assert_eq!(mismatch.code, "IDEMPOTENCY_CONFLICT");
    }

    #[test]
    fn external_fact_enforces_rbac_403_and_cross_tenant_404() {
        let (mut authority, entry, mut moderation) = seeded_fixture();
        // Give member active membership in proj-alpha so tenant is visible, but NO moderation.restrict
        authority.memberships.insert(
            "mem-alpha-member".to_owned(),
            crate::authority::model::Membership {
                id: "mem-alpha-member".to_owned(),
                subject_id: "subj-dev25-member".to_owned(),
                project_id: "proj-alpha".to_owned(),
                role: crate::authority::model::Role::Member,
                epoch: 1,
                version: 1,
                status: crate::authority::model::Status::Active,
            },
        );

        let req = json!({
            "request_id": "req-rbac",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "subject_id": "subj-dev25-applicant",
                "readback_state": "CONFIRMED",
                "reason": "Unauthorized write",
            },
            "idempotency_key": "idem-rbac",
            "expected_version": 1,
        });

        // Member lacking moderation.restrict -> 403 FORBIDDEN
        let member_ctx = make_ctx("subj-dev25-member", DEV33_SEED_TS_SECS + 70);
        let forb = handle_external_fact_set(&authority, &entry, &mut moderation, &member_ctx, &req)
            .expect_err("member without moderation.restrict must receive 403");
        assert_eq!(forb.status, 403);

        // Foreign tenant caller -> 404 NOT_FOUND
        let foreign_ctx = make_ctx("subj-dev25-foreign", DEV33_SEED_TS_SECS + 70);
        let nf = handle_external_fact_set(&authority, &entry, &mut moderation, &foreign_ctx, &req)
            .expect_err("foreign tenant must receive 404");
        assert_eq!(nf.status, 404);

        // Alpha owner targeting beta resource under proj-alpha -> 404 NOT_FOUND
        let owner_ctx = make_ctx("subj-dev25-owner", DEV33_SEED_TS_SECS + 70);
        let cross_res = handle_external_fact_set(
            &authority,
            &entry,
            &mut moderation,
            &owner_ctx,
            &json!({
                "request_id": "req-cross-res",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "resource_id": RESOURCE_BETA_PRIMARY,
                    "subject_id": "subj-dev25-member",
                    "readback_state": "CONFIRMED",
                    "reason": "Cross-tenant resource probe",
                },
                "idempotency_key": "idem-cross-res",
                "expected_version": 1,
            }),
        )
        .expect_err("cross-tenant resource must fail with 404");
        assert_eq!(cross_res.status, 404);
    }

    #[test]
    fn record_entry_restriction_audit_enriches_from_entry_and_records_ascii_entry() {
        let (_authority, mut entry, mut moderation) = seeded_fixture();
        let t0 = DEV33_SEED_TS_SECS + 80;

        entry.restrictions.insert(
            "restr-dev33-1".to_owned(),
            ModerationRestrictionRecord {
                id: "restr-dev33-1".to_owned(),
                version: 1,
                created_at_secs: t0,
                updated_at_secs: t0,
                tenant_id: "proj-alpha".to_owned(),
                subject_id: "subj-dev25-member".to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                rule_version_id: None,
                cause: RestrictionCause::Manual,
                reason_class: "MANUAL".to_owned(),
                reason: "Repeated link spam".to_owned(),
                dimensions: RestrictionDimensions {
                    send_messages: false,
                    send_media: false,
                    join: true,
                },
                expires_at_secs: Some(t0 + 3600),
                state: RestrictionState::InForce,
                apply_operation_id: "op-restr-apply-1".to_owned(),
                lift_operation_id: None,
            },
        );

        let apply_env = json!({
            "request_id": "req-apply-1",
            "result": {
                "restriction_id": "restr-dev33-1",
                "version": 1,
                "operation_id": "op-restr-apply-1",
                "state": "IN_FORCE",
            },
            "correlation_id": "corr-apply-1",
        });

        record_entry_restriction_audit(
            &mut moderation,
            &entry,
            "subj-dev25-mod",
            "CR-08.restriction.apply.v1",
            &apply_env,
            t0,
        );

        assert_eq!(moderation.audit_log.len(), 1);
        let log = &moderation.audit_log[0];
        assert_eq!(log.tenant_id, "proj-alpha");
        assert_eq!(log.resource_id, RESOURCE_ALPHA_PRIMARY);
        assert_eq!(log.subject_id, "subj-dev25-member");
        assert_eq!(log.actor_id, "subj-dev25-mod");
        assert_eq!(log.command_id, "CR-08.restriction.apply.v1");
        assert_eq!(log.target_id, "restr-dev33-1");
        assert_eq!(log.outcome_state, "IN_FORCE");
        assert!(log.summary.contains("cause=MANUAL"));
        assert!(log.summary.contains("operation=op-restr-apply-1"));
        assert!(log.summary.is_ascii());
    }
}
