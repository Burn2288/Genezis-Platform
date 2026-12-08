//! DEV-34 Wave 2 (S8 ownership): `FC-MOD-PREVIEW` — `CR-09.rule.preview.v1`
//! (strictly read-only dry-run evaluation against `RuleSampleEvent`s using `crate::rules`
//! bounded evaluator; NEVER mutates DB state, durable quota, or outbox counters).
//!
//! Initial Wave 1 seam stub scaffolded by S1; S8 owns full implementation in Wave 2.
#![allow(dead_code, unused_variables)]

use super::{
    RuleEditorContext, RuleEditorError, RuleEditorOutcome,
    model::RuleEditorState,
};
use crate::authority::model::AuthorityState;
use serde_json::Value;

/// Handles `CR-09.rule.preview.v1` (`rule.preview`, strictly read-only dry run).
pub fn handle_rule_preview(
    authority: &AuthorityState,
    rule_editor: &RuleEditorState,
    ctx: &RuleEditorContext<'_>,
    req_val: &Value,
) -> Result<RuleEditorOutcome, RuleEditorError> {
    Err(RuleEditorError::invalid_state("NOT_IMPLEMENTED_YET"))
}
