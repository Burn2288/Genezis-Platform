//! DEV19 two actual calls: reserve(E1) MUST commit before complete(E2) computes.
//! S4 gateway persists each mutation through existing GLOBAL MFA UOW/audit/receipt.
//! Reserve accepts saved selectors only; complete accepts only saved evaluation ID.
//! No caller root, tenant, subject, plan, budget result or kill/confirmed boolean.
use crate::rules::model::RuleVersion;
use serde::Deserialize;
use serde_json::Value;

pub(crate) enum Request {
    Reserve {
        rule_id: String,
        version: RuleVersion,
        input_id: String,
        grant_id: String,
    },
    Complete {
        evaluation_id: String,
    },
    Read {
        evaluation_id: String,
    },
    List {
        resource_id: String,
    },
}
/// Decode RuleVersion directly from its original JSON, NEVER tagged Content.
impl<'de> Deserialize<'de> for Request {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let raw = Box::<serde_json::value::RawValue>::deserialize(d)?;
        Self::decode(raw.get()).map_err(serde::de::Error::custom)
    }
}
impl Request {
    fn decode(raw: &str) -> Result<Self, serde_json::Error> {
        #[derive(Deserialize)]
        #[serde(rename_all = "snake_case")]
        enum Kind {
            Reserve,
            Complete,
            Read,
            List,
        }
        #[derive(Deserialize)]
        struct Probe {
            kind: Kind,
        }
        macro_rules! fields {
            ($name:ident {$($field:ident:$ty:ty),*})=>{
                #[derive(Deserialize)] #[serde(deny_unknown_fields)]
                struct $name {kind:Kind,$($field:$ty),*}
                let $name {kind:_,$($field),*}=serde_json::from_str(raw)?;
            }
        }
        Ok(match serde_json::from_str::<Probe>(raw)?.kind {
            Kind::Reserve => {
                fields!(Reserve {
                    rule_id: String,
                    version: RuleVersion,
                    input_id: String,
                    grant_id: String
                });
                Self::Reserve {
                    rule_id,
                    version,
                    input_id,
                    grant_id,
                }
            }
            Kind::Complete => {
                fields!(Complete {
                    evaluation_id: String
                });
                Self::Complete { evaluation_id }
            }
            Kind::Read => {
                fields!(Read {
                    evaluation_id: String
                });
                Self::Read { evaluation_id }
            }
            Kind::List => {
                fields!(List {
                    resource_id: String
                });
                Self::List { resource_id }
            }
        })
    }
}
pub(crate) struct Outcome {
    pub(crate) detail: Value,
    pub(crate) mutated: bool,
    pub(crate) pending: Option<super::ledger::PendingReservation>,
}
// S4 callable facade will be apply(&mut IdentityUnitOfWork,&VerifiedActor,
// &command_dispatch::rules::Adapters,&mut LockedMfa,Request)->MfaResult<Outcome>.
// S1 canonical state and S2 reserve/settle API are the only ledger; bridge.rs
// stages actual per-item Outbox records in a clone and publishes whole candidate.

// Concrete commit seam for S4: E1 Outcome.pending is a PendingReservation.
// AFTER the SAME kernel commit, release it using the actual CommitReceipt and
// keep the resulting CommittedReservation in a finite SERVER-owned cache keyed
// by evaluation ID. Complete selects and TAKES that move-only work once; pass
// it as Option<CommittedReservation> to apply. Never reconstruct work from the
// client evaluation ID. Lost work conservatively expires in S2; no re-evaluate.

use super::{bridge, ledger, model::*};
use crate::{
    authority::{
        model::{Action, Scope},
        policy,
    },
    byob::binding,
    command_dispatch::rules::Adapters,
    identity::store::{DbUtc, IdentityUnitOfWork},
    mfa::{
        MfaState,
        shared::{MfaError, MfaResult, VerifiedActor},
        store::LockedMfa,
    },
    rules::{service as rules_service, syntax},
};
use serde_json::json;
fn d<T, E>(v: Result<T, E>) -> MfaResult<T> {
    v.map_err(|_| MfaError::Denied)
}
fn visible(
    s: &MfaState,
    a: &VerifiedActor,
    u: &IdentityUnitOfWork,
    resource: &str,
    c: &DbUtc,
) -> MfaResult<()> {
    let project = a.tenant_id().ok_or(MfaError::Denied)?;
    d(binding::authorize_owner(
        &s.authority,
        a,
        u,
        project,
        c.value(),
    ))?;
    d(policy::authorize(
        &s.authority,
        a,
        u,
        Action::BindingManage,
        &Scope::Resource {
            project_id: project.into(),
            resource_id: resource.into(),
        },
        c.value(),
    ))?;
    Ok(())
}
/// Safe read DTO versions are canonical strings, never lossy Value/f64 numbers.
fn detail(s: &MfaState, id: &str) -> MfaResult<Value> {
    let e = s.causal.evaluations.get(id).ok_or(MfaError::Denied)?;
    let root = s.causal.roots.get(&e.root_id).ok_or(MfaError::Denied)?;
    let reservation = e
        .reservation_id
        .as_ref()
        .and_then(|id| s.causal.reservations.get(id));
    let commit = e.commit_id.as_ref().and_then(|id| s.causal.commits.get(id));
    let plan = commit
        .and_then(|c| c.plan_id.as_ref())
        .and_then(|id| s.causal.plans.get(id));
    let items: Vec<_> = plan
        .into_iter()
        .flat_map(|plan| plan.item_ids.iter())
        .filter_map(|id| s.causal.items.get(id))
        .collect();
    Ok(
        json!({"evaluation":{"id":e.id,"state":e.state,"root_id":e.root_id,
        "rule_id":e.key.rule_id,"rule_version":e.key.rule_version.canonical(),"input_id":e.key.input_id,
        "reservation_id":e.reservation_id,"commit_id":e.commit_id,"kill_epoch":e.kill_epoch},
        "root":{"id":root.id,"key":root.key,"source":root.source,"state":root.state,
        "created_at":root.created_at,"expires_at":root.expires_at,"compute_debited":root.compute_debited,
        "intents_committed":root.intents_committed,"events_committed":root.events_committed,"depth":root.depth},
        "reservation":reservation,"commit":commit,
        "plan":plan.map(|p|json!({"id":p.id,"state":p.state,"rule_id":p.rule.rule_id,
            "rule_version":p.rule.version.canonical(),"item_ids":p.item_ids,"kill_epoch":p.kill_epoch})),"items":items}),
    )
}
fn expire_due(s: &mut MfaState, id: &str, u: &IdentityUnitOfWork, c: &DbUtc) -> MfaResult<bool> {
    let evaluation = s.causal.evaluations.get(id).ok_or(MfaError::Denied)?;
    if evaluation.commit_id.is_some() {
        return Ok(false);
    }
    let Some(reservation_id) = &evaluation.reservation_id else {
        return Ok(false);
    };
    let reservation = s
        .causal
        .reservations
        .get(reservation_id)
        .ok_or(MfaError::Denied)?;
    if c.value().timestamp() < reservation.lease_until {
        return Ok(false);
    }
    let handle = ledger::ReservationHandle {
        root_id: evaluation.root_id.clone(),
        evaluation_id: evaluation.id.clone(),
        reservation_id: reservation.id.clone(),
        fence: reservation.fence,
    };
    d(ledger::stop_unmeasured(
        &mut s.causal,
        &handle,
        StopReason::LeaseExpired,
        u,
        c,
    ))?;
    Ok(true)
}
/// S4 calls twice in distinct committed UOWs. compute is unreachable without the
/// nonserializable actual E1 kernel-released work; a terminal replay never runs it.
pub(crate) async fn apply(
    u: &mut IdentityUnitOfWork,
    a: &VerifiedActor,
    ad: &Adapters,
    locked: &mut LockedMfa,
    request: Request,
    work: Option<ledger::CommittedReservation>,
) -> MfaResult<Outcome> {
    let clock = u.db_utc().await.map_err(|_| MfaError::StorageUnavailable)?;
    a.ensure_current(clock.value())?;
    if !a.matches_uow(u) || !locked.matches_uow(u) {
        return Err(MfaError::Denied);
    }
    let s = &mut locked.state;
    let mut pending = None;
    let mut mutated = false;
    let value = match request {
        Request::Reserve {
            rule_id,
            version,
            input_id,
            grant_id,
        } => {
            // Replay is a historical read, NOT renewed execution authority.
            // Return the original terminal/active identity after current scoped
            // visibility even when execution has since been stopped/revoked.
            let project = a.tenant_id().ok_or(MfaError::Denied)?;
            let key = EvaluationKey {
                tenant_id: project.into(),
                rule_id: rule_id.clone(),
                rule_version: version.clone(),
                input_id: input_id.clone(),
                mode: EvaluationMode::Execute,
            };
            if let Some(id) = s.causal.evaluation_keys.get(&key.storage_key()).cloned() {
                let prior = s.causal.evaluations.get(&id).ok_or(MfaError::Denied)?;
                visible(s, a, u, &prior.input.coordinates.resource_id, &clock)?;
                let changed = expire_due(s, &id, u, &clock)?;
                return Ok(Outcome {
                    detail: detail(s, &id)?,
                    mutated: changed,
                    pending: None,
                });
            }
            let context = bridge::resolve_source(
                s, a, u, ad, &rule_id, &version, &input_id, &grant_id, &clock,
            )?;
            let before = s.causal.clone();
            let admitted = d(ledger::reserve(&mut s.causal, &context, u, &clock))?;
            mutated = s.causal != before;
            let id = match admitted {
                ledger::ReserveOutcome::Admitted(new) => {
                    let id = new.handle().evaluation_id.clone();
                    pending = Some(new);
                    id
                }
                ledger::ReserveOutcome::Active(handle) => handle.evaluation_id,
                ledger::ReserveOutcome::Terminal(commit) | ledger::ReserveOutcome::Replay(commit) => commit.evaluation_id,
            };
            detail(s, &id)?
        }
        Request::Complete { evaluation_id } => {
            let e = s
                .causal
                .evaluations
                .get(&evaluation_id)
                .ok_or(MfaError::Denied)?;
            visible(s, a, u, &e.input.coordinates.resource_id, &clock)?;
            if e.key.tenant_id != a.tenant_id().ok_or(MfaError::Denied)? {
                return Err(MfaError::Denied);
            }
            if e.commit_id.is_none() {
                if let Some(work) = work {
                    if work.handle().evaluation_id != evaluation_id {
                        return Err(MfaError::Denied);
                    }
                    let measured = bridge::compute(work, s, a, u, ad, &clock);
                    let current = u.db_utc().await.map_err(|_| MfaError::StorageUnavailable)?;
                    bridge::settle_and_outbox(s, measured, a, u, ad, &current)?;
                    mutated = true;
                } else {
                    mutated = expire_due(s, &evaluation_id, u, &clock)?;
                }
            }
            detail(s, &evaluation_id)?
        }
        Request::Read { evaluation_id } => {
            let e = s
                .causal
                .evaluations
                .get(&evaluation_id)
                .ok_or(MfaError::Denied)?;
            visible(s, a, u, &e.input.coordinates.resource_id, &clock)?;
            if e.key.tenant_id != a.tenant_id().ok_or(MfaError::Denied)? {
                return Err(MfaError::Denied);
            }
            detail(s, &evaluation_id)?
        }
        Request::List { resource_id } => {
            visible(s, a, u, &resource_id, &clock)?;
            let rows = s
                .causal
                .evaluations
                .values()
                .filter(|e| {
                    Some(e.key.tenant_id.as_str()) == a.tenant_id()
                        && e.input.coordinates.resource_id == resource_id
                })
                .map(|e| detail(s, &e.id))
                .collect::<MfaResult<Vec<_>>>()?;
            json!({"evaluations":rows})
        }
    };
    Ok(Outcome {
        detail: value,
        mutated,
        pending,
    })
}
