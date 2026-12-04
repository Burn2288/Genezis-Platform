//! Actual API: validate_compilation(&ValidatedRule,&mut Budget)->Result<()>;
//! evaluate(&ValidatedRule,&TrustedInput,&mut Budget)->Result<bool>. S4 calls
//! S3 plan::build_plan(actions,matched,&mut SAME Budget) then Budget::finish.
//! All compiled IR/regex is dropped within each call; there is no cross-budget
//! compiled cache, mutable input, partial plan or effect-producing callback.
//! DEV18 S2 pure evaluator seam, no DB/network/filesystem/secret/execution ports.
//! S1 ValidatedRule -> private typed safe expression IR; S4 verified typed input
//! is borrowed READONLY, never Deserialize client facts/authority. S3 Budget is
//! shared across compilation, text/regex evaluation and whole-plan construction.
//! Regex engine selected in regex.rs: bounded finite RE2 subset, NO dependency.
//! All/any/not use normal Boolean semantics; a missing LEAF returns false, then
//! not inverts it. Exact u64 integer/boolean/text variants; no float/string cast.
//! Compile/evaluate must fail on real units/deadline/owned-allocation exhaustion;
//! no prepared budget-result flag, no partial action plan or Outbox producer.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize)]
pub(crate) enum EvalError {
    InvalidInput,
    UnsupportedRegex,
    Budget,
}

use super::{
    limits::{self, Budget},
    model::{Field, Predicate, Scalar, TextField, Trigger},
    regex::{RegexError, SafeRegex},
    shared::TrustedInput,
    syntax::ValidatedRule,
};
impl std::fmt::Display for EvalError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "RULE_EVAL:{self:?}")
    }
}
impl std::error::Error for EvalError {}
impl From<super::limits::LimitError> for EvalError {
    fn from(_: super::limits::LimitError) -> Self {
        Self::Budget
    }
}
impl From<RegexError> for EvalError {
    fn from(error: RegexError) -> Self {
        match error {
            RegexError::Budget => Self::Budget,
            _ => Self::UnsupportedRegex,
        }
    }
}
#[derive(Debug)]
enum Expr<'a> {
    Eq(Field, &'a Scalar),
    Contains(TextField, &'a str),
    Regex(TextField, SafeRegex),
    In(TextField, &'a [String]),
    Count(Comparison, u16),
    All(Vec<Expr<'a>>),
    Any(Vec<Expr<'a>>),
    Not(Box<Expr<'a>>),
}
#[derive(Clone, Copy, Debug)]
enum Comparison {
    Gt,
    Gte,
    Lt,
    Lte,
}
/// Private IR lifetime borrows validated constants. No retained compiled cache,
/// string cloning, user callbacks or uncharged cross-budget evaluation entry.
struct Compiled<'a> {
    predicate: Expr<'a>,
    trigger: Trigger,
    enabled: bool,
}
fn reserve<T>(count: usize, budget: &mut Budget) -> Result<Vec<T>, EvalError> {
    let bytes = count
        .checked_mul(std::mem::size_of::<T>())
        .ok_or(EvalError::Budget)?;
    budget.allocate(bytes)?;
    let mut values = Vec::new();
    values
        .try_reserve_exact(count)
        .map_err(|_| EvalError::Budget)?;
    let actual = values
        .capacity()
        .checked_mul(std::mem::size_of::<T>())
        .ok_or(EvalError::Budget)?;
    if actual > bytes {
        budget.allocate(actual - bytes)?;
    }
    Ok(values)
}
fn compile_node<'a>(
    node: &'a Predicate,
    depth: usize,
    nodes: &mut usize,
    budget: &mut Budget,
) -> Result<Expr<'a>, EvalError> {
    budget.spend(1)?;
    limits::visit_node(nodes, depth)?;
    Ok(match node {
        Predicate::Eq { field, value } => Expr::Eq(*field, value),
        Predicate::Contains { field, value } => Expr::Contains(*field, value),
        Predicate::Regex { field, value } => {
            Expr::Regex(*field, SafeRegex::compile(value, budget)?)
        }
        Predicate::In { field, value } => Expr::In(*field, value),
        Predicate::Gt { value, .. } => Expr::Count(Comparison::Gt, *value),
        Predicate::Gte { value, .. } => Expr::Count(Comparison::Gte, *value),
        Predicate::Lt { value, .. } => Expr::Count(Comparison::Lt, *value),
        Predicate::Lte { value, .. } => Expr::Count(Comparison::Lte, *value),
        Predicate::All { args } | Predicate::Any { args } => {
            let mut children = reserve(args.len(), budget)?;
            for arg in args {
                children.push(compile_node(arg, depth + 1, nodes, budget)?);
            }
            if matches!(node, Predicate::All { .. }) {
                Expr::All(children)
            } else {
                Expr::Any(children)
            }
        }
        Predicate::Not { arg } => {
            budget.allocate(std::mem::size_of::<Expr<'a>>())?;
            Expr::Not(Box::new(compile_node(arg, depth + 1, nodes, budget)?))
        }
    })
}
fn compile<'a>(rule: &'a ValidatedRule, budget: &mut Budget) -> Result<Compiled<'a>, EvalError> {
    budget.allocate(std::mem::size_of::<Compiled<'a>>())?;
    let spec = rule.spec();
    let mut nodes = 0;
    let predicate = compile_node(&spec.predicate, 1, &mut nodes, budget)?;
    budget.checkpoint()?;
    Ok(Compiled {
        predicate,
        trigger: spec.trigger,
        enabled: spec.enabled,
    })
}
/// S4 save path may call this after S1 syntax validation to reject unsupported
/// regex or compile allocation/compute/deadline before persisting a rule. No IR
/// escapes this scope; evaluating always recompiles in its SAME live Budget.
pub(crate) fn validate_compilation(
    rule: &ValidatedRule,
    budget: &mut Budget,
) -> Result<(), EvalError> {
    let _compiled = compile(rule, budget)?;
    budget.checkpoint()?;
    Ok(())
}
enum Value<'a> {
    Text(&'a str),
    Bool(bool),
    Count(u64),
}
fn field_value(field: Field, input: &TrustedInput) -> Option<Value<'_>> {
    match field {
        Field::EventType => Some(Value::Text(input.event_type())),
        Field::EventText => input.text().map(Value::Text),
        Field::EventContentType => input.content_type().map(Value::Text),
        Field::FactKind => input.fact_kind().map(Value::Text),
        Field::SubjectIsNewcomer => input.is_newcomer().map(Value::Bool),
        Field::SubjectIsBot => input.is_bot().map(Value::Bool),
        Field::FactNotificationEligible => input.notification_eligible().map(Value::Bool),
        Field::FactCount => input.fact_count().map(Value::Count),
    }
}
fn text_value(field: TextField, input: &TrustedInput) -> Option<&str> {
    match field {
        TextField::EventType => Some(input.event_type()),
        TextField::EventText => input.text(),
        TextField::EventContentType => input.content_type(),
        TextField::FactKind => input.fact_kind(),
    }
}
fn exact_text(a: &str, b: &str, budget: &mut Budget) -> Result<bool, EvalError> {
    limits::check_text(a)?;
    budget.spend(1)?;
    if a.len() != b.len() {
        return Ok(false);
    }
    for (a, b) in a.bytes().zip(b.bytes()) {
        budget.spend(1)?;
        if a != b {
            return Ok(false);
        }
    }
    Ok(true)
}
fn contains(a: &str, b: &str, budget: &mut Budget) -> Result<bool, EvalError> {
    limits::check_text(a)?;
    budget.spend(1)?;
    if b.is_empty() {
        return Ok(true);
    }
    if b.len() > a.len() {
        return Ok(false);
    }
    // Valid UTF8 needle cannot spuriously begin at a continuation byte. Every
    // inspected byte/comparison is metered; no opaque/uninstrumented contains.
    for start in 0..=a.len() - b.len() {
        budget.spend(1)?;
        let mut same = true;
        for (a, b) in a.as_bytes()[start..start + b.len()]
            .iter()
            .zip(b.as_bytes())
        {
            budget.spend(1)?;
            if a != b {
                same = false;
                break;
            }
        }
        if same {
            return Ok(true);
        }
    }
    Ok(false)
}
fn eval(node: &Expr<'_>, input: &TrustedInput, budget: &mut Budget) -> Result<bool, EvalError> {
    budget.spend(1)?;
    match node {
        Expr::Eq(field, want) => Ok(match (field_value(*field, input), *want) {
            (Some(Value::Text(got)), Scalar::Text(want)) => exact_text(got, want, budget)?,
            (Some(Value::Bool(got)), Scalar::Bool(want)) => got == *want,
            (Some(Value::Count(got)), Scalar::Count(want)) => got == u64::from(*want),
            _ => false,
        }),
        Expr::Contains(field, want) => match text_value(*field, input) {
            Some(got) => contains(got, want, budget),
            None => Ok(false),
        },
        Expr::Regex(field, regex) => match text_value(*field, input) {
            Some(got) => Ok(regex.is_match(got, budget)?),
            None => Ok(false),
        },
        Expr::In(field, values) => {
            let Some(got) = text_value(*field, input) else {
                return Ok(false);
            };
            for want in *values {
                budget.spend(1)?;
                if exact_text(got, want, budget)? {
                    return Ok(true);
                }
            }
            Ok(false)
        }
        Expr::Count(comparison, want) => {
            let Some(got) = input.fact_count() else {
                return Ok(false);
            };
            let want = u64::from(*want);
            Ok(match comparison {
                Comparison::Gt => got > want,
                Comparison::Gte => got >= want,
                Comparison::Lt => got < want,
                Comparison::Lte => got <= want,
            })
        }
        Expr::Not(arg) => Ok(!eval(arg, input, budget)?),
        Expr::All(args) => {
            for arg in args {
                if !eval(arg, input, budget)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        Expr::Any(args) => {
            for arg in args {
                if eval(arg, input, budget)? {
                    return Ok(true);
                }
            }
            Ok(false)
        }
    }
}
/// Pure actual evaluation, not a plan/permission producer. S4 MUST use the SAME
/// Budget for this call and S3 build_plan, then finish/checkpoint before release.
/// Compilation and regex/IR allocation are included EVERY call; no per-pattern
/// or retained-IR budget reset is possible through this API.
pub(crate) fn evaluate(
    rule: &ValidatedRule,
    input: &TrustedInput,
    budget: &mut Budget,
) -> Result<bool, EvalError> {
    if rule.spec().tenant_id != input.tenant_id() || rule.spec().resource_id != input.resource_id()
    {
        return Err(EvalError::InvalidInput);
    }
    if input.fact_count().is_some_and(|count| count > 128) {
        return Err(EvalError::InvalidInput);
    }
    let compiled = compile(rule, budget)?;
    budget.spend(1)?;
    let trigger = match compiled.trigger {
        Trigger::Message => "MESSAGE",
        Trigger::JoinObserved => "JOIN_OBSERVED",
        Trigger::ModerationFact => "MODERATION_FACT",
    };
    let matched = compiled.enabled
        && exact_text(input.event_type(), trigger, budget)?
        && eval(&compiled.predicate, input, budget)?;
    budget.checkpoint()?;
    Ok(matched)
}
