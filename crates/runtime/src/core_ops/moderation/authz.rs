//! DEV-33 Wave 2 (S7 ownership): Role-free `ModerationCapability` evaluation, cross-tenant
//! isolation (`404 NOT_FOUND` on foreign tenants), revoked membership fail-closed guard,
//! and `permitted_actions` derivation for DEV-33 Moderation contracts.
//!
//! Initial Wave 1 seam stub scaffolded by S1 (with minimal working defaults so Wave 2
//! peers `S2`/`S4`/`S5`/`S8` can call these seams immediately); S7 owns full hardening
//! and unit tests in Wave 2.
#![allow(dead_code, unused_variables)]

use super::model::{ModerationCapability, ModerationError, ModerationState};
use crate::authority::model::{AuthorityState, Status};

/// Evaluates whether `subject_id` holds explicit role-free `cap` in `tenant_id`.
/// Role labels NEVER grant capabilities; revoked memberships fail closed.
pub fn has_moderation_capability(
    authority: &AuthorityState,
    moderation: &ModerationState,
    tenant_id: &str,
    subject_id: &str,
    cap: ModerationCapability,
    now_secs: i64,
) -> bool {
    let _ = now_secs;
    if authority
        .membership(tenant_id, subject_id)
        .is_some_and(|m| m.status == Status::Revoked)
    {
        return false;
    }
    moderation.has_capability(tenant_id, subject_id, cap)
}

/// Ensures `subject_id` has visibility into `tenant_id`; isolates foreign tenants with `404 NOT_FOUND`.
pub fn ensure_tenant_visible(
    authority: &AuthorityState,
    moderation: &ModerationState,
    tenant_id: &str,
    subject_id: &str,
    now_secs: i64,
) -> Result<(), ModerationError> {
    let _ = now_secs;
    let has_any_mod_cap = ModerationCapability::ALL
        .iter()
        .any(|&cap| moderation.has_capability(tenant_id, subject_id, cap));
    let has_membership = authority
        .membership(tenant_id, subject_id)
        .is_some_and(|m| m.status == Status::Active);
    if has_any_mod_cap || has_membership {
        Ok(())
    } else {
        Err(ModerationError::not_found("TENANT_NOT_VISIBLE"))
    }
}

/// Enforces tenant visibility (`404 NOT_FOUND` if foreign) and explicit capability (`403 FORBIDDEN`).
pub fn require_moderation_capability(
    authority: &AuthorityState,
    moderation: &ModerationState,
    tenant_id: &str,
    subject_id: &str,
    cap: ModerationCapability,
    now_secs: i64,
) -> Result<(), ModerationError> {
    ensure_tenant_visible(authority, moderation, tenant_id, subject_id, now_secs)?;
    if has_moderation_capability(authority, moderation, tenant_id, subject_id, cap, now_secs) {
        Ok(())
    } else {
        Err(ModerationError::forbidden("CAPABILITY_REQUIRED"))
    }
}

/// Computes the explicit DEV-33 capability strings held by `subject_id` in `tenant_id`.
pub fn permitted_actions_for_subject(
    authority: &AuthorityState,
    moderation: &ModerationState,
    tenant_id: &str,
    subject_id: &str,
    now_secs: i64,
) -> Vec<&'static str> {
    let mut out = Vec::new();
    for cap in ModerationCapability::ALL {
        if has_moderation_capability(authority, moderation, tenant_id, subject_id, cap, now_secs) {
            out.push(cap.as_str());
        }
    }
    out
}
