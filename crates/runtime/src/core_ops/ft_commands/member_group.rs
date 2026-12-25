//! Child of ft_commands. Enrich only a successful, resource-scoped self projection
//! inside the same locked browser transaction. No invitation is issued or stored.
use super::{MfaState, Phase, Status, Value, target};
use crate::core_ops::spaces::{SpaceContext, model::SpaceGrantState};

pub(crate) fn attach(
    state: &MfaState,
    ctx: &SpaceContext<'_>,
    request: &Value,
    envelope: &mut Value,
) {
    if let Some(url) = destination(state, ctx, request, &envelope["result"]) {
        envelope["result"]["member_group_url"] = Value::String(url);
    }
}

fn destination(
    state: &MfaState,
    ctx: &SpaceContext<'_>,
    request: &Value,
    result: &Value,
) -> Option<String> {
    let tenant = request["scope"]["tenant_id"].as_str()?;
    let resource = request["scope"]["resource_id"].as_str()?;
    let community = request["input"]["community_id"].as_str()?;
    let now = ctx.now_secs;
    if ctx.session_expires_at_secs <= now || ctx.session_purpose != "STANDARD"
        || request["input"]["resource_id"] != resource
        || request["input"]["kind"] != "PRIVATE_CHAT"
        || !request["input"]["subject_id"].is_null()
        || result["target_subject_id"] != ctx.subject_id
        || result["tenant_id"] != tenant || result["community_id"] != community
        || result["has_blocking_sanction"] != false
        || !result["permitted_actions"].as_array()?.iter().any(|a| a == "space.list")
        || state.authority.membership(tenant, ctx.subject_id)?.status != Status::Active
    {
        return None;
    }
    let [item] = result["spaces"].as_array()?.as_slice() else { return None };
    let grant = state.spaces.latest_grant_for(tenant, resource, ctx.subject_id)?;
    if item["resource_id"] != resource || item["community_id"] != community
        || item["tenant_id"] != tenant || item["kind"] != "PRIVATE_CHAT"
        || item["navigation_only"] != false || item["observation_state"] != "PRESENT"
        || item["effective_grant_state"] != "GRANTED"
        || item["effective_grant_id"] != grant.grant_id.as_str()
        || grant.state != SpaceGrantState::Granted || grant.community_id != community
        || grant.updated_at_secs > now
    {
        return None;
    }

    // Reuse the sender's checks on live control, custody, ownership and binding epochs.
    let managed = state.management_ops.resources.get(resource)?;
    let record = state.byob.resources.records.get(resource)?;
    if managed.community_id != community || record.audience != ctx.audience_bot_id {
        return None;
    }
    let (current, _) = target(state, tenant, &record.target.binding_id, resource, now).ok()?;
    // Bot API supergroup IDs encode -(10^12 + internal channel ID).
    let channel = current.chat_id.checked_neg()?.checked_sub(1_000_000_000_000)?;
    if !(1..=997_852_516_352).contains(&channel) {
        return None;
    }
    let revisions: std::collections::BTreeSet<_> = state.ft_commands.revisions.iter()
        .filter(|r| r.target == current)
        .map(|r| r.operation_id.as_str())
        .collect();
    let message = state.ft_commands.deliveries.values()
        .filter(|d| d.status == Phase::Success && revisions.contains(d.revision_id.as_str())
            && d.finished_at.is_some_and(|end| end >= d.started_at && end <= now))
        .filter_map(|d| d.message_id)
        .filter(|id| (1..=i64::from(i32::MAX)).contains(id))
        .max()?;
    Some(format!("https://t.me/c/{channel}/{message}"))
}
