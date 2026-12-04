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
