//! ST-067..069. Called only inside the authenticated, locked browser UOW.
//! execute owns the transaction. Only a successful commit can publish a mutation.
mod reviews;
pub(crate) use reviews::{pending_reviews, review_status, revocable_reviews};
mod workspace;
pub(crate) use workspace::{read_workspace, workspace_parents};

use super::*;
use crate::{
    identity::store::{DbUtc, IdentityUnitOfWork},
    mfa::{MfaState, shared::VerifiedActor, store::LockedMfa},
};

pub(crate) const STAGE: &str = "CR-12.owner.transfer.v1";
pub(crate) const ACCEPT: &str = "CR-12.owner.transfer.accept.v1";
type R<T> = Result<T, ManagementError>;
fn checked<T, E>(v: Result<T, E>) -> R<T> {
    v.map_err(|_| denied())
}
fn denied() -> ManagementError {
    ManagementError::forbidden("OWNER_TRANSFER_DENIED")
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum Phase {
    PendingAcceptance,
    Completed,
    Expired,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Transfer {
    id: String,
    tenant: String,
    source: String,
    target: String,
    source_ownership_epoch: u64,
    project_version: u64,
    target_member: String,
    target_epoch: u64,
    intent: StepUpIntentBinding,
    approval_id: String,
    source_proof: String,
    staged_at: i64,
    expires_at: i64,
    accepted_at: Option<i64>,
    state: Phase,
    version: u64,
    staged_operation: String,
    terminal_operation: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    request_id: String,
    idempotency_key: String,
    expected_version: u64,
    scope: WireScope,
    input: Input,
    #[serde(default)]
    security_references: Option<WireSecurityReferences>,
}
#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Input {
    Stage {
        recipient_selector: String,
        approval_id: String,
        proof_id: String,
    },
    Accept {
        transfer_id: String,
        proof_id: String,
    },
}
impl Request {
    fn parse(cmd: &str, raw: &Value) -> R<(Self, String)> {
        let req: Self = serde_json::from_value(raw.clone()).map_err(|_| denied())?;
        let (tenant, _, _) = req.scope.require_tenant_scope()?;
        let (proof, approval, target) = match (&req.input, cmd) {
            (
                Input::Stage {
                    recipient_selector,
                    approval_id,
                    proof_id,
                },
                STAGE,
            ) => (proof_id, Some(approval_id), recipient_selector),
            (
                Input::Accept {
                    transfer_id,
                    proof_id,
                },
                ACCEPT,
            ) => (proof_id, None, transfer_id),
            _ => return Err(denied()),
        };
        if raw["scope"] != json!({"kind":"TENANT","tenant_id":tenant})
            || req.expected_version == 0
            || [&req.request_id, &req.idempotency_key, proof, target]
                .iter()
                .any(|v| !is_valid_opaque_id(v))
            || approval.is_some_and(|v| !is_valid_opaque_id(v))
        {
            return Err(denied());
        }
        if let Some(refs) = &req.security_references {
            if refs.jit_id.is_some()
                || refs.proof_id.as_ref().is_some_and(|id| id != proof)
                || refs
                    .approval_ids
                    .as_ref()
                    .is_some_and(|ids| approval.is_some() && ids.iter().ne(approval.into_iter()))
            {
                return Err(denied());
            }
        }
        Ok((req, tenant))
    }
}

fn actor_binding(
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
    tenant: &str,
) -> R<StepUpActorBinding> {
    if !actor.matches_uow(uow)
        || !uow.matches_binding(clock.binding())
        || actor.tenant_id() != Some(tenant)
        || actor.bootstrap_nomination_id().is_some()
    {
        return Err(denied());
    }
    checked(actor.ensure_current(clock.value()))?;
    checked(StepUpActorBinding::from_actor(actor))
}

fn member<'a>(state: &'a MfaState, tenant: &str, subject: &str) -> R<&'a Membership> {
    let row = state
        .authority
        .membership(tenant, subject)
        .ok_or_else(denied)?;
    let local = state.project_team.members.get(&row.id).ok_or_else(denied)?;
    if row.status != Status::Active
        || local.id != row.id
        || local.status != PtMemberStatus::Active
        || local.project_id != tenant
        || local.subject_id != subject
        || local.epoch != row.epoch
        || local.role != row.role
        || row.epoch == 0
    {
        return Err(denied());
    }
    Ok(row)
}

fn eligible_target<'a>(state: &'a MfaState, p: &Project, recipient: &str) -> R<&'a Membership> {
    let uid = recipient
        .strip_prefix("subj-tg-")
        .and_then(|v| v.parse::<u64>().ok())
        .ok_or_else(denied)?;
    let recipient_member = member(state, &p.id, recipient)?;
    if uid == 0
        || uid > 4_503_599_627_370_495
        || recipient != format!("subj-tg-{uid}")
        || recipient == p.owner_subject_id
        || recipient_member.role == Role::Owner
        || member(state, &p.id, &p.owner_subject_id)?.role != Role::Owner
    {
        return Err(denied());
    }
    Ok(recipient_member)
}

// Proof and approval selectors are transport references, never semantic input.
// This builder is also used before requesting the independent review.
pub(crate) fn intent(
    state: &MfaState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
    cmd: &str,
    tenant: &str,
    selector: &str,
    expected_version: u64,
    idempotency_key: &str,
) -> R<StepUpIntentBinding> {
    if !is_valid_opaque_id(selector)
        || !is_valid_opaque_id(idempotency_key)
        || expected_version == 0
    {
        return Err(denied());
    }
    let binding = actor_binding(actor, uow, clock, tenant)?;
    let p = state.authority.projects.get(tenant).ok_or_else(denied)?;
    let now = clock.value().timestamp();
    if p.status != ProjectStatus::Active || p.ownership_epoch == 0 || p.id != tenant {
        return Err(denied());
    }
    let (target, recipient) = match cmd {
        STAGE => {
            ft_connection_actor(state, actor, tenant, now)?;
            if expected_version != p.version || actor.subject_id() != p.owner_subject_id {
                return Err(denied());
            }
            (selector, selector)
        }
        ACCEPT => {
            let t = state
                .management_ops
                .owner_transfers
                .get(selector)
                .ok_or_else(denied)?;
            if t.id != selector
                || t.tenant != tenant
                || t.target != actor.subject_id()
                || t.version != expected_version
                || t.project_version != p.version
                || t.source != p.owner_subject_id
                || t.source_ownership_epoch != p.ownership_epoch
                || t.state != Phase::PendingAcceptance
                || now < t.staged_at
                || now >= t.expires_at
                || t.accepted_at.is_some()
                || actor.audience() != t.intent.actor.audience
            {
                return Err(denied());
            }
            (selector, t.target.as_str())
        }
        _ => return Err(denied()),
    };
    let recipient_member = eligible_target(state, p, recipient)?;
    let payload = serde_json::to_vec(&json!([
        cmd,
        tenant,
        p.owner_subject_id,
        p.ownership_epoch,
        p.version,
        recipient,
        recipient_member.id,
        recipient_member.epoch,
        target,
        expected_version,
        idempotency_key
    ]))
    .map_err(|_| denied())?;
    checked(StepUpIntentBinding::new(
        binding,
        cmd,
        target,
        positive_u64(expected_version),
        &payload,
    ))
}

fn audit(
    state: &mut MfaState,
    tenant: &str,
    actor: &VerifiedActor,
    clock: &DbUtc,
    correlation: &str,
    command: &str,
    event: &str,
    phase: &str,
) -> String {
    let ctx = ActorContext {
        subject_id: actor.subject_id(),
        session_id: actor.session_id(),
        purpose: "STANDARD",
        now_secs: clock.value().timestamp(),
        session_expires_at_secs: actor.not_after().timestamp(),
        correlation_id: correlation,
    };
    record_operation(
        &mut state.management_ops,
        tenant,
        None,
        command,
        &ctx,
        "SUCCEEDED",
        phase,
        "NOT_REQUIRED",
        None,
        event,
        event,
    )
}
fn result(req: &Request, correlation: &str, body: Value) -> ManagementOutcome {
    ManagementOutcome {
        mutated: true,
        upgrade_bootstrap_session: false,
        envelope: json!({"request_id":req.request_id,"correlation_id":correlation,"result":body}),
    }
}
fn deadline(now: i64, approval: i64) -> R<i64> {
    let until = now.checked_add(900).ok_or_else(denied)?.min(approval);
    if until <= now {
        return Err(denied());
    }
    Ok(until)
}

fn stage(
    locked: &mut LockedMfa,
    uow: &mut IdentityUnitOfWork,
    clock: &DbUtc,
    actor: &VerifiedActor,
    reviewer: &VerifiedActor,
    raw: &Value,
    correlation: &str,
) -> R<ManagementOutcome> {
    if !locked.matches_uow(uow) || !is_valid_opaque_id(correlation) {
        return Err(denied());
    }
    let (req, tenant) = Request::parse(STAGE, raw)?;
    let Input::Stage {
        recipient_selector,
        approval_id,
        proof_id,
    } = &req.input
    else {
        return Err(denied());
    };
    let state = &mut locked.state;
    let intent = intent(
        state,
        actor,
        uow,
        clock,
        STAGE,
        &tenant,
        recipient_selector,
        req.expected_version,
        &req.idempotency_key,
    )?;
    let review = actor_binding(reviewer, uow, clock, &tenant)?;
    let approval = state
        .step_up
        .approvals
        .get(approval_id)
        .ok_or_else(denied)?;
    let now = clock.value().timestamp();
    let expires_at = deadline(now, approval.expires_at.timestamp())?;
    if approval
        .decided_at
        .is_none_or(|at| at < approval.issued_at || at > clock.value())
        || approval.id != *approval_id
        || approval.approved_by.as_ref() != Some(&review)
        || review.subject_id == *recipient_selector
        || review.subject_id == actor.subject_id()
        || review.audience != actor.audience()
        || state.management_ops.owner_transfers.values().any(|t| {
            t.approval_id == *approval_id
                || (t.tenant == tenant && t.state == Phase::PendingAcceptance)
        })
    {
        return Err(denied());
    }
    member(state, &tenant, &review.subject_id)?;
    let target = member(state, &tenant, recipient_selector)?.clone();
    let p = state.authority.projects.get(&tenant).ok_or_else(denied)?;
    let epoch = p.ownership_epoch;
    let id = fresh_id("owner-transfer", state.management_ops.next_seq());
    if state.management_ops.owner_transfers.contains_key(&id) {
        return Err(denied());
    }
    let op = audit(
        state,
        &tenant,
        actor,
        clock,
        correlation,
        STAGE,
        "OwnerTransferStaged.v1",
        "PENDING_ACCEPTANCE",
    );
    checked(state.step_up.consume_for_mutation(
        actor,
        &intent,
        &state.factors,
        Some(proof_id),
        Some(approval_id),
        &op,
        clock.value(),
    ))?;
    let row = Transfer {
        id: id.clone(),
        tenant,
        source: actor.subject_id().into(),
        target: recipient_selector.clone(),
        source_ownership_epoch: epoch,
        project_version: req.expected_version,
        target_member: target.id,
        target_epoch: target.epoch,
        intent,
        approval_id: approval_id.clone(),
        source_proof: proof_id.clone(),
        staged_at: now,
        expires_at,
        accepted_at: None,
        state: Phase::PendingAcceptance,
        version: 1,
        staged_operation: op,
        terminal_operation: None,
    };
    state.management_ops.owner_transfers.insert(id.clone(), row);
    Ok(result(
        &req,
        correlation,
        json!({"transfer_id":id,"state":"PENDING_ACCEPTANCE","version":1}),
    ))
}

impl Transfer {
    pub(crate) fn completed_for(
        &self,
        tenant: &str,
        owner: &str,
        epoch: u64,
        operation: &str,
    ) -> bool {
        self.state == Phase::Completed
            && self.version == 2
            && self.tenant == tenant
            && self.target == owner
            && self.terminal_operation.as_deref() == Some(operation)
            && self.source_ownership_epoch.checked_add(1) == Some(epoch)
            && self
                .accepted_at
                .is_some_and(|at| at >= self.staged_at && at < self.expires_at)
    }
}

use crate::project_team::ownership::{self, TransferBinding, VerifiedAcceptance};

// Constructed only after S1 has bound the fresh acceptance proof. S5 samples
// its own DB clock before it calls verify, still under the same aggregate lock.
struct Consumed<'a> {
    transfer: &'a Transfer,
    owner: &'a VerifiedActor,
    reviewer: &'a VerifiedActor,
    consumption: crate::mfa::step_up::ProofConsumption,
}

impl VerifiedAcceptance for Consumed<'_> {
    fn verify(
        self,
        locked: &LockedMfa,
        uow: &IdentityUnitOfWork,
        actor: &VerifiedActor,
        now: i64,
    ) -> Result<TransferBinding, &'static str> {
        const INVALID: &str = "INVALID_STATE";
        let t = self.transfer;
        let state = &locked.state;
        let used = self.consumption;
        let proof = state.step_up.proofs.get(&used.proof_id).ok_or(INVALID)?;
        let approval = state.step_up.approvals.get(&t.approval_id).ok_or(INVALID)?;
        let p = state.authority.projects.get(&t.tenant).ok_or(INVALID)?;
        let target = member(state, &t.tenant, &t.target).map_err(|_| INVALID)?;
        if state.management_ops.owner_transfers.get(&t.id) != Some(t)
            || t.state != Phase::PendingAcceptance
            || t.version != 1
            || t.accepted_at.is_some()
            || now < t.staged_at
            || now >= t.expires_at
            || now >= proof.expires_at.timestamp()
            || [self.owner, self.reviewer, actor]
                .iter()
                .any(|a| !a.matches_uow(uow) || now >= a.not_after().timestamp())
            || p.owner_subject_id != t.source
            || p.version != t.project_version
            || p.ownership_epoch != t.source_ownership_epoch
            || target.id != t.target_member
            || target.epoch != t.target_epoch
            || approval.state != StepUpApprovalStatus::Approved
            || approval.intent != t.intent
            || now >= approval.expires_at.timestamp()
            || used.approval_id.as_deref() != Some(&t.approval_id)
            || used.intent.actor.subject_id != actor.subject_id()
            || used.intent.target_id != t.id
            || used.intent.action != ACCEPT
            || bound(
                state,
                &used.proof_id,
                &used.mutation_receipt_id,
                &used.intent,
            )
            .is_err()
            || ft_connection_actor(state, self.owner, &t.tenant, now).is_err()
        {
            return Err(INVALID);
        }
        Ok(TransferBinding {
            project: t.tenant.clone(),
            source: t.source.clone(),
            recipient: t.target.clone(),
            ownership_epoch: t.source_ownership_epoch,
            expires_at: t.expires_at,
        })
    }
}

fn bound(state: &MfaState, proof: &str, op: &str, intent: &StepUpIntentBinding) -> R<()> {
    let row = state.step_up.proofs.get(proof).ok_or_else(denied)?;
    if row.id != proof
        || row.state != StepUpProofStatus::Bound
        || row.mutation_receipt_id.as_deref() != Some(op)
        || row.intent != *intent
        || row.bound_at.is_none()
    {
        return Err(denied());
    }
    Ok(())
}

async fn accept(
    locked: &mut LockedMfa,
    uow: &mut IdentityUnitOfWork,
    clock: &DbUtc,
    recipient: &VerifiedActor,
    owner: &VerifiedActor,
    reviewer: &VerifiedActor,
    raw: &Value,
    correlation: &str,
) -> R<ManagementOutcome> {
    if !locked.matches_uow(uow) || !is_valid_opaque_id(correlation) {
        return Err(denied());
    }
    let (req, tenant) = Request::parse(ACCEPT, raw)?;
    let Input::Accept {
        transfer_id,
        proof_id,
    } = &req.input
    else {
        return Err(denied());
    };
    let state = &mut locked.state;
    let acceptance = intent(
        state,
        recipient,
        uow,
        clock,
        ACCEPT,
        &tenant,
        transfer_id,
        req.expected_version,
        &req.idempotency_key,
    )?;
    let t = state
        .management_ops
        .owner_transfers
        .get(transfer_id)
        .ok_or_else(denied)?
        .clone();
    let now = clock.value().timestamp();
    ft_connection_actor(state, owner, &tenant, now)?;
    member(state, &tenant, reviewer.subject_id())?;
    let target = member(state, &tenant, recipient.subject_id())?;
    let staged = state
        .step_up
        .proofs
        .get(&t.source_proof)
        .ok_or_else(denied)?;
    let staged_at = staged.bound_at.ok_or_else(denied)?;
    let factor = state.factors.factor(&staged.factor_id).ok_or_else(denied)?;
    // S1 verifies both exact intents, the reviewer and recipient factors, and
    // all three authenticated actors. Also reject a revoked source factor.
    if staged_at.timestamp() != t.staged_at
        || t.target_member != target.id
        || t.target_epoch != target.epoch
        || t.intent.target_version != positive_u64(t.project_version)
        || factor.id != staged.factor_id
        || factor.status != crate::mfa::factors::FactorStatus::Active
        || factor.subject != owner.subject_id()
        || factor.audience != owner.audience()
        || req
            .security_references
            .as_ref()
            .and_then(|r| r.approval_ids.as_ref())
            .is_some_and(|ids| ids.as_slice() != std::slice::from_ref(&t.approval_id))
    {
        return Err(denied());
    }
    bound(state, &t.source_proof, &t.staged_operation, &t.intent)?;
    let op = audit(
        state,
        &tenant,
        recipient,
        clock,
        correlation,
        ACCEPT,
        "OwnerTransferCompleted.v1",
        "COMPLETED",
    );
    let pending = crate::mfa::step_up::PendingOwnerTransfer {
        id: &t.id,
        version: &positive_u64(t.version),
        tenant_id: &tenant,
        source_owner_id: &t.source,
        recipient_id: &t.target,
        source_ownership_epoch: &positive_u64(t.source_ownership_epoch),
        stage_intent: &t.intent,
        approval_id: &t.approval_id,
        staged_at,
        expires_at: chrono::DateTime::from_timestamp(t.expires_at, 0).ok_or_else(denied)?,
    };
    let consumption = checked(state.step_up.consume_owner_transfer_acceptance(
        recipient,
        owner,
        reviewer,
        &positive_u64(state.authority.projects[&tenant].ownership_epoch),
        &pending,
        &acceptance,
        &state.factors,
        proof_id,
        &op,
        uow,
        clock,
    ))?;
    bound(state, proof_id, &op, &acceptance)?;
    let epoch = t.source_ownership_epoch.checked_add(1).ok_or_else(denied)?;
    let change = checked(
        ownership::rotate_owner(
            locked,
            uow,
            recipient,
            Consumed {
                transfer: &t,
                owner,
                reviewer,
                consumption,
            },
        )
        .await,
    )?;
    let state = &mut locked.state;
    if change.ownership_epoch != epoch || !state.authority.grants.contains_key(&change.root_id) {
        return Err(denied());
    }
    let p = state.authority.projects.get(&tenant).ok_or_else(denied)?;
    if p.ownership_epoch != epoch
        || p.owner_subject_id != t.target
        || p.version != t.project_version.checked_add(1).ok_or_else(denied)?
        || state.authority.grants.values().any(|g| {
            g.scope.project_id() == tenant
                && g.status == Status::Active
                && g.ownership_epoch != epoch
        })
        || state
            .authority
            .membership(&tenant, &t.source)
            .is_some_and(|m| m.status == Status::Active && m.role == Role::Owner)
    {
        return Err(denied());
    }

    let row = state
        .management_ops
        .owner_transfers
        .get_mut(transfer_id)
        .ok_or_else(denied)?;
    if *row != t || t.version != 1 {
        return Err(denied());
    }
    row.version = 2;
    row.state = Phase::Completed;
    row.accepted_at = Some(now);
    row.terminal_operation = Some(op.clone());
    super::super::ft_projects::finish_transfer(state, &tenant, &t.source, &t.target, &op, now)
        .map_err(|_| denied())?;
    Ok(result(
        &req,
        correlation,
        json!({"transfer_id":transfer_id,"version":2,"state":"COMPLETED","ownership_epoch":epoch}),
    ))
}

fn expiry_due(state: &MfaState, t: &Transfer, clock: &DbUtc) -> bool {
    let source_current = state.authority.projects.get(&t.tenant).is_some_and(|p| {
        p.owner_subject_id == t.source
            && p.ownership_epoch == t.source_ownership_epoch
            && p.status == ProjectStatus::Active
    }) && member(state, &t.tenant, &t.source)
        .is_ok_and(|m| m.role == Role::Owner);
    let approved = state
        .step_up
        .approvals
        .get(&t.approval_id)
        .is_some_and(|a| {
            a.state == StepUpApprovalStatus::Approved
                && a.intent == t.intent
                && a.expires_at > clock.value()
        });
    should_expire(
        clock.value().timestamp(),
        t.expires_at,
        source_current,
        approved,
    )
}

fn should_expire(now: i64, until: i64, source_current: bool, approved: bool) -> bool {
    now >= until || !source_current || !approved
}

// Internal maintenance only. A denied acceptance must never commit an expiry.
pub(crate) fn expire(
    locked: &mut LockedMfa,
    uow: &mut IdentityUnitOfWork,
    clock: &DbUtc,
    actor: &VerifiedActor,
    id: &str,
    correlation: &str,
) -> R<()> {
    if !locked.matches_uow(uow) || !is_valid_opaque_id(correlation) {
        return Err(denied());
    }
    let state = &mut locked.state;
    let t = state
        .management_ops
        .owner_transfers
        .get(id)
        .ok_or_else(denied)?
        .clone();
    actor_binding(actor, uow, clock, &t.tenant)?;
    let now = clock.value().timestamp();
    if t.id != id
        || t.version != 1
        || t.state != Phase::PendingAcceptance
        || t.accepted_at.is_some()
        || !expiry_due(state, &t, clock)
    {
        return Err(denied());
    }
    let op = audit(
        state,
        &t.tenant,
        actor,
        clock,
        correlation,
        "internal.owner_transfer.expire.v1",
        "OwnerTransferExpired.v1",
        "EXPIRED",
    );
    if let Some(a) = state
        .step_up
        .approvals
        .get_mut(&t.approval_id)
        .filter(|a| a.intent == t.intent)
    {
        a.state = StepUpApprovalStatus::Revoked;
    }
    let row = state
        .management_ops
        .owner_transfers
        .get_mut(id)
        .ok_or_else(denied)?;
    row.state = Phase::Expired;
    row.version = 2;
    row.terminal_operation = Some(op);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn owner_transfer_contract_deadline_and_selector_substitution() {
        let mut raw = json!({"request_id":"req-1","idempotency_key":"key-1","scope":{"kind":"TENANT","tenant_id":"ft-project-a"},"expected_version":1,
            "input":{"recipient_selector":"subj-tg-42","approval_id":"approval-1","proof_id":"proof-1"}});
        assert!(Request::parse(STAGE, &raw).is_ok());
        assert!(Request::parse(ACCEPT, &raw).is_err());
        raw["security_references"] = json!({"proof_id":"other-proof"});
        assert!(Request::parse(STAGE, &raw).is_err());
        raw.as_object_mut().unwrap().remove("security_references");
        raw["input"] = json!({"transfer_id":"transfer-1","proof_id":"proof-2"});
        assert!(Request::parse(ACCEPT, &raw).is_ok());
        raw["input"]["recipient_selector"] = json!("subj-tg-43");
        assert!(Request::parse(ACCEPT, &raw).is_err());
        assert_eq!(deadline(100, 1500).unwrap(), 1000);
        assert_eq!(deadline(100, 110).unwrap(), 110);
        assert!(deadline(100, 100).is_err());
        assert!(deadline(i64::MAX, i64::MAX).is_err());
    }
}

/// Trusted selectors for ROOT to re-load current source and reviewer sessions
/// in this UOW. Never return these bindings to the client or treat them as actors.
pub(crate) fn parent_bindings<'a>(
    locked: &'a LockedMfa,
    uow: &mut IdentityUnitOfWork,
    clock: &DbUtc,
    actor: &VerifiedActor,
    cmd: &str,
    raw: &Value,
) -> R<(&'a StepUpActorBinding, &'a StepUpActorBinding)> {
    if !locked.matches_uow(uow) {
        return Err(denied());
    }
    let (req, tenant) = Request::parse(cmd, raw)?;
    let current = actor_binding(actor, uow, clock, &tenant)?;
    let state = &locked.state;
    let approval_id = match req.input {
        Input::Stage { approval_id, .. } => approval_id,
        Input::Accept { transfer_id, .. } => {
            let t = state
                .management_ops
                .owner_transfers
                .get(&transfer_id)
                .ok_or_else(denied)?;
            if t.tenant != tenant
                || t.target != current.subject_id
                || t.state != Phase::PendingAcceptance
                || t.id != transfer_id
                || t.version != req.expected_version
                || clock.value().timestamp() >= t.expires_at
            {
                return Err(denied());
            }
            t.approval_id.clone()
        }
    };
    let approval = state
        .step_up
        .approvals
        .get(&approval_id)
        .ok_or_else(denied)?;
    if approval.intent.action != STAGE
        || approval.intent.actor.scope != current.scope
        || approval.state != StepUpApprovalStatus::Approved
        || approval.expires_at <= clock.value()
        || (cmd == STAGE && approval.intent.actor != current)
        || (cmd == ACCEPT && approval.intent.target_id != current.subject_id)
    {
        return Err(denied());
    }
    Ok((
        &approval.intent.actor,
        approval.approved_by.as_ref().ok_or_else(denied)?,
    ))
}

fn receipt_digest(
    cmd: &str,
    tenant: &str,
    subject: &str,
    selector: &str,
    version: u64,
) -> R<String> {
    let semantic = serde_json::to_vec(&json!([cmd, tenant, subject, selector, version]))
        .map_err(|_| denied())?;
    Ok(encode_hex(&sha256_bytes(IDEM_PAYLOAD_DOMAIN, &semantic)))
}

// Exact semantic replay precedes reloading the original reviewer and owner.
// Their sessions can already have been revoked by a successful acceptance.
fn lookup(
    locked: &LockedMfa,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
    actor: &VerifiedActor,
    cmd: &str,
    raw: &Value,
) -> R<(Request, String, Option<Value>)> {
    let (req, tenant) = Request::parse(cmd, raw)?;
    actor_binding(actor, uow, clock, &tenant)?;
    let selector = match &req.input {
        Input::Stage {
            recipient_selector, ..
        } => recipient_selector,
        Input::Accept { transfer_id, .. } => transfer_id,
    };
    let hash = receipt_digest(
        cmd,
        &tenant,
        actor.subject_id(),
        selector,
        req.expected_version,
    )?;
    let key = &req.idempotency_key;
    if let Some(body) = check_idempotency(
        &locked.state.management_ops,
        cmd,
        actor.subject_id(),
        key,
        &hash,
    )? {
        let id = body["transfer_id"].as_str().ok_or_else(denied)?;
        let t = locked
            .state
            .management_ops
            .owner_transfers
            .get(id)
            .ok_or_else(denied)?;
        let now = clock.value().timestamp();
        ft_connection_actor(&locked.state, actor, &tenant, now)?;
        if t.tenant != tenant
            || t.id != id
            || (cmd == STAGE
                && (t.source != actor.subject_id()
                    || t.state != Phase::PendingAcceptance
                    || expiry_due(&locked.state, t, clock)
                    || t.target != *selector))
            || (cmd == ACCEPT
                && (t.target != actor.subject_id()
                    || t.state != Phase::Completed
                    || id != selector
                    || body["ownership_epoch"].as_u64()
                        != locked
                            .state
                            .authority
                            .projects
                            .get(&tenant)
                            .map(|p| p.ownership_epoch)))
        {
            return Err(denied());
        }
        return Ok((req, hash, Some(body)));
    }
    Ok((req, hash, None))
}

/// Call before parent_bindings. On true pass None for both parents to execute.
/// execute repeats the scoped lookup in this UOW before returning the receipt.
pub(crate) fn has_receipt(
    locked: &LockedMfa,
    uow: &mut IdentityUnitOfWork,
    clock: &DbUtc,
    actor: &VerifiedActor,
    cmd: &str,
    raw: &Value,
) -> R<bool> {
    if !locked.matches_uow(uow) {
        return Err(denied());
    }
    Ok(lookup(locked, uow, clock, actor, cmd, raw)?.2.is_some())
}

/// Browser boundary supplies only authenticated actors. An error drops the entire
/// UOW including any SQL session updates. Never emit a receipt before commit.
pub(crate) async fn execute(
    mut locked: LockedMfa,
    mut uow: IdentityUnitOfWork,
    actor: &VerifiedActor,
    source: Option<&VerifiedActor>,
    reviewer: Option<&VerifiedActor>,
    cmd: &str,
    raw: &Value,
    correlation: &str,
) -> R<Value> {
    if !locked.matches_uow(&mut uow) || !is_valid_opaque_id(correlation) {
        return Err(denied());
    }
    let clock = checked(uow.db_utc().await)?;
    let (req, hash, saved) = lookup(&locked, &uow, &clock, actor, cmd, raw)?;
    if let Some(body) = saved {
        checked(uow.rollback().await)?;
        return Ok(result(&req, correlation, body).envelope);
    }
    let key = &req.idempotency_key;
    let reviewer = reviewer.ok_or_else(denied)?;
    let (outcome, event) = match cmd {
        STAGE => (
            stage(
                &mut locked,
                &mut uow,
                &clock,
                actor,
                reviewer,
                raw,
                correlation,
            )?,
            "OwnerTransferStaged.v1",
        ),
        ACCEPT => (
            accept(
                &mut locked,
                &mut uow,
                &clock,
                actor,
                source.ok_or_else(denied)?,
                reviewer,
                raw,
                correlation,
            )
            .await?,
            "OwnerTransferCompleted.v1",
        ),
        _ => return Err(denied()),
    };
    let body = &outcome.envelope["result"];
    let transfer = locked
        .state
        .management_ops
        .owner_transfers
        .get(body["transfer_id"].as_str().ok_or_else(denied)?)
        .ok_or_else(denied)?;
    let receipt = if cmd == STAGE {
        transfer.staged_operation.clone()
    } else {
        transfer.terminal_operation.clone().ok_or_else(denied)?
    };
    store_idempotency(
        &mut locked.state.management_ops,
        cmd,
        actor.subject_id(),
        key,
        hash,
        body.clone(),
    );
    let (completion, _) = checked(
        crate::mfa::store::write_op(&mut uow, locked, event, receipt, actor.session_id()).await,
    )?;
    uow.commit_mfa(completion)
        .await
        .map_err(|_| ManagementError::unavailable("OWNER_TRANSFER_COMMIT_UNKNOWN"))?;
    Ok(outcome.envelope)
}
