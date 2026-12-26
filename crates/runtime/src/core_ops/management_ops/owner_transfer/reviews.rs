//! FT review projections and reviewer withdrawal. ROOT checks the configured reviewer policy and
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
        StepUpApprovalStatus::Approved
        | StepUpApprovalStatus::Declined
        | StepUpApprovalStatus::Revoked => {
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
    fn row(&self) -> Value {
        let i = &self.approval.intent;
        // Team member IDs are the existing team labels. Do not join private profiles.
        json!({"command":STAGE,"state":self.approval.state,"permitted":true,"tenant":self.tenant,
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
        .filter_map(|(id, a)| current(state, actor, clock, id, a).ok().map(|r| r.row()))
        .collect())
}

fn revocable_by(step: &StepUpState, a: &StepUpApprovalRow, by: &StepUpActorBinding) -> bool {
    a.state == StepUpApprovalStatus::Approved
        && a.approver_factor_id
            .as_deref()
            .is_some_and(|factor| is_valid_opaque_id(factor) && own_decision(a, by, factor))
        && !step
            .transfer_revocations
            .values()
            .any(|event| event.intent.target_id == a.id)
}

// Same registry gate as pending_reviews. current() also rejects staged transfers,
// bound proofs and inactive factors. Apply rechecks the live deployment selector.
pub(crate) fn revocable_reviews(
    state: &MfaState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
) -> R<Vec<Value>> {
    let by = context(state, actor, uow, clock)?;
    Ok(state
        .step_up
        .approvals
        .iter()
        .filter(|(_, a)| revocable_by(&state.step_up, a, &by))
        .filter_map(|(id, a)| {
            current(state, actor, clock, id, a)
                .ok()
                .map(|review| review.row())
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
    if a.intent.actor != binding
        || (a.state == StepUpApprovalStatus::Revoked
            && !state
                .step_up
                .transfer_revocations
                .values()
                .any(|e| e.intent.target_id == approval_id))
    {
        return Err(denied());
    }
    current(state, actor, clock, approval_id, a)?.status(intent_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mfa::step_up::{ActionConfirmation, StepUpChallenge};
    fn check_revoke_binding(step: &mut StepUpState, a: &StepUpApprovalRow, now: DateTime<Utc>) {
        let mut by = a.intent.actor.clone();
        by.subject_id = "reviewer".into();
        by.session_id = "reviewer-session".into();
        let mut approved = a.clone();
        approved.approved_by = Some(by.clone());
        approved.approver_factor_id = Some("factor".into());
        approved.decided_at = Some(now);
        approved.state = StepUpApprovalStatus::Approved;
        assert!(revocable_by(step, &approved, &by));
        assert!(!revocable_by(step, a, &by));
        let mut stale = by.clone();
        stale.session_id = "other".into();
        assert!(!revocable_by(step, &approved, &stale));
        let row = Review {
            approval: &approved,
            intent_id: "intent",
            reviewer: "reviewer",
            tenant: "project",
            project_name: "Project",
            version: 3,
            expires: a.expires_at,
        }
        .row();
        assert_eq!(row["state"], "APPROVED");
        assert_eq!(row["approvalId"], a.id);
        assert_eq!(row["version"], 3);
        assert!(!row.to_string().contains("reviewer-session"));
        assert!(own_decision(&approved, &by, "factor"));
        assert!(!own_decision(&approved, &a.intent.actor, "factor"));
        assert!(!own_decision(&approved, &by, "other"));
        let mut bound = step.clone();
        bound.proofs.get_mut("private-proof").unwrap().state = StepUpProofStatus::Bound;
        assert!(paired(&bound, &approved, now).is_err());
        let intent = StepUpIntentBinding::new(by, REVOKE, &a.id, positive_u64(2), b"key").unwrap();
        let mut p = step.proofs["private-proof"].clone();
        p.id = "reviewer-proof".into();
        p.intent = intent.clone();
        p.factor_id = "factor".into();
        step.proofs.insert(p.id.clone(), p);
        assert!(
            step.bind_transfer_revocation(&intent, "factor", "private-proof", "receipt", now)
                .is_err()
        );
        step.bind_transfer_revocation(&intent, "factor", "reviewer-proof", "receipt", now)
            .unwrap();
        assert_eq!(
            step.proofs["reviewer-proof"].state,
            StepUpProofStatus::Bound
        );
        assert!(
            step.bind_transfer_revocation(&intent, "factor", "reviewer-proof", "receipt", now)
                .is_err()
        );
        assert!(paired(step, &approved, now).is_ok());
        let saved = TransferRevocation {
            event: None,
            intent,
            event_id: "receipt".into(),
            correlation_id: "corr".into(),
            reason_code: "WITHDRAWN".into(),
            version: 3,
            revoked_at: now,
        };
        let saved = saved.with_event().unwrap();
        let encoded = serde_json::to_vec(&saved).unwrap();
        let saved: TransferRevocation = serde_json::from_slice(&encoded).unwrap();
        let event = saved.event.as_ref().unwrap();
        assert_eq!(event, &saved.approval_revoked_event().unwrap());
        assert_eq!(event["event_type"], "ApprovalRevoked.v1");
        assert_eq!(event["payload"]["aggregate_id"], a.id);
        assert_eq!(event["payload"]["state"], "REVOKED");
        assert_eq!(event["scope"]["tenant_id"], "project");
        assert!(!event.to_string().contains("reviewer-session"));
        step.transfer_revocations.insert("slot".into(), saved);
        assert!(!revocable_by(
            step,
            &approved,
            approved.approved_by.as_ref().unwrap()
        ));
    }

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
        let pending = review.row();
        let status = review.status("intent").unwrap();
        assert_eq!(pending["intentId"], "intent");
        assert_eq!(pending["expiresAtMs"], 1_800_000_100_000_i64);
        assert_eq!(status["binding"]["requester_subject_id"], "owner");
        assert_eq!(status["state"], "PENDING");
        assert!(review.status("other").is_err());
        assert!(!json!([pending, status]).to_string().contains("private-"));
        assert!(paired(&step, &a, until).is_err());
        check_revoke_binding(&mut step, &a, now);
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

use crate::mfa::step_up::{TransferRevocation, TransferRevoke};

const REVOKE: &str = "CR-14.assurance.approval.revoke.v1";

// Native rows are created PENDING at v1. decide_approval is the only
// transition to APPROVED (v2); neither the project nor its version is the CAS.
fn own_decision(a: &StepUpApprovalRow, by: &StepUpActorBinding, factor: &str) -> bool {
    a.approved_by.as_ref() == Some(by)
        && a.approver_subject_id.as_deref() == Some(by.subject_id.as_str())
        && a.approver_factor_id.as_deref() == Some(factor)
        && a.intent.actor.subject_id != by.subject_id
        && a.intent.target_id != by.subject_id
        && a.intent.action == STAGE
        && a.intent.actor.scope == by.scope
        && a.intent.actor.audience == by.audience
}

impl TransferRevocation {
    // Store the event alongside its originating decision in the MFA transaction.
    // Idempotent replays return before this point.
    fn with_event(mut self) -> R<Self> {
        self.event = Some(self.approval_revoked_event()?);
        Ok(self)
    }

    // Internal D2 projection of the committed ST-071 record. Replay uses
    // the same event ID and database timestamp. Never expose the intent.
    pub(crate) fn approval_revoked_event(&self) -> R<Value> {
        let StepUpIntentScope::Tenant { tenant_id } = &self.intent.actor.scope else {
            return Err(denied());
        };
        let id = &self.intent.target_id;
        if self.intent.action != REVOKE
            || self.intent.target_version != positive_u64(2)
            || self.version != 3
            || self.reason_code.is_empty()
            || self.reason_code.len() > 64
            || ![id, tenant_id, &self.event_id, &self.correlation_id]
                .iter()
                .all(|v| is_valid_opaque_id(v) && v.chars().count() <= 128)
        {
            return Err(denied());
        }
        let at = self.revoked_at.to_rfc3339_opts(SecondsFormat::AutoSi, true);
        Ok(json!({
            "event_id":self.event_id,"event_type":"ApprovalRevoked.v1","schema_version":1,
            "aggregate_id":id,"aggregate_version":self.version,"tenant_id":tenant_id,
            "resource_id":null,"correlation_id":self.correlation_id,"causation_id":null,
            "occurred_at":at,"recorded_at":at,"scope":{"kind":"TENANT","tenant_id":tenant_id},
            "payload":{"aggregate_id":id,"previous_state":"APPROVED","state":"REVOKED",
                "reason_code":self.reason_code}
        }))
    }
}

impl StepUpState {
    // Caller uses the same locked UOW, owner lookup and configured reviewer
    // as NativeStandardAssuranceCommand::Approve. Roll back on every error.
    pub(crate) fn transfer_revoke(
        state: &mut MfaState,
        owner: &VerifiedActor,
        reviewer: &VerifiedActor,
        executing: &VerifiedActor,
        uow: &IdentityUnitOfWork,
        clock: &DbUtc,
        trust: &dyn NativeStandardReviewTrust,
        request: &Value,
        phase: TransferRevoke<'_>,
    ) -> R<Value> {
        let by = context(state, executing, uow, clock)?;
        let tenant = executing.tenant_id().ok_or_else(denied)?;
        checked(trust.ensure_current(owner, reviewer, uow, clock))?;
        if actor_binding(reviewer, uow, clock, tenant)? != by {
            return Err(denied());
        }
        let field = |path: &str| {
            request
                .pointer(path)
                .and_then(Value::as_str)
                .filter(|v| is_valid_opaque_id(v) && v.chars().count() <= 128)
                .ok_or_else(denied)
        };
        let id = field("/input/approval_id")?;
        let reason = field("/input/reason_code")?;
        let key = field("/idempotency_key")?;
        let mut expected = json!({"request_id":field("/request_id")?,
            "scope":{"kind":"TENANT","tenant_id":tenant},
            "input":{"approval_id":id,"reason_code":reason},
            "expected_version":2,"idempotency_key":key});
        let proof = if matches!(&phase, TransferRevoke::Apply { .. }) {
            let p = field("/security_references/proof_id")?;
            expected["security_references"] = json!({"proof_id":p});
            Some(p)
        } else {
            None
        };
        if request != &expected
            || reason.len() > 64
            || !reason
                .bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
        {
            return Err(ManagementError::invalid_request(
                "INVALID_TRANSFER_REVOCATION",
            ));
        }
        let a = state.step_up.approvals.get(id).ok_or_else(denied)?;
        let factor = trust.reviewer_factor_id();
        if a.intent.actor != actor_binding(owner, uow, clock, tenant)?
            || !own_decision(a, &by, factor)
        {
            return Err(denied());
        }
        let review = current(state, executing, clock, id, a)?;
        let now = clock.value();
        let until = review
            .expires
            .min(owner.not_after())
            .min(reviewer.not_after());
        let intent = checked(StepUpIntentBinding::new(
            by,
            REVOKE,
            id,
            positive_u64(2),
            &checked(serde_json::to_vec(&(key, reason, review.intent_id)))?,
        ))?;
        let slot = sha256_domain_hex(
            b"transfer-revoke-key",
            &checked(serde_json::to_vec(&(tenant, executing.subject_id(), key)))?,
        );
        let result = json!({"approval_id":id,"version":3,"state":"REVOKED"});
        if let Some(saved) = state.step_up.transfer_revocations.get(&slot) {
            if saved.intent == intent
                && a.state == StepUpApprovalStatus::Revoked
                && saved.version == 3
                && matches!(phase, TransferRevoke::Apply { .. })
            {
                return Ok(result);
            }
            return Err(ManagementError::version_conflict(
                "APPROVAL_REPLAY_CONFLICT",
            ));
        }
        if a.state != StepUpApprovalStatus::Approved {
            return Err(denied());
        }
        match phase {
            TransferRevoke::Confirm => {
                let c = checked(state.step_up.confirm_action(
                    executing,
                    intent.clone(),
                    until,
                    now,
                ))?;
                let challenge =
                    checked(state.step_up.begin(executing, &c.id, &intent, until, now))?;
                Ok(
                    json!({"intent_id":c.id,"challenge_id":challenge.id,"expires_at":challenge.expires_at,"next_action":"PROVE"}),
                )
            }
            TransferRevoke::Prove {
                challenge_id,
                credential,
            } => {
                let p = checked(state.step_up.issue_proof(
                    executing,
                    &intent,
                    &state.factors,
                    challenge_id,
                    factor,
                    credential,
                    until,
                    now,
                ))?;
                Ok(
                    json!({"proof_id":p.id,"intent_id":p.confirmation_id,"expires_at":p.expires_at,"next_action":"PROCEED"}),
                )
            }
            TransferRevoke::Apply {
                receipt,
                correlation_id,
            } => {
                if !is_valid_opaque_id(correlation_id) {
                    return Err(denied());
                }
                checked(state.step_up.bind_transfer_revocation(
                    &intent,
                    factor,
                    proof.ok_or_else(denied)?,
                    receipt,
                    now,
                ))?;
                state
                    .step_up
                    .approvals
                    .get_mut(id)
                    .ok_or_else(denied)?
                    .state = StepUpApprovalStatus::Revoked;
                state.step_up.transfer_revocations.insert(
                    slot,
                    TransferRevocation {
                        event: None,
                        intent,
                        event_id: receipt.into(),
                        correlation_id: correlation_id.into(),
                        reason_code: reason.into(),
                        version: 3,
                        revoked_at: now,
                    }.with_event()?,
                );
                Ok(result)
            }
        }
    }
}
