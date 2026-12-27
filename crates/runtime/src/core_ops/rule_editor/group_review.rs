//! The caller authenticates the Telegram match and pins the published version.
//! Only its opaque digest is retained in the audit summary.
use super::model::{RuleAuditEntry, RuleEditorState};
use serde_json::{Value, json};
use std::collections::BTreeSet;

const COMMAND: &str = "FT.group_review";
const MATCH: &str = "MATCHED";
const REVIEW: &str = "REVIEWED";

fn digest(event: &str) -> bool {
    event.len() == 64 && event.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn scoped<'a>(
    state: &'a RuleEditorState,
    project: &'a str,
    resource: &'a str,
    rule: &'a str,
    version: u64,
) -> impl Iterator<Item = &'a RuleAuditEntry> {
    state.audit_log.iter().rev().filter(move |row| {
        row.command_id == COMMAND
            && row.tenant_id == project
            && row.resource_id == resource
            && row.rule_id == rule
            && row.version == version
            && row.at_secs > 0
            && digest(&row.summary)
    })
}

pub(crate) fn history(
    state: &RuleEditorState,
    project: &str,
    resource: &str,
    rule: &str,
    version: u64,
) -> Value {
    // Reviews follow their matches in the append-only log. They never reorder them.
    let mut reviewed = BTreeSet::new();
    let mut rows = Vec::new();
    for row in scoped(state, project, resource, rule, version) {
        match row.outcome_state.as_str() {
            REVIEW => {
                reviewed.insert(row.summary.as_str());
            }
            MATCH => {
                rows.push(json!({
                    "event": row.summary,
                    "at": row.at_secs,
                    "reviewed": reviewed.contains(row.summary.as_str()),
                }));
                if rows.len() == 20 {
                    break;
                }
            }
            _ => {}
        }
    }
    Value::Array(rows)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn record(
    state: &mut RuleEditorState,
    project: &str,
    resource: &str,
    rule: &str,
    version: u64,
    event: &str,
    actor: &str,
    now: i64,
    reviewed: bool,
) -> Option<bool> {
    if !digest(event) || version == 0 || now <= 0
        || [project, resource, rule, actor].iter().any(|s| s.trim().is_empty())
    {
        return None;
    }
    let mut matched = false;
    let mut done = false;
    for row in scoped(state, project, resource, rule, version).filter(|r| r.summary == event) {
        match row.outcome_state.as_str() {
            MATCH => {
                if !reviewed {
                    return Some(false);
                }
                if now < row.at_secs {
                    return None;
                }
                matched = true;
            }
            REVIEW => done = true,
            _ => return None,
        }
    }
    if reviewed && !matched {
        return None;
    }
    if done {
        return reviewed.then_some(false);
    }
    let id = super::fresh_id(state, "aud-rule");
    state.audit_log.push(RuleAuditEntry {
        id,
        at_secs: now,
        tenant_id: project.into(),
        resource_id: resource.into(),
        rule_id: rule.into(),
        version,
        actor_id: actor.into(),
        command_id: COMMAND.into(),
        outcome_state: (if reviewed { REVIEW } else { MATCH }).into(),
        summary: event.into(),
    });
    Some(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scoped_review_is_idempotent_and_preserves_match_time() {
        let mut state = RuleEditorState::default();
        let event = "a".repeat(64);
        let mut write = |id: &str, version, at, reviewed| {
            record(&mut state, "p", "g", "r", version, id, "actor", at, reviewed)
        };
        assert_eq!(write(&event, 1, 1, true), None);
        assert_eq!(write(&event.to_uppercase(), 1, 1, false), None);
        assert_eq!(write(&event, 1, 2, false), Some(true));
        assert_eq!(write(&event, 1, 3, false), Some(false));
        assert_eq!(write(&event, 2, 3, true), None);
        assert_eq!(write(&event, 1, 1, true), None);
        assert_eq!(write(&event, 1, 4, true), Some(true));
        assert_eq!(write(&event, 1, 5, true), Some(false));
        assert_eq!(state.audit_log.len(), 2);
        assert_eq!(history(&state, "p", "other", "r", 1), json!([]));
        assert_eq!(history(&state, "p", "g", "r", 1),
            json!([{"event": event, "at": 2, "reviewed": true}]));
        for i in 1..=21 {
            assert_eq!(record(&mut state, "p", "g", "r", 1, &format!("{i:064x}"),
                "actor", i + 5, false), Some(true));
        }
        let rows = history(&state, "p", "g", "r", 1);
        assert_eq!(rows.as_array().unwrap().len(), 20);
        assert_eq!(rows[0]["at"], 26);
        assert_eq!(rows[19]["at"], 7);
        assert_eq!(rows[0]["reviewed"], false);
    }
}
