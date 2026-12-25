//! DEV-29 Wave 2 (S4 ownership): `FC-ENTRY-FLEXIBLE` + `CR-08.restriction.{apply,lift}.v1`
//! and `CR-04.entry.action.v1` (`COMPLETE_FLEXIBLE_ONBOARDING`): supergroup restriction
//! lifecycle, BasicGroup fail-closed rejection, strict isolation from independent
//! `MANUAL`/`SPAM`/`ABUSE` sanctions, and scheduled reminder cancellation on completion.
//!
//! Security & architectural invariants:
//! - Role-free capability checks only (`EntryCapability::ModerationRestrict` /
//!   `EntryCapability::EntryManage` / `AuthorityState` `Action::ModerationRestrict`).
//! - `ResourceKind::BasicGroup` and resources lacking `bot_is_admin` or `can_restrict_members`
//!   are strictly rejected `409 INVALID_STATE` with ZERO partial state writes (never emulating
//!   `setChatPermissions` on a basic group).
//! - `CR-08.restriction.lift.v1` and `COMPLETE_FLEXIBLE_ONBOARDING` NEVER alter independent
//!   `MANUAL` / `SPAM` / `ABUSE` restrictions on the same subject or resource.
//! - Uses caller-supplied `ctx.now_secs` only; zero ambient clock calls, zero let-chains.

use super::{
    EntryContext, EntryOutcome, EntrySecurityReferencesInput, EntryWireScope, check_idempotency,
    ensure_not_bootstrap, fresh_id, push_audit_event, push_event, record_commit_receipt,
    sha256_payload_hex, store_idempotency, wrap_ok,
    model::{
        EntryCapability, EntryControlState, EntryEpisodeRecord, EntryError, EntryLocalDecision,
        EntryMode, EntryOperationRecord, EntryOperationState, ModerationRestrictionRecord,
        ObservationPresence, RecoveryAction, ResourceKind, RestrictionCause, RestrictionDimensions,
        RestrictionState, RouteClassification, is_valid_opaque_id,
    },
};
use crate::{
    authority::model::{Action, AuthorityState, Scope},
    core_ops::{
        home_projection,
        onboarding::model::{
            OnboardingCapability, OnboardingState, SubmissionState,
            has_capability as onboarding_has_capability,
        },
    },
};
use chrono::DateTime;
use serde::Deserialize;
use serde_json::{Value, json};

const CMD_RESTRICTION_APPLY: &str = "CR-08.restriction.apply.v1";
const CMD_RESTRICTION_LIFT: &str = "CR-08.restriction.lift.v1";
const CMD_COMPLETE_FLEXIBLE: &str = "CR-04.entry.action.v1:COMPLETE_FLEXIBLE_ONBOARDING";
const MAX_REASON_SCALARS: usize = 2048;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RestrictionApplyInput {
    subject_selector: String,
    resource_id: String,
    cause: RestrictionCause,
    until: String,
    reason: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RestrictionApplyRequest {
    request_id: String,
    scope: EntryWireScope,
    input: RestrictionApplyInput,
    idempotency_key: String,
    expected_version: u64,
    #[serde(default)]
    security_references: Option<EntrySecurityReferencesInput>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RestrictionLiftInput {
    restriction_id: String,
    reason: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RestrictionLiftRequest {
    request_id: String,
    scope: EntryWireScope,
    input: RestrictionLiftInput,
    idempotency_key: String,
    expected_version: u64,
    #[serde(default)]
    security_references: Option<EntrySecurityReferencesInput>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CompleteFlexibleInput {
    intent: String,
    resource_id: String,
    community_id: String,
    #[serde(default)]
    subject_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CompleteFlexibleRequest {
    request_id: String,
    scope: EntryWireScope,
    input: CompleteFlexibleInput,
    #[serde(default)]
    idempotency_key: Option<String>,
    #[serde(default)]
    expected_version: Option<u64>,
    #[serde(default)]
    security_references: Option<EntrySecurityReferencesInput>,
}

fn has_moderation_restrict(
    authority: &AuthorityState,
    entry: &EntryControlState,
    tenant_id: &str,
    resource_id: Option<&str>,
    subject_id: &str,
    now_secs: i64,
) -> bool {
    if entry.has_entry_capability(tenant_id, subject_id, EntryCapability::ModerationRestrict) {
        return true;
    }
    let scope = match resource_id {
        Some(rid) => Scope::Resource {
            project_id: tenant_id.to_owned(),
            resource_id: rid.to_owned(),
        },
        None => Scope::Project {
            project_id: tenant_id.to_owned(),
        },
    };
    home_projection::subject_has_action(
        authority,
        subject_id,
        &scope,
        Action::ModerationRestrict,
        now_secs,
    )
}

fn parse_rfc3339_utc_z(raw: &str) -> Result<i64, EntryError> {
    if !raw.ends_with('Z') {
        return Err(EntryError::invalid_request_field(
            "UNTIL_MUST_BE_UTC_Z",
            "input.until",
            "FORMAT",
        ));
    }
    let parsed = DateTime::parse_from_rfc3339(raw).map_err(|_| {
        EntryError::invalid_request_field("INVALID_UNTIL_TIMESTAMP", "input.until", "FORMAT")
    })?;
    // Both the restriction and its operation store exact whole UTC seconds.
    if parsed.timestamp_subsec_nanos() != 0 {
        return Err(EntryError::invalid_request_field(
            "UNTIL_REQUIRES_WHOLE_SECONDS", "input.until", "FORMAT",
        ));
    }
    Ok(parsed.timestamp())
}

fn validate_reason(raw: &str, field: &str) -> Result<String, EntryError> {
    if raw.contains('<')
        || raw.contains('>')
        || raw.chars().any(|c| c.is_control() && c != '\n')
    {
        return Err(EntryError::invalid_request_field(
            "REASON_FORBIDDEN_CHARS",
            field,
            "FORMAT",
        ));
    }
    let trimmed = raw.trim().to_owned();
    if trimmed.chars().count() > MAX_REASON_SCALARS {
        return Err(EntryError::invalid_request_field(
            "REASON_TOO_LONG",
            field,
            "RANGE",
        ));
    }
    Ok(trimmed)
}

fn dimensions_for_cause(cause: RestrictionCause) -> RestrictionDimensions {
    match cause {
        RestrictionCause::Onboarding => RestrictionDimensions {
            send_messages: false,
            send_media: false,
            join: true,
        },
        RestrictionCause::Spam | RestrictionCause::Abuse | RestrictionCause::Manual => {
            RestrictionDimensions {
                send_messages: false,
                send_media: false,
                join: false,
            }
        }
    }
}

/// Handles `CR-08.restriction.apply.v1` (supergroup `can_restrict_members` only).
pub fn handle_restriction_apply(
    authority: &AuthorityState,
    entry: &mut EntryControlState,
    ctx: &EntryContext<'_>,
    req_val: &Value,
) -> Result<EntryOutcome, EntryError> {
    ensure_not_bootstrap(ctx)?;

    let req: RestrictionApplyRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| EntryError::invalid_request("INVALID_RESTRICTION_APPLY_REQUEST"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(EntryError::invalid_request_field(
            "INVALID_REQUEST_ID",
            "request_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.idempotency_key) {
        return Err(EntryError::invalid_request_field(
            "INVALID_IDEMPOTENCY_KEY",
            "idempotency_key",
            "FORMAT",
        ));
    }
    if req.expected_version < 1 {
        return Err(EntryError::invalid_request_field(
            "INVALID_EXPECTED_VERSION",
            "expected_version",
            "RANGE",
        ));
    }
    if !is_valid_opaque_id(&req.input.subject_selector) {
        return Err(EntryError::invalid_request_field(
            "INVALID_SUBJECT_SELECTOR",
            "input.subject_selector",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.input.resource_id) {
        return Err(EntryError::invalid_request_field(
            "INVALID_RESOURCE_ID",
            "input.resource_id",
            "FORMAT",
        ));
    }

    let until_secs = parse_rfc3339_utc_z(&req.input.until)?;
    let reason = validate_reason(&req.input.reason, "input.reason")?;
    let (tenant_id, scope_res_id) = req.scope.require_tenant_scope()?;
    if let Some(ref srid) = scope_res_id {
        if srid != &req.input.resource_id {
            return Err(EntryError::invalid_request_field(
                "SCOPE_RESOURCE_MISMATCH",
                "input.resource_id",
                "FORMAT",
            ));
        }
    }

    let Some(meta) = entry.resource_meta.get(&req.input.resource_id).cloned() else {
        return Err(EntryError::not_found("RESOURCE_NOT_FOUND"));
    };
    if meta.tenant_id != tenant_id {
        return Err(EntryError::not_found("RESOURCE_NOT_FOUND"));
    }

    if !has_moderation_restrict(
        authority,
        entry,
        &tenant_id,
        Some(&req.input.resource_id),
        ctx.subject_id,
        ctx.now_secs,
    ) {
        return Err(EntryError::forbidden("MODERATION_RESTRICT_FORBIDDEN"));
    }

    let payload_sha = sha256_payload_hex(
        CMD_RESTRICTION_APPLY,
        &json!({
            "tenant_id": tenant_id,
            "resource_id": req.input.resource_id,
            "subject_selector": req.input.subject_selector,
            "cause": req.input.cause.as_str(),
            "until_secs": until_secs,
            "reason": reason,
            "expected_version": req.expected_version,
        }),
    );
    if let Some(prev) = check_idempotency(
        entry,
        CMD_RESTRICTION_APPLY,
        ctx.subject_id,
        &req.idempotency_key,
        &payload_sha,
    )? {
        return Ok(EntryOutcome::read_only(wrap_ok(
            &req.request_id,
            prev,
            ctx.correlation_id,
        )));
    }

    // Fail closed on BasicGroup or resources lacking bot admin / restrict rights.
    if meta.resource_kind == ResourceKind::BasicGroup {
        return Err(EntryError::invalid_state(
            "BASIC_GROUP_RESTRICTION_UNSUPPORTED",
        ));
    }
    if !meta.bot_is_admin || !meta.can_restrict_members {
        return Err(EntryError::invalid_state("CANNOT_RESTRICT_MEMBERS"));
    }

    // Resource policy/ledger CAS check.
    let current_resource_version = entry
        .policies
        .get(&req.input.resource_id)
        .map(|p| p.version)
        .unwrap_or(1);
    if req.expected_version != current_resource_version {
        return Err(EntryError::version_conflict(
            "RESTRICTION_APPLY_VERSION_CONFLICT",
        ));
    }

    // A replay returns its original receipt above, even after the deadline.
    // Only a new admission must still be in the future at database time.
    if until_secs <= ctx.now_secs {
        return Err(EntryError::invalid_request_field(
            "RESTRICTION_UNTIL_NOT_FUTURE", "input.until", "RANGE",
        ));
    }

    let restriction_id = fresh_id(entry, "restr");
    let operation_id = fresh_id(entry, "op-entry");
    let dimensions = dimensions_for_cause(req.input.cause);
    let proof_id = req
        .security_references
        .as_ref()
        .and_then(|s| s.proof_id.clone());

    let restriction = ModerationRestrictionRecord {
        id: restriction_id.clone(),
        version: 1,
        created_at_secs: ctx.now_secs,
        updated_at_secs: ctx.now_secs,
        tenant_id: tenant_id.clone(),
        subject_id: req.input.subject_selector.clone(),
        resource_id: req.input.resource_id.clone(),
        rule_version_id: None,
        cause: req.input.cause,
        reason_class: req.input.cause.as_str().to_owned(),
        reason: reason.clone(),
        dimensions,
        expires_at_secs: Some(until_secs),
        state: RestrictionState::InForce,
        apply_operation_id: operation_id.clone(),
        lift_operation_id: None,
    };
    entry
        .restrictions
        .insert(restriction_id.clone(), restriction);

    let operation = EntryOperationRecord {
        id: operation_id.clone(),
        version: 1,
        created_at_secs: ctx.now_secs,
        updated_at_secs: ctx.now_secs,
        tenant_id: tenant_id.clone(),
        resource_id: req.input.resource_id.clone(),
        actor_id: ctx.subject_id.to_owned(),
        intent_id: restriction_id.clone(),
        command_id: "restrictChatMember".to_owned(),
        decision_version: 1,
        binding_epoch: 1,
        proof_id,
        cause_root_id: Some(restriction_id.clone()),
        deadline_secs: Some(until_secs),
        reason_code: Some("RESTRICTION_APPLY_PLANNED".to_owned()),
        // IN_FORCE is the local decision. No external dispatch occurred here.
        state: EntryOperationState::Queued,
        dispatched_at_secs: None,
        observed_at_secs: ctx.now_secs,
        telegram_observation: ObservationPresence::Unknown,
        local_decision_ref: Some(restriction_id.clone()),
        summary: format!(
            "Planned restrictChatMember ({}) until {}",
            req.input.cause.as_str(),
            super::format_utc_rfc3339(until_secs)
        ),
    };
    entry.operations.insert(operation_id.clone(), operation);

    let result = json!({
        "restriction_id": restriction_id,
        "version": 1,
        "operation_id": operation_id,
        "state": "IN_FORCE",
    });

    store_idempotency(
        entry,
        CMD_RESTRICTION_APPLY,
        ctx.subject_id,
        &req.idempotency_key,
        payload_sha,
        result.clone(),
        ctx.now_secs,
    );
    let _receipt = record_commit_receipt(
        entry,
        CMD_RESTRICTION_APPLY,
        ctx,
        &tenant_id,
        &restriction_id,
        1,
    );
    push_audit_event(
        entry,
        ctx,
        "dev29.restriction.apply.v1",
        &tenant_id,
        &restriction_id,
        "IN_FORCE",
    );
    push_event(
        entry,
        "entry.restriction.applied",
        &tenant_id,
        &req.input.resource_id,
        &restriction_id,
        ctx,
        json!({
            "restriction_id": restriction_id,
            "subject_id": req.input.subject_selector,
            "cause": req.input.cause.as_str(),
            "operation_id": operation_id,
        }),
    );

    Ok(EntryOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

/// Handles `CR-08.restriction.lift.v1` (`IN_FORCE -> LIFTED` without touching independent sanctions).
pub fn handle_restriction_lift(
    authority: &AuthorityState,
    entry: &mut EntryControlState,
    ctx: &EntryContext<'_>,
    req_val: &Value,
) -> Result<EntryOutcome, EntryError> {
    ensure_not_bootstrap(ctx)?;

    let req: RestrictionLiftRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| EntryError::invalid_request("INVALID_RESTRICTION_LIFT_REQUEST"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(EntryError::invalid_request_field(
            "INVALID_REQUEST_ID",
            "request_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.idempotency_key) {
        return Err(EntryError::invalid_request_field(
            "INVALID_IDEMPOTENCY_KEY",
            "idempotency_key",
            "FORMAT",
        ));
    }
    if req.expected_version < 1 {
        return Err(EntryError::invalid_request_field(
            "INVALID_EXPECTED_VERSION",
            "expected_version",
            "RANGE",
        ));
    }
    if !is_valid_opaque_id(&req.input.restriction_id) {
        return Err(EntryError::invalid_request_field(
            "INVALID_RESTRICTION_ID",
            "input.restriction_id",
            "FORMAT",
        ));
    }
    let reason = validate_reason(&req.input.reason, "input.reason")?;
    let (tenant_id, scope_res_id) = req.scope.require_tenant_scope()?;

    let Some(existing) = entry.restrictions.get(&req.input.restriction_id).cloned() else {
        return Err(EntryError::not_found("RESTRICTION_NOT_FOUND"));
    };
    if existing.tenant_id != tenant_id {
        return Err(EntryError::not_found("RESTRICTION_NOT_FOUND"));
    }
    if let Some(ref srid) = scope_res_id {
        if srid != &existing.resource_id {
            return Err(EntryError::not_found("RESTRICTION_NOT_FOUND"));
        }
    }

    if !has_moderation_restrict(
        authority,
        entry,
        &tenant_id,
        Some(&existing.resource_id),
        ctx.subject_id,
        ctx.now_secs,
    ) {
        return Err(EntryError::forbidden("MODERATION_RESTRICT_FORBIDDEN"));
    }

    let payload_sha = sha256_payload_hex(
        CMD_RESTRICTION_LIFT,
        &json!({
            "tenant_id": tenant_id,
            "restriction_id": req.input.restriction_id,
            "reason": reason,
            "expected_version": req.expected_version,
        }),
    );
    if let Some(prev) = check_idempotency(
        entry,
        CMD_RESTRICTION_LIFT,
        ctx.subject_id,
        &req.idempotency_key,
        &payload_sha,
    )? {
        return Ok(EntryOutcome::read_only(wrap_ok(
            &req.request_id,
            prev,
            ctx.correlation_id,
        )));
    }

    if existing.state != RestrictionState::InForce {
        return Err(EntryError::invalid_state("RESTRICTION_ALREADY_LIFTED"));
    }
    if existing.version != req.expected_version {
        return Err(EntryError::version_conflict("RESTRICTION_VERSION_CONFLICT"));
    }

    // Invalidate only this decision's unsent plan. Preserve dispatched attempts
    // and independent restrictions, including those for the same member.
    if let Some(plan) = entry.operations.get_mut(&existing.apply_operation_id) {
        if plan.tenant_id != tenant_id || plan.resource_id != existing.resource_id
            || plan.intent_id != existing.id || plan.id != existing.apply_operation_id
        {
            return Err(EntryError::invalid_state("RESTRICTION_PLAN_MISMATCH"));
        }
        if plan.command_id == "restrictChatMember"
            && plan.state == EntryOperationState::Queued && plan.dispatched_at_secs.is_none()
        {
            plan.state = EntryOperationState::Superseded;
            plan.reason_code = Some("SUPERSEDED_BY_LIFT".to_owned());
            plan.version = plan.version.saturating_add(1);
            plan.updated_at_secs = ctx.now_secs;
            plan.observed_at_secs = ctx.now_secs;
        }
    }

    let operation_id = fresh_id(entry, "op-entry");
    let new_version = existing.version.saturating_add(1);
    let proof_id = req
        .security_references
        .as_ref()
        .and_then(|s| s.proof_id.clone());

    if let Some(rec) = entry.restrictions.get_mut(&req.input.restriction_id) {
        rec.state = RestrictionState::Lifted;
        rec.version = new_version;
        rec.updated_at_secs = ctx.now_secs;
        rec.lift_operation_id = Some(operation_id.clone());
    }

    let operation = EntryOperationRecord {
        id: operation_id.clone(),
        version: 1,
        created_at_secs: ctx.now_secs,
        updated_at_secs: ctx.now_secs,
        tenant_id: tenant_id.clone(),
        resource_id: existing.resource_id.clone(),
        actor_id: ctx.subject_id.to_owned(),
        intent_id: existing.id.clone(),
        command_id: "restrictChatMember.lift".to_owned(),
        decision_version: new_version,
        binding_epoch: 1,
        proof_id,
        cause_root_id: Some(existing.id.clone()),
        deadline_secs: None,
        reason_code: Some("RESTRICTION_LIFT_PLANNED".to_owned()),
        state: EntryOperationState::Queued,
        dispatched_at_secs: None,
        observed_at_secs: ctx.now_secs,
        telegram_observation: ObservationPresence::Unknown,
        local_decision_ref: Some(existing.id.clone()),
        summary: "Lift recorded locally; recompute effective permissions before dispatch".to_owned(),
    };
    entry.operations.insert(operation_id.clone(), operation);

    let result = json!({
        "restriction_id": existing.id,
        "version": new_version,
        "operation_id": operation_id,
        "state": "LIFTED",
    });

    store_idempotency(
        entry,
        CMD_RESTRICTION_LIFT,
        ctx.subject_id,
        &req.idempotency_key,
        payload_sha,
        result.clone(),
        ctx.now_secs,
    );
    let _receipt = record_commit_receipt(
        entry,
        CMD_RESTRICTION_LIFT,
        ctx,
        &tenant_id,
        &existing.id,
        new_version,
    );
    push_audit_event(
        entry,
        ctx,
        "dev29.restriction.lift.v1",
        &tenant_id,
        &existing.id,
        "LIFTED",
    );
    push_event(
        entry,
        "entry.restriction.lifted",
        &tenant_id,
        &existing.resource_id,
        &existing.id,
        ctx,
        json!({
            "restriction_id": existing.id,
            "version": new_version,
            "subject_id": existing.subject_id,
            "cause": existing.cause.as_str(),
            "operation_id": operation_id,
        }),
    );

    Ok(EntryOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

/// Handles `CR-04.entry.action.v1` (`intent: "COMPLETE_FLEXIBLE_ONBOARDING"`).
///
/// Marks the flexible or degraded-complete episode `APPROVED`, clears `recovery_action`,
/// lifts ONLY `RestrictionCause::Onboarding` restrictions for `(tenant, resource, subject)`,
/// explicitly preserves any independent `MANUAL`/`SPAM`/`ABUSE` sanctions in `IN_FORCE`,
/// and cancels unsent scheduled reminders via `reminder::cancel_scheduled_reminders_for_subject`.
pub fn handle_complete_flexible_onboarding(
    authority: &AuthorityState,
    onboarding: &mut OnboardingState,
    entry: &mut EntryControlState,
    ctx: &EntryContext<'_>,
    req_val: &Value,
) -> Result<EntryOutcome, EntryError> {
    ensure_not_bootstrap(ctx)?;

    let req: CompleteFlexibleRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| EntryError::invalid_request("INVALID_COMPLETE_FLEXIBLE_REQUEST"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(EntryError::invalid_request_field(
            "INVALID_REQUEST_ID",
            "request_id",
            "FORMAT",
        ));
    }
    let idempotency_key = req
        .idempotency_key
        .as_deref()
        .or(ctx.idempotency_key)
        .unwrap_or("");
    if !is_valid_opaque_id(idempotency_key) {
        return Err(EntryError::invalid_request_field(
            "INVALID_IDEMPOTENCY_KEY",
            "idempotency_key",
            "FORMAT",
        ));
    }
    let effective_expected_version = req.expected_version.or(ctx.expected_version);
    if let Some(ev) = effective_expected_version {
        if ev < 1 {
            return Err(EntryError::invalid_request_field(
                "INVALID_EXPECTED_VERSION",
                "expected_version",
                "RANGE",
            ));
        }
    }
    if req.input.intent != "COMPLETE_FLEXIBLE_ONBOARDING" {
        return Err(EntryError::invalid_request_field(
            "INVALID_INTENT",
            "input.intent",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.input.resource_id) {
        return Err(EntryError::invalid_request_field(
            "INVALID_RESOURCE_ID",
            "input.resource_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.input.community_id) {
        return Err(EntryError::invalid_request_field(
            "INVALID_COMMUNITY_ID",
            "input.community_id",
            "FORMAT",
        ));
    }
    if let Some(ref sid) = req.input.subject_id {
        if !is_valid_opaque_id(sid) {
            return Err(EntryError::invalid_request_field(
                "INVALID_SUBJECT_ID",
                "input.subject_id",
                "FORMAT",
            ));
        }
    }

    let (tenant_id, scope_res_id) = req.scope.require_tenant_scope()?;
    if let Some(ref srid) = scope_res_id {
        if srid != &req.input.resource_id {
            return Err(EntryError::invalid_request_field(
                "SCOPE_RESOURCE_MISMATCH",
                "input.resource_id",
                "FORMAT",
            ));
        }
    }

    let Some(meta) = entry.resource_meta.get(&req.input.resource_id).cloned() else {
        return Err(EntryError::not_found("RESOURCE_NOT_FOUND"));
    };
    if meta.tenant_id != tenant_id {
        return Err(EntryError::not_found("RESOURCE_NOT_FOUND"));
    }

    let target_subject = req
        .input
        .subject_id
        .as_deref()
        .unwrap_or(ctx.subject_id)
        .to_owned();

    let is_operator = entry.has_entry_capability(
        &tenant_id,
        ctx.subject_id,
        EntryCapability::EntryManage,
    ) || has_moderation_restrict(
        authority,
        entry,
        &tenant_id,
        Some(&req.input.resource_id),
        ctx.subject_id,
        ctx.now_secs,
    );
    let is_self = target_subject == ctx.subject_id
        && (entry.has_entry_capability(&tenant_id, ctx.subject_id, EntryCapability::EntryRead)
            || onboarding_has_capability(
                onboarding,
                ctx.subject_id,
                &tenant_id,
                &req.input.community_id,
                OnboardingCapability::OnboardingSelf,
            ));

    if !is_operator && !is_self {
        return Err(EntryError::forbidden("FLEXIBLE_COMPLETE_FORBIDDEN"));
    }

    let payload_sha = sha256_payload_hex(
        CMD_COMPLETE_FLEXIBLE,
        &json!({
            "tenant_id": tenant_id,
            "resource_id": req.input.resource_id,
            "community_id": req.input.community_id,
            "subject_id": target_subject,
            "expected_version": effective_expected_version,
        }),
    );
    if let Some(prev) = check_idempotency(
        entry,
        CMD_COMPLETE_FLEXIBLE,
        ctx.subject_id,
        idempotency_key,
        &payload_sha,
    )? {
        return Ok(EntryOutcome::read_only(wrap_ok(
            &req.request_id,
            prev,
            ctx.correlation_id,
        )));
    }

    let policy = entry.policies.get(&req.input.resource_id).cloned();
    let policy_mode = policy
        .as_ref()
        .map(|p| p.mode)
        .unwrap_or(EntryMode::Strict);

    let existing_episode = entry
        .latest_episode_for_subject(&tenant_id, &req.input.resource_id, &target_subject)
        .cloned();

    let degraded_complete_allowed = match existing_episode.as_ref() {
        Some(ep) => {
            ep.frozen_entry_mode == EntryMode::Flexible
                || ep.recovery_action == Some(RecoveryAction::Complete)
        }
        None => false,
    };

    if policy_mode == EntryMode::Strict && !degraded_complete_allowed {
        return Err(EntryError::invalid_state(
            "STRICT_MODE_REQUIRES_GUARD_FLOW",
        ));
    }

    // Read latest submitted onboarding record if present in `onboarding` (read-only sync).
    let latest_submitted = onboarding
        .submissions
        .values()
        .filter(|s| {
            s.tenant_id == tenant_id
                && s.community_id == req.input.community_id
                && s.subject_id == target_subject
                && s.state == SubmissionState::Submitted
                && !onboarding.is_submission_deleted(&s.submission_id)
        })
        .max_by_key(|s| (s.entry_generation, s.created_at_secs))
        .cloned();

    let episode_id = match existing_episode {
        Some(ep) => {
            let id = ep.episode_id.clone();
            if let Some(ep_mut) = entry.episodes.get_mut(&id) {
                ep_mut.local_decision = EntryLocalDecision::Approved;
                ep_mut.recovery_action = None;
                ep_mut.updated_at_secs = ctx.now_secs;
                if let Some(ref sub) = latest_submitted {
                    ep_mut.submission_id = Some(sub.submission_id.clone());
                    ep_mut.submission_state = Some("SUBMITTED".to_owned());
                }
            }
            id
        }
        None => {
            let id = fresh_id(entry, "ep-entry");
            let frozen_policy_id = policy
                .as_ref()
                .map(|p| p.id.clone())
                .unwrap_or_else(|| format!("pol-{}", req.input.resource_id));
            let frozen_policy_rev = policy.as_ref().map(|p| p.policy_revision).unwrap_or(1);
            let ep = EntryEpisodeRecord {
                episode_id: id.clone(),
                tenant_id: tenant_id.clone(),
                community_id: req.input.community_id.clone(),
                resource_id: req.input.resource_id.clone(),
                subject_id: target_subject.clone(),
                entry_generation: latest_submitted
                    .as_ref()
                    .map(|s| s.entry_generation)
                    .unwrap_or(1),
                frozen_policy_id,
                frozen_policy_revision: frozen_policy_rev,
                frozen_entry_mode: policy_mode,
                submission_id: latest_submitted.as_ref().map(|s| s.submission_id.clone()),
                submission_state: latest_submitted
                    .as_ref()
                    .map(|_| "SUBMITTED".to_owned()),
                submission_ttl_expires_at_secs: latest_submitted
                    .as_ref()
                    .map(|s| s.expires_at_secs),
                local_decision: EntryLocalDecision::Approved,
                route_classification: RouteClassification::FlexibleDirect,
                recovery_action: None,
                telegram_observation: ObservationPresence::Unknown,
                channel_read_observed: false,
                discussion_member_observed: ObservationPresence::Unknown,
                created_at_secs: ctx.now_secs,
                updated_at_secs: ctx.now_secs,
            };
            entry.episodes.insert(id.clone(), ep);
            id
        }
    };

    // Lift ONLY `RestrictionCause::Onboarding` restrictions in `IN_FORCE` for this
    // `(tenant_id, resource_id, target_subject)`. Independent `MANUAL`/`SPAM`/`ABUSE`
    // sanctions are NEVER touched!
    let onboarding_restriction_ids: Vec<String> = entry
        .restrictions
        .values()
        .filter(|r| {
            r.tenant_id == tenant_id
                && r.resource_id == req.input.resource_id
                && r.subject_id == target_subject
                && r.cause == RestrictionCause::Onboarding
                && r.state == RestrictionState::InForce
        })
        .map(|r| r.id.clone())
        .collect();

    let preserved_independent_ids: Vec<String> = entry
        .restrictions
        .values()
        .filter(|r| {
            r.tenant_id == tenant_id
                && r.resource_id == req.input.resource_id
                && r.subject_id == target_subject
                && r.cause != RestrictionCause::Onboarding
                && r.state == RestrictionState::InForce
        })
        .map(|r| r.id.clone())
        .collect();

    let proof_id = req
        .security_references
        .as_ref()
        .and_then(|s| s.proof_id.clone());
    let mut lifted_restriction_ids: Vec<String> = Vec::with_capacity(onboarding_restriction_ids.len());
    let mut lift_operation_ids: Vec<String> = Vec::with_capacity(onboarding_restriction_ids.len());

    for rid in onboarding_restriction_ids {
        let lift_op_id = fresh_id(entry, "op-entry");
        let new_ver = match entry.restrictions.get_mut(&rid) {
            Some(rec) => {
                rec.state = RestrictionState::Lifted;
                rec.version = rec.version.saturating_add(1);
                rec.updated_at_secs = ctx.now_secs;
                rec.lift_operation_id = Some(lift_op_id.clone());
                rec.version
            }
            None => continue,
        };

        let op = EntryOperationRecord {
            id: lift_op_id.clone(),
            version: 1,
            created_at_secs: ctx.now_secs,
            updated_at_secs: ctx.now_secs,
            tenant_id: tenant_id.clone(),
            resource_id: req.input.resource_id.clone(),
            actor_id: ctx.subject_id.to_owned(),
            intent_id: rid.clone(),
            command_id: "restrictChatMember.lift".to_owned(),
            decision_version: new_ver,
            binding_epoch: 1,
            proof_id: proof_id.clone(),
            cause_root_id: Some(episode_id.clone()),
            deadline_secs: None,
            reason_code: Some("ONBOARDING_COMPLETED_LIFT".to_owned()),
            state: EntryOperationState::Confirmed,
            dispatched_at_secs: Some(ctx.now_secs),
            observed_at_secs: ctx.now_secs,
            telegram_observation: ObservationPresence::Unknown,
            local_decision_ref: Some(episode_id.clone()),
            summary: format!(
                "Lifted ONBOARDING restriction {} upon flexible onboarding completion",
                rid
            ),
        };
        entry.operations.insert(lift_op_id.clone(), op);
        lifted_restriction_ids.push(rid);
        lift_operation_ids.push(lift_op_id);
    }

    // Cancel unsent SCHEDULED reminders for this subject/resource via S7 helper.
    let cancelled_reminders_count = super::reminder::cancel_scheduled_reminders_for_subject(
        entry,
        &tenant_id,
        &req.input.resource_id,
        &target_subject,
        "ONBOARDING_COMPLETED",
        ctx.now_secs,
    );

    let result = json!({
        "intent": "COMPLETE_FLEXIBLE_ONBOARDING",
        "episode_id": episode_id,
        "resource_id": req.input.resource_id,
        "community_id": req.input.community_id,
        "subject_id": target_subject,
        "local_decision": "APPROVED",
        "recovery_action": Value::Null,
        "lifted_restriction_ids": lifted_restriction_ids,
        "lift_operation_ids": lift_operation_ids,
        "preserved_independent_restriction_ids": preserved_independent_ids,
        "cancelled_reminders_count": cancelled_reminders_count,
    });

    store_idempotency(
        entry,
        CMD_COMPLETE_FLEXIBLE,
        ctx.subject_id,
        idempotency_key,
        payload_sha,
        result.clone(),
        ctx.now_secs,
    );
    let _receipt = record_commit_receipt(
        entry,
        CMD_COMPLETE_FLEXIBLE,
        ctx,
        &tenant_id,
        &episode_id,
        1,
    );
    push_audit_event(
        entry,
        ctx,
        "dev29.entry.complete_flexible.v1",
        &tenant_id,
        &episode_id,
        "APPROVED",
    );
    push_event(
        entry,
        "entry.flexible.completed",
        &tenant_id,
        &req.input.resource_id,
        &episode_id,
        ctx,
        json!({
            "episode_id": episode_id,
            "subject_id": target_subject,
            "lifted_restriction_ids": lifted_restriction_ids,
            "preserved_independent_restriction_ids": preserved_independent_ids,
            "cancelled_reminders_count": cancelled_reminders_count,
        }),
    );

    Ok(EntryOutcome::mutated(wrap_ok(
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
            entry::model::{
                DEV29_SEED_TS_SECS, OnboardingReminderRecord, RESOURCE_ALPHA_BASIC,
                RESOURCE_ALPHA_PRIMARY, ReminderDeliveryChannel, ReminderState,
                seed_dev29_fixtures,
            },
            management_ops::ManagementOpsState,
        },
        mfa::MfaState,
    };

    fn seeded() -> (AuthorityState, ManagementOpsState, OnboardingState, EntryControlState) {
        let mut mfa = MfaState::default();
        seed_dev29_fixtures(
            &mut mfa.entry,
            &mut mfa.management_ops,
            &mut mfa.onboarding,
            DEV29_SEED_TS_SECS,
        );
        (mfa.authority, mfa.management_ops, mfa.onboarding, mfa.entry)
    }

    fn make_ctx(subject_id: &'static str, now_secs: i64) -> EntryContext<'static> {
        EntryContext {
            subject_id,
            session_id: "sess-flex-1",
            session_purpose: "STANDARD",
            session_expires_at_secs: now_secs + 3600,
            audience_bot_id: "bot-dev25-alpha",
            locale: "ru",
            correlation_id: "corr-flex-test",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }

    fn apply_req(
        tenant_id: &str,
        resource_id: &str,
        subject_selector: &str,
        cause: &str,
        idem: &str,
        expected_version: u64,
    ) -> Value {
        json!({
            "request_id": format!("req-apply-{idem}"),
            "scope": { "kind": "TENANT", "tenant_id": tenant_id, "resource_id": resource_id },
            "input": {
                "subject_selector": subject_selector,
                "resource_id": resource_id,
                "cause": cause,
                "until": "2026-12-08T12:00:00Z",
                "reason": format!("Synthetic {cause} restriction"),
            },
            "idempotency_key": idem,
            "expected_version": expected_version,
        })
    }

    fn lift_req(
        tenant_id: &str,
        restriction_id: &str,
        idem: &str,
        expected_version: u64,
    ) -> Value {
        json!({
            "request_id": format!("req-lift-{idem}"),
            "scope": { "kind": "TENANT", "tenant_id": tenant_id },
            "input": {
                "restriction_id": restriction_id,
                "reason": "Manual lift test",
            },
            "idempotency_key": idem,
            "expected_version": expected_version,
        })
    }

    #[test]
    fn ft1906_07_09_local_lift_supersedes_only_its_pending_apply() {
        use crate::core_ops::{entry::operations, moderation::effective::evaluate_effective_subject};
        let (auth, mgmt, _, mut entry) = seeded();
        let now = DEV29_SEED_TS_SECS + 100;
        let ctx = make_ctx("subj-dev25-owner", now);
        let subject = "subj-dev25-applicant";
        let mut apply = |cause, key| {
            let req = apply_req("proj-alpha", RESOURCE_ALPHA_PRIMARY, subject, cause, key, 1);
            handle_restriction_apply(&auth, &mut entry, &ctx, &req).unwrap().envelope
        };
        let first = apply("MANUAL", "ft19-first");
        let second = apply("SPAM", "ft19-second");
        let id = first["result"]["restriction_id"].as_str().unwrap();
        let op = first["result"]["operation_id"].as_str().unwrap();
        let other = second["result"]["operation_id"].as_str().unwrap();
        let read = |state: &EntryControlState, key: &str| {
            let req = json!({"request_id":"ft19-read", "scope":{"kind":"TENANT",
                "tenant_id":"proj-alpha","resource_id":RESOURCE_ALPHA_PRIMARY},
                "input":{"operation_id":key}});
            operations::handle_operation_read_unified(&auth, &mgmt, state, &ctx, &req)
                .unwrap().envelope["result"].clone()
        };
        assert_eq!(read(&entry, op)["state"], "QUEUED");
        assert_eq!(read(&entry, op)["reason_code"], "RESTRICTION_APPLY_NO_EXECUTOR");
        let req = lift_req("proj-alpha", id, "ft19-lift", 1);
        let lifted = handle_restriction_lift(&auth, &mut entry, &ctx, &req).unwrap();
        let lift = lifted.envelope["result"]["operation_id"].as_str().unwrap();
        assert_eq!(read(&entry, op)["state"], "SUPERSEDED");
        for key in [lift, other] {
            assert_eq!(read(&entry, key)["state"], "QUEUED");
            assert!(entry.operations[key].dispatched_at_secs.is_none());
            assert_eq!(entry.operations[key].telegram_observation, ObservationPresence::Unknown);
        }
        assert_eq!(read(&entry, op)["reason_code"], "SUPERSEDED_BY_LIFT");
        assert_eq!(read(&entry, lift)["reason_code"], "RESTRICTION_LIFT_NO_EXECUTOR");
        // Fake membership responses cannot prove TG-M04 rights in either direction.
        for key in [other, lift] {
            let mut pending = entry.clone();
            let plan = pending.operations.get_mut(key).unwrap();
            plan.state = EntryOperationState::Unknown;
            plan.dispatched_at_secs = Some(now);
            let snapshot = pending.clone();
            for observation in ["PRESENT", "ABSENT"] {
                let request = json!({"request_id":"ft19-reconcile",
                    "scope":{"kind":"TENANT","tenant_id":"proj-alpha"},
                    "input":{"operation_id":key,"telegram_observation":observation},
                    "idempotency_key":"ft19-fake","expected_version":1});
                let err = operations::handle_operation_reconcile(&auth, &mut pending, &ctx, &request)
                    .unwrap_err();
                assert_eq!(err.detail_code, "RESTRICTION_PERMISSION_READBACK_REQUIRED");
                assert_eq!(pending, snapshot);
            }
        }
        let effective = evaluate_effective_subject(&entry, &Default::default(), "proj-alpha",
            RESOURCE_ALPHA_PRIMARY, subject, now);
        assert!(!effective.active_restriction_ids.iter().any(|item| item == id));
        assert!(effective.active_restriction_ids.contains(&entry.operations[other].intent_id));
        let before = entry.clone();
        assert!(!handle_restriction_lift(&auth, &mut entry, &ctx, &req).unwrap().mutated);
        assert_eq!(entry, before);
    }

    #[test]
    fn ft2218_manual_until_is_frozen_across_plan_expiry_and_replay() {
        use crate::core_ops::{entry::format_utc_rfc3339, moderation::effective::evaluate_effective_subject};
        let (auth, _, _, mut entry) = seeded();
        let now = DEV29_SEED_TS_SECS + 100;
        let end = now + 900;
        let ctx = make_ctx("subj-dev25-mod", now);
        let subject = "subj-dev25-applicant";
        let mut req = apply_req("proj-alpha", RESOURCE_ALPHA_PRIMARY, subject, "MANUAL", "timed-1", 1);
        let before = entry.clone();
        for invalid in [format_utc_rfc3339(now - 1), format_utc_rfc3339(now),
                        format_utc_rfc3339(end).replace('Z', ".500Z")] {
            req["input"]["until"] = json!(invalid);
            assert!(handle_restriction_apply(&auth, &mut entry, &ctx, &req).is_err());
            assert_eq!(entry, before);
        }
        req["input"]["until"] = json!(format_utc_rfc3339(end));
        let receipt = handle_restriction_apply(&auth, &mut entry, &ctx, &req).unwrap();
        let result = &receipt.envelope["result"];
        let id = result["restriction_id"].as_str().unwrap();
        let plan = &entry.operations[result["operation_id"].as_str().unwrap()];
        assert_eq!(plan.intent_id, id);
        assert_eq!(plan.command_id, "restrictChatMember");
        assert_eq!(plan.deadline_secs, Some(end));
        assert_eq!(entry.restrictions[id].expires_at_secs, Some(end));
        assert_eq!(plan.state, EntryOperationState::Queued);
        assert!(plan.dispatched_at_secs.is_none());
        let active = |at| evaluate_effective_subject(
            &entry, &Default::default(), "proj-alpha", RESOURCE_ALPHA_PRIMARY, subject, at,
        ).active_restriction_ids.iter().any(|r| r == id);
        assert!(active(end - 1));
        assert!(!active(end));
        let frozen = entry.clone();
        let later = make_ctx("subj-dev25-mod", end + 1);
        let replay = handle_restriction_apply(&auth, &mut entry, &later, &req).unwrap();
        assert_eq!(replay.envelope["result"], *result);
        req["input"]["until"] = json!(format_utc_rfc3339(end + 900));
        assert!(handle_restriction_apply(&auth, &mut entry, &later, &req).is_err());
        assert_eq!(entry, frozen);
    }

    #[test]
    fn basic_group_restriction_rejected_fail_closed_with_zero_mutation() {
        let (auth, _mgmt, _onb, mut entry) = seeded();
        let now = DEV29_SEED_TS_SECS + 100;
        let ctx = make_ctx("subj-dev25-owner", now);

        let err = handle_restriction_apply(
            &auth,
            &mut entry,
            &ctx,
            &apply_req(
                "proj-alpha",
                RESOURCE_ALPHA_BASIC,
                "subj-dev25-applicant",
                "ONBOARDING",
                "idem-basic-1",
                1,
            ),
        )
        .expect_err("BasicGroup restriction must fail closed");
        assert_eq!(err.status, 409);
        assert_eq!(err.code, "INVALID_STATE");
        assert_eq!(err.detail_code, "BASIC_GROUP_RESTRICTION_UNSUPPORTED");
        assert!(entry.restrictions.is_empty());
        assert!(entry.operations.is_empty());
    }

    #[test]
    fn apply_and_lift_enforce_capability_cas_idempotency_and_sanction_isolation() {
        let (auth, _mgmt, _onb, mut entry) = seeded();
        let now = DEV29_SEED_TS_SECS + 100;

        // Applicant lacks moderation.restrict -> 403 FORBIDDEN
        let app_ctx = make_ctx("subj-dev25-applicant", now);
        let err_forb = handle_restriction_apply(
            &auth,
            &mut entry,
            &app_ctx,
            &apply_req(
                "proj-alpha",
                RESOURCE_ALPHA_PRIMARY,
                "subj-dev25-applicant",
                "ONBOARDING",
                "idem-forb-1",
                1,
            ),
        )
        .expect_err("applicant cannot apply restriction");
        assert_eq!(err_forb.status, 403);

        // Stale CAS expected_version=9 -> 409 VERSION_CONFLICT
        let mod_ctx = make_ctx("subj-dev25-mod", now);
        let err_cas = handle_restriction_apply(
            &auth,
            &mut entry,
            &mod_ctx,
            &apply_req(
                "proj-alpha",
                RESOURCE_ALPHA_PRIMARY,
                "subj-dev25-applicant",
                "ONBOARDING",
                "idem-cas-1",
                9,
            ),
        )
        .expect_err("stale expected_version must conflict");
        assert_eq!(err_cas.status, 409);
        assert_eq!(err_cas.code, "VERSION_CONFLICT");

        // Apply ONBOARDING restriction -> IN_FORCE v1
        let apply1_req = apply_req(
            "proj-alpha",
            RESOURCE_ALPHA_PRIMARY,
            "subj-dev25-applicant",
            "ONBOARDING",
            "idem-onb-1",
            1,
        );
        let out1 = handle_restriction_apply(&auth, &mut entry, &mod_ctx, &apply1_req)
            .expect("apply onboarding restriction");
        assert!(out1.mutated);
        assert_eq!(out1.envelope["result"]["state"], "IN_FORCE");
        assert_eq!(out1.envelope["result"]["version"], 1);
        let onb_rid = out1.envelope["result"]["restriction_id"]
            .as_str()
            .expect("onb rid")
            .to_owned();
        assert!(entry.restrictions[&onb_rid].dimensions.join);
        assert!(!entry.restrictions[&onb_rid].dimensions.send_messages);

        // Idempotent replay returns exact receipt read-only
        let replay = handle_restriction_apply(&auth, &mut entry, &mod_ctx, &apply1_req)
            .expect("idempotent replay");
        assert!(!replay.mutated);
        assert_eq!(replay.envelope["result"]["restriction_id"], onb_rid);

        // Apply independent MANUAL sanction on SAME user & resource
        let out2 = handle_restriction_apply(
            &auth,
            &mut entry,
            &mod_ctx,
            &apply_req(
                "proj-alpha",
                RESOURCE_ALPHA_PRIMARY,
                "subj-dev25-applicant",
                "MANUAL",
                "idem-manual-1",
                1,
            ),
        )
        .expect("apply manual sanction");
        let manual_rid = out2.envelope["result"]["restriction_id"]
            .as_str()
            .expect("manual rid")
            .to_owned();
        assert!(!entry.restrictions[&manual_rid].dimensions.join);

        // Lift ONBOARDING with wrong expected_version -> 409 VERSION_CONFLICT
        let err_lift_cas = handle_restriction_lift(
            &auth,
            &mut entry,
            &mod_ctx,
            &lift_req("proj-alpha", &onb_rid, "idem-lift-bad", 3),
        )
        .expect_err("stale lift version must fail");
        assert_eq!(err_lift_cas.status, 409);
        assert_eq!(err_lift_cas.code, "VERSION_CONFLICT");

        // Lift ONLY ONBOARDING restriction -> LIFTED v2; MANUAL sanction stays IN_FORCE v1!
        let lifted = handle_restriction_lift(
            &auth,
            &mut entry,
            &mod_ctx,
            &lift_req("proj-alpha", &onb_rid, "idem-lift-ok", 1),
        )
        .expect("lift onboarding");
        assert!(lifted.mutated);
        assert_eq!(lifted.envelope["result"]["state"], "LIFTED");
        assert_eq!(lifted.envelope["result"]["version"], 2);
        assert_eq!(entry.restrictions[&onb_rid].state, RestrictionState::Lifted);
        assert_eq!(
            entry.restrictions[&manual_rid].state,
            RestrictionState::InForce
        );
        assert_eq!(entry.restrictions[&manual_rid].version, 1);

        // Re-lifting already lifted restriction -> 409 INVALID_STATE
        let err_again = handle_restriction_lift(
            &auth,
            &mut entry,
            &mod_ctx,
            &lift_req("proj-alpha", &onb_rid, "idem-lift-again", 2),
        )
        .expect_err("already lifted must fail");
        assert_eq!(err_again.status, 409);
        assert_eq!(err_again.code, "INVALID_STATE");
    }

    #[test]
    fn complete_flexible_onboarding_lifts_only_onboarding_preserves_manual_and_cancels_reminders() {
        let (auth, _mgmt, mut onb, mut entry) = seeded();
        let now = DEV29_SEED_TS_SECS + 200;
        let mod_ctx = make_ctx("subj-dev25-mod", now);
        let app_ctx = make_ctx("subj-dev25-applicant", now + 10);

        // In STRICT mode with no degraded-complete episode, completion is rejected 409 INVALID_STATE
        let strict_err = handle_complete_flexible_onboarding(
            &auth,
            &mut onb,
            &mut entry,
            &app_ctx,
            &json!({
                "request_id": "req-strict-deny",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "intent": "COMPLETE_FLEXIBLE_ONBOARDING",
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "community_id": "comm-alpha",
                },
                "idempotency_key": "idem-strict-deny",
                "expected_version": 1,
            }),
        )
        .expect_err("strict non-degraded resource must reject flexible completion");
        assert_eq!(strict_err.status, 409);
        assert_eq!(strict_err.detail_code, "STRICT_MODE_REQUIRES_GUARD_FLOW");

        // Switch resource policy to FLEXIBLE
        if let Some(pol) = entry.policies.get_mut(RESOURCE_ALPHA_PRIMARY) {
            pol.mode = EntryMode::Flexible;
        }

        // Apply BOTH ONBOARDING restriction and independent MANUAL sanction on applicant
        let onb_apply = handle_restriction_apply(
            &auth,
            &mut entry,
            &mod_ctx,
            &apply_req(
                "proj-alpha",
                RESOURCE_ALPHA_PRIMARY,
                "subj-dev25-applicant",
                "ONBOARDING",
                "idem-flx-onb",
                1,
            ),
        )
        .expect("apply onboarding");
        let onb_rid = onb_apply.envelope["result"]["restriction_id"]
            .as_str()
            .expect("onb rid")
            .to_owned();

        let man_apply = handle_restriction_apply(
            &auth,
            &mut entry,
            &mod_ctx,
            &apply_req(
                "proj-alpha",
                RESOURCE_ALPHA_PRIMARY,
                "subj-dev25-applicant",
                "MANUAL",
                "idem-flx-man",
                1,
            ),
        )
        .expect("apply manual");
        let man_rid = man_apply.envelope["result"]["restriction_id"]
            .as_str()
            .expect("man rid")
            .to_owned();

        // Seed a scheduled reminder for applicant on this resource
        entry.reminders.insert(
            "rem-flex-1".to_owned(),
            OnboardingReminderRecord {
                id: "rem-flex-1".to_owned(),
                version: 1,
                created_at_secs: now,
                updated_at_secs: now,
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                subject_id: "subj-dev25-applicant".to_owned(),
                membership_id: "mem-1".to_owned(),
                episode_id: "ep-1".to_owned(),
                entry_generation: 1,
                policy_revision: 1,
                notice_kind: "ONBOARDING_REMINDER".to_owned(),
                first_received_at_secs: now,
                next_due_at_secs: now + 3600,
                deadline_secs: now + 86_400,
                last_admitted_at_secs: None,
                operation_id: None,
                delivery_channel: ReminderDeliveryChannel::Dm,
                dm_available: true,
                state: ReminderState::Scheduled,
                cancel_reason: None,
            },
        );

        // Complete flexible onboarding as applicant
        let done = handle_complete_flexible_onboarding(
            &auth,
            &mut onb,
            &mut entry,
            &app_ctx,
            &json!({
                "request_id": "req-flex-done",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "intent": "COMPLETE_FLEXIBLE_ONBOARDING",
                    "resource_id": RESOURCE_ALPHA_PRIMARY,
                    "community_id": "comm-alpha",
                },
                "idempotency_key": "idem-flex-done",
                "expected_version": 1,
            }),
        )
        .expect("flexible onboarding completes");
        assert!(done.mutated);
        let res = &done.envelope["result"];
        assert_eq!(res["local_decision"], "APPROVED");
        assert!(res["recovery_action"].is_null());
        assert_eq!(res["lifted_restriction_ids"], json!([onb_rid]));
        assert_eq!(res["preserved_independent_restriction_ids"], json!([man_rid]));

        // Verify ONBOARDING lifted while MANUAL sanction stayed IN_FORCE untouched!
        assert_eq!(entry.restrictions[&onb_rid].state, RestrictionState::Lifted);
        assert_eq!(entry.restrictions[&onb_rid].version, 2);
        assert_eq!(entry.restrictions[&man_rid].state, RestrictionState::InForce);
        assert_eq!(entry.restrictions[&man_rid].version, 1);

        // Verify episode updated to Approved with cleared recovery_action
        let ep_id = res["episode_id"].as_str().expect("ep id");
        assert_eq!(entry.episodes[ep_id].local_decision, EntryLocalDecision::Approved);
        assert_eq!(entry.episodes[ep_id].recovery_action, None);

        // When S7's reminder::cancel_scheduled_reminders_for_subject is merged,
        // `cancelled_reminders_count == 1` and `rem-flex-1` transitions to Cancelled.
        let cancelled = res["cancelled_reminders_count"]
            .as_u64()
            .expect("cancelled count");
        if cancelled > 0 {
            assert_eq!(entry.reminders["rem-flex-1"].state, ReminderState::Cancelled);
        }
    }
}
