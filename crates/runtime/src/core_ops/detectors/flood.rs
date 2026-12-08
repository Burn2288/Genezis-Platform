//! DEV-35 Wave 1 compile-clean stub (Wave 2 owned by S8):
//! Anti-Flood Rolling Window, Deduplication, Suppression & 24h Notice Cooldown.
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

/// `CR-18.flood.observe.v1` handler (Wave 2 implemented by S8).
pub fn handle_flood_observe(
    authority: &AuthorityState,
    entry: &EntryControlState,
    detectors: &mut DetectorsState,
    ctx: &DetectorsContext<'_>,
    req_val: &Value,
) -> Result<DetectorsOutcome, DetectorsError> {
    let _ = (authority, entry, detectors, ctx, req_val);
    Err(DetectorsError::invalid_state("NOT_IMPLEMENTED_YET"))
}
