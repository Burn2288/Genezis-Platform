#[test]
fn ft2012_observation_scope() {
    use super::super::model::SavedRule;
    use super::{MfaState, ft_observation_allowed};
    use crate::core_ops::rule_editor::model::{
        RuleLifecycleState::*, RuleRecord, RuleVersionRecord,
    };
    use serde_json::json;
    use std::collections::BTreeMap;

    let mut state = MfaState::default();
    let allowed = |s: &MfaState, resource: &str| ft_observation_allowed(s, "proj-test", resource);
    assert!(allowed(&state, "res-test"));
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
    state.rule_editor.rules.insert(
        row.rule_id.clone(),
        RuleRecord {
            rule_id: row.rule_id.clone(),
            tenant_id: row.tenant_id.clone(),
            community_id: row.community_id.clone(),
            resource_id: row.resource_id.clone(),
            current_version: 10,
            published_version: Some(10),
            latest_state: Published,
            versions: BTreeMap::from([(10, row)]),
        },
    );
    assert!(!allowed(&state, "res-test"));
    let spec = super::published_warning(&state, "proj-test", "res-test", "rule-test", 10).unwrap();
    let rule = state.rule_editor.rules.get_mut("rule-test").unwrap();
    let mut draft = rule.versions[&10].clone();
    draft.version = 11;
    draft.spec_json["version"] = json!(11);
    draft.state = Draft;
    rule.versions.insert(11, draft);
    rule.current_version = 11;
    rule.latest_state = Draft;
    assert!(!allowed(&state, "res-test"));
    assert!(allowed(&state, "other"));

    state.rule_editor.rules.clear();
    let slot = super::key("proj-test", "rule-test", &spec.version).unwrap();
    state
        .rules
        .records
        .insert(slot, SavedRule { spec, saved_at: 1 });
    assert!(!allowed(&state, "res-test"));
    assert!(allowed(&state, "other"));
}
