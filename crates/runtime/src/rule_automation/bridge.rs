//! Whole-plan bridge, never an evaluator/ledger replacement or an executor call.
//! Only this module creates CausalAdmission AFTER actual current S2 settlement.
use crate::{
    effect_outbox::model::AutomationCorrelation,
    identity::store::{IdentityUnitOfWork, UowBinding},
    mfa::shared::{MfaError, MfaResult},
};
/// Move-only transaction-local proof of the exact admitted persisted plan item.
/// No Deserialize, public constructor, UID authority or request confirmation flag.
pub(crate) struct CausalAdmission {
    correlation: AutomationCorrelation,
    binding: UowBinding,
}
impl CausalAdmission {
    pub(crate) fn ensure_for(
        &self,
        uow: &IdentityUnitOfWork,
        correlation: &AutomationCorrelation,
    ) -> MfaResult<()> {
        if !uow.matches_binding(&self.binding) || &self.correlation != correlation {
            return Err(MfaError::Denied);
        }
        Ok(())
    }
}

use crate::{
    effect_outbox::model::AuthoritySnapshot,
    event_inbox::shared::IngressCoordinates,
    identity::store::DbUtc,
    rules::{
        model::{RuleAction, RuleVersion},
        shared::SavedInput,
    },
};
/// Created only after actual saved source/rule/current PDP+BYOB+kill resolution.
/// S2 uses this exact context for E1, not raw request RootKey or subject flags.
pub(crate) struct VerifiedEvaluationSource {
    source: super::model::SourceProvenance,
    rule: super::model::RuleIdentity,
    input: SavedInput,
    authority: AuthoritySnapshot,
    kill_epoch: u64,
    binding: UowBinding,
}
impl VerifiedEvaluationSource {
    pub(crate) fn source(&self) -> &super::model::SourceProvenance {
        &self.source
    }
    pub(crate) fn rule(&self) -> &super::model::RuleIdentity {
        &self.rule
    }
    pub(crate) fn input(&self) -> &SavedInput {
        &self.input
    }
    pub(crate) fn authority(&self) -> &AuthoritySnapshot {
        &self.authority
    }
    pub(crate) fn kill_epoch(&self) -> u64 {
        self.kill_epoch
    }
    pub(crate) fn lease_owner(&self) -> &str {
        &self.authority.session_id
    }
    pub(crate) fn ensure_for(&self, uow: &IdentityUnitOfWork, clock: &DbUtc) -> MfaResult<()> {
        if !uow.matches_binding(&self.binding) || !uow.matches_binding(clock.binding()) {
            return Err(MfaError::Denied);
        }
        Ok(())
    }
}
/// S1 needs Evaluation.authority:AuthoritySnapshot from this actual E1 source,
/// preserving exact initiating Session/pinned grant for E2 and later Outbox send.
/// S2 reserve accepts &VerifiedEvaluationSource, reads its DATA getters after
/// ensure_for, and stores the snapshot; no second actor/permission engine.
/// MeasuredEvaluation is consumed by S2 settle after this bridge actually runs
/// DEV18 evaluator+Budget. It has NO public constructor/Deserialize/Clone.
pub(crate) struct MeasuredEvaluation {
    handle: super::ledger::ReservationHandle,
    actions: Vec<RuleAction>,
    matched: bool,
    actual_units: Option<u64>,
    stop_reason: Option<super::model::StopReason>,
}
impl MeasuredEvaluation {
    pub(crate) fn handle(&self) -> &super::ledger::ReservationHandle {
        &self.handle
    }
    pub(crate) fn actions(&self) -> &[RuleAction] {
        &self.actions
    }
    pub(crate) fn matched(&self) -> bool {
        self.matched
    }
    pub(crate) fn actual_units(&self) -> Option<u64> {
        self.actual_units
    }
    pub(crate) fn completion_proven(&self) -> bool {
        self.actual_units.is_some()
    }
    pub(crate) fn stop_reason(&self) -> Option<super::model::StopReason> {
        self.stop_reason
    }
    pub(crate) fn generated_event_units(&self) -> u64 {
        if self.matched && self.stop_reason.is_none() {
            1
        } else {
            0
        }
    }
}

use crate::{
    effect_outbox::{
        authorization, creation,
        model::{Causation, EffectIntent},
    },
    event_inbox::model::SyntheticUpdate,
    identity::store::DbUtc as Clock,
    mfa::{MfaState, shared::VerifiedActor},
    rules::{evaluator, limits::Budget, plan, shared as rules_service, syntax},
};
use sha2::{Digest, Sha256};
/// Reconstruct the same typed intent for admission and read-only outbox lookup.
pub(crate) fn plan_request(
    evaluation: &super::model::Evaluation,
    item: &super::model::PlanItem,
) -> creation::CreateRequest {
    let correlation = AutomationCorrelation {
        root_id: evaluation.root_id.clone(),
        evaluation_id: evaluation.id.clone(),
        plan_id: item.plan_id.clone(),
        item_id: item.id.clone(),
        rule_id: evaluation.rule.rule_id.clone(),
        rule_version: evaluation.rule.version.canonical(),
        input_id: evaluation.input.id.clone(),
        kill_epoch: evaluation.kill_epoch,
    };
    let intent = EffectIntent::AutomaticRule {
        provider_user_id: item.subject_id.clone(),
        action: item.action.clone(),
        attribution: correlation,
    };
    let cause = Causation {
        event_id: evaluation.input.source_event_id.clone(),
        normalized_digest: evaluation.input.source_digest.clone(),
    };
    creation::CreateRequest {
        request_key: item.id.clone(),
        intent,
        causation: Some(cause),
    }
}

fn denied<T, E>(v: Result<T, E>) -> MfaResult<T> {
    v.map_err(|_| MfaError::Denied)
}
/// Reuses DEV18's actual saved input/resource/current owner resolver. Root source
/// is ORIGINAL Inbox, never a new synthetic input selector or rule version.
pub(crate) fn resolve_source(
    s: &MfaState,
    a: &VerifiedActor,
    u: &IdentityUnitOfWork,
    ad: &impl crate::rules::shared::CurrentRuleResolver,
    rule_id: &str,
    version: &RuleVersion,
    input_id: &str,
    grant_id: &str,
    c: &Clock,
) -> MfaResult<VerifiedEvaluationSource> {
    let project = a.tenant_id().ok_or(MfaError::Denied)?;
    let saved = s
        .rules_inputs
        .records
        .get(input_id)
        .ok_or(MfaError::Denied)?;
    let trusted = rules_service::input(s, a, u, ad, saved, c)?;
    let rule = s
        .rules
        .records
        .get(&rules_service::key(project, rule_id, version)?)
        .ok_or(MfaError::Denied)?;
    if rule.spec.tenant_id != trusted.tenant_id() || rule.spec.resource_id != trusted.resource_id()
    {
        return Err(MfaError::Denied);
    }
    // Recheck the exact editor publication both on reservation and on
    // settlement. A cached execution copy cannot authorize an old rule.
    if ad.is_live() && rule.spec.actions.iter().any(|a| matches!(a, RuleAction::Warn)) {
        use crate::core_ops::rule_editor::model::RuleEditorCapability::{RuleRead, RulePublish};
        if ![RuleRead, RulePublish].into_iter().all(|cap|
            s.rule_editor.has_capability(project, a.subject_id(), cap))
        {
            return Err(MfaError::Denied);
        }
        let published = s.rule_editor.rules.get(rule_id)
            .and_then(|r| r.published_version).ok_or(MfaError::Denied)?;
        let current = rules_service::published_warning(
            s, project, trusted.resource_id(), rule_id, published,
        )?;
        if current != rule.spec || &current.version != version {
            return Err(MfaError::Denied);
        }
    }
    let source = s
        .event_inbox
        .records
        .get(&saved.source_event_id)
        .ok_or(MfaError::Denied)?;
    let SyntheticUpdate::MembershipSnapshot {
        provider_user_id, ..
    } = &source.update;
    if source.quarantined
        || provider_user_id != trusted.subject_id()
        || source.normalized_digest != saved.source_digest
    {
        return Err(MfaError::Denied);
    }
    let kill = super::kill::current(&s.automation_kill, project, trusted.resource_id())?;
    super::kill::ensure_rule(
        &s.automation_kill,
        project,
        trusted.resource_id(),
        kill.epoch,
        rule_id, &version.canonical(),
    )?;
    let intent = if ad.is_live() {
        EffectIntent::Live {provider_user_id:trusted.subject_id().into(),action:crate::effect_outbox::model::LiveAction::RestrictChatMember{duration_seconds:30}}
    } else {EffectIntent::SyntheticModeration {provider_user_id:trusted.subject_id().into()}};
    let cause = Causation {
        event_id: source.event_id.clone(),
        normalized_digest: source.normalized_digest.clone(),
    };
    let req = creation::CreateRequest {
        request_key: "causal-source-check".into(),
        intent: intent.clone(),
        causation: Some(cause.clone()),
    };
    let digest = creation::normalized_digest(&req)?;
    let permit = denied(authorization::for_creation(
        &s.authority,
        &s.byob,
        &s.event_inbox,
        ad.vault(),
        a,
        u,
        grant_id,
        trusted.resource_id(),
        &intent,
        &digest,
        Some(&cause),
        c,
    ))?;
    permit.ensure_current(u, c).map_err(|_| MfaError::Denied)?;
    Ok(VerifiedEvaluationSource {
        source: super::model::SourceProvenance {
            source_event_id: source.event_id.clone(),
            source_digest: source.normalized_digest.clone(),
            coordinates: source.coordinates.clone(),
            subject_id: trusted.subject_id().into(),
            received_at: source.received_at,
        },
        rule: super::model::RuleIdentity {
            rule_id: rule.spec.rule_id.clone(),
            version: rule.spec.version.clone(),
            normalized_digest: format!(
                "{:x}",
                Sha256::digest(serde_json::to_vec(&rule.spec).map_err(|_| MfaError::Denied)?)
            ),
        },
        input: saved.clone(),
        authority: permit.snapshot().clone(),
        kill_epoch: kill.epoch,
        binding: u.binding(),
    })
}
impl MeasuredEvaluation {
    fn stopped(handle: super::ledger::ReservationHandle, reason: super::model::StopReason) -> Self {
        Self {
            handle,
            actions: Vec::new(),
            matched: false,
            actual_units: None,
            stop_reason: Some(reason),
        }
    }
}
/// Actual compute consumes actual kernel-released E1 work BY VALUE. It cannot be
/// rerun by re-deserializing an evaluation ID or caller-provided budget result.
pub(crate) fn compute(
    work: super::ledger::CommittedReservation,
    s: &MfaState,
    a: &VerifiedActor,
    u: &IdentityUnitOfWork,
    ad: &impl crate::rules::shared::CurrentRuleResolver,
    c: &Clock,
) -> MeasuredEvaluation {
    use super::model::{ReservationState, RootState, StopReason};
    let handle = work.handle().clone();
    let stop = |reason| MeasuredEvaluation::stopped(handle.clone(), reason);
    let Some(evaluation) = s.causal.evaluations.get(&handle.evaluation_id) else {
        return stop(StopReason::StaleSource);
    };
    let Some(root) = s.causal.roots.get(&handle.root_id) else {
        return stop(StopReason::StaleSource);
    };
    let Some(reservation) = s.causal.reservations.get(&handle.reservation_id) else {
        return stop(StopReason::StaleSource);
    };
    if reservation.state != ReservationState::Reserved
        || reservation.fence != handle.fence
        || reservation.evaluation_id != evaluation.id
        || evaluation.root_id != root.id
    {
        return stop(StopReason::StaleSource);
    }
    if c.value().timestamp() >= reservation.lease_until {
        return stop(StopReason::LeaseExpired);
    }
    if root.state != RootState::Open || c.value().timestamp() >= root.expires_at {
        return stop(StopReason::RootExpired);
    }
    if super::kill::ensure_rule(
        &s.automation_kill,
        &evaluation.key.tenant_id,
        &evaluation.input.coordinates.resource_id,
        evaluation.kill_epoch,
        &evaluation.rule.rule_id, &evaluation.rule.version.canonical(),
    )
    .is_err()
    {
        return stop(StopReason::KillSwitch);
    }
    let context = match resolve_source(
        s,
        a,
        u,
        ad,
        &evaluation.key.rule_id,
        &evaluation.key.rule_version,
        &evaluation.input.id,
        &evaluation.initiator.grant.id,
        c,
    ) {
        Ok(context) => context,
        Err(_) => return stop(StopReason::Authorization),
    };
    if context.authority != evaluation.initiator
        || context.input != evaluation.input
        || context.rule != evaluation.rule
        || context.source != root.source
        || context.kill_epoch != evaluation.kill_epoch
    {
        return stop(StopReason::StaleSource);
    }
    let Some(rule) = s.rules.records.get(&match rules_service::key(
        &evaluation.key.tenant_id,
        &evaluation.key.rule_id,
        &evaluation.key.rule_version,
    ) {
        Ok(key) => key,
        Err(_) => return stop(StopReason::StaleSource),
    }) else {
        return stop(StopReason::StaleSource);
    };
    let validated = match syntax::validate(rule.spec.clone()) {
        Ok(rule) => rule,
        Err(_) => return stop(StopReason::InvalidPlan),
    };
    let trusted = match rules_service::input(s, a, u, ad, &evaluation.input, c) {
        Ok(input) => input,
        Err(_) => return stop(StopReason::StaleSource),
    };
    let mut budget = Budget::new();
    let matched = match evaluator::evaluate(&validated, &trusted, &mut budget) {
        Ok(matched) => matched,
        Err(_) => return stop(StopReason::EvaluationLimit),
    };
    let plan = match plan::build_plan(&validated.spec().actions, matched, &mut budget) {
        Ok(plan) => plan,
        Err(_) => return stop(StopReason::EvaluationLimit),
    };
    let stats = match budget.finish() {
        Ok(stats) => stats,
        Err(_) => return stop(StopReason::EvaluationLimit),
    };
    MeasuredEvaluation {
        handle,
        actions: plan.actions,
        matched,
        actual_units: Some(stats.compute_units),
        stop_reason: None,
    }
}

// A present snapshot alone also covers role changes. Only the live batch
// can attest a join, and it must identify the same persisted provider update.
fn warning_join<'a>(
    state: &'a MfaState,
    evaluation: &super::model::Evaluation,
    ad: &impl rules_service::CurrentRuleResolver,
) -> Option<(&'a str, i64, u64)> {
    let input = &evaluation.input;
    if !ad.is_live() || input.fixture != rules_service::InputFixture::ProviderMembershipPresent {
        return None;
    }
    let joined_at = ad.live_join_at()?;
    let update_id = ad.provider_update_id()?;
    let source = state.event_inbox.records.get(&input.source_event_id)?;
    let coords = &input.coordinates;
    if joined_at <= 0
        || source.update.update_id() != update_id
        || source.coordinates != *coords
        || evaluation.initiator.coordinates != *coords
        || evaluation.key.tenant_id != coords.project_id
        || !matches!(&source.update, SyntheticUpdate::MembershipSnapshot {
            membership: crate::event_inbox::model::MembershipStatus::Present,
            provider_user_id, ..
        } if provider_user_id == &input.subject_id)
    {
        return None;
    }
    let resource = state.management_ops.resources.get(&coords.resource_id)?;
    let community = state.ux_home.communities.get(&resource.community_id)?;
    if resource.resource_id != coords.resource_id
        || resource.tenant_id != coords.project_id
        || resource.provider_chat_id.as_ref() != Some(&coords.provider_chat_id)
        || !matches!(resource.state.as_str(), "ACTIVE" | "VERIFIED")
        || community.tenant_id != coords.project_id
        || community.community_id != resource.community_id
        || community.community_id.trim().is_empty()
    {
        return None;
    }
    Some((&community.community_id, joined_at, update_id))
}

/// E2 stages actual S2 ledger and ALL Outbox records in one private candidate.
/// A per-item authority failure discards that candidate and terminalizes only the
/// original E1 compute liability. No partial plan/action/event/effect survives.
pub(crate) fn settle_and_outbox(
    s: &mut MfaState,
    measured: MeasuredEvaluation,
    a: &VerifiedActor,
    u: &IdentityUnitOfWork,
    ad: &impl crate::rules::shared::CurrentRuleResolver,
    c: &Clock,
) -> MfaResult<super::model::Commit> {
    use super::{
        ledger,
        model::{CommitStatus, OutboxLink, StopReason},
    };
    let mut candidate = s.clone();
    let commit = denied(ledger::settle(
        &mut candidate.causal,
        &measured,
        &candidate.automation_kill,
        None,
        u,
        c,
    ))?;
    if commit.status != CommitStatus::Match {
        s.causal = candidate.causal;
        return Ok(commit);
    }
    let stage = (|| -> MfaResult<()> {
        let plan_id = commit.plan_id.as_ref().ok_or(MfaError::Denied)?;
        let saved_plan = candidate
            .causal
            .plans
            .get(plan_id)
            .ok_or(MfaError::Denied)?
            .clone();
        let evaluation = candidate
            .causal
            .evaluations
            .get(&commit.evaluation_id)
            .ok_or(MfaError::Denied)?
            .clone();
        super::kill::ensure_rule(
            &candidate.automation_kill,
            &evaluation.key.tenant_id,
            &evaluation.input.coordinates.resource_id,
            evaluation.kill_epoch,
            &evaluation.rule.rule_id, &evaluation.rule.version.canonical(),
        )?;
        if saved_plan.item_ids.len() != measured.actions.len() {
            return Err(MfaError::Conflict);
        }
        let mut links = Vec::with_capacity(saved_plan.item_ids.len());
        for (index, id) in saved_plan.item_ids.iter().enumerate() {
            let item = candidate
                .causal
                .items
                .get(id)
                .ok_or(MfaError::Denied)?
                .clone();
            if item.id != *id || evaluation.root_id != commit.root_id
                || item.plan_id != *plan_id
                || item.action != measured.actions[index]
                || item.subject_id != evaluation.input.subject_id
                || item.resource_id != evaluation.input.coordinates.resource_id
                || item.outbox.is_some()
            {
                return Err(MfaError::Denied);
            }
            let request = plan_request(&evaluation, &item);
            let correlation = request.intent.automation().ok_or(MfaError::Denied)?.clone();
            let digest = creation::normalized_digest(&request)?;
            let admission = CausalAdmission {
                correlation,
                binding: u.binding(),
            };
            let permit = denied(authorization::for_automation_creation(
                &candidate.authority,
                &candidate.byob,
                &candidate.event_inbox,
                ad.vault(),
                a,
                u,
                &evaluation.initiator.grant.id,
                &item.resource_id,
                &request.intent,
                &digest,
                request.causation.as_ref(),
                &admission,
                c,
            ))?;
            if permit.snapshot() != &evaluation.initiator {
                return Err(MfaError::Denied);
            }
            let created = creation::create(
                &mut candidate.effect_outbox,
                &candidate.event_inbox,
                &request,
                &permit,
                u,
                c,
            )?;
            if created.replayed {
                return Err(MfaError::Conflict);
            }
            let effect = candidate
                .effect_outbox
                .effects
                .get(&created.effect_id)
                .ok_or(MfaError::Denied)?;
            let link = OutboxLink {
                action_id: created.action_id,
                operation_id: created.operation_id,
                effect_id: created.effect_id,
                normalized_digest: effect.normalized_digest.clone(),
            };
            if matches!(item.action, RuleAction::Warn) {
                if creation::warning_operation(
                    &candidate.effect_outbox, &request, &evaluation.initiator, &link,
                ) != Some(crate::effect_outbox::model::OperationStatus::Queued)
                {
                    return Err(MfaError::Conflict);
                }
                if let Some((community, joined_at, update_id)) = warning_join(s, &evaluation, ad) {
                    creation::warning::try_membership(
                        &mut candidate.effect_outbox,
                        &request,
                        &evaluation.initiator,
                        &link,
                        community,
                        c,
                        joined_at,
                        update_id,
                    );
                }
            }
            links.push(link);
        }
        // F-28.05: validate and attach the entire batch before publishing either aggregate.
        denied(ledger::attach_outbox(&mut candidate.causal, &commit, &links))
    })();
    if stage.is_err() {
        return denied(ledger::settle(
            &mut s.causal,
            &measured,
            &s.automation_kill,
            Some(StopReason::Authorization),
            u,
            c,
        ));
    }
    s.causal = candidate.causal;
    s.effect_outbox = candidate.effect_outbox;
    Ok(commit)
}
