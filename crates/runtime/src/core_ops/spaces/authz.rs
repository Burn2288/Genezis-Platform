//! DEV-31 Wave 2 (S7 ownership): Role-free capability evaluation, cross-tenant isolation
//! (`404 NOT_FOUND` on foreign tenants), and `permitted_actions` derivation for Spaces,
//! InitialSpacePolicy, and AccessGrant contracts.
//!
//! Initial Wave 1 seam stub scaffolded by S1 (with minimal working defaults so Wave 2
//! peers `S2`/`S4`/`S5` can call these seams immediately); S7 owns full hardening and
//! unit tests in Wave 2.
#![allow(dead_code, unused_variables)]

use super::model::{SpaceCapability, SpacesError, SpacesState};
use crate::authority::model::{AuthorityState, Status};

/// Evaluates whether `subject_id` holds explicit role-free `cap` in `tenant_id`.
/// Role labels NEVER grant capabilities by themselves.
pub fn has_space_capability(
    authority: &AuthorityState,
    spaces: &SpacesState,
    tenant_id: &str,
    subject_id: &str,
    cap: SpaceCapability,
    now_secs: i64,
) -> bool {
    let _ = (authority, now_secs);
    spaces.has_capability(tenant_id, subject_id, cap)
}

/// Ensures `subject_id` has visibility into `tenant_id`; isolates foreign tenants with `404 NOT_FOUND`.
pub fn ensure_tenant_visible(
    authority: &AuthorityState,
    spaces: &SpacesState,
    tenant_id: &str,
    subject_id: &str,
    now_secs: i64,
) -> Result<(), SpacesError> {
    let _ = now_secs;
    let has_any_space_cap = SpaceCapability::ALL
        .iter()
        .any(|&cap| spaces.has_capability(tenant_id, subject_id, cap));
    let has_membership = authority
        .membership(tenant_id, subject_id)
        .is_some_and(|m| m.status == Status::Active);
    if has_any_space_cap || has_membership {
        Ok(())
    } else {
        Err(SpacesError::not_found("TENANT_NOT_VISIBLE"))
    }
}

/// Enforces tenant visibility (`404 NOT_FOUND` if foreign) and explicit capability (`403 FORBIDDEN`).
pub fn require_space_capability(
    authority: &AuthorityState,
    spaces: &SpacesState,
    tenant_id: &str,
    subject_id: &str,
    cap: SpaceCapability,
    now_secs: i64,
) -> Result<(), SpacesError> {
    ensure_tenant_visible(authority, spaces, tenant_id, subject_id, now_secs)?;
    if has_space_capability(authority, spaces, tenant_id, subject_id, cap, now_secs) {
        Ok(())
    } else {
        Err(SpacesError::forbidden("CAPABILITY_REQUIRED"))
    }
}

/// Computes the explicit DEV-31 capability strings held by `subject_id` in `tenant_id`.
pub fn permitted_actions_for_subject(
    authority: &AuthorityState,
    spaces: &SpacesState,
    tenant_id: &str,
    subject_id: &str,
    now_secs: i64,
) -> Vec<&'static str> {
    let mut out = Vec::new();
    for cap in SpaceCapability::ALL {
        if has_space_capability(authority, spaces, tenant_id, subject_id, cap, now_secs) {
            out.push(cap.as_str());
        }
    }
    out
}
