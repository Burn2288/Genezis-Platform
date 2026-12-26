//! DEV-32 Wave 2 (S7 ownership): Role-free `MigrationCapability` evaluation, cross-tenant
//! isolation (`404 NOT_FOUND` on foreign tenants), revoked membership fail-closed guard,
//! and `permitted_actions` derivation for `FC-ENTRY-MIGRATION` contracts.
//!
//! Security invariants:
//! - Role labels (`OWNER`, `ADMIN`, `MODERATOR`, `MEMBER`, `APPLICANT`) NEVER grant
//!   capabilities by themselves.
//! - Foreign tenants lacking both active `AuthorityState` membership and explicit
//!   `MigrationState::capabilities` fail closed with `404 NOT_FOUND` (`TENANT_NOT_VISIBLE`).
//! - Explicitly `Status::Revoked` memberships in `AuthorityState` fail closed with
//!   `404 NOT_FOUND` / `false` even if stale capabilities remain in `MigrationState`.
//! - Visible tenants missing the required explicit capability fail closed with
//!   `403 FORBIDDEN` (`CAPABILITY_REQUIRED`).
//! - Invalid, empty, or whitespace-only `tenant_id`/`subject_id` fail closed.
//! - `BOOTSTRAP_RESTRICTED` sessions are rejected fail-closed with `403 FORBIDDEN`.
//! - Uses caller-supplied `now_secs` only; zero ambient system-clock reads.

use super::{
    MigrationContext, ensure_not_bootstrap,
    model::{MigrationCapability, MigrationError, MigrationState, is_valid_opaque_id},
};
use crate::authority::model::{AuthorityState, Status};

fn is_valid_actor_or_tenant(value: &str) -> bool {
    is_valid_opaque_id(value) && !value.trim().is_empty()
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

fn has_any_migration_capability(
    migration: &MigrationState,
    tenant_id: &str,
    subject_id: &str,
) -> bool {
    MigrationCapability::ALL
        .iter()
        .any(|&cap| migration.has_capability(tenant_id, subject_id, cap))
}

/// Evaluates whether `subject_id` holds explicit role-free `cap` in `tenant_id`.
///
/// Role labels NEVER grant capabilities by themselves; invalid identifiers and
/// explicitly `Status::Revoked` memberships fail closed even if stale capabilities remain.
pub fn has_migration_capability(
    authority: &AuthorityState,
    migration: &MigrationState,
    tenant_id: &str,
    subject_id: &str,
    cap: MigrationCapability,
    now_secs: i64,
) -> bool {
    let _ = now_secs;
    if !is_valid_actor_or_tenant(tenant_id) || !is_valid_actor_or_tenant(subject_id) {
        return false;
    }
    if is_membership_revoked(authority, tenant_id, subject_id) {
        return false;
    }
    migration.has_capability(tenant_id, subject_id, cap)
}

/// Ensures `subject_id` has visibility into `tenant_id`; isolates foreign tenants,
/// revoked memberships, and invalid identifiers with `404 NOT_FOUND`.
pub fn ensure_tenant_visible(
    authority: &AuthorityState,
    migration: &MigrationState,
    tenant_id: &str,
    subject_id: &str,
    now_secs: i64,
) -> Result<(), MigrationError> {
    let _ = now_secs;
    if !is_valid_actor_or_tenant(tenant_id) || !is_valid_actor_or_tenant(subject_id) {
        return Err(MigrationError::not_found("TENANT_NOT_VISIBLE"));
    }
    if is_membership_revoked(authority, tenant_id, subject_id) {
        return Err(MigrationError::not_found("TENANT_NOT_VISIBLE"));
    }
    if has_any_migration_capability(migration, tenant_id, subject_id)
        || has_active_authority_membership(authority, tenant_id, subject_id)
    {
        Ok(())
    } else {
        Err(MigrationError::not_found("TENANT_NOT_VISIBLE"))
    }
}

/// Enforces tenant visibility (`404 NOT_FOUND` if foreign or revoked) and explicit
/// role-free capability (`403 FORBIDDEN` when visible but missing `cap`).
pub fn require_migration_capability(
    authority: &AuthorityState,
    migration: &MigrationState,
    tenant_id: &str,
    subject_id: &str,
    cap: MigrationCapability,
    now_secs: i64,
) -> Result<(), MigrationError> {
    ensure_tenant_visible(authority, migration, tenant_id, subject_id, now_secs)?;
    if has_migration_capability(authority, migration, tenant_id, subject_id, cap, now_secs) {
        Ok(())
    } else {
        Err(MigrationError::forbidden("CAPABILITY_REQUIRED"))
    }
}

/// Enforces non-bootstrap session (`403 FORBIDDEN`), authenticated non-empty `subject_id`
/// (`401 UNAUTHENTICATED`), tenant visibility (`404 NOT_FOUND`), and explicit capability
/// (`403 FORBIDDEN`).
pub fn require_session_migration_capability(
    authority: &AuthorityState,
    migration: &MigrationState,
    ctx: &MigrationContext<'_>,
    tenant_id: &str,
    cap: MigrationCapability,
) -> Result<(), MigrationError> {
    ensure_not_bootstrap(ctx)?;
    if !is_valid_actor_or_tenant(ctx.subject_id) {
        return Err(MigrationError::unauthenticated("SUBJECT_REQUIRED"));
    }
    require_migration_capability(
        authority,
        migration,
        tenant_id,
        ctx.subject_id,
        cap,
        ctx.now_secs,
    )
}

/// Computes the explicit DEV-32 capability strings held by `subject_id` in `tenant_id`,
/// strictly from `MigrationState::capabilities` (never from role labels).
pub fn permitted_actions_for_subject(
    authority: &AuthorityState,
    migration: &MigrationState,
    tenant_id: &str,
    subject_id: &str,
    now_secs: i64,
) -> Vec<&'static str> {
    if !is_valid_actor_or_tenant(tenant_id) || !is_valid_actor_or_tenant(subject_id) {
        return Vec::new();
    }
    if ensure_tenant_visible(authority, migration, tenant_id, subject_id, now_secs).is_err() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for cap in MigrationCapability::ALL {
        if has_migration_capability(authority, migration, tenant_id, subject_id, cap, now_secs) {
            out.push(cap.as_str());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        authority::model::{Membership, Role},
        core_ops::migration::model::{DEV32_SEED_TS_SECS, seed_dev32_fixtures},
    };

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

    fn seeded_env() -> (AuthorityState, MigrationState) {
        let mut authority = AuthorityState::default();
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

        let mut migration = MigrationState::default();
        seed_dev32_fixtures(&mut migration, DEV32_SEED_TS_SECS);
        (authority, migration)
    }

    fn sample_ctx(
        subject_id: &'static str,
        session_purpose: &'static str,
    ) -> MigrationContext<'static> {
        MigrationContext {
            subject_id,
            session_id: "sess-dev32-authz-1",
            session_purpose,
            session_expires_at_secs: DEV32_SEED_TS_SECS + 900,
            audience_bot_id: "bot-dev25-alpha",
            locale: "en",
            correlation_id: "corr-dev32-authz-1",
            now_secs: DEV32_SEED_TS_SECS,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }

    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    #[test]
    fn ft_coverage_requires_explicit_read_even_for_active_owner() {
        use crate::core_ops::migration::dispatch_migration_contract;
        let mut state = crate::mfa::MfaState::default();
        let tenant = "ft-project-coverage";
        let ctx = sample_ctx("subj-coverage-owner", "STANDARD");
        add_membership(
            &mut state.authority,
            "mem-coverage",
            tenant,
            ctx.subject_id,
            Role::Owner,
            Status::Active,
        );
        let request = serde_json::json!({
            "request_id": "req-coverage",
            "scope": {"kind": "TENANT", "tenant_id": tenant},
            "input": {}
        });
        let project = |state: &mut crate::mfa::MfaState| {
            dispatch_migration_contract("CR-06.migration.projection.v1", state, &ctx, &request)
        };
        let denied = project(&mut state).unwrap_err();
        assert_eq!(denied.status, 403);
        assert_eq!(denied.detail_code, "CAPABILITY_REQUIRED");

        let read = MigrationCapability::MigrationRead;
        state.migration.grant_capabilities(tenant, ctx.subject_id, &[read]);
        let view = project(&mut state).unwrap();
        assert!(!view.mutated);
        let result = &view.envelope["result"];
        assert_eq!(result["permitted_actions"], serde_json::json!(["migration.read"]));
        assert_eq!(result["coverage_summary"]["total_candidates"], 0);

        state.migration.revoke_capability(tenant, ctx.subject_id, read);
        assert_eq!(project(&mut state).unwrap_err().detail_code, "CAPABILITY_REQUIRED");
    }

    #[test]
    fn owner_and_admin_hold_manage_and_read_capabilities() {
        let (authority, migration) = seeded_env();
        let now = DEV32_SEED_TS_SECS;

        for subject_id in ["subj-dev25-owner", "subj-dev25-admin"] {
            assert!(
                require_migration_capability(
                    &authority,
                    &migration,
                    "proj-alpha",
                    subject_id,
                    MigrationCapability::MigrationManage,
                    now,
                )
                .is_ok()
            );
            assert!(
                require_migration_capability(
                    &authority,
                    &migration,
                    "proj-alpha",
                    subject_id,
                    MigrationCapability::MigrationRead,
                    now,
                )
                .is_ok()
            );
            assert_eq!(
                permitted_actions_for_subject(&authority, &migration, "proj-alpha", subject_id, now),
                vec!["migration.manage", "migration.read"]
            );
        }
    }

    #[test]
    fn moderator_read_only_and_member_or_role_only_denied_with_403() {
        let (mut authority, migration) = seeded_env();
        let now = DEV32_SEED_TS_SECS;

        // Moderator has MigrationRead ONLY; MigrationManage MUST fail with 403 CAPABILITY_REQUIRED.
        assert!(
            require_migration_capability(
                &authority,
                &migration,
                "proj-alpha",
                "subj-dev25-mod",
                MigrationCapability::MigrationRead,
                now,
            )
            .is_ok()
        );
        let mod_err = require_migration_capability(
            &authority,
            &migration,
            "proj-alpha",
            "subj-dev25-mod",
            MigrationCapability::MigrationManage,
            now,
        )
        .expect_err("moderator must be denied migration.manage");
        assert_eq!(mod_err.status, 403);
        assert_eq!(mod_err.code, "FORBIDDEN");
        assert_eq!(mod_err.detail_code, "CAPABILITY_REQUIRED");
        assert_eq!(
            permitted_actions_for_subject(
                &authority,
                &migration,
                "proj-alpha",
                "subj-dev25-mod",
                now,
            ),
            vec!["migration.read"]
        );

        // Member is visible in proj-alpha via active membership but holds zero migration capabilities -> 403.
        assert!(
            ensure_tenant_visible(&authority, &migration, "proj-alpha", "subj-dev25-member", now)
                .is_ok()
        );
        for cap in MigrationCapability::ALL {
            let err = require_migration_capability(
                &authority,
                &migration,
                "proj-alpha",
                "subj-dev25-member",
                cap,
                now,
            )
            .expect_err("member must be denied all migration capabilities");
            assert_eq!(err.status, 403);
            assert_eq!(err.code, "FORBIDDEN");
            assert_eq!(err.detail_code, "CAPABILITY_REQUIRED");
        }
        assert!(
            permitted_actions_for_subject(
                &authority,
                &migration,
                "proj-alpha",
                "subj-dev25-member",
                now,
            )
            .is_empty()
        );

        // Role::Owner in AuthorityState without explicit MigrationState::capabilities gets 403 (role-free).
        add_membership(
            &mut authority,
            "mem-role-only-owner",
            "proj-alpha",
            "subj-role-only-owner",
            Role::Owner,
            Status::Active,
        );
        for cap in MigrationCapability::ALL {
            let err = require_migration_capability(
                &authority,
                &migration,
                "proj-alpha",
                "subj-role-only-owner",
                cap,
                now,
            )
            .expect_err("role label alone must not grant migration capability");
            assert_eq!(err.status, 403);
            assert_eq!(err.detail_code, "CAPABILITY_REQUIRED");
        }
        assert!(
            permitted_actions_for_subject(
                &authority,
                &migration,
                "proj-alpha",
                "subj-role-only-owner",
                now,
            )
            .is_empty()
        );
    }

    #[test]
    fn foreign_tenant_and_invalid_ids_isolated_with_404() {
        let (authority, migration) = seeded_env();
        let now = DEV32_SEED_TS_SECS;

        for (tenant_id, subject_id) in [
            ("proj-alpha", "subj-dev25-foreign"),
            ("proj-beta", "subj-dev25-owner"),
            ("proj-unknown", "subj-dev25-owner"),
            ("", "subj-dev25-owner"),
            ("   ", "subj-dev25-owner"),
            ("proj-alpha", ""),
            ("proj-alpha", "   "),
            ("proj-alpha", "<script>"),
        ] {
            let vis_err = ensure_tenant_visible(&authority, &migration, tenant_id, subject_id, now)
                .expect_err("foreign/invalid tenant must fail closed with 404");
            assert_eq!(vis_err.status, 404);
            assert_eq!(vis_err.code, "NOT_FOUND");
            assert_eq!(vis_err.detail_code, "TENANT_NOT_VISIBLE");

            for cap in MigrationCapability::ALL {
                assert!(!has_migration_capability(
                    &authority, &migration, tenant_id, subject_id, cap, now,
                ));
                let err = require_migration_capability(
                    &authority, &migration, tenant_id, subject_id, cap, now,
                )
                .expect_err("foreign/invalid tenant capability check must return 404");
                assert_eq!(err.status, 404);
                assert_eq!(err.code, "NOT_FOUND");
                assert_eq!(err.detail_code, "TENANT_NOT_VISIBLE");
            }
            assert!(
                permitted_actions_for_subject(&authority, &migration, tenant_id, subject_id, now)
                    .is_empty()
            );
        }

        // Foreign owner still retains valid access on their own proj-beta tenant.
        assert!(
            require_migration_capability(
                &authority,
                &migration,
                "proj-beta",
                "subj-dev25-foreign",
                MigrationCapability::MigrationManage,
                now,
            )
            .is_ok()
        );
    }

    #[test]
    fn revoked_membership_fails_closed_with_404_even_with_stale_capabilities() {
        let (mut authority, migration) = seeded_env();
        let now = DEV32_SEED_TS_SECS;

        authority
            .memberships
            .get_mut("mem-alpha-admin")
            .expect("admin membership seeded")
            .status = Status::Revoked;

        assert!(!has_migration_capability(
            &authority,
            &migration,
            "proj-alpha",
            "subj-dev25-admin",
            MigrationCapability::MigrationManage,
            now,
        ));
        assert!(!has_migration_capability(
            &authority,
            &migration,
            "proj-alpha",
            "subj-dev25-admin",
            MigrationCapability::MigrationRead,
            now,
        ));

        let vis_err =
            ensure_tenant_visible(&authority, &migration, "proj-alpha", "subj-dev25-admin", now)
                .expect_err("revoked member must fail tenant visibility with 404");
        assert_eq!(vis_err.status, 404);
        assert_eq!(vis_err.code, "NOT_FOUND");
        assert_eq!(vis_err.detail_code, "TENANT_NOT_VISIBLE");

        let cap_err = require_migration_capability(
            &authority,
            &migration,
            "proj-alpha",
            "subj-dev25-admin",
            MigrationCapability::MigrationRead,
            now,
        )
        .expect_err("revoked member must fail capability check with 404");
        assert_eq!(cap_err.status, 404);
        assert_eq!(cap_err.detail_code, "TENANT_NOT_VISIBLE");

        assert!(
            permitted_actions_for_subject(
                &authority,
                &migration,
                "proj-alpha",
                "subj-dev25-admin",
                now,
            )
            .is_empty()
        );
    }

    #[test]
    fn bootstrap_session_and_blank_subject_rejected_cleanly() {
        let (authority, migration) = seeded_env();

        let boot_ctx = sample_ctx("subj-dev25-owner", "BOOTSTRAP_RESTRICTED");
        let boot_err = require_session_migration_capability(
            &authority,
            &migration,
            &boot_ctx,
            "proj-alpha",
            MigrationCapability::MigrationRead,
        )
        .expect_err("bootstrap session must fail with 403");
        assert_eq!(boot_err.status, 403);
        assert_eq!(boot_err.code, "FORBIDDEN");
        assert_eq!(boot_err.detail_code, "BOOTSTRAP_SESSION_RESTRICTED");

        let blank_ctx = sample_ctx("   ", "STANDARD");
        let blank_err = require_session_migration_capability(
            &authority,
            &migration,
            &blank_ctx,
            "proj-alpha",
            MigrationCapability::MigrationRead,
        )
        .expect_err("blank subject must fail with 401");
        assert_eq!(blank_err.status, 401);
        assert_eq!(blank_err.code, "UNAUTHENTICATED");

        let std_ctx = sample_ctx("subj-dev25-owner", "STANDARD");
        assert!(
            require_session_migration_capability(
                &authority,
                &migration,
                &std_ctx,
                "proj-alpha",
                MigrationCapability::MigrationManage,
            )
            .is_ok()
        );
    }
}
