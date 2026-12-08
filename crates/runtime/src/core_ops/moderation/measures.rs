//! DEV-33 Wave 2 (S5 ownership): `FC-MOD-MANUAL` — `CR-08.moderation.external.set.v1`
//! (managing `ExternalRestrictionFact` readbacks with CAS + idempotency) and
//! `record_entry_restriction_audit` post-commit audit hook for unmodified Frozen D2
//! `CR-08.restriction.{apply,lift}.v1` in `entry/flexible.rs`.
//!
//! Initial Wave 1 seam stub scaffolded by S1 (with minimal working `record_entry_restriction_audit`);
//! S5 owns full implementation in Wave 2.
#![allow(dead_code, unused_variables)]

use super::{
    ModerationContext, ModerationError, ModerationOutcome, fresh_id,
    model::{ModerationAuditEntry, ModerationState},
};
use crate::{authority::model::AuthorityState, core_ops::entry::model::EntryControlState};
use serde_json::Value;

/// Handles `CR-08.moderation.external.set.v1` (`moderation.restrict`, CAS + idempotency).
pub fn handle_external_fact_set(
    authority: &AuthorityState,
    entry: &EntryControlState,
    moderation: &mut ModerationState,
    ctx: &ModerationContext<'_>,
    req_val: &Value,
) -> Result<ModerationOutcome, ModerationError> {
    Err(ModerationError::invalid_state("NOT_IMPLEMENTED_YET"))
}

/// Hook invoked inside `browser_session.rs::handle_entry_contract` whenever
/// `CR-08.restriction.apply.v1` or `CR-08.restriction.lift.v1` commits (`outcome.mutated`)
/// so `entry/flexible.rs` remains completely unmodified while `ModerationState::audit_log`
/// captures every restriction mutation atomically inside the same PostgreSQL UOW.
pub fn record_entry_restriction_audit(
    moderation: &mut ModerationState,
    entry: &EntryControlState,
    actor_id: &str,
    child_id: &str,
    envelope: &Value,
    now_secs: i64,
) {
    let Some(restriction_id) = envelope
        .get("result")
        .and_then(|r| r.get("restriction_id"))
        .and_then(Value::as_str)
    else {
        return;
    };
    let outcome_state = envelope
        .get("result")
        .and_then(|r| r.get("state"))
        .and_then(Value::as_str)
        .unwrap_or("UNKNOWN")
        .to_owned();
    let (tenant_id, resource_id, subject_id, summary) =
        if let Some(rec) = entry.restrictions.get(restriction_id) {
            (
                rec.tenant_id.clone(),
                rec.resource_id.clone(),
                rec.subject_id.clone(),
                format!(
                    "{} {} cause={} state={}",
                    child_id,
                    restriction_id,
                    rec.cause.as_str(),
                    outcome_state
                ),
            )
        } else {
            (
                String::new(),
                String::new(),
                String::new(),
                format!("{} {} state={}", child_id, restriction_id, outcome_state),
            )
        };
    let audit_id = fresh_id(moderation, "aud-mod");
    moderation.audit_log.push(ModerationAuditEntry {
        id: audit_id,
        at_secs: now_secs,
        tenant_id,
        resource_id,
        actor_id: actor_id.to_owned(),
        subject_id,
        command_id: child_id.to_owned(),
        target_id: restriction_id.to_owned(),
        outcome_state,
        summary,
    });
}
