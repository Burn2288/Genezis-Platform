//! DEV15 two-phase LOCAL transfer. Source release disables management first;
//! target acceptance reuses the actual DEV14 binding activation plan/apply.
//! S4 consumes each owner's fresh exact-intent proof/independent approval and
//! commits these working copies with its actual audit/receipt in the SAME UOW.
//! No fabricated source actor, token authority, SQL or external outcome rewrite.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum TransferStatus {
    Released,
    Accepted,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct TransferRecord {
    pub(crate) id: String,
    pub(crate) version: u64,
    pub(crate) status: TransferStatus,
    pub(crate) source_project_id: String,
    pub(crate) source_binding_id: String,
    pub(crate) source_binding_version: u64,
    pub(crate) source_binding_epoch: u64,
    pub(crate) source_credential_epoch: u64,
    pub(crate) source_owner_id: String,
    pub(crate) source_membership_epoch: u64,
    pub(crate) source_ownership_epoch: u64,
    pub(crate) target_project_id: String,
    pub(crate) target_binding_id: String,
    pub(crate) target_binding_version: u64,
    pub(crate) target_ownership_epoch: u64,
    pub(crate) bot_id: String,
    pub(crate) release_receipt_id: String,
    pub(crate) acceptance_receipt_id: Option<String>,
    pub(crate) released_at: i64,
    pub(crate) expires_at: i64,
    pub(crate) accepted_at: Option<i64>,
}
/// S2 embeds `#[serde(default)] transfers: transfer::TransferState` in ByobState.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct TransferState {
    pub(crate) records: BTreeMap<String, TransferRecord>,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum TransferMutation {
    Release {
        source_binding_id: String,
        expected_source_version: u64,
        target_binding_id: String,
        expected_target_version: u64,
    },
    Accept {
        transfer_id: String,
        expected_transfer_version: u64,
        control_evidence_id: String,
        expected_control_version: u64,
    },
}

use super::{
    binding::{self, BindingMutation, BindingPlan},
    custody::SealedCustodyReceipt,
    model::{BindingStatus, ByobError, ByobResult, ByobState, next, valid_id},
};
use crate::{
    authority::{
        model::{Action, AuthorityState, ProjectStatus, Role, Scope, Status},
        policy,
    },
    identity::store::{DbUtc, IdentityUnitOfWork, UowBinding},
    mfa::shared::VerifiedActor,
};
use ed25519_dalek::VerifyingKey;

pub(crate) struct TransferPlan {
    request: TransferMutation,
    actor: String,
    session: String,
    binding: UowBinding,
    state_version: u64,
    authority_version: u64,
    scope: Scope,
    target_id: String,
    target_version: u64,
    activation: Option<BindingPlan>,
}
impl TransferPlan {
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
        serde_json::to_vec(&(
            "binding.transfer",
            self.state_version,
            self.authority_version,
            &self.request,
        ))
        .map_err(|_| ByobError::InvalidInput)
    }
}
#[derive(Clone, Debug, Serialize)]
pub(crate) struct TransferView {
    pub(crate) id: String,
    pub(crate) version: u64,
    pub(crate) status: TransferStatus,
    pub(crate) source_project_id: String,
    pub(crate) source_binding_id: String,
    pub(crate) target_project_id: String,
    pub(crate) target_binding_id: String,
    pub(crate) bot_id: String,
    pub(crate) expires_at: i64,
}
impl From<&TransferRecord> for TransferView {
    fn from(record: &TransferRecord) -> Self {
        Self {
            id: record.id.clone(),
            version: record.version,
            status: record.status,
            source_project_id: record.source_project_id.clone(),
            source_binding_id: record.source_binding_id.clone(),
            target_project_id: record.target_project_id.clone(),
            target_binding_id: record.target_binding_id.clone(),
            bot_id: record.bot_id.clone(),
            expires_at: record.expires_at,
        }
    }
}
fn current_clock(uow: &IdentityUnitOfWork, clock: &DbUtc) -> ByobResult<()> {
    if uow.matches_binding(clock.binding()) {
        Ok(())
    } else {
        Err(ByobError::Denied)
    }
}
fn check_release(
    state: &ByobState,
    authority: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    source_id: &str,
    source_version: u64,
    target_id: &str,
    target_version: u64,
    clock: &DbUtc,
) -> ByobResult<(Scope, String, u64)> {
    current_clock(uow, clock)?;
    state.validate_bindings()?;
    let source = state.bindings.get(source_id).ok_or(ByobError::Denied)?;
    binding::authorize_owner(authority, actor, uow, &source.project_id, clock.value())?;
    let target = state.bindings.get(target_id).ok_or(ByobError::Denied)?;
    if source.version != source_version
        || target.version != target_version
        || source_version == 0
        || target_version == 0
    {
        return Err(ByobError::Conflict);
    }
    if source.status != BindingStatus::Active
        || target.status != BindingStatus::Staged
        || source.bot_id != target.bot_id
        || source.project_id == target.project_id
        || authority
            .projects
            .get(&target.project_id)
            .is_none_or(|project| {
                project.status != ProjectStatus::Active
                    || project.ownership_epoch != target.ownership_epoch
            })
        || state.transfers.records.values().any(|record| {
            record.status == TransferStatus::Released
                && (record.source_binding_id == source_id || record.target_binding_id == target_id)
        })
    {
        return Err(ByobError::Denied);
    }
    Ok((
        Scope::Project {
            project_id: source.project_id.clone(),
        },
        source.id.clone(),
        source.version,
    ))
}

/// The saved source release is a committed authorization receipt. Acceptance
/// checks CURRENT source ownership/membership epochs and SAME current policy,
/// never reconstructing an authenticated actor from the stored source UID.
fn check_saved_release(
    state: &ByobState,
    authority: &AuthorityState,
    record: &TransferRecord,
    now: i64,
) -> ByobResult<()> {
    if record.status != TransferStatus::Released
        || record.accepted_at.is_some()
        || record.acceptance_receipt_id.is_some()
        || record.release_receipt_id.is_empty()
    {
        return Err(ByobError::Denied);
    }
    if now < record.released_at || now >= record.expires_at {
        return Err(ByobError::Expired);
    }
    let source = state
        .bindings
        .get(&record.source_binding_id)
        .ok_or(ByobError::Denied)?;
    let target = state
        .bindings
        .get(&record.target_binding_id)
        .ok_or(ByobError::Denied)?;
    if source.status != BindingStatus::Disabled
        || source.project_id != record.source_project_id
        || source.bot_id != record.bot_id
        || source.version != record.source_binding_version
        || source.epoch != record.source_binding_epoch
        || source.credential_epoch != record.source_credential_epoch
        || target.status != BindingStatus::Staged
        || target.project_id != record.target_project_id
        || target.version != record.target_binding_version
        || target.bot_id != record.bot_id
        || target.ownership_epoch != record.target_ownership_epoch
    {
        return Err(ByobError::Conflict);
    }
    let project = authority
        .projects
        .get(&record.source_project_id)
        .ok_or(ByobError::Denied)?;
    let member = authority
        .membership(&record.source_project_id, &record.source_owner_id)
        .ok_or(ByobError::Denied)?;
    if project.status != ProjectStatus::Active
        || project.owner_subject_id != record.source_owner_id
        || project.ownership_epoch != record.source_ownership_epoch
        || member.status != Status::Active
        || member.role != Role::Owner
        || member.epoch != record.source_membership_epoch
    {
        return Err(ByobError::Denied);
    }
    policy::authorize_member(
        authority,
        &member.subject_id,
        member.role,
        Action::BindingManage,
        &Scope::Project {
            project_id: project.id.clone(),
        },
        now,
    )
    .map_err(|_| ByobError::Denied)?;
    binding::ensure_bot_available(state, &record.bot_id, &record.target_binding_id)
}
fn acceptance_request(
    state: &ByobState,
    authority: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    id: &str,
    version: u64,
    evidence: &str,
    evidence_version: u64,
    clock: &DbUtc,
) -> ByobResult<BindingMutation> {
    current_clock(uow, clock)?;
    state.validate_bindings()?;
    let record = state.transfers.records.get(id).ok_or(ByobError::Denied)?;
    binding::authorize_owner(
        authority,
        actor,
        uow,
        &record.target_project_id,
        clock.value(),
    )?;
    if version == 0 || record.version != version {
        return Err(ByobError::Conflict);
    }
    check_saved_release(state, authority, record, clock.value().timestamp())?;
    Ok(BindingMutation::Activate {
        binding_id: record.target_binding_id.clone(),
        expected_version: record.target_binding_version,
        control_evidence_id: evidence.into(),
        expected_control_version: evidence_version,
    })
}

pub(crate) fn plan_mutation(
    state: &ByobState,
    authority: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    request: TransferMutation,
    receipt: Option<&SealedCustodyReceipt>,
    control_key: &VerifyingKey,
    clock: &DbUtc,
) -> ByobResult<TransferPlan> {
    let (scope, target_id, target_version, activation) = match &request {
        TransferMutation::Release {
            source_binding_id,
            expected_source_version,
            target_binding_id,
            expected_target_version,
        } => {
            let (scope, id, version) = check_release(
                state,
                authority,
                actor,
                uow,
                source_binding_id,
                *expected_source_version,
                target_binding_id,
                *expected_target_version,
                clock,
            )?;
            (scope, id, version, None)
        }
        TransferMutation::Accept {
            transfer_id,
            expected_transfer_version,
            control_evidence_id,
            expected_control_version,
        } => {
            let activate = acceptance_request(
                state,
                authority,
                actor,
                uow,
                transfer_id,
                *expected_transfer_version,
                control_evidence_id,
                *expected_control_version,
                clock,
            )?;
            let plan = binding::plan_mutation(
                state,
                authority,
                actor,
                uow,
                activate,
                receipt.ok_or(ByobError::Denied)?,
                control_key,
                clock,
            )?;
            (
                plan.scope().clone(),
                transfer_id.clone(),
                *expected_transfer_version,
                Some(plan),
            )
        }
    };
    Ok(TransferPlan {
        request,
        actor: actor.subject_id().into(),
        session: actor.session_id().into(),
        binding: uow.binding(),
        state_version: state.version,
        authority_version: authority.version,
        scope,
        target_id,
        target_version,
        activation,
    })
}

/// S4 supplies its actual immutable mutation receipt ID after validating and
/// consuming fresh proof/independent approval for plan.intent_payload(). Publish
/// the result only after the existing UOW confirms commit; rollback on any error.
pub(crate) fn apply_plan(
    state: &mut ByobState,
    authority: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    plan: TransferPlan,
    receipt: Option<&SealedCustodyReceipt>,
    control_key: &VerifyingKey,
    mutation_receipt_id: &str,
    clock: &DbUtc,
) -> ByobResult<TransferView> {
    valid_id(mutation_receipt_id)?;
    current_clock(uow, clock)?;
    if !uow.matches_binding(&plan.binding)
        || plan.actor != actor.subject_id()
        || plan.session != actor.session_id()
        || plan.state_version != state.version
        || plan.authority_version != authority.version
    {
        return Err(ByobError::Conflict);
    }
    let mut candidate = state.clone();
    let id = match &plan.request {
        TransferMutation::Release {
            source_binding_id,
            expected_source_version,
            target_binding_id,
            expected_target_version,
        } => {
            let current = check_release(
                &candidate,
                authority,
                actor,
                uow,
                source_binding_id,
                *expected_source_version,
                target_binding_id,
                *expected_target_version,
                clock,
            )?;
            if current != (plan.scope, plan.target_id, plan.target_version) {
                return Err(ByobError::Conflict);
            }
            let id = fresh_id()?;
            let target = candidate.bindings[target_binding_id].clone();
            let source = candidate
                .bindings
                .get_mut(source_binding_id)
                .ok_or(ByobError::Denied)?;
            source.status = BindingStatus::Disabled;
            source.version = next(source.version)?;
            source.epoch = next(source.epoch)?;
            source.credential_epoch = next(source.credential_epoch)?;
            let record = TransferRecord {
                id: id.clone(),
                version: 1,
                status: TransferStatus::Released,
                source_project_id: source.project_id.clone(),
                source_binding_id: source.id.clone(),
                source_binding_version: source.version,
                source_binding_epoch: source.epoch,
                source_credential_epoch: source.credential_epoch,
                source_owner_id: actor.subject_id().into(),
                source_membership_epoch: authority
                    .membership(&source.project_id, actor.subject_id())
                    .ok_or(ByobError::Denied)?
                    .epoch,
                source_ownership_epoch: source.ownership_epoch,
                target_project_id: target.project_id,
                target_binding_id: target.id,
                target_binding_version: target.version,
                target_ownership_epoch: target.ownership_epoch,
                bot_id: source.bot_id.clone(),
                release_receipt_id: mutation_receipt_id.into(),
                acceptance_receipt_id: None,
                released_at: clock.value().timestamp(),
                expires_at: clock
                    .value()
                    .timestamp()
                    .checked_add(900)
                    .ok_or(ByobError::InvalidInput)?,
                accepted_at: None,
            };
            if candidate
                .transfers
                .records
                .insert(id.clone(), record)
                .is_some()
            {
                return Err(ByobError::Conflict);
            }
            id
        }
        TransferMutation::Accept {
            transfer_id,
            expected_transfer_version,
            control_evidence_id,
            expected_control_version,
        } => {
            acceptance_request(
                &candidate,
                authority,
                actor,
                uow,
                transfer_id,
                *expected_transfer_version,
                control_evidence_id,
                *expected_control_version,
                clock,
            )?;
            if candidate.transfers.records[transfer_id].release_receipt_id == mutation_receipt_id {
                return Err(ByobError::Conflict);
            }
            binding::apply_plan(
                &mut candidate,
                authority,
                actor,
                uow,
                plan.activation.ok_or(ByobError::Denied)?,
                receipt.ok_or(ByobError::Denied)?,
                control_key,
                clock,
            )?;
            let record = candidate
                .transfers
                .records
                .get_mut(transfer_id)
                .ok_or(ByobError::Denied)?;
            record.status = TransferStatus::Accepted;
            record.version = next(record.version)?;
            record.acceptance_receipt_id = Some(mutation_receipt_id.into());
            record.accepted_at = Some(clock.value().timestamp());
            transfer_id.clone()
        }
    };
    candidate.version = next(candidate.version)?;
    candidate.validate_bindings()?;
    let result = TransferView::from(&candidate.transfers.records[&id]);
    *state = candidate;
    Ok(result)
}
fn fresh_id() -> ByobResult<String> {
    let mut bytes = [0u8; 16];
    getrandom::getrandom(&mut bytes).map_err(|_| ByobError::EntropyUnavailable)?;
    Ok(format!(
        "transfer-{}",
        bytes.iter().map(|b| format!("{b:02x}")).collect::<String>()
    ))
}

pub(crate) fn list_transfers(
    state: &ByobState,
    authority: &AuthorityState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    project_id: &str,
    clock: &DbUtc,
) -> ByobResult<Vec<TransferView>> {
    current_clock(uow, clock)?;
    binding::authorize_owner(authority, actor, uow, project_id, clock.value())?;
    Ok(state
        .transfers
        .records
        .values()
        .filter(|record| {
            record.source_project_id == project_id || record.target_project_id == project_id
        })
        .map(TransferView::from)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::super::model::BotBinding;
    use super::*;
    use crate::authority::model::{CapabilityGrant, Membership, Project};
    fn binding(id: &str, project: &str, status: BindingStatus) -> BotBinding {
        BotBinding {
            id: id.into(),
            project_id: project.into(),
            bot_id: "bot".into(),
            primary_resource_id: format!("r-{project}"),
            version: 2,
            epoch: 2,
            credential_epoch: 2,
            status,
            custody_receipt_id: format!("receipt-{project}"),
            staged_by: format!("owner-{project}"),
            audience: "aud".into(),
            ownership_epoch: 1,
            created_at: 1,
            activated_at: if status == BindingStatus::Staged {
                None
            } else {
                Some(2)
            },
            control_evidence_id: if status == BindingStatus::Staged {
                None
            } else {
                Some("evidence".into())
            },
        }
    }
    // Domain fixture only. S5 separately authenticates real owner Sessions/UOWs.
    fn fixture() -> (ByobState, AuthorityState, TransferRecord) {
        let mut state = ByobState::default();
        state.bindings.insert(
            "source".into(),
            binding("source", "p", BindingStatus::Disabled),
        );
        state.bindings.insert(
            "target".into(),
            binding("target", "q", BindingStatus::Staged),
        );
        let mut authority = AuthorityState::default();
        for id in ["p", "q"] {
            let owner = format!("owner-{id}");
            authority.projects.insert(
                id.into(),
                Project {
                    id: id.into(),
                    owner_subject_id: owner.clone(),
                    ownership_epoch: 1,
                    version: 1,
                    status: ProjectStatus::Active,
                },
            );
            authority.memberships.insert(
                owner.clone(),
                Membership {
                    id: owner.clone(),
                    subject_id: owner.clone(),
                    project_id: id.into(),
                    role: Role::Owner,
                    epoch: 1,
                    version: 1,
                    status: Status::Active,
                },
            );
            authority.grants.insert(
                id.into(),
                CapabilityGrant {
                    id: id.into(),
                    subject_id: owner.clone(),
                    scope: Scope::Project {
                        project_id: id.into(),
                    },
                    actions: [Action::BindingManage].into_iter().collect(),
                    delegable: true,
                    issuer_subject_id: owner,
                    parent_grant_id: None,
                    issuer_epoch: 1,
                    subject_epoch: 1,
                    ownership_epoch: 1,
                    version: 1,
                    status: Status::Active,
                    expires_at: None,
                },
            );
        }
        let record = TransferRecord {
            id: "transfer".into(),
            version: 1,
            status: TransferStatus::Released,
            source_project_id: "p".into(),
            source_binding_id: "source".into(),
            source_binding_version: 2,
            source_binding_epoch: 2,
            source_credential_epoch: 2,
            source_owner_id: "owner-p".into(),
            source_membership_epoch: 1,
            source_ownership_epoch: 1,
            target_project_id: "q".into(),
            target_binding_id: "target".into(),
            target_binding_version: 2,
            target_ownership_epoch: 1,
            bot_id: "bot".into(),
            release_receipt_id: "committed-release".into(),
            acceptance_receipt_id: None,
            released_at: 10,
            expires_at: 910,
            accepted_at: None,
        };
        (state, authority, record)
    }
    #[test]
    fn saved_release_requires_disabled_source_and_current_owner_authority() {
        let (mut state, mut authority, record) = fixture();
        check_saved_release(&state, &authority, &record, 100).unwrap();
        state.bindings.get_mut("source").unwrap().status = BindingStatus::Active;
        assert_eq!(
            check_saved_release(&state, &authority, &record, 100),
            Err(ByobError::Conflict)
        );
        state.bindings.get_mut("source").unwrap().status = BindingStatus::Disabled;
        authority.grants.get_mut("p").unwrap().status = Status::Revoked;
        assert_eq!(
            check_saved_release(&state, &authority, &record, 100),
            Err(ByobError::Denied)
        );
    }
    #[test]
    fn release_is_addressed_expiring_one_use_and_has_no_active_overlap() {
        let (mut state, authority, mut record) = fixture();
        let decoded: TransferRecord =
            serde_json::from_str(&serde_json::to_string(&record).unwrap()).unwrap();
        assert_eq!(decoded, record);
        assert_eq!(
            check_saved_release(&state, &authority, &record, 910),
            Err(ByobError::Expired)
        );
        state.bindings.insert(
            "other".into(),
            binding("other", "third", BindingStatus::Active),
        );
        assert_eq!(
            check_saved_release(&state, &authority, &record, 100),
            Err(ByobError::Conflict)
        );
        state.bindings.remove("other");
        record.status = TransferStatus::Accepted;
        record.accepted_at = Some(100);
        record.acceptance_receipt_id = Some("accepted".into());
        assert_eq!(
            check_saved_release(&state, &authority, &record, 101),
            Err(ByobError::Denied)
        );
    }
}
