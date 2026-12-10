//! DEV15 S1 lifecycle seam. Current data is loaded under the existing global
//! MFA aggregate lock; S4 consumes exact fresh proof/approval and persists switch,
//! audit and receipt in that SAME UOW. No second auth or PostgreSQL subsystem.
//! Old private files/receipts are historical, NEVER current authorization.
use serde::{Deserialize, Serialize};

/// Untrusted selection/comparison metadata, not permission.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActiveCredentialExpectation {
    pub binding_id: String,
    pub custody_receipt_id: String,
    pub binding_epoch: u64,
    pub credential_epoch: u64,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SyntheticUseSignal {
    ProtectedLocalCredentialVerified,
}
/// Safe ordinary result. Contains no token, path, digest, signing key or 'owner'.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ActiveCredentialView {
    pub binding_id: String,
    pub project_id: String,
    pub bot_id: String,
    pub custody_receipt_id: String,
    pub binding_epoch: u64,
    pub credential_epoch: u64,
    pub synthetic_use: SyntheticUseSignal,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RotationRequest {
    pub(crate) binding_id: String,
    pub(crate) expected_version: u64,
    pub(crate) expected_binding_epoch: u64,
    pub(crate) expected_credential_epoch: u64,
    pub(crate) new_custody_receipt_id: String,
}
// Actual plan/apply uses S2's current model credential_epoch(default1) and common
// authorize_owner helper. S4 must bind plan.intent_payload() and target version
// to existing MFA, then apply on current working state, never a body confirmed bool.
// resolve_active will issue only a closed private current-binding permit to the
// custody reader; candidate expiry checks remain unchanged. No token getter.

use super::{
    binding::{BindingView, authorize_owner},
    custody::{PrivateCustody, ReceiptView, SealedCustodyReceipt},
    model::{
        BindingStatus, BotBinding, ByobError, ByobResult, ByobState, CustodyReceiptRecord, next,
        valid_id,
    },
};
use crate::{
    authority::model::{AuthorityState, Scope},
    identity::store::{DbUtc, IdentityUnitOfWork, UowBinding},
    mfa::shared::VerifiedActor,
};

pub(crate) struct RotationPlan {
    request: RotationRequest,
    actor: String,
    session: String,
    state_version: u64,
    authority_version: u64,
    binding: UowBinding,
    scope: Scope,
    bot_id: String,
    old_receipt_id: String,
}
impl RotationPlan {
    pub(crate) fn scope(&self) -> &Scope {
        &self.scope
    }
    pub(crate) fn action(&self) -> &'static str {
        "binding.manage"
    }
    pub(crate) fn target_id(&self) -> &str {
        &self.request.binding_id
    }
    pub(crate) fn target_version(&self) -> u64 {
        self.request.expected_version
    }
    pub(crate) fn intent_payload(&self) -> ByobResult<Vec<u8>> {
        serde_json::to_vec(&(
            "DEV15_ROTATE_V1",
            self.state_version,
            self.authority_version,
            &self.request,
            &self.bot_id,
            &self.old_receipt_id,
        ))
        .map_err(|_| ByobError::InvalidInput)
    }
}
fn custody_error(_: super::custody::CustodyError) -> ByobError {
    ByobError::Denied
}
fn check_rotation<'a>(
    state: &'a ByobState,
    authority: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    request: &RotationRequest,
    receipt: &SealedCustodyReceipt,
    clock: &DbUtc,
) -> ByobResult<&'a BotBinding> {
    state.validate_bindings()?;
    valid_id(&request.binding_id)?;
    valid_id(&request.new_custody_receipt_id)?;
    if !uow.matches_binding(clock.binding()) {
        return Err(ByobError::Denied);
    }
    let binding = state
        .bindings
        .get(&request.binding_id)
        .ok_or(ByobError::Denied)?;
    authorize_owner(authority, actor, uow, &binding.project_id, clock.value())?;
    let project = authority
        .projects
        .get(&binding.project_id)
        .ok_or(ByobError::Denied)?;
    if binding.status != BindingStatus::Active
        || binding.version != request.expected_version
        || binding.epoch != request.expected_binding_epoch
        || binding.credential_epoch != request.expected_credential_epoch
        || binding.ownership_epoch != project.ownership_epoch
        || binding.audience != actor.audience()
    {
        return Err(ByobError::Conflict);
    }
    receipt
        .ensure_current(actor, uow, &binding.project_id, clock)
        .map_err(custody_error)?;
    check_replacement(state, binding, request, receipt.view())?;
    Ok(binding)
}
/// Pure current-record checks shared by actual plan/apply; does not grant rights.
fn check_replacement(
    state: &ByobState,
    binding: &BotBinding,
    request: &RotationRequest,
    view: &ReceiptView,
) -> ByobResult<()> {
    let saved = state
        .custody_receipts
        .get(&request.new_custody_receipt_id)
        .ok_or(ByobError::Denied)?;
    if view.receipt_id != request.new_custody_receipt_id
        || saved.view != *view
        || saved.binding_id.is_some()
        || view.receipt_id == binding.custody_receipt_id
        || view.bot_id != binding.bot_id
        || view.tenant_id != binding.project_id
        || view.audience != binding.audience
    {
        return Err(ByobError::Denied);
    }
    Ok(())
}
pub(crate) fn plan_rotation(
    state: &ByobState,
    authority: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    request: RotationRequest,
    receipt: &SealedCustodyReceipt,
    clock: &DbUtc,
) -> ByobResult<RotationPlan> {
    let current = check_rotation(state, authority, actor, uow, &request, receipt, clock)?;
    Ok(RotationPlan {
        scope: Scope::Project {
            project_id: current.project_id.clone(),
        },
        bot_id: current.bot_id.clone(),
        old_receipt_id: current.custody_receipt_id.clone(),
        request,
        actor: actor.subject_id().into(),
        session: actor.session_id().into(),
        state_version: state.version,
        authority_version: authority.version,
        binding: uow.binding(),
    })
}
/// Call AFTER fresh exact-intent proof and independent approval consumption;
/// publish only with the same existing UOW audit/receipt. Failed checks do not
/// mutate binding/reference/epochs. No claim of provider-side token revocation.
pub(crate) fn apply_rotation(
    state: &mut ByobState,
    authority: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    plan: RotationPlan,
    receipt: &SealedCustodyReceipt,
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
    let current = check_rotation(state, authority, actor, uow, &plan.request, receipt, clock)?;
    if current.bot_id != plan.bot_id || current.custody_receipt_id != plan.old_receipt_id {
        return Err(ByobError::Conflict);
    }
    let mut candidate = state.clone();
    switch_credential(&mut candidate, &plan.request)?;
    candidate.validate_bindings()?;
    let result = BindingView::from(
        candidate
            .bindings
            .get(&plan.request.binding_id)
            .ok_or(ByobError::Denied)?,
    );
    *state = candidate;
    Ok(result)
}
fn switch_credential(state: &mut ByobState, request: &RotationRequest) -> ByobResult<()> {
    let current = state
        .bindings
        .get(&request.binding_id)
        .ok_or(ByobError::Denied)?;
    let saved = state
        .custody_receipts
        .get(&request.new_custody_receipt_id)
        .ok_or(ByobError::Denied)?;
    check_replacement(state, current, request, &saved.view)?;
    if current.status != BindingStatus::Active
        || current.version != request.expected_version
        || current.epoch != request.expected_binding_epoch
        || current.credential_epoch != request.expected_credential_epoch
    {
        return Err(ByobError::Conflict);
    }
    let state_version = next(state.version)?;
    let version = next(current.version)?;
    let binding_epoch = next(current.epoch)?;
    let credential_epoch = next(current.credential_epoch)?;
    let receipt_version = next(saved.version)?;
    let row = state.bindings.get_mut(&request.binding_id).unwrap();
    row.custody_receipt_id = request.new_custody_receipt_id.clone();
    row.version = version;
    row.epoch = binding_epoch;
    row.credential_epoch = credential_epoch;
    let receipt = state
        .custody_receipts
        .get_mut(&request.new_custody_receipt_id)
        .unwrap();
    receipt.binding_id = Some(request.binding_id.clone());
    receipt.version = receipt_version;
    state.version = state_version;
    Ok(())
}

/// Private permit borrows CURRENT loaded binding/receipt data. Only the complete
/// current-owner/current-state guard below can construct it. Not serde/Clone.
pub(super) struct ActiveCredentialPermit<'a> {
    binding: &'a BotBinding,
    receipt: &'a CustodyReceiptRecord,
}
impl ActiveCredentialPermit<'_> {
    pub(super) fn binding(&self) -> &BotBinding {
        self.binding
    }
    pub(super) fn receipt_view(&self) -> &ReceiptView {
        &self.receipt.view
    }
}
fn check_expectation(
    binding: &BotBinding,
    expected: &ActiveCredentialExpectation,
) -> ByobResult<()> {
    if binding.status != BindingStatus::Active
        || binding.id != expected.binding_id
        || binding.custody_receipt_id != expected.custody_receipt_id
        || binding.epoch != expected.binding_epoch
        || binding.credential_epoch != expected.credential_epoch
    {
        return Err(ByobError::Denied);
    }
    Ok(())
}
fn active_permit<'a>(
    state: &'a ByobState,
    authority: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    expected: &ActiveCredentialExpectation,
    clock: &DbUtc,
) -> ByobResult<ActiveCredentialPermit<'a>> {
    state.validate_bindings()?;
    if !uow.matches_binding(clock.binding()) {
        return Err(ByobError::Denied);
    }
    let binding = state
        .bindings
        .get(&expected.binding_id)
        .ok_or(ByobError::Denied)?;
    check_expectation(binding, expected)?;
    authorize_owner(authority, actor, uow, &binding.project_id, clock.value())?;
    let project = authority
        .projects
        .get(&binding.project_id)
        .ok_or(ByobError::Denied)?;
    let receipt = state
        .custody_receipts
        .get(&binding.custody_receipt_id)
        .ok_or(ByobError::Denied)?;
    if binding.ownership_epoch != project.ownership_epoch
        || binding.audience != actor.audience()
        || receipt.binding_id.as_deref() != Some(binding.id.as_str())
        || receipt.view.receipt_id != binding.custody_receipt_id
        || receipt.view.tenant_id != binding.project_id
        || receipt.view.bot_id != binding.bot_id
        || receipt.view.audience != binding.audience
        || receipt.view.actor_subject_id != binding.staged_by
    {
        return Err(ByobError::Denied);
    }
    Ok(ActiveCredentialPermit { binding, receipt })
}
/// Sole current-active credential route. Historical vault.resolve is deliberately
/// insufficient. Original intake TTL is ignored ONLY after this current binding
/// guard; candidate intake/resolve semantics remain unchanged.
pub(crate) fn resolve_active(
    vault: &PrivateCustody,
    state: &ByobState,
    authority: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    expected: &ActiveCredentialExpectation,
    clock: &DbUtc,
) -> ByobResult<ActiveCredentialView> {
    let permit = active_permit(state, authority, actor, uow, expected, clock)?;
    vault.use_current_active(&permit).map_err(custody_error)
}

pub(crate) fn prepare_live_credential(
    vault: &PrivateCustody,
    state: &ByobState,
    authority: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    expected: &ActiveCredentialExpectation,
    clock: &DbUtc,
) -> ByobResult<super::resources::PendingLiveCredential> {
    let permit = active_permit(state, authority, actor, uow, expected, clock)?;
    vault
        .prepare_current_live(&permit, uow)
        .map_err(custody_error)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn view(id: &str, bot: &str) -> ReceiptView {
        ReceiptView {
            receipt_id: id.into(),
            tenant_id: "p".into(),
            actor_subject_id: "owner".into(),
            actor_session_id: "session".into(),
            audience: "aud".into(),
            bot_id: bot.into(),
            identity_epoch: "1e0".into(),
            session_epoch: "1e0".into(),
            version: 1,
            issued_at: 100,
            expires_at: 400,
        }
    }
    fn fixture() -> (ByobState, RotationRequest) {
        let mut state = ByobState::default();
        let binding = BotBinding {
            id: "binding".into(),
            project_id: "p".into(),
            bot_id: "900001".into(),
            primary_resource_id: "resource".into(),
            version: 1,
            epoch: 1,
            credential_epoch: 1,
            status: BindingStatus::Active,
            custody_receipt_id: "old".into(),
            staged_by: "owner".into(),
            audience: "aud".into(),
            ownership_epoch: 1,
            created_at: 100,
            activated_at: Some(101),
            control_evidence_id: Some("control".into()),
        };
        state.bindings.insert(binding.id.clone(), binding);
        state.custody_receipts.insert(
            "old".into(),
            CustodyReceiptRecord {
                view: view("old", "900001"),
                version: 2,
                binding_id: Some("binding".into()),
            },
        );
        state.custody_receipts.insert(
            "new".into(),
            CustodyReceiptRecord {
                view: view("new", "900001"),
                version: 1,
                binding_id: None,
            },
        );
        let request = RotationRequest {
            binding_id: "binding".into(),
            expected_version: 1,
            expected_binding_epoch: 1,
            expected_credential_epoch: 1,
            new_custody_receipt_id: "new".into(),
        };
        (state, request)
    }
    #[test]
    fn switch_advances_both_epochs_and_old_reference_is_not_current() {
        let (mut state, request) = fixture();
        let old = ActiveCredentialExpectation {
            binding_id: "binding".into(),
            custody_receipt_id: "old".into(),
            binding_epoch: 1,
            credential_epoch: 1,
        };
        check_expectation(&state.bindings["binding"], &old).unwrap();
        switch_credential(&mut state, &request).unwrap();
        let binding = &state.bindings["binding"];
        assert_eq!(
            (binding.version, binding.epoch, binding.credential_epoch),
            (2, 2, 2)
        );
        assert_eq!(binding.custody_receipt_id, "new");
        assert_eq!(check_expectation(binding, &old), Err(ByobError::Denied));
        assert!(state.custody_receipts.contains_key("old"));
        let current = ActiveCredentialExpectation {
            binding_id: "binding".into(),
            custody_receipt_id: "new".into(),
            binding_epoch: 2,
            credential_epoch: 2,
        };
        check_expectation(binding, &current).unwrap();
        state.bindings.get_mut("binding").unwrap().status = BindingStatus::Disabled;
        assert_eq!(
            check_expectation(&state.bindings["binding"], &current),
            Err(ByobError::Denied)
        );
    }
    #[test]
    fn wrong_bot_failure_preserves_old_binding_and_candidate() {
        let (mut state, request) = fixture();
        state.custody_receipts.get_mut("new").unwrap().view.bot_id = "900002".into();
        let before = serde_json::to_value(&state).unwrap();
        assert_eq!(
            switch_credential(&mut state, &request),
            Err(ByobError::Denied)
        );
        assert_eq!(serde_json::to_value(&state).unwrap(), before);
    }
}
