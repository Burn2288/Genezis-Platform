//! DEV-36 Wave 2 (S7 ownership): Role-free `PortalCapability` evaluation, cross-tenant
//! isolation (`404 NOT_FOUND` on foreign tenants), revoked membership fail-closed guard
//! (`403 FORBIDDEN`), strict OP lane separation (`403 OP_LANE_REQUIRED`), inactive project
//! guard, and `permitted_actions` derivation for DEV-36 Portal contracts.
//!
//! Security invariants:
//! - Role labels (`OWNER`, `ADMIN`, `MODERATOR`, `MEMBER`, `APPLICANT`) NEVER grant
//!   capabilities by themselves.
//! - Freemium plan entitlements (`FREE` / `PRO` / `ENTERPRISE`) NEVER grant admin,
//!   moderator, support-team, or OP authority.
//! - Dedicated OP lane requires explicit membership in `PortalState::op_actors` AND
//!   explicit `PortalOp*` capability (tenant-only owner/admin/mod/member fail closed
//!   with `403 OP_LANE_REQUIRED`).
//! - Inactive projects and explicitly `Status::Revoked` memberships in `AuthorityState`
//!   fail closed even if stale capabilities remain in `PortalState`.
//! - Uses caller-supplied `now_secs` only; zero ambient system-clock reads.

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
///
/// Role labels and plan tiers NEVER grant capabilities by themselves.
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
/// - Foreign tenants and unjoined applicants lacking active membership and explicit portal
///   capabilities fail closed with `404 NOT_FOUND` (`TENANT_NOT_VISIBLE`).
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

/// Enforces tenant visibility (`404` if foreign/unjoined, `403` if revoked) and explicit
/// role-free capability (`403 OP_LANE_REQUIRED` for OP capabilities without OP eligibility,
/// `403 CAPABILITY_REQUIRED` otherwise).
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

/// Enforces non-bootstrap session (`403`), authenticated `subject_id` (`401`),
/// tenant visibility (`404` foreign/inactive, `403` revoked), dedicated OP lane
/// (`403 OP_LANE_REQUIRED` for tenant-only sessions), and explicit OP capability
/// (`PortalOpRead` / `PortalOpCase` / `PortalOpJitAuthorize`).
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
    ensure_tenant_visible(authority, portal, tenant_id, ctx.subject_id, ctx.now_secs)?;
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
/// for `subject_id` in `tenant_id`, strictly derived from `PortalState::capabilities`.
pub fn permitted_actions_for_subject(
    authority: &AuthorityState,
    portal: &PortalState,
    tenant_id: &str,
    subject_id: &str,
    now_secs: i64,
) -> Vec<String> {
    if !is_valid_actor_or_tenant(tenant_id) || !is_valid_actor_or_tenant(subject_id) {
        return Vec::new();
    }
    if ensure_tenant_visible(authority, portal, tenant_id, subject_id, now_secs).is_err() {
        return Vec::new();
    }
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
    use crate::{
        authority::model::{Membership, Project, Role},
        core_ops::{
            onboarding::model::{SUBJECT_ANALYTICS_ADMIN, SUBJECT_PRIVACY_AGENT},
            portal::model::{DEV36_SEED_TS_SECS, PlanTier},
        },
    };

    fn add_project(authority: &mut AuthorityState, id: &str, owner: &str, status: ProjectStatus) {
        authority.projects.insert(
            id.to_owned(),
            Project {
                id: id.to_owned(),
                owner_subject_id: owner.to_owned(),
                ownership_epoch: 1,
                version: 1,
                status,
            },
        );
    }

    fn add_membership(
        authority: &mut AuthorityState,
        id: &str,
        tenant_id: &str,
        subject_id: &str,
        role: Role,
        status: Status,
    ) {
        authority.memberships.insert(
            id.to_owned(),
            Membership {
                id: id.to_owned(),
                subject_id: subject_id.to_owned(),
                project_id: tenant_id.to_owned(),
                role,
                epoch: 1,
                version: 1,
                status,
            },
        );
    }

    fn seeded_env() -> (AuthorityState, PortalState) {
        let mut auth = AuthorityState::default();
        add_project(
            &mut auth,
            "proj-alpha",
            "subj-dev25-owner",
            ProjectStatus::Active,
        );
        add_project(
            &mut auth,
            "proj-beta",
            "subj-dev25-foreign",
            ProjectStatus::Active,
        );
        add_membership(
            &mut auth,
            "mem-alpha-owner",
            "proj-alpha",
            "subj-dev25-owner",
            Role::Owner,
            Status::Active,
        );
        add_membership(
            &mut auth,
            "mem-alpha-owner-diag",
            "proj-alpha",
            "subj-dev25-owner-diag",
            Role::Owner,
            Status::Active,
        );
        add_membership(
            &mut auth,
            "mem-alpha-admin",
            "proj-alpha",
            "subj-dev25-admin",
            Role::Admin,
            Status::Active,
        );
        add_membership(
            &mut auth,
            "mem-alpha-mod",
            "proj-alpha",
            "subj-dev25-mod",
            Role::Moderator,
            Status::Active,
        );
        add_membership(
            &mut auth,
            "mem-alpha-member",
            "proj-alpha",
            "subj-dev25-member",
            Role::Member,
            Status::Active,
        );
        add_membership(
            &mut auth,
            "mem-alpha-privacy",
            "proj-alpha",
            SUBJECT_PRIVACY_AGENT,
            Role::Admin,
            Status::Active,
        );
        add_membership(
            &mut auth,
            "mem-alpha-analytics",
            "proj-alpha",
            SUBJECT_ANALYTICS_ADMIN,
            Role::Admin,
            Status::Active,
        );
        add_membership(
            &mut auth,
            "mem-beta-foreign",
            "proj-beta",
            "subj-dev25-foreign",
            Role::Owner,
            Status::Active,
        );

        let mut portal = PortalState::default();
        portal.seed_synthetic_dev36(DEV36_SEED_TS_SECS);
        (auth, portal)
    }

    fn sample_ctx(subject_id: &'static str, session_purpose: &'static str) -> PortalContext<'static> {
        PortalContext {
            subject_id,
            session_id: "sess-dev36-authz-1",
            session_purpose,
            session_expires_at_secs: DEV36_SEED_TS_SECS + 900,
            audience_bot_id: "bot-dev25-alpha",
            locale: "en",
            correlation_id: "corr-dev36-authz-1",
            now_secs: DEV36_SEED_TS_SECS,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }

    #[test]
    fn regular_tenant_actors_strictly_blocked_from_op_lane_with_403_op_lane_required() {
        let (auth, portal) = seeded_env();
        let now = DEV36_SEED_TS_SECS;

        for subject_id in [
            "subj-dev25-owner",
            "subj-dev25-admin",
            "subj-dev25-mod",
            "subj-dev25-member",
        ] {
            assert!(!is_op_eligible(&auth, &portal, "proj-alpha", subject_id, now));
            let ctx = sample_ctx(subject_id, "STANDARD");
            for op_cap in [
                PortalCapability::PortalOpRead,
                PortalCapability::PortalOpCase,
                PortalCapability::PortalOpJitAuthorize,
            ] {
                assert!(!has_portal_capability(
                    &auth,
                    &portal,
                    "proj-alpha",
                    subject_id,
                    op_cap,
                    now,
                ));
                let cap_err = require_portal_capability(
                    &auth,
                    &portal,
                    "proj-alpha",
                    subject_id,
                    op_cap,
                    now,
                )
                .expect_err("tenant-only actor must receive 403 OP_LANE_REQUIRED");
                assert_eq!(cap_err.status, 403);
                assert_eq!(cap_err.code, "OP_LANE_REQUIRED");

                let lane_err = require_op_lane(&auth, &portal, &ctx, "proj-alpha", op_cap)
                    .expect_err("require_op_lane must reject tenant-only actor");
                assert_eq!(lane_err.status, 403);
                assert_eq!(lane_err.code, "OP_LANE_REQUIRED");
            }
        }

        // Dedicated OP actors hold OP eligibility and OP capabilities on proj-alpha.
        for op_actor in [
            "subj-dev25-owner-diag",
            SUBJECT_PRIVACY_AGENT,
            SUBJECT_ANALYTICS_ADMIN,
        ] {
            assert!(is_op_eligible(&auth, &portal, "proj-alpha", op_actor, now));
            let ctx = sample_ctx(op_actor, "STANDARD");
            for op_cap in [
                PortalCapability::PortalOpRead,
                PortalCapability::PortalOpCase,
                PortalCapability::PortalOpJitAuthorize,
            ] {
                assert!(require_op_lane(&auth, &portal, &ctx, "proj-alpha", op_cap).is_ok());
            }
            assert_eq!(
                permitted_actions_for_subject(&auth, &portal, "proj-alpha", op_actor, now).len(),
                PortalCapability::ALL.len()
            );
        }
    }

    #[test]
    fn role_free_capability_matrix_enforces_owner_mod_member_and_role_only_boundaries() {
        let (mut auth, portal) = seeded_env();
        let now = DEV36_SEED_TS_SECS;

        // Owner & Admin: all 11 non-OP portal capabilities, 0 OP capabilities.
        for subject_id in ["subj-dev25-owner", "subj-dev25-admin"] {
            for cap in PortalCapability::NON_OP_ALL {
                assert!(
                    require_portal_capability(&auth, &portal, "proj-alpha", subject_id, cap, now)
                        .is_ok()
                );
            }
            assert_eq!(
                permitted_actions_for_subject(&auth, &portal, "proj-alpha", subject_id, now).len(),
                PortalCapability::NON_OP_ALL.len()
            );
        }

        // Moderator: support team & appeal allowed, plan.manage & handle.reissue denied 403.
        assert!(
            require_portal_capability(
                &auth,
                &portal,
                "proj-alpha",
                "subj-dev25-mod",
                PortalCapability::PortalSupportTeam,
                now,
            )
            .is_ok()
        );
        assert!(
            require_portal_capability(
                &auth,
                &portal,
                "proj-alpha",
                "subj-dev25-mod",
                PortalCapability::PortalSupportAppeal,
                now,
            )
            .is_ok()
        );
        for denied in [
            PortalCapability::PortalPlanManage,
            PortalCapability::PortalHandleReissue,
        ] {
            let err = require_portal_capability(
                &auth,
                &portal,
                "proj-alpha",
                "subj-dev25-mod",
                denied,
                now,
            )
            .expect_err("mod must be denied plan.manage and handle.reissue");
            assert_eq!(err.status, 403);
            assert_eq!(err.code, "FORBIDDEN");
            assert_eq!(err.detail_code, "CAPABILITY_REQUIRED");
        }

        // Member: self-service allowed; support team, appeal, plan.manage, handle.reissue -> 403.
        for allowed in [
            PortalCapability::PortalRead,
            PortalCapability::PortalSupportRead,
            PortalCapability::PortalSupportSelf,
            PortalCapability::PortalProfileSelf,
            PortalCapability::PortalProfileVisible,
            PortalCapability::PortalHandleSelf,
            PortalCapability::PortalPlanRead,
        ] {
            assert!(
                require_portal_capability(
                    &auth,
                    &portal,
                    "proj-alpha",
                    "subj-dev25-member",
                    allowed,
                    now,
                )
                .is_ok()
            );
        }
        for denied in [
            PortalCapability::PortalSupportTeam,
            PortalCapability::PortalSupportAppeal,
            PortalCapability::PortalPlanManage,
            PortalCapability::PortalHandleReissue,
        ] {
            let err = require_portal_capability(
                &auth,
                &portal,
                "proj-alpha",
                "subj-dev25-member",
                denied,
                now,
            )
            .expect_err("member must be denied staff capabilities");
            assert_eq!(err.status, 403);
            assert_eq!(err.code, "FORBIDDEN");
        }

        // Role::Owner without explicit PortalState::capabilities gets 403 (role-free).
        add_membership(
            &mut auth,
            "mem-role-only-owner",
            "proj-alpha",
            "subj-role-only-owner",
            Role::Owner,
            Status::Active,
        );
        assert!(ensure_tenant_visible(&auth, &portal, "proj-alpha", "subj-role-only-owner", now).is_ok());
        assert!(
            permitted_actions_for_subject(&auth, &portal, "proj-alpha", "subj-role-only-owner", now)
                .is_empty()
        );
        let role_err = require_portal_capability(
            &auth,
            &portal,
            "proj-alpha",
            "subj-role-only-owner",
            PortalCapability::PortalRead,
            now,
        )
        .expect_err("role label alone must not grant portal capability");
        assert_eq!(role_err.status, 403);
        assert_eq!(role_err.detail_code, "CAPABILITY_REQUIRED");
    }

    #[test]
    fn foreign_tenant_unjoined_applicant_and_inactive_project_return_404() {
        let (mut auth, portal) = seeded_env();
        let now = DEV36_SEED_TS_SECS;

        for (tenant_id, subject_id) in [
            ("proj-alpha", "subj-dev25-foreign"),
            ("proj-beta", "subj-dev25-owner"),
            ("proj-beta", "subj-dev25-owner-diag"),
            ("proj-alpha", "subj-dev25-applicant"),
            ("proj-alpha", "subj-dev25-applicant-2"),
            ("proj-unknown", "subj-dev25-owner"),
            ("", "subj-dev25-owner"),
            ("proj-alpha", "   "),
        ] {
            let vis_err = ensure_tenant_visible(&auth, &portal, tenant_id, subject_id, now)
                .expect_err("foreign/unjoined/invalid subject must fail with 404");
            assert_eq!(vis_err.status, 404);
            assert_eq!(vis_err.code, "NOT_FOUND");
            assert_eq!(vis_err.detail_code, "TENANT_NOT_VISIBLE");

            let cap_err = require_portal_capability(
                &auth,
                &portal,
                tenant_id,
                subject_id,
                PortalCapability::PortalRead,
                now,
            )
            .expect_err("foreign/unjoined capability check must fail with 404");
            assert_eq!(cap_err.status, 404);
            assert_eq!(cap_err.detail_code, "TENANT_NOT_VISIBLE");
            assert!(
                permitted_actions_for_subject(&auth, &portal, tenant_id, subject_id, now)
                    .is_empty()
            );
        }

        // OP actor targeting a foreign tenant via require_op_lane must receive 404 TENANT_NOT_VISIBLE.
        let op_ctx = sample_ctx("subj-dev25-owner-diag", "STANDARD");
        let foreign_op_err = require_op_lane(
            &auth,
            &portal,
            &op_ctx,
            "proj-beta",
            PortalCapability::PortalOpCase,
        )
        .expect_err("OP actor must not access foreign tenant");
        assert_eq!(foreign_op_err.status, 404);
        assert_eq!(foreign_op_err.detail_code, "TENANT_NOT_VISIBLE");

        // Inactive (Staged) project fails closed with 404 even for seeded owner.
        auth.projects
            .get_mut("proj-alpha")
            .expect("proj-alpha seeded")
            .status = ProjectStatus::Staged;
        assert!(!is_op_eligible(
            &auth,
            &portal,
            "proj-alpha",
            "subj-dev25-owner-diag",
            now,
        ));
        let staged_err = require_portal_capability(
            &auth,
            &portal,
            "proj-alpha",
            "subj-dev25-owner",
            PortalCapability::PortalRead,
            now,
        )
        .expect_err("staged project must return 404");
        assert_eq!(staged_err.status, 404);
    }

    #[test]
    fn revoked_membership_fails_closed_with_403_for_both_tenant_and_op_actors() {
        let (mut auth, portal) = seeded_env();
        let now = DEV36_SEED_TS_SECS;

        auth.memberships
            .get_mut("mem-alpha-admin")
            .expect("admin membership seeded")
            .status = Status::Revoked;
        auth.memberships
            .get_mut("mem-alpha-owner-diag")
            .expect("op actor membership seeded")
            .status = Status::Revoked;

        let admin_err = require_portal_capability(
            &auth,
            &portal,
            "proj-alpha",
            "subj-dev25-admin",
            PortalCapability::PortalPlanManage,
            now,
        )
        .expect_err("revoked admin must fail closed with 403");
        assert_eq!(admin_err.status, 403);
        assert_eq!(admin_err.code, "FORBIDDEN");
        assert_eq!(admin_err.detail_code, "MEMBERSHIP_REVOKED");
        assert!(
            permitted_actions_for_subject(&auth, &portal, "proj-alpha", "subj-dev25-admin", now)
                .is_empty()
        );

        assert!(!is_op_eligible(
            &auth,
            &portal,
            "proj-alpha",
            "subj-dev25-owner-diag",
            now,
        ));
        let op_ctx = sample_ctx("subj-dev25-owner-diag", "STANDARD");
        let op_rev_err = require_op_lane(
            &auth,
            &portal,
            &op_ctx,
            "proj-alpha",
            PortalCapability::PortalOpCase,
        )
        .expect_err("revoked OP actor must fail closed with 403");
        assert_eq!(op_rev_err.status, 403);
        assert_eq!(op_rev_err.detail_code, "MEMBERSHIP_REVOKED");
    }

    #[test]
    fn plan_tier_upgrade_never_grants_admin_mod_or_op_portal_capabilities() {
        let (auth, mut portal) = seeded_env();
        let now = DEV36_SEED_TS_SECS;

        let member_before =
            permitted_actions_for_subject(&auth, &portal, "proj-alpha", "subj-dev25-member", now);
        let mod_before =
            permitted_actions_for_subject(&auth, &portal, "proj-alpha", "subj-dev25-mod", now);

        // Upgrade tenant plan to Enterprise -- must NEVER mint any admin/mod/OP capability.
        let plan = portal
            .plans
            .get_mut("proj-alpha")
            .expect("alpha plan seeded");
        plan.tier = PlanTier::Enterprise;
        assert!(!plan.entitlement_grants_admin_rights);
        assert!(!plan.billing_payments_enabled);

        assert_eq!(
            permitted_actions_for_subject(&auth, &portal, "proj-alpha", "subj-dev25-member", now),
            member_before
        );
        assert_eq!(
            permitted_actions_for_subject(&auth, &portal, "proj-alpha", "subj-dev25-mod", now),
            mod_before
        );
        assert!(!has_portal_capability(
            &auth,
            &portal,
            "proj-alpha",
            "subj-dev25-member",
            PortalCapability::PortalSupportTeam,
            now,
        ));
        assert!(!has_portal_capability(
            &auth,
            &portal,
            "proj-alpha",
            "subj-dev25-mod",
            PortalCapability::PortalPlanManage,
            now,
        ));
        assert!(!is_op_eligible(
            &auth,
            &portal,
            "proj-alpha",
            "subj-dev25-owner",
            now,
        ));
    }

    #[test]
    fn bootstrap_session_and_blank_subject_rejected_cleanly() {
        let (auth, portal) = seeded_env();

        let boot_ctx = sample_ctx("subj-dev25-owner-diag", "BOOTSTRAP_RESTRICTED");
        let boot_err = require_session_portal_capability(
            &auth,
            &portal,
            &boot_ctx,
            "proj-alpha",
            PortalCapability::PortalRead,
        )
        .expect_err("bootstrap session must fail with 403");
        assert_eq!(boot_err.status, 403);
        assert_eq!(boot_err.detail_code, "BOOTSTRAP_SESSION_RESTRICTED");

        let boot_op_err = require_op_lane(
            &auth,
            &portal,
            &boot_ctx,
            "proj-alpha",
            PortalCapability::PortalOpRead,
        )
        .expect_err("bootstrap session must fail OP lane with 403");
        assert_eq!(boot_op_err.status, 403);

        let blank_ctx = sample_ctx("   ", "STANDARD");
        let blank_err = require_session_portal_capability(
            &auth,
            &portal,
            &blank_ctx,
            "proj-alpha",
            PortalCapability::PortalRead,
        )
        .expect_err("blank subject must fail with 401");
        assert_eq!(blank_err.status, 401);
        assert_eq!(blank_err.code, "UNAUTHENTICATED");
    }
}
