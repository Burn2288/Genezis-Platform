//! DEV-34 Wave 2 (S7 ownership): Role-free `RuleEditorCapability` evaluation, cross-tenant
//! isolation (`404 NOT_FOUND` on foreign tenants), revoked membership fail-closed guard,
//! and `permitted_actions` derivation for DEV-34 Rule Editor contracts.
//!
//! Initial Wave 1 seam stub scaffolded by S1 (with minimal working defaults so Wave 2
//! peers `S2`/`S4`/`S5`/`S8` can call these seams immediately); S7 owns full hardening
//! and unit tests in Wave 2.
#![allow(dead_code, unused_variables)]

use super::model::{RuleEditorCapability, RuleEditorError, RuleEditorState};
use crate::authority::model::{AuthorityState, Status};

/// Evaluates whether `subject_id` holds explicit role-free `cap` in `tenant_id`.
/// Role labels NEVER grant capabilities; revoked memberships fail closed.
pub fn has_rule_capability(
    authority: &AuthorityState,
    rule_editor: &RuleEditorState,
    tenant_id: &str,
    subject_id: &str,
    cap: RuleEditorCapability,
    now_secs: i64,
) -> bool {
    let _ = now_secs;
    if authority
        .membership(tenant_id, subject_id)
        .is_some_and(|m| m.status == Status::Revoked)
    {
        return false;
    }
    rule_editor.has_capability(tenant_id, subject_id, cap)
}

/// Ensures `subject_id` has visibility into `tenant_id`; isolates foreign tenants with `404 NOT_FOUND`.
pub fn ensure_tenant_visible(
    authority: &AuthorityState,
    rule_editor: &RuleEditorState,
    tenant_id: &str,
    subject_id: &str,
    now_secs: i64,
) -> Result<(), RuleEditorError> {
    let _ = now_secs;
    let has_any_rule_cap = RuleEditorCapability::ALL
        .iter()
        .any(|&cap| rule_editor.has_capability(tenant_id, subject_id, cap));
    let has_membership = authority
        .membership(tenant_id, subject_id)
        .is_some_and(|m| m.status == Status::Active);
    if has_any_rule_cap || has_membership {
        Ok(())
    } else {
        Err(RuleEditorError::not_found("TENANT_NOT_VISIBLE"))
    }
}

/// Enforces tenant visibility (`404 NOT_FOUND` if foreign) and explicit capability (`403 FORBIDDEN`).
pub fn require_rule_capability(
    authority: &AuthorityState,
    rule_editor: &RuleEditorState,
    tenant_id: &str,
    subject_id: &str,
    cap: RuleEditorCapability,
    now_secs: i64,
) -> Result<(), RuleEditorError> {
    ensure_tenant_visible(authority, rule_editor, tenant_id, subject_id, now_secs)?;
    if has_rule_capability(authority, rule_editor, tenant_id, subject_id, cap, now_secs) {
        Ok(())
    } else {
        Err(RuleEditorError::forbidden("CAPABILITY_REQUIRED"))
    }
}

/// Computes the explicit DEV-34 capability strings held by `subject_id` in `tenant_id`.
pub fn permitted_actions_for_subject(
    authority: &AuthorityState,
    rule_editor: &RuleEditorState,
    tenant_id: &str,
    subject_id: &str,
    now_secs: i64,
) -> Vec<&'static str> {
    let mut out = Vec::new();
    for cap in RuleEditorCapability::ALL {
        if has_rule_capability(authority, rule_editor, tenant_id, subject_id, cap, now_secs) {
            out.push(cap.as_str());
        }
    }
    out
}
