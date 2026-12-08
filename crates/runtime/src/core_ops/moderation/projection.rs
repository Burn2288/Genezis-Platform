//! DEV-33 Wave 2 (S4 ownership): `CR-08.moderation.projection.v1` unified read-only
//! moderation workspace snapshot combining resources, policy versions, observable signals,
//! active/lifted restrictions, combined effective subjects, external facts, audit log,
//! and role-free `permitted_actions`.
//!
//! Initial Wave 1 seam stub scaffolded by S1; S4 owns full implementation in Wave 2.
#![allow(dead_code, unused_variables)]

use super::{
    ModerationContext, ModerationError, ModerationOutcome,
    model::ModerationState,
};
use crate::{
    authority::model::AuthorityState,
    core_ops::{entry::model::EntryControlState, management_ops::ManagementOpsState},
};
use serde_json::Value;

/// Handles `CR-08.moderation.projection.v1` (`moderation.read`, read-only session).
pub fn handle_moderation_projection(
    authority: &AuthorityState,
    mgmt: &ManagementOpsState,
    entry: &EntryControlState,
    moderation: &ModerationState,
    ctx: &ModerationContext<'_>,
    req_val: &Value,
) -> Result<ModerationOutcome, ModerationError> {
    Err(ModerationError::invalid_state("NOT_IMPLEMENTED_YET"))
}
