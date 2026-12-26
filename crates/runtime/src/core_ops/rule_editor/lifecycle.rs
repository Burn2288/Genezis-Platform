//! DEV-34 Wave 2 (S5 ownership): `FC-MOD-PUBLISH` + `FC-MOD-ROLLBACK` --
//! `CR-09.rule.publish.v1`, `CR-09.rule.rollback.v1`, and `CR-09.rule.disable.v1`
//! (Step-Up proof consumption via `consume_rule_step_up`, CAS `expected_version`,
//! idempotency, and monotonic forward immutable version snapshots).
//!
//! Security & architectural invariants:
//! - Strictly fail-closed: rejects `BOOTSTRAP_RESTRICTED` (`403`), foreign tenants (`404`),
//!   and callers lacking explicit `RulePublish` / `RuleRollback` / `RuleDisable` (`403`).
//! - Evaluates idempotency BEFORE Step-Up consumption & CAS so exact replay returns the
//!   original receipt without re-consuming Step-Up proof or mutating state.
//! - Validates missing Step-Up proof (`403 STEP_UP_REQUIRED`), rule lookup (`404`),
//!   CAS `expected_version` (`409 VERSION_CONFLICT`), and transition preconditions (`409`)
//!   BEFORE consuming single-use Step-Up proof so invalid calls never burn proofs.
//! - Immutable append-only version history: every publish, rollback, and disable appends
//!   a new monotonic forward version `new_ver = current_version + 1 >= 2` without
//!   overwriting any prior snapshot in `rule.versions`.
//! - Strictly ASCII English strings; zero ambient clock calls; Rust 1.85.0 clean.

use super::{
    RuleEditorContext, RuleEditorError, RuleEditorOutcome, RuleEditorSecurityReferencesInput,
    RuleEditorWireScope, authz, check_idempotency, consume_rule_step_up, ensure_not_bootstrap,
    push_audit_entry, record_commit_receipt, sha256_payload_hex, store_idempotency, wrap_ok,
    model::{
        PreviewEvaluationState, RuleEditorCapability, RuleEditorState, RuleLifecycleState,
        RuleVersionRecord, is_valid_opaque_id,
    },
};
use crate::{
    authority::model::AuthorityState,
    core_ops::management_ops::ManagementOpsState,
    mfa::step_up::StepUpState,
};
use serde::Deserialize;
use serde_json::{Value, json};

const CMD_RULE_PUBLISH: &str = "CR-09.rule.publish.v1";
const CMD_RULE_ROLLBACK: &str = "CR-09.rule.rollback.v1";
const CMD_RULE_DISABLE: &str = "CR-09.rule.disable.v1";

// ============================================================================
// Strict Frozen D2 Wire Input DTOs (`CR-09.rule.{publish,rollback,disable}.v1`)
// ============================================================================

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RuleLifecycleEnvelope {
    request_id: String,
    scope: RuleEditorWireScope,
    input: RuleLifecycleInput,
    idempotency_key: String,
    expected_version: u64,
    #[serde(default)]
    security_references: Option<RuleEditorSecurityReferencesInput>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RuleLifecycleInput {
    rule_id: String,
    rule_version: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum LifecycleOp {
    Publish,
    Rollback,
    Disable,
}

impl LifecycleOp {
    const fn command_id(self) -> &'static str {
        match self {
            Self::Publish => CMD_RULE_PUBLISH,
            Self::Rollback => CMD_RULE_ROLLBACK,
            Self::Disable => CMD_RULE_DISABLE,
        }
    }

    const fn capability(self) -> RuleEditorCapability {
        match self {
            Self::Publish => RuleEditorCapability::RulePublish,
            Self::Rollback => RuleEditorCapability::RuleRollback,
            Self::Disable => RuleEditorCapability::RuleDisable,
        }
    }

    const fn outcome_state(self) -> RuleLifecycleState {
        match self {
            Self::Publish | Self::Rollback => RuleLifecycleState::Published,
            Self::Disable => RuleLifecycleState::Disabled,
        }
    }
}

// ============================================================================
// Shared Lifecycle Execution Engine
// ============================================================================

enum LifecycleStore<'a> {
    Standard(&'a AuthorityState, &'a mut ManagementOpsState, &'a mut StepUpState, &'a mut RuleEditorState),
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    Device(&'a mut crate::mfa::MfaState, &'a crate::mfa::shared::VerifiedActor, crate::mfa::step_up::IntentBinding),
}

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
fn ft_growth_error(error: crate::core_ops::portal::model::PortalError) -> RuleEditorError {
    if error.status == 403 && error.code == "QUOTA_EXCEEDED" {
        // Do not forward quota counters or field errors.
        RuleEditorError {
            code: "QUOTA_EXCEEDED",
            ..RuleEditorError::forbidden("QUOTA_EXCEEDED")
        }
    } else {
        RuleEditorError::forbidden("FT_RULE_QUOTA_EXCEEDED")
    }
}

fn execute_rule_lifecycle(
    op: LifecycleOp,
    store: LifecycleStore<'_>,
    ctx: &RuleEditorContext<'_>,
    req_val: &Value,
) -> Result<RuleEditorOutcome, RuleEditorError> {
    ensure_not_bootstrap(ctx)?;
    let (authority, rule_editor, personal) = match &store {
        LifecycleStore::Standard(authority, _, _, editor) => (*authority, &**editor, false),
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        LifecycleStore::Device(state, _, _) => (&state.authority, &state.rule_editor, true),
    };

    let req: RuleLifecycleEnvelope = serde_json::from_value(req_val.clone())
        .map_err(|_| RuleEditorError::invalid_request("RULE_LIFECYCLE_SCHEMA_INVALID"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(RuleEditorError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.input.rule_id) {
        return Err(RuleEditorError::invalid_request_field(
            "RULE_ID_INVALID",
            "input.rule_id",
            "FORMAT",
        ));
    }
    if req.input.rule_version < 1 {
        return Err(RuleEditorError::invalid_request_field(
            "RULE_VERSION_INVALID",
            "input.rule_version",
            "RANGE",
        ));
    }
    if !is_valid_opaque_id(&req.idempotency_key) {
        return Err(RuleEditorError::invalid_request_field(
            "IDEMPOTENCY_KEY_INVALID",
            "idempotency_key",
            "FORMAT",
        ));
    }
    if req.expected_version < 1 {
        return Err(RuleEditorError::invalid_request_field(
            "EXPECTED_VERSION_INVALID",
            "expected_version",
            "RANGE",
        ));
    }

    let (tenant_id, scope_resource_id) = req.scope.require_tenant_scope()?;
    let cmd_id = op.command_id();

    // Fail-closed role-free capability & cross-tenant isolation check.
    authz::require_rule_capability(
        authority,
        rule_editor,
        &tenant_id,
        ctx.subject_id,
        op.capability(),
        ctx.now_secs,
    )?;

    // Idempotency check BEFORE Step-Up consumption & CAS so exact replay returns
    // the original receipt without re-consuming Step-Up proof or mutating state.
    let canonical_payload = json!({
        "tenant_id": tenant_id,
        "scope_resource_id": scope_resource_id,
        "rule_id": req.input.rule_id,
        "rule_version": req.input.rule_version,
        "expected_version": req.expected_version,
    });
    let payload_sha256 = sha256_payload_hex(cmd_id, &canonical_payload);
    if let Some(cached) = check_idempotency(
        rule_editor,
        cmd_id,
        ctx.subject_id,
        &req.idempotency_key,
        &payload_sha256,
    )? {
        return Ok(RuleEditorOutcome::read_only(wrap_ok(
            &req.request_id,
            cached,
            ctx.correlation_id,
        )));
    }

    // Require presence of Step-Up proof_id upfront (`403 STEP_UP_REQUIRED` if missing).
    let has_proof = req
        .security_references
        .as_ref()
        .or(ctx.security_references.as_ref())
        .and_then(|s| s.proof_id.as_deref())
        .map(str::trim)
        .is_some_and(|s| !s.is_empty());
    if !has_proof {
        return Err(RuleEditorError::step_up_required("STEP_UP_PROOF_REQUIRED"));
    }

    // Validate rule lookup, tenant/resource scope, CAS expected_version, and transition
    // preconditions BEFORE consuming the single-use Step-Up proof.
    let rule_snap = rule_editor
        .rules
        .get(&req.input.rule_id)
        .cloned()
        .ok_or_else(|| RuleEditorError::not_found("RULE_NOT_FOUND"))?;
    if rule_snap.tenant_id != tenant_id {
        return Err(RuleEditorError::not_found("RULE_NOT_FOUND"));
    }
    if let Some(ref srid) = scope_resource_id {
        if rule_snap.resource_id != *srid {
            return Err(RuleEditorError::not_found("RULE_RESOURCE_MISMATCH"));
        }
    }
    if rule_snap.current_version != req.expected_version {
        return Err(RuleEditorError::version_conflict("VERSION_CONFLICT"));
    }

    if personal && op == LifecycleOp::Rollback && rule_snap.current_version >= 9_007_199_254_740_991 {
        return Err(RuleEditorError::invalid_state("RULE_VERSION_LIMIT"));
    }
    let source_spec = match op {
        LifecycleOp::Publish => {
            if req.input.rule_version != rule_snap.current_version {
                return Err(RuleEditorError::invalid_state(
                    "RULE_PUBLISH_VERSION_MISMATCH",
                ));
            }
            if rule_snap.latest_state != RuleLifecycleState::Draft {
                return Err(RuleEditorError::invalid_state(
                    "RULE_PUBLISH_REQUIRES_DRAFT",
                ));
            }
            let Some(cur_ver) = rule_snap.versions.get(&rule_snap.current_version) else {
                return Err(RuleEditorError::invalid_state("RULE_VERSION_MISSING"));
            };
            cur_ver.spec_json.clone()
        }
        LifecycleOp::Rollback => {
            if req.input.rule_version >= rule_snap.current_version {
                return Err(RuleEditorError::invalid_state("INVALID_ROLLBACK_TARGET"));
            }
            let Some(target_ver) = rule_snap.versions.get(&req.input.rule_version) else {
                return Err(RuleEditorError::invalid_state("INVALID_ROLLBACK_TARGET"));
            };
            if target_ver.state != RuleLifecycleState::Published {
                return Err(RuleEditorError::invalid_state("INVALID_ROLLBACK_TARGET"));
            }
            if personal && (target_ver.tenant_id != tenant_id
                || target_ver.resource_id != rule_snap.resource_id
                || target_ver.community_id != rule_snap.community_id
                || target_ver.rule_id != req.input.rule_id || target_ver.version != req.input.rule_version
                || target_ver.spec_json["tenantId"] != tenant_id
                || target_ver.spec_json["resourceId"] != rule_snap.resource_id
                || target_ver.spec_json["ruleId"] != req.input.rule_id
                || target_ver.spec_json["version"] != req.input.rule_version
                || target_ver.spec_json["enabled"] != true)
            {
                return Err(RuleEditorError::invalid_state("INVALID_ROLLBACK_TARGET"));
            }
            target_ver.spec_json.clone()
        }
        LifecycleOp::Disable => {
            if req.input.rule_version != rule_snap.current_version {
                return Err(RuleEditorError::invalid_state(
                    "RULE_DISABLE_VERSION_MISMATCH",
                ));
            }
            if rule_snap.latest_state == RuleLifecycleState::Disabled {
                return Err(RuleEditorError::invalid_state("RULE_ALREADY_DISABLED"));
            }
            let Some(cur_ver) = rule_snap.versions.get(&rule_snap.current_version) else {
                return Err(RuleEditorError::invalid_state("RULE_VERSION_MISSING"));
            };
            cur_ver.spec_json.clone()
        }
    };

    let rule_editor = match store {
        LifecycleStore::Standard(_, mgmt, step_up, editor) => {
            consume_rule_step_up(mgmt, step_up, req.security_references.as_ref(), ctx,
                &tenant_id, cmd_id, Some(&req.input.rule_id), false)?;
            editor
        }
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        LifecycleStore::Device(state, actor, intent) => {
            if op != LifecycleOp::Disable {
                use crate::core_ops::portal::plans::ft::{Growth, check_growth};
                check_growth(state, &tenant_id, ctx.now_secs, Growth::Publish(&req.input.rule_id))
                    .map_err(ft_growth_error)?;
            }
            let denied = || RuleEditorError::step_up_required("FT_RULE_PROOF_REQUIRED");
            let proof = req.security_references.as_ref()
                .and_then(|refs| refs.proof_id.as_deref()).ok_or_else(denied)?;
            crate::core_ops::ft_connection::consume(state, actor, &intent, proof, ctx.now_secs)
                .map_err(|_| denied())?;
            // Under the same lock as the verified proof and immutable version.
            // Replays returned before proof consumption and cannot move the fence.
            crate::rule_automation::kill::record_transition(
                &mut state.automation_kill, &tenant_id, &rule_snap.resource_id, &req.input.rule_id,
                (op != LifecycleOp::Disable).then_some(rule_snap.current_version + 1),
            );
            &mut state.rule_editor
        }
    };

    // Build new monotonic forward immutable version snapshot (`new_ver = current_version + 1 >= 2`).
    let new_ver = rule_snap.current_version.saturating_add(1);
    let new_state = op.outcome_state();
    let mut next_spec = source_spec;
    if let Some(obj) = next_spec.as_object_mut() {
        obj.insert("version".to_owned(), json!(new_ver));
        if op == LifecycleOp::Disable {
            obj.insert("enabled".to_owned(), json!(false));
        }
    }

    let rolled_back_from_version = if op == LifecycleOp::Rollback {
        Some(req.input.rule_version)
    } else {
        None
    };

    let new_snapshot = RuleVersionRecord {
        rule_id: rule_snap.rule_id.clone(),
        version: new_ver,
        tenant_id: rule_snap.tenant_id.clone(),
        community_id: rule_snap.community_id.clone(),
        resource_id: rule_snap.resource_id.clone(),
        state: new_state,
        spec_json: next_spec,
        saved_at_secs: ctx.now_secs,
        updated_by: ctx.subject_id.to_owned(),
        rolled_back_from_version,
    };

    if let Some(rule_mut) = rule_editor.rules.get_mut(&rule_snap.rule_id) {
        rule_mut.versions.insert(new_ver, new_snapshot);
        rule_mut.current_version = new_ver;
        rule_mut.latest_state = new_state;
        if matches!(op, LifecycleOp::Publish | LifecycleOp::Rollback) {
            rule_mut.published_version = Some(new_ver);
        } else if personal {
            rule_mut.published_version = None;
        }
    }

    let summary = match op {
        LifecycleOp::Publish => format!(
            "Published rule {} v{} from draft v{}",
            rule_snap.rule_id, new_ver, req.input.rule_version
        ),
        LifecycleOp::Rollback => format!(
            "Rolled back rule {} to v{} as monotonic published v{}",
            rule_snap.rule_id, req.input.rule_version, new_ver
        ),
        LifecycleOp::Disable => format!(
            "Disabled rule {} as monotonic v{} from v{}",
            rule_snap.rule_id, new_ver, req.input.rule_version
        ),
    };

    push_audit_entry(
        rule_editor,
        ctx,
        &tenant_id,
        &rule_snap.resource_id,
        cmd_id,
        &rule_snap.rule_id,
        new_ver,
        new_state.as_str(),
        summary,
    );
    let _ = record_commit_receipt(
        rule_editor,
        cmd_id,
        ctx,
        &tenant_id,
        &rule_snap.rule_id,
        new_ver,
    );

    // Exact Frozen D2 4-key result (`CR-09.rule.{publish,rollback,disable}.v1.schema.json`).
    let result = json!({
        "rule_id": rule_snap.rule_id,
        "version": new_ver,
        "state": new_state.as_str(),
        "evaluation": PreviewEvaluationState::NotEvaluated.as_str(),
    });

    store_idempotency(
        rule_editor,
        cmd_id,
        ctx.subject_id,
        &req.idempotency_key,
        payload_sha256,
        result.clone(),
        ctx.now_secs,
    );

    Ok(RuleEditorOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

// ============================================================================
// Public Contract Handlers (`CR-09.rule.{publish,rollback,disable}.v1`)
// ============================================================================

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) fn ft_rule_intent(
    state: &crate::mfa::MfaState,
    actor: &crate::mfa::shared::VerifiedActor,
    uow: &crate::identity::store::IdentityUnitOfWork,
    clock: &crate::identity::store::DbUtc,
    command: &str,
    request: &Value,
) -> Result<(crate::mfa::step_up::IntentBinding, String), crate::core_ops::management_ops::ManagementError> {
    use crate::core_ops::{ft_projects, management_ops::ManagementError};
    use crate::identity::session::{SessionPurpose, SessionScopeKind};
    use crate::mfa::step_up::{ActorBinding, IntentBinding};
    let denied = || ManagementError::forbidden("FT_RULE_DENIED");
    let op = match command {
        CMD_RULE_PUBLISH => LifecycleOp::Publish,
        CMD_RULE_DISABLE => LifecycleOp::Disable,
        CMD_RULE_ROLLBACK => LifecycleOp::Rollback,
        _ => return Err(denied()),
    };
    let tenant = actor.tenant_id().ok_or_else(denied)?;
    let now = clock.value().timestamp();
    if !actor.matches_uow(uow) || !uow.matches_binding(clock.binding())
        || actor.purpose() != SessionPurpose::Standard || actor.scope_kind() != SessionScopeKind::Tenant
        || actor.bootstrap_nomination_id().is_some() || !tenant.starts_with("ft-project-")
        || std::env::var("GENEZIS_FT_PROFILE").as_deref() != Ok("operator-v1")
    {
        return Err(denied());
    }
    actor.ensure_current(clock.value()).map_err(|_| denied())?;
    ft_projects::verify_personal(state, actor.subject_id(), tenant, actor.audience(), now)
        .map_err(|_| denied())?;
    for cap in [RuleEditorCapability::RuleRead, op.capability()].into_iter()
        .chain((op == LifecycleOp::Rollback).then_some(RuleEditorCapability::RulePublish))
    {
        authz::require_rule_capability(&state.authority, &state.rule_editor, tenant,
            actor.subject_id(), cap, now).map_err(|_| denied())?;
    }
    let req: RuleLifecycleEnvelope = serde_json::from_value(request.clone()).map_err(|_| denied())?;
    let resource = request["scope"]["resource_id"].as_str().ok_or_else(denied)?;
    let rule = state.rule_editor.rules.get(&req.input.rule_id).ok_or_else(denied)?;
    let home = state.ux_home.projects.get(tenant).ok_or_else(denied)?;
    let group = state.management_ops.resources.get(resource).ok_or_else(denied)?;
    let source = rule.versions.get(&req.input.rule_version).ok_or_else(denied)?;
    if request["scope"] != json!({"kind":"TENANT","tenant_id":tenant,"resource_id":resource})
        || !is_valid_opaque_id(resource) || !is_valid_opaque_id(&req.input.rule_id)
        || !is_valid_opaque_id(&req.request_id) || !is_valid_opaque_id(&req.idempotency_key)
        || !(1..9_007_199_254_740_991).contains(&req.expected_version) || req.input.rule_version == 0
        || group.resource_id != resource || group.tenant_id != tenant || group.role != "PRIMARY"
        || group.resource_type != "GROUP" || group.community_id != home.community_id
        || rule.rule_id != req.input.rule_id || rule.tenant_id != tenant
        || rule.resource_id != resource || rule.community_id != home.community_id
        || source.tenant_id != tenant || source.resource_id != resource || source.community_id != home.community_id
        || source.rule_id != rule.rule_id || source.version != req.input.rule_version
        || source.spec_json["tenantId"] != tenant || source.spec_json["resourceId"] != resource
        || source.spec_json["ruleId"] != rule.rule_id || source.spec_json["version"] != req.input.rule_version
        || match op {
            LifecycleOp::Rollback => req.input.rule_version >= req.expected_version
                || source.state != RuleLifecycleState::Published || source.spec_json["enabled"] != true,
            LifecycleOp::Publish => req.input.rule_version != req.expected_version || source.state != RuleLifecycleState::Draft,
            LifecycleOp::Disable => req.input.rule_version != req.expected_version || source.state == RuleLifecycleState::Disabled,
        }
    {
        return Err(denied());
    }
    // Bind the entire unsigned envelope, including the immutable rollback source.
    // Dispatch must still allow a receipt lookup before checking the current CAS.
    let mut payload = request.clone();
    if let Some(refs) = payload.as_object_mut().ok_or_else(denied)?.remove("security_references") {
        let proof = refs["proof_id"].as_str().ok_or_else(denied)?;
        if !proof.starts_with("ftc-") || refs != json!({"proof_id":proof}) {
            return Err(denied());
        }
    } else if rule.current_version != req.expected_version {
        return Err(denied());
    }
    let intent = IntentBinding::new(
        ActorBinding::from_actor(actor).map_err(|_| denied())?, command, resource,
        req.expected_version.to_string().parse().map_err(|_| denied())?,
        &serde_json::to_vec(&payload).map_err(|_| denied())?,
    ).map_err(|_| denied())?;
    Ok((intent, tenant.into()))
}

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(super) fn handle_personal(
    child_id: &str,
    state: &mut crate::mfa::MfaState,
    actor: &crate::mfa::shared::VerifiedActor,
    uow: &crate::identity::store::IdentityUnitOfWork,
    clock: &crate::identity::store::DbUtc,
    ctx: &RuleEditorContext<'_>,
    request: &Value,
) -> Result<RuleEditorOutcome, RuleEditorError> {
    let op = match child_id {
        CMD_RULE_PUBLISH => LifecycleOp::Publish,
        CMD_RULE_DISABLE => LifecycleOp::Disable,
        CMD_RULE_ROLLBACK => LifecycleOp::Rollback,
        _ => return Err(RuleEditorError::forbidden("PERSONAL_RULE_SCOPE_REQUIRED")),
    };
    let (intent, _) = ft_rule_intent(state, actor, uow, clock, child_id, request)
        .map_err(|_| RuleEditorError::forbidden("FT_RULE_DENIED"))?;
    execute_rule_lifecycle(op, LifecycleStore::Device(state, actor, intent), ctx, request)
}

/// Handles `CR-09.rule.publish.v1` (`rule.publish`, Step-Up required).
pub fn handle_rule_publish(
    authority: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
    rule_editor: &mut RuleEditorState,
    ctx: &RuleEditorContext<'_>,
    req_val: &Value,
) -> Result<RuleEditorOutcome, RuleEditorError> {
    execute_rule_lifecycle(
        LifecycleOp::Publish,
        LifecycleStore::Standard(authority, mgmt, step_up, rule_editor),
        ctx,
        req_val,
    )
}

/// Handles `CR-09.rule.rollback.v1` (`rule.rollback`, Step-Up required; appends monotonic forward version).
pub fn handle_rule_rollback(
    authority: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
    rule_editor: &mut RuleEditorState,
    ctx: &RuleEditorContext<'_>,
    req_val: &Value,
) -> Result<RuleEditorOutcome, RuleEditorError> {
    execute_rule_lifecycle(
        LifecycleOp::Rollback,
        LifecycleStore::Standard(authority, mgmt, step_up, rule_editor),
        ctx,
        req_val,
    )
}

/// Handles `CR-09.rule.disable.v1` (`rule.disable`, Step-Up required; appends monotonic DISABLED version).
pub fn handle_rule_disable(
    authority: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
    rule_editor: &mut RuleEditorState,
    ctx: &RuleEditorContext<'_>,
    req_val: &Value,
) -> Result<RuleEditorOutcome, RuleEditorError> {
    execute_rule_lifecycle(
        LifecycleOp::Disable,
        LifecycleStore::Standard(authority, mgmt, step_up, rule_editor),
        ctx,
        req_val,
    )
}

// ============================================================================
// Unit Tests (`FC-MOD-PUBLISH` + `FC-MOD-ROLLBACK`)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core_ops::{
        entry::model::RESOURCE_ALPHA_PRIMARY,
        management_ops::StepUpProofRecord,
        rule_editor::model::{
            DEV34_SEED_TS_SECS, RuleRecord, SEED_RULE_LINKS_ID, SEED_RULE_SPAM_DISABLE_ID,
            seed_dev34_fixtures,
        },
    };
    use std::collections::BTreeMap;

    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    #[test]
    fn ft_rule_growth_forwards_only_quota_code_without_counters() {
        use crate::core_ops::portal::model::PortalError;

        let quota = ft_growth_error(PortalError::quota_exceeded(0, 2, 2));
        assert_eq!((quota.status, quota.code), (403, "QUOTA_EXCEEDED"));
        assert!(quota.field_errors.is_empty() && !quota.retryable);
        let fallback = RuleEditorError::forbidden("FT_RULE_QUOTA_EXCEEDED");
        assert_eq!(ft_growth_error(PortalError::forbidden("QUOTA_EXCEEDED")), fallback);
        let conflict = PortalError::with_code(409, "QUOTA_EXCEEDED", "OTHER", false);
        assert_eq!(ft_growth_error(conflict), fallback);
    }

    const TEST_SESSION_ID: &str = "sess-s5-dev34";
    const DRAFT_RULE_ID: &str = "rule-alpha-draft-test";

    fn make_ctx(subject_id: &'static str, now_secs: i64) -> RuleEditorContext<'static> {
        RuleEditorContext {
            subject_id,
            session_id: TEST_SESSION_ID,
            session_purpose: "STANDARD",
            session_expires_at_secs: now_secs + 900,
            audience_bot_id: "bot-dev25-alpha",
            locale: "en",
            correlation_id: "corr-s5-dev34",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }

    fn seed_step_up_proof(
        mgmt: &mut ManagementOpsState,
        proof_id: &str,
        subject_id: &str,
        command_id: &str,
        now_secs: i64,
    ) {
        mgmt.proofs.insert(
            proof_id.to_owned(),
            StepUpProofRecord {
                reference_id: proof_id.to_owned(),
                subject_id: subject_id.to_owned(),
                session_id: TEST_SESSION_ID.to_owned(),
                scope_kind: "TENANT".to_owned(),
                tenant_id: Some("proj-alpha".to_owned()),
                resource_id: None,
                intent_id: format!("intent-{proof_id}"),
                intent_command_id: Some(command_id.to_owned()),
                intent_target_id: None,
                challenge_id: format!("chg-{proof_id}"),
                factor_receipt_id: format!("frec-{proof_id}"),
                state: "ACTIVE".to_owned(),
                version: 1,
                created_at_secs: now_secs,
                expires_at_secs: now_secs + 300,
                approval_id: None,
            },
        );
    }

    fn sample_spec(rule_id: &str, version: u64, needle: &str) -> Value {
        json!({
            "ruleId": rule_id,
            "tenantId": "proj-alpha",
            "resourceId": RESOURCE_ALPHA_PRIMARY,
            "version": version,
            "enabled": true,
            "trigger": "MESSAGE",
            "predicate": {
                "op": "contains",
                "field": "event.text",
                "value": needle
            },
            "actions": [{ "type": "warn" }],
            "limitsVersion": 2,
            "priority": 50
        })
    }

    fn seeded_fixture(
        now_secs: i64,
    ) -> (
        AuthorityState,
        ManagementOpsState,
        StepUpState,
        RuleEditorState,
    ) {
        let authority = AuthorityState::default();
        let mgmt = ManagementOpsState::default();
        let step_up = StepUpState::default();
        let mut rule_editor = RuleEditorState::default();
        seed_dev34_fixtures(&mut rule_editor, now_secs);

        // Insert a fresh v1 DRAFT rule for publish + rollback + disable testing
        let mut versions = BTreeMap::new();
        versions.insert(
            1,
            RuleVersionRecord {
                rule_id: DRAFT_RULE_ID.to_owned(),
                version: 1,
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                state: RuleLifecycleState::Draft,
                spec_json: sample_spec(DRAFT_RULE_ID, 1, "promo-v1"),
                saved_at_secs: now_secs,
                updated_by: "subj-dev25-owner".to_owned(),
                rolled_back_from_version: None,
            },
        );
        rule_editor.rules.insert(
            DRAFT_RULE_ID.to_owned(),
            RuleRecord {
                rule_id: DRAFT_RULE_ID.to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                current_version: 1,
                latest_state: RuleLifecycleState::Draft,
                published_version: None,
                versions,
            },
        );
        (authority, mgmt, step_up, rule_editor)
    }

    #[test]
    fn publish_v1_to_v2_then_rollback_after_v3_v4_creates_monotonic_v5_preserving_history() {
        let t0 = DEV34_SEED_TS_SECS + 100;
        let (authority, mut mgmt, mut step_up, mut rule_editor) = seeded_fixture(t0);
        let ctx = make_ctx("subj-dev25-owner", t0);

        // 1. Publish v1 DRAFT -> v2 PUBLISHED
        seed_step_up_proof(&mut mgmt, "proof-pub-1", "subj-dev25-owner", CMD_RULE_PUBLISH, t0);
        let pub1 = handle_rule_publish(
            &authority,
            &mut mgmt,
            &mut step_up,
            &mut rule_editor,
            &ctx,
            &json!({
                "request_id": "req-pub-1",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "rule_id": DRAFT_RULE_ID, "rule_version": 1 },
                "idempotency_key": "idem-pub-1",
                "expected_version": 1,
                "security_references": { "proof_id": "proof-pub-1" },
            }),
        )
        .expect("publish v1 -> v2 must succeed");
        assert!(pub1.mutated);
        assert_eq!(pub1.envelope["result"]["rule_id"], DRAFT_RULE_ID);
        assert_eq!(pub1.envelope["result"]["version"], 2);
        assert_eq!(pub1.envelope["result"]["state"], "PUBLISHED");
        assert_eq!(pub1.envelope["result"]["evaluation"], "NOT_EVALUATED");

        // 2. Append v3 DRAFT with different predicate and publish as v4 PUBLISHED
        {
            let r = rule_editor.rules.get_mut(DRAFT_RULE_ID).unwrap();
            r.versions.insert(
                3,
                RuleVersionRecord {
                    rule_id: DRAFT_RULE_ID.to_owned(),
                    version: 3,
                    tenant_id: "proj-alpha".to_owned(),
                    community_id: "comm-alpha".to_owned(),
                    resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                    state: RuleLifecycleState::Draft,
                    spec_json: sample_spec(DRAFT_RULE_ID, 3, "promo-v3"),
                    saved_at_secs: t0 + 10,
                    updated_by: "subj-dev25-owner".to_owned(),
                    rolled_back_from_version: None,
                },
            );
            r.current_version = 3;
            r.latest_state = RuleLifecycleState::Draft;
        }
        seed_step_up_proof(&mut mgmt, "proof-pub-2", "subj-dev25-owner", CMD_RULE_PUBLISH, t0);
        let pub2 = handle_rule_publish(
            &authority,
            &mut mgmt,
            &mut step_up,
            &mut rule_editor,
            &ctx,
            &json!({
                "request_id": "req-pub-2",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "rule_id": DRAFT_RULE_ID, "rule_version": 3 },
                "idempotency_key": "idem-pub-2",
                "expected_version": 3,
                "security_references": { "proof_id": "proof-pub-2" },
            }),
        )
        .expect("publish v3 -> v4 must succeed");
        assert_eq!(pub2.envelope["result"]["version"], 4);

        // 3. Rollback to historical v2 PUBLISHED -> creates monotonic forward v5 PUBLISHED
        seed_step_up_proof(&mut mgmt, "proof-rb-1", "subj-dev25-owner", CMD_RULE_ROLLBACK, t0);
        let rb = handle_rule_rollback(
            &authority,
            &mut mgmt,
            &mut step_up,
            &mut rule_editor,
            &ctx,
            &json!({
                "request_id": "req-rb-1",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "rule_id": DRAFT_RULE_ID, "rule_version": 2 },
                "idempotency_key": "idem-rb-1",
                "expected_version": 4,
                "security_references": { "proof_id": "proof-rb-1" },
            }),
        )
        .expect("rollback to v2 must create monotonic v5");
        assert!(rb.mutated);
        assert_eq!(rb.envelope["result"]["version"], 5);
        assert_eq!(rb.envelope["result"]["state"], "PUBLISHED");
        assert_eq!(rb.envelope["result"]["evaluation"], "NOT_EVALUATED");

        let rule_after = &rule_editor.rules[DRAFT_RULE_ID];
        assert_eq!(rule_after.current_version, 5);
        assert_eq!(rule_after.published_version, Some(5));
        assert_eq!(rule_after.latest_state, RuleLifecycleState::Published);
        // Full immutable history v1..v5 preserved!
        assert_eq!(rule_after.versions.len(), 5);
        assert_eq!(rule_after.versions[&2].spec_json["predicate"]["value"], "promo-v1");
        assert_eq!(rule_after.versions[&4].spec_json["predicate"]["value"], "promo-v3");
        assert_eq!(rule_after.versions[&5].spec_json["predicate"]["value"], "promo-v1");
        assert_eq!(rule_after.versions[&5].spec_json["version"], 5);
        assert_eq!(rule_after.versions[&5].rolled_back_from_version, Some(2));
        // Rolling back to a Draft version (v1) must fail with INVALID_ROLLBACK_TARGET
        seed_step_up_proof(&mut mgmt, "proof-rb-bad", "subj-dev25-owner", CMD_RULE_ROLLBACK, t0);
        let bad_rb = handle_rule_rollback(
            &authority,
            &mut mgmt,
            &mut step_up,
            &mut rule_editor,
            &ctx,
            &json!({
                "request_id": "req-rb-bad",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "rule_id": DRAFT_RULE_ID, "rule_version": 1 },
                "idempotency_key": "idem-rb-bad",
                "expected_version": 5,
                "security_references": { "proof_id": "proof-rb-bad" },
            }),
        )
        .expect_err("rollback to non-published draft must fail");
        assert_eq!(bad_rb.status, 409);
        assert_eq!(bad_rb.detail_code, "INVALID_ROLLBACK_TARGET");
    }

    #[test]
    fn step_up_missing_403_and_step_up_replay_409_and_idempotent_replay_without_burning_proof() {
        let t0 = DEV34_SEED_TS_SECS + 200;
        let (authority, mut mgmt, mut step_up, mut rule_editor) = seeded_fixture(t0);
        let ctx = make_ctx("subj-dev25-owner", t0);

        // Missing Step-Up proof -> 403 STEP_UP_REQUIRED
        let missing = handle_rule_publish(
            &authority,
            &mut mgmt,
            &mut step_up,
            &mut rule_editor,
            &ctx,
            &json!({
                "request_id": "req-no-su",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "rule_id": DRAFT_RULE_ID, "rule_version": 1 },
                "idempotency_key": "idem-no-su",
                "expected_version": 1,
            }),
        )
        .expect_err("missing proof_id must return 403 STEP_UP_REQUIRED");
        assert_eq!(missing.status, 403);
        assert_eq!(missing.code, "STEP_UP_REQUIRED");

        // Legitimate publish with proof-once
        seed_step_up_proof(&mut mgmt, "proof-once", "subj-dev25-owner", CMD_RULE_PUBLISH, t0);
        let req = json!({
            "request_id": "req-pub-once",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "rule_id": DRAFT_RULE_ID, "rule_version": 1 },
            "idempotency_key": "idem-pub-once",
            "expected_version": 1,
            "security_references": { "proof_id": "proof-once" },
        });
        let first = handle_rule_publish(
            &authority,
            &mut mgmt,
            &mut step_up,
            &mut rule_editor,
            &ctx,
            &req,
        )
        .expect("first publish succeeds");
        assert!(first.mutated);

        // Exact idempotent replay returns cached receipt WITHOUT re-consuming Step-Up proof!
        let idem_replay = handle_rule_publish(
            &authority,
            &mut mgmt,
            &mut step_up,
            &mut rule_editor,
            &ctx,
            &req,
        )
        .expect("idempotent replay must return cached result without failing Step-Up");
        assert!(!idem_replay.mutated);
        assert_eq!(idem_replay.envelope["result"], first.envelope["result"]);

        // Reusing already-consumed proof-once on a NEW draft with NEW idempotency_key -> 409
        {
            let r = rule_editor.rules.get_mut(DRAFT_RULE_ID).unwrap();
            r.versions.insert(
                3,
                RuleVersionRecord {
                    rule_id: DRAFT_RULE_ID.to_owned(),
                    version: 3,
                    tenant_id: "proj-alpha".to_owned(),
                    community_id: "comm-alpha".to_owned(),
                    resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                    state: RuleLifecycleState::Draft,
                    spec_json: sample_spec(DRAFT_RULE_ID, 3, "promo-v3"),
                    saved_at_secs: t0 + 10,
                    updated_by: "subj-dev25-owner".to_owned(),
                    rolled_back_from_version: None,
                },
            );
            r.current_version = 3;
            r.latest_state = RuleLifecycleState::Draft;
        }
        let su_replay = handle_rule_publish(
            &authority,
            &mut mgmt,
            &mut step_up,
            &mut rule_editor,
            &ctx,
            &json!({
                "request_id": "req-su-replay",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "rule_id": DRAFT_RULE_ID, "rule_version": 3 },
                "idempotency_key": "idem-su-replay",
                "expected_version": 3,
                "security_references": { "proof_id": "proof-once" },
            }),
        )
        .expect_err("replayed Step-Up proof must return 409");
        assert_eq!(su_replay.status, 409);
        assert_eq!(su_replay.detail_code, "STEP_UP_PROOF_ALREADY_CONSUMED");
    }

    #[test]
    fn disable_creates_monotonic_disabled_version_and_rejects_double_disable() {
        let t0 = DEV34_SEED_TS_SECS + 300;
        let (authority, mut mgmt, mut step_up, mut rule_editor) = seeded_fixture(t0);
        let ctx = make_ctx("subj-dev25-owner", t0);

        seed_step_up_proof(&mut mgmt, "proof-dis-1", "subj-dev25-owner", CMD_RULE_DISABLE, t0);
        let dis = handle_rule_disable(
            &authority,
            &mut mgmt,
            &mut step_up,
            &mut rule_editor,
            &ctx,
            &json!({
                "request_id": "req-dis-1",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "rule_id": SEED_RULE_SPAM_DISABLE_ID, "rule_version": 2 },
                "idempotency_key": "idem-dis-1",
                "expected_version": 2,
                "security_references": { "proof_id": "proof-dis-1" },
            }),
        )
        .expect("disable must succeed");
        assert!(dis.mutated);
        assert_eq!(dis.envelope["result"]["version"], 3);
        assert_eq!(dis.envelope["result"]["state"], "DISABLED");
        assert_eq!(dis.envelope["result"]["evaluation"], "NOT_EVALUATED");

        let r = &rule_editor.rules[SEED_RULE_SPAM_DISABLE_ID];
        assert_eq!(r.current_version, 3);
        assert_eq!(r.latest_state, RuleLifecycleState::Disabled);
        assert_eq!(r.versions[&3].spec_json["enabled"], false);
        assert_eq!(r.versions[&3].spec_json["version"], 3);

        // Double disable -> 409 INVALID_STATE
        seed_step_up_proof(&mut mgmt, "proof-dis-2", "subj-dev25-owner", CMD_RULE_DISABLE, t0);
        let double_dis = handle_rule_disable(
            &authority,
            &mut mgmt,
            &mut step_up,
            &mut rule_editor,
            &ctx,
            &json!({
                "request_id": "req-dis-2",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "rule_id": SEED_RULE_SPAM_DISABLE_ID, "rule_version": 3 },
                "idempotency_key": "idem-dis-2",
                "expected_version": 3,
                "security_references": { "proof_id": "proof-dis-2" },
            }),
        )
        .expect_err("double disable must fail with 409");
        assert_eq!(double_dis.status, 409);
        assert_eq!(double_dis.detail_code, "RULE_ALREADY_DISABLED");
    }

    #[test]
    fn rbac_moderator_403_foreign_404_and_cas_409_enforced() {
        let t0 = DEV34_SEED_TS_SECS + 400;
        let (authority, mut mgmt, mut step_up, mut rule_editor) = seeded_fixture(t0);

        let req = json!({
            "request_id": "req-rbac",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "rule_id": SEED_RULE_LINKS_ID, "rule_version": 2 },
            "idempotency_key": "idem-rbac",
            "expected_version": 2,
            "security_references": { "proof_id": "proof-rbac" },
        });

        // Moderator has RuleRead + RulePreview only -> 403 FORBIDDEN on disable
        let mod_ctx = make_ctx("subj-dev25-mod", t0);
        let mod_err = handle_rule_disable(
            &authority,
            &mut mgmt,
            &mut step_up,
            &mut rule_editor,
            &mod_ctx,
            &req,
        )
        .expect_err("moderator must get 403 on rule.disable");
        assert_eq!(mod_err.status, 403);

        // Foreign tenant actor -> 404 NOT_FOUND
        let foreign_ctx = make_ctx("subj-dev25-foreign", t0);
        let foreign_err = handle_rule_disable(
            &authority,
            &mut mgmt,
            &mut step_up,
            &mut rule_editor,
            &foreign_ctx,
            &req,
        )
        .expect_err("foreign tenant must get 404");
        assert_eq!(foreign_err.status, 404);

        // Stale CAS expected_version=99 -> 409 VERSION_CONFLICT without burning proof
        seed_step_up_proof(&mut mgmt, "proof-cas", "subj-dev25-owner", CMD_RULE_DISABLE, t0);
        let owner_ctx = make_ctx("subj-dev25-owner", t0);
        let cas_err = handle_rule_disable(
            &authority,
            &mut mgmt,
            &mut step_up,
            &mut rule_editor,
            &owner_ctx,
            &json!({
                "request_id": "req-cas",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "rule_id": SEED_RULE_LINKS_ID, "rule_version": 2 },
                "idempotency_key": "idem-cas",
                "expected_version": 99,
                "security_references": { "proof_id": "proof-cas" },
            }),
        )
        .expect_err("stale CAS must return 409 VERSION_CONFLICT");
        assert_eq!(cas_err.status, 409);
        assert_eq!(cas_err.code, "VERSION_CONFLICT");
        assert_eq!(mgmt.proofs["proof-cas"].state, "ACTIVE");
    }
}
