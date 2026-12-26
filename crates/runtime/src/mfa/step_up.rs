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
//! Actual S4 ee25fbca not_after() is consumed: proof/approval TTLs are capped
//! directly by current authenticated Session expiry. Any upstream_expires_at
//! argument can only narrow that cap (server admission data, never body authority).
//! No other owner file is edited by S2.
//! STANDARD/HIGH defer real provider/reviewer infrastructure and rare failures.
//! Component check note: at composition 64268586,
//! cargo test --locked --offline -p genezis-runtime --lib mfa::step_up::tests
//! exited101 BEFORE compilation: Cargo.lock needs update after Root's
//! chrono/serde manifest change. Chief owns lockfile; S2 did not alter it.
//! Root bbfcee48 corrected the lockfile. At published composition6d46290a,
//! the same locked command passed5/5 addressed tests (237 filtered out).
//! Approval now additionally retains approved_by session/epochs and factor ID.
//! S4 MUST recheck that approver's current stored Session/epochs/revocation
//! before consume; the snapshot is data, not current authority. Current factor
//! status is checked by S2. Use revoke_subject for recovery invalidation.
//! Only S5 performs the single necessary composed functional/PG/browser run.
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
    #[serde(default)]
    pub(crate) restricted_nomination_id:Option<String>,
    #[serde(default)]
    pub(crate) project_control_nomination_id:Option<String>,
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
    pub approved_by: Option<ActorBinding>,
    pub approver_factor_id: Option<String>,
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
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) transfer_revocations: BTreeMap<String, TransferRevocation>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct TransferRevocation {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event: Option<serde_json::Value>,
    pub intent: IntentBinding,
    pub event_id: String,
    pub correlation_id: String,
    pub reason_code: String,
    pub version: u64,
    #[serde(with = "utc_json")]
    pub revoked_at: DateTime<Utc>,
}

pub(crate) enum TransferRevoke<'a> {
    Confirm,
    Prove { challenge_id: &'a str, credential: &'a str },
    Apply { receipt: &'a str, correlation_id: &'a str },
}

use super::{
    factors::{ActorBinding as FactorActor, EnrollmentPurpose, FactorState, FactorStatus},
    shared::{MfaError, MfaResult, VerifiedActor},
};
use crate::identity::session::{AuthenticatedSession, SessionPurpose, SessionScopeKind};
use sha2::{Digest, Sha256};

pub(crate) const FIRST_OWNER_ACTION:&str="CR-01.binding.activate.v1";
impl ActorBinding {
    /// Metadata projection ONLY; ordinary from_actor and policy remain standard-only.
    pub(crate) fn project_restricted(actor:&VerifiedActor)->MfaResult<Self> {
        if !cfg!(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux")){return Err(MfaError::Denied);}
        Self::restricted_metadata(actor)
    }
    /// Metadata only, never actor provenance or authority. Genuine FIRST_OWNER
    /// creation additionally requires the sealed current independent-bootstrap
    /// source below. Its caller and native consumption retain current UOW checks.
    fn restricted_metadata(actor:&VerifiedActor)->MfaResult<Self> {
        if actor.purpose()!=SessionPurpose::BootstrapRestricted
            ||actor.scope_kind()!=SessionScopeKind::GlobalOwner
            ||actor.global_owner_id()!=Some(actor.subject_id())
            ||actor.bootstrap_nomination_id().is_none(){return Err(MfaError::Denied);}
        let epochs=actor.epochs();
        if epochs.identity!=epochs.privacy{return Err(MfaError::Denied);}
        Ok(Self{subject_id:actor.subject_id().into(),session_id:actor.session_id().into(),audience:actor.audience().into(),scope:IntentScope::GlobalOwner{owner_subject_id:actor.subject_id().into()},epochs:EpochBinding{identity:epochs.identity,session:epochs.session,membership:None,binding:epochs.binding}})
    }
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
    fn matches_actor(&self,actor:&VerifiedActor,now:DateTime<Utc>)->MfaResult<()> {
        actor.ensure_current(now)?;
        if let Some(nomination)=&self.restricted_nomination_id {
            if !matches!(self.action.as_str(),FIRST_OWNER_ACTION|"invitation.accept")
                ||actor.bootstrap_nomination_id()!=Some(nomination.as_str())
                ||self.actor!=ActorBinding::restricted_metadata(actor)? {return Err(MfaError::Denied);}
            Ok(())
        }else{self.actor.matches_actor(actor,now)}
    }
    pub(crate) fn first_owner(actor:&VerifiedActor,bound:&crate::identity::audience::BoundBootstrapSubject,project:&str,version:PositiveInteger,payload:&[u8],now:DateTime<Utc>)->MfaResult<Self> {
        actor.ensure_current(now)?;
        // WebApp application lineage is never an independent-bootstrap source.
        // Current constructors remain closed in audience.rs; no role/config flag
        // can mint this bound subject. Isolated provenance stays debug-only.
        let isolated=bound.subject().provenance()==crate::identity::audience::SourceProvenance::IsolatedNonProduction;
        if !bound.subject().audience().is_bootstrap()
            || (isolated && !cfg!(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux")))
            || bound.identity_epoch()!=&actor.epochs().identity {return Err(MfaError::Denied);}
        if bound.ensure_current(now).is_err()||bound.reserved_identity_id()!=actor.subject_id()
            ||bound.subject().audience().as_str()!=actor.audience()||bound.prospective_project_id()!=project
            ||actor.bootstrap_nomination_id()!=Some(bound.nomination_id()){return Err(MfaError::Denied);}
        let mut intent=Self::new(ActorBinding::restricted_metadata(actor)?,FIRST_OWNER_ACTION,project,version,payload)?;
        intent.restricted_nomination_id=Some(bound.nomination_id().into());Ok(intent)
    }
    pub(crate) fn invitation_accept(actor:&VerifiedActor,invitation:&crate::project_team::model::InvitationRecord,version:PositiveInteger,payload:&[u8],now:DateTime<Utc>)->MfaResult<Self> {
        use crate::project_team::model::InvitationStatus;
        actor.ensure_current(now)?;
        if invitation.status!=InvitationStatus::Invited||invitation.recipient_subject_id!=actor.subject_id()
            ||invitation.audience!=actor.audience()||now.timestamp()>=invitation.expires_at{return Err(MfaError::Denied);}
        if actor.purpose()==SessionPurpose::Standard{return Self::new(ActorBinding::from_actor(actor)?,"invitation.accept",&invitation.id,version,payload);}
        let mut intent=Self::new(ActorBinding::project_restricted(actor)?,"invitation.accept",&invitation.id,version,payload)?;
        intent.restricted_nomination_id=actor.bootstrap_nomination_id().map(str::to_owned);Ok(intent)
    }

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
            restricted_nomination_id:None,
            project_control_nomination_id:None,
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
/// ST-068. Server-only fields from the locked PENDING_ACCEPTANCE row.
/// Resolve stage_intent by the immutable intent_id, never from the approval
/// selector. At ST-067 its target is the resolved recipient, its version the
/// stage expected_version. The acceptance target is the new transfer ID.
pub(crate) struct PendingOwnerTransfer<'a> {
    pub(crate) id: &'a str,
    pub(crate) version: &'a PositiveInteger,
    pub(crate) tenant_id: &'a str,
    pub(crate) source_owner_id: &'a str,
    pub(crate) recipient_id: &'a str,
    pub(crate) source_ownership_epoch: &'a PositiveInteger,
    pub(crate) stage_intent: &'a IntentBinding,
    pub(crate) approval_id: &'a str,
    pub(crate) staged_at: DateTime<Utc>,
    pub(crate) expires_at: DateTime<Utc>,
}

impl StepUpState {
    /// After semantic replay lookup, resolve all three current sessions in the
    /// same UOW. Caller checks owner authority and independent reviewer policy,
    /// then commits the transfer CAS, proof binding, audit and receipt together.
    pub(crate) fn consume_owner_transfer_acceptance(
        &mut self,
        recipient: &VerifiedActor,
        owner: &VerifiedActor,
        reviewer: &VerifiedActor,
        current_ownership_epoch: &PositiveInteger,
        transfer: &PendingOwnerTransfer<'_>,
        acceptance: &IntentBinding,
        factors: &FactorState,
        proof_id: &str,
        receipt_id: &str,
        uow: &crate::identity::store::IdentityUnitOfWork,
        clock: &crate::identity::store::DbUtc,
    ) -> MfaResult<ProofConsumption> {
        if !uow.matches_binding(clock.binding())
            || [recipient, owner, reviewer]
                .iter()
                .any(|actor| !actor.matches_uow(uow))
        {
            return Err(MfaError::Denied);
        }
        let now = clock.value();
        acceptance.matches_actor(recipient, now)?;
        transfer.stage_intent.matches_actor(owner, now)?;
        reviewer.ensure_current(now)?;
        let by = ActorBinding::from_actor(reviewer)?;
        self.bind_transfer_acceptance(
            transfer,
            current_ownership_epoch,
            &by,
            acceptance,
            factors,
            proof_id,
            receipt_id,
            now,
        )
    }

    fn bind_transfer_acceptance(
        &mut self,
        transfer: &PendingOwnerTransfer<'_>,
        current_epoch: &PositiveInteger,
        reviewer: &ActorBinding,
        accept: &IntentBinding,
        factors: &FactorState,
        proof_id: &str,
        receipt_id: &str,
        now: DateTime<Utc>,
    ) -> MfaResult<ProofConsumption> {
        let stage = transfer.stage_intent;
        let recipient = &accept.actor;
        let owner = &stage.actor;
        valid_id(transfer.id)?;
        valid_id(transfer.tenant_id)?;
        valid_id(transfer.approval_id)?;
        valid_id(proof_id)?;
        alive(transfer.expires_at, now)?;
        if stage.action != "CR-12.owner.transfer.v1"
            || accept.action != "CR-12.owner.transfer.accept.v1"
            || [stage, accept].iter().any(|i| {
                i.restricted_nomination_id.is_some() || i.project_control_nomination_id.is_some()
            })
            || stage.target_id != transfer.recipient_id
            || recipient.subject_id != transfer.recipient_id
            || owner.subject_id != transfer.source_owner_id
            || current_epoch != transfer.source_ownership_epoch
            || owner.subject_id == recipient.subject_id
            || reviewer.subject_id == recipient.subject_id
            || owner.audience != recipient.audience
            || !matches!(&owner.scope, IntentScope::Tenant { tenant_id } if tenant_id == transfer.tenant_id)
            || recipient.scope != owner.scope
            || reviewer.scope != owner.scope
            || accept.target_id != transfer.id
            || &accept.target_version != transfer.version
        {
            return Err(MfaError::Denied);
        }
        let approval = self
            .approvals
            .get(transfer.approval_id)
            .ok_or(MfaError::Denied)?;
        check_approval(approval, stage, now)?;
        let decided = approval.decided_at.ok_or(MfaError::Denied)?;
        if approval.id != transfer.approval_id
            || approval.approved_by.as_ref() != Some(reviewer)
            || approval.expires_at > capped(approval.issued_at, 900, approval.expires_at)?
            || approval.issued_at > decided
            || decided > transfer.staged_at
            || transfer.expires_at > capped(transfer.staged_at, 900, approval.expires_at)?
        {
            return Err(MfaError::Denied);
        }
        let proof = self.proofs.get_mut(proof_id).ok_or(MfaError::Denied)?;
        check_proof(proof, accept, now)?;
        if proof.id != proof_id
            || proof.bound_at.is_some()
            || proof.mutation_receipt_id.is_some()
            || proof.issued_at < transfer.staged_at
            || proof.issued_at > now
            || proof.expires_at > capped(proof.issued_at, 120, proof.expires_at)?
        {
            return Err(MfaError::Denied);
        }
        let reviewer_factor = approval
            .approver_factor_id
            .as_deref()
            .ok_or(MfaError::Denied)?;
        for (id, actor) in [
            (reviewer_factor, reviewer),
            (proof.factor_id.as_str(), recipient),
        ] {
            let factor = factors.factor(id).ok_or(MfaError::Denied)?;
            if factor.id != id
                || factor.status != FactorStatus::Active
                || factor.subject != actor.subject_id
                || factor.audience != actor.audience
            {
                return Err(MfaError::Denied);
            }
        }
        bind_proof(proof, receipt_id, now)?;
        Ok(ProofConsumption {
            proof_id: proof_id.into(),
            approval_id: Some(transfer.approval_id.into()),
            mutation_receipt_id: receipt_id.into(),
            intent: accept.clone(),
        })
    }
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
        intent.matches_actor(actor, now)?;
        let upstream_expires_at = upstream_expires_at.min(actor.not_after());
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
        current.matches_actor(actor, now)?;
        let c = self
            .confirmations
            .get(confirmation_id)
            .ok_or(MfaError::NotFound)?;
        if c.intent != *current {
            return Err(MfaError::Conflict);
        }
        alive(c.expires_at, now)?;
        let expires_at = capped(
            now,
            300,
            upstream_expires_at.min(c.expires_at).min(actor.not_after()),
        )?;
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
        current.matches_actor(actor, now)?;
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
        let expires_at = capped(
            now,
            120,
            upstream_expires_at.min(c.expires_at).min(actor.not_after()),
        )?;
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
        current.matches_actor(actor, now)?;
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
            approved_by: None,
            approver_factor_id: None,
            state: ApprovalStatus::Pending,
            issued_at: now,
            expires_at: capped(
                now,
                900,
                upstream_expires_at
                    .min(actor.not_after())
                    .min(reviewer.not_after()),
            )?,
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
        let upstream_expires_at = upstream_expires_at.min(reviewer.not_after());
        alive(upstream_expires_at, now)?;
        let row = self.approvals.get(approval_id).ok_or(MfaError::NotFound)?;
        if reviewer_binding.matches_actor(reviewer,now).is_err() {
            let first_owner=row.intent.action==FIRST_OWNER_ACTION && row.intent.restricted_nomination_id.is_some();
            let scoped_control=row.intent.project_control_nomination_id.as_deref()==reviewer.bootstrap_nomination_id()
                && row.intent.project_control_nomination_id.is_some()
                && matches!(row.intent.action.as_str(),FIRST_OWNER_ACTION|"capability.delegate"|"invitation.accept"|"binding.manage");
            if !(first_owner||scoped_control)||*reviewer_binding!=ActorBinding::project_restricted(reviewer)? {return Err(MfaError::Denied);}
        }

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
        row.approved_by = Some(reviewer_binding.clone());
        row.approver_factor_id = Some(factor_id.into());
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
        current.matches_actor(actor, now)?;
        let row = self
            .proofs
            .get(proof_id.ok_or(MfaError::Denied)?)
            .ok_or(MfaError::Denied)?;
        check_proof(row, current, now)?;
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
        check_approval(a, current, now)?;
        let approving_factor = factors
            .factor(a.approver_factor_id.as_deref().ok_or(MfaError::Denied)?)
            .ok_or(MfaError::Denied)?;
        if approving_factor.status != FactorStatus::Active
            || Some(approving_factor.subject.as_str()) != a.approver_subject_id.as_deref()
            || approving_factor.audience != current.actor.audience
        {
            return Err(MfaError::Denied);
        }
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
        bind_proof(row, mutation_receipt_id, now)?;
        Ok(ProofConsumption {
            proof_id: proof_id.into(),
            approval_id: approval_id.map(str::to_owned),
            mutation_receipt_id: mutation_receipt_id.into(),
            intent: current.clone(),
        })
    }
    // ST-071 is reviewer step-up only. Never consume the owner's STAGE proof.
    pub(crate) fn bind_transfer_revocation(
        &mut self, intent: &IntentBinding, factor: &str, proof_id: &str,
        receipt: &str, now: DateTime<Utc>,
    ) -> MfaResult<()> {
        let proof = self.proofs.get_mut(proof_id).ok_or(MfaError::Denied)?;
        if intent.action != "CR-14.assurance.approval.revoke.v1"
            || proof.id != proof_id || proof.factor_id != factor
            || proof.issued_at > now || proof.bound_at.is_some() || proof.mutation_receipt_id.is_some()
        {
            return Err(MfaError::Denied);
        }
        check_proof(proof, intent, now)?;
        bind_proof(proof, receipt, now)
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
fn check_proof(row: &ProofRecord, current: &IntentBinding, now: DateTime<Utc>) -> MfaResult<()> {
    if row.state != ProofStatus::Active {
        return Err(MfaError::Consumed);
    }
    if row.intent != *current {
        return Err(MfaError::Conflict);
    }
    alive(row.expires_at, now)
}
fn check_approval(
    row: &ApprovalRecord,
    current: &IntentBinding,
    now: DateTime<Utc>,
) -> MfaResult<()> {
    if row.state != ApprovalStatus::Approved
        || row.intent != *current
        || row
            .approver_subject_id
            .as_deref()
            .filter(|id| *id != current.actor.subject_id)
            .is_none()
    {
        return Err(MfaError::Denied);
    }
    let by = row.approved_by.as_ref().ok_or(MfaError::Denied)?;
    if Some(by.subject_id.as_str()) != row.approver_subject_id.as_deref()
        || by.audience != current.actor.audience
        || row.approver_factor_id.is_none()
    {
        return Err(MfaError::Denied);
    }
    alive(row.expires_at, now)
}
fn bind_proof(row: &mut ProofRecord, receipt: &str, now: DateTime<Utc>) -> MfaResult<()> {
    valid_id(receipt)?;
    if row.state != ProofStatus::Active {
        return Err(MfaError::Consumed);
    }
    alive(row.expires_at, now)?;
    row.state = ProofStatus::Bound;
    row.mutation_receipt_id = Some(receipt.into());
    row.bound_at = Some(now);
    Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;
    fn now() -> DateTime<Utc> {
        DateTime::<Utc>::from_timestamp(1_764_892_800, 0).unwrap()
    }
    fn intent() -> IntentBinding {
        IntentBinding::new(
            ActorBinding {
                subject_id: "alice".into(),
                session_id: "alice-session".into(),
                audience: "isolated-demo".into(),
                scope: IntentScope::GlobalOwner {
                    owner_subject_id: "alice".into(),
                },
                epochs: EpochBinding {
                    identity: "1".parse().unwrap(),
                    session: "1".parse().unwrap(),
                    membership: None,
                    binding: None,
                },
            },
            "demo.sensitive.update",
            "test-record",
            "1".parse().unwrap(),
            b"value-a",
        )
        .unwrap()
    }
    fn proof() -> ProofRecord {
        ProofRecord {
            id: "proof-1".into(),
            challenge_id: "challenge-1".into(),
            confirmation_id: "confirmation-1".into(),
            factor_id: "factor-1".into(),
            intent: intent(),
            state: ProofStatus::Active,
            issued_at: now(),
            expires_at: capped(now(), 120, now() + chrono::Duration::seconds(1200)).unwrap(),
            mutation_receipt_id: None,
            bound_at: None,
        }
    }
    fn approval() -> ApprovalRecord {
        ApprovalRecord {
            id: "approval-1".into(),
            intent: intent(),
            approver_subject_id: Some("bob".into()),
            approved_by: Some(ActorBinding {
                subject_id: "bob".into(),
                session_id: "bob-session".into(),
                audience: "isolated-demo".into(),
                scope: IntentScope::GlobalOwner {
                    owner_subject_id: "bob".into(),
                },
                epochs: intent().actor.epochs,
            }),
            approver_factor_id: Some("bob-factor".into()),
            state: ApprovalStatus::Approved,
            issued_at: now(),
            expires_at: capped(now(), 900, now() + chrono::Duration::seconds(1200)).unwrap(),
            decided_at: Some(now()),
        }
    }
    #[test]
    fn transfer_acceptance_requires_original_approval_and_fresh_recipient_proof() {
        let mut stage = intent();
        stage.action = "CR-12.owner.transfer.v1".into();
        stage.target_id = "carol".into();
        stage.actor.scope = IntentScope::Tenant {
            tenant_id: "club".into(),
        };
        let mut accept = stage.clone();
        accept.action = "CR-12.owner.transfer.accept.v1".into();
        accept.actor.subject_id = "carol".into();
        accept.actor.session_id = "carol-session".into();
        accept.target_id = "transfer-1".into();
        accept.payload_digest = [5; 32];
        let mut a = approval();
        a.intent = stage.clone();
        let mut reviewer = a.approved_by.clone().unwrap();
        reviewer.scope = stage.actor.scope.clone();
        a.approved_by = Some(reviewer.clone());
        let mut factors = FactorState::default();
        let mut enroll = |actor: &ActorBinding| {
            let who = actor.factor_actor().unwrap();
            let witness = stage.actor.factor_actor().unwrap();
            let permit = factors
                .issue_first(&who, &witness, "fixture", 1000, 100)
                .unwrap();
            let start = factors.begin(&who, &permit, None, 101).unwrap();
            factors
                .complete(
                    &who,
                    &start.enrollment_id,
                    &start.challenge,
                    "synthetic-possession-key-one",
                    None,
                    102,
                )
                .unwrap()
        };
        a.approver_factor_id = Some(enroll(&reviewer));
        let mut p = proof();
        p.factor_id = enroll(&accept.actor);
        p.intent = accept.clone();
        let epoch = "2".parse().unwrap();
        let version = accept.target_version.clone();
        let transfer = PendingOwnerTransfer {
            id: "transfer-1",
            version: &version,
            tenant_id: "club",
            source_owner_id: "alice",
            recipient_id: "carol",
            source_ownership_epoch: &epoch,
            stage_intent: &stage,
            approval_id: "approval-1",
            staged_at: now(),
            expires_at: a.expires_at,
        };
        let mut state = StepUpState::default();
        state.approvals.insert(a.id.clone(), a);
        state.proofs.insert(p.id.clone(), p);
        let consume =
            |s: &mut StepUpState, i: &IntentBinding, by: &ActorBinding, e: &PositiveInteger, t| {
                s.bind_transfer_acceptance(&transfer, e, by, i, &factors, "proof-1", "receipt-1", t)
            };
        let mut wrong = accept.clone();
        wrong.payload_digest[0] ^= 1;
        assert!(consume(&mut state, &wrong, &reviewer, &epoch, now()).is_err());
        assert!(consume(&mut state, &accept, &reviewer, &version, now()).is_err());
        let mut other = reviewer.clone();
        other.epochs.session = epoch.clone();
        assert!(consume(&mut state, &accept, &other, &epoch, now()).is_err());
        for change in 0..9 {
            let mut bad = state.clone();
            let a = bad.approvals.get_mut("approval-1").unwrap();
            let p = bad.proofs.get_mut("proof-1").unwrap();
            match change {
                0 => a.intent.payload_digest[0] ^= 1,
                1 => a.state = ApprovalStatus::Revoked,
                2 => a.expires_at = now(),
                3 => p.intent = stage.clone(),
                4 => p.issued_at -= chrono::Duration::seconds(1),
                5 => p.expires_at = now(),
                6 => p.intent.target_version = epoch.clone(),
                7 => {
                    p.intent.actor.scope = IntentScope::Tenant {
                        tenant_id: "other".into(),
                    }
                }
                _ => {
                    a.approved_by = Some(accept.actor.clone());
                    a.approver_subject_id = Some(accept.actor.subject_id.clone());
                    a.approver_factor_id = Some(p.factor_id.clone());
                    assert!(consume(&mut bad, &accept, &accept.actor, &epoch, now()).is_err());
                    continue;
                }
            }
            assert!(consume(&mut bad, &accept, &reviewer, &epoch, now()).is_err());
            assert_eq!(bad.proofs["proof-1"].state, ProofStatus::Active);
        }
        let receipt = consume(&mut state, &accept, &reviewer, &epoch, now()).unwrap();
        assert_eq!(receipt.intent, accept);
        assert_eq!(receipt.approval_id.as_deref(), Some("approval-1"));
        assert_eq!(state.proofs["proof-1"].state, ProofStatus::Bound);
        assert!(consume(&mut state, &accept, &reviewer, &epoch, now()).is_err());
    }

    #[test]
    fn exact_proof_binding_and_single_consumption() {
        let mut p = proof();
        check_proof(&p, &intent(), now()).unwrap();
        let mut different = intent();
        different.payload_digest = [7; 32];
        assert_eq!(check_proof(&p, &different, now()), Err(MfaError::Conflict));
        different = intent();
        different.actor.session_id = "different-session".into();
        assert_eq!(check_proof(&p, &different, now()), Err(MfaError::Conflict));
        bind_proof(&mut p, "planned-sql-receipt", now()).unwrap();
        assert_eq!(p.state, ProofStatus::Bound);
        assert_eq!(
            p.mutation_receipt_id.as_deref(),
            Some("planned-sql-receipt")
        );
        assert_eq!(check_proof(&p, &intent(), now()), Err(MfaError::Consumed));
        assert_eq!(
            bind_proof(&mut p, "other-receipt", now()),
            Err(MfaError::Consumed)
        );
    }
    #[test]
    fn independent_approval_requires_exact_intent_and_no_self_approval() {
        StepUpState::reviewer_is_independent("alice", "demo", "bob", "demo").unwrap();
        assert_eq!(
            StepUpState::reviewer_is_independent("alice", "demo", "alice", "demo"),
            Err(MfaError::Denied)
        );
        let mut a = approval();
        check_approval(&a, &intent(), now()).unwrap();
        a.approver_subject_id = Some("alice".into());
        assert_eq!(check_approval(&a, &intent(), now()), Err(MfaError::Denied));
        a.approver_subject_id = None;
        assert_eq!(check_approval(&a, &intent(), now()), Err(MfaError::Denied));
        a = approval();
        a.state = ApprovalStatus::Pending;
        assert_eq!(check_approval(&a, &intent(), now()), Err(MfaError::Denied));
    }
    #[test]
    fn proof_and_approval_ttls_are_capped_by_parent_and_equality_expires() {
        assert_eq!(proof().expires_at - now(), chrono::Duration::seconds(120));
        assert_eq!(
            approval().expires_at - now(),
            chrono::Duration::seconds(900)
        );
        assert_eq!(
            capped(now(), 120, now() + chrono::Duration::seconds(30)).unwrap(),
            now() + chrono::Duration::seconds(30)
        );
        assert_eq!(
            check_proof(&proof(), &intent(), proof().expires_at),
            Err(MfaError::Expired)
        );
        assert_eq!(
            check_approval(&approval(), &intent(), approval().expires_at),
            Err(MfaError::Expired)
        );
    }
    #[test]
    fn recovery_revocation_denies_prior_proof_and_reviewer_approval() {
        let mut state = StepUpState::default();
        state.proofs.insert("proof-1".into(), proof());
        state.approvals.insert("approval-1".into(), approval());
        state.revoke_subject("bob");
        assert_eq!(state.approvals["approval-1"].state, ApprovalStatus::Revoked);
        state.revoke_subject("alice");
        assert_eq!(state.proofs["proof-1"].state, ProofStatus::Revoked);
        assert_eq!(
            check_proof(&state.proofs["proof-1"], &intent(), now()),
            Err(MfaError::Consumed)
        );
    }
    #[test]
    fn durable_data_roundtrip_preserves_exact_version_and_time() {
        let mut state = StepUpState::default();
        let mut p = proof();
        p.intent.target_version = "1e100".parse().unwrap();
        p.issued_at += chrono::Duration::nanoseconds(1);
        state.proofs.insert(p.id.clone(), p.clone());
        let text = serde_json::to_string(&state).unwrap();
        let decoded: StepUpState = serde_json::from_str(&text).unwrap();
        assert_eq!(decoded.proofs["proof-1"].intent, p.intent);
        assert_eq!(decoded.proofs["proof-1"].issued_at, p.issued_at);
    }
}
