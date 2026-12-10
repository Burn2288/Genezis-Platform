//! First-project domain. Only real restricted actor/locked Session/current final
//! nomination + actual DEV11 enrollment/proof/approval produce an activation plan.
//! S4 MUST persist Session transition/successor + S3 authority + this state +
//! proof/audit/receipt in ONE existing UOW. A plan is not a promoted Session.
use super::model::*;
use crate::{
    identity::{
        audience::BoundBootstrapSubject,
        session::{SessionPurpose, SessionScopeKind},
        store::{DbUtc, IdentityUnitOfWork, LockedSessionRows, UowBinding},
    },
    mfa::{
        factors::{
            AdmissionKind, AdmissionStatus, EnrollmentPurpose, EnrollmentStatus, FactorState,
            FactorStatus,
        },
        shared::VerifiedActor,
        step_up::{IntentBinding, StepUpState},
    },
};
use chrono::{DateTime, Utc};
use serde::Serialize;

fn denied<T>(_: T) -> ProjectTeamError {
    ProjectTeamError::Denied
}
fn current_nomination(
    uow: &IdentityUnitOfWork,
    session: &LockedSessionRows,
    actor: &VerifiedActor,
    bound: &BoundBootstrapSubject,
    clock: &DbUtc,
) -> ProjectTeamResult<()> {
    if !actor.matches_uow(uow)
        || !uow.matches_binding(session.binding())
        || !uow.matches_binding(clock.binding())
    {
        return Err(ProjectTeamError::Denied);
    }
    let now = clock.value();
    actor.ensure_current(now).map_err(denied)?;
    bound.ensure_current(now).map_err(denied)?;
    let row = session.row();
    if actor.purpose() != SessionPurpose::BootstrapRestricted
        || actor.scope_kind() != SessionScopeKind::GlobalOwner
        || actor.global_owner_id() != Some(actor.subject_id())
        || actor.subject_id() != bound.reserved_identity_id()
        || actor.audience() != bound.subject().audience().as_str()
        || row.id != actor.session_id()
        || row.subject_id != actor.subject_id()
        || row.audience != actor.audience()
        || row.state != "BOOTSTRAP"
        || row.purpose != "BOOTSTRAP_RESTRICTED"
        || row.scope_kind != "GLOBAL_OWNER"
        || row.tenant_id.is_some()
        || row.global_owner_id.as_deref() != Some(actor.subject_id())
        || row.bootstrap_nomination_id.as_deref() != Some(bound.nomination_id())
    {
        return Err(ProjectTeamError::Denied);
    }
    Ok(())
}
/// Creates a real STAGED row from EMPTY workflow data using the signed source's
/// CSPRNG prospective-project ID. It creates no team/owner/grant/session authority.
pub(crate) fn create_staged(
    state: &mut ProjectTeamState,
    uow: &IdentityUnitOfWork,
    session: &LockedSessionRows,
    actor: &VerifiedActor,
    bound: &BoundBootstrapSubject,
    name: &str,
    clock: &DbUtc,
) -> ProjectTeamResult<ProjectRecord> {
    current_nomination(uow, session, actor, bound, clock)?;
    stage_nomination(state, bound, actor.session_id(), name, clock.value())
}
fn stage_nomination(
    state: &mut ProjectTeamState,
    bound: &BoundBootstrapSubject,
    session_id: &str,
    name: &str,
    now: DateTime<Utc>,
) -> ProjectTeamResult<ProjectRecord> {
    bound.ensure_current(now).map_err(denied)?;
    if name.trim().is_empty() || name.chars().count() > 128 {
        return Err(ProjectTeamError::InvalidInput);
    }
    let project_id = bound.prospective_project_id().to_owned();
    if state.projects.contains_key(&project_id)
        || state
            .projects
            .values()
            .any(|p| p.nomination_id == bound.nomination_id())
    {
        return Err(ProjectTeamError::Conflict);
    }
    let version = state
        .version
        .checked_add(1)
        .ok_or(ProjectTeamError::InvalidInput)?;
    let row = ProjectRecord {
        id: project_id.clone(),
        name: name.into(),
        version: 1,
        status: ProjectStatus::Staged,
        candidate_owner_subject_id: bound.reserved_identity_id().into(),
        bootstrap_session_id: session_id.into(),
        audience: bound.subject().audience().as_str().into(),
        nomination_id: bound.nomination_id().into(),
        nomination_expires_at: bound.subject().expires_at().timestamp(),
        owner_subject_id: None,
        ownership_epoch: 1,
        created_at: now.timestamp(),
        activated_at: None,
    };
    state.projects.insert(project_id, row.clone());
    state.version = version;
    Ok(row)
}
fn staged<'a>(
    state: &'a ProjectTeamState,
    actor: &VerifiedActor,
    bound: &BoundBootstrapSubject,
    project_id: &str,
    now: DateTime<Utc>,
) -> ProjectTeamResult<&'a ProjectRecord> {
    actor.ensure_current(now).map_err(denied)?;
    bound.ensure_current(now).map_err(denied)?;
    let row = state
        .projects
        .get(project_id)
        .ok_or(ProjectTeamError::NotFound)?;
    if row.status != ProjectStatus::Staged
        || row.owner_subject_id.is_some()
        || row.candidate_owner_subject_id != actor.subject_id()
        || row.bootstrap_session_id != actor.session_id()
        || row.audience != actor.audience()
        || row.nomination_id != bound.nomination_id()
        || row.id != bound.prospective_project_id()
        || row.candidate_owner_subject_id != bound.reserved_identity_id()
    {
        return Err(ProjectTeamError::Denied);
    }
    if now.timestamp() >= row.nomination_expires_at {
        return Err(ProjectTeamError::Expired);
    }
    Ok(row)
}
fn first_enrollment(
    row: &ProjectRecord,
    actor: &VerifiedActor,
    factors: &FactorState,
    enrollment_id: &str,
    now: i64,
) -> ProjectTeamResult<FirstOwnerAdmission> {
    let e = factors
        .enrollment(enrollment_id)
        .ok_or(ProjectTeamError::Denied)?;
    let a = factors
        .admission(&e.admission_id)
        .ok_or(ProjectTeamError::Denied)?;
    let factor_id = e.factor_id.as_deref().ok_or(ProjectTeamError::Denied)?;
    let factor = factors.factor(factor_id).ok_or(ProjectTeamError::Denied)?;
    let epoch = crate::identity::principal::positive_to_pg_i64(&actor.epochs().identity)
        .map_err(denied)? as u64;
    if e.status != EnrollmentStatus::Verified
        || e.actor.subject != actor.subject_id()
        || e.actor.session != actor.session_id()
        || e.actor.audience != actor.audience()
        || e.actor.identity_epoch != epoch
        || e.actor.purpose != EnrollmentPurpose::BootstrapRestricted
        || a.kind != AdmissionKind::FirstFactor
        || a.status != AdmissionStatus::Consumed
        || a.actor != e.actor
        || a.enrollment_id.as_deref() != Some(enrollment_id)
        || a.source_id != row.nomination_id
        || a.reviewer_ids.len() != 1
        || a.reviewer_ids[0] == actor.subject_id()
        || factor.status != FactorStatus::Active
        || factor.subject != actor.subject_id()
        || factor.audience != actor.audience()
    {
        return Err(ProjectTeamError::Denied);
    }
    let expires_at = a.expires_at.min(row.nomination_expires_at);
    if now >= expires_at {
        return Err(ProjectTeamError::Expired);
    }
    Ok(FirstOwnerAdmission {
        project_id: row.id.clone(),
        subject_id: actor.subject_id().into(),
        session_id: actor.session_id().into(),
        audience: actor.audience().into(),
        nomination_id: row.nomination_id.clone(),
        admission_id: a.id.clone(),
        enrollment_id: enrollment_id.into(),
        factor_id: factor_id.into(),
        reviewer_id: a.reviewer_ids[0].clone(),
        expires_at,
        status: FirstOwnerStatus::Verified,
    })
}
#[derive(Serialize)]
struct ActivationPayload<'a> {
    intent: &'static str,
    project_id: &'a str,
    candidate_subject_id: &'a str,
    bootstrap_session_id: &'a str,
    nomination_id: &'a str,
    enrollment_id: &'a str,
    factor_id: &'a str,
    expected_version: u64,
}
/// Use this EXACT intent for existing DEV11 confirm/begin/prove/approval and the
/// final plan. Uses actual S4 narrow FIRST_OWNER gate (1a7a6b0d), never
/// ordinary Standard actor conversion. The isolated path is unavailable by default.
pub(crate) fn activation_intent(
    state: &ProjectTeamState,
    actor: &VerifiedActor,
    bound: &BoundBootstrapSubject,
    factors: &FactorState,
    project_id: &str,
    enrollment_id: &str,
    now: DateTime<Utc>,
) -> ProjectTeamResult<IntentBinding> {
    let row = staged(state, actor, bound, project_id, now)?;
    let admission = first_enrollment(row, actor, factors, enrollment_id, now.timestamp())?;
    let payload = serde_json::to_vec(&ActivationPayload {
        intent: "FIRST_OWNER",
        project_id: &row.id,
        candidate_subject_id: &row.candidate_owner_subject_id,
        bootstrap_session_id: &row.bootstrap_session_id,
        nomination_id: &row.nomination_id,
        enrollment_id: &admission.enrollment_id,
        factor_id: &admission.factor_id,
        expected_version: row.version,
    })
    .map_err(denied)?;
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    {
        IntentBinding::first_owner(
            actor,
            bound,
            &row.id,
            row.version.to_string().parse().map_err(denied)?,
            &payload,
            now,
        )
        .map_err(denied)
    }
    #[cfg(not(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    )))]
    {
        let _ = payload;
        Err(ProjectTeamError::Denied)
    }
}
/// Move-only internal metadata derived after actual MFA consumption, not a bool
/// approval/Session promotion receipt and not a public HTTP constructor.
pub(crate) struct FirstOwnerActivationPlan {
    binding: UowBinding,
    valid_until: i64,
    project_id: String,
    expected_version: u64,
    admission: FirstOwnerAdmission,
    membership_id: String,
    proof_id: String,
    approval_id: String,
    receipt_id: String,
    activated_at: i64,
}
impl FirstOwnerActivationPlan {
    pub(crate) fn matches_uow(&self, uow: &IdentityUnitOfWork) -> bool {
        uow.matches_binding(&self.binding)
    }
    pub(crate) fn valid_until(&self) -> i64 {
        self.valid_until
    }
    pub(crate) fn project_id(&self) -> &str {
        &self.project_id
    }
    pub(crate) fn expected_version(&self) -> u64 {
        self.expected_version
    }
    pub(crate) fn owner_subject_id(&self) -> &str {
        &self.admission.subject_id
    }
    pub(crate) fn bootstrap_session_id(&self) -> &str {
        &self.admission.session_id
    }
    pub(crate) fn audience(&self) -> &str {
        &self.admission.audience
    }
    pub(crate) fn nomination_id(&self) -> &str {
        &self.admission.nomination_id
    }
    pub(crate) fn factor_id(&self) -> &str {
        &self.admission.factor_id
    }
    pub(crate) fn membership_id(&self) -> &str {
        &self.membership_id
    }
    pub(crate) fn proof_id(&self) -> &str {
        &self.proof_id
    }
    pub(crate) fn approval_id(&self) -> &str {
        &self.approval_id
    }
    pub(crate) fn mutation_receipt_id(&self) -> &str {
        &self.receipt_id
    }
    pub(crate) fn ownership_epoch(&self) -> u64 {
        1
    }
}
pub(crate) fn plan_activation(
    state: &ProjectTeamState,
    uow: &IdentityUnitOfWork,
    session: &LockedSessionRows,
    actor: &VerifiedActor,
    bound: &BoundBootstrapSubject,
    factors: &FactorState,
    step_up: &mut StepUpState,
    project_id: &str,
    enrollment_id: &str,
    proof_id: Option<&str>,
    approval_id: Option<&str>,
    receipt_id: &str,
    clock: &DbUtc,
) -> ProjectTeamResult<FirstOwnerActivationPlan> {
    current_nomination(uow, session, actor, bound, clock)?;
    let row = staged(state, actor, bound, project_id, clock.value())?;
    let admission = first_enrollment(
        row,
        actor,
        factors,
        enrollment_id,
        clock.value().timestamp(),
    )?;
    let intent = activation_intent(
        state,
        actor,
        bound,
        factors,
        project_id,
        enrollment_id,
        clock.value(),
    )?;
    let membership_id = fresh("owner-member")?;
    let consumed = step_up
        .consume_for_mutation(
            actor,
            &intent,
            factors,
            proof_id,
            approval_id,
            receipt_id,
            clock.value(),
        )
        .map_err(denied)?;
    let approval_id = consumed
        .approval_id
        .clone()
        .ok_or(ProjectTeamError::Denied)?;
    let valid_until = admission
        .expires_at
        .min(
            step_up
                .proofs
                .get(&consumed.proof_id)
                .ok_or(ProjectTeamError::Denied)?
                .expires_at
                .timestamp(),
        )
        .min(
            step_up
                .approvals
                .get(&approval_id)
                .ok_or(ProjectTeamError::Denied)?
                .expires_at
                .timestamp(),
        );
    Ok(FirstOwnerActivationPlan {
        binding: uow.binding(),
        valid_until,
        project_id: row.id.clone(),
        expected_version: row.version,
        admission,
        membership_id,
        proof_id: consumed.proof_id,
        approval_id: consumed.approval_id.ok_or(ProjectTeamError::Denied)?,
        receipt_id: consumed.mutation_receipt_id,
        activated_at: clock.value().timestamp(),
    })
}
/// Apply only with real S4 Session transition and S3 root authority in that UOW.
/// Does not itself create credentials or confer a VerifiedActor tenant scope.
pub(crate) fn apply_activation(
    state: &mut ProjectTeamState,
    uow: &IdentityUnitOfWork,
    plan: &FirstOwnerActivationPlan,
    clock: &DbUtc,
) -> ProjectTeamResult<()> {
    if !plan.matches_uow(uow) || !uow.matches_binding(clock.binding()) {
        return Err(ProjectTeamError::Denied);
    }
    if clock.value().timestamp() >= plan.valid_until {
        return Err(ProjectTeamError::Expired);
    }
    let row = state
        .projects
        .get(&plan.project_id)
        .ok_or(ProjectTeamError::NotFound)?;
    if row.status != ProjectStatus::Staged
        || row.version != plan.expected_version
        || row.owner_subject_id.is_some()
        || row.candidate_owner_subject_id != plan.admission.subject_id
        || row.bootstrap_session_id != plan.admission.session_id
        || state.activations.contains_key(&plan.project_id)
        || state
            .member(&plan.project_id, &plan.admission.subject_id)
            .is_some()
    {
        return Err(ProjectTeamError::Conflict);
    }
    let state_version = state
        .version
        .checked_add(1)
        .ok_or(ProjectTeamError::InvalidInput)?;
    let next_version = row
        .version
        .checked_add(1)
        .ok_or(ProjectTeamError::InvalidInput)?;
    let row = state.projects.get_mut(&plan.project_id).unwrap();
    row.status = ProjectStatus::Active;
    row.version = next_version;
    row.owner_subject_id = Some(plan.admission.subject_id.clone());
    row.ownership_epoch = 1;
    row.activated_at = Some(plan.activated_at);
    let mut admission = plan.admission.clone();
    admission.status = FirstOwnerStatus::Consumed;
    state
        .first_owner_admissions
        .insert(plan.project_id.clone(), admission);
    state.members.insert(
        plan.membership_id.clone(),
        MemberRecord {
            id: plan.membership_id.clone(),
            project_id: plan.project_id.clone(),
            subject_id: plan.admission.subject_id.clone(),
            role: crate::authority::model::Role::Owner,
            epoch: 1,
            version: 1,
            status: MemberStatus::Active,
            source_invitation_id: None,
            joined_at: plan.activated_at,
        },
    );
    state.activations.insert(
        plan.project_id.clone(),
        ActivationRecord {
            project_id: plan.project_id.clone(),
            owner_subject_id: plan.admission.subject_id.clone(),
            bootstrap_session_id: plan.admission.session_id.clone(),
            proof_id: plan.proof_id.clone(),
            approval_id: plan.approval_id.clone(),
            mutation_receipt_id: plan.receipt_id.clone(),
            activated_at: plan.activated_at,
        },
    );
    state.version = state_version;
    Ok(())
}
fn fresh(prefix: &str) -> ProjectTeamResult<String> {
    let mut data = [0u8; 16];
    getrandom::getrandom(&mut data).map_err(|_| ProjectTeamError::EntropyUnavailable)?;
    Ok(format!(
        "{prefix}-{}",
        data.iter().map(|b| format!("{b:02x}")).collect::<String>()
    ))
}

// Integration order: plan_activation -> S3 activate_first_owner (while STAGED,
// check plan.matches_uow) -> S4 actual Session transition/successor ->
// apply_activation(state,uow,&plan,&fresh_db_clock) -> one existing UOW commit.
// A real integration failure must roll back ALL candidate state/MFA/session writes.
// Source view getters are metadata only; no bool can manufacture this plan.

#[cfg(all(
    test,
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
mod tests {
    use super::*;
    use crate::identity::audience::isolated::{FixtureAuthority, FixtureProbe, FixtureProfile};
    /// Storage-domain stage only. Real restricted Session/auth/activation remains
    /// the single S5 integration body; this test does not fake any UOW/actor.
    #[test]
    fn actual_signed_nomination_creates_staged_project_from_empty_without_roles() {
        let provider = FixtureAuthority::new(FixtureProfile::IndependentBootstrapA).unwrap();
        let early = provider.verify_case(FixtureProbe::Valid).unwrap();
        let bound = provider
            .bind_bootstrap(provider.reserve_bootstrap(early).unwrap())
            .unwrap();
        let mut state = ProjectTeamState::default();
        let now: DateTime<Utc> = std::time::SystemTime::now().into();
        let row = stage_nomination(
            &mut state,
            &bound,
            "stored-bootstrap-session",
            "New project",
            now,
        )
        .unwrap();
        assert_eq!(row.id, bound.prospective_project_id());
        assert_eq!(row.status, ProjectStatus::Staged);
        assert!(row.owner_subject_id.is_none());
        assert!(state.members.is_empty() && state.activations.is_empty());
        assert_eq!(
            stage_nomination(
                &mut state,
                &bound,
                "stored-bootstrap-session",
                "Duplicate",
                now
            ),
            Err(ProjectTeamError::Conflict)
        );
    }
}

/// Configured platform-owner admission is distinct from FIRST_OWNER project MFA.
/// It registers the one preinstalled owner, NOT a tenant grant, fake enrollment,
/// synthetic nomination, or activation of an existing project's owner rights.
pub(crate) struct ConfiguredOwnerPermit {
    binding: UowBinding,
    subject_id: String,
    session_id: String,
    owner_id: u64,
    digest: String,
}
impl ConfiguredOwnerPermit {
    pub(crate) fn digest(&self) -> &str {
        &self.digest
    }
    pub(crate) fn ensure_current(
        &self,
        uow: &IdentityUnitOfWork,
        current: &crate::identity::store::CurrentTelegramSession,
        clock: &DbUtc,
    ) -> ProjectTeamResult<()> {
        current.ensure_uow(uow, clock).map_err(denied)?;
        if !uow.matches_binding(&self.binding)
            || current.subject_id() != self.subject_id
            || current.session_id() != self.session_id
            || current.configured_owner() != self.owner_id
            || current.claimed_owner().is_some()
        {
            return Err(ProjectTeamError::Denied);
        }
        Ok(())
    }
}
/// Only a real current typed Telegram Session (provider admission + matching
/// access hash + live identity/application joins) and CURRENT mounted owner ID
/// enter this existing owner lifecycle. There is NO first-visitor fallback.
pub(crate) fn configured_owner_permit(
    uow: &IdentityUnitOfWork,
    current: &crate::identity::store::CurrentTelegramSession,
    clock: &DbUtc,
    configured_owner: &str,
) -> ProjectTeamResult<ConfiguredOwnerPermit> {
    use sha2::{Digest, Sha256};
    current.ensure_uow(uow, clock).map_err(denied)?;
    let owner = configured_owner
        .parse::<u64>()
        .ok()
        .filter(|v| *v > 0)
        .ok_or(ProjectTeamError::Denied)?;
    if current.configured_owner() != owner
        || current.subject_id() != crate::core_ops::telegram_auth::telegram_subject_id(owner)
        || current.claimed_owner().is_some()
    {
        return Err(ProjectTeamError::Denied);
    }
    let digest =
        Sha256::digest(format!("configured-owner:{owner}:{}", current.session_id()).as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
    Ok(ConfiguredOwnerPermit {
        binding: uow.binding(),
        subject_id: current.subject_id().into(),
        session_id: current.session_id().into(),
        owner_id: owner,
        digest,
    })
}
