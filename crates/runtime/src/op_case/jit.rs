//! OP_CASE lifecycle and dual-control JIT grant mutations:
//! `open_case`, `request_jit`, `decide_jit`, and `revoke_jit`.
//! All mutations require a server-verified `OpServerContext` and enforce
//! separate OP roles, independent authorizer separation, step-up proofs,
//! strict TTL caps, CAS versioning, and idempotent mutation receipts.
#![allow(dead_code)]

use super::{
    identity,
    model::{
        ApprovalState, JitGrant, JitGrantState, OP_APPROVAL_MAX_TTL_SECS, OP_CASE_MAX_TTL_SECS,
        OP_JIT_MAX_TTL_SECS, OpApproval, OpCase, OpCaseScope, OpCaseState, OpCaseStateKind,
        OpCommand, OpJitAction, OpMutationReceipt, OpProofAction, OpProofPhase, OpRole,
        OpRosterEntry, OpTrustHead,
    },
    policy,
    session::OpServerContext,
    store,
};
use crate::mfa::{
    MfaState,
    shared::{MfaError, MfaResult},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OpenCaseInput {
    pub(crate) scope: OpCaseScope,
    pub(crate) reason_code: String,
    pub(crate) requested_actions: Vec<OpJitAction>,
    pub(crate) duration_seconds: i64,
    pub(crate) idempotency_key: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RequestJitInput {
    pub(crate) case_id: String,
    pub(crate) requested_duration_seconds: i64,
    pub(crate) proof_id: String,
    pub(crate) idempotency_key: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DecideJitInput {
    pub(crate) grant_id: String,
    pub(crate) approve: bool,
    pub(crate) expected_version: u64,
    pub(crate) proof_id: String,
    pub(crate) idempotency_key: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RevokeJitInput {
    pub(crate) grant_id: String,
    pub(crate) expected_version: u64,
    pub(crate) proof_id: Option<String>,
    pub(crate) idempotency_key: String,
}

#[derive(Serialize)]
struct OpenCaseDigestPayload<'a> {
    scope: &'a OpCaseScope,
    reason_code: &'a str,
    requested_actions: &'a [OpJitAction],
    duration_seconds: i64,
}

#[derive(Serialize)]
struct RequestJitDigestPayload<'a> {
    op: &'static str,
    case_id: &'a str,
    requested_duration_seconds: i64,
}

#[derive(Serialize)]
struct DecideJitDigestPayload<'a> {
    op: &'static str,
    grant_id: &'a str,
    approve: bool,
    expected_version: u64,
}

#[derive(Serialize)]
struct RevokeJitDigestPayload<'a> {
    op: &'static str,
    grant_id: &'a str,
    expected_version: u64,
}

pub(crate) fn request_jit_intent_digest(
    case_id: &str,
    requested_duration_seconds: i64,
) -> MfaResult<String> {
    store::validate_id(case_id)?;
    store::canonical_digest(&RequestJitDigestPayload {
        op: "OP_JIT_REQUEST",
        case_id,
        requested_duration_seconds,
    })
}

pub(crate) fn decide_jit_intent_digest(
    grant_id: &str,
    approve: bool,
    expected_version: u64,
) -> MfaResult<String> {
    store::validate_id(grant_id)?;
    if expected_version == 0 {
        return Err(MfaError::InvalidInput);
    }
    store::canonical_digest(&DecideJitDigestPayload {
        op: "OP_JIT_DECIDE",
        grant_id,
        approve,
        expected_version,
    })
}

pub(crate) fn revoke_jit_intent_digest(
    grant_id: &str,
    expected_version: u64,
) -> MfaResult<String> {
    store::validate_id(grant_id)?;
    if expected_version == 0 {
        return Err(MfaError::InvalidInput);
    }
    store::canonical_digest(&RevokeJitDigestPayload {
        op: "OP_JIT_REVOKE",
        grant_id,
        expected_version,
    })
}

fn verify_active_context<'a>(
    state: &'a OpCaseState,
    ctx: &OpServerContext,
    now: i64,
) -> MfaResult<(&'a OpTrustHead, &'a OpRosterEntry)> {
    let session = state
        .sessions
        .get(ctx.session_id())
        .ok_or(MfaError::Denied)?;
    if session.revoked {
        return Err(MfaError::Denied);
    }
    if now >= session.expires_at
        || now >= session.idle_expires_at
        || now >= ctx.session_expires_at()
    {
        return Err(MfaError::Expired);
    }
    if session.principal_id != ctx.principal_id()
        || session.factor_id != ctx.factor_id()
        || session.roster_id != ctx.roster_id()
    {
        return Err(MfaError::Denied);
    }

    let (head, roster) = identity::verify_current_roster_entry(state, &session.roster_id)?;
    let principal = state
        .principals
        .get(&session.principal_id)
        .ok_or(MfaError::Denied)?;
    let factor = state
        .factors
        .get(&session.factor_id)
        .ok_or(MfaError::Denied)?;

    if !principal.active
        || principal.roster_id != session.roster_id
        || principal.issuer_id != head.issuer_id
        || principal.provider_subject != roster.provider_subject
        || principal.role != roster.role
        || principal.role != ctx.role()
    {
        return Err(MfaError::Denied);
    }
    if !factor.active
        || factor.principal_id != principal.id
        || !roster
            .allowed_fingerprints
            .contains(&factor.credential_fingerprint)
    {
        return Err(MfaError::Denied);
    }
    if session.provider_key_id != head.provider_key_id
        || session.issuer_epoch != head.issuer_epoch
        || session.auth_generation != head.auth_generation
        || principal.auth_generation != head.auth_generation
        || session.identity_epoch != roster.identity_epoch
        || principal.identity_epoch != roster.identity_epoch
        || session.role_epoch != roster.role_epoch
        || principal.role_epoch != roster.role_epoch
        || ctx.issuer_epoch() != head.issuer_epoch
        || ctx.identity_epoch() != roster.identity_epoch
        || ctx.role_epoch() != roster.role_epoch
        || ctx.auth_generation() != head.auth_generation
    {
        return Err(MfaError::Denied);
    }

    Ok((head, roster))
}

#[allow(clippy::too_many_arguments)]
fn verify_step_up_proof(
    state: &OpCaseState,
    head: &OpTrustHead,
    roster: &OpRosterEntry,
    ctx: &OpServerContext,
    proof_id: &str,
    expected_action: OpProofAction,
    expected_phase: OpProofPhase,
    expected_case_id: &str,
    expected_target_id: &str,
    expected_version: u64,
    expected_intent_digest: &str,
    now: i64,
) -> MfaResult<()> {
    store::validate_id(proof_id)?;
    let proof = state.proofs.get(proof_id).ok_or(MfaError::NotFound)?;
    if proof.consumed || proof.mutation_receipt_id.is_some() {
        return Err(MfaError::Consumed);
    }
    if now >= proof.expires_at {
        return Err(MfaError::Expired);
    }
    if proof.session_id != ctx.session_id()
        || proof.principal_id != ctx.principal_id()
        || proof.provider_key_id != head.provider_key_id
        || proof.issuer_epoch != head.issuer_epoch
        || proof.identity_epoch != roster.identity_epoch
        || proof.role_epoch != roster.role_epoch
        || proof.auth_generation != head.auth_generation
    {
        return Err(MfaError::Denied);
    }

    let factor = state.factors.get(&proof.factor_id).ok_or(MfaError::Denied)?;
    if !factor.active
        || factor.principal_id != ctx.principal_id()
        || !roster
            .allowed_fingerprints
            .contains(&factor.credential_fingerprint)
    {
        return Err(MfaError::Denied);
    }

    let binding = &proof.action_binding;
    if binding.action != expected_action
        || binding.phase != expected_phase
        || binding.case_id != expected_case_id
        || binding.target_id != expected_target_id
        || binding.expected_version != expected_version
        || !store::constant_time_eq_hex(&binding.intent_digest, expected_intent_digest)
    {
        return Err(MfaError::Denied);
    }

    Ok(())
}

fn roster_covers_scope_and_actions(
    head: &OpTrustHead,
    roster: &OpRosterEntry,
    scope: &OpCaseScope,
    actions: &[OpJitAction],
) -> bool {
    if actions.is_empty() || !actions.iter().all(|a| roster.allowed_actions.contains(a)) {
        return false;
    }
    match scope {
        OpCaseScope::TenantCase {
            tenant_id,
            resource_ids,
            ..
        } => {
            !resource_ids.is_empty()
                && roster.tenant_scopes.contains(tenant_id)
                && resource_ids
                    .iter()
                    .all(|r| roster.resource_scopes.contains(r))
        }
        OpCaseScope::Deployment { deployment_id } => deployment_id == &head.deployment_id,
    }
}

fn select_independent_authorizer_principal(
    state: &OpCaseState,
    head: &OpTrustHead,
    requester_roster: &OpRosterEntry,
    requester_principal_id: &str,
    scope: &OpCaseScope,
    actions: &[OpJitAction],
) -> MfaResult<String> {
    let req_fps: BTreeSet<&str> = requester_roster
        .allowed_fingerprints
        .iter()
        .map(String::as_str)
        .collect();

    let mut eligible_roster_count = 0usize;
    let mut unimported_eligible_exists = false;

    for candidate in state.roster.values() {
        if !candidate.enabled
            || candidate.role != OpRole::Authorizer
            || candidate.issuer_id != head.issuer_id
            || candidate.roster_id == requester_roster.roster_id
            || candidate.provider_subject == requester_roster.provider_subject
            || candidate.allowed_fingerprints.is_empty()
            || candidate
                .allowed_fingerprints
                .iter()
                .any(|fp| req_fps.contains(fp.as_str()))
            || !roster_covers_scope_and_actions(head, candidate, scope, actions)
        {
            continue;
        }

        eligible_roster_count += 1;

        let matching_principals: Vec<&str> = state
            .principals
            .values()
            .filter(|p| {
                p.roster_id == candidate.roster_id
                    && p.issuer_id == head.issuer_id
                    && p.provider_subject == candidate.provider_subject
            })
            .map(|p| p.id.as_str())
            .collect();

        if matching_principals.is_empty() {
            unimported_eligible_exists = true;
            continue;
        }

        for principal_id in matching_principals {
            let Some(principal) = state.principals.get(principal_id) else {
                continue;
            };
            if !principal.active
                || principal.role != OpRole::Authorizer
                || principal.identity_epoch != candidate.identity_epoch
                || principal.role_epoch != candidate.role_epoch
                || principal.auth_generation != head.auth_generation
            {
                continue;
            }
            if identity::assert_distinct_independent_principals(
                state,
                requester_principal_id,
                principal_id,
            )
            .is_ok()
            {
                return Ok(principal_id.to_owned());
            }
        }
    }

    if eligible_roster_count == 0 {
        Err(MfaError::Denied)
    } else if unimported_eligible_exists {
        Err(MfaError::AuthorityUnavailable)
    } else {
        Err(MfaError::Denied)
    }
}

pub(crate) fn open_case(
    state: &mut MfaState,
    ctx: &OpServerContext,
    input: OpenCaseInput,
    now: i64,
) -> MfaResult<OpCase> {
    let (head, roster) = {
        let (h, r) = verify_active_context(&state.op_case, ctx, now)?;
        (h.clone(), r.clone())
    };
    if ctx.role() != OpRole::Requester || roster.role != OpRole::Requester {
        return Err(MfaError::Denied);
    }

    store::validate_id(&input.idempotency_key)?;
    store::validate_id(&input.reason_code)?;
    if !(1..=OP_CASE_MAX_TTL_SECS).contains(&input.duration_seconds) {
        return Err(MfaError::InvalidInput);
    }
    if input.requested_actions.is_empty() {
        return Err(MfaError::InvalidInput);
    }

    let normalized_actions: Vec<OpJitAction> = input
        .requested_actions
        .into_iter()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    if !normalized_actions
        .iter()
        .all(|a| roster.allowed_actions.contains(a))
    {
        return Err(MfaError::Denied);
    }

    let normalized_scope = match input.scope {
        OpCaseScope::TenantCase {
            tenant_id,
            ticket_id,
            resource_ids,
        } => {
            store::validate_id(&tenant_id)?;
            store::validate_id(&ticket_id)?;
            if !normalized_actions
                .iter()
                .all(|a| matches!(a, OpJitAction::DiagnosticsRead))
            {
                return Err(MfaError::Denied);
            }
            if resource_ids.is_empty() {
                return Err(MfaError::Denied);
            }
            let mut dedup_resources = BTreeSet::new();
            for resource_id in resource_ids {
                store::validate_id(&resource_id)?;
                dedup_resources.insert(resource_id);
            }
            let normalized_resources: Vec<String> = dedup_resources.into_iter().collect();
            if !roster.tenant_scopes.contains(&tenant_id)
                || !normalized_resources
                    .iter()
                    .all(|r| roster.resource_scopes.contains(r))
            {
                return Err(MfaError::Denied);
            }
            OpCaseScope::TenantCase {
                tenant_id,
                ticket_id,
                resource_ids: normalized_resources,
            }
        }
        OpCaseScope::Deployment { deployment_id } => {
            store::validate_id(&deployment_id)?;
            if deployment_id != head.deployment_id {
                return Err(MfaError::Denied);
            }
            if normalized_actions.contains(&OpJitAction::DiagnosticsRead)
                || !normalized_actions.iter().all(|a| {
                    matches!(
                        a,
                        OpJitAction::ConfigRead
                            | OpJitAction::ConfigApply
                            | OpJitAction::ConfigActivate
                            | OpJitAction::ConfigMigrate
                            | OpJitAction::ReleaseSwitch
                    )
                })
            {
                return Err(MfaError::Denied);
            }
            OpCaseScope::Deployment { deployment_id }
        }
    };

    let intent_digest = store::canonical_digest(&OpenCaseDigestPayload {
        scope: &normalized_scope,
        reason_code: &input.reason_code,
        requested_actions: &normalized_actions,
        duration_seconds: input.duration_seconds,
    })?;

    if let Some(receipt) = store::lookup_idempotent(
        &state.op_case,
        OpCommand::OpCaseOpen,
        ctx.principal_id(),
        &input.idempotency_key,
        &intent_digest,
    )? {
        let existing = state
            .op_case
            .cases
            .get(&receipt.result_ref)
            .cloned()
            .ok_or(MfaError::NotFound)?;
        if existing.operator_principal_id != ctx.principal_id() {
            return Err(MfaError::Denied);
        }
        return Ok(existing);
    }

    if let OpCaseScope::TenantCase {
        tenant_id,
        ticket_id,
        resource_ids,
    } = &normalized_scope
    {
        policy::validate_ticket_link(state, tenant_id, ticket_id, resource_ids)?;
    }

    let expires_at = now
        .checked_add(input.duration_seconds)
        .ok_or(MfaError::InvalidInput)?;
    let case_id = store::fresh_id("op_case")?;
    let receipt_id = store::fresh_id("rcpt")?;

    let op_case = OpCase {
        id: case_id.clone(),
        operator_principal_id: ctx.principal_id().to_owned(),
        scope: normalized_scope,
        reason_code: input.reason_code,
        requested_actions: normalized_actions,
        state: OpCaseStateKind::Open,
        version: 1,
        created_at: now,
        expires_at,
        updated_at: now,
    };

    let receipt = OpMutationReceipt {
        id: receipt_id,
        command: OpCommand::OpCaseOpen,
        actor_principal_id: ctx.principal_id().to_owned(),
        session_id: ctx.session_id().to_owned(),
        target_id: case_id.clone(),
        result_ref: case_id.clone(),
        idempotency_key: input.idempotency_key,
        intent_digest,
        committed_at: now,
    };

    store::store_receipt(&mut state.op_case, receipt)?;
    state.op_case.cases.insert(case_id.clone(), op_case.clone());
    store::record_history(
        &mut state.op_case,
        &case_id,
        None,
        ctx.principal_id(),
        OpCommand::OpCaseOpen,
        "OPEN",
        op_case.version,
        now,
    )?;
    let _ = store::record_audit(
        &mut state.op_case,
        OpCommand::OpCaseOpen,
        ctx.principal_id(),
        ctx.session_id(),
        Some(&case_id),
        None,
        "OPENED",
        now,
    )?;

    Ok(op_case)
}

pub(crate) fn request_jit(
    state: &mut MfaState,
    ctx: &OpServerContext,
    input: RequestJitInput,
    now: i64,
) -> MfaResult<(JitGrant, OpApproval, OpMutationReceipt)> {
    let (head, requester_roster) = {
        let (h, r) = verify_active_context(&state.op_case, ctx, now)?;
        (h.clone(), r.clone())
    };
    if ctx.role() != OpRole::Requester || requester_roster.role != OpRole::Requester {
        return Err(MfaError::Denied);
    }

    store::validate_id(&input.case_id)?;
    store::validate_id(&input.proof_id)?;
    store::validate_id(&input.idempotency_key)?;
    if !(1..=OP_JIT_MAX_TTL_SECS).contains(&input.requested_duration_seconds) {
        return Err(MfaError::InvalidInput);
    }

    let intent_digest =
        request_jit_intent_digest(&input.case_id, input.requested_duration_seconds)?;

    if let Some(receipt) = store::lookup_idempotent(
        &state.op_case,
        OpCommand::OpJitRequest,
        ctx.principal_id(),
        &input.idempotency_key,
        &intent_digest,
    )? {
        let grant = state
            .op_case
            .grants
            .get(&receipt.result_ref)
            .cloned()
            .ok_or(MfaError::NotFound)?;
        if grant.operator_principal_id != ctx.principal_id() {
            return Err(MfaError::Denied);
        }
        let approval = state
            .op_case
            .approvals
            .get(&grant.approval_id)
            .cloned()
            .ok_or(MfaError::NotFound)?;
        return Ok((grant, approval, receipt));
    }

    let case = state
        .op_case
        .cases
        .get(&input.case_id)
        .cloned()
        .ok_or(MfaError::NotFound)?;
    if case.operator_principal_id != ctx.principal_id() {
        return Err(MfaError::Denied);
    }
    if case.state == OpCaseStateKind::Expired || now >= case.expires_at {
        return Err(MfaError::Expired);
    }
    if case.state != OpCaseStateKind::Open {
        return Err(MfaError::Denied);
    }
    if !roster_covers_scope_and_actions(
        &head,
        &requester_roster,
        &case.scope,
        &case.requested_actions,
    ) {
        return Err(MfaError::Denied);
    }
    match &case.scope {
        OpCaseScope::TenantCase {
            tenant_id,
            ticket_id,
            resource_ids,
        } => {
            if !case
                .requested_actions
                .iter()
                .all(|a| matches!(a, OpJitAction::DiagnosticsRead))
            {
                return Err(MfaError::Denied);
            }
            policy::validate_ticket_link(state, tenant_id, ticket_id, resource_ids)?;
        }
        OpCaseScope::Deployment { deployment_id } => {
            if deployment_id != &head.deployment_id
                || case.requested_actions.contains(&OpJitAction::DiagnosticsRead)
                || !case.requested_actions.iter().all(|a| {
                    matches!(
                        a,
                        OpJitAction::ConfigRead
                            | OpJitAction::ConfigApply
                            | OpJitAction::ConfigActivate
                            | OpJitAction::ConfigMigrate
                            | OpJitAction::ReleaseSwitch
                    )
                })
            {
                return Err(MfaError::Denied);
            }
        }
    }

    verify_step_up_proof(
        &state.op_case,
        &head,
        &requester_roster,
        ctx,
        &input.proof_id,
        OpProofAction::OpJitRequest,
        OpProofPhase::JitRequest,
        &case.id,
        &case.id,
        case.version,
        &intent_digest,
        now,
    )?;

    let approver_principal_id = select_independent_authorizer_principal(
        &state.op_case,
        &head,
        &requester_roster,
        ctx.principal_id(),
        &case.scope,
        &case.requested_actions,
    )?;

    let request_expires_at = now
        .checked_add(OP_APPROVAL_MAX_TTL_SECS)
        .ok_or(MfaError::InvalidInput)?
        .min(case.expires_at)
        .min(ctx.session_expires_at());
    if request_expires_at <= now {
        return Err(MfaError::Expired);
    }

    let grant_id = store::fresh_id("jit")?;
    let approval_id = store::fresh_id("appr")?;
    let request_receipt_id = store::fresh_id("rcpt")?;

    let approval_tenant_id = match &case.scope {
        OpCaseScope::TenantCase { tenant_id, .. } => Some(tenant_id.clone()),
        OpCaseScope::Deployment { .. } => None,
    };

    let grant = JitGrant {
        id: grant_id.clone(),
        case_id: case.id.clone(),
        operator_principal_id: ctx.principal_id().to_owned(),
        requester_session_id: ctx.session_id().to_owned(),
        approval_id: approval_id.clone(),
        scope: case.scope.clone(),
        actions: case.requested_actions.clone(),
        state: JitGrantState::Pending,
        version: 1,
        requested_duration_seconds: input.requested_duration_seconds,
        request_receipt_id: request_receipt_id.clone(),
        decision_receipt_id: None,
        revoke_receipt_id: None,
        created_at: now,
        request_expires_at,
        activated_at: None,
        expires_at: None,
        terminated_at: None,
    };

    let approval = OpApproval {
        id: approval_id.clone(),
        grant_id: grant_id.clone(),
        case_id: case.id.clone(),
        tenant_id: approval_tenant_id,
        approver_principal_id,
        approver_session_id: None,
        state: ApprovalState::Pending,
        decision_receipt_id: None,
        created_at: now,
        expires_at: request_expires_at,
        decided_at: None,
    };

    let receipt = OpMutationReceipt {
        id: request_receipt_id.clone(),
        command: OpCommand::OpJitRequest,
        actor_principal_id: ctx.principal_id().to_owned(),
        session_id: ctx.session_id().to_owned(),
        target_id: case.id.clone(),
        result_ref: grant_id.clone(),
        idempotency_key: input.idempotency_key,
        intent_digest,
        committed_at: now,
    };

    store::store_receipt(&mut state.op_case, receipt.clone())?;
    let stored_proof = state
        .op_case
        .proofs
        .get_mut(&input.proof_id)
        .ok_or(MfaError::NotFound)?;
    stored_proof.consumed = true;
    stored_proof.mutation_receipt_id = Some(request_receipt_id);

    state.op_case.grants.insert(grant_id.clone(), grant.clone());
    state
        .op_case
        .approvals
        .insert(approval_id, approval.clone());
    store::record_history(
        &mut state.op_case,
        &case.id,
        Some(&grant_id),
        ctx.principal_id(),
        OpCommand::OpJitRequest,
        "PENDING",
        grant.version,
        now,
    )?;
    let _ = store::record_audit(
        &mut state.op_case,
        OpCommand::OpJitRequest,
        ctx.principal_id(),
        ctx.session_id(),
        Some(&case.id),
        Some(&grant_id),
        "REQUESTED",
        now,
    )?;

    Ok((grant, approval, receipt))
}

pub(crate) fn decide_jit(
    state: &mut MfaState,
    ctx: &OpServerContext,
    input: DecideJitInput,
    now: i64,
) -> MfaResult<(JitGrant, OpApproval, OpMutationReceipt)> {
    let (head, authorizer_roster) = {
        let (h, r) = verify_active_context(&state.op_case, ctx, now)?;
        (h.clone(), r.clone())
    };
    if ctx.role() != OpRole::Authorizer || authorizer_roster.role != OpRole::Authorizer {
        return Err(MfaError::Denied);
    }

    store::validate_id(&input.grant_id)?;
    store::validate_id(&input.proof_id)?;
    store::validate_id(&input.idempotency_key)?;
    if input.expected_version == 0 {
        return Err(MfaError::InvalidInput);
    }

    let intent_digest =
        decide_jit_intent_digest(&input.grant_id, input.approve, input.expected_version)?;

    if let Some(receipt) = store::lookup_idempotent(
        &state.op_case,
        OpCommand::OpJitDecide,
        ctx.principal_id(),
        &input.idempotency_key,
        &intent_digest,
    )? {
        let grant = state
            .op_case
            .grants
            .get(&receipt.result_ref)
            .cloned()
            .ok_or(MfaError::NotFound)?;
        let approval = state
            .op_case
            .approvals
            .get(&grant.approval_id)
            .cloned()
            .ok_or(MfaError::NotFound)?;
        if approval.approver_principal_id != ctx.principal_id() {
            return Err(MfaError::Denied);
        }
        return Ok((grant, approval, receipt));
    }

    let mut grant = state
        .op_case
        .grants
        .get(&input.grant_id)
        .cloned()
        .ok_or(MfaError::NotFound)?;
    if grant.version != input.expected_version || grant.state != JitGrantState::Pending {
        return Err(MfaError::Conflict);
    }
    if now >= grant.request_expires_at {
        return Err(MfaError::Expired);
    }

    let mut approval = state
        .op_case
        .approvals
        .get(&grant.approval_id)
        .cloned()
        .ok_or(MfaError::NotFound)?;
    if approval.id != grant.approval_id
        || approval.grant_id != grant.id
        || approval.case_id != grant.case_id
        || approval.state != ApprovalState::Pending
    {
        return Err(MfaError::Conflict);
    }
    if now >= approval.expires_at {
        return Err(MfaError::Expired);
    }
    if approval.approver_principal_id != ctx.principal_id() {
        return Err(MfaError::Denied);
    }

    let case = state
        .op_case
        .cases
        .get(&grant.case_id)
        .cloned()
        .ok_or(MfaError::NotFound)?;
    if case.operator_principal_id != grant.operator_principal_id {
        return Err(MfaError::Denied);
    }
    if case.state == OpCaseStateKind::Expired || now >= case.expires_at {
        return Err(MfaError::Expired);
    }
    if case.state != OpCaseStateKind::Open {
        return Err(MfaError::Denied);
    }

    identity::assert_distinct_independent_principals(
        &state.op_case,
        &grant.operator_principal_id,
        ctx.principal_id(),
    )?;

    if !roster_covers_scope_and_actions(&head, &authorizer_roster, &grant.scope, &grant.actions) {
        return Err(MfaError::Denied);
    }
    if input.approve {
        if let OpCaseScope::TenantCase {
            tenant_id,
            ticket_id,
            resource_ids,
        } = &grant.scope
        {
            policy::validate_ticket_link(state, tenant_id, ticket_id, resource_ids)?;
        }
    }

    let req_session_expires_at = {
        let req_session = state
            .op_case
            .sessions
            .get(&grant.requester_session_id)
            .ok_or(MfaError::Denied)?;
        if req_session.revoked || req_session.principal_id != grant.operator_principal_id {
            return Err(MfaError::Denied);
        }
        if now >= req_session.expires_at {
            return Err(MfaError::Expired);
        }
        if input.approve {
            if now >= req_session.idle_expires_at {
                return Err(MfaError::Expired);
            }
            let req_principal = state
                .op_case
                .principals
                .get(&grant.operator_principal_id)
                .ok_or(MfaError::Denied)?;
            let (_req_head, req_roster) =
                identity::verify_current_roster_entry(&state.op_case, &req_principal.roster_id)?;
            if !req_principal.active
                || req_session.roster_id != req_principal.roster_id
                || req_session.provider_key_id != head.provider_key_id
                || req_session.issuer_epoch != head.issuer_epoch
                || req_session.auth_generation != head.auth_generation
                || req_session.identity_epoch != req_roster.identity_epoch
                || req_session.role_epoch != req_roster.role_epoch
            {
                return Err(MfaError::Denied);
            }
        }
        req_session.expires_at
    };

    verify_step_up_proof(
        &state.op_case,
        &head,
        &authorizer_roster,
        ctx,
        &input.proof_id,
        OpProofAction::OpJitDecide,
        OpProofPhase::JitDecide,
        &grant.case_id,
        &grant.id,
        grant.version,
        &intent_digest,
        now,
    )?;

    let grant_expires_at = if input.approve {
        let requested_end = now
            .checked_add(grant.requested_duration_seconds)
            .ok_or(MfaError::InvalidInput)?;
        let max_jit_end = now
            .checked_add(OP_JIT_MAX_TTL_SECS)
            .ok_or(MfaError::InvalidInput)?;
        let capped = requested_end
            .min(max_jit_end)
            .min(approval.expires_at)
            .min(case.expires_at)
            .min(req_session_expires_at)
            .min(ctx.session_expires_at());
        if capped <= now {
            return Err(MfaError::Denied);
        }
        Some(capped)
    } else {
        None
    };

    let next_ver = store::next_version(grant.version)?;
    let decision_receipt_id = store::fresh_id("rcpt")?;

    let receipt = OpMutationReceipt {
        id: decision_receipt_id.clone(),
        command: OpCommand::OpJitDecide,
        actor_principal_id: ctx.principal_id().to_owned(),
        session_id: ctx.session_id().to_owned(),
        target_id: grant.id.clone(),
        result_ref: grant.id.clone(),
        idempotency_key: input.idempotency_key,
        intent_digest,
        committed_at: now,
    };

    store::store_receipt(&mut state.op_case, receipt.clone())?;
    let stored_proof = state
        .op_case
        .proofs
        .get_mut(&input.proof_id)
        .ok_or(MfaError::NotFound)?;
    stored_proof.consumed = true;
    stored_proof.mutation_receipt_id = Some(decision_receipt_id.clone());

    grant.version = next_ver;
    grant.decision_receipt_id = Some(decision_receipt_id.clone());
    approval.approver_session_id = Some(ctx.session_id().to_owned());
    approval.decision_receipt_id = Some(decision_receipt_id);
    approval.decided_at = Some(now);

    let (state_label, outcome) = if input.approve {
        grant.state = JitGrantState::Active;
        grant.activated_at = Some(now);
        grant.expires_at = grant_expires_at;
        approval.state = ApprovalState::Approved;
        ("ACTIVE", "APPROVED")
    } else {
        grant.state = JitGrantState::Rejected;
        grant.terminated_at = Some(now);
        approval.state = ApprovalState::Rejected;
        ("REJECTED", "REJECTED")
    };

    state.op_case.grants.insert(grant.id.clone(), grant.clone());
    state
        .op_case
        .approvals
        .insert(approval.id.clone(), approval.clone());
    store::record_history(
        &mut state.op_case,
        &grant.case_id,
        Some(&grant.id),
        ctx.principal_id(),
        OpCommand::OpJitDecide,
        state_label,
        grant.version,
        now,
    )?;
    let _ = store::record_audit(
        &mut state.op_case,
        OpCommand::OpJitDecide,
        ctx.principal_id(),
        ctx.session_id(),
        Some(&grant.case_id),
        Some(&grant.id),
        outcome,
        now,
    )?;

    Ok((grant, approval, receipt))
}

pub(crate) fn revoke_jit(
    state: &mut MfaState,
    ctx: &OpServerContext,
    input: RevokeJitInput,
    now: i64,
) -> MfaResult<(JitGrant, OpMutationReceipt)> {
    let (head, actor_roster) = {
        let (h, r) = verify_active_context(&state.op_case, ctx, now)?;
        (h.clone(), r.clone())
    };

    store::validate_id(&input.grant_id)?;
    store::validate_id(&input.idempotency_key)?;
    if input.expected_version == 0 {
        return Err(MfaError::InvalidInput);
    }
    if let Some(pid) = &input.proof_id {
        store::validate_id(pid)?;
    }

    let intent_digest = revoke_jit_intent_digest(&input.grant_id, input.expected_version)?;

    if let Some(receipt) = store::lookup_idempotent(
        &state.op_case,
        OpCommand::OpJitRevoke,
        ctx.principal_id(),
        &input.idempotency_key,
        &intent_digest,
    )? {
        let grant = state
            .op_case
            .grants
            .get(&receipt.result_ref)
            .cloned()
            .ok_or(MfaError::NotFound)?;
        return Ok((grant, receipt));
    }

    let mut grant = state
        .op_case
        .grants
        .get(&input.grant_id)
        .cloned()
        .ok_or(MfaError::NotFound)?;
    if grant.version != input.expected_version
        || !matches!(grant.state, JitGrantState::Pending | JitGrantState::Active)
    {
        return Err(MfaError::Conflict);
    }

    let is_own_close = ctx.principal_id() == grant.operator_principal_id;
    let proof_to_consume = if is_own_close {
        None
    } else {
        if ctx.role() != OpRole::Authorizer || actor_roster.role != OpRole::Authorizer {
            return Err(MfaError::Denied);
        }
        identity::assert_distinct_independent_principals(
            &state.op_case,
            &grant.operator_principal_id,
            ctx.principal_id(),
        )?;
        let proof_id = input.proof_id.as_deref().ok_or(MfaError::Denied)?;
        verify_step_up_proof(
            &state.op_case,
            &head,
            &actor_roster,
            ctx,
            proof_id,
            OpProofAction::OpJitRevoke,
            OpProofPhase::JitRevoke,
            &grant.case_id,
            &grant.id,
            grant.version,
            &intent_digest,
            now,
        )?;
        Some(proof_id.to_owned())
    };

    let next_ver = store::next_version(grant.version)?;
    let revoke_receipt_id = store::fresh_id("rcpt")?;

    let receipt = OpMutationReceipt {
        id: revoke_receipt_id.clone(),
        command: OpCommand::OpJitRevoke,
        actor_principal_id: ctx.principal_id().to_owned(),
        session_id: ctx.session_id().to_owned(),
        target_id: grant.id.clone(),
        result_ref: grant.id.clone(),
        idempotency_key: input.idempotency_key,
        intent_digest,
        committed_at: now,
    };

    store::store_receipt(&mut state.op_case, receipt.clone())?;
    if let Some(proof_id) = proof_to_consume {
        let stored_proof = state
            .op_case
            .proofs
            .get_mut(&proof_id)
            .ok_or(MfaError::NotFound)?;
        stored_proof.consumed = true;
        stored_proof.mutation_receipt_id = Some(revoke_receipt_id.clone());
    }

    let (next_state, state_label, outcome) = if is_own_close {
        (JitGrantState::Closed, "CLOSED", "CLOSED")
    } else {
        (JitGrantState::Revoked, "REVOKED", "REVOKED")
    };

    grant.state = next_state;
    grant.version = next_ver;
    grant.terminated_at = Some(now);
    grant.revoke_receipt_id = Some(revoke_receipt_id);
    state.op_case.grants.insert(grant.id.clone(), grant.clone());

    if let Some(approval) = state.op_case.approvals.get_mut(&grant.approval_id) {
        if matches!(
            approval.state,
            ApprovalState::Pending | ApprovalState::Approved
        ) {
            approval.state = ApprovalState::Revoked;
        }
    }

    store::record_history(
        &mut state.op_case,
        &grant.case_id,
        Some(&grant.id),
        ctx.principal_id(),
        OpCommand::OpJitRevoke,
        state_label,
        grant.version,
        now,
    )?;
    let _ = store::record_audit(
        &mut state.op_case,
        OpCommand::OpJitRevoke,
        ctx.principal_id(),
        ctx.session_id(),
        Some(&grant.case_id),
        Some(&grant.id),
        outcome,
        now,
    )?;

    Ok((grant, receipt))
}
