//! Read-only extension of the authenticated FT editor projection.
use super::{
    OnboardingContext, OnboardingOutcome, format_utc_rfc3339, model::*,
    privacy_bridge::is_submission_hidden_by_privacy,
};
use crate::{
    core_ops::{
        access_queue::{authz, model::AccessCapability},
        ft_projects,
    },
    mfa::MfaState,
};
use serde_json::{Value, json};

pub(super) fn attach(
    state: &MfaState,
    ctx: &OnboardingContext<'_>,
    req: &Value,
    mut outcome: OnboardingOutcome,
) -> Result<OnboardingOutcome, OnboardingError> {
    let tenant = req["scope"]["tenant_id"].as_str().unwrap_or_default();
    let cid = req["input"]["community_id"].as_str().unwrap_or_default();
    if !ft_projects::is_personal_project(state, tenant)
        || req["scope"] != json!({"kind":"TENANT","tenant_id":tenant})
        || outcome.envelope["result"]["editor"]["capabilities"]["can_publish"] != true
        || ctx.session_expires_at_secs <= ctx.now_secs
        || !ft_projects::editor_allowed(state, ctx.subject_id, tenant, ctx.now_secs)
        || ft_projects::verify_personal(
            state,
            ctx.subject_id,
            tenant,
            ctx.audience_bot_id,
            ctx.now_secs,
        )
        .is_err()
        || !state
            .ux_home
            .projects
            .get(tenant)
            .is_some_and(|p| p.community_id == cid)
    {
        return Ok(outcome);
    }
    let selected = req["input"]["submission_id"].as_str();
    let review = project(state, ctx, tenant, cid, selected)?;
    outcome.envelope["result"]["editor"]["applications"] = review;
    Ok(outcome)
}

// Project only known evidence types. Route values and campaign identifiers stay private.
fn acquisition_source(ob: &OnboardingState, sub: &OnboardingSubmissionRecord) -> Value {
    let history = ob.touch_history.iter().filter(|h| {
        h.submission_id.as_deref() == Some(sub.submission_id.as_str())
            && h.entry_generation == sub.entry_generation
            && h.tenant_id == sub.tenant_id
            && h.community_id == sub.community_id
            && h.subject_id == sub.subject_id
    }).max_by_key(|h| (h.accepted_at_secs, &h.evidence_id));
    let touch = ob.attribution_touches.get(&sub.submission_id).filter(|t| {
        t.submission_id == sub.submission_id && t.tenant_id == sub.tenant_id
            && t.community_id == sub.community_id && t.subject_id == sub.subject_id
    });
    let report = touch.and_then(|t| t.self_report.as_ref())
        .or_else(|| history.and_then(|h| h.self_report.as_ref()));
    let observed = history.filter(|h| !h.observed_synthetic);
    let current = touch.filter(|t| !t.observed_synthetic);
    let present = |value: &Option<String>| value.as_ref().is_some_and(|v| !v.trim().is_empty());
    let category = observed.and_then(|h| h.observed_category_tag.as_deref())
        .or_else(|| {
            let (invite, campaign, revision) = observed
                .map(|h| (&h.observed_invite, &h.campaign_id, h.campaign_revision))
                .or_else(|| current.map(|t| (&t.observed_invite, &t.campaign_id, t.campaign_revision)))?;
            super::source_correction::lookup_mapping_category_tag(
                ob, &sub.tenant_id, &sub.community_id, invite.as_deref(),
                campaign.as_deref(), Some(revision?),
            )
        })
        .filter(|tag| matches!(*tag, "telegram_channel" | "member_referral" | "partner" | "youtube"));
    json!({
        "category": category,
        "invite": current.is_some_and(|t| present(&t.observed_invite))
            || observed.is_some_and(|h| present(&h.observed_invite)),
        "campaign": current.is_some_and(|t| present(&t.campaign_id))
            || observed.is_some_and(|h| present(&h.campaign_id)),
        "reported": report.is_some() && report == sub.answer.as_ref(),
    })
}

fn project(
    state: &MfaState,
    ctx: &OnboardingContext<'_>,
    tenant: &str,
    cid: &str,
    selected: Option<&str>,
) -> Result<Value, OnboardingError> {
    let ob = &state.onboarding;
    let queue = &state.access_queue;
    let subject = ctx.subject_id;
    let can_list = authz::has_access_capability(
        &state.authority,
        queue,
        tenant,
        subject,
        AccessCapability::AccessRead,
        ctx.now_secs,
    );
    // An editor may inspect their own submission. Other subjects require both
    // the access queue record and the same two explicit rights as CR-05.
    let can_read = [
        OnboardingCapability::SourceAnswerRead,
        OnboardingCapability::SubmissionPrivacyAgent,
    ]
    .into_iter()
    .all(|cap| has_capability(ob, subject, tenant, cid, cap));
    let mut rows = Vec::new();
    let mut card = Value::Null;
    for (id, sub) in &ob.submissions {
        if sub.tenant_id != tenant
            || sub.community_id != cid
            || sub.submission_id != *id
            || sub.state != SubmissionState::Submitted
            || is_submission_hidden_by_privacy(ob, &state.privacy, id)
            || selected.is_some_and(|wanted| wanted != id)
        {
            continue;
        }
        let own = sub.subject_id == subject;
        if !own
            && !(can_list
                && queue.requests.values().any(|r| {
                    r.tenant_id == tenant
                        && r.community_id == cid
                        && r.subject_id == sub.subject_id
                        && r.submission_id.as_ref() == Some(id)
                }))
        {
            continue;
        }
        let Some(at) = sub.submitted_at_secs else {
            continue;
        };
        let row = json!({"id":id, "own":own, "submitted_at":format_utc_rfc3339(at),
            "form_version":sub.form_version});
        if selected.is_none() {
            rows.push((at, row));
            continue;
        }
        card = row;
        if let Some(decision) = decision_detail(state, ctx, sub) {
            card["decision"] = decision;
        }
        card["rules_version"] = json!(sub.rules_version);
        card["accepted_rules"] = json!(sub.accepted_rules);
        if !own && !can_read {
            continue;
        }
        card["acquisition"] = acquisition_source(ob, sub);
        if let Some(controls) = source_controls(state, ctx, sub) {
            card["source_controls"] = controls;
        }
        let Some(form) = ob
            .get_form_version(&sub.form_id, sub.form_version)
            .filter(|f| {
                f.tenant_id == tenant
                    && f.community_id == cid
                    && f.form_id == sub.form_id
                    && f.version == sub.form_version
                    && f.state != FormVersionState::Draft
            })
        else {
            continue;
        };
        let Some(answer) = &sub.answer else { continue };
        // Match the submitted edition exactly, as the SELF form viewer does.
        let mut matches = form.choices.iter().filter(|c| c.choice_id == answer.choice_id);
        let Some(choice) = matches.next() else { continue };
        if matches.next().is_some() {
            continue;
        }
        let (text, _, _) = resolve_localized_text(&form.rules_i18n, ctx.locale);
        let Ok(parsed) = parse_single_locale_form_text(&text, "rules_text") else {
            continue;
        };
        if card["acquisition"]["reported"] == true {
            let reported = super::source_correction::derive_self_report_category_tag(
                &choice.choice_id, choice.kind,
            );
            let observed = card["acquisition"]["category"].as_str();
            if super::campaign_mapping::classify_evidence_quality(
                None, None, observed, Some(choice.kind), reported,
            ) == "CONFLICT" {
                card["acquisition"]["conflict"] = json!(true);
            }
        }
        card["answer"] = json!({"question":parsed.question, "label":resolve_choice_label(choice, ctx.locale),
            "other":if choice.kind == ChoiceKind::Other { answer.other_text.as_deref() } else { None }});
    }
    if selected.is_some() && card.is_null() {
        return Err(OnboardingError::not_found("SUBMISSION_NOT_FOUND"));
    }
    rows.sort_by_key(|(time, _)| std::cmp::Reverse(*time));
    Ok(json!({"items":rows.into_iter().map(|(_, item)| item).collect::<Vec<_>>(), "card":card}))
}

#[cfg(test)]
mod tests;

/// Resolve only the approved applicant visible to the original owner.
/// The caller authenticates the session and resolves the active credential.
pub(crate) fn approved_group_member(
    state: &MfaState,
    owner: &str,
    project: &str,
    submission: &str,
    version: u64,
    now: i64,
) -> Option<(String, u64)> {
    let team = state.project_team.projects.get(project)?;
    if !ft_projects::is_personal_project(state, project)
        || team.ownership_epoch != 1
        || team.candidate_owner_subject_id != owner
        || !ft_projects::editor_allowed(state, owner, project, now)
    {
        return None;
    }
    ft_projects::verify_personal(state, owner, project, &team.audience, now).ok()?;

    let ob = &state.onboarding;
    let sub = ob.submissions.get(submission)?;
    let cid = &sub.community_id;
    if sub.submission_id != submission
        || sub.tenant_id != project
        || sub.subject_id == owner
        || sub.state != SubmissionState::Submitted
        || sub.submitted_at_secs? > now
        || !is_valid_opaque_id(cid)
        || is_submission_hidden_by_privacy(ob, &state.privacy, submission)
        || ![
            OnboardingCapability::FormPublish,
            OnboardingCapability::SourceAnswerRead,
            OnboardingCapability::SubmissionPrivacyAgent,
        ]
        .into_iter()
        .all(|cap| has_capability(ob, owner, project, cid, cap))
    {
        return None;
    }
    let queue = &state.access_queue;
    let request = linked_join(queue, sub)?;
    if request.state != AccessRequestState::Approved
        || request.version != version
        || !authz::has_access_capability(
            &state.authority, queue, project, owner, AccessCapability::AccessRead, now,
        )
        || !authz::can_view_request_detail(&state.authority, queue, request, owner, now)
    {
        return None;
    }
    let uid = sub.subject_id.strip_prefix("subj-tg-")?.parse::<u64>().ok()?;
    if uid == 0 || crate::core_ops::telegram_auth::telegram_subject_id(uid) != sub.subject_id {
        return None;
    }

    let id = &request.resource_id;
    let record = state.byob.resources.records.get(id)?;
    let target = &record.target;
    let binding = state.byob.bindings.get(&target.binding_id)?;
    if target.project_id != project
        || target.resource_id != *id
        || target.binding_id != binding.id
        || target.binding_version != binding.version
        || target.binding_epoch != binding.epoch
        || target.bot_id != binding.bot_id
        || record.audience != team.audience
        || !record.rights.is_administrator
        || !(record.observed_at..record.control_expires_at).contains(&now)
    {
        return None;
    }
    let pin = crate::event_inbox::shared::IngressCoordinates {
        bot_id: binding.bot_id.clone(),
        project_id: project.to_owned(),
        binding_id: binding.id.clone(),
        binding_version: binding.version,
        binding_epoch: binding.epoch,
        credential_epoch: binding.credential_epoch,
        custody_receipt_id: binding.custody_receipt_id.clone(),
        resource_id: id.clone(),
        resource_version: record.version,
        provider_chat_id: record.provider_chat_id.clone(),
    };
    (super::live_scope::primary(state, &pin)? == *cid).then(|| (id.clone(), uid))
}

// CR-07 acts on the linked join request, never on the submission version.
// Do not guess a target if the durable link is ambiguous.
fn decision_detail(
    state: &MfaState,
    ctx: &OnboardingContext<'_>,
    sub: &OnboardingSubmissionRecord,
) -> Option<Value> {
    use crate::core_ops::access_queue::model::DecisionActionKind;
    let queue = &state.access_queue;
    let r = linked_join(queue, sub)?;
    if !authz::can_view_request_detail(&state.authority, queue, r, ctx.subject_id, ctx.now_secs) {
        return None;
    }
    let can_decide = authz::allowed_actions_for_request(
        &state.authority,
        queue,
        r,
        ctx.subject_id,
        ctx.now_secs,
    )
    .contains(&authz::CMD_REQUEST_DECIDE);
    let history: Vec<_> = r
        .history
        .iter()
        .filter(|e| {
            matches!(
                e.action,
                DecisionActionKind::InitialDecide | DecisionActionKind::OwnerOverride
            )
        })
        .map(|e| {
            json!({
                "seq": e.seq, "state": e.to_state.as_str(), "reason": e.reason,
                "at": format_utc_rfc3339(e.created_at_secs),
                "override": e.action == DecisionActionKind::OwnerOverride,
            })
        })
        .collect();
    Some(json!({
        "request_id": r.id, "version": r.version, "state": r.state.as_str(),
        "can_check_membership": approved_group_member(
            state, ctx.subject_id, &sub.tenant_id, &sub.submission_id, r.version, ctx.now_secs,
        ).is_some(),
        "can_decide": can_decide, "history": history, "reason": r.decision_reason,
    }))
}

use crate::core_ops::access_queue::{
    entry_bridge,
    model::{AccessQueueState, AccessRequestKind, AccessRequestRecord, AccessRequestState},
};

fn linked_join<'a>(
    queue: &'a AccessQueueState,
    sub: &OnboardingSubmissionRecord,
) -> Option<&'a AccessRequestRecord> {
    let mut linked = queue.requests.iter().filter(|(_, r)| {
        r.tenant_id == sub.tenant_id
            && r.community_id == sub.community_id
            && r.subject_id == sub.subject_id
            && r.kind == AccessRequestKind::Join
            && r.submission_id.as_ref() == Some(&sub.submission_id)
    });
    let (key, r) = linked.next()?;
    if linked.next().is_some() || key != &r.id || r.version == 0 || !is_valid_opaque_id(key) {
        return None;
    }
    Some(r)
}

// Only metadata leaves the correction journal. Prior answers, reasons, actor
// identifiers and privacy job references remain internal even after deletion.
fn source_controls(
    state: &MfaState,
    ctx: &OnboardingContext<'_>,
    sub: &OnboardingSubmissionRecord,
) -> Option<Value> {
    let ob = &state.onboarding;
    let has = |cap| has_capability(ob, ctx.subject_id, &sub.tenant_id, &sub.community_id, cap);
    let own = sub.subject_id == ctx.subject_id && has(OnboardingCapability::SubmissionSelf);
    let agent = has(OnboardingCapability::SubmissionPrivacyAgent)
        && has(OnboardingCapability::SourceAnswerRead);
    if (!own && !agent) || ctx.session_expires_at_secs <= ctx.now_secs
        || sub.state != SubmissionState::Submitted || sub.version == 0 {
        return None;
    }
    let mut history = ob.correction_records.values().filter(|item| {
        item.tenant_id == sub.tenant_id && item.community_id == sub.community_id
            && item.subject_id == sub.subject_id && item.submission_id == sub.submission_id
            && item.version <= sub.version && item.recorded_at_secs <= ctx.now_secs
            && matches!(item.action_kind.as_str(), "CORRECT" | "DELETE")
    }).collect::<Vec<_>>();
    history.sort_by_key(|item| std::cmp::Reverse(item.version));
    let events = history.iter().map(|item| json!({
        "action":item.action_kind, "version":item.version,
        "at":format_utc_rfc3339(item.recorded_at_secs)
    })).collect::<Vec<_>>();
    let hidden = is_submission_hidden_by_privacy(ob, &state.privacy, &sub.submission_id);
    let reused = ob.sub_ext(&sub.submission_id).is_some_and(|e| e.reused_from_submission_id.is_some());
    let mut choices = Vec::new();
    if !hidden && !reused {
        if let Some(form) = ob.get_form_version(&sub.form_id, sub.form_version).filter(|f|
            f.tenant_id == sub.tenant_id && f.community_id == sub.community_id
            && f.form_id == sub.form_id && f.version == sub.form_version && f.state != FormVersionState::Draft)
        {
            choices = form.choices.iter().map(|c| json!({
                "choice_id":c.choice_id, "label":resolve_choice_label(c, ctx.locale), "kind":c.kind.as_str()
            })).collect();
        }
    }
    Some(json!({"version":sub.version, "choices":choices, "history":events,
        "can_delete": !hidden && sub.answer.is_some(), "can_correct": !choices.is_empty() && sub.answer.is_some()}))
}

// The generic decision hook may fall back to a previous request. Only this
// exact, privacy-checked JOIN is suitable for the current application.
pub(super) fn attach_join_status(
    state: &MfaState,
    ctx: &OnboardingContext<'_>,
    mut outcome: OnboardingOutcome,
) -> OnboardingOutcome {
    let own = &mut outcome.envelope["result"]["self"];
    if let Some(controls) = own["submission_id"].as_str()
        .and_then(|id| state.onboarding.submissions.get(id).filter(|sub|
            sub.submission_id == id && sub.subject_id == ctx.subject_id))
        .and_then(|sub| source_controls(state, ctx, sub))
    {
        own["source_controls"] = controls;
    }
    if own["state"] == "SUBMITTED" && ctx.session_expires_at_secs > ctx.now_secs {
        if let Some(status) = own["submission_id"]
            .as_str()
            .and_then(|id| join_status(state, ctx.subject_id, ctx.now_secs, id))
        {
            own["join_status"] = status;
        }
    }
    outcome
}

fn join_status(state: &MfaState, subject: &str, now: i64, id: &str) -> Option<Value> {
    let sub = state.onboarding.submissions.get(id)?;
    if sub.submission_id != id
        || sub.subject_id != subject
        || sub.state != SubmissionState::Submitted
        || is_submission_hidden_by_privacy(&state.onboarding, &state.privacy, id)
        || !authz::has_access_capability(
            &state.authority,
            &state.access_queue,
            &sub.tenant_id,
            subject,
            AccessCapability::AccessSelf,
            now,
        )
    {
        return None;
    }
    let request = linked_join(&state.access_queue, sub)?;
    let operation = request
        .last_operation_id
        .as_ref()
        .and_then(|key| {
            state.entry.operations.get(key).filter(|op| {
                op.id == *key
                    && op.tenant_id == request.tenant_id
                    && op.resource_id == request.resource_id
                    && op.local_decision_ref.as_ref() == Some(&request.id)
                    && op.decision_version == request.version
            })
        })
        .map(|op| op.state.as_str());
    Some(json!({
        "state": request.state.as_str(),
        "reason": if request.state == AccessRequestState::Declined {request.decision_reason.as_deref()} else {None},
        "operation": operation,
        "group_check": state.ft_projects.group_check(state, request, now),
        "observation": entry_bridge::observe_telegram_presence(&state.entry,&request.tenant_id,&request.resource_id,subject),
    }))
}
