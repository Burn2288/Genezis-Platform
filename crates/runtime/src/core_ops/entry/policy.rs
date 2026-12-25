//! DEV-29 Wave 2 (S2 ownership): Unified `CR-01.resource.update.v1` + atomic
//! `IP-entry-policy.write.v1`, fail-closed `STRICT` prerequisites validation, and
//! frozen entry policy snapshots on `CR-04.onboarding.start.v1`.
//!
//! Security & architectural invariants:
//! - Preserves 100% DEV-26 `CR-01.resource.update.v1` delegation when DEV-29 policy
//!   fields (`entry_mode`, `initial_space_ids`, `expected_policy_revision`) are absent.
//! - When DEV-29 policy fields are present (`intent == "CONFIGURE"`), enforces Frozen D2
//!   `CR-01.resource.update.v1.schema.json` (`deny_unknown_fields`), role-free capability
//!   (`entry.manage` or `Action::BindingManage`), CAS on both resource `version` and
//!   `policy_revision`, idempotency replay/conflict, fail-closed `STRICT` prerequisites
//!   BEFORE consuming Step-Up or mutating any state, and single-use intent-bound Step-Up
//!   consumption via `verify_and_consume_entry_step_up`.
//! - Atomically updates `mgmt.resources`, `entry.policies`, `onboarding.communities`,
//!   and records durable `EntryOperationRecord` (`IP-entry-policy.write.v1`, `Confirmed`)
//!   plus commit receipt, audit event, and domain event inside one UOW.
//! - `sync_frozen_policy_on_onboarding_start` snapshots `(frozen_policy_id,
//!   frozen_policy_revision, frozen_entry_mode)` onto an existing or new
//!   `EntryEpisodeRecord` without rewriting already-frozen historical episodes.
//! - Uses caller-supplied timestamps (`ctx.now_secs` / `now_secs`) only; zero ambient
//!   wall-clock calls. Rust 1.85.0 compatible (edition 2024, zero let-chains).

use super::{
    EntryContext, EntryOutcome, EntrySecurityReferencesInput, check_idempotency,
    ensure_not_bootstrap, fresh_id, map_management_error, push_audit_event, push_event,
    record_commit_receipt, sha256_payload_hex, store_idempotency, verify_and_consume_entry_step_up,
    wrap_ok,
};
use super::model::{
    EntryCapability, EntryControlState, EntryEpisodeRecord, EntryError, EntryLocalDecision,
    EntryMode, EntryOperationRecord, EntryOperationState, EntryPolicyRecord, EntryPolicyState,
    ObservationPresence, ResourceKind, RouteClassification, TriState, is_valid_opaque_id,
};
use crate::{
    authority::model::{Action, AuthorityState, Scope},
    core_ops::{
        home_projection,
        management_ops::{self, ManagementOpsState},
        onboarding::model::OnboardingState,
    },
    mfa::step_up::StepUpState,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;

const CMD_RESOURCE_UPDATE: &str = "CR-01.resource.update.v1";
const IP_ENTRY_POLICY_WRITE: &str = "IP-entry-policy.write.v1";
const EV_ENTRY_POLICY_UPDATED: &str = "EV.entry.policy.updated.v1";
const MAX_RESOURCE_NAME_LEN: usize = 120;
const MAX_INITIAL_SPACE_IDS: usize = 100;

// ============================================================================
// Strict Wire Deserializers (`CR-01.resource.update.v1.schema.json`)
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
    fn validate(&self) -> Result<(String, Option<String>, Scope), EntryError> {
        if self.kind != "TENANT" {
            return Err(EntryError::invalid_request_field(
                "TENANT_SCOPE_REQUIRED",
                "scope.kind",
                "FORMAT",
            ));
        }
        if !is_valid_opaque_id(&self.tenant_id) {
            return Err(EntryError::invalid_request_field(
                "TENANT_ID_INVALID",
                "scope.tenant_id",
                "FORMAT",
            ));
        }
        if let Some(ref rid) = self.resource_id {
            if !is_valid_opaque_id(rid) {
                return Err(EntryError::invalid_request_field(
                    "RESOURCE_ID_INVALID",
                    "scope.resource_id",
                    "FORMAT",
                ));
            }
            return Ok((
                self.tenant_id.clone(),
                Some(rid.clone()),
                Scope::Resource {
                    project_id: self.tenant_id.clone(),
                    resource_id: rid.clone(),
                },
            ));
        }
        Ok((
            self.tenant_id.clone(),
            None,
            Scope::Project {
                project_id: self.tenant_id.clone(),
            },
        ))
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireDev29ResourceConfigureInput {
    intent: String,
    resource_id: String,
    name: String,
    entry_mode: String,
    initial_space_ids: Vec<String>,
    expected_policy_revision: u64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireDev29ResourceUpdateRequest {
    request_id: String,
    scope: WireTenantScope,
    input: WireDev29ResourceConfigureInput,
    idempotency_key: String,
    expected_version: u64,
    #[serde(default)]
    security_references: Option<EntrySecurityReferencesInput>,
}

fn validate_security_references(
    sec_refs: Option<&EntrySecurityReferencesInput>,
) -> Result<(), EntryError> {
    let Some(refs) = sec_refs else {
        return Ok(());
    };
    if let Some(ref pid) = refs.proof_id {
        if !is_valid_opaque_id(pid) {
            return Err(EntryError::invalid_request_field(
                "PROOF_ID_INVALID",
                "security_references.proof_id",
                "FORMAT",
            ));
        }
    }
    if let Some(ref jit) = refs.jit_id {
        if !is_valid_opaque_id(jit) {
            return Err(EntryError::invalid_request_field(
                "JIT_ID_INVALID",
                "security_references.jit_id",
                "FORMAT",
            ));
        }
    }
    if let Some(ref ids) = refs.approval_ids {
        if ids.is_empty() || ids.len() > 2 {
            return Err(EntryError::invalid_request_field(
                "APPROVAL_IDS_INVALID",
                "security_references.approval_ids",
                "RANGE",
            ));
        }
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        for id in ids {
            if !is_valid_opaque_id(id) || !seen.insert(id.as_str()) {
                return Err(EntryError::invalid_request_field(
                    "APPROVAL_IDS_INVALID",
                    "security_references.approval_ids",
                    "FORMAT",
                ));
            }
        }
    }
    Ok(())
}

fn is_valid_resource_name(raw: &str) -> bool {
    let trimmed = raw.trim();
    let count = trimmed.chars().count();
    count >= 1
        && count <= MAX_RESOURCE_NAME_LEN
        && !trimmed.chars().any(char::is_control)
        && !trimmed.contains('<')
        && !trimmed.contains('>')
}

fn has_dev29_policy_fields(req_val: &Value) -> bool {
    let Some(input_obj) = req_val.get("input").and_then(Value::as_object) else {
        return false;
    };
    input_obj.contains_key("entry_mode")
        || input_obj.contains_key("initial_space_ids")
        || input_obj.contains_key("expected_policy_revision")
}

// ============================================================================
// Unified `CR-01.resource.update.v1` + Atomic `IP-entry-policy.write.v1`
// ============================================================================

/// Unified handler for `CR-01.resource.update.v1`: preserves DEV-26 name updates and
/// handles DEV-29 `entry_mode` / `initial_space_ids` / `expected_policy_revision` updates
/// atomically with `IP-entry-policy.write.v1`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn handle_resource_update_unified(
    authority: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
    onboarding: &mut OnboardingState,
    entry: &mut EntryControlState,
    ctx: &EntryContext<'_>,
    req_val: &Value,
) -> Result<EntryOutcome, EntryError> {
    ensure_not_bootstrap(ctx)?;

    // Preserve 100% DEV-26 delegation when DEV-29 policy fields are absent.
    if !has_dev29_policy_fields(req_val) {
        let actor = ctx.as_actor_context();
        let out = management_ops::handle_resource_update(authority, mgmt, step_up, &actor, req_val)
            .map_err(map_management_error)?;
        return Ok(EntryOutcome {
            envelope: out.envelope,
            mutated: out.mutated,
        });
    }

    if ctx.subject_id.is_empty() {
        return Err(EntryError::unauthenticated("SUBJECT_REQUIRED"));
    }

    let req = serde_json::from_value::<WireDev29ResourceUpdateRequest>(req_val.clone())
        .map_err(|_| EntryError::invalid_request("INVALID_RESOURCE_UPDATE_REQUEST"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(EntryError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.idempotency_key) {
        return Err(EntryError::invalid_request_field(
            "IDEMPOTENCY_KEY_INVALID",
            "idempotency_key",
            "FORMAT",
        ));
    }
    if req.expected_version < 1 {
        return Err(EntryError::invalid_request_field(
            "EXPECTED_VERSION_INVALID",
            "expected_version",
            "RANGE",
        ));
    }
    let (tenant_id, scope_resource_id, target_scope) = req.scope.validate()?;
    validate_security_references(req.security_references.as_ref())?;

    if req.input.intent != "CONFIGURE" {
        return Err(EntryError::invalid_request_field(
            "CONFIGURE_INTENT_REQUIRED",
            "input.intent",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.input.resource_id) {
        return Err(EntryError::invalid_request_field(
            "RESOURCE_ID_INVALID",
            "input.resource_id",
            "FORMAT",
        ));
    }
    if let Some(ref srid) = scope_resource_id {
        if srid != &req.input.resource_id {
            return Err(EntryError::invalid_request_field(
                "SCOPE_RESOURCE_MISMATCH",
                "scope.resource_id",
                "FORMAT",
            ));
        }
    }
    if !is_valid_resource_name(&req.input.name) {
        return Err(EntryError::invalid_request_field(
            "RESOURCE_NAME_INVALID",
            "input.name",
            "FORMAT",
        ));
    }
    let clean_name = req.input.name.trim().to_owned();

    let target_mode = match req.input.entry_mode.as_str() {
        "STRICT" => EntryMode::Strict,
        "FLEXIBLE" => EntryMode::Flexible,
        _ => {
            return Err(EntryError::invalid_request_field(
                "ENTRY_MODE_INVALID",
                "input.entry_mode",
                "FORMAT",
            ));
        }
    };

    if req.input.initial_space_ids.len() > MAX_INITIAL_SPACE_IDS {
        return Err(EntryError::invalid_request_field(
            "INITIAL_SPACE_IDS_TOO_MANY",
            "input.initial_space_ids",
            "RANGE",
        ));
    }
    let mut seen_spaces: BTreeSet<&str> = BTreeSet::new();
    for space_id in &req.input.initial_space_ids {
        if !is_valid_opaque_id(space_id) || !seen_spaces.insert(space_id.as_str()) {
            return Err(EntryError::invalid_request_field(
                "INITIAL_SPACE_ID_INVALID",
                "input.initial_space_ids",
                "FORMAT",
            ));
        }
    }
    if req.input.expected_policy_revision < 1 {
        return Err(EntryError::invalid_request_field(
            "EXPECTED_POLICY_REVISION_INVALID",
            "input.expected_policy_revision",
            "RANGE",
        ));
    }

    // Role-free capability authorization (`entry.manage` OR live `Action::BindingManage`).
    let has_entry_manage =
        entry.has_entry_capability(&tenant_id, ctx.subject_id, EntryCapability::EntryManage);
    let has_binding_manage = home_projection::subject_has_action(
        authority,
        ctx.subject_id,
        &target_scope,
        Action::BindingManage,
        ctx.now_secs,
    );
    if !has_entry_manage && !has_binding_manage {
        return Err(EntryError::forbidden("ENTRY_MANAGE_FORBIDDEN"));
    }

    // Deterministic idempotency check BEFORE CAS and BEFORE Step-Up consumption.
    let canonical_payload = json!({
        "tenant_id": tenant_id,
        "scope_resource_id": scope_resource_id,
        "resource_id": req.input.resource_id,
        "name": clean_name,
        "entry_mode": target_mode.as_str(),
        "initial_space_ids": req.input.initial_space_ids,
        "expected_version": req.expected_version,
        "expected_policy_revision": req.input.expected_policy_revision,
    });
    let payload_sha256 = sha256_payload_hex(CMD_RESOURCE_UPDATE, &canonical_payload);
    if let Some(replayed) = check_idempotency(
        entry,
        CMD_RESOURCE_UPDATE,
        ctx.subject_id,
        &req.idempotency_key,
        &payload_sha256,
    )? {
        return Ok(EntryOutcome::read_only(wrap_ok(
            &req.request_id,
            replayed,
            ctx.correlation_id,
        )));
    }

    // Fail-closed resource, policy & metadata lookup with tenant isolation.
    let Some(mgmt_res) = mgmt
        .resources
        .get(&req.input.resource_id)
        .filter(|r| r.tenant_id == tenant_id)
    else {
        return Err(EntryError::not_found("RESOURCE_NOT_FOUND"));
    };
    let current_res_version = mgmt_res.version;

    let Some(policy_ref) = entry
        .policies
        .get(&req.input.resource_id)
        .filter(|p| p.tenant_id == tenant_id)
    else {
        return Err(EntryError::not_found("ENTRY_POLICY_NOT_FOUND"));
    };
    let current_policy_revision = policy_ref.policy_revision;

    let Some(meta_ref) = entry
        .resource_meta
        .get(&req.input.resource_id)
        .filter(|m| m.tenant_id == tenant_id)
    else {
        return Err(EntryError::not_found("RESOURCE_META_NOT_FOUND"));
    };

    // Strict CAS checks (ZERO mutation and Step-Up proof preserved on conflict).
    if req.expected_version != current_res_version {
        return Err(EntryError::version_conflict("RESOURCE_VERSION_CONFLICT"));
    }
    if req.input.expected_policy_revision != current_policy_revision {
        return Err(EntryError::version_conflict(
            "ENTRY_POLICY_REVISION_CONFLICT",
        ));
    }

    // Fail-closed STRICT prerequisites BEFORE consuming Step-Up or mutating any state.
    if target_mode == EntryMode::Strict {
        let strict_supported = meta_ref.resource_kind != ResourceKind::BasicGroup
            && meta_ref.bot_is_admin
            && meta_ref.can_invite_users
            && meta_ref.guard_capable == TriState::True
            && meta_ref.guard_assigned == TriState::True;
        if !strict_supported {
            return Err(EntryError::invalid_state("STRICT_ENTRY_UNSUPPORTED"));
        }
    }

    // Verify and consume single-use intent-bound Step-Up proof (`CR-01.resource.update.v1`).
    let consumed_proof_id = verify_and_consume_entry_step_up(
        mgmt,
        step_up,
        req.security_references.as_ref(),
        ctx,
        &tenant_id,
        CMD_RESOURCE_UPDATE,
        Some(&req.input.resource_id),
        true,
    )?;

    // Atomic `IP-entry-policy.write.v1` execution across mgmt, entry, and onboarding.
    let (new_res_version, schema_state) = {
        let Some(rec) = mgmt.resources.get_mut(&req.input.resource_id) else {
            return Err(EntryError::not_found("RESOURCE_NOT_FOUND"));
        };
        rec.name = clean_name.clone();
        rec.version = rec.version.saturating_add(1).max(2);
        rec.updated_at_secs = ctx.now_secs;
        let state_str = if rec.state == "DISABLED" {
            "DISABLED"
        } else {
            "ACTIVE"
        };
        (rec.version, state_str)
    };

    let (policy_id, community_id, new_policy_revision) = {
        let Some(pol) = entry.policies.get_mut(&req.input.resource_id) else {
            return Err(EntryError::not_found("ENTRY_POLICY_NOT_FOUND"));
        };
        pol.mode = target_mode;
        pol.policy_revision = pol.policy_revision.saturating_add(1);
        pol.version = pol.version.saturating_add(1);
        pol.initial_space_ids = req.input.initial_space_ids.clone();
        pol.state = EntryPolicyState::Published;
        pol.updated_at_secs = ctx.now_secs;
        (pol.id.clone(), pol.community_id.clone(), pol.policy_revision)
    };

    if let Some(comm) = onboarding.communities.get_mut(&community_id) {
        if comm.tenant_id == tenant_id {
            comm.initial_space_policy_revision = new_policy_revision;
            comm.updated_at_secs = ctx.now_secs;
        }
    }

    let binding_epoch = mgmt
        .bindings
        .values()
        .find(|b| b.project_id == tenant_id && b.primary_resource_id == req.input.resource_id)
        .map(|b| b.binding_epoch)
        .unwrap_or(1);

    finish_update(entry, ctx, req, tenant_id, target_mode, policy_id.clone(), new_policy_revision,
        new_res_version, schema_state, binding_epoch, consumed_proof_id, payload_sha256,
        policy_id, new_policy_revision)
}

#[cfg(all(feature="ft-provisioning",target_os="linux"))]
pub(crate) mod personal;

#[allow(clippy::too_many_arguments)]
fn finish_update(
    entry: &mut EntryControlState, ctx: &EntryContext<'_>, req: WireDev29ResourceUpdateRequest,
    tenant_id: String, target_mode: EntryMode, policy_id: String, new_policy_revision: u64,
    new_res_version: u64, schema_state: &str, binding_epoch: u64, consumed_proof_id: String,
    payload_sha256: String, initial_id: String, initial_revision: u64,
) -> Result<EntryOutcome, EntryError> {
    let op_id = fresh_id(entry, "op-entry-pol");
    entry.operations.insert(
        op_id.clone(),
        EntryOperationRecord {
            id: op_id.clone(),
            version: 1,
            created_at_secs: ctx.now_secs,
            updated_at_secs: ctx.now_secs,
            tenant_id: tenant_id.clone(),
            resource_id: req.input.resource_id.clone(),
            actor_id: ctx.subject_id.to_owned(),
            intent_id: IP_ENTRY_POLICY_WRITE.to_owned(),
            command_id: CMD_RESOURCE_UPDATE.to_owned(),
            decision_version: new_policy_revision,
            binding_epoch,
            proof_id: Some(consumed_proof_id.clone()),
            cause_root_id: Some(policy_id.clone()),
            deadline_secs: None,
            reason_code: Some("ENTRY_POLICY_UPDATED".to_owned()),
            state: EntryOperationState::Confirmed,
            dispatched_at_secs: Some(ctx.now_secs),
            observed_at_secs: ctx.now_secs,
            telegram_observation: ObservationPresence::Unknown,
            local_decision_ref: Some(policy_id.clone()),
            summary: format!(
                "Entry policy {} updated to {} (revision {}).",
                policy_id,
                target_mode.as_str(),
                new_policy_revision
            ),
        },
    );

    let receipt_id = record_commit_receipt(
        entry,
        CMD_RESOURCE_UPDATE,
        ctx,
        &tenant_id,
        &req.input.resource_id,
        new_res_version,
    );
    push_audit_event(
        entry,
        ctx,
        CMD_RESOURCE_UPDATE,
        &tenant_id,
        &req.input.resource_id,
        "COMMITTED",
    );
    push_event(
        entry,
        EV_ENTRY_POLICY_UPDATED,
        &tenant_id,
        &req.input.resource_id,
        &policy_id,
        ctx,
        json!({
            "intent_id": IP_ENTRY_POLICY_WRITE,
            "resource_id": req.input.resource_id,
            "resource_version": new_res_version,
            "policy_id": policy_id,
            "entry_mode": target_mode.as_str(),
            "policy_revision": new_policy_revision,
            "operation_id": op_id,
            "proof_id": consumed_proof_id,
            "receipt_id": receipt_id,
        }),
    );

    // Exact Frozen D2 `CR-01.resource.update.v1.schema.json` CONFIGURE result.
    let result = json!({
        "id": req.input.resource_id,
        "version": new_res_version,
        "state": schema_state,
        "initial_space_policy_id": initial_id,
        "initial_space_policy_revision": initial_revision,
        "entry_policy_revision": new_policy_revision,
        "protection_mode": Value::Null,
        "intent": "CONFIGURE",
    });

    store_idempotency(
        entry,
        CMD_RESOURCE_UPDATE,
        ctx.subject_id,
        &req.idempotency_key,
        payload_sha256,
        result.clone(),
        ctx.now_secs,
    );

    Ok(EntryOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

// ============================================================================
// Frozen Policy Snapshot Sync on `CR-04.onboarding.start.v1`
// ============================================================================

fn find_published_policy_for_community<'a>(
    entry: &'a EntryControlState,
    onboarding: &OnboardingState,
    tenant_id: &str,
    community_id: &str,
    preferred_resource_id: Option<&str>,
) -> Option<&'a EntryPolicyRecord> {
    if let Some(rid) = preferred_resource_id {
        if let Some(pol) = entry.policies.get(rid) {
            if pol.tenant_id == tenant_id
                && pol.community_id == community_id
                && pol.state == EntryPolicyState::Published
            {
                return Some(pol);
            }
        }
    }

    if let Some(primary_rid) = onboarding
        .communities
        .get(community_id)
        .filter(|c| c.tenant_id == tenant_id)
        .and_then(|c| c.primary_resource_id.as_deref())
    {
        if let Some(pol) = entry.policies.get(primary_rid) {
            if pol.tenant_id == tenant_id
                && pol.community_id == community_id
                && pol.state == EntryPolicyState::Published
            {
                return Some(pol);
            }
        }
    }

    let mut fallback: Option<&EntryPolicyRecord> = None;
    for pol in entry.policies.values() {
        if pol.tenant_id != tenant_id
            || pol.community_id != community_id
            || pol.state != EntryPolicyState::Published
        {
            continue;
        }
        let is_supergroup = entry
            .resource_meta
            .get(&pol.resource_id)
            .is_some_and(|m| m.resource_kind == ResourceKind::Supergroup);
        if is_supergroup {
            return Some(pol);
        }
        if fallback.is_none() {
            fallback = Some(pol);
        }
    }
    fallback
}

/// Freezes the current published `EntryPolicyRecord` snapshot onto an `EntryEpisodeRecord`
/// whenever `CR-04.onboarding.start.v1` succeeds inside the same PostgreSQL UOW.
///
/// Subsequent `EntryPolicy` mode or revision updates NEVER rewrite already-frozen
/// historical episodes.
pub fn sync_frozen_policy_on_onboarding_start(
    entry: &mut EntryControlState,
    onboarding: &OnboardingState,
    subject_id: &str,
    req_val: &Value,
    start_envelope: &Value,
    now_secs: i64,
) {
    if subject_id.is_empty() {
        return;
    }

    let Some(result_obj) = start_envelope.get("result") else {
        return;
    };
    let Some(submission_id) = result_obj.get("submission_id").and_then(Value::as_str) else {
        return;
    };
    if submission_id.is_empty() {
        return;
    }

    let sub_opt = onboarding.submissions.get(submission_id);

    let tenant_id = req_val
        .get("scope")
        .and_then(|s| s.get("tenant_id"))
        .and_then(Value::as_str)
        .or_else(|| sub_opt.map(|s| s.tenant_id.as_str()));
    let community_id = req_val
        .get("input")
        .and_then(|i| i.get("community_id"))
        .and_then(Value::as_str)
        .or_else(|| sub_opt.map(|s| s.community_id.as_str()));

    let (Some(tenant_id), Some(community_id)) = (tenant_id, community_id) else {
        return;
    };
    if tenant_id.is_empty() || community_id.is_empty() {
        return;
    }

    let scope_resource_id = req_val
        .get("scope")
        .and_then(|s| s.get("resource_id"))
        .and_then(Value::as_str);

    let Some(policy) = find_published_policy_for_community(
        entry,
        onboarding,
        tenant_id,
        community_id,
        scope_resource_id,
    )
    .cloned() else {
        return;
    };

    let entry_generation = sub_opt
        .map(|s| s.entry_generation)
        .or_else(|| result_obj.get("entry_generation").and_then(Value::as_u64))
        .unwrap_or(1)
        .max(1);

    let sub_state = sub_opt
        .map(|s| s.state.as_str().to_owned())
        .or_else(|| {
            result_obj
                .get("state")
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .unwrap_or_else(|| "IN_PROGRESS".to_owned());

    let sub_ttl = sub_opt.map(|s| s.expires_at_secs);

    // Find existing episode matching (tenant_id, community_id, resource_id, subject_id, entry_generation)
    // OR matching this exact submission_id.
    let existing_episode_id = entry
        .episodes
        .values()
        .find(|ep| {
            ep.tenant_id == tenant_id
                && ep.community_id == community_id
                && ep.subject_id == subject_id
                && (ep.submission_id.as_deref() == Some(submission_id)
                    || (ep.resource_id == policy.resource_id
                        && ep.entry_generation == entry_generation))
        })
        .map(|ep| ep.episode_id.clone());

    if let Some(ep_id) = existing_episode_id {
        if let Some(ep) = entry.episodes.get_mut(&ep_id) {
            // Preserve already-frozen snapshot; only fill if uninitialized.
            if ep.frozen_policy_id.is_empty() || ep.frozen_policy_revision == 0 {
                ep.frozen_policy_id = policy.id.clone();
                ep.frozen_policy_revision = policy.policy_revision;
                ep.frozen_entry_mode = policy.mode;
            }
            if ep.submission_id.is_none() {
                ep.submission_id = Some(submission_id.to_owned());
            }
            ep.submission_state = Some(sub_state);
            if sub_ttl.is_some() {
                ep.submission_ttl_expires_at_secs = sub_ttl;
            }
            ep.updated_at_secs = now_secs;
        }
        return;
    }

    let episode_id = fresh_id(entry, "ep-entry");
    let route_classification = match policy.mode {
        EntryMode::Strict => RouteClassification::ManagedStrict,
        EntryMode::Flexible => RouteClassification::FlexibleDirect,
    };

    entry.episodes.insert(
        episode_id.clone(),
        EntryEpisodeRecord {
            episode_id,
            tenant_id: tenant_id.to_owned(),
            community_id: community_id.to_owned(),
            resource_id: policy.resource_id,
            subject_id: subject_id.to_owned(),
            entry_generation,
            frozen_policy_id: policy.id,
            frozen_policy_revision: policy.policy_revision,
            frozen_entry_mode: policy.mode,
            submission_id: Some(submission_id.to_owned()),
            submission_state: Some(sub_state),
            submission_ttl_expires_at_secs: sub_ttl,
            local_decision: EntryLocalDecision::Pending,
            route_classification,
            recovery_action: None,
            telegram_observation: ObservationPresence::Unknown,
            channel_read_observed: false,
            discussion_member_observed: ObservationPresence::Unknown,
            created_at_secs: now_secs,
            updated_at_secs: now_secs,
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core_ops::{
            browser_session::ensure_synthetic_dev25_fixtures,
            entry::model::{DEV29_SEED_TS_SECS, RESOURCE_ALPHA_BASIC, RESOURCE_ALPHA_PRIMARY},
            management_ops::StepUpProofRecord,
            onboarding::model::{OnboardingSubmissionRecord, SubmissionState},
        },
        mfa::MfaState,
    };

    fn seeded_mfa() -> MfaState {
        let mut state = MfaState::default();
        let _ = ensure_synthetic_dev25_fixtures(&mut state);
        state
    }

    fn make_ctx(subject_id: &'static str, now_secs: i64) -> EntryContext<'static> {
        EntryContext {
            subject_id,
            session_id: "sess-s2-dev29",
            session_purpose: "STANDARD",
            session_expires_at_secs: now_secs + 900,
            audience_bot_id: "bot-dev25-alpha",
            locale: "ru",
            correlation_id: "corr-s2-dev29",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }

    fn seed_proof(
        mgmt: &mut ManagementOpsState,
        proof_id: &str,
        subject_id: &str,
        tenant_id: &str,
        resource_id: &str,
        now_secs: i64,
    ) {
        mgmt.proofs.insert(
            proof_id.to_owned(),
            StepUpProofRecord {
                reference_id: proof_id.to_owned(),
                subject_id: subject_id.to_owned(),
                session_id: "sess-s2-dev29".to_owned(),
                scope_kind: "TENANT".to_owned(),
                tenant_id: Some(tenant_id.to_owned()),
                resource_id: None,
                intent_id: format!("intent-{proof_id}"),
                intent_command_id: Some(CMD_RESOURCE_UPDATE.to_owned()),
                intent_target_id: Some(resource_id.to_owned()),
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

    #[test]
    fn dev26_resource_name_only_update_delegates_compatibly() {
        let mut state = seeded_mfa();
        let now = DEV29_SEED_TS_SECS + 10;
        let ctx = make_ctx("subj-dev25-owner", now);
        let init_ver = state.management_ops.resources[RESOURCE_ALPHA_PRIMARY].version;
        let init_policy_rev = state.entry.policies[RESOURCE_ALPHA_PRIMARY].policy_revision;

        seed_proof(
            &mut state.management_ops,
            "proof-dev26-compat",
            "subj-dev25-owner",
            "proj-alpha",
            RESOURCE_ALPHA_PRIMARY,
            now,
        );

        let req = json!({
            "request_id": "req-dev26-compat",
            "idempotency_key": "idem-dev26-compat",
            "expected_version": init_ver,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "intent": "CONFIGURE",
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "name": "Alpha Renamed DEV26"
            },
            "security_references": { "proof_id": "proof-dev26-compat" }
        });

        let out = handle_resource_update_unified(
            &state.authority,
            &mut state.management_ops,
            &mut state.step_up,
            &mut state.onboarding,
            &mut state.entry,
            &ctx,
            &req,
        )
        .expect("DEV-26 update delegates cleanly");

        assert!(out.mutated);
        assert_eq!(out.envelope["result"]["id"], RESOURCE_ALPHA_PRIMARY);
        assert_eq!(out.envelope["result"]["version"], init_ver + 1);
        assert_eq!(out.envelope["result"]["name"], "Alpha Renamed DEV26");
        assert_eq!(out.envelope["result"]["intent"], "CONFIGURE");
        // DEV-29 policy untouched on legacy name-only update
        assert_eq!(
            state.entry.policies[RESOURCE_ALPHA_PRIMARY].policy_revision,
            init_policy_rev
        );
        assert_eq!(
            state.management_ops.proofs["proof-dev26-compat"].state,
            "CONSUMED"
        );
    }

    #[test]
    fn dev29_strict_flexible_switches_cas_step_up_reuse_and_idempotency() {
        let mut state = seeded_mfa();
        let now = DEV29_SEED_TS_SECS + 50;
        let owner_ctx = make_ctx("subj-dev25-owner", now);
        let init_ver = state.management_ops.resources[RESOURCE_ALPHA_PRIMARY].version;

        // 1. Unauthorized admin (no entry.manage / BindingManage) -> 403 FORBIDDEN
        let admin_ctx = make_ctx("subj-dev25-admin", now);
        seed_proof(
            &mut state.management_ops,
            "proof-admin-deny",
            "subj-dev25-admin",
            "proj-alpha",
            RESOURCE_ALPHA_PRIMARY,
            now,
        );
        let admin_req = json!({
            "request_id": "req-admin-deny",
            "idempotency_key": "idem-admin-deny",
            "expected_version": init_ver,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "intent": "CONFIGURE",
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "name": "Blocked Name",
                "entry_mode": "FLEXIBLE",
                "initial_space_ids": [RESOURCE_ALPHA_PRIMARY],
                "expected_policy_revision": 1
            },
            "security_references": { "proof_id": "proof-admin-deny" }
        });
        let admin_err = handle_resource_update_unified(
            &state.authority,
            &mut state.management_ops,
            &mut state.step_up,
            &mut state.onboarding,
            &mut state.entry,
            &admin_ctx,
            &admin_req,
        )
        .expect_err("admin without capability must fail");
        assert_eq!(admin_err.status, 403);

        // 2. CAS conflict on expected_policy_revision preserves Step-Up proof & makes 0 mutations
        seed_proof(
            &mut state.management_ops,
            "proof-switch-flex",
            "subj-dev25-owner",
            "proj-alpha",
            RESOURCE_ALPHA_PRIMARY,
            now,
        );
        let stale_pol_req = json!({
            "request_id": "req-stale-pol",
            "idempotency_key": "idem-stale-pol",
            "expected_version": init_ver,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "intent": "CONFIGURE",
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "name": "Alpha Flexible",
                "entry_mode": "FLEXIBLE",
                "initial_space_ids": [RESOURCE_ALPHA_PRIMARY],
                "expected_policy_revision": 99
            },
            "security_references": { "proof_id": "proof-switch-flex" }
        });
        let cas_err = handle_resource_update_unified(
            &state.authority,
            &mut state.management_ops,
            &mut state.step_up,
            &mut state.onboarding,
            &mut state.entry,
            &owner_ctx,
            &stale_pol_req,
        )
        .expect_err("stale policy revision must conflict");
        assert_eq!(cas_err.status, 409);
        assert_eq!(cas_err.code, "VERSION_CONFLICT");
        assert_eq!(
            state.management_ops.proofs["proof-switch-flex"].state,
            "ACTIVE"
        );

        // 3. Valid STRICT -> FLEXIBLE transition
        let flex_req = json!({
            "request_id": "req-flex-1",
            "idempotency_key": "idem-flex-1",
            "expected_version": init_ver,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "intent": "CONFIGURE",
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "name": "Alpha Flexible Hub",
                "entry_mode": "FLEXIBLE",
                "initial_space_ids": [RESOURCE_ALPHA_PRIMARY],
                "expected_policy_revision": 1
            },
            "security_references": { "proof_id": "proof-switch-flex" }
        });
        let flex_out = handle_resource_update_unified(
            &state.authority,
            &mut state.management_ops,
            &mut state.step_up,
            &mut state.onboarding,
            &mut state.entry,
            &owner_ctx,
            &flex_req,
        )
        .expect("STRICT -> FLEXIBLE succeeds");
        assert!(flex_out.mutated);
        let res = &flex_out.envelope["result"];
        assert_eq!(res["id"], RESOURCE_ALPHA_PRIMARY);
        assert_eq!(res["version"], init_ver + 1);
        assert_eq!(res["state"], "ACTIVE");
        assert_eq!(res["initial_space_policy_id"], "pol-alpha-1");
        assert_eq!(res["initial_space_policy_revision"], 2);
        assert_eq!(res["entry_policy_revision"], 2);
        assert!(res["protection_mode"].is_null());
        assert_eq!(res["intent"], "CONFIGURE");

        assert_eq!(
            state.entry.policies[RESOURCE_ALPHA_PRIMARY].mode,
            EntryMode::Flexible
        );
        assert_eq!(
            state.onboarding.communities["comm-alpha"].initial_space_policy_revision,
            2
        );
        assert_eq!(
            state.management_ops.proofs["proof-switch-flex"].state,
            "CONSUMED"
        );
        assert_eq!(state.entry.operations.len(), 1);
        let op = state.entry.operations.values().next().expect("op exists");
        assert_eq!(op.intent_id, IP_ENTRY_POLICY_WRITE);
        assert_eq!(op.state, EntryOperationState::Confirmed);

        // 4. Identical idempotency replay returns stored receipt without mutating or failing on consumed proof
        let replay = handle_resource_update_unified(
            &state.authority,
            &mut state.management_ops,
            &mut state.step_up,
            &mut state.onboarding,
            &mut state.entry,
            &owner_ctx,
            &flex_req,
        )
        .expect("idempotent replay succeeds");
        assert!(!replay.mutated);
        assert_eq!(replay.envelope["result"]["entry_policy_revision"], 2);
        assert_eq!(state.entry.operations.len(), 1);

        // 5. Reusing consumed proof on a new key for FLEXIBLE -> STRICT fails with 409 INVALID_STATE
        let reuse_req = json!({
            "request_id": "req-strict-reuse",
            "idempotency_key": "idem-strict-reuse",
            "expected_version": init_ver + 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "intent": "CONFIGURE",
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "name": "Alpha Back To Strict",
                "entry_mode": "STRICT",
                "initial_space_ids": [RESOURCE_ALPHA_PRIMARY],
                "expected_policy_revision": 2
            },
            "security_references": { "proof_id": "proof-switch-flex" }
        });
        let reuse_err = handle_resource_update_unified(
            &state.authority,
            &mut state.management_ops,
            &mut state.step_up,
            &mut state.onboarding,
            &mut state.entry,
            &owner_ctx,
            &reuse_req,
        )
        .expect_err("reused StepUpProof must be rejected");
        assert_eq!(reuse_err.status, 409);
        assert_eq!(reuse_err.detail_code, "STEP_UP_PROOF_ALREADY_CONSUMED");

        // 6. Fresh proof succeeds for FLEXIBLE -> STRICT
        seed_proof(
            &mut state.management_ops,
            "proof-back-strict",
            "subj-dev25-owner",
            "proj-alpha",
            RESOURCE_ALPHA_PRIMARY,
            now + 5,
        );
        let strict_req = json!({
            "request_id": "req-strict-ok",
            "idempotency_key": "idem-strict-ok",
            "expected_version": init_ver + 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "intent": "CONFIGURE",
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "name": "Alpha Back To Strict",
                "entry_mode": "STRICT",
                "initial_space_ids": [RESOURCE_ALPHA_PRIMARY],
                "expected_policy_revision": 2
            },
            "security_references": { "proof_id": "proof-back-strict" }
        });
        let strict_out = handle_resource_update_unified(
            &state.authority,
            &mut state.management_ops,
            &mut state.step_up,
            &mut state.onboarding,
            &mut state.entry,
            &owner_ctx,
            &strict_req,
        )
        .expect("FLEXIBLE -> STRICT with fresh proof succeeds");
        assert!(strict_out.mutated);
        assert_eq!(strict_out.envelope["result"]["entry_policy_revision"], 3);
        assert_eq!(
            state.entry.policies[RESOURCE_ALPHA_PRIMARY].mode,
            EntryMode::Strict
        );
    }

    #[test]
    fn basic_group_strict_update_fails_closed_with_zero_partial_write_or_proof_consumption() {
        let mut state = seeded_mfa();
        let now = DEV29_SEED_TS_SECS + 100;
        let owner_ctx = make_ctx("subj-dev25-owner", now);

        seed_proof(
            &mut state.management_ops,
            "proof-basic-strict",
            "subj-dev25-owner",
            "proj-alpha",
            RESOURCE_ALPHA_BASIC,
            now,
        );

        let res_before = state.management_ops.resources[RESOURCE_ALPHA_BASIC].clone();
        let pol_before = state.entry.policies[RESOURCE_ALPHA_BASIC].clone();
        let ops_before = state.entry.operations.len();

        let req = json!({
            "request_id": "req-basic-strict",
            "idempotency_key": "idem-basic-strict",
            "expected_version": res_before.version,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "intent": "CONFIGURE",
                "resource_id": RESOURCE_ALPHA_BASIC,
                "name": "Should Not Persist",
                "entry_mode": "STRICT",
                "initial_space_ids": [RESOURCE_ALPHA_BASIC],
                "expected_policy_revision": pol_before.policy_revision
            },
            "security_references": { "proof_id": "proof-basic-strict" }
        });

        let err = handle_resource_update_unified(
            &state.authority,
            &mut state.management_ops,
            &mut state.step_up,
            &mut state.onboarding,
            &mut state.entry,
            &owner_ctx,
            &req,
        )
        .expect_err("BasicGroup STRICT must fail closed");

        assert_eq!(err.status, 409);
        assert_eq!(err.code, "INVALID_STATE");
        assert_eq!(err.detail_code, "STRICT_ENTRY_UNSUPPORTED");

        // Zero partial write anywhere & Step-Up proof still ACTIVE
        assert_eq!(
            state.management_ops.resources[RESOURCE_ALPHA_BASIC],
            res_before
        );
        assert_eq!(state.entry.policies[RESOURCE_ALPHA_BASIC], pol_before);
        assert_eq!(state.entry.operations.len(), ops_before);
        assert_eq!(
            state.management_ops.proofs["proof-basic-strict"].state,
            "ACTIVE"
        );
    }

    #[test]
    fn frozen_policy_snapshot_on_onboarding_start_is_preserved_across_later_mode_switches() {
        let mut state = seeded_mfa();
        let now = DEV29_SEED_TS_SECS + 200;

        // Seed an onboarding submission for subj-dev25-applicant in comm-alpha (currently STRICT rev 1)
        state.onboarding.submissions.insert(
            "sub-freeze-1".to_owned(),
            OnboardingSubmissionRecord {
                submission_id: "sub-freeze-1".to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                subject_id: "subj-dev25-applicant".to_owned(),
                form_id: "form-alpha-v1".to_owned(),
                form_version: 1,
                rules_version: 1,
                entry_generation: 1,
                state: SubmissionState::InProgress,
                version: 1,
                answer: None,
                accepted_rules: false,
                rules_accepted_at_secs: None,
                initial_space_policy_id: "isp-alpha".to_owned(),
                initial_space_policy_revision: 1,
                expiry_reason: None,
                created_at_secs: now,
                last_activity_at_secs: now,
                expires_at_secs: now + 604_800,
                submitted_at_secs: None,
            },
        );

        let start_req = json!({
            "request_id": "req-onb-start-1",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "community_id": "comm-alpha" }
        });
        let start_env = json!({
            "request_id": "req-onb-start-1",
            "result": {
                "submission_id": "sub-freeze-1",
                "state": "IN_PROGRESS",
                "entry_generation": 1
            },
            "correlation_id": "corr-start-1"
        });

        sync_frozen_policy_on_onboarding_start(
            &mut state.entry,
            &state.onboarding,
            "subj-dev25-applicant",
            &start_req,
            &start_env,
            now,
        );

        let ep_before = state
            .entry
            .latest_episode_for_subject("proj-alpha", RESOURCE_ALPHA_PRIMARY, "subj-dev25-applicant")
            .expect("episode created")
            .clone();
        assert_eq!(ep_before.frozen_policy_id, "pol-alpha-1");
        assert_eq!(ep_before.frozen_policy_revision, 1);
        assert_eq!(ep_before.frozen_entry_mode, EntryMode::Strict);
        assert_eq!(ep_before.submission_id.as_deref(), Some("sub-freeze-1"));

        // A later draft save renews the submission deadline, not the frozen mode.
        let renewed = now + 604_860;
        state.onboarding.submissions.get_mut("sub-freeze-1").unwrap().expires_at_secs = renewed;
        let shown = super::super::operations::episode_to_json(&ep_before, &state.onboarding);
        assert_eq!(shown["submission_ttl_expires_at"], super::super::format_utc_rfc3339(renewed));
        assert_eq!(shown["frozen_entry_mode"], "STRICT");

        // Switch resource policy from STRICT (rev 1) -> FLEXIBLE (rev 2)
        let owner_ctx = make_ctx("subj-dev25-owner", now + 30);
        let init_ver = state.management_ops.resources[RESOURCE_ALPHA_PRIMARY].version;
        seed_proof(
            &mut state.management_ops,
            "proof-freeze-switch",
            "subj-dev25-owner",
            "proj-alpha",
            RESOURCE_ALPHA_PRIMARY,
            now + 30,
        );
        let switch_req = json!({
            "request_id": "req-freeze-switch",
            "idempotency_key": "idem-freeze-switch",
            "expected_version": init_ver,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "intent": "CONFIGURE",
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "name": "Alpha Switched To Flexible",
                "entry_mode": "FLEXIBLE",
                "initial_space_ids": [RESOURCE_ALPHA_PRIMARY],
                "expected_policy_revision": 1
            },
            "security_references": { "proof_id": "proof-freeze-switch" }
        });
        let _ = handle_resource_update_unified(
            &state.authority,
            &mut state.management_ops,
            &mut state.step_up,
            &mut state.onboarding,
            &mut state.entry,
            &owner_ctx,
            &switch_req,
        )
        .expect("policy switch succeeds");

        // Re-running sync on the already-started episode MUST NOT rewrite its frozen snapshot
        sync_frozen_policy_on_onboarding_start(
            &mut state.entry,
            &state.onboarding,
            "subj-dev25-applicant",
            &start_req,
            &start_env,
            now + 60,
        );
        let ep_after = state
            .entry
            .latest_episode_for_subject("proj-alpha", RESOURCE_ALPHA_PRIMARY, "subj-dev25-applicant")
            .expect("episode preserved");
        assert_eq!(ep_after.episode_id, ep_before.episode_id);
        assert_eq!(ep_after.frozen_policy_id, "pol-alpha-1");
        assert_eq!(ep_after.frozen_policy_revision, 1);
        assert_eq!(ep_after.frozen_entry_mode, EntryMode::Strict);

        // A NEW subject starting onboarding after the switch gets the NEW frozen policy (FLEXIBLE rev 2)
        state.onboarding.submissions.insert(
            "sub-freeze-2".to_owned(),
            OnboardingSubmissionRecord {
                submission_id: "sub-freeze-2".to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                subject_id: "sub-applicant-2".to_owned(),
                form_id: "form-alpha-v1".to_owned(),
                form_version: 1,
                rules_version: 1,
                entry_generation: 1,
                state: SubmissionState::InProgress,
                version: 1,
                answer: None,
                accepted_rules: false,
                rules_accepted_at_secs: None,
                initial_space_policy_id: "isp-alpha".to_owned(),
                initial_space_policy_revision: 2,
                expiry_reason: None,
                created_at_secs: now + 90,
                last_activity_at_secs: now + 90,
                expires_at_secs: now + 90 + 604_800,
                submitted_at_secs: None,
            },
        );
        let start_env_2 = json!({
            "request_id": "req-onb-start-2",
            "result": {
                "submission_id": "sub-freeze-2",
                "state": "IN_PROGRESS",
                "entry_generation": 1
            },
            "correlation_id": "corr-start-2"
        });
        sync_frozen_policy_on_onboarding_start(
            &mut state.entry,
            &state.onboarding,
            "sub-applicant-2",
            &start_req,
            &start_env_2,
            now + 90,
        );
        let ep_new = state
            .entry
            .latest_episode_for_subject("proj-alpha", RESOURCE_ALPHA_PRIMARY, "sub-applicant-2")
            .expect("new subject episode created");
        assert_eq!(ep_new.frozen_policy_id, "pol-alpha-1");
        assert_eq!(ep_new.frozen_policy_revision, 2);
        assert_eq!(ep_new.frozen_entry_mode, EntryMode::Flexible);
    }
}
