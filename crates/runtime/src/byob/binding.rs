//! DEV15 S2 shared helpers: authorize_owner and ensure_bot_available retain
//! the accepted DEV12 policy/global lock boundary. BindingView exposes only the
//! safe opaque current reference and binding/credential epochs, never a token.
//! S1/S3: BotBinding now has credential_epoch (legacy serde default1), and
//! BindingStatus::Disabled. New constructors must set credential_epoch:1.
//! ByobState.transfers embeds actual S3 transfer::TransferState with serde(default).
//! current_active_binding(state,authority,actor,uow,id,now) returns the actual
//! checked current record for S1 use/rotation and S3 release; DISABLED is denied.
//! DEV14 S2 binding lifecycle, same existing aggregate/UOW; no token input.
//! S4 necessary existing authority seam: add Action::BindingManage serialized
//! "binding.manage" and explicit owner root capability (including bounded
//! synthetic fixture). Use current DEV12 policy; do not map owner role to allow.
//! Actual API: record_custody_receipt(state_mut,authority,actor,uow,&seal,&DbUtc);
//! plan_mutation(state,authority,actor,uow,BindingMutation,&seal,&control_key,&DbUtc)
//! -> BindingPlan; apply_plan(state_mut,authority,actor,uow,plan,&seal,&key,&DbUtc)
//! -> BindingView. S4 resolves S1 PrivateCustody seal from current persisted ID;
//! supplies ONLY its trusted S3 provider verification key (never an HTTP key).
//! The shared state stores custody_receipts: map<ID,CustodyReceiptRecord>, with
//! S1 safe ReceiptView + local CAS version + optional consumed binding ID.
//! S1 has no CustodyState: the earlier draft root field is superseded.
//! Control selector/version is loaded/reverified through actual S3 load_control.
//! The independent control target equals the staged primary_resource_id.
//! Receipt TTL caps stage and activation; once ACTIVE, ordinary reads do not
//! turn receipt expiry into credential revocation. No rotation/transfer here.
//! S4 binds PLAN intent_payload to actual fresh DEV11 proof and applicable
//! independent approval, consumes them with custody/state/audit/receipt in ONE
//! commit. Stage/activate plans alone are neither MFA proof nor persisted result.
use super::model::*;
use crate::{
    authority::{
        model::{Action, AuthorityState, Role, Scope},
        policy,
    },
    identity::store::{IdentityUnitOfWork, UowBinding},
    mfa::shared::VerifiedActor,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum BindingMutation {
    Stage {
        project_id: String,
        resource_id: String,
        custody_receipt_id: String,
        expected_receipt_version: u64,
    },
    Activate {
        binding_id: String,
        expected_version: u64,
        control_evidence_id: String,
        expected_control_version: u64,
    },
}
/// Noncloneable/nonserializable transaction-local metadata, never a client allow.
pub(crate) struct BindingPlan {
    request: BindingMutation,
    actor: String,
    session: String,
    state_version: u64,
    authority_version: u64,
    scope: Scope,
    target_id: String,
    target_version: u64,
    binding: UowBinding,
}
impl BindingPlan {
    pub(crate) fn scope(&self) -> &Scope {
        &self.scope
    }
    pub(crate) fn action(&self) -> &'static str {
        "binding.manage"
    }
    pub(crate) fn target_id(&self) -> &str {
        &self.target_id
    }
    pub(crate) fn target_version(&self) -> u64 {
        self.target_version
    }
    pub(crate) fn intent_payload(&self) -> ByobResult<Vec<u8>> {
        serde_json::to_vec(&(self.state_version, self.authority_version, &self.request))
            .map_err(|_| ByobError::InvalidInput)
    }
}
/// Safe ordinary response deliberately excludes custody/control internals.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub(crate) struct BindingView {
    pub(crate) id: String,
    pub(crate) project_id: String,
    pub(crate) bot_id: String,
    pub(crate) version: u64,
    pub(crate) epoch: u64,
    pub(crate) credential_epoch: u64,
    pub(crate) custody_receipt_id: String,
    pub(crate) status: BindingStatus,
    pub(crate) created_at: i64,
    pub(crate) activated_at: Option<i64>,
}
impl From<&BotBinding> for BindingView {
    fn from(value: &BotBinding) -> Self {
        Self {
            id: value.id.clone(),
            project_id: value.project_id.clone(),
            bot_id: value.bot_id.clone(),
            version: value.version,
            epoch: value.epoch,
            credential_epoch: value.credential_epoch,
            custody_receipt_id: value.custody_receipt_id.clone(),
            status: value.status,
            created_at: value.created_at,
            activated_at: value.activated_at,
        }
    }
}

pub(crate) fn authorize_owner(
    authority: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    project_id: &str,
    now: DateTime<Utc>,
) -> ByobResult<()> {
    let scope = Scope::Project {
        project_id: project_id.into(),
    };
    let decision = policy::authorize(authority, actor, uow, Action::BindingManage, &scope, now)
        .map_err(|_| ByobError::Denied)?;
    let project = authority
        .projects
        .get(project_id)
        .ok_or(ByobError::Denied)?;
    if decision.role != Role::Owner || project.owner_subject_id != actor.subject_id() {
        return Err(ByobError::Denied);
    }
    Ok(())
}
/// Caller must hold the existing GLOBAL aggregate lock, spanning all projects.
/// STAGED candidates do not reserve a bot; activation checks the current state.
pub(crate) fn ensure_bot_available(
    state: &ByobState,
    bot_id: &str,
    except_binding: &str,
) -> ByobResult<()> {
    if state.bindings.values().any(|binding| {
        binding.status == BindingStatus::Active
            && binding.bot_id == bot_id
            && binding.id != except_binding
    }) {
        return Err(ByobError::Conflict);
    }
    Ok(())
}
pub(crate) fn list_bindings(
    state: &ByobState,
    authority: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    project_id: &str,
    now: DateTime<Utc>,
) -> ByobResult<Vec<BindingView>> {
    authorize_owner(authority, actor, uow, project_id, now)?;
    Ok(state
        .bindings
        .values()
        .filter(|binding| binding.project_id == project_id)
        .map(BindingView::from)
        .collect())
}

use super::{
    custody::{CustodyError, SealedCustodyReceipt},
    resources::{self, ControlTarget, ResourceError},
};
use crate::identity::store::DbUtc;
use ed25519_dalek::VerifyingKey;
fn custody_error(error: CustodyError) -> ByobError {
    match error {
        CustodyError::Expired => ByobError::Expired,
        CustodyError::InvalidInput => ByobError::InvalidInput,
        CustodyError::EntropyUnavailable => ByobError::EntropyUnavailable,
        _ => ByobError::Denied,
    }
}
fn resource_error(error: ResourceError) -> ByobError {
    match error {
        ResourceError::Expired => ByobError::Expired,
        ResourceError::InvalidInput => ByobError::InvalidInput,
        ResourceError::Conflict => ByobError::Conflict,
        _ => ByobError::Denied,
    }
}
/// Save only safe facts from an actual S1 seal after actual intake assurance.
/// The result is published only after S4 confirms its existing UOW commit.
pub(crate) fn record_custody_receipt(
    state: &mut ByobState,
    authority: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    receipt: &SealedCustodyReceipt,
    clock: &DbUtc,
) -> ByobResult<()> {
    let project = &receipt.view().tenant_id;
    authorize_owner(authority, actor, uow, project, clock.value())?;
    receipt
        .ensure_current(actor, uow, project, clock)
        .map_err(custody_error)?;
    if state.custody_receipts.contains_key(receipt.receipt_id()) {
        return Err(ByobError::Conflict);
    }
    let version = next(state.version)?;
    state.custody_receipts.insert(
        receipt.receipt_id().into(),
        CustodyReceiptRecord {
            view: receipt.view().clone(),
            version: 1,
            binding_id: None,
        },
    );
    state.version = version;
    Ok(())
}
fn check_receipt(
    state: &ByobState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    project: &str,
    receipt: &SealedCustodyReceipt,
    clock: &DbUtc,
) -> ByobResult<()> {
    receipt
        .ensure_current(actor, uow, project, clock)
        .map_err(custody_error)?;
    let saved = state
        .custody_receipts
        .get(receipt.receipt_id())
        .ok_or(ByobError::Denied)?;
    if &saved.view != receipt.view() {
        return Err(ByobError::Denied);
    }
    Ok(())
}
fn check_request(
    state: &ByobState,
    authority: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    request: &BindingMutation,
    receipt: &SealedCustodyReceipt,
    control_key: &VerifyingKey,
    clock: &DbUtc,
) -> ByobResult<(Scope, String, u64)> {
    state.validate_bindings()?;
    match request {
        BindingMutation::Stage {
            project_id,
            resource_id,
            custody_receipt_id,
            expected_receipt_version,
        } => {
            valid_id(project_id)?;
            valid_id(resource_id)?;
            valid_id(custody_receipt_id)?;
            authorize_owner(authority, actor, uow, project_id, clock.value())?;
            check_receipt(state, actor, uow, project_id, receipt, clock)?;
            let saved = state
                .custody_receipts
                .get(custody_receipt_id)
                .ok_or(ByobError::Denied)?;
            if receipt.receipt_id() != custody_receipt_id
                || *expected_receipt_version == 0
                || saved.version != *expected_receipt_version
            {
                return Err(ByobError::Conflict);
            }
            if saved.binding_id.is_some() {
                return Err(ByobError::Conflict);
            }
            Ok((
                Scope::Project {
                    project_id: project_id.clone(),
                },
                custody_receipt_id.clone(),
                *expected_receipt_version,
            ))
        }
        BindingMutation::Activate {
            binding_id,
            expected_version,
            control_evidence_id,
            expected_control_version,
        } => {
            let row = state.bindings.get(binding_id).ok_or(ByobError::Denied)?;
            authorize_owner(authority, actor, uow, &row.project_id, clock.value())?;
            if *expected_version == 0 || row.version != *expected_version {
                return Err(ByobError::Conflict);
            }
            if row.status != BindingStatus::Staged
                || row.staged_by != actor.subject_id()
                || row.audience != actor.audience()
                || row.ownership_epoch != authority.projects[&row.project_id].ownership_epoch
                || row.custody_receipt_id != receipt.receipt_id()
                || row.bot_id != receipt.bot_id()
            {
                return Err(ByobError::Denied);
            }
            check_receipt(state, actor, uow, &row.project_id, receipt, clock)?;
            if state.custody_receipts[receipt.receipt_id()]
                .binding_id
                .as_deref()
                != Some(&row.id)
            {
                return Err(ByobError::Denied);
            }
            ensure_bot_available(state, &row.bot_id, &row.id)?;
            let target = ControlTarget {
                project_id: row.project_id.clone(),
                binding_id: row.id.clone(),
                binding_version: row.version,
                binding_epoch: row.epoch,
                bot_id: row.bot_id.clone(),
                resource_id: row.primary_resource_id.clone(),
                resource_version: state
                    .resources
                    .records
                    .get(&row.primary_resource_id)
                    .map_or(0, |r| r.version),
            };
            resources::load_control(
                state,
                authority,
                actor,
                uow,
                control_evidence_id,
                *expected_control_version,
                &target,
                control_key,
                clock.value(),
            )
            .map_err(resource_error)?;
            Ok((
                Scope::Project {
                    project_id: row.project_id.clone(),
                },
                binding_id.clone(),
                *expected_version,
            ))
        }
    }
}
pub(crate) fn plan_mutation(
    state: &ByobState,
    authority: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    request: BindingMutation,
    receipt: &SealedCustodyReceipt,
    control_key: &VerifyingKey,
    clock: &DbUtc,
) -> ByobResult<BindingPlan> {
    let (scope, target_id, target_version) = check_request(
        state,
        authority,
        actor,
        uow,
        &request,
        receipt,
        control_key,
        clock,
    )?;
    Ok(BindingPlan {
        request,
        actor: actor.subject_id().into(),
        session: actor.session_id().into(),
        state_version: state.version,
        authority_version: authority.version,
        scope,
        target_id,
        target_version,
        binding: uow.binding(),
    })
}
fn fresh_binding_id() -> ByobResult<String> {
    let mut bytes = [0u8; 16];
    getrandom::getrandom(&mut bytes).map_err(|_| ByobError::EntropyUnavailable)?;
    Ok(format!(
        "dev14.binding.{}",
        bytes.iter().map(|b| format!("{b:02x}")).collect::<String>()
    ))
}
/// S4 calls AFTER exact fresh proof/applicable independent approval consumption.
/// All checks repeat on current state; candidate is assigned only on success.
pub(crate) fn apply_plan(
    state: &mut ByobState,
    authority: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    plan: BindingPlan,
    receipt: &SealedCustodyReceipt,
    control_key: &VerifyingKey,
    clock: &DbUtc,
) -> ByobResult<BindingView> {
    if !uow.matches_binding(&plan.binding)
        || plan.actor != actor.subject_id()
        || plan.session != actor.session_id()
        || plan.state_version != state.version
        || plan.authority_version != authority.version
    {
        return Err(ByobError::Conflict);
    }
    if check_request(
        state,
        authority,
        actor,
        uow,
        &plan.request,
        receipt,
        control_key,
        clock,
    )? != (plan.scope, plan.target_id, plan.target_version)
    {
        return Err(ByobError::Conflict);
    }
    let mut candidate = state.clone();
    let result = match plan.request {
        BindingMutation::Stage {
            project_id,
            resource_id,
            custody_receipt_id,
            ..
        } => {
            let id = fresh_binding_id()?;
            if candidate.bindings.contains_key(&id) {
                return Err(ByobError::Conflict);
            }
            let binding = BotBinding {
                id: id.clone(),
                project_id: project_id.clone(),
                primary_resource_id: resource_id,
                bot_id: receipt.bot_id().into(),
                version: 1,
                epoch: 1,
                credential_epoch: 1,
                status: BindingStatus::Staged,
                custody_receipt_id: custody_receipt_id.clone(),
                staged_by: actor.subject_id().into(),
                audience: actor.audience().into(),
                ownership_epoch: authority.projects[&project_id].ownership_epoch,
                created_at: clock.value().timestamp(),
                activated_at: None,
                control_evidence_id: None,
            };
            let saved = candidate
                .custody_receipts
                .get_mut(&custody_receipt_id)
                .ok_or(ByobError::Conflict)?;
            saved.version = next(saved.version)?;
            saved.binding_id = Some(id.clone());
            let result = BindingView::from(&binding);
            candidate.bindings.insert(id, binding);
            result
        }
        BindingMutation::Activate {
            binding_id,
            control_evidence_id,
            ..
        } => {
            let binding = candidate
                .bindings
                .get_mut(&binding_id)
                .ok_or(ByobError::Conflict)?;
            binding.version = next(binding.version)?;
            binding.status = BindingStatus::Active;
            binding.activated_at = Some(clock.value().timestamp());
            binding.control_evidence_id = Some(control_evidence_id);
            BindingView::from(&*binding)
        }
    };
    candidate.version = next(candidate.version)?;
    candidate.validate_bindings()?;
    *state = candidate;
    Ok(result)
}

/// Shared S1/S3 CURRENT active-binding guard. This returns a borrowed current
/// record, never a seal/permission cache. Each new use loads the locked aggregate
/// and authenticates a fresh genuine actor in that existing UOW.
pub(crate) fn current_active_binding<'a>(
    state: &'a ByobState,
    authority: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    binding_id: &str,
    now: DateTime<Utc>,
) -> ByobResult<&'a BotBinding> {
    state.validate_bindings()?;
    let binding = state.bindings.get(binding_id).ok_or(ByobError::Denied)?;
    authorize_owner(authority, actor, uow, &binding.project_id, now)?;
    if binding.status != BindingStatus::Active
        || binding.audience != actor.audience()
        || authority.projects[&binding.project_id].ownership_epoch != binding.ownership_epoch
    {
        return Err(ByobError::Denied);
    }
    Ok(binding)
}
