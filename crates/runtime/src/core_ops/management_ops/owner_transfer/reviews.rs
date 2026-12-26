//! Read-only FT projections. ROOT checks the configured reviewer policy and
//! obtains the current authenticated tenant actor in the locked UOW.
use super::*;
use crate::mfa::factors::{ActorBinding, EnrollmentPurpose, FactorStatus};

fn context(
    state: &MfaState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
) -> R<StepUpActorBinding> {
    let tenant = actor.tenant_id().ok_or_else(denied)?;
    let binding = actor_binding(actor, uow, clock, tenant)?;
    if std::env::var("GENEZIS_FT_PROFILE").as_deref() != Ok("operator-v1")
        || !crate::core_ops::ft_projects::is_personal_project(state, tenant)
        || !state
            .project_team
            .projects
            .get(tenant)
            .is_some_and(|p| p.audience == actor.audience() && p.id == tenant)
    {
        return Err(denied());
    }
    member(state, tenant, actor.subject_id())?;
    let factor_actor = checked(ActorBinding::new(
        actor.subject_id(),
        actor.session_id(),
        actor.audience(),
        checked(crate::identity::principal::positive_to_pg_i64(
            &actor.epochs().identity,
        ))? as u64,
        EnrollmentPurpose::Standard,
    ))?;
    if state.factors.active_count(&factor_actor) == 0 {
        return Err(denied());
    }
    Ok(binding)
}

// NativeStandardAssuranceCommand::Prove issues both rows at the same DB
// instant. Neither a shared recipient nor an arbitrary proof selector suffices.
fn paired<'a>(
    step: &'a StepUpState,
    a: &StepUpApprovalRow,
    now: DateTime<Utc>,
) -> R<&'a StepUpProofRow> {
    let matches = |i: &StepUpIntentBinding, at: DateTime<Utc>| i == &a.intent && at == a.issued_at;
    let mut proofs = step
        .proofs
        .iter()
        .filter(|(_, p)| matches(&p.intent, p.issued_at));
    let (id, p) = proofs.next().ok_or_else(denied)?;
    if proofs.next().is_some()
        || step
            .approvals
            .values()
            .any(|other| other.id != a.id && matches(&other.intent, other.issued_at))
        || p.id != *id
        || p.state != StepUpProofStatus::Active
        || p.bound_at.is_some()
        || p.mutation_receipt_id.is_some()
        || p.issued_at > now
        || p.expires_at <= now
        || a.expires_at <= now
        || !is_valid_opaque_id(&p.confirmation_id)
    {
        return Err(denied());
    }
    let c = step
        .confirmations
        .get(&p.confirmation_id)
        .ok_or_else(denied)?;
    let challenge = step.challenges.get(&p.challenge_id).ok_or_else(denied)?;
    if c.id != p.confirmation_id
        || c.intent != a.intent
        || challenge.id != p.challenge_id
        || !challenge.consumed
        || challenge.confirmation_id != c.id
        || challenge.intent != a.intent
        || c.confirmed_at > challenge.issued_at
        || challenge.issued_at > p.issued_at
        || p.expires_at > challenge.expires_at
        || challenge.expires_at > c.expires_at
    {
        return Err(denied());
    }
    Ok(p)
}

struct Review<'a> {
    approval: &'a StepUpApprovalRow,
    intent_id: &'a str,
    reviewer: &'a str,
    tenant: &'a str,
    project_name: &'a str,
    version: u64,
    expires: DateTime<Utc>,
}

fn current<'a>(
    state: &'a MfaState,
    actor: &VerifiedActor,
    clock: &DbUtc,
    id: &str,
    a: &'a StepUpApprovalRow,
) -> R<Review<'a>> {
    let i = &a.intent;
    let owner = &i.actor.subject_id;
    let reviewer = a.approver_subject_id.as_deref().ok_or_else(denied)?;
    let StepUpIntentScope::Tenant { tenant_id: tenant } = &i.actor.scope else {
        return Err(denied());
    };
    if id != a.id
        || i.action != STAGE
        || actor.tenant_id() != Some(tenant)
        || actor.audience() != i.actor.audience
        || i.restricted_nomination_id.is_some()
        || i.project_control_nomination_id.is_some()
        || owner == reviewer
        || i.target_id == reviewer
        || ![id, owner, reviewer, tenant]
            .iter()
            .all(|s| is_valid_opaque_id(s))
        || state.management_ops.owner_transfers.values().any(|t| {
            t.approval_id == id || (t.tenant == *tenant && t.state == Phase::PendingAcceptance)
        })
    {
        return Err(denied());
    }
    let now = clock.value();
    crate::core_ops::ft_projects::verify_personal(
        state,
        owner,
        tenant,
        actor.audience(),
        now.timestamp(),
    )
    .map_err(|_| denied())?;
    let project = state.authority.projects.get(tenant).ok_or_else(denied)?;
    let home = state.ux_home.projects.get(tenant).ok_or_else(denied)?;
    if project.owner_subject_id != *owner
        || project.version == 0
        || project.version > 9_007_199_254_740_991
        || i.target_version != positive_u64(project.version)
        || home.name.trim().is_empty()
    {
        return Err(denied());
    }
    eligible_target(state, project, &i.target_id)?;
    member(state, tenant, reviewer)?;
    let p = paired(&state.step_up, a, now)?;
    let active = |factor: &str, subject: &str| {
        state.factors.factor(factor).is_some_and(|f| {
            f.id == factor
                && f.subject == subject
                && f.audience == i.actor.audience
                && f.status == FactorStatus::Active
        })
    };
    if !active(&p.factor_id, owner) {
        return Err(denied());
    }
    match a.state {
        StepUpApprovalStatus::Pending
            if a.decided_at.is_none()
                && a.approved_by.is_none()
                && a.approver_factor_id.is_none() =>
        {
            ()
        }
        StepUpApprovalStatus::Approved | StepUpApprovalStatus::Declined => {
            let by = a.approved_by.as_ref().ok_or_else(denied)?;
            if by.subject_id != reviewer
                || by.scope != i.actor.scope
                || by.audience != i.actor.audience
                || !a
                    .decided_at
                    .is_some_and(|at| at >= a.issued_at && at <= now)
                || !active(
                    a.approver_factor_id.as_deref().ok_or_else(denied)?,
                    reviewer,
                )
            {
                return Err(denied());
            }
        }
        _ => return Err(denied()),
    }
    let expires = a.expires_at.min(p.expires_at).min(actor.not_after());
    if expires.timestamp_millis() <= now.timestamp_millis() {
        return Err(denied());
    }
    Ok(Review {
        approval: a,
        intent_id: &p.confirmation_id,
        reviewer,
        tenant,
        project_name: &home.name,
        version: project.version,
        expires,
    })
}

impl Review<'_> {
    fn pending(&self) -> Value {
        let i = &self.approval.intent;
        // Team member IDs are the existing team labels. Do not join private profiles.
        json!({"command":STAGE,"state":"PENDING","permitted":true,"tenant":self.tenant,
            "reviewer":self.reviewer,"owner":i.actor.subject_id,"recipient":i.target_id,
            "projectName":self.project_name,"ownerName":i.actor.subject_id,"recipientName":i.target_id,
            "version":self.version,"approvalId":self.approval.id,"intentId":self.intent_id,
            "expiresAtMs":self.expires.timestamp_millis()})
    }
    fn status(&self, intent_id: &str) -> R<Value> {
        if self.intent_id != intent_id {
            return Err(denied());
        }
        Ok(
            json!({"record_kind":"APPROVAL","reference_id":self.approval.id,
            "state":self.approval.state,"expires_at":self.expires.to_rfc3339(),
            "binding":{"intent_id":self.intent_id,"scope_kind":"TENANT","tenant_id":self.tenant,
            "requester_subject_id":self.approval.intent.actor.subject_id,"approver_subject_id":self.reviewer}}),
        )
    }
}

pub(crate) fn pending_reviews(
    state: &MfaState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
) -> R<Vec<Value>> {
    context(state, actor, uow, clock)?;
    Ok(state
        .step_up
        .approvals
        .iter()
        .filter(|(_, a)| {
            a.state == StepUpApprovalStatus::Pending
                && a.approver_subject_id.as_deref() == Some(actor.subject_id())
                && a.intent.action == STAGE
        })
        .filter_map(|(id, a)| {
            current(state, actor, clock, id, a)
                .ok()
                .map(|r| r.pending())
        })
        .collect())
}

pub(crate) fn review_status(
    state: &MfaState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
    approval_id: &str,
    intent_id: &str,
) -> R<Value> {
    let binding = context(state, actor, uow, clock)?;
    let a = state
        .step_up
        .approvals
        .get(approval_id)
        .ok_or_else(denied)?;
    if a.intent.actor != binding {
        return Err(denied());
    }
    current(state, actor, clock, approval_id, a)?.status(intent_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mfa::step_up::{ActionConfirmation, StepUpChallenge};
    #[test]
    fn private_review_pairs_exact_native_rows_and_redacts_material() {
        let now = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
        let until = DateTime::from_timestamp(1_800_000_100, 0).unwrap();
        let intent = StepUpIntentBinding::new(
            StepUpActorBinding {
                subject_id: "owner".into(),
                session_id: "private-session".into(),
                audience: "private-audience".into(),
                scope: StepUpIntentScope::Tenant {
                    tenant_id: "project".into(),
                },
                epochs: StepUpEpochBinding {
                    identity: positive_u64(1),
                    session: positive_u64(1),
                    membership: None,
                    binding: None,
                },
            },
            STAGE,
            "target",
            positive_u64(3),
            b"private-key",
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
        let mut proof = StepUpProofRow {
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
        step.proofs.insert(proof.id.clone(), proof.clone());
        let p = paired(&step, &a, now).unwrap();
        let review = Review {
            approval: &a,
            intent_id: &p.confirmation_id,
            reviewer: "reviewer",
            tenant: "project",
            project_name: "Project",
            version: 3,
            expires: until,
        };
        let pending = review.pending();
        let status = review.status("intent").unwrap();
        assert_eq!(pending["intentId"], "intent");
        assert_eq!(pending["expiresAtMs"], 1_800_000_100_000_i64);
        assert_eq!(status["binding"]["requester_subject_id"], "owner");
        assert_eq!(status["state"], "PENDING");
        assert!(review.status("other").is_err());
        assert!(!json!([pending, status]).to_string().contains("private-"));
        assert!(paired(&step, &a, until).is_err());
        proof.id = "private-other".into();
        step.proofs.insert(proof.id.clone(), proof);
        assert!(paired(&step, &a, now).is_err());
        step.proofs.remove("private-other");
        step.proofs
            .get_mut("private-proof")
            .unwrap()
            .intent
            .target_id = "swapped".into();
        assert!(paired(&step, &a, now).is_err());
    }
}
