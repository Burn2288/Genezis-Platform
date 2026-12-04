//! Current-authorized saved rules / immutable input / read-only preview DATA.
use super::{
    evaluator,
    limits::{self, Budget},
    model::{RuleVersion, SavedRule},
    plan,
    shared::{InputFixture, SavedInput, TrustedInput},
    syntax,
};
use crate::{
    authority::{
        model::{Action, Scope},
        policy,
    },
    byob::{binding, rotation::ActiveCredentialExpectation},
    command_dispatch::rules::Adapters,
    event_inbox::{model::SyntheticUpdate, shared::ResolvedIngress},
    identity::store::{DbUtc, IdentityUnitOfWork},
    mfa::{
        MfaState,
        shared::{MfaError, MfaResult, VerifiedActor},
        store::LockedMfa,
    },
};
use serde::Deserialize;
use serde_json::{Value, json};
pub(crate) enum Request {
    Rules { command: Command },
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Selector {
    rule_id: String,
    version: RuleVersion,
}
pub(crate) enum Command {
    Save {
        rule_json: String,
    },
    Read {
        rule_id: String,
        version: RuleVersion,
    },
    List {
        resource_id: String,
    },
    Observe {
        source_event_id: String,
        fixture: InputFixture,
    },
    Input {
        input_id: String,
    },
    Preview {
        rules: Vec<Selector>,
        input_id: String,
    },
}
// Do not use internally tagged enums here: their Content buffer cannot preserve
// RuleVersion's RawValue numbers. Keep the command's original JSON until a
// closed, variant-specific STRUCT decodes directly from the JSON deserializer.
impl<'de> Deserialize<'de> for Request {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        enum Op {
            #[serde(rename = "rules")]
            Rules,
        }
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Wire {
            op: Op,
            command: Box<serde_json::value::RawValue>,
        }
        let Wire {
            op: Op::Rules,
            command,
        } = Wire::deserialize(deserializer)?;
        let command = Command::decode(command.get()).map_err(serde::de::Error::custom)?;
        Ok(Self::Rules { command })
    }
}
impl Command {
    fn decode(raw: &str) -> Result<Self, serde_json::Error> {
        #[derive(Deserialize)]
        #[serde(rename_all = "snake_case")]
        enum Kind {
            Save,
            Read,
            List,
            Observe,
            Input,
            Preview,
        }
        // Probe only selects the concrete closed struct below. It never decodes
        // versions or accepts the request: the second pass rejects unknown and
        // duplicate fields, including fields belonging to another command kind.
        #[derive(Deserialize)]
        struct Probe {
            kind: Kind,
        }
        macro_rules! wire {
            ($name:ident { $($field:ident : $ty:ty),* }) => {
                #[derive(Deserialize)]
                #[serde(deny_unknown_fields)]
                struct $name { kind: Kind, $($field: $ty),* }
                let $name { kind: _, $($field),* } = serde_json::from_str(raw)?;
            };
        }
        Ok(match serde_json::from_str::<Probe>(raw)?.kind {
            Kind::Save => {
                wire!(Save { rule_json: String });
                Self::Save { rule_json }
            }
            Kind::Read => {
                wire!(Read {
                    rule_id: String,
                    version: RuleVersion
                });
                Self::Read { rule_id, version }
            }
            Kind::List => {
                wire!(List {
                    resource_id: String
                });
                Self::List { resource_id }
            }
            Kind::Observe => {
                wire!(Observe {
                    source_event_id: String,
                    fixture: InputFixture
                });
                Self::Observe {
                    source_event_id,
                    fixture,
                }
            }
            Kind::Input => {
                wire!(Input { input_id: String });
                Self::Input { input_id }
            }
            Kind::Preview => {
                wire!(Preview { rules: Vec<Selector>, input_id: String });
                Self::Preview { rules, input_id }
            }
        })
    }
}
pub(crate) struct Outcome {
    pub(crate) detail: Value,
    pub(crate) mutated: bool,
}
fn d<T, E>(v: Result<T, E>) -> MfaResult<T> {
    v.map_err(|_| MfaError::Denied)
}
pub(crate) fn key(project: &str, id: &str, version: &RuleVersion) -> MfaResult<String> {
    d(serde_json::to_string(&(project, id, version.canonical())))
}
pub(crate) fn resource<'a>(
    s: &'a MfaState,
    a: &'a VerifiedActor,
    u: &IdentityUnitOfWork,
    ad: &'a Adapters,
    id: &str,
    c: &DbUtc,
) -> MfaResult<ResolvedIngress<'a>> {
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
            resource_id: id.into(),
        },
        c.value(),
    ))?;
    let r = s.byob.resources.records.get(id).ok_or(MfaError::Denied)?;
    let b = s
        .byob
        .bindings
        .get(&r.target.binding_id)
        .ok_or(MfaError::Denied)?;
    let expected = ActiveCredentialExpectation {
        binding_id: b.id.clone(),
        custody_receipt_id: b.custody_receipt_id.clone(),
        binding_epoch: b.epoch,
        credential_epoch: b.credential_epoch,
    };
    ad.ingress.resolve(
        &s.byob,
        &s.authority,
        &ad.custody,
        a,
        u,
        expected,
        &r.provider_chat_id,
        c,
    )
}
pub(crate) fn input<'a>(
    s: &'a MfaState,
    a: &'a VerifiedActor,
    u: &IdentityUnitOfWork,
    ad: &'a Adapters,
    saved: &SavedInput,
    c: &DbUtc,
) -> MfaResult<TrustedInput> {
    let context = resource(s, a, u, ad, &saved.coordinates.resource_id, c)?;
    context.ensure_for(&saved.coordinates, u, c)?;
    let source = s
        .event_inbox
        .records
        .get(&saved.source_event_id)
        .ok_or(MfaError::Denied)?;
    let SyntheticUpdate::MembershipSnapshot {
        provider_user_id, ..
    } = &source.update;
    if source.quarantined
        || source.coordinates != saved.coordinates
        || source.normalized_digest != saved.source_digest
        || provider_user_id != &saved.subject_id
    {
        return Err(MfaError::Denied);
    }
    let trusted = TrustedInput::from_saved(saved);
    if let Some(text) = trusted.text() {
        d(limits::check_text(text))?;
    }
    Ok(trusted)
}
#[allow(clippy::too_many_arguments)]
pub(crate) async fn apply(
    u: &mut IdentityUnitOfWork,
    a: &VerifiedActor,
    ad: &Adapters,
    locked: &mut LockedMfa,
    request: Request,
) -> MfaResult<Outcome> {
    let c = u.db_utc().await.map_err(|_| MfaError::StorageUnavailable)?;
    a.ensure_current(c.value())?;
    if !a.matches_uow(u) || !locked.matches_uow(u) {
        return Err(MfaError::Denied);
    }
    let project = a.tenant_id().ok_or(MfaError::Denied)?;
    let s = &mut locked.state;
    let Request::Rules { command } = request;
    let mut mutated = false;
    let detail = match command {
        Command::Save { rule_json } => {
            let validated = d(syntax::parse_rule(rule_json.as_bytes()))?;
            let spec = validated.spec();
            if spec.tenant_id != project {
                return Err(MfaError::Denied);
            }
            resource(s, a, u, ad, &spec.resource_id, &c)?;
            let mut budget = Budget::new();
            d(evaluator::validate_compilation(&validated, &mut budget))?;
            d(budget.finish())?;
            let id = key(project, &spec.rule_id, &spec.version)?;
            if s.rules.records.values().any(|r| {
                r.spec.tenant_id == project
                    && r.spec.rule_id == spec.rule_id
                    && r.spec.resource_id != spec.resource_id
            }) {
                return Err(MfaError::Conflict);
            }
            let saved = if let Some(saved) = s.rules.records.get(&id) {
                if saved.spec != *spec {
                    return Err(MfaError::Conflict);
                }
                saved.clone()
            } else {
                let saved = SavedRule {
                    spec: spec.clone(),
                    saved_at: c.value().timestamp(),
                };
                s.rules.records.insert(id, saved.clone());
                mutated = true;
                saved
            };
            json!({"rule":saved})
        }
        Command::Read { rule_id, version } => {
            let saved = s
                .rules
                .records
                .get(&key(project, &rule_id, &version)?)
                .ok_or(MfaError::Denied)?;
            resource(s, a, u, ad, &saved.spec.resource_id, &c)?;
            json!({"rule":saved})
        }
        Command::List { resource_id } => {
            resource(s, a, u, ad, &resource_id, &c)?;
            let rows: Vec<_> = s
                .rules
                .records
                .values()
                .filter(|r| r.spec.tenant_id == project && r.spec.resource_id == resource_id)
                .collect();
            json!({"rules":rows})
        }
        Command::Observe {
            source_event_id,
            fixture,
        } => {
            let source = s
                .event_inbox
                .records
                .get(&source_event_id)
                .ok_or(MfaError::Denied)?;
            if source.quarantined {
                return Err(MfaError::Denied);
            }
            let context = resource(s, a, u, ad, &source.coordinates.resource_id, &c)?;
            context.ensure_for(&source.coordinates, u, &c)?;
            let SyntheticUpdate::MembershipSnapshot {
                provider_user_id, ..
            } = &source.update;
            let saved = SavedInput {
                id: crate::mfa::service::fresh("dev18-input")?,
                source_event_id: source.event_id.clone(),
                source_digest: source.normalized_digest.clone(),
                coordinates: source.coordinates.clone(),
                subject_id: provider_user_id.clone(),
                fixture,
                observed_at: c.value().timestamp(),
            };
            let trusted = input(s, a, u, ad, &saved, &c)?;
            let view = json!({"input":saved,"event_type":trusted.event_type(),"text":trusted.text(),"fact_kind":trusted.fact_kind(),"fact_count":trusted.fact_count(),"notification_eligible":trusted.notification_eligible(),"is_newcomer":trusted.is_newcomer(),"is_bot":trusted.is_bot()});
            if s.rules_inputs
                .records
                .insert(saved.id.clone(), saved)
                .is_some()
            {
                return Err(MfaError::Conflict);
            }
            mutated = true;
            view
        }
        Command::Input { input_id } => {
            let saved = s
                .rules_inputs
                .records
                .get(&input_id)
                .ok_or(MfaError::Denied)?;
            let trusted = input(s, a, u, ad, saved, &c)?;
            json!({"input":saved,"event_type":trusted.event_type(),"text":trusted.text(),"fact_kind":trusted.fact_kind(),"fact_count":trusted.fact_count(),"notification_eligible":trusted.notification_eligible(),"is_newcomer":trusted.is_newcomer(),"is_bot":trusted.is_bot()})
        }
        Command::Preview { rules, input_id } => {
            d(limits::check_batch(rules.len()))?;
            let saved = s
                .rules_inputs
                .records
                .get(&input_id)
                .ok_or(MfaError::Denied)?;
            let trusted = input(s, a, u, ad, saved, &c)?;
            let mut results = Vec::new();
            let mut total = 0usize;
            for selector in rules {
                let saved = s
                    .rules
                    .records
                    .get(&key(project, &selector.rule_id, &selector.version)?)
                    .ok_or(MfaError::Denied)?;
                if saved.spec.tenant_id != trusted.tenant_id()
                    || saved.spec.resource_id != trusted.resource_id()
                {
                    return Err(MfaError::Denied);
                }
                let validated = d(syntax::validate(saved.spec.clone()))?;
                let mut budget = Budget::new();
                let matched = d(evaluator::evaluate(&validated, &trusted, &mut budget))?;
                let plan = d(plan::build_plan(
                    &validated.spec().actions,
                    matched,
                    &mut budget,
                ))?;
                total = total
                    .checked_add(plan.actions.len())
                    .ok_or(MfaError::Denied)?;
                d(limits::check_active_plan(total))?;
                let stats = d(budget.finish())?;
                results.push(json!({"rule_id":saved.spec.rule_id,"version":saved.spec.version,"plan":plan,"budget":stats}));
            }
            json!({"mode":"PREVIEW","input_id":trusted.event_id(),"tenant_id":trusted.tenant_id(),"resource_id":trusted.resource_id(),"subject_id":trusted.subject_id(),"results":results,"effects_created":0})
        }
    };
    Ok(Outcome { detail, mutated })
}

#[cfg(test)]
mod wire_decode_tests {
    use super::*;

    #[test]
    fn raw_rule_versions_survive_nested_read_and_preview() {
        for version in [
            "1",
            "1.0",
            "1e0",
            "184467440737095516160000000000000000001",
            "1e1000",
        ] {
            let expected: RuleVersion = serde_json::from_str(version).expect("direct S1 version");
            let read = format!(
                r#"{{"op":"rules","command":{{"kind":"read","rule_id":"r","version":{version}}}}}"#
            );
            let Request::Rules {
                command: Command::Read {
                    version: actual, ..
                },
            } = serde_json::from_str::<Request>(&read).expect("nested read")
            else {
                panic!("read kind")
            };
            assert_eq!(actual, expected);
            let preview = format!(
                r#"{{"op":"rules","command":{{"kind":"preview","rules":[{{"rule_id":"r","version":{version}}}],"input_id":"i"}}}}"#
            );
            let Request::Rules {
                command: Command::Preview { rules, .. },
            } = serde_json::from_str::<Request>(&preview).expect("nested preview")
            else {
                panic!("preview kind")
            };
            assert_eq!(rules[0].version, expected);
        }
        for version in ["0", "-1", "1.5", "1e-1", r#""1""#, "true", "null"] {
            for command in [
                format!(r#"{{"kind":"read","rule_id":"r","version":{version}}}"#),
                format!(
                    r#"{{"kind":"preview","rules":[{{"rule_id":"r","version":{version}}}],"input_id":"i"}}"#
                ),
            ] {
                let raw = format!(r#"{{"op":"rules","command":{command}}}"#);
                assert!(serde_json::from_str::<Request>(&raw).is_err());
            }
        }
        for raw in [
            r#"{"op":"rules","op":"rules","command":{"kind":"read","rule_id":"r","version":1}}"#,
            r#"{"op":"rules","command":{"kind":"read","rule_id":"r","version":1},"extra":0}"#,
            r#"{"op":"rules","command":{"kind":"read","kind":"read","rule_id":"r","version":1}}"#,
            r#"{"op":"rules","command":{"kind":"read","rule_id":"r","version":1,"version":2}}"#,
            r#"{"op":"rules","command":{"kind":"read","rule_id":"r","version":1,"input_id":"i"}}"#,
            r#"{"op":"rules","command":{"kind":"preview","rules":[{"rule_id":"r","version":1,"version":2}],"input_id":"i"}}"#,
            r#"{"op":"rules","command":{"kind":"preview","rules":[{"rule_id":"r","version":1,"extra":0}],"input_id":"i"}}"#,
        ] {
            assert!(serde_json::from_str::<Request>(raw).is_err());
        }
    }
}
