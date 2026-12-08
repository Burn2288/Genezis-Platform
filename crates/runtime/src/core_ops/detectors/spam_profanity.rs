//! DEV-35 Wave 1 compile-clean stub (Wave 2 owned by S2):
//! Anti-Spam, Localized Anti-Profanity (`RU`/`EN`), Policy Updates & Review Decisions.
#![allow(dead_code)]

use super::{
    DetectorsContext, DetectorsOutcome,
    model::{DetectorsError, DetectorsState},
};
use crate::{
    authority::model::AuthorityState,
    core_ops::entry::model::EntryControlState,
};
use serde_json::Value;

/// `CR-18.rule.evaluate.v1` handler (Wave 2 implemented by S2).
pub fn handle_rule_evaluate(
    authority: &AuthorityState,
    entry: &EntryControlState,
    detectors: &mut DetectorsState,
    ctx: &DetectorsContext<'_>,
    req_val: &Value,
) -> Result<DetectorsOutcome, DetectorsError> {
    let _ = (authority, entry, detectors, ctx, req_val);
    Err(DetectorsError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// `CR-18.detectors.policy.update.v1` handler (Wave 2 implemented by S2).
pub fn handle_policy_update(
    authority: &AuthorityState,
    entry: &EntryControlState,
    detectors: &mut DetectorsState,
    ctx: &DetectorsContext<'_>,
    req_val: &Value,
) -> Result<DetectorsOutcome, DetectorsError> {
    let _ = (authority, entry, detectors, ctx, req_val);
    Err(DetectorsError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// `CR-18.detectors.review.decide.v1` handler (Wave 2 implemented by S2).
pub fn handle_review_decide(
    authority: &AuthorityState,
    detectors: &mut DetectorsState,
    ctx: &DetectorsContext<'_>,
    req_val: &Value,
) -> Result<DetectorsOutcome, DetectorsError> {
    let _ = (authority, detectors, ctx, req_val);
    Err(DetectorsError::invalid_state("NOT_IMPLEMENTED_YET"))
}
