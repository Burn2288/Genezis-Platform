//! DEV-35 Wave 1 compile-clean default authz seam (Wave 2 owned by S7).
//!
//! Role-free `DetectorCapability` evaluation, cross-tenant isolation (`404 NOT_FOUND`
//! on foreign tenants), revoked membership fail-closed guard (`403 FORBIDDEN`),
//! inactive project guard, and `permitted_actions` derivation for DEV-35 Detectors &
//! Newcomer/Raid Protection contracts.
//!
//! Security invariants:
//! - Role labels (`OWNER`, `ADMIN`, `MODERATOR`, `MEMBER`, `APPLICANT`) NEVER grant
//!   capabilities by themselves.
//! - Inactive projects in `AuthorityState` fail closed.
//! - Explicitly `Status::Revoked` memberships in `AuthorityState` fail closed even if
//!   stale capabilities remain in `DetectorsState`.
//! - Uses caller-supplied `now_secs` only; zero ambient `Utc::now()` / `Local::now()`.
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains, zero reserved `gen` identifiers).
#![allow(dead_code)]

use super::{
    DetectorsContext, ensure_not_bootstrap,
    model::{DetectorCapability, DetectorsError, DetectorsState, is_valid_opaque_id},
};
use crate::authority::model::{AuthorityState, ProjectStatus, Status};

fn is_valid_actor_or_tenant(value: &str) -> bool {
    is_valid_opaque_id(value) && !value.trim().is_empty()
}

fn is_project_inactive(authority: &AuthorityState, tenant_id: &str) -> bool {
    authority
        .projects
        .get(tenant_id)
        .is_some_and(|p| p.status != ProjectStatus::Active)
}

fn has_active_authority_membership(
    authority: &AuthorityState,
    tenant_id: &str,
    subject_id: &str,
) -> bool {
    authority
        .membership(tenant_id, subject_id)
        .is_some_and(|m| m.status == Status::Active)
}

fn is_membership_revoked(authority: &AuthorityState, tenant_id: &str, subject_id: &str) -> bool {
    authority
        .membership(tenant_id, subject_id)
        .is_some_and(|m| m.status == Status::Revoked)
}

fn has_any_detector_capability(
    detectors: &DetectorsState,
    tenant_id: &str,
    subject_id: &str,
) -> bool {
    DetectorCapability::ALL
        .iter()
        .any(|&cap| detectors.has_capability(tenant_id, subject_id, cap))
}

/// Evaluates whether `subject_id` holds explicit role-free `cap` in `tenant_id`.
pub fn has_detector_capability(
    authority: &AuthorityState,
    detectors: &DetectorsState,
    tenant_id: &str,
    subject_id: &str,
    cap: DetectorCapability,
    now_secs: i64,
) -> bool {
    let _ = now_secs;
    if !is_valid_actor_or_tenant(tenant_id) || !is_valid_actor_or_tenant(subject_id) {
        return false;
    }
    if is_project_inactive(authority, tenant_id) {
        return false;
    }
    if is_membership_revoked(authority, tenant_id, subject_id) {
        return false;
    }
    detectors.has_capability(tenant_id, subject_id, cap)
}

/// Ensures `subject_id` has visibility into `tenant_id`:
/// - Invalid identifiers or inactive projects fail closed with `404 NOT_FOUND`.
/// - Explicitly `Status::Revoked` membership returns `403 FORBIDDEN`.
/// - Foreign tenants lacking active membership and explicit detector capabilities fail
///   closed with `404 NOT_FOUND`.
pub fn ensure_tenant_visible(
    authority: &AuthorityState,
    detectors: &DetectorsState,
    tenant_id: &str,
    subject_id: &str,
    now_secs: i64,
) -> Result<(), DetectorsError> {
    let _ = now_secs;
    if !is_valid_actor_or_tenant(tenant_id) || !is_valid_actor_or_tenant(subject_id) {
        return Err(DetectorsError::not_found("TENANT_NOT_VISIBLE"));
    }
    if is_project_inactive(authority, tenant_id) {
        return Err(DetectorsError::not_found("TENANT_NOT_VISIBLE"));
    }
    if is_membership_revoked(authority, tenant_id, subject_id) {
        return Err(DetectorsError::forbidden("MEMBERSHIP_REVOKED"));
    }
    if has_any_detector_capability(detectors, tenant_id, subject_id)
        || has_active_authority_membership(authority, tenant_id, subject_id)
    {
        Ok(())
    } else {
        Err(DetectorsError::not_found("TENANT_NOT_VISIBLE"))
    }
}

/// Enforces tenant visibility (`404 NOT_FOUND` if foreign, `403 FORBIDDEN` if revoked)
/// and explicit role-free capability (`403 FORBIDDEN` when visible but missing `cap`).
pub fn require_detector_capability(
    authority: &AuthorityState,
    detectors: &DetectorsState,
    tenant_id: &str,
    subject_id: &str,
    cap: DetectorCapability,
    now_secs: i64,
) -> Result<(), DetectorsError> {
    ensure_tenant_visible(authority, detectors, tenant_id, subject_id, now_secs)?;
    if has_detector_capability(authority, detectors, tenant_id, subject_id, cap, now_secs) {
        Ok(())
    } else {
        Err(DetectorsError::forbidden("CAPABILITY_REQUIRED"))
    }
}

/// Enforces non-bootstrap session (`403`), authenticated `subject_id` (`401`),
/// tenant visibility (`404`/`403`), and explicit capability (`403`).
pub fn require_session_detector_capability(
    authority: &AuthorityState,
    detectors: &DetectorsState,
    ctx: &DetectorsContext<'_>,
    tenant_id: &str,
    cap: DetectorCapability,
) -> Result<(), DetectorsError> {
    ensure_not_bootstrap(ctx)?;
    if !is_valid_actor_or_tenant(ctx.subject_id) {
        return Err(DetectorsError::unauthenticated("SUBJECT_REQUIRED"));
    }
    require_detector_capability(
        authority,
        detectors,
        tenant_id,
        ctx.subject_id,
        cap,
        ctx.now_secs,
    )
}

/// Returns the deterministic ordered list of role-free detector action strings permitted
/// for `subject_id` in `tenant_id`.
pub fn permitted_actions_for_subject(
    authority: &AuthorityState,
    detectors: &DetectorsState,
    tenant_id: &str,
    subject_id: &str,
    now_secs: i64,
) -> Vec<String> {
    let mut out = Vec::new();
    for cap in DetectorCapability::ALL {
        if has_detector_capability(authority, detectors, tenant_id, subject_id, cap, now_secs) {
            out.push(cap.as_str().to_owned());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authority::model::{Membership, Project, Role};
    use crate::core_ops::detectors::model::DEV35_SEED_TS_SECS;

    #[test]
    fn authz_defaults_enforce_tenant_isolation_role_free_caps_and_revocation() {
        let mut auth = AuthorityState::default();
        auth.projects.insert(
            "proj-alpha".to_owned(),
            Project {
                id: "proj-alpha".to_owned(),
                owner_subject_id: "subj-dev25-owner".to_owned(),
                ownership_epoch: 1,
                version: 1,
                status: ProjectStatus::Active,
            },
        );
        auth.memberships.insert(
            "mem-member".to_owned(),
            Membership {
                id: "mem-member".to_owned(),
                subject_id: "subj-dev25-member".to_owned(),
                project_id: "proj-alpha".to_owned(),
                role: Role::Member,
                epoch: 1,
                version: 1,
                status: Status::Active,
            },
        );
        auth.memberships.insert(
            "mem-revoked".to_owned(),
            Membership {
                id: "mem-revoked".to_owned(),
                subject_id: "subj-dev25-admin".to_owned(),
                project_id: "proj-alpha".to_owned(),
                role: Role::Admin,
                epoch: 1,
                version: 1,
                status: Status::Revoked,
            },
        );

        let mut det = DetectorsState::default();
        det.seed_synthetic_dev35(DEV35_SEED_TS_SECS);

        // Foreign tenant subject -> 404
        let foreign_err = require_detector_capability(
            &auth,
            &det,
            "proj-alpha",
            "subj-dev25-foreign",
            DetectorCapability::DetectorsRead,
            DEV35_SEED_TS_SECS,
        )
        .expect_err("foreign subject must receive 404");
        assert_eq!(foreign_err.status, 404);

        // Visible member without capability -> 403
        let member_err = require_detector_capability(
            &auth,
            &det,
            "proj-alpha",
            "subj-dev25-member",
            DetectorCapability::DetectorsRead,
            DEV35_SEED_TS_SECS,
        )
        .expect_err("member without capability must receive 403");
        assert_eq!(member_err.status, 403);

        // Revoked admin -> 403 fail-closed even with seeded capabilities
        let revoked_err = require_detector_capability(
            &auth,
            &det,
            "proj-alpha",
            "subj-dev25-admin",
            DetectorCapability::DetectorsPolicyManage,
            DEV35_SEED_TS_SECS,
        )
        .expect_err("revoked membership must fail closed");
        assert_eq!(revoked_err.status, 403);
        assert!(
            permitted_actions_for_subject(
                &auth,
                &det,
                "proj-alpha",
                "subj-dev25-admin",
                DEV35_SEED_TS_SECS,
            )
            .is_empty()
        );

        // Owner holds all 5
        assert_eq!(
            permitted_actions_for_subject(
                &auth,
                &det,
                "proj-alpha",
                "subj-dev25-owner",
                DEV35_SEED_TS_SECS,
            )
            .len(),
            5
        );
    }
}
