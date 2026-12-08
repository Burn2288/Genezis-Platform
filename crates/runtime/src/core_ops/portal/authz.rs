//! DEV-36 Wave 1 compile-clean default authz seam (Wave 2 owned by S7).
//!
//! Role-free `PortalCapability` evaluation, cross-tenant isolation (`404 NOT_FOUND`
//! on foreign tenants), revoked membership fail-closed guard (`403 FORBIDDEN`),
//! strict OP lane separation (`403 OP_LANE_REQUIRED`), inactive project guard, and
//! `permitted_actions` derivation for DEV-36 Portal contracts.
//!
//! Security invariants:
//! - Role labels (`OWNER`, `ADMIN`, `MODERATOR`, `MEMBER`, `APPLICANT`) NEVER grant
//!   capabilities by themselves.
//! - Freemium plan entitlements NEVER grant admin/mod/OP authority.
//! - Dedicated OP lane requires explicit membership in `PortalState::op_actors` AND
//!   explicit `PortalOp*` capability (tenant-only owner/admin/mod/member fail closed
//!   with `403 OP_LANE_REQUIRED`).
//! - Inactive projects and explicitly `Status::Revoked` memberships in `AuthorityState`
//!   fail closed even if stale capabilities remain in `PortalState`.
//! - Uses caller-supplied `now_secs` only; zero ambient `Utc::now()` / `Local::now()`.
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains, zero reserved `gen` identifiers).
#![allow(dead_code)]

use super::{
    PortalContext, ensure_not_bootstrap,
    model::{PortalCapability, PortalError, PortalState, is_valid_opaque_id},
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

fn has_any_portal_capability(portal: &PortalState, tenant_id: &str, subject_id: &str) -> bool {
    PortalCapability::ALL
        .iter()
        .any(|&cap| portal.has_capability(tenant_id, subject_id, cap))
}

/// Evaluates whether `subject_id` is an active, non-revoked OP-lane eligible actor.
/// Regular tenant-only actors (`owner`, `admin`, `mod`, `member`) ALWAYS return `false`.
pub fn is_op_eligible(
    authority: &AuthorityState,
    portal: &PortalState,
    tenant_id: &str,
    subject_id: &str,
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
    portal.is_op_actor(subject_id)
}

/// Evaluates whether `subject_id` holds explicit role-free `cap` in `tenant_id`.
pub fn has_portal_capability(
    authority: &AuthorityState,
    portal: &PortalState,
    tenant_id: &str,
    subject_id: &str,
    cap: PortalCapability,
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
    if cap.is_op_lane() && !portal.is_op_actor(subject_id) {
        return false;
    }
    portal.has_capability(tenant_id, subject_id, cap)
}

/// Ensures `subject_id` has visibility into `tenant_id`:
/// - Invalid identifiers or inactive projects fail closed with `404 NOT_FOUND`.
/// - Explicitly `Status::Revoked` membership returns `403 FORBIDDEN`.
/// - Foreign tenants lacking active membership and explicit portal capabilities fail
///   closed with `404 NOT_FOUND` (`TENANT_NOT_VISIBLE`).
pub fn ensure_tenant_visible(
    authority: &AuthorityState,
    portal: &PortalState,
    tenant_id: &str,
    subject_id: &str,
    now_secs: i64,
) -> Result<(), PortalError> {
    let _ = now_secs;
    if !is_valid_actor_or_tenant(tenant_id) || !is_valid_actor_or_tenant(subject_id) {
        return Err(PortalError::not_found("TENANT_NOT_VISIBLE"));
    }
    if is_project_inactive(authority, tenant_id) {
        return Err(PortalError::not_found("TENANT_NOT_VISIBLE"));
    }
    if is_membership_revoked(authority, tenant_id, subject_id) {
        return Err(PortalError::forbidden("MEMBERSHIP_REVOKED"));
    }
    if has_any_portal_capability(portal, tenant_id, subject_id)
        || has_active_authority_membership(authority, tenant_id, subject_id)
    {
        Ok(())
    } else {
        Err(PortalError::not_found("TENANT_NOT_VISIBLE"))
    }
}

/// Enforces tenant visibility (`404` if foreign, `403` if revoked) and explicit role-free
/// capability (`403 OP_LANE_REQUIRED` for OP capabilities without OP eligibility, `403`
/// otherwise).
pub fn require_portal_capability(
    authority: &AuthorityState,
    portal: &PortalState,
    tenant_id: &str,
    subject_id: &str,
    cap: PortalCapability,
    now_secs: i64,
) -> Result<(), PortalError> {
    ensure_tenant_visible(authority, portal, tenant_id, subject_id, now_secs)?;
    if cap.is_op_lane() && !is_op_eligible(authority, portal, tenant_id, subject_id, now_secs) {
        return Err(PortalError::op_lane_required());
    }
    if has_portal_capability(authority, portal, tenant_id, subject_id, cap, now_secs) {
        Ok(())
    } else {
        Err(PortalError::forbidden("CAPABILITY_REQUIRED"))
    }
}

/// Enforces non-bootstrap session (`403`), authenticated `subject_id` (`401`),
/// tenant visibility (`404`/`403`), and explicit capability (`403`).
pub fn require_session_portal_capability(
    authority: &AuthorityState,
    portal: &PortalState,
    ctx: &PortalContext<'_>,
    tenant_id: &str,
    cap: PortalCapability,
) -> Result<(), PortalError> {
    ensure_not_bootstrap(ctx)?;
    if !is_valid_actor_or_tenant(ctx.subject_id) {
        return Err(PortalError::unauthenticated("SUBJECT_REQUIRED"));
    }
    require_portal_capability(authority, portal, tenant_id, ctx.subject_id, cap, ctx.now_secs)
}

/// Enforces dedicated OP lane (`403 OP_LANE_REQUIRED` for tenant-only sessions) plus
/// explicit OP capability (`PortalOpRead` / `PortalOpCase` / `PortalOpJitAuthorize`).
pub fn require_op_lane(
    authority: &AuthorityState,
    portal: &PortalState,
    ctx: &PortalContext<'_>,
    tenant_id: &str,
    cap: PortalCapability,
) -> Result<(), PortalError> {
    ensure_not_bootstrap(ctx)?;
    if !is_valid_actor_or_tenant(ctx.subject_id) {
        return Err(PortalError::unauthenticated("SUBJECT_REQUIRED"));
    }
    if is_membership_revoked(authority, tenant_id, ctx.subject_id) {
        return Err(PortalError::forbidden("MEMBERSHIP_REVOKED"));
    }
    if !is_op_eligible(authority, portal, tenant_id, ctx.subject_id, ctx.now_secs) {
        return Err(PortalError::op_lane_required());
    }
    if has_portal_capability(authority, portal, tenant_id, ctx.subject_id, cap, ctx.now_secs) {
        Ok(())
    } else {
        Err(PortalError::op_lane_required())
    }
}

/// Returns the deterministic ordered list of role-free portal action strings permitted
/// for `subject_id` in `tenant_id`.
pub fn permitted_actions_for_subject(
    authority: &AuthorityState,
    portal: &PortalState,
    tenant_id: &str,
    subject_id: &str,
    now_secs: i64,
) -> Vec<String> {
    let mut out = Vec::new();
    for cap in PortalCapability::ALL {
        if has_portal_capability(authority, portal, tenant_id, subject_id, cap, now_secs) {
            out.push(cap.as_str().to_owned());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authority::model::{Membership, Project, Role};
    use crate::core_ops::portal::model::DEV36_SEED_TS_SECS;

    #[test]
    fn authz_defaults_enforce_tenant_isolation_op_lane_and_revocation() {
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
            "mem-owner".to_owned(),
            Membership {
                id: "mem-owner".to_owned(),
                subject_id: "subj-dev25-owner".to_owned(),
                project_id: "proj-alpha".to_owned(),
                role: Role::Owner,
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

        let mut portal = PortalState::default();
        portal.seed_synthetic_dev36(DEV36_SEED_TS_SECS);

        // Foreign tenant -> 404
        let ferr = require_portal_capability(
            &auth,
            &portal,
            "proj-alpha",
            "subj-dev25-foreign",
            PortalCapability::PortalRead,
            DEV36_SEED_TS_SECS,
        )
        .expect_err("foreign subject must receive 404");
        assert_eq!(ferr.status, 404);

        // Regular owner attempting OP lane -> 403 OP_LANE_REQUIRED
        let op_err = require_portal_capability(
            &auth,
            &portal,
            "proj-alpha",
            "subj-dev25-owner",
            PortalCapability::PortalOpCase,
            DEV36_SEED_TS_SECS,
        )
        .expect_err("tenant-only owner must not enter OP lane");
        assert_eq!(op_err.status, 403);
        assert_eq!(op_err.code, "OP_LANE_REQUIRED");

        // Dedicated OP actor allowed
        assert!(
            require_portal_capability(
                &auth,
                &portal,
                "proj-alpha",
                "subj-dev25-owner-diag",
                PortalCapability::PortalOpCase,
                DEV36_SEED_TS_SECS,
            )
            .is_ok()
        );

        // Revoked admin fails closed
        let rerr = require_portal_capability(
            &auth,
            &portal,
            "proj-alpha",
            "subj-dev25-admin",
            PortalCapability::PortalPlanManage,
            DEV36_SEED_TS_SECS,
        )
        .expect_err("revoked membership must fail closed");
        assert_eq!(rerr.status, 403);
        assert!(
            permitted_actions_for_subject(
                &auth,
                &portal,
                "proj-alpha",
                "subj-dev25-admin",
                DEV36_SEED_TS_SECS,
            )
            .is_empty()
        );
    }
}
