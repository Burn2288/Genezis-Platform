//! Server-side OP_CASE ticket-link validation, non-mutating JIT status
//! projection, and fail-closed scoped diagnostics authorization.
//! Persisted records alone never grant authority; every read revalidates
//! the full trust, session, case, grant, approval, and proof chain.
#![allow(dead_code)]

use super::{
    identity,
    model::{
        ApprovalState, JitGrant, JitGrantState, OpCase, OpCaseScope, OpCaseState, OpCaseStateKind,
        OpCommand, OpJitAction, OpProofAction, OpProofPhase, OpRole, OpRosterEntry, OpSession,
        OpTrustHead,
    },
    session::OpServerContext,
    store,
};
use crate::mfa::{
    MfaState,
    shared::{MfaError, MfaResult},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum EffectiveGrantStatus {
    Absent,
    Pending,
    Active,
    Rejected,
    Revoked,
    Closed,
    Expired,
    CaseClosed,
    CaseExpired,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub(crate) struct JitStatusProjection {
    pub(crate) case_id: String,
    pub(crate) case_version: u64,
    pub(crate) case_state: OpCaseStateKind,
    pub(crate) case_expires_at: i64,
    pub(crate) grant_id: Option<String>,
    pub(crate) grant_version: Option<u64>,
    pub(crate) stored_grant_state: Option<JitGrantState>,
    pub(crate) grant_expires_at: Option<i64>,
    pub(crate) effective_state: EffectiveGrantStatus,
    pub(crate) allowed_actions: Vec<OpJitAction>,
    pub(crate) allowed_resource_ids: Vec<String>,
    pub(crate) diagnostics_ready: bool,
    pub(crate) history_count: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct AuthorizedDiagnosticScope {
    pub(crate) case_id: String,
    pub(crate) case_version: u64,
    pub(crate) grant_id: String,
    pub(crate) grant_version: u64,
    pub(crate) tenant_id: String,
    pub(crate) ticket_id: String,
    pub(crate) allowed_resource_ids: Vec<String>,
    pub(crate) authority_expires_at: i64,
}

fn verify_ctx_current<'a>(
    op: &'a OpCaseState,
    ctx: &OpServerContext,
    now: i64,
) -> MfaResult<(&'a OpTrustHead, &'a OpRosterEntry, &'a OpSession)> {
    store::validate_id(ctx.session_id())?;
    store::validate_id(ctx.principal_id())?;
    store::validate_id(ctx.factor_id())?;
    store::validate_id(ctx.roster_id())?;

    if now >= ctx.session_expires_at() {
        return Err(MfaError::Expired);
    }

    let session = op.sessions.get(ctx.session_id()).ok_or(MfaError::Denied)?;
    if session.revoked {
        return Err(MfaError::Denied);
    }
    if now >= session.expires_at || now >= session.idle_expires_at {
        return Err(MfaError::Expired);
    }
    if session.principal_id != ctx.principal_id()
        || session.factor_id != ctx.factor_id()
        || session.roster_id != ctx.roster_id()
    {
        return Err(MfaError::Denied);
    }

    let (head, roster) = identity::verify_current_roster_entry(op, &session.roster_id)?;
    let principal = op
        .principals
        .get(&session.principal_id)
        .ok_or(MfaError::Denied)?;
    let factor = op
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

    Ok((head, roster, session))
}

fn verify_stored_session_current<'a>(
    op: &'a OpCaseState,
    session_id: &str,
    expected_principal_id: &str,
    expected_role: OpRole,
    now: i64,
) -> MfaResult<(&'a OpTrustHead, &'a OpRosterEntry, &'a OpSession)> {
    store::validate_id(session_id)?;
    store::validate_id(expected_principal_id)?;

    let session = op.sessions.get(session_id).ok_or(MfaError::Denied)?;
    if session.revoked {
        return Err(MfaError::Denied);
    }
    if now >= session.expires_at {
        return Err(MfaError::Expired);
    }
    if session.principal_id != expected_principal_id {
        return Err(MfaError::Denied);
    }

    let (head, roster) = identity::verify_current_roster_entry(op, &session.roster_id)?;
    let principal = op
        .principals
        .get(&session.principal_id)
        .ok_or(MfaError::Denied)?;
    let factor = op
        .factors
        .get(&session.factor_id)
        .ok_or(MfaError::Denied)?;

    if !principal.active
        || principal.roster_id != session.roster_id
        || principal.issuer_id != head.issuer_id
        || principal.provider_subject != roster.provider_subject
        || principal.role != roster.role
        || principal.role != expected_role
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
    {
        return Err(MfaError::Denied);
    }

    Ok((head, roster, session))
}

fn intersect_actions(a: &[OpJitAction], b: &[OpJitAction]) -> Vec<OpJitAction> {
    let set_b: BTreeSet<OpJitAction> = b.iter().copied().collect();
    let out: BTreeSet<OpJitAction> = a
        .iter()
        .copied()
        .filter(|act| set_b.contains(act))
        .collect();
    out.into_iter().collect()
}

fn intersect_resources(a: &[String], b: &[String], roster_scopes: &[String]) -> Vec<String> {
    let set_b: BTreeSet<&str> = b.iter().map(String::as_str).collect();
    let set_r: BTreeSet<&str> = roster_scopes.iter().map(String::as_str).collect();
    let out: BTreeSet<String> = a
        .iter()
        .filter(|res| set_b.contains(res.as_str()) && set_r.contains(res.as_str()))
        .cloned()
        .collect();
    out.into_iter().collect()
}

fn compute_effective_grant_status(
    op: &OpCaseState,
    case: &OpCase,
    grant: Option<&JitGrant>,
    now: i64,
) -> EffectiveGrantStatus {
    let Some(grant) = grant else {
        return match case.state {
            OpCaseStateKind::Closed => EffectiveGrantStatus::CaseClosed,
            OpCaseStateKind::Expired => EffectiveGrantStatus::CaseExpired,
            OpCaseStateKind::Open if now >= case.expires_at => EffectiveGrantStatus::CaseExpired,
            OpCaseStateKind::Open => EffectiveGrantStatus::Absent,
        };
    };

    match grant.state {
        JitGrantState::Rejected => return EffectiveGrantStatus::Rejected,
        JitGrantState::Revoked => return EffectiveGrantStatus::Revoked,
        JitGrantState::Closed => return EffectiveGrantStatus::Closed,
        JitGrantState::Expired => return EffectiveGrantStatus::Expired,
        JitGrantState::Pending | JitGrantState::Active => {}
    }

    match case.state {
        OpCaseStateKind::Closed => return EffectiveGrantStatus::CaseClosed,
        OpCaseStateKind::Expired => return EffectiveGrantStatus::CaseExpired,
        OpCaseStateKind::Open if now >= case.expires_at => {
            return EffectiveGrantStatus::CaseExpired;
        }
        OpCaseStateKind::Open => {}
    }

    let Some(req_session) = op.sessions.get(&grant.requester_session_id) else {
        return EffectiveGrantStatus::Revoked;
    };
    if req_session.revoked || req_session.principal_id != grant.operator_principal_id {
        return EffectiveGrantStatus::Revoked;
    }
    if now >= req_session.expires_at {
        return EffectiveGrantStatus::Expired;
    }

    let Some(approval) = op.approvals.get(&grant.approval_id) else {
        return EffectiveGrantStatus::Revoked;
    };
    if approval.case_id != case.id || approval.grant_id != grant.id {
        return EffectiveGrantStatus::Revoked;
    }

    match grant.state {
        JitGrantState::Pending => {
            if now >= grant.request_expires_at {
                return EffectiveGrantStatus::Expired;
            }
            match approval.state {
                ApprovalState::Rejected => EffectiveGrantStatus::Rejected,
                ApprovalState::Revoked => EffectiveGrantStatus::Revoked,
                ApprovalState::Expired => EffectiveGrantStatus::Expired,
                ApprovalState::Pending | ApprovalState::Approved => {
                    if now >= approval.expires_at {
                        EffectiveGrantStatus::Expired
                    } else {
                        EffectiveGrantStatus::Pending
                    }
                }
            }
        }
        JitGrantState::Active => {
            let Some(grant_expires_at) = grant.expires_at else {
                return EffectiveGrantStatus::Expired;
            };
            if now >= grant_expires_at {
                return EffectiveGrantStatus::Expired;
            }
            match approval.state {
                ApprovalState::Rejected => EffectiveGrantStatus::Rejected,
                ApprovalState::Revoked => EffectiveGrantStatus::Revoked,
                ApprovalState::Expired => EffectiveGrantStatus::Expired,
                ApprovalState::Pending => {
                    if now >= approval.expires_at {
                        EffectiveGrantStatus::Expired
                    } else {
                        EffectiveGrantStatus::Pending
                    }
                }
                ApprovalState::Approved => {
                    if now >= approval.expires_at {
                        return EffectiveGrantStatus::Expired;
                    }
                    if identity::assert_distinct_independent_principals(
                        op,
                        &grant.operator_principal_id,
                        &approval.approver_principal_id,
                    )
                    .is_err()
                    {
                        return EffectiveGrantStatus::Revoked;
                    }
                    let Some(approver_session_id) = approval.approver_session_id.as_deref() else {
                        return EffectiveGrantStatus::Revoked;
                    };
                    match verify_stored_session_current(
                        op,
                        approver_session_id,
                        &approval.approver_principal_id,
                        OpRole::Authorizer,
                        now,
                    ) {
                        Ok(_) => EffectiveGrantStatus::Active,
                        Err(MfaError::Expired) => EffectiveGrantStatus::Expired,
                        Err(_) => EffectiveGrantStatus::Revoked,
                    }
                }
            }
        }
        JitGrantState::Rejected
        | JitGrantState::Revoked
        | JitGrantState::Closed
        | JitGrantState::Expired => unreachable!(),
    }
}

pub(crate) fn validate_ticket_link(
    state: &MfaState,
    tenant_id: &str,
    ticket_id: &str,
    requested_resources: &[String],
) -> MfaResult<()> {
    store::validate_id(tenant_id)?;
    store::validate_id(ticket_id)?;
    if requested_resources.is_empty() {
        return Err(MfaError::Denied);
    }
    for resource_id in requested_resources {
        store::validate_id(resource_id)?;
    }

    let ticket = state
        .support
        .tickets
        .get(ticket_id)
        .ok_or(MfaError::NotFound)?;
    if ticket.tenant_id != tenant_id {
        return Err(MfaError::Denied);
    }
    if let Some(topic_res) = &ticket.topic_resource_id {
        if !requested_resources.iter().any(|r| r == topic_res) {
            return Err(MfaError::Denied);
        }
    }

    Ok(())
}

pub(crate) fn read_own_jit_status(
    state: &MfaState,
    ctx: &OpServerContext,
    case_id: &str,
    grant_id: Option<&str>,
    now: i64,
) -> MfaResult<JitStatusProjection> {
    store::validate_id(case_id)?;
    if let Some(gid) = grant_id {
        store::validate_id(gid)?;
    }

    let (_head, requester_roster, _session) = verify_ctx_current(&state.op_case, ctx, now)?;

    let case = state
        .op_case
        .cases
        .get(case_id)
        .ok_or(MfaError::NotFound)?;
    if case.operator_principal_id != ctx.principal_id() {
        return Err(MfaError::NotFound);
    }

    let selected_grant = if let Some(gid) = grant_id {
        let grant = state.op_case.grants.get(gid).ok_or(MfaError::NotFound)?;
        if grant.case_id != case.id || grant.operator_principal_id != ctx.principal_id() {
            return Err(MfaError::NotFound);
        }
        Some(grant)
    } else {
        state
            .op_case
            .grants
            .values()
            .filter(|g| g.case_id == case.id && g.operator_principal_id == ctx.principal_id())
            .max_by(|a, b| a.created_at.cmp(&b.created_at).then_with(|| a.id.cmp(&b.id)))
    };

    let effective_state = compute_effective_grant_status(&state.op_case, case, selected_grant, now);

    let (allowed_actions, allowed_resource_ids, diagnostics_ready) =
        if effective_state == EffectiveGrantStatus::Active {
            if let Some(grant) = selected_grant {
                let case_and_grant = intersect_actions(&case.requested_actions, &grant.actions);
                let actions = intersect_actions(&case_and_grant, &requester_roster.allowed_actions);
                let (resources, tenant_link_ok) = match (&case.scope, &grant.scope) {
                    (
                        OpCaseScope::TenantCase {
                            tenant_id: case_tenant,
                            ticket_id: case_ticket,
                            resource_ids: case_resources,
                        },
                        OpCaseScope::TenantCase {
                            tenant_id: grant_tenant,
                            ticket_id: grant_ticket,
                            resource_ids: grant_resources,
                        },
                    ) if case_tenant == grant_tenant
                        && case_ticket == grant_ticket
                        && requester_roster.tenant_scopes.contains(case_tenant) =>
                    {
                        let intersected = intersect_resources(
                            case_resources,
                            grant_resources,
                            &requester_roster.resource_scopes,
                        );
                        let link_ok = !intersected.is_empty()
                            && validate_ticket_link(state, case_tenant, case_ticket, &intersected)
                                .is_ok();
                        (intersected, link_ok)
                    }
                    _ => (Vec::new(), false),
                };
                let diag_ready = tenant_link_ok
                    && actions.contains(&OpJitAction::DiagnosticsRead)
                    && grant.requester_session_id == ctx.session_id();
                (actions, resources, diag_ready)
            } else {
                (Vec::new(), Vec::new(), false)
            }
        } else {
            (Vec::new(), Vec::new(), false)
        };

    let history_count = state
        .op_case
        .history
        .iter()
        .filter(|entry| entry.case_id == case.id)
        .count();

    Ok(JitStatusProjection {
        case_id: case.id.clone(),
        case_version: case.version,
        case_state: case.state,
        case_expires_at: case.expires_at,
        grant_id: selected_grant.map(|g| g.id.clone()),
        grant_version: selected_grant.map(|g| g.version),
        stored_grant_state: selected_grant.map(|g| g.state),
        grant_expires_at: selected_grant.and_then(|g| g.expires_at),
        effective_state,
        allowed_actions,
        allowed_resource_ids,
        diagnostics_ready,
        history_count,
    })
}

pub(crate) fn authorize_scoped_diagnostics(
    state: &MfaState,
    ctx: &OpServerContext,
    case_id: &str,
    grant_id: &str,
    target_ticket_id: &str,
    requested_resource_id: Option<&str>,
    now: i64,
) -> MfaResult<AuthorizedDiagnosticScope> {
    store::validate_id(case_id)?;
    store::validate_id(grant_id)?;
    store::validate_id(target_ticket_id)?;
    if let Some(req_res) = requested_resource_id {
        store::validate_id(req_res)?;
    }

    let (head, requester_roster, requester_session) =
        verify_ctx_current(&state.op_case, ctx, now)?;
    if ctx.role() != OpRole::Requester
        || !requester_roster
            .allowed_actions
            .contains(&OpJitAction::DiagnosticsRead)
    {
        return Err(MfaError::Denied);
    }

    let case = state
        .op_case
        .cases
        .get(case_id)
        .ok_or(MfaError::NotFound)?;
    if case.operator_principal_id != ctx.principal_id() {
        return Err(MfaError::Denied);
    }
    match case.state {
        OpCaseStateKind::Open => {
            if now >= case.expires_at {
                return Err(MfaError::Expired);
            }
        }
        OpCaseStateKind::Expired => return Err(MfaError::Expired),
        OpCaseStateKind::Closed => return Err(MfaError::Denied),
    }

    let (tenant_id, ticket_id, case_resources) = match &case.scope {
        OpCaseScope::Deployment { .. } => return Err(MfaError::Denied),
        OpCaseScope::TenantCase {
            tenant_id,
            ticket_id,
            resource_ids,
        } => (tenant_id, ticket_id, resource_ids),
    };
    if ticket_id != target_ticket_id
        || case_resources.is_empty()
        || !requester_roster.tenant_scopes.contains(tenant_id)
    {
        return Err(MfaError::Denied);
    }

    validate_ticket_link(state, tenant_id, target_ticket_id, case_resources)?;

    let grant = state
        .op_case
        .grants
        .get(grant_id)
        .ok_or(MfaError::NotFound)?;
    if grant.case_id != case.id
        || grant.operator_principal_id != ctx.principal_id()
        || grant.requester_session_id != ctx.session_id()
    {
        return Err(MfaError::Denied);
    }
    match grant.state {
        JitGrantState::Active => {}
        JitGrantState::Expired => return Err(MfaError::Expired),
        JitGrantState::Pending
        | JitGrantState::Rejected
        | JitGrantState::Revoked
        | JitGrantState::Closed => return Err(MfaError::Denied),
    }
    let grant_expires_at = grant.expires_at.ok_or(MfaError::Denied)?;
    if now >= grant_expires_at {
        return Err(MfaError::Expired);
    }
    if !grant.actions.contains(&OpJitAction::DiagnosticsRead)
        || !case
            .requested_actions
            .contains(&OpJitAction::DiagnosticsRead)
    {
        return Err(MfaError::Denied);
    }

    let grant_resources = match &grant.scope {
        OpCaseScope::Deployment { .. } => return Err(MfaError::Denied),
        OpCaseScope::TenantCase {
            tenant_id: grant_tenant_id,
            ticket_id: grant_ticket_id,
            resource_ids,
        } => {
            if grant_tenant_id != tenant_id || grant_ticket_id != target_ticket_id {
                return Err(MfaError::Denied);
            }
            resource_ids
        }
    };

    let allowed_resource_ids = intersect_resources(
        case_resources,
        grant_resources,
        &requester_roster.resource_scopes,
    );
    if allowed_resource_ids.is_empty() {
        return Err(MfaError::Denied);
    }
    validate_ticket_link(state, tenant_id, target_ticket_id, &allowed_resource_ids)?;
    if let Some(req_res) = requested_resource_id {
        if !allowed_resource_ids.iter().any(|r| r == req_res) {
            return Err(MfaError::Denied);
        }
    }

    let approval = state
        .op_case
        .approvals
        .get(&grant.approval_id)
        .ok_or(MfaError::Denied)?;
    if approval.case_id != case.id || approval.grant_id != grant.id {
        return Err(MfaError::Denied);
    }
    if let Some(approval_tenant_id) = &approval.tenant_id {
        if approval_tenant_id != tenant_id {
            return Err(MfaError::Denied);
        }
    }
    match approval.state {
        ApprovalState::Approved => {
            if now >= approval.expires_at {
                return Err(MfaError::Expired);
            }
        }
        ApprovalState::Expired => return Err(MfaError::Expired),
        ApprovalState::Pending | ApprovalState::Rejected | ApprovalState::Revoked => {
            return Err(MfaError::Denied);
        }
    }

    identity::assert_distinct_independent_principals(
        &state.op_case,
        ctx.principal_id(),
        &approval.approver_principal_id,
    )?;

    let approver_session_id = approval
        .approver_session_id
        .as_deref()
        .ok_or(MfaError::Denied)?;
    let (approver_head, approver_roster, approver_session) = verify_stored_session_current(
        &state.op_case,
        approver_session_id,
        &approval.approver_principal_id,
        OpRole::Authorizer,
        now,
    )?;
    if approver_head.version != head.version
        || !approver_roster
            .allowed_actions
            .contains(&OpJitAction::DiagnosticsRead)
        || !approver_roster.tenant_scopes.contains(tenant_id)
        || !allowed_resource_ids
            .iter()
            .all(|res| approver_roster.resource_scopes.contains(res))
    {
        return Err(MfaError::Denied);
    }

    let request_receipt = state
        .op_case
        .receipts
        .get(&grant.request_receipt_id)
        .ok_or(MfaError::Denied)?;
    if request_receipt.command != OpCommand::OpJitRequest
        || request_receipt.actor_principal_id != ctx.principal_id()
        || request_receipt.session_id != ctx.session_id()
        || request_receipt.target_id != case.id
        || request_receipt.result_ref != grant.id
    {
        return Err(MfaError::Denied);
    }
    let has_valid_request_proof = state.op_case.proofs.values().any(|proof| {
        proof.consumed
            && proof.mutation_receipt_id.as_deref() == Some(request_receipt.id.as_str())
            && proof.principal_id == ctx.principal_id()
            && proof.session_id == ctx.session_id()
            && proof.action_binding.action == OpProofAction::OpJitRequest
            && proof.action_binding.phase == OpProofPhase::JitRequest
            && proof.action_binding.case_id == case.id
            && proof.action_binding.target_id == case.id
            && proof.provider_key_id == head.provider_key_id
            && proof.issuer_epoch == head.issuer_epoch
            && proof.auth_generation == head.auth_generation
            && proof.identity_epoch == requester_roster.identity_epoch
            && proof.role_epoch == requester_roster.role_epoch
            && proof.issued_at <= request_receipt.committed_at
            && request_receipt.committed_at < proof.expires_at
    });
    if !has_valid_request_proof {
        return Err(MfaError::Denied);
    }

    let decision_receipt_id = grant
        .decision_receipt_id
        .as_deref()
        .ok_or(MfaError::Denied)?;
    if let Some(approval_decision_receipt_id) = &approval.decision_receipt_id {
        if approval_decision_receipt_id != decision_receipt_id {
            return Err(MfaError::Denied);
        }
    }
    let decision_receipt = state
        .op_case
        .receipts
        .get(decision_receipt_id)
        .ok_or(MfaError::Denied)?;
    if decision_receipt.command != OpCommand::OpJitDecide
        || decision_receipt.actor_principal_id != approval.approver_principal_id
        || decision_receipt.session_id != approver_session_id
        || decision_receipt.target_id != grant.id
        || (decision_receipt.result_ref != grant.id && decision_receipt.result_ref != approval.id)
    {
        return Err(MfaError::Denied);
    }
    let has_valid_decision_proof = state.op_case.proofs.values().any(|proof| {
        proof.consumed
            && proof.mutation_receipt_id.as_deref() == Some(decision_receipt.id.as_str())
            && proof.principal_id == approval.approver_principal_id
            && proof.session_id == approver_session_id
            && proof.action_binding.action == OpProofAction::OpJitDecide
            && proof.action_binding.phase == OpProofPhase::JitDecide
            && proof.action_binding.case_id == case.id
            && proof.action_binding.target_id == grant.id
            && proof.provider_key_id == head.provider_key_id
            && proof.issuer_epoch == head.issuer_epoch
            && proof.auth_generation == head.auth_generation
            && proof.identity_epoch == approver_roster.identity_epoch
            && proof.role_epoch == approver_roster.role_epoch
            && proof.issued_at <= decision_receipt.committed_at
            && decision_receipt.committed_at < proof.expires_at
    });
    if !has_valid_decision_proof {
        return Err(MfaError::Denied);
    }

    let authority_expires_at = grant_expires_at
        .min(approval.expires_at)
        .min(case.expires_at)
        .min(ctx.session_expires_at())
        .min(requester_session.expires_at)
        .min(approver_session.expires_at);
    if now >= authority_expires_at {
        return Err(MfaError::Expired);
    }

    Ok(AuthorizedDiagnosticScope {
        case_id: case.id.clone(),
        case_version: case.version,
        grant_id: grant.id.clone(),
        grant_version: grant.version,
        tenant_id: tenant_id.clone(),
        ticket_id: ticket_id.clone(),
        allowed_resource_ids,
        authority_expires_at,
    })
}
