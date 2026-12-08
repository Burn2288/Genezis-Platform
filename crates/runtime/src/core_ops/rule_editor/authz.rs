//! DEV-34 Wave 2 (S7 ownership): Role-free `RuleEditorCapability` evaluation, cross-tenant
//! isolation (`404 NOT_FOUND` on foreign tenants), revoked membership fail-closed guard,
//! inactive project guard, and `permitted_actions` derivation for DEV-34 Rule Editor contracts.
//!
//! Security invariants:
//! - Role labels (`OWNER`, `ADMIN`, `MODERATOR`, `MEMBER`, `APPLICANT`) NEVER grant
//!   capabilities by themselves.
//! - If a project exists in `AuthorityState::projects`, it MUST be `ProjectStatus::Active`.
//! - Explicitly `Status::Revoked` memberships in `AuthorityState` revoke all rule editor
//!   capabilities (`false` / `403 FORBIDDEN` `MEMBERSHIP_REVOKED`) even if stale capabilities
//!   remain in `RuleEditorState`.
//! - Foreign tenants lacking active `AuthorityState` membership and explicit
//!   `RuleEditorState::capabilities` fail closed with `404 NOT_FOUND` (`TENANT_NOT_VISIBLE`).
//! - Visible tenants missing the required explicit capability fail closed with
//!   `403 FORBIDDEN` (`CAPABILITY_REQUIRED`).
//! - `BOOTSTRAP_RESTRICTED` sessions are rejected fail-closed with `403 FORBIDDEN`.
//! - Uses caller-supplied `now_secs` only; zero ambient system-clock reads.

use super::{
    RuleEditorContext, ensure_not_bootstrap,
    model::{RuleEditorCapability, RuleEditorError, RuleEditorState, is_valid_opaque_id},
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

fn has_any_rule_capability(
    rule_editor: &RuleEditorState,
    tenant_id: &str,
    subject_id: &str,
) -> bool {
    RuleEditorCapability::ALL
        .iter()
        .any(|&cap| rule_editor.has_capability(tenant_id, subject_id, cap))
}

/// Evaluates whether `subject_id` holds explicit role-free `cap` in `tenant_id`.
///
/// Role labels NEVER grant capabilities by themselves; inactive projects, invalid
/// identifiers, and explicitly `Status::Revoked` memberships fail closed even if stale
/// capabilities remain in `RuleEditorState`.
pub fn has_rule_capability(
    authority: &AuthorityState,
    rule_editor: &RuleEditorState,
    tenant_id: &str,
    subject_id: &str,
    cap: RuleEditorCapability,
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
    rule_editor.has_capability(tenant_id, subject_id, cap)
}

/// Ensures `subject_id` has visibility into `tenant_id`:
/// - Invalid identifiers or inactive projects fail closed with `404 NOT_FOUND`.
/// - Explicitly `Status::Revoked` membership in `tenant_id` returns `403 FORBIDDEN`.
/// - Foreign tenants lacking active membership and explicit rule capabilities fail
///   closed with `404 NOT_FOUND`.
pub fn ensure_tenant_visible(
    authority: &AuthorityState,
    rule_editor: &RuleEditorState,
    tenant_id: &str,
    subject_id: &str,
    now_secs: i64,
) -> Result<(), RuleEditorError> {
    let _ = now_secs;
    if !is_valid_actor_or_tenant(tenant_id) || !is_valid_actor_or_tenant(subject_id) {
        return Err(RuleEditorError::not_found("TENANT_NOT_VISIBLE"));
    }
    if is_project_inactive(authority, tenant_id) {
        return Err(RuleEditorError::not_found("TENANT_NOT_VISIBLE"));
    }
    if is_membership_revoked(authority, tenant_id, subject_id) {
        return Err(RuleEditorError::forbidden("MEMBERSHIP_REVOKED"));
    }
    if has_any_rule_capability(rule_editor, tenant_id, subject_id)
        || has_active_authority_membership(authority, tenant_id, subject_id)
    {
        Ok(())
    } else {
        Err(RuleEditorError::not_found("TENANT_NOT_VISIBLE"))
    }
}

/// Enforces tenant visibility (`404 NOT_FOUND` if foreign, `403 FORBIDDEN` if revoked)
/// and explicit role-free capability (`403 FORBIDDEN` when visible but missing `cap`).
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

/// Enforces non-bootstrap session (`403 FORBIDDEN`), authenticated non-empty `subject_id`
/// (`401 UNAUTHENTICATED`), tenant visibility (`404`/`403`), and explicit capability
/// (`403 FORBIDDEN`).
pub fn require_session_rule_capability(
    authority: &AuthorityState,
    rule_editor: &RuleEditorState,
    ctx: &RuleEditorContext<'_>,
    tenant_id: &str,
    cap: RuleEditorCapability,
) -> Result<(), RuleEditorError> {
    ensure_not_bootstrap(ctx)?;
    if !is_valid_actor_or_tenant(ctx.subject_id) {
        return Err(RuleEditorError::unauthenticated("SUBJECT_REQUIRED"));
    }
    require_rule_capability(
        authority,
        rule_editor,
        tenant_id,
        ctx.subject_id,
        cap,
        ctx.now_secs,
    )
}

/// Computes the explicit DEV-34 capability strings held by `subject_id` in `tenant_id`,
/// strictly from `RuleEditorState::capabilities` (never from role labels).
pub fn permitted_actions_for_subject(
    authority: &AuthorityState,
    rule_editor: &RuleEditorState,
    tenant_id: &str,
    subject_id: &str,
    now_secs: i64,
) -> Vec<&'static str> {
    if !is_valid_actor_or_tenant(tenant_id) || !is_valid_actor_or_tenant(subject_id) {
        return Vec::new();
    }
    if ensure_tenant_visible(authority, rule_editor, tenant_id, subject_id, now_secs).is_err() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for cap in RuleEditorCapability::ALL {
        if has_rule_capability(authority, rule_editor, tenant_id, subject_id, cap, now_secs) {
            out.push(cap.as_str());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        authority::model::{Membership, Project, Role},
        core_ops::rule_editor::model::{DEV34_SEED_TS_SECS, seed_dev34_fixtures},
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

    fn seeded_env() -> (AuthorityState, RuleEditorState) {
        let mut authority = AuthorityState::default();
        add_project(
            &mut authority,
            "proj-alpha",
            "subj-dev25-owner",
            ProjectStatus::Active,
        );
        add_project(
            &mut authority,
            "proj-beta",
            "subj-dev25-foreign",
            ProjectStatus::Active,
        );
        add_membership(
            &mut authority,
            "mem-alpha-owner",
            "proj-alpha",
            "subj-dev25-owner",
            Role::Owner,
            Status::Active,
        );
        add_membership(
            &mut authority,
            "mem-alpha-admin",
            "proj-alpha",
            "subj-dev25-admin",
            Role::Admin,
            Status::Active,
        );
        add_membership(
            &mut authority,
            "mem-alpha-mod",
            "proj-alpha",
            "subj-dev25-mod",
            Role::Moderator,
            Status::Active,
        );
        add_membership(
            &mut authority,
            "mem-alpha-member",
            "proj-alpha",
            "subj-dev25-member",
            Role::Member,
            Status::Active,
        );
        add_membership(
            &mut authority,
            "mem-beta-foreign",
            "proj-beta",
            "subj-dev25-foreign",
            Role::Owner,
            Status::Active,
        );

        let mut rule_editor = RuleEditorState::default();
        seed_dev34_fixtures(&mut rule_editor, DEV34_SEED_TS_SECS);
        (authority, rule_editor)
    }

    fn sample_ctx(
        subject_id: &'static str,
        session_purpose: &'static str,
    ) -> RuleEditorContext<'static> {
        RuleEditorContext {
            subject_id,
            session_id: "sess-dev34-authz-1",
            session_purpose,
            session_expires_at_secs: DEV34_SEED_TS_SECS + 900,
            audience_bot_id: "bot-dev25-alpha",
            locale: "en",
            correlation_id: "corr-dev34-authz-1",
            now_secs: DEV34_SEED_TS_SECS,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }

    #[test]
    fn owner_and_admin_hold_all_six_rule_editor_capabilities() {
        let (authority, rule_editor) = seeded_env();
        let now = DEV34_SEED_TS_SECS;

        for subject_id in ["subj-dev25-owner", "subj-dev25-admin"] {
            for cap in RuleEditorCapability::ALL {
                assert!(has_rule_capability(
                    &authority,
                    &rule_editor,
                    "proj-alpha",
                    subject_id,
                    cap,
                    now,
                ));
                assert!(
                    require_rule_capability(
                        &authority,
                        &rule_editor,
                        "proj-alpha",
                        subject_id,
                        cap,
                        now,
                    )
                    .is_ok()
                );
            }
            assert_eq!(
                permitted_actions_for_subject(
                    &authority,
                    &rule_editor,
                    "proj-alpha",
                    subject_id,
                    now,
                ),
                vec![
                    "rule.read",
                    "rule.draft",
                    "rule.preview",
                    "rule.publish",
                    "rule.rollback",
                    "rule.disable",
                ]
            );
        }
    }

    #[test]
    fn moderator_allowed_read_and_preview_only_and_denied_mutations_with_403() {
        let (authority, rule_editor) = seeded_env();
        let now = DEV34_SEED_TS_SECS;

        for allowed_cap in [
            RuleEditorCapability::RuleRead,
            RuleEditorCapability::RulePreview,
        ] {
            assert!(
                require_rule_capability(
                    &authority,
                    &rule_editor,
                    "proj-alpha",
                    "subj-dev25-mod",
                    allowed_cap,
                    now,
                )
                .is_ok()
            );
        }

        for denied_cap in [
            RuleEditorCapability::RuleDraft,
            RuleEditorCapability::RulePublish,
            RuleEditorCapability::RuleRollback,
            RuleEditorCapability::RuleDisable,
        ] {
            assert!(!has_rule_capability(
                &authority,
                &rule_editor,
                "proj-alpha",
                "subj-dev25-mod",
                denied_cap,
                now,
            ));
            let err = require_rule_capability(
                &authority,
                &rule_editor,
                "proj-alpha",
                "subj-dev25-mod",
                denied_cap,
                now,
            )
            .expect_err("moderator must be denied rule mutation capabilities");
            assert_eq!(err.status, 403);
            assert_eq!(err.code, "FORBIDDEN");
            assert_eq!(err.detail_code, "CAPABILITY_REQUIRED");
        }

        assert_eq!(
            permitted_actions_for_subject(
                &authority,
                &rule_editor,
                "proj-alpha",
                "subj-dev25-mod",
                now,
            ),
            vec!["rule.read", "rule.preview"]
        );
    }

    #[test]
    fn member_and_role_only_subjects_without_capabilities_denied_with_403() {
        let (mut authority, rule_editor) = seeded_env();
        let now = DEV34_SEED_TS_SECS;

        add_membership(
            &mut authority,
            "mem-role-only-owner",
            "proj-alpha",
            "subj-role-only-owner",
            Role::Owner,
            Status::Active,
        );
        add_membership(
            &mut authority,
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
            assert!(
                ensure_tenant_visible(&authority, &rule_editor, "proj-alpha", subject_id, now)
                    .is_ok()
            );
            for cap in RuleEditorCapability::ALL {
                assert!(!has_rule_capability(
                    &authority,
                    &rule_editor,
                    "proj-alpha",
                    subject_id,
                    cap,
                    now,
                ));
                let err = require_rule_capability(
                    &authority,
                    &rule_editor,
                    "proj-alpha",
                    subject_id,
                    cap,
                    now,
                )
                .expect_err("member/role-only actor must be denied rule capabilities");
                assert_eq!(err.status, 403);
                assert_eq!(err.code, "FORBIDDEN");
                assert_eq!(err.detail_code, "CAPABILITY_REQUIRED");
            }
            assert!(
                permitted_actions_for_subject(
                    &authority,
                    &rule_editor,
                    "proj-alpha",
                    subject_id,
                    now,
                )
                .is_empty()
            );
        }
    }

    #[test]
    fn foreign_tenant_inactive_project_and_invalid_ids_return_404() {
        let (mut authority, rule_editor) = seeded_env();
        let now = DEV34_SEED_TS_SECS;

        for (tenant_id, subject_id) in [
            ("proj-alpha", "subj-dev25-foreign"),
            ("proj-beta", "subj-dev25-owner"),
            ("proj-unknown", "subj-dev25-owner"),
            ("", "subj-dev25-owner"),
            ("   ", "subj-dev25-owner"),
            ("proj-alpha", ""),
            ("proj-alpha", "<script>"),
        ] {
            let vis_err =
                ensure_tenant_visible(&authority, &rule_editor, tenant_id, subject_id, now)
                    .expect_err("foreign/invalid tenant must fail closed with 404");
            assert_eq!(vis_err.status, 404);
            assert_eq!(vis_err.code, "NOT_FOUND");
            assert_eq!(vis_err.detail_code, "TENANT_NOT_VISIBLE");

            for cap in RuleEditorCapability::ALL {
                assert!(!has_rule_capability(
                    &authority,
                    &rule_editor,
                    tenant_id,
                    subject_id,
                    cap,
                    now,
                ));
                let err = require_rule_capability(
                    &authority,
                    &rule_editor,
                    tenant_id,
                    subject_id,
                    cap,
                    now,
                )
                .expect_err("foreign/invalid tenant capability check must return 404");
                assert_eq!(err.status, 404);
                assert_eq!(err.code, "NOT_FOUND");
            }
            assert!(
                permitted_actions_for_subject(&authority, &rule_editor, tenant_id, subject_id, now)
                    .is_empty()
            );
        }

        // Foreign owner still retains valid access on proj-beta.
        assert!(
            require_rule_capability(
                &authority,
                &rule_editor,
                "proj-beta",
                "subj-dev25-foreign",
                RuleEditorCapability::RulePublish,
                now,
            )
            .is_ok()
        );

        // Inactive (Staged) project fails closed with 404.
        authority
            .projects
            .get_mut("proj-alpha")
            .expect("proj-alpha seeded")
            .status = ProjectStatus::Staged;
        assert!(!has_rule_capability(
            &authority,
            &rule_editor,
            "proj-alpha",
            "subj-dev25-owner",
            RuleEditorCapability::RuleRead,
            now,
        ));
        let staged_err = require_rule_capability(
            &authority,
            &rule_editor,
            "proj-alpha",
            "subj-dev25-owner",
            RuleEditorCapability::RuleRead,
            now,
        )
        .expect_err("staged project must fail closed with 404");
        assert_eq!(staged_err.status, 404);
    }

    #[test]
    fn revoked_membership_fails_closed_with_403_even_with_stale_capabilities() {
        let (mut authority, rule_editor) = seeded_env();
        let now = DEV34_SEED_TS_SECS;

        authority
            .memberships
            .get_mut("mem-alpha-admin")
            .expect("admin membership seeded")
            .status = Status::Revoked;

        for cap in RuleEditorCapability::ALL {
            assert!(!has_rule_capability(
                &authority,
                &rule_editor,
                "proj-alpha",
                "subj-dev25-admin",
                cap,
                now,
            ));
            let err = require_rule_capability(
                &authority,
                &rule_editor,
                "proj-alpha",
                "subj-dev25-admin",
                cap,
                now,
            )
            .expect_err("revoked member must be denied rule editor access");
            assert_eq!(err.status, 403);
            assert_eq!(err.code, "FORBIDDEN");
            assert_eq!(err.detail_code, "MEMBERSHIP_REVOKED");
        }
        assert!(
            permitted_actions_for_subject(
                &authority,
                &rule_editor,
                "proj-alpha",
                "subj-dev25-admin",
                now,
            )
            .is_empty()
        );
    }

    #[test]
    fn bootstrap_session_and_blank_subject_rejected_cleanly() {
        let (authority, rule_editor) = seeded_env();

        let boot_ctx = sample_ctx("subj-dev25-owner", "BOOTSTRAP_RESTRICTED");
        let boot_err = require_session_rule_capability(
            &authority,
            &rule_editor,
            &boot_ctx,
            "proj-alpha",
            RuleEditorCapability::RuleRead,
        )
        .expect_err("bootstrap session must fail with 403");
        assert_eq!(boot_err.status, 403);
        assert_eq!(boot_err.code, "FORBIDDEN");
        assert_eq!(boot_err.detail_code, "BOOTSTRAP_SESSION_RESTRICTED");

        let blank_ctx = sample_ctx("   ", "STANDARD");
        let blank_err = require_session_rule_capability(
            &authority,
            &rule_editor,
            &blank_ctx,
            "proj-alpha",
            RuleEditorCapability::RuleRead,
        )
        .expect_err("blank subject must fail with 401");
        assert_eq!(blank_err.status, 401);
        assert_eq!(blank_err.code, "UNAUTHENTICATED");

        let std_ctx = sample_ctx("subj-dev25-owner", "STANDARD");
        assert!(
            require_session_rule_capability(
                &authority,
                &rule_editor,
                &std_ctx,
                "proj-alpha",
                RuleEditorCapability::RulePublish,
            )
            .is_ok()
        );
    }
}
