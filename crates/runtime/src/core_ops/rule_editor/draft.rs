//! DEV-34 Wave 2 (S2 ownership): `FC-MOD-RULE` — `CR-09.rule.draft.save.v1`
//! (`CREATE` / `UPDATE` draft save validating `RuleSpec` via `crate::rules::syntax::parse_rule`
//! and `crate::rules::evaluator::validate_compilation`, enforcing CAS `expected_version`,
//! idempotency, and immutable version history).
//!
//! Initial Wave 1 seam stub scaffolded by S1; S2 owns full implementation in Wave 2.
#![allow(dead_code, unused_variables)]

use super::{
    RuleEditorContext, RuleEditorError, RuleEditorOutcome,
    model::RuleEditorState,
};
use crate::{authority::model::AuthorityState, core_ops::entry::model::EntryControlState};
use serde_json::Value;

/// Handles `CR-09.rule.draft.save.v1` (`rule.draft`, CAS + idempotency).
pub fn handle_rule_draft_save(
    authority: &AuthorityState,
    entry: &EntryControlState,
    rule_editor: &mut RuleEditorState,
    ctx: &RuleEditorContext<'_>,
    req_val: &Value,
) -> Result<RuleEditorOutcome, RuleEditorError> {
    Err(RuleEditorError::invalid_state("NOT_IMPLEMENTED_YET"))
}
