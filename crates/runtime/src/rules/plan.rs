//! Readonly PREVIEW DATA, never an executable Delivery/Outbox permit or effect.
//! Canonical schema accepts 1..16 configured actions. A MATCH preview represents
//! the complete would-be active profile and therefore caps its output at8 intents.
//! A larger MATCH fails WHOLE; no prefix/truncation. NO_MATCH produces no intents.
//! This local shape check does not reserve a root, quota or causal ledger budget.
use super::{
    limits::{self, Budget, LimitError, LimitResult},
    model::{RestrictionDimension, RuleAction},
};
use serde::Serialize;

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub(crate) struct PreviewPlan {
    pub(crate) matched: bool,
    pub(crate) actions: Vec<RuleAction>,
}
/// S2 calls only AFTER actual predicate evaluation, using the SAME Budget used
/// for compilation/IR/regex/text. Caller must finish/checkpoint at final release.
/// No rule/tenant/subject/authority override can be introduced by an action.
pub(crate) fn build_plan(
    actions: &[RuleAction],
    matched: bool,
    budget: &mut Budget,
) -> LimitResult<PreviewPlan> {
    budget.checkpoint()?;
    if let Err(error) = limits::check_schema_actions(actions.len()) {
        return budget.reject(error);
    }
    // Validate the WHOLE configured allowlist even when it did not match.
    for action in actions {
        budget.spend(1)?;
        match action {
            RuleAction::Warn | RuleAction::Review => {}
            RuleAction::Restrict {
                duration_seconds,
                dimension,
            } => {
                if !(1..=limits::MAX_RESTRICT_SECONDS).contains(&u64::from(*duration_seconds))
                    || *dimension != RestrictionDimension::SendMessages
                {
                    return budget.reject(LimitError::Actions);
                }
            }
        }
    }
    if !matched {
        budget.checkpoint()?;
        return Ok(PreviewPlan {
            matched: false,
            actions: Vec::new(),
        });
    }
    if let Err(error) = limits::check_active_plan(actions.len()) {
        return budget.reject(error);
    }
    let bytes = actions
        .len()
        .checked_mul(std::mem::size_of::<RuleAction>())
        .ok_or(LimitError::Allocation)?;
    budget.allocate(bytes)?;
    // S1 canonical RuleAction owns NO dynamic buffers: fixed enum/duration/dimension.
    let mut output = Vec::new();
    if output.try_reserve_exact(actions.len()).is_err() {
        return budget.reject(LimitError::Allocation);
    }
    let actual_bytes = output
        .capacity()
        .checked_mul(std::mem::size_of::<RuleAction>())
        .ok_or(LimitError::Allocation)?;
    if actual_bytes > bytes {
        budget.allocate(actual_bytes - bytes)?;
    }
    for action in actions {
        budget.spend(1)?;
        output.push(action.clone());
    }
    budget.checkpoint()?;
    Ok(PreviewPlan {
        matched: true,
        actions: output,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn schema16_is_distinct_from_atomic_active8_and_exact_allowlist() {
        limits::check_schema_actions(16).unwrap();
        assert_eq!(limits::check_schema_actions(17), Err(LimitError::Actions));
        let configured = vec![RuleAction::Warn; 16];
        assert_eq!(
            build_plan(&configured, true, &mut Budget::new()),
            Err(LimitError::ActivePlan)
        );
        assert!(
            build_plan(&configured, false, &mut Budget::new())
                .unwrap()
                .actions
                .is_empty()
        );
        let mut budget = Budget::new();
        assert_eq!(
            build_plan(&vec![RuleAction::Warn; 9], true, &mut budget),
            Err(LimitError::ActivePlan)
        );
        assert_eq!(
            build_plan(&[RuleAction::Review], true, &mut budget),
            Err(LimitError::ActivePlan)
        );
        for duration in [1, 2_592_000] {
            let action = RuleAction::Restrict {
                duration_seconds: duration,
                dimension: RestrictionDimension::SendMessages,
            };
            assert_eq!(
                build_plan(&[action.clone()], true, &mut Budget::new())
                    .unwrap()
                    .actions,
                vec![action]
            );
        }
        let invalid = RuleAction::Restrict {
            duration_seconds: 0,
            dimension: RestrictionDimension::SendMessages,
        };
        assert_eq!(
            build_plan(&[invalid], true, &mut Budget::new()),
            Err(LimitError::Actions)
        );
    }
}
