//! DEV-34 Wave 2 (S5 ownership): `FC-MOD-PUBLISH` + `FC-MOD-ROLLBACK` —
//! `CR-09.rule.publish.v1`, `CR-09.rule.rollback.v1`, and `CR-09.rule.disable.v1`
//! (Step-Up proof consumption via `consume_rule_step_up`, CAS `expected_version`,
//! idempotency, and monotonic forward immutable version snapshots).
//!
//! Initial Wave 1 seam stub scaffolded by S1; S5 owns full implementation in Wave 2.
#![allow(dead_code, unused_variables)]

use super::{
    RuleEditorContext, RuleEditorError, RuleEditorOutcome,
    model::RuleEditorState,
};
use crate::{
    authority::model::AuthorityState,
    core_ops::management_ops::ManagementOpsState,
    mfa::step_up::StepUpState,
};
use serde_json::Value;

/// Handles `CR-09.rule.publish.v1` (`rule.publish`, Step-Up required).
pub fn handle_rule_publish(
    authority: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
    rule_editor: &mut RuleEditorState,
    ctx: &RuleEditorContext<'_>,
    req_val: &Value,
) -> Result<RuleEditorOutcome, RuleEditorError> {
    Err(RuleEditorError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// Handles `CR-09.rule.rollback.v1` (`rule.rollback`, Step-Up required; appends monotonic forward version).
pub fn handle_rule_rollback(
    authority: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
    rule_editor: &mut RuleEditorState,
    ctx: &RuleEditorContext<'_>,
    req_val: &Value,
) -> Result<RuleEditorOutcome, RuleEditorError> {
    Err(RuleEditorError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// Handles `CR-09.rule.disable.v1` (`rule.disable`, Step-Up required; appends monotonic DISABLED version).
pub fn handle_rule_disable(
    authority: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
    rule_editor: &mut RuleEditorState,
    ctx: &RuleEditorContext<'_>,
    req_val: &Value,
) -> Result<RuleEditorOutcome, RuleEditorError> {
    Err(RuleEditorError::invalid_state("NOT_IMPLEMENTED_YET"))
}
