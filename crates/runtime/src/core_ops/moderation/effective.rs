//! DEV-33 Wave 2 (S8 ownership): `FC-MOD-EFFECTIVE` — `evaluate_effective_subject`
//! combining active `EntryControlState::restrictions` across independent causes
//! (`ONBOARDING`, `SPAM`, `ABUSE`, `MANUAL`) + `ModerationState::external_facts`
//! (preserving `UNKNOWN_EXTERNAL` / `raise_rights_deferred` honestly) and
//! `CR-08.moderation.effective.read.v1`.
//!
//! Security & domain invariants:
//! - Independent cause isolation: lifting or expiring one cause (`ONBOARDING` / `MANUAL`)
//!   NEVER removes or weakens co-existing active causes (`SPAM` / `ABUSE` / `MANUAL`).
//! - Combined permission dimensions are computed by logical AND across all active
//!   non-expired `IN_FORCE` restrictions plus any `CONFIRMED` external manual deny.
//! - External `UNKNOWN` readback sets `raise_rights_deferred = true` and yields
//!   `UNKNOWN_EXTERNAL` when no blocking causes are present (NEVER auto-elevates rights).
//! - Rejects `BOOTSTRAP_RESTRICTED` sessions (`403 FORBIDDEN`), enforces role-free
//!   `ModerationCapability::ModerationRead` (`403` member, `404` foreign tenant/resource),
//!   and deserializes strictly with `#[serde(deny_unknown_fields)]`.
//! - Uses caller-supplied UTC `at_secs` / `ctx.now_secs` only; strictly ASCII English;
//!   Rust 1.85.0 (edition 2024) clean (zero let-chains, zero reserved `gen` identifiers).

use super::{
    ModerationContext, ModerationError, ModerationOutcome, ModerationSecurityReferencesInput,
    ModerationWireScope, authz, ensure_not_bootstrap, format_utc_rfc3339, parse_rfc3339_utc_z,
    wrap_ok,
    model::{
        EffectiveState, EffectiveSubjectEvaluation, ExternalReadbackState, ModerationCapability,
        ModerationState, is_valid_opaque_id,
    },
};
use crate::{
    authority::model::AuthorityState,
    core_ops::entry::model::{EntryControlState, RestrictionState},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;

const EXTERNAL_MANUAL_DENY_CAUSE: &str = "EXTERNAL_MANUAL_DENY";

// ============================================================================
// Strict Wire Request Deserializers (`deny_unknown_fields`)
// ============================================================================

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct EffectiveReadInput {
    resource_id: String,
    subject_id: String,
    #[serde(default)]
    at_utc: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct EffectiveReadRequest {
    request_id: String,
    scope: ModerationWireScope,
    input: EffectiveReadInput,
    #[serde(default)]
    security_references: Option<ModerationSecurityReferencesInput>,
}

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

fn readback_tiebreak_rank(state: ExternalReadbackState) -> u8 {
    match state {
        ExternalReadbackState::None => 0,
        ExternalReadbackState::Absent => 1,
        ExternalReadbackState::Unknown => 2,
        ExternalReadbackState::Confirmed => 3,
    }
}

fn build_ascii_explanation(
    effective_state: EffectiveState,
    blocking_causes: &[String],
    lifted_causes: &[String],
    expired_causes: &[String],
    external_readback_state: ExternalReadbackState,
    raise_rights_deferred: bool,
) -> String {
    let mut parts: Vec<String> = Vec::with_capacity(5);
    match effective_state {
        EffectiveState::Restricted => {
            parts.push(format!(
                "Effective permissions RESTRICTED by blocking causes: {}",
                blocking_causes.join(", ")
            ));
        }
        EffectiveState::UnknownExternal => {
            parts.push(
                "External Telegram readback is UNKNOWN; raising rights is deferred until verified"
                    .to_owned(),
            );
        }
        EffectiveState::Unrestricted => {
            parts.push("No active blocking restrictions; subject is UNRESTRICTED".to_owned());
        }
    }
    if !lifted_causes.is_empty() {
        parts.push(format!("lifted causes: {}", lifted_causes.join(", ")));
    }
    if !expired_causes.is_empty() {
        parts.push(format!("expired causes: {}", expired_causes.join(", ")));
    }
    parts.push(format!(
        "external readback: {}",
        external_readback_state.as_str()
    ));
    if raise_rights_deferred {
        parts.push("raise_rights_deferred=true".to_owned());
    }
    parts.join("; ")
}

fn effective_evaluation_to_wire(eval: &EffectiveSubjectEvaluation) -> Value {
    json!({
        "subject_id": eval.subject_id,
        "resource_id": eval.resource_id,
        "evaluated_at": format_utc_rfc3339(eval.evaluated_at_secs),
        "effective_state": eval.effective_state.as_str(),
        "dimensions": {
            "send_messages": eval.send_messages,
            "send_media": eval.send_media,
            "join": eval.join,
        },
        "active_causes": eval.active_causes,
        "blocking_causes": eval.blocking_causes,
        "expired_causes": eval.expired_causes,
        "lifted_causes": eval.lifted_causes,
        "active_restriction_ids": eval.active_restriction_ids,
        "external_readback_state": eval.external_readback_state.as_str(),
        "external_denies": eval.external_denies,
        "raise_rights_deferred": eval.raise_rights_deferred,
        "explanation": eval.explanation,
    })
}

// ============================================================================
// 1. Combined Effective Permissions Evaluator (`FC-MOD-EFFECTIVE`)
// ============================================================================

/// Evaluates the combined effective restriction state for `(tenant_id, resource_id, subject_id)`
/// at `at_secs`, separating active/blocking/expired/lifted causes and external deny readbacks.
pub fn evaluate_effective_subject(
    entry: &EntryControlState,
    moderation: &ModerationState,
    tenant_id: &str,
    resource_id: &str,
    subject_id: &str,
    at_secs: i64,
) -> EffectiveSubjectEvaluation {
    evaluate(entry, moderation, tenant_id, resource_id, subject_id, at_secs, false)
}

// Read-side only. The worker must still be able to perform the lift read-back.
pub(super) fn read_effective_subject(
    entry: &EntryControlState,
    moderation: &ModerationState,
    tenant_id: &str,
    resource_id: &str,
    subject_id: &str,
    at_secs: i64,
) -> EffectiveSubjectEvaluation {
    evaluate(entry, moderation, tenant_id, resource_id, subject_id, at_secs, true)
}

fn unverified_lift(
    entry: &EntryControlState,
    r: &crate::core_ops::entry::model::ModerationRestrictionRecord,
    at: i64,
) -> bool {
    use crate::core_ops::entry::model::EntryOperationState;
    let lift = r.lift_operation_id.as_ref().and_then(|id| entry.operations.get(id));
    let apply = entry.operations.get(&r.apply_operation_id);
    // Local-only plans have no external effect. A dispatched read or a recorded
    // mute cannot be cleared by a missing or mismatched application record.
    if apply.is_none_or(|a| a.dispatched_at_secs.is_none()
        && a.reason_code.as_deref() != Some("TG_M04_MUTE_OBSERVED"))
        && lift.is_none_or(|l| l.dispatched_at_secs.is_none())
    {
        return false;
    }
    let Some(apply) = apply else { return true };
    if apply.id != r.apply_operation_id || apply.tenant_id != r.tenant_id
        || apply.resource_id != r.resource_id || apply.intent_id != r.id
        || apply.command_id != "restrictChatMember"
        || apply.local_decision_ref.as_ref() != Some(&r.id)
        || apply.cause_root_id.as_ref() != Some(&r.id)
        || apply.decision_version == 0 || apply.decision_version.checked_add(1) != Some(r.version)
        || apply.deadline_secs != r.expires_at_secs
        || apply.state != EntryOperationState::Confirmed
        || apply.reason_code.as_deref() != Some("TG_M04_MUTE_OBSERVED")
        || !apply.dispatched_at_secs.is_some_and(|sent| sent >= apply.created_at_secs && sent <= apply.observed_at_secs)
    {
        return true;
    }
    let Some(id) = &r.lift_operation_id else { return true };
    !lift.is_some_and(|lift| {
        lift.id == *id && lift.intent_id == r.id && lift.tenant_id == r.tenant_id
            && lift.resource_id == r.resource_id && lift.decision_version == r.version
            && lift.command_id == "restrictChatMember.lift"
            && lift.local_decision_ref.as_ref() == Some(&r.id)
            && lift.cause_root_id.as_ref() == Some(&r.id)
            && lift.state == EntryOperationState::Confirmed
            && lift.reason_code.as_deref() == Some("TG_M04_NO_OVERRIDE_OBSERVED")
            && lift.dispatched_at_secs.is_some_and(|sent| {
                sent >= lift.created_at_secs && sent >= apply.observed_at_secs && sent <= lift.observed_at_secs
            })
            && lift.observed_at_secs <= at
    })
}

fn evaluate(
    entry: &EntryControlState,
    moderation: &ModerationState,
    tenant_id: &str,
    resource_id: &str,
    subject_id: &str,
    at_secs: i64,
    read_status: bool,
) -> EffectiveSubjectEvaluation {
    let mut pending_lift = false;
    let mut send_messages = true;
    let mut send_media = true;
    let mut join = true;

    let mut active_causes_set: BTreeSet<String> = BTreeSet::new();
    let mut blocking_causes_set: BTreeSet<String> = BTreeSet::new();
    let mut expired_causes_set: BTreeSet<String> = BTreeSet::new();
    let mut lifted_causes_set: BTreeSet<String> = BTreeSet::new();
    let mut active_restriction_ids_set: BTreeSet<String> = BTreeSet::new();
    let mut external_denies_set: BTreeSet<String> = BTreeSet::new();

    for r in entry.restrictions.values() {
        if r.tenant_id != tenant_id || r.resource_id != resource_id || r.subject_id != subject_id {
            continue;
        }
        let cause_label = r.cause.as_str().to_owned();
        if r.state == RestrictionState::Lifted {
            pending_lift |= read_status && unverified_lift(entry, r, at_secs);
            lifted_causes_set.insert(cause_label);
            continue;
        }
        if r.expires_at_secs.is_some_and(|exp| at_secs >= exp) {
            expired_causes_set.insert(cause_label);
            continue;
        }
        active_causes_set.insert(cause_label.clone());
        blocking_causes_set.insert(cause_label);
        active_restriction_ids_set.insert(r.id.clone());
        send_messages &= r.dimensions.send_messages;
        send_media &= r.dimensions.send_media;
        join &= r.dimensions.join;
    }

    let latest_external_fact = moderation
        .external_facts
        .values()
        .filter(|f| {
            f.tenant_id == tenant_id && f.resource_id == resource_id && f.subject_id == subject_id
        })
        .max_by_key(|f| {
            (
                f.updated_at_secs,
                f.version,
                readback_tiebreak_rank(f.readback_state),
                f.id.as_str(),
            )
        });

    let mut external_readback_state = latest_external_fact
        .map(|f| f.readback_state)
        .unwrap_or(ExternalReadbackState::None);
    // An independent deny still blocks. Its absence cannot confirm this lift.
    if pending_lift && external_readback_state != ExternalReadbackState::Confirmed {
        external_readback_state = ExternalReadbackState::Unknown;
    }
    let mut raise_rights_deferred = false;

    match external_readback_state {
        ExternalReadbackState::Confirmed => {
            blocking_causes_set.insert(EXTERNAL_MANUAL_DENY_CAUSE.to_owned());
            external_denies_set.insert(EXTERNAL_MANUAL_DENY_CAUSE.to_owned());
            send_messages = false;
            send_media = false;
            join = false;
        }
        ExternalReadbackState::Unknown => {
            raise_rights_deferred = true;
        }
        ExternalReadbackState::None | ExternalReadbackState::Absent => {}
    }

    let effective_state = if !blocking_causes_set.is_empty() {
        EffectiveState::Restricted
    } else if raise_rights_deferred {
        EffectiveState::UnknownExternal
    } else {
        EffectiveState::Unrestricted
    };

    let active_causes: Vec<String> = active_causes_set.into_iter().collect();
    let blocking_causes: Vec<String> = blocking_causes_set.into_iter().collect();
    let expired_causes: Vec<String> = expired_causes_set.into_iter().collect();
    let lifted_causes: Vec<String> = lifted_causes_set.into_iter().collect();
    let active_restriction_ids: Vec<String> = active_restriction_ids_set.into_iter().collect();
    let external_denies: Vec<String> = external_denies_set.into_iter().collect();

    let explanation = build_ascii_explanation(
        effective_state,
        &blocking_causes,
        &lifted_causes,
        &expired_causes,
        external_readback_state,
        raise_rights_deferred,
    );

    EffectiveSubjectEvaluation {
        subject_id: subject_id.to_owned(),
        resource_id: resource_id.to_owned(),
        evaluated_at_secs: at_secs,
        effective_state,
        send_messages,
        send_media,
        join,
        active_causes,
        blocking_causes,
        expired_causes,
        lifted_causes,
        active_restriction_ids,
        external_readback_state,
        external_denies,
        raise_rights_deferred,
        explanation,
    }
}

// ============================================================================
// 2. `CR-08.moderation.effective.read.v1` Read-Only Contract Handler
// ============================================================================

/// Handles `CR-08.moderation.effective.read.v1` (`moderation.read`).
pub fn handle_effective_read(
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

    let req: EffectiveReadRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| ModerationError::invalid_request("INVALID_EFFECTIVE_READ_REQUEST"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(ModerationError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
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
    validate_security_references(req.security_references.as_ref())?;

    let (tenant_id, scope_resource_id) = req.scope.require_tenant_scope()?;
    if let Some(ref srid) = scope_resource_id {
        if srid != &req.input.resource_id {
            return Err(ModerationError::not_found("RESOURCE_SCOPE_MISMATCH"));
        }
    }

    let at_secs = match req.input.at_utc.as_deref() {
        Some(raw) => parse_rfc3339_utc_z(raw)?,
        None => ctx.now_secs,
    };

    authz::require_moderation_capability(
        authority,
        moderation,
        &tenant_id,
        ctx.subject_id,
        ModerationCapability::ModerationRead,
        ctx.now_secs,
    )?;

    let Some(meta) = entry.resource_meta.get(&req.input.resource_id) else {
        return Err(ModerationError::not_found("RESOURCE_NOT_FOUND"));
    };
    if meta.tenant_id != tenant_id {
        return Err(ModerationError::not_found("RESOURCE_NOT_FOUND"));
    }

    let eval = read_effective_subject(
        entry,
        moderation,
        &tenant_id,
        &req.input.resource_id,
        &req.input.subject_id,
        at_secs,
    );

    let result = effective_evaluation_to_wire(&eval);
    Ok(ModerationOutcome::read_only(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

// ============================================================================
// Unit Tests (`FC-MOD-EFFECTIVE` Cause Isolation, Expiry, External Readback & RBAC)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core_ops::{
        entry::model::{
            DEV29_SEED_TS_SECS, ModerationRestrictionRecord, RESOURCE_ALPHA_PRIMARY,
            RESOURCE_BETA_PRIMARY, RestrictionCause, RestrictionDimensions, seed_dev29_fixtures,
        },
        management_ops::ManagementOpsState,
        moderation::model::{
            DEV33_SEED_TS_SECS, ExternalRestrictionFact, SUBJECT_EXTDENY, seed_dev33_fixtures,
        },
        onboarding::model::OnboardingState,
    };

    const NOW: i64 = DEV33_SEED_TS_SECS + 1_000;
    const OWNER_ID: &str = "subj-dev25-owner";
    const MEMBER_ID: &str = "subj-dev25-member";
    const FOREIGN_ID: &str = "subj-dev25-foreign";
    const TARGET_SUBJECT: &str = "subj-dev33-target-1";

    fn make_ctx(subject_id: &'static str, purpose: &'static str, now_secs: i64) -> ModerationContext<'static> {
        ModerationContext {
            subject_id,
            session_id: "sess-mod-eff-1",
            session_purpose: purpose,
            session_expires_at_secs: now_secs + 3_600,
            audience_bot_id: "bot-dev25-alpha",
            locale: "en",
            correlation_id: "corr-mod-eff-1",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }

    fn seeded_fixture() -> (AuthorityState, EntryControlState, ModerationState) {
        let authority = AuthorityState::default();
        let mut entry = EntryControlState::default();
        let mut mgmt = ManagementOpsState::default();
        let mut onboarding = OnboardingState::default();
        let mut moderation = ModerationState::default();

        seed_dev29_fixtures(&mut entry, &mut mgmt, &mut onboarding, DEV29_SEED_TS_SECS);
        seed_dev33_fixtures(&mut moderation, DEV33_SEED_TS_SECS);
        (authority, entry, moderation)
    }

    #[allow(clippy::too_many_arguments)]
    fn make_restriction(
        id: &str,
        tenant_id: &str,
        resource_id: &str,
        subject_id: &str,
        cause: RestrictionCause,
        state: RestrictionState,
        expires_at_secs: Option<i64>,
        send_messages: bool,
        send_media: bool,
        join: bool,
    ) -> ModerationRestrictionRecord {
        ModerationRestrictionRecord {
            id: id.to_owned(),
            version: 1,
            created_at_secs: NOW - 100,
            updated_at_secs: NOW - 50,
            tenant_id: tenant_id.to_owned(),
            subject_id: subject_id.to_owned(),
            resource_id: resource_id.to_owned(),
            rule_version_id: None,
            cause,
            reason_class: "MODERATION".to_owned(),
            reason: "Synthetic test restriction".to_owned(),
            dimensions: RestrictionDimensions {
                send_messages,
                send_media,
                join,
            },
            expires_at_secs,
            state,
            apply_operation_id: format!("op-apply-{id}"),
            lift_operation_id: if state == RestrictionState::Lifted {
                Some(format!("op-lift-{id}"))
            } else {
                None
            },
        }
    }

    // ST-023 removes one reason. A local
    // lift is not TG-M04 evidence that the member's original rights are back.
    #[test]
    fn ft19_lift_read_requires_matching_observation_after_dispatch() {
        use crate::core_ops::entry::model::{EntryOperationRecord, EntryOperationState};
        let mut entry = EntryControlState::default();
        let mut r = make_restriction("measure", "p", "g", "user", RestrictionCause::Manual,
            RestrictionState::Lifted, Some(NOW + 600), false, false, true);
        r.version = 2;
        let lift_id = r.lift_operation_id.clone().unwrap();
        let mut op = EntryOperationRecord {
            id: r.apply_operation_id.clone(), tenant_id: "p".into(), resource_id: "g".into(),
            intent_id: r.id.clone(), command_id: "restrictChatMember".into(),
            decision_version: 1, local_decision_ref: Some(r.id.clone()), cause_root_id: Some(r.id.clone()),
            dispatched_at_secs: Some(NOW - 90), observed_at_secs: NOW - 89,
            state: EntryOperationState::Confirmed, reason_code: Some("TG_M04_MUTE_OBSERVED".into()),
            ..Default::default()
        };
        let apply_id = op.id.clone();
        op.deadline_secs = r.expires_at_secs;
        entry.restrictions.insert(r.id.clone(), r);
        entry.operations.insert(op.id.clone(), op.clone());
        op.deadline_secs = None;
        op.id = lift_id.clone();
        op.command_id = "restrictChatMember.lift".into();
        op.decision_version = 2;
        op.dispatched_at_secs = Some(NOW - 1);
        op.observed_at_secs = NOW;
        op.state = EntryOperationState::Unknown;
        op.reason_code = Some("TG_M04_UNVERIFIED".into());
        entry.operations.insert(lift_id.clone(), op);
        let moderation = ModerationState::default();
        let read = |e: &EntryControlState| read_effective_subject(e, &moderation, "p", "g", "user", NOW);
        assert_eq!(read(&entry).effective_state, EffectiveState::UnknownExternal);
        assert!(read(&entry).raise_rights_deferred);
        assert!(!evaluate_effective_subject(&entry, &moderation, "p", "g", "user", NOW).raise_rights_deferred);
        let lift = entry.operations.get_mut(&lift_id).unwrap();
        lift.state = EntryOperationState::Confirmed;
        lift.reason_code = Some("TG_M04_NO_OVERRIDE_OBSERVED".into());
        lift.resource_id = "foreign".into();
        assert_eq!(read(&entry).effective_state, EffectiveState::UnknownExternal);
        entry.operations.get_mut(&lift_id).unwrap().resource_id = "g".into();
        assert_eq!(read(&entry).effective_state, EffectiveState::Unrestricted);
        entry.operations.get_mut(&apply_id).unwrap().resource_id = "foreign".into();
        assert_eq!(read(&entry).effective_state, EffectiveState::UnknownExternal);
        entry.operations.remove(&apply_id);
        assert!(read(&entry).raise_rights_deferred);
    }

    #[test]
    fn ft1909_lift_preserves_independent_denials_and_requires_readback() {
        use crate::core_ops::entry::{
            EntryContext, flexible::handle_restriction_lift,
            model::{EntryOperationState, ObservationPresence},
        };
        let (auth, mut entry, mut moderation) = seeded_fixture();
        let tenant = "proj-alpha";
        let resource = RESOURCE_ALPHA_PRIMARY;
        let ctx = EntryContext {
            subject_id: OWNER_ID,
            session_id: "session-ft1909",
            session_purpose: "STANDARD",
            session_expires_at_secs: NOW + 3600,
            audience_bot_id: "bot-dev25-alpha",
            locale: "en",
            correlation_id: "corr-ft1909",
            now_secs: NOW,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        };
        // Two independently versioned decisions with the same cause label.
        for (id, ttl) in [("manual-own", 900), ("manual-other", 300)] {
            entry.restrictions.insert(id.into(), make_restriction(
                id, tenant, resource, TARGET_SUBJECT, RestrictionCause::Manual,
                RestrictionState::InForce, Some(NOW + ttl), false, false, true,
            ));
        }
        let other = entry.restrictions["manual-other"].clone();
        let req = json!({
            "request_id":"req-ft1909", "idempotency_key":"lift-ft1909", "expected_version":1,
            "scope":{"kind":"TENANT","tenant_id":tenant,"resource_id":resource},
            "input":{"restriction_id":"manual-own","reason":"Manual review completed"}
        });
        let lifted = handle_restriction_lift(&auth, &mut entry, &ctx, &req).unwrap();
        let result = &lifted.envelope["result"];
        assert_eq!(result["state"], "LIFTED");
        assert_eq!(result["version"], 2);
        assert_eq!(entry.restrictions["manual-other"], other);
        let op = &entry.operations[result["operation_id"].as_str().unwrap()];
        assert_eq!(op.intent_id, "manual-own");
        assert_eq!(op.state, EntryOperationState::Queued);
        assert_eq!(op.telegram_observation, ObservationPresence::Unknown);
        assert!(op.dispatched_at_secs.is_none());

        let evaluate = |facts: &ModerationState, at| {
            evaluate_effective_subject(&entry, facts, tenant, resource, TARGET_SUBJECT, at)
        };
        let remaining = evaluate(&moderation, NOW);
        assert_eq!(remaining.active_restriction_ids, ["manual-other"]);
        assert!(!remaining.send_messages && !remaining.send_media);
        // Expiring the other reason cannot clear an independent external deny.
        for (version, readback_state) in [
            (1, ExternalReadbackState::Confirmed),
            (2, ExternalReadbackState::Unknown),
        ] {
            moderation.external_facts.insert("external".into(), ExternalRestrictionFact {
                id: "external".into(), version, tenant_id: tenant.into(),
                resource_id: resource.into(), subject_id: TARGET_SUBJECT.into(),
                readback_state, reason: "Independent administrator".into(),
                updated_at_secs: NOW + 300,
            });
            let after = evaluate(&moderation, NOW + 300);
            assert!(after.active_restriction_ids.is_empty());
            if readback_state == ExternalReadbackState::Confirmed {
                assert_eq!(after.effective_state, EffectiveState::Restricted);
                assert!(!after.send_messages && !after.send_media && !after.join);
            } else {
                assert_eq!(after.effective_state, EffectiveState::UnknownExternal);
                assert!(after.raise_rights_deferred);
            }
        }
    }

    #[test]
    fn lifting_onboarding_and_manual_keeps_spam_blocking_and_restricted() {
        let (_, mut entry, moderation) = seeded_fixture();

        entry.restrictions.insert(
            "rest-onb-1".to_owned(),
            make_restriction(
                "rest-onb-1",
                "proj-alpha",
                RESOURCE_ALPHA_PRIMARY,
                TARGET_SUBJECT,
                RestrictionCause::Onboarding,
                RestrictionState::InForce,
                Some(NOW + 3_600),
                false,
                true,
                true,
            ),
        );
        entry.restrictions.insert(
            "rest-man-1".to_owned(),
            make_restriction(
                "rest-man-1",
                "proj-alpha",
                RESOURCE_ALPHA_PRIMARY,
                TARGET_SUBJECT,
                RestrictionCause::Manual,
                RestrictionState::InForce,
                Some(NOW + 3_600),
                true,
                false,
                true,
            ),
        );
        entry.restrictions.insert(
            "rest-spam-1".to_owned(),
            make_restriction(
                "rest-spam-1",
                "proj-alpha",
                RESOURCE_ALPHA_PRIMARY,
                TARGET_SUBJECT,
                RestrictionCause::Spam,
                RestrictionState::InForce,
                Some(NOW + 7_200),
                false,
                false,
                true,
            ),
        );

        let before = evaluate_effective_subject(
            &entry,
            &moderation,
            "proj-alpha",
            RESOURCE_ALPHA_PRIMARY,
            TARGET_SUBJECT,
            NOW,
        );
        assert_eq!(before.effective_state, EffectiveState::Restricted);
        assert!(!before.send_messages);
        assert!(!before.send_media);
        assert!(before.join);
        assert_eq!(before.active_causes, vec!["MANUAL", "ONBOARDING", "SPAM"]);
        assert_eq!(before.blocking_causes, vec!["MANUAL", "ONBOARDING", "SPAM"]);

        // Lift ONBOARDING and MANUAL while leaving SPAM in force.
        entry.restrictions.get_mut("rest-onb-1").expect("onb").state = RestrictionState::Lifted;
        entry.restrictions.get_mut("rest-man-1").expect("man").state = RestrictionState::Lifted;

        let after = evaluate_effective_subject(
            &entry,
            &moderation,
            "proj-alpha",
            RESOURCE_ALPHA_PRIMARY,
            TARGET_SUBJECT,
            NOW,
        );
        assert_eq!(after.effective_state, EffectiveState::Restricted);
        assert_eq!(after.active_causes, vec!["SPAM"]);
        assert_eq!(after.blocking_causes, vec!["SPAM"]);
        assert_eq!(after.lifted_causes, vec!["MANUAL", "ONBOARDING"]);
        assert_eq!(after.active_restriction_ids, vec!["rest-spam-1"]);
        assert!(!after.send_messages);
        assert!(!after.send_media);
        assert!(after.join);
        assert!(after.explanation.is_ascii());
    }

    #[test]
    fn manual_expiry_places_manual_in_expired_causes_while_keeping_abuse_active() {
        let (_, mut entry, moderation) = seeded_fixture();

        entry.restrictions.insert(
            "rest-man-exp".to_owned(),
            make_restriction(
                "rest-man-exp",
                "proj-alpha",
                RESOURCE_ALPHA_PRIMARY,
                TARGET_SUBJECT,
                RestrictionCause::Manual,
                RestrictionState::InForce,
                Some(NOW),
                false,
                false,
                false,
            ),
        );
        entry.restrictions.insert(
            "rest-abuse-live".to_owned(),
            make_restriction(
                "rest-abuse-live",
                "proj-alpha",
                RESOURCE_ALPHA_PRIMARY,
                TARGET_SUBJECT,
                RestrictionCause::Abuse,
                RestrictionState::InForce,
                Some(NOW + 1_800),
                false,
                true,
                true,
            ),
        );

        let eval = evaluate_effective_subject(
            &entry,
            &moderation,
            "proj-alpha",
            RESOURCE_ALPHA_PRIMARY,
            TARGET_SUBJECT,
            NOW,
        );
        assert_eq!(eval.effective_state, EffectiveState::Restricted);
        assert_eq!(eval.expired_causes, vec!["MANUAL"]);
        assert_eq!(eval.active_causes, vec!["ABUSE"]);
        assert_eq!(eval.blocking_causes, vec!["ABUSE"]);
        assert_eq!(eval.active_restriction_ids, vec!["rest-abuse-live"]);
        assert!(!eval.send_messages);
        assert!(eval.send_media);
        assert!(eval.join);
        assert!(eval.explanation.is_ascii());
    }

    #[test]
    fn external_confirmed_blocks_without_internal_restrictions_and_unknown_defers_raising_rights() {
        let (_, entry, mut moderation) = seeded_fixture();

        // 1. Seeded SUBJECT_EXTDENY has Confirmed external deny with 0 internal restrictions.
        let confirmed_eval = evaluate_effective_subject(
            &entry,
            &moderation,
            "proj-alpha",
            RESOURCE_ALPHA_PRIMARY,
            SUBJECT_EXTDENY,
            NOW,
        );
        assert_eq!(confirmed_eval.effective_state, EffectiveState::Restricted);
        assert!(confirmed_eval.active_causes.is_empty());
        assert_eq!(confirmed_eval.blocking_causes, vec!["EXTERNAL_MANUAL_DENY"]);
        assert_eq!(confirmed_eval.external_denies, vec!["EXTERNAL_MANUAL_DENY"]);
        assert_eq!(
            confirmed_eval.external_readback_state,
            ExternalReadbackState::Confirmed
        );
        assert!(!confirmed_eval.send_messages);
        assert!(!confirmed_eval.send_media);
        assert!(!confirmed_eval.join);
        assert!(!confirmed_eval.raise_rights_deferred);
        assert!(confirmed_eval.explanation.is_ascii());

        // 2. External UNKNOWN sets effective_state = UNKNOWN_EXTERNAL and raise_rights_deferred = true.
        moderation.external_facts.insert(
            "ext-unknown-1".to_owned(),
            ExternalRestrictionFact {
                id: "ext-unknown-1".to_owned(),
                version: 1,
                tenant_id: "proj-alpha".to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                subject_id: TARGET_SUBJECT.to_owned(),
                readback_state: ExternalReadbackState::Unknown,
                reason: "Telegram readback timed out".to_owned(),
                updated_at_secs: NOW,
            },
        );
        let unknown_eval = evaluate_effective_subject(
            &entry,
            &moderation,
            "proj-alpha",
            RESOURCE_ALPHA_PRIMARY,
            TARGET_SUBJECT,
            NOW,
        );
        assert_eq!(unknown_eval.effective_state, EffectiveState::UnknownExternal);
        assert_eq!(
            unknown_eval.external_readback_state,
            ExternalReadbackState::Unknown
        );
        assert!(unknown_eval.raise_rights_deferred);
        assert!(unknown_eval.blocking_causes.is_empty());
        assert!(unknown_eval.external_denies.is_empty());
        assert!(unknown_eval.explanation.is_ascii());
    }

    #[test]
    fn handle_effective_read_enforces_rbac_tenant_isolation_and_wire_schema() {
        let (mut authority, entry, moderation) = seeded_fixture();
        // Give member active membership in proj-alpha so tenant visibility passes,
        // proving role-free capability check returns 403 FORBIDDEN (not 404).
        authority.memberships.insert(
            "mem-alpha-member-1".to_owned(),
            crate::authority::model::Membership {
                id: "mem-alpha-member-1".to_owned(),
                project_id: "proj-alpha".to_owned(),
                subject_id: MEMBER_ID.to_owned(),
                role: crate::authority::model::Role::Member,
                epoch: 1,
                version: 1,
                status: crate::authority::model::Status::Active,
            },
        );

        let req = json!({
            "request_id": "req-eff-1",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "subject_id": SUBJECT_EXTDENY,
                "at_utc": format_utc_rfc3339(NOW),
            }
        });

        // 1. Member without ModerationRead -> 403 FORBIDDEN.
        let member_ctx = make_ctx(MEMBER_ID, "STANDARD", NOW);
        let err_member =
            handle_effective_read(&authority, &entry, &moderation, &member_ctx, &req)
                .expect_err("member must be forbidden");
        assert_eq!(err_member.status, 403);

        // 2. Foreign owner on proj-alpha -> 404 NOT_FOUND.
        let foreign_ctx = make_ctx(FOREIGN_ID, "STANDARD", NOW);
        let err_foreign =
            handle_effective_read(&authority, &entry, &moderation, &foreign_ctx, &req)
                .expect_err("foreign tenant must be isolated");
        assert_eq!(err_foreign.status, 404);

        // 3. Owner reading foreign resource -> 404 NOT_FOUND.
        let owner_ctx = make_ctx(OWNER_ID, "STANDARD", NOW);
        let req_foreign_res = json!({
            "request_id": "req-eff-foreign-res",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "resource_id": RESOURCE_BETA_PRIMARY,
                "subject_id": SUBJECT_EXTDENY,
            }
        });
        let err_res =
            handle_effective_read(&authority, &entry, &moderation, &owner_ctx, &req_foreign_res)
                .expect_err("foreign resource must return 404");
        assert_eq!(err_res.status, 404);

        // 4. Bootstrap session -> 403 FORBIDDEN.
        let boot_ctx = make_ctx(OWNER_ID, "BOOTSTRAP_RESTRICTED", NOW);
        let err_boot = handle_effective_read(&authority, &entry, &moderation, &boot_ctx, &req)
            .expect_err("bootstrap session must be forbidden");
        assert_eq!(err_boot.status, 403);

        // 5. Authorized owner read succeeds with exact wire keys and ASCII explanation.
        let out = handle_effective_read(&authority, &entry, &moderation, &owner_ctx, &req)
            .expect("owner read succeeds");
        assert!(!out.mutated);
        let res = &out.envelope["result"];
        assert_eq!(res["subject_id"], SUBJECT_EXTDENY);
        assert_eq!(res["resource_id"], RESOURCE_ALPHA_PRIMARY);
        assert_eq!(res["evaluated_at"], format_utc_rfc3339(NOW));
        assert_eq!(res["effective_state"], "RESTRICTED");
        assert_eq!(res["dimensions"]["send_messages"], false);
        assert_eq!(res["dimensions"]["send_media"], false);
        assert_eq!(res["dimensions"]["join"], false);
        assert_eq!(res["blocking_causes"], json!(["EXTERNAL_MANUAL_DENY"]));
        assert_eq!(res["external_readback_state"], "CONFIRMED");
        assert_eq!(res["external_denies"], json!(["EXTERNAL_MANUAL_DENY"]));
        assert_eq!(res["raise_rights_deferred"], false);
        assert!(res["explanation"].as_str().expect("explanation").is_ascii());
    }
}
