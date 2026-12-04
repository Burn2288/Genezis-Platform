//! Finite owner-operated effect routes over existing closed peer APIs.
use super::{
    authorization,
    creation::{self, CreateRequest},
    executor::{self, ExecutionReceipt, PendingExecution},
    model::*,
    runner,
};
use crate::{
    byob::binding,
    command_dispatch::effect_outbox::Adapters,
    identity::store::IdentityUnitOfWork,
    mfa::{
        shared::{MfaError, MfaResult, VerifiedActor},
        store::LockedMfa,
    },
};
use serde::Deserialize;
use serde_json::{Value, json};
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Request {
    EffectOutbox { command: Command },
}
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Command {
    Start {
        attempt: runner::AttemptSelector,
    },
    Complete {
        attempt: runner::AttemptSelector,
    },
    Create {
        grant_id: String,
        resource_id: String,
        request: CreateRequest,
    },
    Pick {
        limit: usize,
    },
    Claim {
        operation_id: String,
    },
    Read {
        operation_id: String,
    },
    List {
        project_id: String,
    },
    Cancel {
        operation_id: String,
        expected_version: u64,
    },
}
pub(crate) struct Outcome {
    pub(crate) detail: Value,
    pub(crate) pending: Option<PendingExecution>,
}
fn d<T, E>(v: Result<T, E>) -> MfaResult<T> {
    v.map_err(|_| MfaError::Denied)
}
fn view(s: &OutboxState, op_id: &str, ad: &Adapters) -> MfaResult<Value> {
    let op = s.operations.get(op_id).ok_or(MfaError::Denied)?;
    let effect = s.effects.get(&op.effect_id).ok_or(MfaError::Denied)?;
    let attempts: Vec<_> = effect
        .attempt_ids
        .iter()
        .filter_map(|id| s.attempts.get(id))
        .collect();
    Ok(
        json!({"operation":op,"effect":effect,"action":s.actions.get(&op.action_id),"attempts":attempts,"adapter_calls":ad.executor.calls(&effect.id)}),
    )
}
#[allow(clippy::too_many_arguments)]
pub(crate) async fn apply(
    u: &mut IdentityUnitOfWork,
    a: &VerifiedActor,
    ad: &Adapters,
    locked: &mut LockedMfa,
    request: Request,
    input_receipt: Option<ExecutionReceipt>,
) -> MfaResult<Outcome> {
    let c = u.db_utc().await.map_err(|_| MfaError::StorageUnavailable)?;
    a.ensure_current(c.value())?;
    if !a.matches_uow(u) || !locked.matches_uow(u) {
        return Err(MfaError::Denied);
    }
    let s = &mut locked.state;
    let Request::EffectOutbox { command } = request;
    if input_receipt.is_some() != matches!(&command, Command::Complete { .. }) {
        return Err(MfaError::Denied);
    }
    let mut pending = None;
    let detail = match command {
        Command::Start { attempt } => {
            let op = s
                .effect_outbox
                .operations
                .get(&attempt.operation_id)
                .ok_or(MfaError::Denied)?
                .clone();
            let effect = s
                .effect_outbox
                .effects
                .get(&op.effect_id)
                .ok_or(MfaError::Denied)?
                .clone();
            let permit=authorization::for_dispatch(
                &effect,
                &s.authority,
                &s.byob,
                &s.event_inbox,
                &ad.custody,
                a,
                u,
                &c,
            );
            let kill=crate::rule_automation::kill::ensure_effect(&s.automation_kill,&effect);
            match (permit,kill) {
                (Ok(permit),Ok(())) => {
                    pending = Some(d(runner::start_send(
                        &mut s.effect_outbox,
                        &attempt,
                        &permit,
                        &s.automation_kill,
                        a,
                        u,
                        &c,
                    ))?);
                    json!({"dispatch":"SEND_STARTED","attempt":attempt})
                }
                _ => {
                    let operation = d(runner::cancel_unsent(
                        &mut s.effect_outbox,
                        &op.id,
                        op.version,
                        a,
                        u,
                        &c,
                    ))?;
                    json!({"dispatch":"BLOCKED_CURRENT_SOURCE","operation":operation})
                }
            }
        }
        Command::Complete { attempt } => {
            let receipt = input_receipt.ok_or(MfaError::Denied)?;
            if receipt.identity().operation_id != attempt.operation_id
                || receipt.identity().attempt_id != attempt.attempt_id
                || receipt.identity().fence != attempt.fence
            {
                return Err(MfaError::Denied);
            }
            d(runner::complete(&mut s.effect_outbox, &receipt, a, u, &c))?;
            view(&s.effect_outbox, &attempt.operation_id, ad)?
        }
        Command::Create {
            grant_id,
            resource_id,
            request,
        } => {
            let request = creation::parse_request(&d(serde_json::to_vec(&request))?)?;
            let provider_user_id=match &request.intent{
                EffectIntent::SyntheticModeration{provider_user_id}=>provider_user_id,
                _=>return Err(MfaError::Denied), // No client-fabricated causal admission.
            };
            executor::scenario_for_user(provider_user_id).ok_or(MfaError::Denied)?;
            let digest = creation::normalized_digest(&request)?;
            let permit = d(authorization::for_creation(
                &s.authority,
                &s.byob,
                &s.event_inbox,
                &ad.custody,
                a,
                u,
                &grant_id,
                &resource_id,
                &request.intent,
                &digest,
                request.causation.as_ref(),
                &c,
            ))?;
            json!({"created":creation::create(&mut s.effect_outbox,&s.event_inbox,&request,&permit,u,&c)?})
        }
        Command::Pick { limit } => {
            json!({"pending":d(runner::pick_pending(&s.effect_outbox,a,u,&c,limit))?})
        }
        Command::Claim { operation_id } => {
            json!({"prepared":d(runner::claim(&mut s.effect_outbox,&operation_id,a,u,&c))?})
        }
        Command::Cancel {
            operation_id,
            expected_version,
        } => {
            let effect = s
                .effect_outbox
                .operations
                .get(&operation_id)
                .and_then(|op| s.effect_outbox.effects.get(&op.effect_id))
                .ok_or(MfaError::Denied)?;
            d(binding::authorize_owner(
                &s.authority,
                a,
                u,
                &effect.authority.coordinates.project_id,
                c.value(),
            ))?;
            json!({"operation":d(runner::cancel_unsent(&mut s.effect_outbox,&operation_id,expected_version,a,u,&c))?})
        }
        Command::Read { operation_id } => {
            let effect = s
                .effect_outbox
                .operations
                .get(&operation_id)
                .and_then(|op| s.effect_outbox.effects.get(&op.effect_id))
                .ok_or(MfaError::Denied)?;
            d(binding::authorize_owner(
                &s.authority,
                a,
                u,
                &effect.authority.coordinates.project_id,
                c.value(),
            ))?;
            view(&s.effect_outbox, &operation_id, ad)?
        }
        Command::List { project_id } => {
            d(binding::authorize_owner(
                &s.authority,
                a,
                u,
                &project_id,
                c.value(),
            ))?;
            let ids: Vec<_> = s
                .effect_outbox
                .operations
                .values()
                .filter(|op| {
                    s.effect_outbox
                        .effects
                        .get(&op.effect_id)
                        .is_some_and(|e| e.authority.coordinates.project_id == project_id)
                })
                .map(|op| op.id.as_str())
                .collect();
            let views = ids
                .into_iter()
                .map(|id| view(&s.effect_outbox, id, ad))
                .collect::<MfaResult<Vec<_>>>()?;
            json!({"operations":views})
        }
    };
    Ok(Outcome { detail, pending })
}
