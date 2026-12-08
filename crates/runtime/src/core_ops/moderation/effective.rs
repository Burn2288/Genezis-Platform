//! DEV-33 Wave 2 (S8 ownership): `FC-MOD-EFFECTIVE` — `evaluate_effective_subject`
//! combining active `EntryControlState::restrictions` across independent causes
//! (`ONBOARDING`, `SPAM`, `ABUSE`, `MANUAL`) + `ModerationState::external_facts`
//! (preserving `UNKNOWN_EXTERNAL` / `raise_rights_deferred` honestly) and
//! `CR-08.moderation.effective.read.v1`.
//!
//! Initial Wave 1 seam stub scaffolded by S1; S8 owns full implementation in Wave 2.
#![allow(dead_code, unused_variables)]

use super::{
    ModerationContext, ModerationError, ModerationOutcome,
    model::{
        EffectiveState, EffectiveSubjectEvaluation, ExternalReadbackState, ModerationState,
    },
};
use crate::{authority::model::AuthorityState, core_ops::entry::model::EntryControlState};
use serde_json::Value;

/// Evaluates the combined effective restriction state for `(tenant_id, resource_id, subject_id)`
/// at `at_secs`, separating active/blocking/expired/lifted causes and external deny readbacks.
pub fn evaluate_effective_subject(
    entry: &EntryControlState,
    moderation: &ModerationState,
    tenant_id: &str,
    resource_id: &str,
    subject_id: &str,
    at_secs: i64,
) -> EffectiveSubjectEvaluation {
    let _ = (entry, moderation, tenant_id);
    EffectiveSubjectEvaluation {
        subject_id: subject_id.to_owned(),
        resource_id: resource_id.to_owned(),
        evaluated_at_secs: at_secs,
        effective_state: EffectiveState::Unrestricted,
        send_messages: true,
        send_media: true,
        join: true,
        active_causes: Vec::new(),
        blocking_causes: Vec::new(),
        expired_causes: Vec::new(),
        lifted_causes: Vec::new(),
        active_restriction_ids: Vec::new(),
        external_readback_state: ExternalReadbackState::None,
        external_denies: Vec::new(),
        raise_rights_deferred: false,
        explanation: "Effective evaluation stub pending Wave 2 S8".to_owned(),
    }
}

/// Handles `CR-08.moderation.effective.read.v1` (`moderation.read`).
pub fn handle_effective_read(
    authority: &AuthorityState,
    entry: &EntryControlState,
    moderation: &ModerationState,
    ctx: &ModerationContext<'_>,
    req_val: &Value,
) -> Result<ModerationOutcome, ModerationError> {
    Err(ModerationError::invalid_state("NOT_IMPLEMENTED_YET"))
}
