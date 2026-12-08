//! DEV-34 Wave 2 (S4 ownership): `CR-09.rule.list.v1` (Frozen D2 paged rule list)
//! and `CR-09.rule.projection.v1` (read-only Rule Editor workspace snapshot).
//!
//! Initial Wave 1 seam stub scaffolded by S1; S4 owns full implementation in Wave 2.
#![allow(dead_code, unused_variables)]

use super::{
    RuleEditorContext, RuleEditorError, RuleEditorOutcome,
    model::RuleEditorState,
};
use crate::{
    authority::model::AuthorityState,
    core_ops::{entry::model::EntryControlState, management_ops::ManagementOpsState},
};
use serde_json::Value;

/// Handles `CR-09.rule.list.v1` (`rule.read`, read-only paged list).
pub fn handle_rule_list(
    authority: &AuthorityState,
    rule_editor: &RuleEditorState,
    ctx: &RuleEditorContext<'_>,
    req_val: &Value,
) -> Result<RuleEditorOutcome, RuleEditorError> {
    Err(RuleEditorError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// Handles `CR-09.rule.projection.v1` (`rule.read`, read-only UI workspace snapshot).
pub fn handle_rule_projection(
    authority: &AuthorityState,
    mgmt: &ManagementOpsState,
    entry: &EntryControlState,
    rule_editor: &RuleEditorState,
    ctx: &RuleEditorContext<'_>,
    req_val: &Value,
) -> Result<RuleEditorOutcome, RuleEditorError> {
    Err(RuleEditorError::invalid_state("NOT_IMPLEMENTED_YET"))
}
