//! Bounded orchestration; all authority and proof decisions use existing domains.
use super::{
    binding::{self, BindingMutation},
    custody::SyntheticToken,
    disconnect::{self,DisableRequest},
    resources::{self, ControlTarget},
};
use crate::{
    command_dispatch::{byob::Adapters, mfa::SyntheticRoster, project_team::Nominations},
    identity::{
        session::SessionPurpose,
        store::{DbUtc, IdentityUnitOfWork},
    },
    mfa::{
        MfaState,
        shared::{MfaError, MfaResult, VerifiedActor},
        step_up::{ActorBinding, IntentBinding},
        store::LockedMfa,
    },
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Mutation {
    Disconnect { mutation:DisableRequest },
    Intake {
        project_id: String,
        case_id: String,
    },
    Binding {
        mutation: BindingMutation,
    },
    Resource {
        evidence_id: String,
        expected_version: u64,
    },
}
#[derive(Clone, Serialize, Deserialize)]
struct Pending {
    mutation: Mutation,
    intent: IntentBinding,
    project_id: String,
    byob_version: u64,
    authority_version: u64,
    reviewer: String,
}
#[derive(Clone, Default, Serialize, Deserialize)]
pub(crate) struct DemoState {
    pending: BTreeMap<String, Pending>,
}
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Request {
    Byob { command: Operation },
}
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Operation {
    PrepareDisconnect { mutation:DisableRequest },
    PrepareIntake {
        project_id: String,
    },
    PrepareBinding {
        mutation: BindingMutation,
    },
    PrepareResource {
        evidence_id: String,
        expected_version: u64,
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
    Commit {
        challenge: String,
        proof: String,
        approval: String,
    },
    Intake {
        challenge: String,
        proof: String,
        approval: String,
    },
    Control {
        binding_id: String,
        resource_id: String,
    },
    List {
        project_id: String,
    },
    Rights {
        resource_id: String,
    },
    Status,
}
fn d<T, E>(v: Result<T, E>) -> MfaResult<T> {
    v.map_err(|_| MfaError::Denied)
}
fn receipt(
    s: &MfaState,
    m: &BindingMutation,
    a: &VerifiedActor,
    u: &IdentityUnitOfWork,
    ad: &Adapters,
    c: &DbUtc,
) -> MfaResult<super::custody::SealedCustodyReceipt> {
    let (id, project) = match m {
        BindingMutation::Stage {
            custody_receipt_id,
            project_id,
            ..
        } => (custody_receipt_id, project_id),
        BindingMutation::Activate { binding_id, .. } => {
            let b = s.byob.bindings.get(binding_id).ok_or(MfaError::Denied)?;
            (&b.custody_receipt_id, &b.project_id)
        }
    };
    d(ad.custody.resolve(id, a, u, project, c))
}
fn target(s: &MfaState, binding_id: &str, resource_id: &str) -> MfaResult<ControlTarget> {
    let b = s.byob.bindings.get(binding_id).ok_or(MfaError::Denied)?;
    Ok(ControlTarget {
        project_id: b.project_id.clone(),
        binding_id: b.id.clone(),
        binding_version: b.version,
        binding_epoch: b.epoch,
        bot_id: b.bot_id.clone(),
        resource_id: resource_id.into(),
        resource_version: 0,
    })
}
fn describe(
    s: &MfaState,
    m: &Mutation,
    a: &VerifiedActor,
    u: &IdentityUnitOfWork,
    ad: &Adapters,
    c: &DbUtc,
) -> MfaResult<(String, String, u64, Vec<u8>)> {
    match m {
        Mutation::Disconnect { mutation } => {
            let p=d(disconnect::plan_disable(&s.byob,&s.authority,a,u,mutation.clone(),c.value()))?;
            Ok((p.scope().project_id().into(),p.target_id().into(),p.target_version(),d(p.intent_payload())?))
        }
        Mutation::Intake {
            project_id,
            case_id,
        } => {
            d(binding::authorize_owner(
                &s.authority,
                a,
                u,
                project_id,
                c.value(),
            ))?;
            Ok((
                project_id.clone(),
                case_id.clone(),
                s.byob.version,
                d(serde_json::to_vec(&(
                    "private-intake-slot",
                    m,
                    s.byob.version,
                    s.authority.version,
                )))?,
            ))
        }
        Mutation::Binding { mutation } => {
            let seal = receipt(s, mutation, a, u, ad, c)?;
            let p = d(binding::plan_mutation(
                &s.byob,
                &s.authority,
                a,
                u,
                mutation.clone(),
                &seal,
                &ad.resources.verifying_key(),
                c,
            ))?;
            Ok((
                p.scope().project_id().into(),
                p.target_id().into(),
                p.target_version(),
                d(p.intent_payload())?,
            ))
        }
        Mutation::Resource {
            evidence_id,
            expected_version,
        } => {
            let t = d(resources::evidence_target(
                &s.byob,
                evidence_id,
                *expected_version,
            ))?;
            d(binding::authorize_owner(
                &s.authority,
                a,
                u,
                &t.project_id,
                c.value(),
            ))?;
            d(resources::load_control(
                &s.byob,
                &s.authority,
                a,
                u,
                evidence_id,
                *expected_version,
                &t,
                &ad.resources.verifying_key(),
                c.value(),
            ))?;
            let payload = d(serde_json::to_vec(&(
                d(resources::registration_intent_payload(&s.byob, &t))?,
                evidence_id,
                expected_version,
                s.authority.version,
            )))?;
            Ok((t.project_id, t.resource_id, s.byob.version, payload))
        }
    }
}
fn reviewer(
    a: &VerifiedActor,
    u: &IdentityUnitOfWork,
    r: &SyntheticRoster,
    n: &Nominations,
    s: &MfaState,
    project: &str,
    now: chrono::DateTime<chrono::Utc>,
) -> MfaResult<Option<String>> {
    a.ensure_current(now)?;
    if !a.matches_uow(u) {
        return Err(MfaError::Denied);
    }
    if a.purpose() == SessionPurpose::BootstrapRestricted {
        let source = n.get(a.subject_id()).ok_or(MfaError::Denied)?;
        if a.subject_id() != r.invited
            || a.bootstrap_nomination_id() != Some(source.nomination_id())
            || source.ensure_current(now).is_err()
        {
            return Err(MfaError::Denied);
        }
        Ok(Some(source.nomination_id().into()))
    } else {
        d(binding::authorize_owner(&s.authority, a, u, project, now))?;
        Ok(None)
    }
}
fn intent(
    s: &MfaState,
    m: &Mutation,
    a: &VerifiedActor,
    u: &IdentityUnitOfWork,
    ad: &Adapters,
    c: &DbUtc,
    control: Option<String>,
) -> MfaResult<(String, IntentBinding)> {
    let (project, target, version, payload) = describe(s, m, a, u, ad, c)?;
    let mut i = IntentBinding::new(
        ActorBinding::from_actor(a)?,
        "binding.manage",
        &target,
        d(version.to_string().parse())?,
        &payload,
    )?;
    i.project_control_nomination_id = control;
    Ok((project, i))
}
#[allow(clippy::too_many_arguments)]
pub(crate) async fn apply(
    u: &mut IdentityUnitOfWork,
    a: &VerifiedActor,
    step: &ActorBinding,
    peer: Option<&VerifiedActor>,
    r: &SyntheticRoster,
    n: &Nominations,
    ad: &Adapters,
    locked: &mut LockedMfa,
    request: Request,
    token: Option<SyntheticToken>,
    receipt_id: &str,
) -> MfaResult<Value> {
    let c = u.db_utc().await.map_err(|_| MfaError::StorageUnavailable)?;
    let now = c.value();
    a.ensure_current(now)?;
    if !a.matches_uow(u) || !locked.matches_uow(u) {
        return Err(MfaError::Denied);
    }
    let Request::Byob { command } = request;
    if token.is_some() != matches!(&command, Operation::Intake { .. }) {
        return Err(MfaError::Denied);
    }
    let s = &mut locked.state;
    let prepared = match &command {
        Operation::PrepareDisconnect { mutation } => Some(Mutation::Disconnect{mutation:mutation.clone()}),
        Operation::PrepareIntake { project_id } => Some(Mutation::Intake {
            project_id: project_id.clone(),
            case_id: crate::mfa::service::fresh("intake-slot")?,
        }),
        Operation::PrepareBinding { mutation } => Some(Mutation::Binding {
            mutation: mutation.clone(),
        }),
        Operation::PrepareResource {
            evidence_id,
            expected_version,
        } => Some(Mutation::Resource {
            evidence_id: evidence_id.clone(),
            expected_version: *expected_version,
        }),
        _ => None,
    };
    if let Some(mutation) = prepared {
        let (project, _, _, _) = describe(s, &mutation, a, u, ad, &c)?;
        let p = peer.ok_or(MfaError::Denied)?;
        let control = reviewer(p, u, r, n, s, &project, now)?;
        if p.subject_id() == a.subject_id() {
            return Err(MfaError::Denied);
        }
        let (_, i) = intent(s, &mutation, a, u, ad, &c, control)?;
        let mut until = a.not_after().min(p.not_after());
        if let Some(source) = n.get(p.subject_id()) {
            until = until.min(source.subject().expires_at());
        }
        let confirm = s.step_up.confirm_action(a, i.clone(), until, now)?;
        let challenge = s.step_up.begin(a, &confirm.id, &i, until, now)?;
        let approval = s.step_up.request_approval(a, p, &i, until, now)?;
        s.byob_demo.pending.insert(
            challenge.id.clone(),
            Pending {
                mutation,
                intent: i,
                project_id: project,
                byob_version: s.byob.version,
                authority_version: s.authority.version,
                reviewer: p.subject_id().into(),
            },
        );
        return Ok(json!({"challenge":challenge.id,"approval":approval.id}));
    }
    match command {
        Operation::Prove {
            challenge,
            factor,
            credential,
        } => {
            let p = s
                .byob_demo
                .pending
                .get(&challenge)
                .ok_or(MfaError::Denied)?;
            if p.byob_version != s.byob.version || p.authority_version != s.authority.version {
                return Err(MfaError::Conflict);
            }
            let (_, i) = intent(
                s,
                &p.mutation,
                a,
                u,
                ad,
                &c,
                p.intent.project_control_nomination_id.clone(),
            )?;
            if i != p.intent {
                return Err(MfaError::Conflict);
            }
            let proof = s.step_up.issue_proof(
                a,
                &i,
                &s.factors,
                &challenge,
                &factor,
                &credential,
                a.not_after(),
                now,
            )?;
            Ok(json!({"proof":proof.id}))
        }
        Operation::Approve {
            approval,
            factor,
            credential,
        } => {
            let stored = s.step_up.approvals.get(&approval).ok_or(MfaError::Denied)?;
            let p = s
                .byob_demo
                .pending
                .values()
                .find(|p| p.intent == stored.intent)
                .ok_or(MfaError::Denied)?;
            if p.byob_version != s.byob.version
                || p.authority_version != s.authority.version
                || p.reviewer != a.subject_id()
            {
                return Err(MfaError::Denied);
            }
            reviewer(a, u, r, n, s, &p.project_id, now)?;
            let result = s.step_up.decide_approval(
                a,
                step,
                &s.factors,
                &approval,
                &factor,
                &credential,
                true,
                a.not_after(),
                now,
            )?;
            Ok(json!({"approval":result.id,"status":"APPROVED"}))
        }
        Operation::Commit {
            challenge,
            proof,
            approval,
        }
        | Operation::Intake {
            challenge,
            proof,
            approval,
        } => {
            let pending = s
                .byob_demo
                .pending
                .get(&challenge)
                .ok_or(MfaError::Denied)?
                .clone();
            if pending.byob_version != s.byob.version
                || pending.authority_version != s.authority.version
            {
                return Err(MfaError::Conflict);
            }
            let p = peer.ok_or(MfaError::Denied)?;
            if pending.reviewer != p.subject_id() {
                return Err(MfaError::Denied);
            }
            let control = reviewer(p, u, r, n, s, &pending.project_id, now)?;
            let (_, i) = intent(s, &pending.mutation, a, u, ad, &c, control)?;
            if i != pending.intent {
                return Err(MfaError::Conflict);
            }
            let row = s.step_up.approvals.get(&approval).ok_or(MfaError::Denied)?;
            let projection = if p.purpose() == SessionPurpose::BootstrapRestricted {
                ActorBinding::project_restricted(p)?
            } else {
                ActorBinding::from_actor(p)?
            };
            if row.approved_by.as_ref() != Some(&projection) {
                return Err(MfaError::Denied);
            }
            let expiry = s
                .step_up
                .proofs
                .get(&proof)
                .ok_or(MfaError::Denied)?
                .expires_at
                .min(row.expires_at);
            s.step_up.consume_for_mutation(
                a,
                &i,
                &s.factors,
                Some(&proof),
                Some(&approval),
                receipt_id,
                now,
            )?;
            let out = match pending.mutation {
                Mutation::Disconnect { mutation } => {
                    if token.is_some(){return Err(MfaError::Denied)}
                    let p=d(disconnect::plan_disable(&s.byob,&s.authority,a,u,mutation,now))?;
                    json!({"binding":d(disconnect::apply_disable(&mut s.byob,&s.authority,a,u,p,now))?})
                }
                Mutation::Intake { project_id, .. } => {
                    let seal = d(ad.custody.intake(
                        token.ok_or(MfaError::Denied)?,
                        &ad.provider,
                        a,
                        u,
                        &project_id,
                        &c,
                        expiry,
                    ))?;
                    d(binding::record_custody_receipt(
                        &mut s.byob,
                        &s.authority,
                        a,
                        u,
                        &seal,
                        &c,
                    ))?;
                    json!({"custody_receipt":seal.view(),"secret_protected":ad.custody.secret_is_protected(&seal)})
                }
                Mutation::Binding { mutation } => {
                    if token.is_some() {
                        return Err(MfaError::Denied);
                    }
                    let seal = receipt(s, &mutation, a, u, ad, &c)?;
                    let plan = d(binding::plan_mutation(
                        &s.byob,
                        &s.authority,
                        a,
                        u,
                        mutation,
                        &seal,
                        &ad.resources.verifying_key(),
                        &c,
                    ))?;
                    json!({"binding":d(binding::apply_plan(&mut s.byob,&s.authority,a,u,plan,&seal,&ad.resources.verifying_key(),&c))?})
                }
                Mutation::Resource {
                    evidence_id,
                    expected_version,
                } => {
                    if token.is_some() {
                        return Err(MfaError::Denied);
                    }
                    let t = d(resources::evidence_target(
                        &s.byob,
                        &evidence_id,
                        expected_version,
                    ))?;
                    let verified = d(resources::load_control(
                        &s.byob,
                        &s.authority,
                        a,
                        u,
                        &evidence_id,
                        expected_version,
                        &t,
                        &ad.resources.verifying_key(),
                        now,
                    ))?;
                    json!({"resource":d(resources::register_resource(&mut s.byob,&s.authority,a,u,verified,now))?})
                }
            };
            s.byob_demo.pending.remove(&challenge);
            Ok(out)
        }
        Operation::Control {
            binding_id,
            resource_id,
        } => {
            let t = target(s, &binding_id, &resource_id)?;
            d(binding::authorize_owner(
                &s.authority,
                a,
                u,
                &t.project_id,
                now,
            ))?;
            let observation = d(ad.resources.observe(a, u, &t, now))?;
            let id = d(resources::record_control(
                &mut s.byob,
                &s.authority,
                a,
                u,
                &t,
                &ad.resources.verifying_key(),
                observation,
                now,
            ))?;
            Ok(json!({"evidence_id":id,"version":1,"independent_provider":true}))
        }
        Operation::List { project_id } => Ok(
            json!({"bindings":d(binding::list_bindings(&s.byob,&s.authority,a,u,&project_id,now))?,"resources":d(resources::list_resources(&s.byob,&s.authority,a,u,&project_id,now))?}),
        ),
        Operation::Rights { resource_id } => Ok(
            json!({"resource":d(resources::read_resource(&s.byob,&s.authority,a,u,&resource_id,now))?}),
        ),
        Operation::Status => {
            if a.purpose() != SessionPurpose::Standard {
                return Err(MfaError::Denied);
            }
            Ok(json!({"version":s.byob.version,"synthetic_only":true}))
        }
        _ => Err(MfaError::InvalidInput),
    }
}
