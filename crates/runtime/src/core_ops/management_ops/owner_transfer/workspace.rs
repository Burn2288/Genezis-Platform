//! Private operator-v1 workspace. Never serialize an authority, MFA or transfer row.
use super::*;
use crate::mfa::factors::{ActorBinding, EnrollmentPurpose, FactorStatus};

fn pending<'a>(
    locked: &'a LockedMfa,
    uow: &mut IdentityUnitOfWork,
    actor: &VerifiedActor,
    clock: &DbUtc,
) -> R<Option<&'a Transfer>> {
    let tenant = actor.tenant_id().ok_or_else(denied)?;
    let state = &locked.state;
    if !locked.matches_uow(uow)
        || std::env::var("GENEZIS_FT_PROFILE").as_deref() != Ok("operator-v1")
        || !super::super::super::ft_projects::is_personal_project(state, tenant)
    {
        return Err(denied());
    }
    actor_binding(actor, uow, clock, tenant)?;
    member(state, tenant, actor.subject_id())?;
    let team = state.project_team.projects.get(tenant).ok_or_else(denied)?;
    if team.audience != actor.audience() || team.id != tenant {
        return Err(denied());
    }
    let mut rows = state
        .management_ops
        .owner_transfers
        .iter()
        .filter(|(_, t)| t.tenant == tenant && t.state == Phase::PendingAcceptance);
    let Some((id, t)) = rows.next() else {
        return Ok(None);
    };
    if rows.next().is_some()
        || t.id != *id
        || t.version != 1
        || t.accepted_at.is_some()
        || t.terminal_operation.is_some()
        || t.intent.actor.audience != actor.audience()
    {
        return Err(denied());
    }
    // An unrelated member sees the same empty workspace with or without an offer.
    if t.source != actor.subject_id()
        && t.target != actor.subject_id()
        && !state
            .authority
            .projects
            .get(tenant)
            .is_some_and(|p| p.owner_subject_id == actor.subject_id())
    {
        return Ok(None);
    }
    Ok(Some(t))
}

/// Server selectors only. Reauthenticate both sessions inside this UOW before
/// passing the resulting actors to read_workspace. Never send selectors to UI.
pub(crate) fn workspace_parents<'a>(
    locked: &'a LockedMfa,
    uow: &mut IdentityUnitOfWork,
    clock: &DbUtc,
    actor: &VerifiedActor,
) -> R<Option<(&'a StepUpActorBinding, &'a StepUpActorBinding)>> {
    let Some(t) = pending(locked, uow, actor, clock)? else {
        return Ok(None);
    };
    if t.target != actor.subject_id() || expiry_due(&locked.state, t, clock) {
        return Ok(None);
    }
    let a = locked
        .state
        .step_up
        .approvals
        .get(&t.approval_id)
        .ok_or_else(denied)?;
    Ok(Some((
        &t.intent.actor,
        a.approved_by.as_ref().ok_or_else(denied)?,
    )))
}

fn grant(
    tenant: &str,
    owner: &str,
    recipient: &str,
    version: u64,
    until: i64,
    transfer: Option<&str>,
) -> R<Value> {
    let expires = until.checked_mul(1000).ok_or_else(denied)?;
    if !(1..=8_640_000_000_000_000).contains(&expires)
        || !(1..=9_007_199_254_740_991).contains(&version)
        || owner == recipient
        || [tenant, owner, recipient]
            .into_iter()
            .chain(transfer)
            .any(|s| !is_valid_opaque_id(s) || s.trim().is_empty())
    {
        return Err(denied());
    }
    let mut row = json!({"tenant":tenant,"owner":owner,"recipient":recipient,"permitted":true,
        "version":version,"expiresAtMs":expires});
    if let Some(id) = transfer {
        row["actor"] = json!(recipient);
        row["command"] = json!(ACCEPT);
        row["transferId"] = json!(id);
    } else {
        row["actor"] = json!(owner);
        row["command"] = json!(STAGE);
        row["selector"] = json!(recipient);
    }
    Ok(row)
}

fn factor_current(state: &MfaState, id: &str, actor: &VerifiedActor) -> bool {
    state.factors.factor(id).is_some_and(|f| {
        f.id == id
            && f.status == FactorStatus::Active
            && f.subject == actor.subject_id()
            && f.audience == actor.audience()
    })
}

fn options(
    state: &MfaState,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
    actor: &VerifiedActor,
    parents: Option<(&VerifiedActor, &VerifiedActor)>,
    row: Option<&Transfer>,
) -> R<Vec<Value>> {
    let tenant = actor.tenant_id().ok_or_else(denied)?;
    let project = state.authority.projects.get(tenant).ok_or_else(denied)?;
    let now = clock.value().timestamp();
    let subject = actor.subject_id();
    let mut until = actor
        .not_after()
        .timestamp()
        .min(now.checked_add(900).ok_or_else(denied)?);
    let factor_actor = checked(ActorBinding::new(
        subject,
        actor.session_id(),
        actor.audience(),
        checked(crate::identity::principal::positive_to_pg_i64(
            &actor.epochs().identity,
        ))? as u64,
        EnrollmentPurpose::Standard,
    ))?;
    if state.factors.active_count(&factor_actor) == 0 || until <= now {
        return Ok(vec![]);
    }
    if let Some(t) = row {
        if t.target != subject {
            return Ok(vec![]);
        }
        let Some((source, reviewer)) = parents else {
            return Ok(vec![]);
        };
        let by = actor_binding(reviewer, uow, clock, tenant)?;
        let a = state
            .step_up
            .approvals
            .get(&t.approval_id)
            .ok_or_else(denied)?;
        let proof = state
            .step_up
            .proofs
            .get(&t.source_proof)
            .ok_or_else(denied)?;
        let recipient = eligible_target(state, project, subject)?;
        member(state, tenant, reviewer.subject_id())?;
        ft_connection_actor(state, source, tenant, now)?;
        bound(state, &t.source_proof, &t.staged_operation, &t.intent)?;
        if actor_binding(source, uow, clock, tenant)? != t.intent.actor
            || t.intent.action != STAGE
            || t.intent.target_id != subject
            || t.intent.target_version != positive_u64(t.project_version)
            || t.source != source.subject_id()
            || t.project_version != project.version
            || t.target_member != recipient.id
            || t.target_epoch != recipient.epoch
            || t.staged_at > now
            || expiry_due(state, t, clock)
            || a.id != t.approval_id
            || a.approved_by.as_ref() != Some(&by)
            || a.approver_subject_id.as_deref() != Some(reviewer.subject_id())
            || by.subject_id == t.source
            || by.subject_id == t.target
            || by.audience != actor.audience()
            || !factor_current(state, &proof.factor_id, source)
            || !factor_current(
                state,
                a.approver_factor_id.as_deref().ok_or_else(denied)?,
                reviewer,
            )
        {
            return Err(denied());
        }
        until = until
            .min(t.expires_at)
            .min(a.expires_at.timestamp())
            .min(source.not_after().timestamp())
            .min(reviewer.not_after().timestamp());
        if until <= now {
            return Ok(vec![]);
        }
        return Ok(vec![grant(
            tenant,
            &t.source,
            subject,
            t.version,
            until,
            Some(&t.id),
        )?]);
    }
    if project.owner_subject_id != subject {
        return Ok(vec![]);
    }
    ft_connection_actor(state, actor, tenant, now)?;
    for action in [Action::TeamRead, Action::CapabilityDelegate] {
        checked(crate::authority::policy::authorize(
            &state.authority,
            actor,
            uow,
            action,
            &Scope::Project {
                project_id: tenant.into(),
            },
            clock.value(),
        ))?;
    }
    let mut result = vec![];
    for m in state
        .authority
        .memberships
        .values()
        .filter(|m| m.project_id == tenant && m.subject_id != subject)
    {
        if eligible_target(state, project, &m.subject_id).is_ok() {
            result.push(grant(
                tenant,
                subject,
                &m.subject_id,
                project.version,
                until,
                None,
            )?);
        }
    }
    Ok(result)
}

/// Consumes the authenticated transaction. A read with no ST-069 writes nothing.
/// An expired offer is never returned, even when its source session is gone.
pub(crate) async fn read_workspace(
    mut locked: LockedMfa,
    mut uow: IdentityUnitOfWork,
    actor: &VerifiedActor,
    parents: Option<(&VerifiedActor, &VerifiedActor)>,
    correlation: &str,
) -> R<Value> {
    if !is_valid_opaque_id(correlation) {
        return Err(denied());
    }
    let clock = checked(uow.db_utc().await)?;
    let row = pending(&locked, &mut uow, actor, &clock)?;
    if let Some(t) = row.filter(|t| expiry_due(&locked.state, t, &clock)) {
        let id = t.id.clone();
        expire(&mut locked, &mut uow, &clock, actor, &id, correlation)?;
        let receipt = locked
            .state
            .management_ops
            .owner_transfers
            .get(&id)
            .and_then(|t| t.terminal_operation.clone())
            .ok_or_else(denied)?;
        let grants = options(&locked.state, &uow, &clock, actor, None, None).unwrap_or_default();
        let (completion, _) = checked(
            crate::mfa::store::write_op(
                &mut uow,
                locked,
                "OwnerTransferExpired.v1",
                receipt,
                actor.session_id(),
            )
            .await,
        )?;
        uow.commit_mfa(completion)
            .await
            .map_err(|_| ManagementError::unavailable("OWNER_TRANSFER_COMMIT_UNKNOWN"))?;
        return Ok(Value::Array(grants));
    }
    let grants = options(&locked.state, &uow, &clock, actor, parents, row)?;
    checked(uow.rollback().await)?;
    Ok(Value::Array(grants))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn owner_workspace_wire_and_receipt_replay() {
        let offer = grant("p", "a", "b", 3, 100, None).unwrap();
        let accept = grant("p", "a", "b", 1, 99, Some("t")).unwrap();
        assert_eq!(
            offer,
            json!({"tenant":"p","owner":"a","recipient":"b","actor":"a","command":STAGE,
          "selector":"b","version":3,"expiresAtMs":100000,"permitted":true})
        );
        assert_eq!(
            accept,
            json!({"tenant":"p","owner":"a","recipient":"b","actor":"b","command":ACCEPT,
          "transferId":"t","version":1,"expiresAtMs":99000,"permitted":true})
        );
        assert!(grant("p", "a", "a", 1, 99, None).is_err());
        assert!(grant("p", "a", "b", 1, i64::MAX, None).is_err());
        assert!(!should_expire(98, 99, true, true));
        assert!(should_expire(99, 99, true, true));
        assert!(should_expire(98, 99, false, true));
        assert!(should_expire(98, 99, true, false));
        let digest = receipt_digest(ACCEPT, "p", "b", "t", 1).unwrap();
        let changed = receipt_digest(ACCEPT, "p", "b", "other", 1).unwrap();
        let mut m = ManagementOpsState::default();
        let body = json!({"transfer_id":"t","version":2,"state":"COMPLETED","ownership_epoch":2});
        store_idempotency(&mut m, ACCEPT, "b", "retry", digest.clone(), body.clone());
        assert_eq!(
            check_idempotency(&m, ACCEPT, "b", "retry", &digest).unwrap(),
            Some(body)
        );
        assert!(check_idempotency(&m, ACCEPT, "b", "retry", &changed).is_err());
        assert!(
            check_idempotency(&m, ACCEPT, "a", "retry", &digest)
                .unwrap()
                .is_none()
        );
    }
}
