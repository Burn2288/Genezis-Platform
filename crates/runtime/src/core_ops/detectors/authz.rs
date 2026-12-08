//! DEV-35 Wave 2 (S7 ownership): Role-free `DetectorCapability` evaluation, cross-tenant
//! isolation (`404 NOT_FOUND` on foreign tenants), revoked membership fail-closed guard
//! (`403 FORBIDDEN`), inactive project guard, review exception capability enforcement, and
//! `permitted_actions` derivation for DEV-35 Detectors & Newcomer/Raid Protection contracts.
//!
//! Security invariants:
//! - Role labels (`OWNER`, `ADMIN`, `MODERATOR`, `MEMBER`, `APPLICANT`) NEVER grant
//!   capabilities by themselves.
//! - Inactive projects (`ProjectStatus != Active`) in `AuthorityState` fail closed (`404`).
//! - Explicitly `Status::Revoked` memberships in `AuthorityState` fail closed (`false` /
//!   `403 FORBIDDEN` `MEMBERSHIP_REVOKED`) even if stale capabilities remain in `DetectorsState`.
//! - Foreign tenants and unjoined applicants lacking active membership and explicit
//!   capabilities fail closed with `404 NOT_FOUND` (`TENANT_NOT_VISIBLE`).
//! - Visible tenants missing the required explicit capability fail closed with
//!   `403 FORBIDDEN` (`CAPABILITY_REQUIRED`).
//! - `add_subject_exception == true` during review decision additionally requires
//!   `DetectorCapability::DetectorsPolicyManage` (`403` for moderator).
//! - Uses caller-supplied `now_secs` only; zero ambient system-clock reads.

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
///
/// Role labels NEVER grant capabilities by themselves; invalid identifiers, inactive
/// projects, and explicitly `Status::Revoked` memberships fail closed even if stale
/// capabilities remain in `DetectorsState`.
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
/// - Foreign tenants and unjoined applicants lacking active membership and explicit
///   detector capabilities fail closed with `404 NOT_FOUND`.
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

/// Enforces tenant visibility (`404 NOT_FOUND` if foreign/unjoined, `403 FORBIDDEN` if
/// revoked) and explicit role-free capability (`403 FORBIDDEN` when visible but missing `cap`).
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

/// Enforces review decision authorization: always requires `DetectorsReview`, and when
/// `add_subject_exception` is `true`, additionally requires `DetectorsPolicyManage`
/// (`403 FORBIDDEN` for moderators lacking policy management).
pub fn require_review_decision_capabilities(
    authority: &AuthorityState,
    detectors: &DetectorsState,
    tenant_id: &str,
    subject_id: &str,
    add_subject_exception: bool,
    now_secs: i64,
) -> Result<(), DetectorsError> {
    require_detector_capability(
        authority,
        detectors,
        tenant_id,
        subject_id,
        DetectorCapability::DetectorsReview,
        now_secs,
    )?;
    if add_subject_exception {
        require_detector_capability(
            authority,
            detectors,
            tenant_id,
            subject_id,
            DetectorCapability::DetectorsPolicyManage,
            now_secs,
        )?;
    }
    Ok(())
}

/// Returns the deterministic ordered list of role-free detector action strings permitted
/// for `subject_id` in `tenant_id`, strictly derived from `DetectorsState::capabilities`.
pub fn permitted_actions_for_subject(
    authority: &AuthorityState,
    detectors: &DetectorsState,
    tenant_id: &str,
    subject_id: &str,
    now_secs: i64,
) -> Vec<String> {
    if !is_valid_actor_or_tenant(tenant_id) || !is_valid_actor_or_tenant(subject_id) {
        return Vec::new();
    }
    if ensure_tenant_visible(authority, detectors, tenant_id, subject_id, now_secs).is_err() {
        return Vec::new();
    }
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

    fn seeded_env() -> (AuthorityState, DetectorsState) {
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
            "mem-beta-foreign",
            "proj-beta",
            "subj-dev25-foreign",
            Role::Owner,
            Status::Active,
        );

        let mut det = DetectorsState::default();
        det.seed_synthetic_dev35(DEV35_SEED_TS_SECS);
        (auth, det)
    }

    fn sample_ctx(
        subject_id: &'static str,
        session_purpose: &'static str,
    ) -> DetectorsContext<'static> {
        DetectorsContext {
            subject_id,
            session_id: "sess-dev35-authz-1",
            session_purpose,
            session_expires_at_secs: DEV35_SEED_TS_SECS + 900,
            audience_bot_id: "bot-dev25-alpha",
            locale: "en",
            correlation_id: "corr-dev35-authz-1",
            now_secs: DEV35_SEED_TS_SECS,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }

    #[test]
    fn owner_and_admin_hold_all_five_detector_capabilities_including_subject_exception() {
        let (auth, det) = seeded_env();
        let now = DEV35_SEED_TS_SECS;

        for subject_id in [
            "subj-dev25-owner",
            "subj-dev25-owner-diag",
            "subj-dev25-admin",
        ] {
            for cap in DetectorCapability::ALL {
                assert!(has_detector_capability(
                    &auth,
                    &det,
                    "proj-alpha",
                    subject_id,
                    cap,
                    now,
                ));
                assert!(
                    require_detector_capability(&auth, &det, "proj-alpha", subject_id, cap, now)
                        .is_ok()
                );
            }
            assert!(
                require_review_decision_capabilities(
                    &auth,
                    &det,
                    "proj-alpha",
                    subject_id,
                    true,
                    now,
                )
                .is_ok()
            );
            assert_eq!(
                permitted_actions_for_subject(&auth, &det, "proj-alpha", subject_id, now),
                vec![
                    "detectors.read".to_owned(),
                    "detectors.evaluate".to_owned(),
                    "detectors.review".to_owned(),
                    "detectors.policy.manage".to_owned(),
                    "detectors.protection.manage".to_owned(),
                ]
            );
        }
    }

    #[test]
    fn moderator_allowed_read_eval_review_only_and_blocked_from_policy_protection_and_exception() {
        let (auth, det) = seeded_env();
        let now = DEV35_SEED_TS_SECS;

        for allowed in [
            DetectorCapability::DetectorsRead,
            DetectorCapability::DetectorsEvaluate,
            DetectorCapability::DetectorsReview,
        ] {
            assert!(
                require_detector_capability(&auth, &det, "proj-alpha", "subj-dev25-mod", allowed, now)
                    .is_ok()
            );
        }

        // Standard review decision (add_subject_exception=false) allowed for mod.
        assert!(
            require_review_decision_capabilities(
                &auth,
                &det,
                "proj-alpha",
                "subj-dev25-mod",
                false,
                now,
            )
            .is_ok()
        );

        // Policy manage, protection manage, and add_subject_exception=true MUST fail 403.
        for denied in [
            DetectorCapability::DetectorsPolicyManage,
            DetectorCapability::DetectorsProtectionManage,
        ] {
            assert!(!has_detector_capability(
                &auth,
                &det,
                "proj-alpha",
                "subj-dev25-mod",
                denied,
                now,
            ));
            let err =
                require_detector_capability(&auth, &det, "proj-alpha", "subj-dev25-mod", denied, now)
                    .expect_err("mod must be denied policy/protection manage");
            assert_eq!(err.status, 403);
            assert_eq!(err.code, "FORBIDDEN");
            assert_eq!(err.detail_code, "CAPABILITY_REQUIRED");
        }

        let exc_err = require_review_decision_capabilities(
            &auth,
            &det,
            "proj-alpha",
            "subj-dev25-mod",
            true,
            now,
        )
        .expect_err("mod must be denied add_subject_exception");
        assert_eq!(exc_err.status, 403);
        assert_eq!(exc_err.code, "FORBIDDEN");
        assert_eq!(exc_err.detail_code, "CAPABILITY_REQUIRED");

        assert_eq!(
            permitted_actions_for_subject(&auth, &det, "proj-alpha", "subj-dev25-mod", now),
            vec![
                "detectors.read".to_owned(),
                "detectors.evaluate".to_owned(),
                "detectors.review".to_owned(),
            ]
        );
    }

    #[test]
    fn member_and_role_only_actors_receive_403_without_explicit_detector_capabilities() {
        let (mut auth, det) = seeded_env();
        let now = DEV35_SEED_TS_SECS;

        add_membership(
            &mut auth,
            "mem-role-only-owner",
            "proj-alpha",
            "subj-role-only-owner",
            Role::Owner,
            Status::Active,
        );
        add_membership(
            &mut auth,
            "mem-role-only-admin",
            "proj-alpha",
            "subj-role-only-admin",
            Role::Admin,
            Status::Active,
        );

        for subject_id in [
            "subj-dev25-member",
            "subj-role-only-owner",
            "subj-role-only-admin",
        ] {
            assert!(ensure_tenant_visible(&auth, &det, "proj-alpha", subject_id, now).is_ok());
            for cap in DetectorCapability::ALL {
                assert!(!has_detector_capability(
                    &auth,
                    &det,
                    "proj-alpha",
                    subject_id,
                    cap,
                    now,
                ));
                let err =
                    require_detector_capability(&auth, &det, "proj-alpha", subject_id, cap, now)
                        .expect_err("member/role-only actor must receive 403");
                assert_eq!(err.status, 403);
                assert_eq!(err.code, "FORBIDDEN");
                assert_eq!(err.detail_code, "CAPABILITY_REQUIRED");
            }
            assert!(
                permitted_actions_for_subject(&auth, &det, "proj-alpha", subject_id, now).is_empty()
            );
        }
    }

    #[test]
    fn unjoined_applicants_foreign_tenants_inactive_projects_and_invalid_ids_return_404() {
        let (mut auth, det) = seeded_env();
        let now = DEV35_SEED_TS_SECS;

        for (tenant_id, subject_id) in [
            ("proj-alpha", "subj-dev25-applicant"),
            ("proj-alpha", "subj-dev25-applicant-2"),
            ("proj-alpha", "subj-dev25-foreign"),
            ("proj-beta", "subj-dev25-owner"),
            ("proj-unknown", "subj-dev25-owner"),
            ("", "subj-dev25-owner"),
            ("   ", "subj-dev25-owner"),
            ("proj-alpha", ""),
            ("proj-alpha", "<script>"),
        ] {
            let vis_err = ensure_tenant_visible(&auth, &det, tenant_id, subject_id, now)
                .expect_err("unjoined/foreign/invalid subject must fail closed with 404");
            assert_eq!(vis_err.status, 404);
            assert_eq!(vis_err.code, "NOT_FOUND");
            assert_eq!(vis_err.detail_code, "TENANT_NOT_VISIBLE");

            for cap in DetectorCapability::ALL {
                assert!(!has_detector_capability(
                    &auth, &det, tenant_id, subject_id, cap, now,
                ));
                let err = require_detector_capability(&auth, &det, tenant_id, subject_id, cap, now)
                    .expect_err("unjoined/foreign/invalid capability check must return 404");
                assert_eq!(err.status, 404);
                assert_eq!(err.code, "NOT_FOUND");
            }
            assert!(
                permitted_actions_for_subject(&auth, &det, tenant_id, subject_id, now).is_empty()
            );
        }

        // Foreign owner still holds all 5 capabilities on their own proj-beta tenant.
        assert_eq!(
            permitted_actions_for_subject(&auth, &det, "proj-beta", "subj-dev25-foreign", now)
                .len(),
            5
        );

        // Inactive (Staged) project fails closed with 404 even for seeded owner.
        auth.projects
            .get_mut("proj-alpha")
            .expect("proj-alpha seeded")
            .status = ProjectStatus::Staged;
        assert!(!has_detector_capability(
            &auth,
            &det,
            "proj-alpha",
            "subj-dev25-owner",
            DetectorCapability::DetectorsRead,
            now,
        ));
        let staged_err = require_detector_capability(
            &auth,
            &det,
            "proj-alpha",
            "subj-dev25-owner",
            DetectorCapability::DetectorsRead,
            now,
        )
        .expect_err("staged project must return 404");
        assert_eq!(staged_err.status, 404);
        assert!(
            permitted_actions_for_subject(&auth, &det, "proj-alpha", "subj-dev25-owner", now)
                .is_empty()
        );
    }

    #[test]
    fn revoked_membership_fails_closed_with_403_even_with_stale_capabilities() {
        let (mut auth, det) = seeded_env();
        let now = DEV35_SEED_TS_SECS;

        auth.memberships
            .get_mut("mem-alpha-admin")
            .expect("admin membership seeded")
            .status = Status::Revoked;

        for cap in DetectorCapability::ALL {
            assert!(!has_detector_capability(
                &auth,
                &det,
                "proj-alpha",
                "subj-dev25-admin",
                cap,
                now,
            ));
            let err = require_detector_capability(
                &auth,
                &det,
                "proj-alpha",
                "subj-dev25-admin",
                cap,
                now,
            )
            .expect_err("revoked member must receive 403 MEMBERSHIP_REVOKED");
            assert_eq!(err.status, 403);
            assert_eq!(err.code, "FORBIDDEN");
            assert_eq!(err.detail_code, "MEMBERSHIP_REVOKED");
        }
        assert!(
            permitted_actions_for_subject(&auth, &det, "proj-alpha", "subj-dev25-admin", now)
                .is_empty()
        );
    }

    #[test]
    fn bootstrap_session_and_blank_subject_rejected_cleanly() {
        let (auth, det) = seeded_env();

        let boot_ctx = sample_ctx("subj-dev25-owner", "BOOTSTRAP_RESTRICTED");
        let boot_err = require_session_detector_capability(
            &auth,
            &det,
            &boot_ctx,
            "proj-alpha",
            DetectorCapability::DetectorsRead,
        )
        .expect_err("bootstrap session must fail with 403");
        assert_eq!(boot_err.status, 403);
        assert_eq!(boot_err.code, "FORBIDDEN");
        assert_eq!(boot_err.detail_code, "BOOTSTRAP_SESSION_RESTRICTED");

        let blank_ctx = sample_ctx("   ", "STANDARD");
        let blank_err = require_session_detector_capability(
            &auth,
            &det,
            &blank_ctx,
            "proj-alpha",
            DetectorCapability::DetectorsRead,
        )
        .expect_err("blank subject must fail with 401");
        assert_eq!(blank_err.status, 401);
        assert_eq!(blank_err.code, "UNAUTHENTICATED");

        let std_ctx = sample_ctx("subj-dev25-owner", "STANDARD");
        assert!(
            require_session_detector_capability(
                &auth,
                &det,
                &std_ctx,
                "proj-alpha",
                DetectorCapability::DetectorsProtectionManage,
            )
            .is_ok()
        );
    }
}
