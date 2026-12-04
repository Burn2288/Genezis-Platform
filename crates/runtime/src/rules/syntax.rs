//! Structural/schema validation only. S2 MUST still compile/reject regex syntax
//! and charge actual IR/evaluation work using S3 Budget. No authority is minted.
use super::{
    limits::{self, LimitError},
    model::*,
};
use serde::Serialize;
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum SyntaxError {
    InvalidJson,
    InvalidShape,
    InvalidType,
    TriggerField,
    Limit(LimitError),
}
impl std::fmt::Display for SyntaxError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "RULE_SYNTAX:{self:?}")
    }
}
impl std::error::Error for SyntaxError {}
impl From<LimitError> for SyntaxError {
    fn from(e: LimitError) -> Self {
        Self::Limit(e)
    }
}
/// Private construction, no Deserialize. This proves structural validation only,
/// never current tenant/subject/capability or a successfully compiled regex.
#[derive(Clone, Debug)]
pub(crate) struct ValidatedRule {
    spec: RuleSpec,
    node_count: usize,
}
impl ValidatedRule {
    pub(crate) fn spec(&self) -> &RuleSpec {
        &self.spec
    }
    pub(crate) fn node_count(&self) -> usize {
        self.node_count
    }
}
pub(crate) fn parse_rule(bytes: &[u8]) -> Result<ValidatedRule, SyntaxError> {
    limits::check_ingress(bytes.len())?;
    limits::check_rule_bytes(bytes.len())?;
    // RawValue leaf parsing preserves exact numbers. Bound JSON nesting first
    // so recursively decoding raw child predicates cannot reset a parser limit.
    let mut depth = 0usize;
    let mut quoted = false;
    let mut escaped = false;
    for &byte in bytes {
        if quoted {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                quoted = false;
            }
        } else {
            match byte {
                b'"' => quoted = true,
                b'{' | b'[' => {
                    depth += 1;
                    if depth > limits::MAX_AST_DEPTH * 2 + 2 {
                        return Err(LimitError::Depth.into());
                    }
                }
                b'}' | b']' => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
    }
    let spec = serde_json::from_slice(bytes).map_err(|_| SyntaxError::InvalidJson)?;
    validate(spec)
}
pub(crate) fn validate(spec: RuleSpec) -> Result<ValidatedRule, SyntaxError> {
    fn id(s: &str) -> bool {
        let n = s.chars().count();
        (1..=128).contains(&n)
    }
    if !id(&spec.rule_id)
        || !id(&spec.tenant_id)
        || !id(&spec.resource_id)
        || spec.limits_version != 2
        || spec.priority > 1000
    {
        return Err(SyntaxError::InvalidShape);
    }
    limits::check_schema_actions(spec.actions.len())?;
    for action in &spec.actions {
        if let RuleAction::Restrict {
            duration_seconds, ..
        } = action
        {
            if !(1..=limits::MAX_RESTRICT_SECONDS).contains(&u64::from(*duration_seconds)) {
                return Err(SyntaxError::InvalidShape);
            }
        }
    }
    let mut node_count = 0;
    predicate(&spec.predicate, spec.trigger, 1, &mut node_count)?;
    let canonical = serde_json::to_vec(&spec).map_err(|_| SyntaxError::InvalidShape)?;
    limits::check_rule_bytes(canonical.len())?;
    Ok(ValidatedRule { spec, node_count })
}
fn compatible(field: Field, trigger: Trigger) -> Result<(), SyntaxError> {
    // event.type and verified subject flags can be present on any trigger.
    // A missing producer flag stays missing at evaluation; it is never inferred.
    let allowed = match field {
        Field::EventText | Field::EventContentType => trigger == Trigger::Message,
        Field::FactKind | Field::FactCount | Field::FactNotificationEligible => {
            trigger == Trigger::ModerationFact
        }
        _ => true,
    };
    if allowed {
        Ok(())
    } else {
        Err(SyntaxError::TriggerField)
    }
}
fn text(value: &str) -> Result<(), SyntaxError> {
    if value.chars().count() > 256 {
        Err(SyntaxError::InvalidShape)
    } else {
        Ok(())
    }
}
fn predicate(
    p: &Predicate,
    trigger: Trigger,
    depth: usize,
    nodes: &mut usize,
) -> Result<(), SyntaxError> {
    limits::visit_node(nodes, depth)?;
    match p {
        Predicate::All { args } | Predicate::Any { args } => {
            if args.is_empty() || args.len() > limits::MAX_AST_NODES {
                return Err(SyntaxError::InvalidShape);
            }
            for arg in args {
                predicate(arg, trigger, depth + 1, nodes)?;
            }
        }
        Predicate::Not { arg } => predicate(arg, trigger, depth + 1, nodes)?,
        Predicate::Eq { field, value } => {
            compatible(*field, trigger)?;
            match (field, value) {
                (
                    Field::EventType | Field::EventText | Field::EventContentType | Field::FactKind,
                    Scalar::Text(v),
                ) => text(v)?,
                (
                    Field::SubjectIsNewcomer
                    | Field::SubjectIsBot
                    | Field::FactNotificationEligible,
                    Scalar::Bool(_),
                ) => {}
                (Field::FactCount, Scalar::Count(v)) if *v <= 128 => {}
                _ => return Err(SyntaxError::InvalidType),
            }
        }
        Predicate::Contains { field, value } => {
            compatible((*field).into(), trigger)?;
            text(value)?;
        }
        Predicate::Regex { field, value } => {
            compatible((*field).into(), trigger)?;
            text(value)?;
            limits::check_pattern(value)?;
        }
        Predicate::In { field, value } => {
            compatible((*field).into(), trigger)?;
            limits::check_in_list(value)?;
        }
        Predicate::Gt { value, .. }
        | Predicate::Gte { value, .. }
        | Predicate::Lt { value, .. }
        | Predicate::Lte { value, .. } => {
            compatible(Field::FactCount, trigger)?;
            if *value > 128 {
                return Err(SyntaxError::InvalidShape);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn document(predicate: &str, actions: &str, trigger: &str) -> String {
        format!(
            r#"{{"ruleId":"r","tenantId":"t","resourceId":"resource","version":1,"enabled":true,"trigger":"{trigger}","predicate":{predicate},"actions":{actions},"limitsVersion":2}}"#
        )
    }
    const TEXT: &str = r#"{"op":"eq","field":"event.text","value":"Hello"}"#;
    #[test]
    fn canonical_typed_schema_exact_numbers_and_reload() {
        let source = document(
            TEXT,
            r#"[{"type":"warn"},{"type":"review"},{"type":"restrict","durationSeconds":1.0e2,"dimension":"sendMessages"}]"#,
            "MESSAGE",
        );
        let rule = parse_rule(source.as_bytes()).unwrap();
        assert_eq!(rule.spec().priority, 0);
        assert_eq!(rule.node_count(), 1);
        assert_eq!(
            rule.spec().actions[2],
            RuleAction::Restrict {
                duration_seconds: 100,
                dimension: RestrictionDimension::SendMessages
            }
        );
        let saved = SavedRule {
            spec: rule.spec().clone(),
            saved_at: 100,
        };
        let restored: SavedRule =
            serde_json::from_slice(&serde_json::to_vec(&saved).unwrap()).unwrap();
        assert_eq!(saved, restored);
        let huge = source.replace("\"version\":1,", "\"version\":1e1000,");
        assert_eq!(
            parse_rule(huge.as_bytes())
                .unwrap()
                .spec()
                .version
                .canonical(),
            "1e1000"
        );
        let numeric = document(
            r#"{"op":"gte","field":"fact.count","value":1.28e2}"#,
            r#"[{"type":"review"}]"#,
            "MODERATION_FACT",
        );
        assert!(parse_rule(numeric.as_bytes()).is_ok());
        assert!(
            parse_rule(
                numeric
                    .replace("1.28e2", "128.0000000000000000000000000001")
                    .as_bytes()
            )
            .is_err()
        );
        assert!(parse_rule(numeric.replace("1.28e2", "\"128\"").as_bytes()).is_err());
    }
    #[test]
    fn closed_shape_types_actions_and_compatibility() {
        for predicate in [
            r#"{"op":"eval","field":"event.text","value":"x"}"#,
            r#"{"op":"eq","field":"event.text","value":true}"#,
            r#"{"op":"eq","field":"subject.isBot","value":"true"}"#,
            r#"{"op":"eq","field":"event.text","value":"x","value":"y"}"#,
            r#"{"op":"eq","field":"event.text","value":"x","args":null}"#,
            r#"{"op":"all","args":[],"value":null}"#,
            r#"{"op":"all","args":[]}"#,
            r#"{"op":"eq","field":"fact.count","value":6}"#,
            r#"{"op":"in","field":"event.type","value":["x","x"]}"#,
        ] {
            assert!(
                parse_rule(document(predicate, r#"[{"type":"review"}]"#, "MESSAGE").as_bytes())
                    .is_err(),
                "{predicate}"
            );
        }
        for actions in [
            r#"[]"#,
            r#"[{"type":"warn","durationSeconds":null}]"#,
            r#"[{"type":"review","dimension":null}]"#,
            r#"[{"type":"restrict","durationSeconds":0,"dimension":"sendMessages"}]"#,
            r#"[{"type":"restrict","durationSeconds":1,"dimension":"ban"}]"#,
        ] {
            assert!(
                parse_rule(document(TEXT, actions, "MESSAGE").as_bytes()).is_err(),
                "{actions}"
            );
        }
        let extra = document(TEXT, r#"[{"type":"review"}]"#, "MESSAGE")
            .replace("\"enabled\":true,", "\"enabled\":true,\"verified\":true,");
        assert!(parse_rule(extra.as_bytes()).is_err());
    }
    #[test]
    fn actual_byte_tree_depth_list_pattern_and_schema_action_boundaries() {
        let source = document(TEXT, r#"[{"type":"review"}]"#, "MESSAGE");
        let mut bytes = source.as_bytes().to_vec();
        bytes.resize(limits::MAX_RULE_BYTES, b' ');
        assert!(parse_rule(&bytes).is_ok());
        bytes.push(b' ');
        assert_eq!(
            parse_rule(&bytes).unwrap_err(),
            SyntaxError::Limit(LimitError::RuleBytes)
        );
        let mut predicate = TEXT.to_owned();
        for _ in 1..8 {
            predicate = format!(r#"{{"op":"not","arg":{predicate}}}"#);
        }
        assert_eq!(
            parse_rule(document(&predicate, r#"[{"type":"review"}]"#, "MESSAGE").as_bytes())
                .unwrap()
                .node_count(),
            8
        );
        predicate = format!(r#"{{"op":"not","arg":{predicate}}}"#);
        assert!(
            parse_rule(document(&predicate, r#"[{"type":"review"}]"#, "MESSAGE").as_bytes())
                .is_err()
        );
        let nodes = format!(r#"{{"op":"all","args":[{}]}}"#, vec![TEXT; 128].join(","));
        assert_eq!(
            parse_rule(document(&nodes, r#"[{"type":"review"}]"#, "MESSAGE").as_bytes())
                .unwrap_err(),
            SyntaxError::Limit(LimitError::Nodes)
        );
        let nodes = format!(r#"{{"op":"all","args":[{}]}}"#, vec![TEXT; 127].join(","));
        assert_eq!(
            parse_rule(document(&nodes, r#"[{"type":"review"}]"#, "MESSAGE").as_bytes())
                .unwrap()
                .node_count(),
            128
        );
        let actions = format!("[{}]", vec![r#"{"type":"review"}"#; 16].join(","));
        assert!(parse_rule(document(TEXT, &actions, "MESSAGE").as_bytes()).is_ok());
        let actions = format!("[{}]", vec![r#"{"type":"review"}"#; 17].join(","));
        assert!(parse_rule(document(TEXT, &actions, "MESSAGE").as_bytes()).is_err());
        let pattern = format!(
            r#"{{"op":"regex","field":"event.text","value":"{}"}}"#,
            "я".repeat(129)
        );
        assert!(
            parse_rule(document(&pattern, r#"[{"type":"review"}]"#, "MESSAGE").as_bytes()).is_err()
        );
    }
}
