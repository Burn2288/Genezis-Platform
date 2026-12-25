//! ST-070/071. Caller checks scope, capability, current target and reviewer trust
//! under the MFA lock, and handles authorized receipt replay before applying.
use super::*;
use serde_json::{Value, json};

pub(crate) const APPROVE: &str = "CR-14.assurance.approve.v1";
pub(crate) const REVOKE: &str = "CR-14.assurance.approval.revoke.v1";

#[derive(Deserialize, Serialize)]
#[serde(untagged, deny_unknown_fields)]
pub(crate) enum Input {
    Decision {
        approval_id: String,
        intent_id: String,
        decision: Decision,
    },
    Revoke {
        approval_id: String,
        reason_code: String,
    },
}
#[derive(Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "UPPERCASE")]
pub(crate) enum Decision {
    Approve,
    Decline,
}

impl Input {
    fn target(&self) -> (&str, &str) {
        match self {
            Self::Decision { approval_id, .. } => (APPROVE, approval_id),
            Self::Revoke { approval_id, .. } => (REVOKE, approval_id),
        }
    }
    fn validate(
        &self,
        row: &ApprovalRecord,
        by: &ActorBinding,
        version: u64,
        now: DateTime<Utc>,
    ) -> MfaResult<()> {
        if row.id != self.target().1
            || row.approver_subject_id.as_ref() != Some(&by.subject_id)
            || row.intent.actor.subject_id == by.subject_id
            || row.intent.actor.audience != by.audience
        {
            return Err(MfaError::Denied);
        }
        alive(row.expires_at, now)?;
        match (self, row.state, version) {
            (Self::Decision { intent_id, .. }, ApprovalStatus::Pending, 1) => valid_id(intent_id),
            (Self::Revoke { reason_code, .. }, ApprovalStatus::Pending, 1) => valid_id(reason_code),
            (Self::Revoke { reason_code, .. }, ApprovalStatus::Approved, 2)
                if row.approved_by.as_ref() == Some(by) =>
            {
                valid_id(reason_code)
            }
            _ => Err(MfaError::Conflict),
        }
    }
    pub(super) fn transition(
        &self,
        row: &mut ApprovalRecord,
        by: ActorBinding,
        factor_id: String,
        version: u64,
        expires: DateTime<Utc>,
        now: DateTime<Utc>,
    ) -> MfaResult<Value> {
        self.validate(row, &by, version, now)?;
        alive(expires, now)?;
        match self {
            Self::Decision { decision, .. } => {
                row.state = if *decision == Decision::Approve {
                    ApprovalStatus::Approved
                } else {
                    ApprovalStatus::Declined
                };
                row.approved_by = Some(by);
                row.approver_factor_id = Some(factor_id);
                row.decided_at = Some(now);
                row.expires_at = row.expires_at.min(expires);
                Ok(
                    json!({"reference_id":row.id,"state":row.state,"version":version+1,"expires_at":row.expires_at}),
                )
            }
            Self::Revoke { .. } => {
                row.state = ApprovalStatus::Revoked;
                Ok(json!({"approval_id":row.id,"state":"REVOKED","version":version+1}))
            }
        }
    }
}

impl StepUpState {
    // Rebuild for confirm, prove and final write. No second approval for a review.
    pub(crate) fn review_intent(
        &self,
        actor: &VerifiedActor,
        child: &str,
        input: &Input,
        version: u64,
        key: &str,
        now: DateTime<Utc>,
    ) -> MfaResult<IntentBinding> {
        actor.ensure_current(now)?;
        let by = ActorBinding::from_actor(actor)?;
        let (action, id) = input.target();
        if action != child {
            return Err(MfaError::InvalidInput);
        }
        valid_id(key)?;
        let row = self.approvals.get(id).ok_or(MfaError::NotFound)?;
        input.validate(row, &by, version, now)?;
        if let Input::Decision { intent_id, .. } = input {
            let proof = self
                .proofs
                .values()
                .find(|p| {
                    p.confirmation_id == *intent_id
                        && p.intent == row.intent
                        && p.issued_at == row.issued_at
                })
                .ok_or(MfaError::Denied)?;
            check_proof(proof, &row.intent, now)?;
        }
        let payload =
            serde_json::to_vec(&(input, key, &row.intent)).map_err(|_| MfaError::InvalidInput)?;
        IntentBinding::new(
            by,
            action,
            id,
            version
                .to_string()
                .parse()
                .map_err(|_| MfaError::InvalidInput)?,
            &payload,
        )
    }

    // Commit with receipt, audit/event and dependent-effect invalidation in caller's UOW.
    pub(crate) fn apply_review(
        &mut self,
        actor: &VerifiedActor,
        factors: &FactorState,
        child: &str,
        input: &Input,
        version: u64,
        key: &str,
        proof_id: &str,
        trusted_factor_id: &str,
        receipt: &str,
        now: DateTime<Utc>,
    ) -> MfaResult<Value> {
        let intent = self.review_intent(actor, child, input, version, key, now)?;
        let proof = self.proofs.get_mut(proof_id).ok_or(MfaError::Denied)?;
        check_proof(proof, &intent, now)?;
        let factor = factors.factor(trusted_factor_id).ok_or(MfaError::Denied)?;
        if proof.factor_id != trusted_factor_id
            || factor.status != FactorStatus::Active
            || factor.subject != actor.subject_id()
            || factor.audience != actor.audience()
        {
            return Err(MfaError::Denied);
        }
        let row = self
            .approvals
            .get_mut(input.target().1)
            .ok_or(MfaError::NotFound)?;
        let mut next = row.clone();
        let result = input.transition(
            &mut next,
            intent.actor,
            proof.factor_id.clone(),
            version,
            actor.not_after(),
            now,
        )?;
        bind_proof(proof, receipt, now)?;
        *row = next;
        Ok(result)
    }
}
