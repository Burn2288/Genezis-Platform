//! S1 FUNCTIONAL_TEST factor domain, not a production authenticator.
//!
//! S4 seam: derive ActorBinding from its sealed VerifiedActor/current Session;
//! NEVER deserialize it from an HTTP identity/role field. `now` is authoritative
//! UTC seconds. Persist the whole changed FactorState in the existing owner UOW
//! with audit/CAS; failed operations must not publish the candidate state.
//! Actual shared S4 checkpoint2d46b559: map VerifiedActor getters subject_id(),
//! session_id(), audience() and the current loaded identity epoch into
//! ActorBinding::new(..., EnrollmentPurpose::Standard). First-factor admission
//! also supports a verified ordinary identity with zero factors plus explicit
//! independent reviewer in this isolated profile; it does not promote Session.
//! Map FactorError to shared MfaError at the owner service boundary.
//! S2 can call verify_credential for its actual challenge/intent flow. Additional
//! enrollment uses this module's private, session-bound, consumed-once proof.
//! S3 calls revoke_subject then issues recovery admission only after its approved
//! two-reviewer plan and actual Session revocation in the SAME S4 transaction.
//!
//! Synthetic adapter: registration echoes a random one-use challenge and stores
//! only a salted digest of a supplied synthetic possession credential. Subsequent
//! verification checks that credential. This is intentionally NOT WebAuthn/MFA
//! provider assurance; real provider ceremonies/hardening are STANDARD/HIGH work.
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) mod personal;
use genezis_contracts::OpaqueId;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fmt};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum FactorError {
    InvalidInput,
    Denied,
    Expired,
    Consumed,
    NotFound,
    Conflict,
    EntropyUnavailable,
}
type Result<T> = std::result::Result<T, FactorError>;
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum EnrollmentPurpose {
    BootstrapRestricted,
    Standard,
    RecoveryRestricted,
}
/// Data projection of S4's verified actor, not an authority producer.
#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
pub(crate) struct ActorBinding {
    pub(crate) subject: String,
    pub(crate) session: String,
    pub(crate) audience: String,
    pub(crate) identity_epoch: u64,
    pub(crate) purpose: EnrollmentPurpose,
}
impl ActorBinding {
    pub(crate) fn new(
        subject: &str,
        session: &str,
        audience: &str,
        identity_epoch: u64,
        purpose: EnrollmentPurpose,
    ) -> Result<Self> {
        id(subject)?;
        id(session)?;
        if audience.is_empty() || audience.chars().count() > 2048 || identity_epoch == 0 {
            return Err(FactorError::InvalidInput);
        }
        Ok(Self {
            subject: subject.into(),
            session: session.into(),
            audience: audience.into(),
            identity_epoch,
            purpose,
        })
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum FactorStatus {
    Active,
    Revoked,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum AdmissionStatus {
    Issued,
    Consumed,
    Revoked,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum EnrollmentStatus {
    Pending,
    Verified,
    Revoked,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum ChallengeStatus {
    Issued,
    Verified,
    Revoked,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum AdmissionKind {
    FirstFactor,
    Additional,
    InvitedFirstFactor,
    Recovery,
}

/// S4 re-resolves this parent from its own authenticated invitation/transfer port
/// before issue, begin and completion. This record itself grants no membership.
#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
pub(crate) struct InvitationBinding {
    pub(crate) parent_id: String,
    pub(crate) parent_version: u64,
    pub(crate) recipient: String,
    pub(crate) audience: String,
    pub(crate) tenant: String,
    pub(crate) issuer: String,
    pub(crate) expires_at: i64,
    pub(crate) active: bool,
}
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct FactorRecord {
    pub(crate) id: String,
    pub(crate) subject: String,
    pub(crate) audience: String,
    pub(crate) status: FactorStatus,
    credential_digest: [u8; 32],
}
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct AdmissionRecord {
    pub(crate) id: String,
    pub(crate) kind: AdmissionKind,
    pub(crate) actor: ActorBinding,
    pub(crate) source_id: String,
    pub(crate) reviewer_ids: Vec<String>,
    pub(crate) expires_at: i64,
    pub(crate) status: AdmissionStatus,
    pub(crate) enrollment_id: Option<String>,
    parent: Option<InvitationBinding>,
}
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct EnrollmentRecord {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ft_project: Option<String>,
    pub(crate) id: String,
    pub(crate) actor: ActorBinding,
    pub(crate) admission_id: String,
    pub(crate) challenge_id: String,
    pub(crate) expires_at: i64,
    pub(crate) status: EnrollmentStatus,
    pub(crate) factor_id: Option<String>,
}
#[derive(Clone, Serialize, Deserialize)]
struct ChallengeRecord {
    id: String,
    actor: ActorBinding,
    enrollment_id: String,
    expires_at: i64,
    status: ChallengeStatus,
    nonce_digest: [u8; 32],
}
#[derive(Clone, Serialize, Deserialize)]
struct ExistingProof {
    id: String,
    actor: ActorBinding,
    factor_id: String,
    expires_at: i64,
    consumed: bool,
}
/// Returned only to the same authenticated enrollment browser adapter.
pub(crate) struct EnrollmentStart {
    pub(crate) enrollment_id: String,
    pub(crate) challenge_id: String,
    pub(crate) challenge: String,
    pub(crate) expires_at: i64,
}
/// Domain data, persisted by S4; no capability/role/public-profile field exists.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct FactorState {
    admissions: BTreeMap<String, AdmissionRecord>,
    enrollments: BTreeMap<String, EnrollmentRecord>,
    challenges: BTreeMap<String, ChallengeRecord>,
    factors: BTreeMap<String, FactorRecord>,
    proofs: BTreeMap<String, ExistingProof>,
}
impl FactorState {
    pub(crate) fn active_count(&self, actor: &ActorBinding) -> usize {
        self.factors
            .values()
            .filter(|f| {
                f.subject == actor.subject
                    && f.audience == actor.audience
                    && f.status == FactorStatus::Active
            })
            .count()
    }
    pub(crate) fn factor(&self, id: &str) -> Option<&FactorRecord> {
        self.factors.get(id)
    }
    pub(crate) fn admission(&self, id: &str) -> Option<&AdmissionRecord> {
        self.admissions.get(id)
    }
    pub(crate) fn enrollment(&self, id: &str) -> Option<&EnrollmentRecord> {
        self.enrollments.get(id)
    }
    pub(crate) fn issue_first(
        &mut self,
        actor: &ActorBinding,
        reviewer: &ActorBinding,
        nomination_id: &str,
        nomination_expires_at: i64,
        now: i64,
    ) -> Result<String> {
        id(nomination_id)?;
        if actor.purpose == EnrollmentPurpose::RecoveryRestricted
            || actor.subject == reviewer.subject
            || actor.audience != reviewer.audience
            || self.active_count(actor) != 0
        {
            return Err(FactorError::Denied);
        }
        self.issue(
            actor,
            AdmissionKind::FirstFactor,
            nomination_id,
            vec![reviewer.subject.clone()],
            None,
            nomination_expires_at,
            now,
        )
    }
    pub(crate) fn issue_invited(
        &mut self,
        actor: &ActorBinding,
        parent: &InvitationBinding,
        now: i64,
    ) -> Result<String> {
        check_parent(actor, parent, now)?;
        if self.active_count(actor) != 0 {
            return Err(FactorError::Denied);
        }
        self.issue(
            actor,
            AdmissionKind::InvitedFirstFactor,
            &parent.parent_id,
            vec![],
            Some(parent.clone()),
            parent.expires_at,
            now,
        )
    }
    /// Existing active-factor possession creates a finite fresh proof ONLY for
    /// additional enrollment, tied to this subject/session/audience/epoch.
    pub(crate) fn prove_existing(
        &mut self,
        actor: &ActorBinding,
        factor_id: &str,
        credential: &str,
        now: i64,
    ) -> Result<String> {
        if actor.purpose != EnrollmentPurpose::Standard {
            return Err(FactorError::Denied);
        }
        self.verify_credential(actor, factor_id, credential)?;
        let proof_id = fresh("factor-proof")?;
        self.proofs.insert(
            proof_id.clone(),
            ExistingProof {
                id: proof_id.clone(),
                actor: actor.clone(),
                factor_id: factor_id.into(),
                expires_at: deadline(now, 120)?,
                consumed: false,
            },
        );
        Ok(proof_id)
    }
    pub(crate) fn issue_additional(
        &mut self,
        actor: &ActorBinding,
        proof_id: &str,
        now: i64,
    ) -> Result<String> {
        let proof = self.proofs.get(proof_id).ok_or(FactorError::NotFound)?;
        if proof.actor != *actor || proof.consumed || actor.purpose != EnrollmentPurpose::Standard {
            return Err(FactorError::Denied);
        }
        alive(proof.expires_at, now)?;
        if self
            .factors
            .get(&proof.factor_id)
            .is_none_or(|f| f.status != FactorStatus::Active)
        {
            return Err(FactorError::Denied);
        }
        let until = proof.expires_at;
        self.issue(
            actor,
            AdmissionKind::Additional,
            proof_id,
            vec![],
            None,
            until,
            now,
        )
    }
    /// Only after S3's real approved recovery plan + revocation of old Sessions.
    pub(crate) fn issue_recovery(
        &mut self,
        actor: &ActorBinding,
        authorization_id: &str,
        reviewers: [&ActorBinding; 2],
        expires_at: i64,
        now: i64,
    ) -> Result<String> {
        id(authorization_id)?;
        if actor.purpose != EnrollmentPurpose::RecoveryRestricted
            || self.active_count(actor) != 0
            || reviewers[0].subject == reviewers[1].subject
            || reviewers
                .iter()
                .any(|r| r.subject == actor.subject || r.audience != actor.audience)
        {
            return Err(FactorError::Denied);
        }
        self.issue(
            actor,
            AdmissionKind::Recovery,
            authorization_id,
            reviewers.iter().map(|r| r.subject.clone()).collect(),
            None,
            expires_at,
            now,
        )
    }
    fn issue(
        &mut self,
        actor: &ActorBinding,
        kind: AdmissionKind,
        source: &str,
        reviewers: Vec<String>,
        parent: Option<InvitationBinding>,
        parent_expiry: i64,
        now: i64,
    ) -> Result<String> {
        alive(parent_expiry, now)?;
        if self.admissions.values().any(|a| {
            a.kind == kind
                && a.source_id == source
                && a.actor.subject == actor.subject
                && a.status != AdmissionStatus::Revoked
        }) {
            return Err(FactorError::Conflict);
        }
        let admission_id = fresh("admission")?;
        self.admissions.insert(
            admission_id.clone(),
            AdmissionRecord {
                id: admission_id.clone(),
                kind,
                actor: actor.clone(),
                source_id: source.into(),
                reviewer_ids: reviewers,
                expires_at: deadline(now, 300)?.min(parent_expiry),
                status: AdmissionStatus::Issued,
                enrollment_id: None,
                parent,
            },
        );
        Ok(admission_id)
    }
    pub(crate) fn begin(
        &mut self,
        actor: &ActorBinding,
        admission_id: &str,
        current_parent: Option<&InvitationBinding>,
        now: i64,
    ) -> Result<EnrollmentStart> {
        let admission = self
            .admissions
            .get(admission_id)
            .ok_or(FactorError::NotFound)?;
        check_admission(actor, admission, current_parent, now)?;
        if admission.status != AdmissionStatus::Issued {
            return Err(FactorError::Consumed);
        }
        if admission.kind != AdmissionKind::Additional && self.active_count(actor) != 0 {
            return Err(FactorError::Denied);
        }
        if admission.kind == AdmissionKind::Additional {
            let proof = self
                .proofs
                .get(&admission.source_id)
                .ok_or(FactorError::Denied)?;
            alive(proof.expires_at, now)?;
            if proof.actor != *actor
                || proof.consumed
                || self
                    .factors
                    .get(&proof.factor_id)
                    .is_none_or(|f| f.status != FactorStatus::Active)
            {
                return Err(FactorError::Denied);
            }
        }
        let enrollment_id = fresh("enrollment")?;
        let challenge_id = fresh("challenge")?;
        let nonce = fresh("nonce")?;
        let expires_at = deadline(now, 300)?.min(admission.expires_at);
        let proof_id =
            (admission.kind == AdmissionKind::Additional).then(|| admission.source_id.clone());
        self.enrollments.insert(
            enrollment_id.clone(),
            EnrollmentRecord {
                ft_project: None,
                id: enrollment_id.clone(),
                actor: actor.clone(),
                admission_id: admission_id.into(),
                challenge_id: challenge_id.clone(),
                expires_at,
                status: EnrollmentStatus::Pending,
                factor_id: None,
            },
        );
        self.challenges.insert(
            challenge_id.clone(),
            ChallengeRecord {
                id: challenge_id.clone(),
                actor: actor.clone(),
                enrollment_id: enrollment_id.clone(),
                expires_at,
                status: ChallengeStatus::Issued,
                nonce_digest: digest(&challenge_id, &nonce),
            },
        );
        let a = self.admissions.get_mut(admission_id).unwrap();
        a.status = AdmissionStatus::Consumed;
        a.enrollment_id = Some(enrollment_id.clone());
        if let Some(proof) = proof_id {
            self.proofs.get_mut(&proof).unwrap().consumed = true;
        }
        Ok(EnrollmentStart {
            enrollment_id,
            challenge_id,
            challenge: nonce,
            expires_at,
        })
    }
    pub(crate) fn complete(
        &mut self,
        actor: &ActorBinding,
        enrollment_id: &str,
        challenge_response: &str,
        new_credential: &str,
        current_parent: Option<&InvitationBinding>,
        now: i64,
    ) -> Result<String> {
        let enrollment = self
            .enrollments
            .get(enrollment_id)
            .ok_or(FactorError::NotFound)?;
        if enrollment.actor != *actor || enrollment.status != EnrollmentStatus::Pending {
            return Err(FactorError::Denied);
        }
        alive(enrollment.expires_at, now)?;
        let admission = self
            .admissions
            .get(&enrollment.admission_id)
            .ok_or(FactorError::Denied)?;
        check_admission(actor, admission, current_parent, now)?;
        if admission.status != AdmissionStatus::Consumed
            || admission.enrollment_id.as_deref() != Some(enrollment_id)
        {
            return Err(FactorError::Denied);
        }
        let challenge = self
            .challenges
            .get(&enrollment.challenge_id)
            .ok_or(FactorError::Denied)?;
        if challenge.actor != *actor
            || challenge.enrollment_id != enrollment_id
            || challenge.status != ChallengeStatus::Issued
        {
            return Err(FactorError::Denied);
        }
        alive(challenge.expires_at, now)?;
        if !equal(
            &challenge.nonce_digest,
            &digest(&challenge.id, challenge_response),
        ) || new_credential.len() < 16
            || new_credential.len() > 256
        {
            return Err(FactorError::Denied);
        }
        if admission.kind != AdmissionKind::Additional && self.active_count(actor) != 0 {
            return Err(FactorError::Denied);
        }
        if admission.kind == AdmissionKind::Additional {
            let proof = self
                .proofs
                .get(&admission.source_id)
                .ok_or(FactorError::Denied)?;
            if !proof.consumed
                || proof.actor != *actor
                || self
                    .factors
                    .get(&proof.factor_id)
                    .is_none_or(|f| f.status != FactorStatus::Active)
            {
                return Err(FactorError::Denied);
            }
            alive(proof.expires_at, now)?;
        }
        let factor_id = fresh("factor")?;
        let challenge_id = enrollment.challenge_id.clone();
        self.factors.insert(
            factor_id.clone(),
            FactorRecord {
                id: factor_id.clone(),
                subject: actor.subject.clone(),
                audience: actor.audience.clone(),
                status: FactorStatus::Active,
                credential_digest: digest(&factor_id, new_credential),
            },
        );
        self.challenges.get_mut(&challenge_id).unwrap().status = ChallengeStatus::Verified;
        let row = self.enrollments.get_mut(enrollment_id).unwrap();
        row.status = EnrollmentStatus::Verified;
        row.factor_id = Some(factor_id.clone());
        Ok(factor_id)
    }
    /// Actual synthetic credential comparison; no caller 'verified=true'.
    pub(crate) fn verify_credential(
        &self,
        actor: &ActorBinding,
        factor_id: &str,
        credential: &str,
    ) -> Result<()> {
        let factor = self.factors.get(factor_id).ok_or(FactorError::Denied)?;
        if factor.status != FactorStatus::Active
            || factor.subject != actor.subject
            || factor.audience != actor.audience
            || !equal(&factor.credential_digest, &digest(factor_id, credential))
        {
            return Err(FactorError::Denied);
        }
        Ok(())
    }
    pub(crate) fn revoke_subject(&mut self, subject: &str) {
        for f in self.factors.values_mut().filter(|f| f.subject == subject) {
            f.status = FactorStatus::Revoked;
        }
        for a in self
            .admissions
            .values_mut()
            .filter(|a| a.actor.subject == subject)
        {
            a.status = AdmissionStatus::Revoked;
        }
        for e in self
            .enrollments
            .values_mut()
            .filter(|e| e.actor.subject == subject && e.status == EnrollmentStatus::Pending)
        {
            e.status = EnrollmentStatus::Revoked;
        }
        for c in self
            .challenges
            .values_mut()
            .filter(|c| c.actor.subject == subject && c.status == ChallengeStatus::Issued)
        {
            c.status = ChallengeStatus::Revoked;
        }
        for p in self
            .proofs
            .values_mut()
            .filter(|p| p.actor.subject == subject)
        {
            p.consumed = true;
        }
    }
}
fn check_admission(
    actor: &ActorBinding,
    a: &AdmissionRecord,
    parent: Option<&InvitationBinding>,
    now: i64,
) -> Result<()> {
    if a.actor != *actor || a.status == AdmissionStatus::Revoked {
        return Err(FactorError::Denied);
    }
    alive(a.expires_at, now)?;
    if let Some(saved) = &a.parent {
        let current = parent.ok_or(FactorError::Denied)?;
        check_parent(actor, current, now)?;
        if saved != current {
            return Err(FactorError::Conflict);
        }
    }
    Ok(())
}
fn check_parent(actor: &ActorBinding, p: &InvitationBinding, now: i64) -> Result<()> {
    id(&p.parent_id)?;
    id(&p.tenant)?;
    id(&p.issuer)?;
    if !p.active
        || p.parent_version == 0
        || p.recipient != actor.subject
        || p.audience != actor.audience
    {
        return Err(FactorError::Denied);
    }
    alive(p.expires_at, now)
}
fn alive(expiry: i64, now: i64) -> Result<()> {
    if now >= expiry {
        Err(FactorError::Expired)
    } else {
        Ok(())
    }
}
fn deadline(now: i64, seconds: i64) -> Result<i64> {
    now.checked_add(seconds).ok_or(FactorError::InvalidInput)
}
fn id(value: &str) -> Result<()> {
    OpaqueId::try_from(value.to_owned())
        .map(|_| ())
        .map_err(|_| FactorError::InvalidInput)
}
fn fresh(prefix: &str) -> Result<String> {
    let mut bytes = [0u8; 16];
    getrandom::getrandom(&mut bytes).map_err(|_| FactorError::EntropyUnavailable)?;
    Ok(format!(
        "{prefix}-{}",
        bytes.iter().map(|b| format!("{b:02x}")).collect::<String>()
    ))
}
fn digest(salt: &str, value: &str) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(b"DEV11_SYNTHETIC_FACTOR_V1\0");
    h.update((salt.len() as u64).to_be_bytes());
    h.update(salt.as_bytes());
    h.update(value.as_bytes());
    h.finalize().into()
}
fn equal(a: &[u8; 32], b: &[u8; 32]) -> bool {
    a.iter().zip(b).fold(0u8, |d, (a, b)| d | (a ^ b)) == 0
}
macro_rules! redacted {($($t:ty),+) => {$(impl fmt::Debug for $t {fn fmt(&self,f:&mut fmt::Formatter<'_>)->fmt::Result {f.write_str(concat!(stringify!($t),"([redacted])"))}})+}}
redacted!(
    ActorBinding,
    InvitationBinding,
    FactorRecord,
    AdmissionRecord,
    EnrollmentRecord,
    ChallengeRecord,
    ExistingProof,
    EnrollmentStart,
    FactorState
);

#[cfg(test)]
mod tests {
    use super::*;
    fn actor(subject: &str, purpose: EnrollmentPurpose) -> ActorBinding {
        ActorBinding::new(
            subject,
            &format!("session-{subject}"),
            "test-audience",
            1,
            purpose,
        )
        .unwrap()
    }
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    #[test]
    fn personal_additional_then_selective_revoke() {
        let mut s = FactorState::default();
        let owner = actor("one", EnrollmentPurpose::Standard);
        let other = actor("other", EnrollmentPurpose::Standard);
        let one = first(&mut s, &owner);
        let credential = "synthetic-possession-key-one";
        let proof = s.prove_existing(&owner, &one, credential, 103).unwrap();
        let permit = s.issue_additional(&owner, &proof, 104).unwrap();
        let start = s.begin(&owner, &permit, None, 105).unwrap();
        let two = s.complete(&owner, &start.enrollment_id, &start.challenge,
            "synthetic-possession-key-two", None, 106).unwrap();
        assert!(s.revoke_one(&other, &two, &one, 1, credential).is_err());
        assert!(s.revoke_one(&owner, &two, &two, 1, "synthetic-possession-key-two").is_err());
        assert!(s.revoke_one(&owner, &two, &one, 2, credential).is_err());
        assert!(s.revoke_one(&owner, &two, &one, 1, "wrong").is_err());
        assert_eq!(s.active_count(&owner), 2);
        s.revoke_one(&owner, &two, &one, 1, credential).unwrap();
        assert!(s.revoke_one(&owner, &two, &one, 1, credential).is_err());
        assert!(s.revoke_one(&owner, &one, &two, 1, "synthetic-possession-key-two").is_err());
        assert_eq!(s.active_count(&owner), 1);
        s.verify_credential(&owner, &one, credential).unwrap();
        assert_eq!(s.factor(&two).unwrap().status, FactorStatus::Revoked);
    }
    fn first(state: &mut FactorState, subject: &ActorBinding) -> String {
        let reviewer = actor("reviewer", EnrollmentPurpose::Standard);
        let permit = state
            .issue_first(subject, &reviewer, "nomination", 1000, 100)
            .unwrap();
        let start = state.begin(subject, &permit, None, 101).unwrap();
        state
            .complete(
                subject,
                &start.enrollment_id,
                &start.challenge,
                "synthetic-possession-key-one",
                None,
                102,
            )
            .unwrap()
    }
    #[test]
    fn first_factor_requires_independent_review_and_consumes_admission() {
        let mut state = FactorState::default();
        let subject = actor("one", EnrollmentPurpose::Standard);
        let reviewer = actor("reviewer", EnrollmentPurpose::Standard);
        assert_eq!(
            state.issue_first(&subject, &subject, "nomination", 1000, 100),
            Err(FactorError::Denied)
        );
        let permit = state
            .issue_first(&subject, &reviewer, "nomination", 1000, 100)
            .unwrap();
        let start = state.begin(&subject, &permit, None, 101).unwrap();
        assert_eq!(
            state.admission(&permit).unwrap().status,
            AdmissionStatus::Consumed
        );
        assert_eq!(
            state.enrollment(&start.enrollment_id).unwrap().status,
            EnrollmentStatus::Pending
        );
        assert_eq!(
            state.begin(&subject, &permit, None, 102).unwrap_err(),
            FactorError::Consumed
        );
        assert!(
            state
                .complete(
                    &subject,
                    &start.enrollment_id,
                    "wrong-challenge",
                    "synthetic-possession-key-one",
                    None,
                    102
                )
                .is_err()
        );
        let factor = state
            .complete(
                &subject,
                &start.enrollment_id,
                &start.challenge,
                "synthetic-possession-key-one",
                None,
                102,
            )
            .unwrap();
        assert_eq!(state.factor(&factor).unwrap().status, FactorStatus::Active);
        assert_eq!(
            state.enrollment(&start.enrollment_id).unwrap().status,
            EnrollmentStatus::Verified
        );
        assert!(
            state
                .complete(
                    &subject,
                    &start.enrollment_id,
                    &start.challenge,
                    "synthetic-possession-key-one",
                    None,
                    103
                )
                .is_err()
        );
        state
            .verify_credential(&subject, &factor, "synthetic-possession-key-one")
            .unwrap();
        assert!(
            state
                .verify_credential(&subject, &factor, "wrong-credential")
                .is_err()
        );
    }
    #[test]
    fn additional_factor_requires_fresh_existing_possession_and_single_use() {
        let mut state = FactorState::default();
        let subject = actor("one", EnrollmentPurpose::Standard);
        let factor = first(&mut state, &subject);
        assert!(
            state
                .issue_additional(&subject, "missing-proof", 103)
                .is_err()
        );
        let proof = state
            .prove_existing(&subject, &factor, "synthetic-possession-key-one", 103)
            .unwrap();
        let permit = state.issue_additional(&subject, &proof, 104).unwrap();
        let start = state.begin(&subject, &permit, None, 105).unwrap();
        assert!(state.issue_additional(&subject, &proof, 106).is_err());
        state
            .complete(
                &subject,
                &start.enrollment_id,
                &start.challenge,
                "synthetic-possession-key-two",
                None,
                106,
            )
            .unwrap();
        assert_eq!(state.active_count(&subject), 2);
        let expired = state
            .prove_existing(&subject, &factor, "synthetic-possession-key-one", 107)
            .unwrap();
        assert_eq!(
            state.issue_additional(&subject, &expired, 227),
            Err(FactorError::Expired)
        );
    }
    #[test]
    fn invited_enrollment_is_recipient_parent_version_bound() {
        let mut state = FactorState::default();
        let subject = actor("invitee", EnrollmentPurpose::Standard);
        let parent = InvitationBinding {
            parent_id: "invitation".into(),
            parent_version: 1,
            recipient: subject.subject.clone(),
            audience: subject.audience.clone(),
            tenant: "tenant".into(),
            issuer: "issuer".into(),
            expires_at: 500,
            active: true,
        };
        assert!(
            state
                .issue_invited(&actor("other", EnrollmentPurpose::Standard), &parent, 100)
                .is_err()
        );
        let permit = state.issue_invited(&subject, &parent, 100).unwrap();
        let start = state.begin(&subject, &permit, Some(&parent), 101).unwrap();
        let mut changed = parent.clone();
        changed.parent_version = 2;
        assert_eq!(
            state.complete(
                &subject,
                &start.enrollment_id,
                &start.challenge,
                "synthetic-invited-factor",
                Some(&changed),
                102
            ),
            Err(FactorError::Conflict)
        );
        state
            .complete(
                &subject,
                &start.enrollment_id,
                &start.challenge,
                "synthetic-invited-factor",
                Some(&parent),
                102,
            )
            .unwrap();
        assert_eq!(state.active_count(&subject), 1);
    }
    #[test]
    fn recovery_revokes_old_factors_and_requires_two_independent_reviewers() {
        let mut state = FactorState::default();
        let subject = actor("one", EnrollmentPurpose::Standard);
        let old = first(&mut state, &subject);
        state.revoke_subject(&subject.subject);
        assert_eq!(state.factor(&old).unwrap().status, FactorStatus::Revoked);
        assert!(
            state
                .verify_credential(&subject, &old, "synthetic-possession-key-one")
                .is_err()
        );
        let replacement = actor("one", EnrollmentPurpose::RecoveryRestricted);
        let a = actor("review-a", EnrollmentPurpose::Standard);
        let b = actor("review-b", EnrollmentPurpose::Standard);
        assert!(
            state
                .issue_recovery(&replacement, "recovery", [&a, &a], 500, 110)
                .is_err()
        );
        let permit = state
            .issue_recovery(&replacement, "recovery", [&a, &b], 500, 110)
            .unwrap();
        let start = state.begin(&replacement, &permit, None, 111).unwrap();
        state
            .complete(
                &replacement,
                &start.enrollment_id,
                &start.challenge,
                "synthetic-replacement-key",
                None,
                112,
            )
            .unwrap();
        assert_eq!(state.active_count(&replacement), 1);
        // Actual old Session/proof revocation is S3/S4 integration, not claimed here.
    }
}
