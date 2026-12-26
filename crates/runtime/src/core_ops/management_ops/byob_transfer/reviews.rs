//! Read-only ST-110 reviews. ROOT resolves the configured reviewer and the
//! current project child session under the same lock. Never take either from JSON.
use super::*;
use crate::mfa::factors::{ActorBinding, EnrollmentPurpose, FactorStatus};

type R<T> = Result<T, ManagementError>;

fn context(
    state: &MfaState, actor: &VerifiedActor, uow: &IdentityUnitOfWork, clock: &DbUtc,
) -> R<StepUpActorBinding> {
    let tenant = actor.tenant_id().ok_or_else(denied)?;
    if !actor.matches_uow(uow) || !uow.matches_binding(clock.binding())
        || actor.bootstrap_nomination_id().is_some()
        || std::env::var("GENEZIS_FT_PROFILE").as_deref() != Ok("operator-v1")
        || !crate::core_ops::ft_projects::is_personal_project(state, tenant)
    {
        return Err(denied());
    }
    actor.ensure_current(clock.value()).map_err(|_| denied())?;
    let by = StepUpActorBinding::from_actor(actor).map_err(|_| denied())?;
    let project = state.authority.projects.get(tenant).ok_or_else(denied)?;
    let owner = &project.owner_subject_id;
    crate::core_ops::ft_projects::verify_personal(
        state, owner, tenant, actor.audience(), clock.value().timestamp(),
    ).map_err(|_| denied())?;
    let member = state.authority.membership(tenant, actor.subject_id()).ok_or_else(denied)?;
    let local = state.project_team.members.get(&member.id).ok_or_else(denied)?;
    if owner == actor.subject_id() || member.status != Status::Active || member.epoch == 0
        || local.id != member.id || local.project_id != tenant || local.subject_id != actor.subject_id()
        || local.status != PtMemberStatus::Active || local.epoch != member.epoch || local.role != member.role
        || member.role == Role::Owner
        || !state.project_team.projects.get(tenant).is_some_and(|p| p.id == tenant && p.audience == actor.audience())
    {
        return Err(denied());
    }
    let factor_actor = ActorBinding::new(
        actor.subject_id(), actor.session_id(), actor.audience(),
        crate::identity::principal::positive_to_pg_i64(&by.epochs.identity).map_err(|_| denied())? as u64,
        EnrollmentPurpose::Standard,
    ).map_err(|_| denied())?;
    if state.factors.active_count(&factor_actor) == 0 {
        return Err(denied());
    }
    crate::authority::policy::authorize_member(
        &state.authority, owner, Role::Owner, Action::BindingManage,
        &Scope::Project { project_id: tenant.into() }, clock.value().timestamp(),
    ).map_err(|_| denied())?;
    Ok(by)
}

// Prove writes both rows at one DB instant. An intent alone is not a proof.
fn paired<'a>(
    step: &'a StepUpState, id: &str, by: &StepUpActorBinding, now: DateTime<Utc>,
) -> R<(&'a StepUpApprovalRow, &'a StepUpProofRow)> {
    let a = step.approvals.get(id).ok_or_else(denied)?;
    let i = &a.intent;
    if a.id != id || !is_valid_opaque_id(id) || !is_valid_opaque_id(&i.target_id)
        || !matches!(i.action.as_str(), COMMAND | ACTIVATE)
        || i.actor.scope != by.scope || !matches!(by.scope, StepUpIntentScope::Tenant { .. })
        || i.actor.audience != by.audience || i.actor.subject_id == by.subject_id
        || i.actor.session_id == by.session_id || i.restricted_nomination_id.is_some()
        || i.project_control_nomination_id.is_some()
        || a.approver_subject_id.as_ref() != Some(&by.subject_id)
        || a.state != StepUpApprovalStatus::Pending || a.decided_at.is_some()
        || a.approved_by.is_some() || a.approver_factor_id.is_some()
        || a.issued_at > now || now >= a.expires_at
        || step.approvals.iter().any(|(key, other)| key != id
            && (other.id == id || (other.intent == *i && other.issued_at == a.issued_at)))
    {
        return Err(denied());
    }
    let mut proofs = step.proofs.iter().filter(|(_, p)| p.intent == *i && p.issued_at == a.issued_at);
    let (key, p) = proofs.next().ok_or_else(denied)?;
    let c = step.confirmations.get(&p.confirmation_id).ok_or_else(denied)?;
    let challenge = step.challenges.get(&p.challenge_id).ok_or_else(denied)?;
    if proofs.next().is_some() || p.id != *key || p.state != StepUpProofStatus::Active
        || p.bound_at.is_some() || p.mutation_receipt_id.is_some() || now >= p.expires_at
        || !is_valid_opaque_id(&c.id) || c.id != p.confirmation_id || c.intent != *i
        || challenge.id != p.challenge_id || !challenge.consumed || challenge.intent != *i
        || challenge.confirmation_id != c.id || c.confirmed_at > challenge.issued_at
        || challenge.issued_at > p.issued_at || p.expires_at > challenge.expires_at
        || challenge.expires_at > c.expires_at
    {
        return Err(denied());
    }
    Ok((a, p))
}

fn current(
    state: &MfaState, by: &StepUpActorBinding, id: &str, now: DateTime<Utc>, session_end: DateTime<Utc>,
) -> R<Value> {
    let (a, p) = paired(&state.step_up, id, by, now)?;
    let i = &a.intent;
    let StepUpIntentScope::Tenant { tenant_id: tenant } = &by.scope else { return Err(denied()) };
    let project = state.authority.projects.get(tenant).ok_or_else(denied)?;
    let b = state.byob.bindings.get(&i.target_id).ok_or_else(denied)?;
    let row = state.management_ops.bindings.get(&i.target_id).ok_or_else(denied)?;
    let owner = &i.actor.subject_id;
    if project.id != *tenant || project.status != ProjectStatus::Active || project.owner_subject_id != *owner
        || b.id != i.target_id || b.project_id != *tenant || b.audience != by.audience
        || b.ownership_epoch != project.ownership_epoch || b.version == 0
        || i.target_version != positive_u64(b.version) || row.binding_id != b.id
        || row.project_id != *tenant || row.bot_id != b.bot_id || row.version != b.version
        || row.primary_resource_id != b.primary_resource_id || row.custody_receipt_id != b.custody_receipt_id
        || row.binding_epoch != b.epoch || row.credential_epoch != b.credential_epoch
        || !state.factors.factor(&p.factor_id).is_some_and(|f| f.id == p.factor_id
            && f.subject == *owner && f.audience == by.audience && f.status == FactorStatus::Active)
    {
        return Err(denied());
    }
    let mut expires = a.expires_at.min(p.expires_at).min(session_end);
    if i.action == COMMAND {
        byob_lifecycle::current(state, tenant, &b.id)?;
    } else {
        // Normal activation is never reviewable via this selector.
        let release = pending(state, &b.id).ok_or_else(denied)?;
        let confirmed = state.step_up.confirmations.get(&p.confirmation_id).ok_or_else(denied)?;
        if b.status != ByobBindingStatus::Staged || row.binding_state != "STAGED"
            || b.staged_by != *owner || release.target_project_id != *tenant
            || release.source_project_id == *tenant || release.target_binding_version != b.version
            || release.target_ownership_epoch != b.ownership_epoch || release.bot_id != b.bot_id
            || release.release_receipt_id.is_empty() || release.acceptance_receipt_id.is_some()
            || release.accepted_at.is_some() || release.released_at > confirmed.confirmed_at.timestamp()
            || release.expires_at <= now.timestamp()
            || !state.management_ops.pending_byob_transfers.contains(&b.id)
            || state.byob.transfers.records.iter().any(|(key, t)| t.status == TransferStatus::Released
                && t.target_binding_id == b.id && (key != &release.id || t.id != *key))
        {
            return Err(denied());
        }
        expires = expires.min(DateTime::from_timestamp(release.expires_at, 0).ok_or_else(denied)?);
    }
    let (source, destination) = details::verified(state, a, now.timestamp())?;
    Ok(json!({"command":i.action,"state":"PENDING","tenant":tenant,"bindingId":b.id,
        "botId":b.bot_id,"sourceTenant":source,"destinationTenant":destination,
        "version":b.version,"approvalId":id,"intentId":p.confirmation_id,
        "expiresAtMs":expires.timestamp_millis()}))
}

/// ROOT must check transfer_reviewer == actor.subject_id before listing.
pub(crate) fn pending_reviews(
    state: &MfaState, actor: &VerifiedActor, uow: &IdentityUnitOfWork, clock: &DbUtc,
) -> R<Vec<Value>> {
    let by = context(state, actor, uow, clock)?;
    Ok(state.step_up.approvals.iter()
        .filter(|(_, a)| a.approver_subject_id.as_ref() == Some(&by.subject_id)
            && matches!(a.intent.action.as_str(), COMMAND | ACTIVATE))
        .filter_map(|(id, _)| current(state, &by, id, clock.value(), actor.not_after()).ok())
        .collect())
}

/// Recheck in the approval UOW before normal CR-14 approval. No mutation here.
pub(crate) fn check_review(
    state: &MfaState, owner: &VerifiedActor, reviewer: &VerifiedActor, executing: &VerifiedActor,
    uow: &IdentityUnitOfWork, clock: &DbUtc, trust: &dyn NativeStandardReviewTrust, id: &str,
) -> R<()> {
    let by = context(state, executing, uow, clock)?;
    trust.ensure_current(owner, reviewer, uow, clock).map_err(|_| denied())?;
    if !reviewer.matches_uow(uow) || StepUpActorBinding::from_actor(reviewer).map_err(|_| denied())? != by {
        return Err(denied());
    }
    current(state, &by, id, clock.value(), executing.not_after())?;
    let a = state.step_up.approvals.get(id).ok_or_else(denied)?;
    ensure_native_management_target(state, owner, uow, clock, &a.intent)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mfa::step_up::{ActionConfirmation, StepUpChallenge};

    #[test]
    fn byob_review_is_scoped_to_current_binding_and_assigned_reviewer() {
        let now = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
        let until = DateTime::from_timestamp(1_800_000_100, 0).unwrap();
        let intent = StepUpIntentBinding::new(
            StepUpActorBinding {
                subject_id: "owner".into(),
                session_id: "private-session".into(),
                audience: "private-audience".into(),
                scope: StepUpIntentScope::Tenant {
                    tenant_id: "ft-project-test".into(),
                },
                epochs: StepUpEpochBinding {
                    identity: positive_u64(1),
                    session: positive_u64(1),
                    membership: None,
                    binding: None,
                },
            },
            COMMAND,
            "b",
            positive_u64(2),
            b"fixture",
        )
        .unwrap();
        let mut step = StepUpState::default();
        let a = StepUpApprovalRow {
            id: "approval".into(),
            intent: intent.clone(),
            approver_subject_id: Some("reviewer".into()),
            approved_by: None,
            approver_factor_id: None,
            state: StepUpApprovalStatus::Pending,
            issued_at: now,
            expires_at: until,
            decided_at: None,
        };
        step.approvals.insert(a.id.clone(), a.clone());
        step.confirmations.insert(
            "intent".into(),
            ActionConfirmation {
                id: "intent".into(),
                intent: intent.clone(),
                confirmed_at: now,
                expires_at: until,
            },
        );
        step.challenges.insert(
            "private-challenge".into(),
            StepUpChallenge {
                id: "private-challenge".into(),
                confirmation_id: "intent".into(),
                intent: intent.clone(),
                issued_at: now,
                expires_at: until,
                consumed: true,
            },
        );
        let proof = StepUpProofRow {
            id: "private-proof".into(),
            challenge_id: "private-challenge".into(),
            confirmation_id: "intent".into(),
            factor_id: "private-factor".into(),
            intent,
            state: StepUpProofStatus::Active,
            issued_at: now,
            expires_at: until,
            mutation_receipt_id: None,
            bound_at: None,
        };
        step.proofs.insert(proof.id.clone(), proof);

        let mut by = a.intent.actor.clone();
        by.subject_id = "reviewer".into();
        by.session_id = "review-session".into();
        let tenant = "ft-project-test";
        let mut state = MfaState::default();
        state.step_up = step;
        state.authority.projects.insert(tenant.into(), Project {
            id: tenant.into(), owner_subject_id: "owner".into(), ownership_epoch: 1,
            version: 1, status: ProjectStatus::Active,
        });
        let mut factors = serde_json::to_value(&state.factors).unwrap();
        factors["factors"]["private-factor"] = json!({
            "id":"private-factor","subject":"owner","audience":"private-audience",
            "status":FactorStatus::Active,"credential_digest":vec![0u8; 32]
        });
        state.factors = serde_json::from_value(factors).unwrap();
        ensure_synthetic_dev26_fixtures(&mut state.management_ops);
        let mut group = state.management_ops.resources["res-alpha-1"].clone();
        group.resource_id = "r".into();
        group.tenant_id = tenant.into();
        group.resource_type = "GROUP".into();
        group.role = "PRIMARY".into();
        state.management_ops.resources.insert("r".into(), group);
        state.byob.bindings.insert("b".into(), ByobBotBinding {
            id:"b".into(), project_id:tenant.into(), bot_id:"bot".into(), primary_resource_id:"r".into(),
            version:2, epoch:1, credential_epoch:1, status:ByobBindingStatus::Active,
            custody_receipt_id:"receipt".into(), staged_by:"owner".into(), audience:"private-audience".into(),
            ownership_epoch:1, created_at:1, activated_at:Some(2), control_evidence_id:Some("e".into()),
        });
        state.management_ops.bindings.insert("b".into(), BotBindingRecord {
            binding_id:"b".into(), project_id:tenant.into(), bot_id:"bot".into(), primary_resource_id:"r".into(),
            custody_receipt_id:"receipt".into(), binding_state:"ACTIVE".into(), binding_epoch:1,
            credential_epoch:1, version:2, rights:vec![], guard_capable:true, guard_assigned:false,
            checked_at:None, external_state:"OBSERVED_ONLY".into(), created_at_secs:1, updated_at_secs:2,
        });

        let read = |s: &MfaState, actor: &StepUpActorBinding| current(s, actor, "approval", now, until);
        let destination = "ft-project-destination";
        state.authority.projects.insert(destination.into(), Project {
            id: destination.into(), owner_subject_id: "owner".into(), ownership_epoch: 1,
            version: 1, status: ProjectStatus::Active,
        });
        let mut dst = state.byob.bindings["b"].clone();
        dst.id = "target".into();
        dst.project_id = destination.into();
        dst.status = ByobBindingStatus::Staged;
        dst.activated_at = None;
        dst.control_evidence_id = None;
        dst.version = 1;
        dst.primary_resource_id = "target-group".into();
        dst.custody_receipt_id = "target-receipt".into();
        let mut row = state.management_ops.bindings["b"].clone();
        row.binding_id = dst.id.clone();
        row.project_id = dst.project_id.clone();
        row.primary_resource_id = dst.primary_resource_id.clone();
        row.custody_receipt_id = dst.custody_receipt_id.clone();
        row.version = 1;
        row.binding_state = "STAGED".into();
        state.management_ops.bindings.insert(dst.id.clone(), row);
        state.byob.bindings.insert(dst.id.clone(), dst);
        let request = json!({"request_id":"req","idempotency_key":"once","expected_version":2,
            "scope":{"kind":"TENANT","tenant_id":tenant},
            "input":{"binding_id":"b","target_tenant_id":destination}});
        assert!(read(&state, &by).is_err());
        details::capture(&mut state, "approval", &request).unwrap();
        assert!(details::capture(&mut state, "approval", &request).is_err());
        state.management_ops = serde_json::from_slice(
            &serde_json::to_vec(&state.management_ops).unwrap()).unwrap();
        let view = read(&state, &by).unwrap();
        assert_eq!(view["botId"], "bot");
        assert_eq!(view["sourceTenant"], tenant);
        assert_eq!(view["destinationTenant"], destination);
        assert!(!view.to_string().contains("target-receipt"));
        let mut changed = a.clone();
        changed.intent.payload_digest[0] ^= 1;
        assert!(details::verified(&state, &changed, now.timestamp()).is_err());
        state.byob.bindings.get_mut("target").unwrap().epoch += 1;
        state.management_ops.bindings.get_mut("target").unwrap().binding_epoch += 1;
        assert!(read(&state, &by).is_err());
        state.byob.bindings.get_mut("target").unwrap().epoch -= 1;
        state.management_ops.bindings.get_mut("target").unwrap().binding_epoch -= 1;
        assert_eq!(view["bindingId"], "b");
        assert_eq!(view["command"], COMMAND);
        assert!(!view.to_string().contains("private-"));
        for subject in ["owner", "other"] {
            let mut wrong = by.clone();
            wrong.subject_id = subject.into();
            assert!(read(&state, &wrong).is_err());
        }
        let mut foreign = by.clone();
        foreign.scope = StepUpIntentScope::Tenant { tenant_id: "ft-project-other".into() };
        assert!(read(&state, &foreign).is_err());
        assert!(current(&state, &by, "approval", until, until).is_err());
        state.management_ops.bindings.get_mut("b").unwrap().version += 1;
        assert!(read(&state, &by).is_err());
        state.management_ops.bindings.get_mut("b").unwrap().version -= 1;
        state.step_up.proofs.get_mut("private-proof").unwrap().state = StepUpProofStatus::Bound;
        assert!(read(&state, &by).is_err());
        state.step_up.proofs.get_mut("private-proof").unwrap().state = StepUpProofStatus::Active;
        let step = &mut state.step_up;
        for intent in [
            &mut step.approvals.get_mut("approval").unwrap().intent,
            &mut step.confirmations.get_mut("intent").unwrap().intent,
            &mut step.challenges.get_mut("private-challenge").unwrap().intent,
            &mut step.proofs.get_mut("private-proof").unwrap().intent,
        ] {
            intent.action = ACTIVATE.into();
        }
        assert!(read(&state, &by).is_err());

        // Addressed activation obtains its source solely from the saved release.
        let src = state.byob.bindings.get_mut("b").unwrap();
        src.status = ByobBindingStatus::Disabled;
        src.version = 3;
        src.epoch = 2;
        src.credential_epoch = 2;
        let source = state.management_ops.bindings.get_mut("b").unwrap();
        source.binding_state = "DISABLED".into();
        source.version = 3;
        source.binding_epoch = 2;
        source.credential_epoch = 2;
        state.management_ops.pending_byob_transfers.insert("target".into());
        state.byob.transfers.records.insert("release".into(), transfer::TransferRecord {
            id: "release".into(), version: 1, status: TransferStatus::Released,
            source_project_id: tenant.into(), source_binding_id: "b".into(),
            source_binding_version: 3, source_binding_epoch: 2, source_credential_epoch: 2,
            source_owner_id: "owner".into(), source_membership_epoch: 1, source_ownership_epoch: 1,
            target_project_id: destination.into(), target_binding_id: "target".into(),
            target_binding_version: 1, target_ownership_epoch: 1, bot_id: "bot".into(),
            release_receipt_id: "release-receipt".into(), acceptance_receipt_id: None,
            released_at: now.timestamp() - 1, expires_at: until.timestamp(), accepted_at: None,
        });
        by.scope = StepUpIntentScope::Tenant { tenant_id: destination.into() };
        let step = &mut state.step_up;
        let mut approval = step.approvals.remove("approval").unwrap();
        approval.id = "activation".into();
        approval.intent.actor.scope = by.scope.clone();
        approval.intent.target_id = "target".into();
        approval.intent.target_version = positive_u64(1);
        step.confirmations.get_mut("intent").unwrap().intent = approval.intent.clone();
        step.challenges.get_mut("private-challenge").unwrap().intent = approval.intent.clone();
        step.proofs.get_mut("private-proof").unwrap().intent = approval.intent.clone();
        step.approvals.insert(approval.id.clone(), approval);
        let activate = json!({"scope":{"kind":"TENANT","tenant_id":destination},
            "input":{"intent":"BINDING","binding_id":"target","verification_id":"e"}});
        details::capture(&mut state, "activation", &activate).unwrap();
        let view = current(&state, &by, "activation", now, until).unwrap();
        assert_eq!(view["sourceTenant"], tenant);
        assert_eq!(view["destinationTenant"], destination);
        assert_eq!(view["botId"], "bot");
        state.byob.transfers.records.get_mut("release").unwrap().version += 1;
        assert!(current(&state, &by, "activation", now, until).is_err());
    }
}
