//! Trusted rule inputs from isolated fixtures or authenticated server observations.
use crate::event_inbox::shared::IngressCoordinates;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum InputFixture {
    MessageGreeting,
    MessageOther,
    MessageBudget,
    ModerationFact,
    MissingFields,
    ProviderMembershipPresent,
    ProviderMembershipAbsent,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SavedInput {
    pub(crate) id: String,
    pub(crate) source_event_id: String,
    pub(crate) source_digest: String,
    pub(crate) coordinates: IngressCoordinates,
    pub(crate) subject_id: String,
    pub(crate) fixture: InputFixture,
    pub(crate) observed_at: i64,
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct InputState {
    pub(crate) records: BTreeMap<String, SavedInput>,
}
/// No Deserialize/Clone or public constructor. S4 resolves CURRENT authenticated
/// server state + immutable saved observation before projecting this field view.
/// Pure evaluator receives ONLY this typed input, no DB/I/O/secret/actor ports.
pub(crate) struct TrustedInput {
    event_id: String,
    tenant_id: String,
    resource_id: String,
    subject_id: String,
    event_type: String,
    text: Option<String>,
    content_type: Option<String>,
    fact_kind: Option<String>,
    fact_count: Option<u64>,
    notification_eligible: Option<bool>,
    is_newcomer: Option<bool>,
    is_bot: Option<bool>,
}
impl TrustedInput {
    pub(crate) fn event_id(&self) -> &str {
        &self.event_id
    }
    pub(crate) fn tenant_id(&self) -> &str {
        &self.tenant_id
    }
    pub(crate) fn resource_id(&self) -> &str {
        &self.resource_id
    }
    pub(crate) fn subject_id(&self) -> &str {
        &self.subject_id
    }
    pub(crate) fn event_type(&self) -> &str {
        &self.event_type
    }
    pub(crate) fn text(&self) -> Option<&str> {
        self.text.as_deref()
    }
    pub(crate) fn content_type(&self) -> Option<&str> {
        self.content_type.as_deref()
    }
    pub(crate) fn fact_kind(&self) -> Option<&str> {
        self.fact_kind.as_deref()
    }
    pub(crate) fn fact_count(&self) -> Option<u64> {
        self.fact_count
    }
    pub(crate) fn notification_eligible(&self) -> Option<bool> {
        self.notification_eligible
    }
    pub(crate) fn is_newcomer(&self) -> Option<bool> {
        self.is_newcomer
    }
    pub(crate) fn is_bot(&self) -> Option<bool> {
        self.is_bot
    }
    pub(super) fn from_saved(saved: &SavedInput) -> Self {
        let mut v = Self {
            event_id: saved.id.clone(),
            tenant_id: saved.coordinates.project_id.clone(),
            resource_id: saved.coordinates.resource_id.clone(),
            subject_id: saved.subject_id.clone(),
            event_type: "MESSAGE".into(),
            text: None,
            content_type: None,
            fact_kind: None,
            fact_count: None,
            notification_eligible: None,
            is_newcomer: None,
            is_bot: None,
        };
        match saved.fixture {
            InputFixture::MessageGreeting => {
                v.text = Some("Hello GENEZIS synthetic world".into());
                v.content_type = Some("text".into());
                v.is_bot = Some(false);
            }
            InputFixture::MessageOther => {
                v.text = Some("Different synthetic message".into());
                v.content_type = Some("text".into());
                v.is_bot = Some(false);
            }
            InputFixture::MessageBudget => {
                v.text = Some("a".repeat(4096));
                v.content_type = Some("text".into());
            }
            InputFixture::ModerationFact => {
                v.event_type = "MODERATION_FACT".into();
                v.fact_kind = Some("SYNTHETIC_REVIEW_COUNT".into());
                v.fact_count = Some(6);
                v.notification_eligible = Some(true);
                v.is_newcomer = Some(false);
                v.is_bot = Some(false);
            }
            InputFixture::MissingFields => {},
            InputFixture::ProviderMembershipPresent | InputFixture::ProviderMembershipAbsent => {
                v.event_type = "MODERATION_FACT".into();
                v.fact_kind = Some(if saved.fixture == InputFixture::ProviderMembershipPresent {
                    "TELEGRAM_MEMBERSHIP_PRESENT"
                } else { "TELEGRAM_MEMBERSHIP_ABSENT" }.into());
                v.fact_count = Some(1);
                // No text/newcomer/bot/notification facts were observed.
            }
        }
        v
    }
}

use crate::{
    byob::custody::PrivateCustody,
    event_inbox::{shared::{LiveMembershipBatch,ResolvedIngress},model::{SyntheticUpdate,MembershipStatus},consumers::require_facts},
    identity::store::{IdentityUnitOfWork,DbUtc},
    mfa::{MfaState,shared::{VerifiedActor,MfaError,MfaResult}},
    authority::{model::{Action,Scope},policy},
};
/// Current private adapter contract, not HTTP facts or an authority boolean.
/// Normal implementation can only borrow an actually postcommit live batch.
pub(crate) trait CurrentRuleResolver {
    fn live_join_at(&self)->Option<i64> {None}
    fn vault(&self)->&PrivateCustody;
    fn is_live(&self)->bool;
    fn provider_update_id(&self)->Option<u64>;
    fn resolve<'a>(&'a self,s:&'a MfaState,a:&'a VerifiedActor,u:&IdentityUnitOfWork,id:&str,c:&DbUtc)->MfaResult<ResolvedIngress<'a>>;
}
pub(crate) struct LiveRulesContext<'a> {batch:&'a LiveMembershipBatch,vault:&'a PrivateCustody}
impl<'a> LiveRulesContext<'a> {
    pub(crate) fn new(batch:&'a LiveMembershipBatch,vault:&'a PrivateCustody)->Self {Self{batch,vault}}
}
impl CurrentRuleResolver for LiveRulesContext<'_> {
    fn live_join_at(&self)->Option<i64> {self.batch.live_join_at()}
    fn vault(&self)->&PrivateCustody {self.vault}
    fn is_live(&self)->bool {true}
    fn provider_update_id(&self)->Option<u64> {self.batch.update_id()}
    fn resolve<'a>(&'a self,s:&'a MfaState,a:&'a VerifiedActor,u:&IdentityUnitOfWork,id:&str,c:&DbUtc)->MfaResult<ResolvedIngress<'a>> {
        let resolved=self.batch.resolve(&s.byob,&s.authority,self.vault,a,u,c)?;
        if resolved.coordinates().resource_id!=id {return Err(MfaError::Denied)}
        Ok(resolved)
    }
}
fn d<T,E>(v:Result<T,E>)->MfaResult<T> {v.map_err(|_|MfaError::Denied)}
pub(crate) fn key(project:&str,id:&str,version:&super::model::RuleVersion)->MfaResult<String> {d(serde_json::to_string(&(project,id,version.canonical())))}
pub(crate) fn resource<'a>(s:&'a MfaState,a:&'a VerifiedActor,u:&IdentityUnitOfWork,ad:&'a impl CurrentRuleResolver,id:&str,c:&DbUtc)->MfaResult<ResolvedIngress<'a>> {
    let project=a.tenant_id().ok_or(MfaError::Denied)?;
    d(crate::byob::binding::authorize_owner(&s.authority,a,u,project,c.value()))?;
    d(policy::authorize(&s.authority,a,u,Action::BindingManage,&Scope::Resource{project_id:project.into(),resource_id:id.into()},c.value()))?;
    let resolved=ad.resolve(s,a,u,id,c)?;resolved.ensure_current(u,c)?;
    if resolved.coordinates().resource_id!=id || resolved.coordinates().project_id!=project {return Err(MfaError::Denied)}
    Ok(resolved)
}
pub(crate) fn input(s:&MfaState,a:&VerifiedActor,u:&IdentityUnitOfWork,ad:&impl CurrentRuleResolver,saved:&SavedInput,c:&DbUtc)->MfaResult<TrustedInput> {
    let context=resource(s,a,u,ad,&saved.coordinates.resource_id,c)?;context.ensure_for(&saved.coordinates,u,c)?;
    let source=s.event_inbox.records.get(&saved.source_event_id).ok_or(MfaError::Denied)?;
    let SyntheticUpdate::MembershipSnapshot{provider_user_id,membership,..}=&source.update;
    if source.quarantined || source.coordinates!=saved.coordinates || source.normalized_digest!=saved.source_digest
        || source.normalized_digest!=crate::event_inbox::ingress::normalized_digest(&source.update)?
        || provider_user_id!=&saved.subject_id {return Err(MfaError::Denied)}
    let provider_variant=matches!(saved.fixture,InputFixture::ProviderMembershipPresent|InputFixture::ProviderMembershipAbsent);
    if ad.is_live() {
        d(require_facts(&s.event_inbox,source))?;
        if source.event_id != saved.source_event_id || source.received_at != saved.observed_at
            || ad.provider_update_id()!=Some(source.update.update_id()) || !provider_variant
            || !matches!((membership,saved.fixture),(MembershipStatus::Present,InputFixture::ProviderMembershipPresent)|(MembershipStatus::Absent,InputFixture::ProviderMembershipAbsent))
        {return Err(MfaError::Denied)}
    } else if provider_variant {return Err(MfaError::Denied)}
    let trusted=TrustedInput::from_saved(saved);
    if let Some(text)=trusted.text() {d(super::limits::check_text(text))?;}
    Ok(trusted)
}
/// Save only actual immutable provider-derived membership DATA after committed
/// Inbox receive and both actual consumer results. No caller fact/fixture arm.
pub(crate) fn save_live_input(s:&mut MfaState,a:&VerifiedActor,u:&IdentityUnitOfWork,ad:&LiveRulesContext<'_>,event_id:&str,c:&DbUtc)->MfaResult<SavedInput> {
    use sha2::{Digest,Sha256};
    let source=s.event_inbox.records.get(event_id).ok_or(MfaError::Denied)?;
    if source.quarantined || ad.provider_update_id()!=Some(source.update.update_id()) {return Err(MfaError::Denied)}
    let context=resource(s,a,u,ad,&source.coordinates.resource_id,c)?;context.ensure_for(&source.coordinates,u,c)?;
    if source.event_id != event_id {return Err(MfaError::Denied)}
    let SyntheticUpdate::MembershipSnapshot{provider_user_id,membership,..}=&source.update;
    let fixture=match membership {MembershipStatus::Present=>InputFixture::ProviderMembershipPresent,MembershipStatus::Absent=>InputFixture::ProviderMembershipAbsent,_=>return Err(MfaError::Denied)};
    let digest=Sha256::digest(serde_json::to_vec(&(event_id,&source.normalized_digest,&source.coordinates)).map_err(|_|MfaError::Denied)?);
    let saved=SavedInput{id:format!("provider-input-{:x}",digest),source_event_id:source.event_id.clone(),source_digest:source.normalized_digest.clone(),coordinates:source.coordinates.clone(),subject_id:provider_user_id.clone(),fixture,observed_at:source.received_at};
    input(s,a,u,ad,&saved,c)?;
    if let Some(prior)=s.rules_inputs.records.get(&saved.id) {if prior!=&saved {return Err(MfaError::Conflict)}return Ok(prior.clone())}
    s.rules_inputs.records.insert(saved.id.clone(),saved.clone());Ok(saved)
}
/// Existing parser, compilation Budget and immutable save semantics, authorized
/// from the actual current resource. This saves config, never matched/plan DATA.
pub(crate) fn save_live_rule(s:&mut MfaState,a:&VerifiedActor,u:&IdentityUnitOfWork,ad:&LiveRulesContext<'_>,raw:&str,c:&DbUtc)->MfaResult<super::model::SavedRule> {
    let validated=d(super::syntax::parse_rule(raw.as_bytes()))?;let spec=validated.spec().clone();
    if a.tenant_id()!=Some(spec.tenant_id.as_str()) {return Err(MfaError::Denied)}
    if spec.actions.iter().any(|a|!matches!(a,super::model::RuleAction::Restrict{..})) {return Err(MfaError::Denied)}
    resource(s,a,u,ad,&spec.resource_id,c)?;
    let mut budget=super::limits::Budget::new();d(super::evaluator::validate_compilation(&validated,&mut budget))?;d(budget.finish())?;
    let id=key(&spec.tenant_id,&spec.rule_id,&spec.version)?;
    if s.rules.records.values().any(|r|r.spec.tenant_id==spec.tenant_id&&r.spec.rule_id==spec.rule_id&&r.spec.resource_id!=spec.resource_id){return Err(MfaError::Conflict)}
    if let Some(prior)=s.rules.records.get(&id){if prior.spec!=spec{return Err(MfaError::Conflict)}return Ok(prior.clone())}
    let saved=super::model::SavedRule{spec,saved_at:c.value().timestamp()};s.rules.records.insert(id,saved.clone());Ok(saved)
}

/// Membership may bypass evaluation only when both rule stores are clear.
/// A newer draft can hide a publication in the editor's latest state.
pub(crate) fn ft_observation_allowed(state: &MfaState, project: &str, resource: &str) -> bool {
    use crate::core_ops::rule_editor::model::RuleLifecycleState::Published;

    if project.trim().is_empty() || resource.trim().is_empty() {
        return false;
    }
    let matches = |tenant: &str, id: &str| tenant == project && id == resource;
    !state.rule_editor.rules.values().any(|rule| {
        let here = matches(&rule.tenant_id, &rule.resource_id);
        (here && (rule.published_version.is_some() || rule.latest_state == Published))
            || rule.versions.values().any(|version| {
                version.state == Published
                    && (here || matches(&version.tenant_id, &version.resource_id))
            })
    }) && !state.rules.records.values().any(|saved| {
        matches(&saved.spec.tenant_id, &saved.spec.resource_id)
    })
}

/// CR-09 keeps the active publication while a later draft is edited.
/// Callers authorize the resource and recheck the publication at E1 and E2.
fn current_publication(
    state: &MfaState,
    project: &str,
    resource: &str,
    id: &str,
    version: u64,
) -> MfaResult<(super::syntax::ValidatedRule, i64)> {
    use crate::core_ops::rule_editor::model::RuleLifecycleState as Lifecycle;

    let rule = state.rule_editor.rules.get(id).ok_or(MfaError::Denied)?;
    if rule.rule_id != id
        || rule.tenant_id != project
        || rule.resource_id != resource
        || rule.published_version != Some(version)
        || !match rule.latest_state {
            Lifecycle::Published => rule.current_version == version,
            Lifecycle::Draft => rule.current_version > version,
            Lifecycle::Disabled => false,
        }
    {
        return Err(MfaError::Denied);
    }
    let row = rule.versions.get(&version).ok_or(MfaError::Denied)?;
    if row.state != Lifecycle::Published
        || row.version != version
        || row.rule_id != id
        || row.tenant_id != project
        || row.resource_id != resource
        || row.community_id != rule.community_id
    {
        return Err(MfaError::Denied);
    }
    let validated = d(super::syntax::parse_rule(&d(serde_json::to_vec(&row.spec_json))?))?;
    let spec = validated.spec();
    let expected: super::model::RuleVersion = d(serde_json::from_str(&version.to_string()))?;
    if spec.rule_id != id
        || spec.tenant_id != project
        || spec.resource_id != resource
        || spec.version != expected
        || !spec.enabled
    {
        return Err(MfaError::Denied);
    }
    Ok((validated, row.saved_at_secs))
}

pub(crate) fn published_warning(
    state: &MfaState,
    project: &str,
    resource: &str,
    id: &str,
    version: u64,
) -> MfaResult<super::model::RuleSpec> {
    use super::model::{RuleAction, Trigger};
    let (validated, _) = current_publication(state, project, resource, id, version)?;
    let spec = validated.spec();
    if spec.trigger != Trigger::ModerationFact
        || !matches!(spec.actions.as_slice(), [RuleAction::Warn])
    {
        return Err(MfaError::Denied);
    }
    let mut budget = super::limits::Budget::new();
    d(super::evaluator::validate_compilation(&validated, &mut budget))?;
    d(budget.finish())?;
    Ok(spec.clone())
}

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
fn published_review(
    state: &MfaState,
    project: &str,
    resource: &str,
    id: &str,
    version: u64,
) -> MfaResult<(super::syntax::ValidatedRule, i64)> {
    use super::model::{RuleAction, Trigger};
    let (rule, saved_at) = current_publication(state, project, resource, id, version)?;
    if saved_at <= 0
        || rule.spec().trigger != Trigger::Message
        || !matches!(rule.spec().actions.as_slice(), [RuleAction::Review])
    {
        return Err(MfaError::Denied);
    }
    Ok((rule, saved_at))
}

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) fn check_published_review(
    state: &MfaState,
    project: &str,
    resource: &str,
    id: &str,
    version: u64,
) -> MfaResult<i64> {
    let (rule, saved_at) = published_review(state, project, resource, id, version)?;
    let mut budget = super::limits::Budget::new();
    d(super::evaluator::validate_compilation(&rule, &mut budget))?;
    d(budget.finish())?;
    Ok(saved_at)
}

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) fn evaluate_published_review(
    state: &MfaState,
    project: &str,
    resource: &str,
    id: &str,
    version: u64,
    event: &crate::core_ops::worker_bridge::review_message::ObservedMessage,
) -> MfaResult<bool> {
    let (rule, saved_at) = published_review(state, project, resource, id, version)?;
    if event.project_id() != project
        || event.resource_id() != resource
        || event.sent_at() < saved_at
        || event.event_id().is_empty()
        || event.subject_id().is_empty()
        || event.text().is_empty()
    {
        return Err(MfaError::Denied);
    }
    d(super::limits::check_text(event.text()))?;
    // No unobserved facts or subject attributes.
    let input = TrustedInput {
        event_id: event.event_id().into(),
        tenant_id: event.project_id().into(),
        resource_id: event.resource_id().into(),
        subject_id: event.subject_id().into(),
        event_type: "MESSAGE".into(),
        text: Some(event.text().into()),
        content_type: Some("text".into()),
        fact_kind: None,
        fact_count: None,
        notification_eligible: None,
        is_newcomer: None,
        is_bot: None,
    };
    let mut budget = super::limits::Budget::new();
    let matched = d(super::evaluator::evaluate(&rule, &input, &mut budget))?;
    d(budget.finish())?;
    Ok(matched)
}

pub(crate) fn save_published_warning(
    state: &mut MfaState,
    project: &str,
    resource: &str,
    id: &str,
    version: u64,
    clock: &DbUtc,
) -> MfaResult<()> {
    let spec = published_warning(state, project, resource, id, version)?;
    let slot = key(project, id, &spec.version)?;
    if state.rules.records.values().any(|r| {
        r.spec.tenant_id == project && r.spec.rule_id == id && r.spec.resource_id != resource
    }) {
        return Err(MfaError::Conflict);
    }
    if let Some(prior) = state.rules.records.get(&slot) {
        return if prior.spec == spec { Ok(()) } else { Err(MfaError::Conflict) };
    }
    state.rules.records.insert(slot, super::model::SavedRule {
        spec,
        saved_at: clock.value().timestamp(),
    });
    Ok(())
}

#[cfg(test)]
#[path = "ft_observation_tests.rs"]
mod ft_observation_tests;

#[test]
fn ft2012_only_published_warning() {
    use crate::core_ops::rule_editor::model::{RuleLifecycleState::*, RuleRecord, RuleVersionRecord};
    use serde_json::json;

    let mut state = MfaState::default();
    let row = RuleVersionRecord {
        rule_id: "rule-test".into(),
        tenant_id: "proj-test".into(),
        community_id: "comm-test".into(),
        resource_id: "res-test".into(),
        version: 10,
        state: Published,
        spec_json: json!({
            "ruleId":"rule-test", "tenantId":"proj-test", "resourceId":"res-test",
            "version":10, "enabled":true, "trigger":"MODERATION_FACT",
            "predicate":{"op":"eq","field":"fact.kind","value":"TELEGRAM_MEMBERSHIP_PRESENT"},
            "actions":[{"type":"warn"}], "limitsVersion":2, "priority":40
        }),
        saved_at_secs: 1,
        updated_by: "editor".into(),
        rolled_back_from_version: None,
    };
    state.rule_editor.rules.insert(row.rule_id.clone(), RuleRecord {
        rule_id: row.rule_id.clone(),
        tenant_id: row.tenant_id.clone(),
        community_id: row.community_id.clone(),
        resource_id: row.resource_id.clone(),
        current_version: 10,
        published_version: Some(10),
        latest_state: Published,
        versions: BTreeMap::from([(10, row)]),
    });
    let read = |s: &MfaState| published_warning(s, "proj-test", "res-test", "rule-test", 10);
    read(&state).unwrap();
    assert!(published_warning(&state, "proj-test", "other", "rule-test", 10).is_err());
    for (field, value) in [
        ("version", json!(9)),
        ("enabled", json!(false)),
        ("trigger", json!("MESSAGE")),
        ("actions", json!([{"type":"warn"},{"type":"review"}])),
    ] {
        let mut changed = state.clone();
        let rule = changed.rule_editor.rules.get_mut("rule-test").unwrap();
        rule.versions.get_mut(&10).unwrap().spec_json[field] = value;
        assert!(read(&changed).is_err());
    }
    state.rule_editor.rules.get_mut("rule-test").unwrap().published_version = None;
    assert!(read(&state).is_err());
}
