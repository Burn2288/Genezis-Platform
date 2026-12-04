//! Current stored authority under the original authenticated UOW, never body roles.
use super::grants::GrantMutation;
use super::{fixtures, model::*, policy};
use crate::mfa::step_up::{ActorBinding as StepActor, IntentBinding};
use crate::{
    command_dispatch::mfa::SyntheticRoster,
    identity::store::IdentityUnitOfWork,
    mfa::{
        MfaState,
        shared::{MfaError, MfaResult, MfaTime, VerifiedActor},
    },
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Operation {
    Prepare {
        mutation: GrantMutation,
    },
    Prove {
        challenge: String,
        factor: String,
        credential: String,
    },
    Approve {
        approval: String,
        factor: String,
        credential: String,
    },
    Mutate {
        mutation: GrantMutation,
        proof: Option<String>,
        approval: Option<String>,
    },
    Initialize,
    Status {
        project_id: String,
    },
    Act {
        action: Action,
        scope: Scope,
    },
}
#[derive(Clone, Serialize, Deserialize)]
struct Pending {
    mutation: GrantMutation,
    intent: IntentBinding,
    approval: String,
    authority_version: u64,
    scope: Scope,
}
#[derive(Clone, Default, Serialize, Deserialize)]
pub(crate) struct AuthorityDemo {
    pending: BTreeMap<String, Pending>,
}
fn mutation_intent(actor: &StepActor, plan: &super::grants::GrantPlan) -> MfaResult<IntentBinding> {
    let payload = deny(plan.intent_payload())?;
    IntentBinding::new(
        actor.clone(),
        plan.action().as_str(),
        plan.target_id(),
        plan.target_version()
            .to_string()
            .parse()
            .map_err(|_| MfaError::InvalidInput)?,
        &payload,
    )
}
fn deny<T, E>(v: Result<T, E>) -> MfaResult<T> {
    v.map_err(|_| MfaError::Denied)
}
pub(crate) async fn apply(
    uow: &mut IdentityUnitOfWork,
    actor: &VerifiedActor,
    roster: &SyntheticRoster,
    step_actor: &StepActor,
    peer: Option<&VerifiedActor>,
    state: &mut MfaState,
    operation: Operation,
    now: MfaTime,
    receipt_id: &str,
) -> MfaResult<Value> {
    actor.ensure_current(now)?;
    if !actor.matches_uow(uow) {
        return Err(MfaError::Denied);
    }
    match operation {
        Operation::Prepare { mutation } => {
            let plan = deny(super::grants::plan_mutation(
                &state.authority,
                actor,
                uow,
                mutation.clone(),
                now,
            ))?;
            let scope = plan.scope().clone();
            let reviewer = peer.ok_or(MfaError::Denied)?;
            deny(policy::authorize(
                &state.authority,
                reviewer,
                uow,
                Action::CapabilityDelegate,
                &scope,
                now,
            ))?;
            let intent = mutation_intent(step_actor, &plan)?;
            let until = actor.not_after().min(reviewer.not_after());
            let confirm = state
                .step_up
                .confirm_action(actor, intent.clone(), until, now)?;
            let challenge = state
                .step_up
                .begin(actor, &confirm.id, &intent, until, now)?;
            let approval = state
                .step_up
                .request_approval(actor, reviewer, &intent, until, now)?;
            state.authority_demo.pending.insert(
                challenge.id.clone(),
                Pending {
                    mutation,
                    intent,
                    approval: approval.id.clone(),
                    authority_version: state.authority.version,
                    scope,
                },
            );
            Ok(
                json!({"challenge":challenge.id,"approval":approval.id,"state_version":state.authority.version}),
            )
        }
        Operation::Prove {
            challenge,
            factor,
            credential,
        } => {
            let pending = state
                .authority_demo
                .pending
                .get(&challenge)
                .ok_or(MfaError::Denied)?;
            if pending.authority_version != state.authority.version {
                return Err(MfaError::Conflict);
            }
            let plan = deny(super::grants::plan_mutation(
                &state.authority,
                actor,
                uow,
                pending.mutation.clone(),
                now,
            ))?;
            let intent = mutation_intent(step_actor, &plan)?;
            if intent != pending.intent {
                return Err(MfaError::Conflict);
            }
            let proof = state.step_up.issue_proof(
                actor,
                &intent,
                &state.factors,
                &challenge,
                &factor,
                &credential,
                actor.not_after(),
                now,
            )?;
            Ok(json!({"proof":proof.id}))
        }
        Operation::Approve {
            approval,
            factor,
            credential,
        } => {
            let pending = state
                .authority_demo
                .pending
                .values()
                .find(|p| p.approval == approval)
                .ok_or(MfaError::Denied)?;
            if pending.authority_version != state.authority.version {
                return Err(MfaError::Conflict);
            }
            deny(policy::authorize(
                &state.authority,
                actor,
                uow,
                Action::CapabilityDelegate,
                &pending.scope,
                now,
            ))?;
            let result = state.step_up.decide_approval(
                actor,
                step_actor,
                &state.factors,
                &approval,
                &factor,
                &credential,
                true,
                actor.not_after(),
                now,
            )?;
            Ok(json!({"approval":result.id,"status":"APPROVED"}))
        }
        Operation::Mutate {
            mutation,
            proof,
            approval,
        } => {
            let plan = deny(super::grants::plan_mutation(
                &state.authority,
                actor,
                uow,
                mutation.clone(),
                now,
            ))?;
            let pending = state
                .authority_demo
                .pending
                .values()
                .find(|p| Some(p.approval.as_str()) == approval.as_deref())
                .ok_or(MfaError::Denied)?;
            if pending.authority_version != state.authority.version || pending.mutation != mutation
            {
                return Err(MfaError::Conflict);
            }
            let scope = plan.scope().clone();
            let reviewer = peer.ok_or(MfaError::Denied)?;
            deny(policy::authorize(
                &state.authority,
                reviewer,
                uow,
                Action::CapabilityDelegate,
                &scope,
                now,
            ))?;
            let approved = state
                .step_up
                .approvals
                .get(approval.as_deref().ok_or(MfaError::Denied)?)
                .and_then(|a| a.approved_by.as_ref())
                .ok_or(MfaError::Denied)?;
            if *approved != StepActor::from_actor(reviewer)? {
                return Err(MfaError::Denied);
            }
            let intent = mutation_intent(step_actor, &plan)?;
            let consumed = state.step_up.consume_for_mutation(
                actor,
                &intent,
                &state.factors,
                proof.as_deref(),
                approval.as_deref(),
                receipt_id,
                now,
            )?;
            if consumed.mutation_receipt_id != receipt_id || consumed.intent != intent {
                return Err(MfaError::Denied);
            }
            let outcome = deny(super::grants::apply_plan(
                &mut state.authority,
                actor,
                uow,
                plan,
                now,
            ))?;
            Ok(
                json!({"status":"MUTATED","outcome":outcome,"state_version":state.authority.version}),
            )
        }
        Operation::Initialize => {
            if actor.subject_id() != roster.target
                || actor.tenant_id() != Some(fixtures::PROJECT_A)
                || !state.authority.projects.is_empty()
                || !state.authority.grants.is_empty()
            {
                return Err(MfaError::Denied);
            }
            let prepared = fixtures::prepared(roster);
            deny(prepared.validate())?;
            // Provisioning explicit fixture grants; not role-to-authority conversion.
            deny(policy::authorize(
                &prepared,
                actor,
                uow,
                Action::ProjectRead,
                &Scope::Project {
                    project_id: fixtures::PROJECT_A.into(),
                },
                now,
            ))?;
            state.authority = prepared;
            Ok(
                json!({"status":"SYNTHETIC_FIXTURES_INITIALIZED","state_version":state.authority.version}),
            )
        }
        Operation::Status { project_id } => {
            let scope = Scope::Project {
                project_id: project_id.clone(),
            };
            // Moderators may hold a resource-scoped read grant only; they inspect that resource using act.
            let decision = deny(policy::authorize(
                &state.authority,
                actor,
                uow,
                Action::ProjectRead,
                &scope,
                now,
            ))?;
            Ok(
                json!({"state_version":state.authority.version,"role":decision.role,
                "project":state.authority.projects.get(&project_id),
                "memberships":state.authority.memberships.values().filter(|m|m.project_id==project_id).collect::<Vec<_>>(),
                "grants":state.authority.grants.values().filter(|g|g.scope.project_id()==project_id).collect::<Vec<_>>() }),
            )
        }
        Operation::Act { action, scope } => {
            let decision = deny(policy::authorize(
                &state.authority,
                actor,
                uow,
                action,
                &scope,
                now,
            ))?;
            // Protected form publication/delegation uses the separate exact-intent management path.
            if action.requires_step_up() {
                return Err(MfaError::Denied);
            }
            if action == Action::ModerationRestrict {
                let resource = scope.resource_id().ok_or(MfaError::Denied)?;
                let resource = state
                    .authority
                    .resources
                    .get_mut(resource)
                    .ok_or(MfaError::Denied)?;
                resource.version = resource.version.checked_add(1).ok_or(MfaError::Conflict)?;
                state.authority.version = state
                    .authority
                    .version
                    .checked_add(1)
                    .ok_or(MfaError::Conflict)?;
            }
            Ok(
                json!({"status":"AUTHORIZED","action":action,"scope":scope,"role":decision.role,"state_version":state.authority.version}),
            )
        }
    }
}
