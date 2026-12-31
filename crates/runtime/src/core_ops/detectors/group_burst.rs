//! A group review is not a subject flood. Reuse admitted window items and the
//! existing review queue. Never attribute a group threshold to the last author.
use super::{DetectorsContext, fresh_id, model::{
    DEFAULT_FLOOD_WINDOW_MS, DetectorReviewItemRecord, DetectorsState, ReviewItemDecision,
}, push_audit_entry};
use crate::core_ops::rule_editor::model::{RuleEditorState, RuleLifecycleState};
use serde_json::{Value, json};

pub(crate) const KIND: &str = "GROUP_MESSAGE_BURST";

pub(crate) fn references_group(node: &Value) -> bool {
    (node["field"] == "fact.kind" && (node["value"] == KIND
        || node["value"].as_array().is_some_and(|items| items.iter().any(|v| v == KIND))))
        || node.get("arg").is_some_and(references_group)
        || node["args"].as_array().is_some_and(|items| items.iter().any(references_group))
}

pub(crate) fn minimum(spec: &Value) -> Option<u64> {
    let n = spec.pointer("/predicate/args/1/value")?.as_u64()?;
    ((6..=128).contains(&n) && spec["trigger"] == "MODERATION_FACT"
        && spec["actions"] == json!([{"type":"review"}])
        && spec["predicate"] == json!({"op":"all","args":[
            {"op":"eq","field":"fact.kind","value":KIND},
            {"op":"gte","field":"fact.count","value":n}
        ]})).then_some(n)
}

// Flood observation admits each message to at most one author window after
// deduplication. Discard late observations rather than reconstruct evicted data.
fn count(state: &DetectorsState, tenant: &str, community: &str, resource: &str,
         epoch: u64, at: i64) -> Option<u64> {
    let start = at.saturating_sub(DEFAULT_FLOOD_WINDOW_MS);
    let prefix = DetectorsState::flood_window_key(tenant, resource, "");
    let mut total = 0;
    for (key, window) in state.flood_windows.range(prefix.clone()..) {
        if !key.starts_with(&prefix) { break; }
        if window.tenant_id != tenant || window.resource_id != resource
            || window.community_id != community || window.binding_epoch != epoch { continue; }
        if window.watermark_at_ms > at { return None; }
        for item in &window.items {
            if item.first_received_at_ms > start && item.first_received_at_ms <= at {
                total += 1;
                // No new supported threshold can be crossed above 128.
                if total > 128 { return None; }
            }
        }
    }
    Some(total)
}

// Shared F-21 publication and scope gate for both ingress paths.
pub(super) fn published(rules: &RuleEditorState, tenant: &str, community: &str,
    resource: &str, n: u64) -> Vec<(String, u64)> {
    let mut result = Vec::new();
    for (id, rule) in &rules.rules {
        if rule.tenant_id != tenant || rule.resource_id != resource || rule.community_id != community
            || rule.rule_id != *id || rule.latest_state == RuleLifecycleState::Disabled { continue; }
        let Some(version) = rule.published_version else { continue };
        let Some(v) = rule.versions.get(&version) else { continue };
        let spec = &v.spec_json;
        if v.state != RuleLifecycleState::Published || v.version != version || v.rule_id != *id
            || v.tenant_id != tenant || v.resource_id != resource || v.community_id != community
            || spec["enabled"] != true || spec["tenantId"] != tenant || spec["resourceId"] != resource
            || spec["ruleId"] != id.as_str() || spec["version"] != version || minimum(spec) != Some(n)
        { continue; }
        result.push((id.clone(), version));
    }
    result
}

pub(super) fn observe(state: &mut DetectorsState, rules: &RuleEditorState,
    ctx: &DetectorsContext<'_>, request: &Value, result: &Value) {
    let Some(tenant) = request["scope"]["tenant_id"].as_str() else { return };
    let Some(resource) = request["input"]["resource_id"].as_str() else { return };
    let Some(key) = request["input"]["provider_message_key"].as_str() else { return };
    let epoch = super::flood::FLOOD_BINDING_EPOCH;
    let id = DetectorsState::message_dedup_key(tenant, resource, epoch, key);
    let Some(fact) = state.message_dedup.get(&id) else { return };
    if fact.tenant_id != tenant || fact.resource_id != resource || fact.binding_epoch != epoch
        || fact.provider_message_key != key || result["fact_id"] != fact.cached_fact_id
        || !matches!(fact.cached_fact_kind.as_str(), "OBSERVED_BELOW_THRESHOLD" | "FLOOD_THRESHOLD_EXCEEDED")
    { return; }
    let Some(policy) = state.flood_policy.get(resource) else { return };
    if policy.tenant_id != tenant || policy.resource_id != resource
        || policy.window_ms != DEFAULT_FLOOD_WINDOW_MS { return; }
    let community = policy.community_id.clone();
    let at = fact.first_received_at_ms;
    let Some(n) = count(state, tenant, &community, resource, epoch, at) else { return };
    if n < 6 { return; }
    // One new message increments the surviving count by exactly one. Equality
    // is the rising edge of gte, not another review on every later message.
    for (id, version) in published(rules, tenant, &community, resource, n) {
        let review = fresh_id(state, "rev-group");
        state.review_items.insert(review.clone(), DetectorReviewItemRecord {
            review_item_id: review.clone(), version: 1, tenant_id: tenant.into(),
            community_id: community.clone(), resource_id: resource.into(),
            source_kind: KIND.into(), policy_id: id.clone(),
            action_intent: "REVIEW".into(), decision: ReviewItemDecision::Pending,
            created_at_ms: at, updated_at_ms: at,
            ..Default::default()
        });
        push_audit_entry(state, ctx, tenant, resource, "CR-18.flood.observe.v1", &review, KIND,
            format!("Group review for rule {id} v{version}: {n} messages in 10000 ms"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::model::{FloodWindowItem, FloodWindowRecord};

    #[test]
    fn group_window_combines_authors_and_excludes_other_scopes_and_left_boundary() {
        let mut state = DetectorsState::default();
        for (tenant, group, author, epoch, times) in [
            ("t","g","a",1,vec![0,1,2,3]), ("t","g","b",1,vec![4,5,10000]),
            ("t","h","a",1,vec![7]), ("u","g","a",1,vec![8]), ("t","g","c",2,vec![9]),
        ] {
            state.flood_windows.insert(DetectorsState::flood_window_key(tenant, group, author),
                FloodWindowRecord {
                    tenant_id: tenant.into(), resource_id: group.into(), community_id: "c".into(),
                    subject_id: author.into(), binding_epoch: epoch, watermark_at_ms: *times.last().unwrap(),
                    items: times.into_iter().map(|ms| FloodWindowItem {
                        first_received_at_ms: ms, provider_message_key: ms.to_string(),
                        ..Default::default()
                    }).collect(), ..Default::default()
                });
        }
        assert_eq!(count(&state,"t","c","g",1,10000), Some(6));
        assert_eq!(count(&state,"t","c","g",1,10001), Some(5));
        assert_eq!(count(&state,"t","c","g",1,9999), None);
    }
}
