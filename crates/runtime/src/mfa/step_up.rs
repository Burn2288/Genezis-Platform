//! DEV11 FUNCTIONAL_TEST step-up and approval state, edited personally by S2.
//! Early shared API checkpoint: StepUpState (empty by default), IntentBinding,
//! ActorBinding/EpochBinding, ProofRecord/ProofStatus and ApprovalRecord/ApprovalStatus.
//! These serialized records are storage DATA, never authenticated context. S4 must
//! load them from its trusted store, use existing authenticated Identity/Session,
//! and commit proof binding and the actual sensitive mutation in ONE existing UOW.
//! No production adapter, SQL/COMMIT or external operation is implemented here.
//! Actual peers consumed: S1 factors 0ba57f47, S4 shared 2d46b559.
//! S4 builds ActorBinding via from_session with the same current authenticated
//! Session/VerifiedActor, supplies its actual current parent expiry and fixed
//! reviewer policy. These metadata/expiry values must never be taken from body.
//! Sensitive consumption ALWAYS requires approval; no boolean waiver exists.
//! Shared MfaIntent is selector data; S4 uses IntentBinding::new to hash actual
//! mutation payload and bind scope/current epochs before issue/verify/consume.
//! Actual shared actor update consumed: S4 64936933 (purpose, scope, epochs,
//! ensure_current). Sensitive methods compare ALL current actor binding fields.
//! S4 requested small additive getter: VerifiedActor::not_after()->MfaTime, so
//! proof/approval caps can be derived directly without a separately supplied cap.
//! Until published, upstream_expires_at MUST come from current Session store,
//! never request JSON. No other owner file is edited by S2.
//! STANDARD/HIGH defer real provider/reviewer infrastructure and rare failures.
use chrono::{DateTime, Utc};
use genezis_contracts::PositiveInteger;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod positive_json {
    use super::*;
    use serde_json::value::RawValue;
    pub fn serialize<S: serde::Serializer>(v: &PositiveInteger, s: S) -> Result<S::Ok, S::Error> {
        RawValue::from_string(v.to_string())
            .map_err(serde::ser::Error::custom)?
            .serialize(s)
    }
    pub fn deserialize<'de, D: serde::Deserializer<'de>>(
        d: D,
    ) -> Result<PositiveInteger, D::Error> {
        let raw = Box::<RawValue>::deserialize(d)?;
        raw.get().parse().map_err(serde::de::Error::custom)
    }
}
mod optional_positive_json {
    use super::*;
    use serde_json::value::RawValue;
    pub fn serialize<S: serde::Serializer>(
        v: &Option<PositiveInteger>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        match v {
            Some(v) => positive_json::serialize(v, s),
            None => s.serialize_none(),
        }
    }
    pub fn deserialize<'de, D: serde::Deserializer<'de>>(
        d: D,
    ) -> Result<Option<PositiveInteger>, D::Error> {
        let raw = Option::<Box<RawValue>>::deserialize(d)?;
        raw.map(|r| r.get().parse().map_err(serde::de::Error::custom))
            .transpose()
    }
}
mod utc_json {
    use super::*;
    pub fn serialize<S: serde::Serializer>(v: &DateTime<Utc>, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&v.to_rfc3339_opts(chrono::SecondsFormat::Nanos, true))
    }
    pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<DateTime<Utc>, D::Error> {
        let v = String::deserialize(d)?;
        if !v.ends_with('Z') {
            return Err(serde::de::Error::custom("UTC Z required"));
        }
        DateTime::parse_from_rfc3339(&v)
            .map(|t| t.with_timezone(&Utc))
            .map_err(serde::de::Error::custom)
    }
}
mod optional_utc_json {
    use super::*;
    pub fn serialize<S: serde::Serializer>(
        v: &Option<DateTime<Utc>>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        match v {
            Some(t) => utc_json::serialize(t, s),
            None => s.serialize_none(),
        }
    }
    pub fn deserialize<'de, D: serde::Deserializer<'de>>(
        d: D,
    ) -> Result<Option<DateTime<Utc>>, D::Error> {
        let v = Option::<String>::deserialize(d)?;
        v.map(|v| {
            if !v.ends_with('Z') {
                return Err(serde::de::Error::custom("UTC Z required"));
            }
            DateTime::parse_from_rfc3339(&v)
                .map(|t| t.with_timezone(&Utc))
                .map_err(serde::de::Error::custom)
        })
        .transpose()
    }
}

/// Canonical scope metadata; it never grants authority by itself.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", deny_unknown_fields)]
pub enum IntentScope {
    Tenant { tenant_id: String },
    GlobalOwner { owner_subject_id: String },
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct EpochBinding {
    #[serde(with = "positive_json")]
    pub identity: PositiveInteger,
    #[serde(with = "positive_json")]
    pub session: PositiveInteger,
    #[serde(with = "optional_positive_json")]
    pub membership: Option<PositiveInteger>,
    #[serde(with = "optional_positive_json")]
    pub binding: Option<PositiveInteger>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ActorBinding {
    pub subject_id: String,
    pub session_id: String,
    pub audience: String,
    pub scope: IntentScope,
    pub epochs: EpochBinding,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct IntentBinding {
    pub actor: ActorBinding,
    pub action: String,
    pub target_id: String,
    #[serde(with = "positive_json")]
    pub target_version: PositiveInteger,
    pub payload_digest: [u8; 32],
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ProofStatus {
    Active,
    Bound,
    Expired,
    Revoked,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ApprovalStatus {
    Pending,
    Approved,
    Declined,
    Expired,
    Revoked,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActionConfirmation {
    pub id: String,
    pub intent: IntentBinding,
    #[serde(with = "utc_json")]
    pub confirmed_at: DateTime<Utc>,
    #[serde(with = "utc_json")]
    pub expires_at: DateTime<Utc>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StepUpChallenge {
    pub id: String,
    pub confirmation_id: String,
    pub intent: IntentBinding,
    #[serde(with = "utc_json")]
    pub issued_at: DateTime<Utc>,
    #[serde(with = "utc_json")]
    pub expires_at: DateTime<Utc>,
    pub consumed: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProofRecord {
    pub id: String,
    pub challenge_id: String,
    pub confirmation_id: String,
    pub factor_id: String,
    pub intent: IntentBinding,
    pub state: ProofStatus,
    #[serde(with = "utc_json")]
    pub issued_at: DateTime<Utc>,
    #[serde(with = "utc_json")]
    pub expires_at: DateTime<Utc>,
    pub mutation_receipt_id: Option<String>,
    #[serde(with = "optional_utc_json")]
    pub bound_at: Option<DateTime<Utc>>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApprovalRecord {
    pub id: String,
    pub intent: IntentBinding,
    pub approver_subject_id: Option<String>,
    pub state: ApprovalStatus,
    #[serde(with = "utc_json")]
    pub issued_at: DateTime<Utc>,
    #[serde(with = "utc_json")]
    pub expires_at: DateTime<Utc>,
    #[serde(with = "optional_utc_json")]
    pub decided_at: Option<DateTime<Utc>>,
}
/// S4 mutates a transaction-local copy; persistence and the target mutation are atomic.
#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StepUpState {
    pub confirmations: BTreeMap<String, ActionConfirmation>,
    pub challenges: BTreeMap<String, StepUpChallenge>,
    pub proofs: BTreeMap<String, ProofRecord>,
    pub approvals: BTreeMap<String, ApprovalRecord>,
}

use super::{
    factors::{ActorBinding as FactorActor, EnrollmentPurpose, FactorState, FactorStatus},
    shared::{MfaError, MfaResult, VerifiedActor},
};
use crate::identity::session::{AuthenticatedSession, SessionPurpose, SessionScopeKind};
use sha2::{Digest, Sha256};

impl ActorBinding {
    pub(crate) fn from_actor(actor: &VerifiedActor) -> MfaResult<Self> {
        if actor.purpose() != SessionPurpose::Standard {
            return Err(MfaError::Denied);
        }
        let scope = match actor.scope_kind() {
            SessionScopeKind::Tenant => IntentScope::Tenant {
                tenant_id: actor.tenant_id().ok_or(MfaError::Denied)?.into(),
            },
            SessionScopeKind::GlobalOwner => IntentScope::GlobalOwner {
                owner_subject_id: actor.global_owner_id().ok_or(MfaError::Denied)?.into(),
            },
        };
        let epochs = actor.epochs();
        if epochs.identity != epochs.privacy {
            return Err(MfaError::Denied);
        }
        Ok(Self {
            subject_id: actor.subject_id().into(),
            session_id: actor.session_id().into(),
            audience: actor.audience().into(),
            scope,
            epochs: EpochBinding {
                identity: epochs.identity,
                session: epochs.session,
                membership: None,
                binding: epochs.binding,
            },
        })
    }
    /// Both handles come from S4's current authenticated Session/UOW, not HTTP DTOs.
    pub(crate) fn from_session(
        actor: &VerifiedActor,
        session: &AuthenticatedSession,
    ) -> MfaResult<Self> {
        if actor.subject_id() != session.subject_id().as_str()
            || actor.session_id() != session.session_id().as_str()
            || actor.audience() != session.audience()
            || session.purpose() != SessionPurpose::Standard
        {
            return Err(MfaError::Denied);
        }
        let scope = match session.scope_kind() {
            SessionScopeKind::Tenant => IntentScope::Tenant {
                tenant_id: session.tenant_id().ok_or(MfaError::Denied)?.as_str().into(),
            },
            SessionScopeKind::GlobalOwner => IntentScope::GlobalOwner {
                owner_subject_id: session
                    .global_owner_id()
                    .ok_or(MfaError::Denied)?
                    .as_str()
                    .into(),
            },
        };
        let epochs = session.epochs();
        if epochs.identity != epochs.privacy {
            return Err(MfaError::Denied);
        }
        Ok(Self {
            subject_id: actor.subject_id().into(),
            session_id: actor.session_id().into(),
            audience: actor.audience().into(),
            scope,
            epochs: EpochBinding {
                identity: epochs.identity,
                session: epochs.session,
                membership: None,
                binding: epochs.binding,
            },
        })
    }
    fn matches_actor(&self, actor: &VerifiedActor, now: DateTime<Utc>) -> MfaResult<()> {
        actor.ensure_current(now)?;
        if self != &Self::from_actor(actor)? {
            return Err(MfaError::Denied);
        }
        Ok(())
    }
    fn factor_actor(&self) -> MfaResult<FactorActor> {
        let epoch = crate::identity::principal::positive_to_pg_i64(&self.epochs.identity)
            .map_err(|_| MfaError::InvalidInput)?;
        FactorActor::new(
            &self.subject_id,
            &self.session_id,
            &self.audience,
            epoch as u64,
            EnrollmentPurpose::Standard,
        )
        .map_err(|_| MfaError::Denied)
    }
}
impl IntentBinding {
    /// S4 constructs this from current actor/target and the actual mutation bytes.
    /// Payload digest is computed here, never trusted from a body 'verified' flag.
    pub(crate) fn new(
        actor: ActorBinding,
        action: &str,
        target_id: &str,
        target_version: PositiveInteger,
        payload: &[u8],
    ) -> MfaResult<Self> {
        valid_id(action)?;
        valid_id(target_id)?;
        let mut h = Sha256::new();
        h.update(b"DEV11_ACTION_PAYLOAD_V1\0");
        h.update(payload);
        Ok(Self {
            actor,
            action: action.into(),
            target_id: target_id.into(),
            target_version,
            payload_digest: h.finalize().into(),
        })
    }
}
/// A planned LOCAL_MUTATION binding. It is not a commit receipt or permission.
/// S4 must persist the state/target/audit/receipt in one UOW, or publish none.
#[derive(Clone, Debug)]
pub(crate) struct ProofConsumption {
    pub(crate) proof_id: String,
    pub(crate) approval_id: Option<String>,
    pub(crate) mutation_receipt_id: String,
    pub(crate) intent: IntentBinding,
}
impl StepUpState {
    fn reviewer_is_independent(
        subject: &str,
        audience: &str,
        reviewer: &str,
        reviewer_audience: &str,
    ) -> MfaResult<()> {
        if subject == reviewer || audience != reviewer_audience {
            Err(MfaError::Denied)
        } else {
            Ok(())
        }
    }
    /// Explicit action confirmation records intent only, not stronger authority.
    pub(crate) fn confirm_action(
        &mut self,
        actor: &VerifiedActor,
        intent: IntentBinding,
        upstream_expires_at: DateTime<Utc>,
        now: DateTime<Utc>,
    ) -> MfaResult<ActionConfirmation> {
        intent.actor.matches_actor(actor, now)?;
        alive(upstream_expires_at, now)?;
        let row = ActionConfirmation {
            id: fresh("confirm")?,
            intent,
            confirmed_at: now,
            expires_at: upstream_expires_at,
        };
        self.confirmations.insert(row.id.clone(), row.clone());
        Ok(row)
    }
    pub(crate) fn begin(
        &mut self,
        actor: &VerifiedActor,
        confirmation_id: &str,
        current: &IntentBinding,
        upstream_expires_at: DateTime<Utc>,
        now: DateTime<Utc>,
    ) -> MfaResult<StepUpChallenge> {
        current.actor.matches_actor(actor, now)?;
        let c = self
            .confirmations
            .get(confirmation_id)
            .ok_or(MfaError::NotFound)?;
        if c.intent != *current {
            return Err(MfaError::Conflict);
        }
        alive(c.expires_at, now)?;
        let expires_at = capped(now, 300, upstream_expires_at.min(c.expires_at))?;
        let row = StepUpChallenge {
            id: fresh("step-challenge")?,
            confirmation_id: confirmation_id.into(),
            intent: current.clone(),
            issued_at: now,
            expires_at,
            consumed: false,
        };
        self.challenges.insert(row.id.clone(), row.clone());
        Ok(row)
    }
    /// S1 performs the actual current active-factor/possession check here.
    pub(crate) fn issue_proof(
        &mut self,
        actor: &VerifiedActor,
        current: &IntentBinding,
        factors: &FactorState,
        challenge_id: &str,
        factor_id: &str,
        credential: &str,
        upstream_expires_at: DateTime<Utc>,
        now: DateTime<Utc>,
    ) -> MfaResult<ProofRecord> {
        current.actor.matches_actor(actor, now)?;
        let c = self
            .challenges
            .get(challenge_id)
            .ok_or(MfaError::NotFound)?;
        if c.intent != *current {
            return Err(MfaError::Conflict);
        }
        if c.consumed {
            return Err(MfaError::Consumed);
        }
        alive(c.expires_at, now)?;
        factors
            .verify_credential(&current.actor.factor_actor()?, factor_id, credential)
            .map_err(|_| MfaError::Denied)?;
        let expires_at = capped(now, 120, upstream_expires_at.min(c.expires_at))?;
        let row = ProofRecord {
            id: fresh("step-proof")?,
            challenge_id: challenge_id.into(),
            confirmation_id: c.confirmation_id.clone(),
            factor_id: factor_id.into(),
            intent: current.clone(),
            state: ProofStatus::Active,
            issued_at: now,
            expires_at,
            mutation_receipt_id: None,
            bound_at: None,
        };
        self.challenges
            .get_mut(challenge_id)
            .expect("checked challenge")
            .consumed = true;
        self.proofs.insert(row.id.clone(), row.clone());
        Ok(row)
    }
    /// The assigned reviewer is a verified server-selected adapter actor. S4 must
    /// enforce its fixed test review policy, never accept a body review role.
    pub(crate) fn request_approval(
        &mut self,
        actor: &VerifiedActor,
        reviewer: &VerifiedActor,
        current: &IntentBinding,
        upstream_expires_at: DateTime<Utc>,
        now: DateTime<Utc>,
    ) -> MfaResult<ApprovalRecord> {
        current.actor.matches_actor(actor, now)?;
        reviewer.ensure_current(now)?;
        Self::reviewer_is_independent(
            actor.subject_id(),
            actor.audience(),
            reviewer.subject_id(),
            reviewer.audience(),
        )?;
        if actor.subject_id() == reviewer.subject_id() || actor.audience() != reviewer.audience() {
            return Err(MfaError::Denied);
        }
        let row = ApprovalRecord {
            id: fresh("approval")?,
            intent: current.clone(),
            approver_subject_id: Some(reviewer.subject_id().into()),
            state: ApprovalStatus::Pending,
            issued_at: now,
            expires_at: capped(now, 900, upstream_expires_at)?,
            decided_at: None,
        };
        self.approvals.insert(row.id.clone(), row.clone());
        Ok(row)
    }
    pub(crate) fn decide_approval(
        &mut self,
        reviewer: &VerifiedActor,
        reviewer_binding: &ActorBinding,
        factors: &FactorState,
        approval_id: &str,
        factor_id: &str,
        credential: &str,
        approve: bool,
        upstream_expires_at: DateTime<Utc>,
        now: DateTime<Utc>,
    ) -> MfaResult<ApprovalRecord> {
        reviewer_binding.matches_actor(reviewer, now)?;
        alive(upstream_expires_at, now)?;
        let row = self.approvals.get(approval_id).ok_or(MfaError::NotFound)?;
        if row.intent.actor.subject_id == reviewer.subject_id()
            || row.approver_subject_id.as_deref() != Some(reviewer.subject_id())
            || row.intent.actor.audience != reviewer.audience()
        {
            return Err(MfaError::Denied);
        }
        if row.state != ApprovalStatus::Pending {
            return Err(MfaError::Consumed);
        }
        alive(row.expires_at, now)?;
        factors
            .verify_credential(&reviewer_binding.factor_actor()?, factor_id, credential)
            .map_err(|_| MfaError::Denied)?;
        let row = self
            .approvals
            .get_mut(approval_id)
            .expect("checked approval");
        row.state = if approve {
            ApprovalStatus::Approved
        } else {
            ApprovalStatus::Declined
        };
        row.decided_at = Some(now);
        row.expires_at = row.expires_at.min(upstream_expires_at);
        Ok(row.clone())
    }
    /// S4 handles authorized semantic replay before this fresh-consumption call.
    /// Reusing BOUND proof for a new mutation/key is always DENIED/Consumed.
    pub(crate) fn verify_proof(
        &self,
        actor: &VerifiedActor,
        current: &IntentBinding,
        factors: &FactorState,
        proof_id: Option<&str>,
        approval_id: Option<&str>,
        now: DateTime<Utc>,
    ) -> MfaResult<()> {
        current.actor.matches_actor(actor, now)?;
        let row = self
            .proofs
            .get(proof_id.ok_or(MfaError::Denied)?)
            .ok_or(MfaError::Denied)?;
        if row.state != ProofStatus::Active {
            return Err(MfaError::Consumed);
        }
        if row.intent != *current {
            return Err(MfaError::Conflict);
        }
        alive(row.expires_at, now)?;
        let factor = factors.factor(&row.factor_id).ok_or(MfaError::Denied)?;
        if factor.status != FactorStatus::Active
            || factor.subject != current.actor.subject_id
            || factor.audience != current.actor.audience
        {
            return Err(MfaError::Denied);
        }
        let a = self
            .approvals
            .get(approval_id.ok_or(MfaError::Denied)?)
            .ok_or(MfaError::Denied)?;
        if a.state != ApprovalStatus::Approved
            || a.intent != *current
            || a.approver_subject_id.as_deref() == Some(actor.subject_id())
        {
            return Err(MfaError::Denied);
        }
        alive(a.expires_at, now)?;

        Ok(())
    }
    pub(crate) fn consume_for_mutation(
        &mut self,
        actor: &VerifiedActor,
        current: &IntentBinding,
        factors: &FactorState,
        proof_id: Option<&str>,
        approval_id: Option<&str>,
        mutation_receipt_id: &str,
        now: DateTime<Utc>,
    ) -> MfaResult<ProofConsumption> {
        valid_id(mutation_receipt_id)?;
        self.verify_proof(actor, current, factors, proof_id, approval_id, now)?;
        let proof_id = proof_id.expect("verified present");
        let row = self.proofs.get_mut(proof_id).expect("verified record");
        row.state = ProofStatus::Bound;
        row.mutation_receipt_id = Some(mutation_receipt_id.into());
        row.bound_at = Some(now);
        Ok(ProofConsumption {
            proof_id: proof_id.into(),
            approval_id: approval_id.map(str::to_owned),
            mutation_receipt_id: mutation_receipt_id.into(),
            intent: current.clone(),
        })
    }
    pub(crate) fn revoke_subject(&mut self, subject_id: &str) {
        for p in self
            .proofs
            .values_mut()
            .filter(|p| p.intent.actor.subject_id == subject_id)
        {
            p.state = ProofStatus::Revoked;
        }
        for c in self
            .challenges
            .values_mut()
            .filter(|c| c.intent.actor.subject_id == subject_id)
        {
            c.consumed = true;
        }
        for a in self.approvals.values_mut().filter(|a| {
            a.intent.actor.subject_id == subject_id
                || a.approver_subject_id.as_deref() == Some(subject_id)
        }) {
            a.state = ApprovalStatus::Revoked;
        }
    }
}
fn alive(expiry: DateTime<Utc>, now: DateTime<Utc>) -> MfaResult<()> {
    if now >= expiry {
        Err(MfaError::Expired)
    } else {
        Ok(())
    }
}
fn capped(now: DateTime<Utc>, seconds: i64, parent: DateTime<Utc>) -> MfaResult<DateTime<Utc>> {
    let end = now
        .checked_add_signed(chrono::Duration::seconds(seconds))
        .ok_or(MfaError::InvalidInput)?
        .min(parent);
    alive(end, now)?;
    Ok(end)
}
fn valid_id(id: &str) -> MfaResult<()> {
    genezis_contracts::OpaqueId::try_from(id.to_owned())
        .map(|_| ())
        .map_err(|_| MfaError::InvalidInput)
}
fn fresh(prefix: &str) -> MfaResult<String> {
    let mut bytes = [0u8; 16];
    getrandom::getrandom(&mut bytes).map_err(|_| MfaError::StorageUnavailable)?;
    Ok(format!(
        "{prefix}-{}",
        bytes.iter().map(|b| format!("{b:02x}")).collect::<String>()
    ))
}
