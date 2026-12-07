//! DEV-31 Wave 2 (S7 ownership): Role-free capability evaluation, cross-tenant isolation
//! (`404 NOT_FOUND` on foreign tenants), active blocking entry-sanction checks
//! (`MANUAL` / `SPAM` / `ABUSE`), and `permitted_actions` derivation for Spaces,
//! InitialSpacePolicy, MemberInterests, and AccessGrant contracts.
//!
//! Security invariants:
//! - Role labels (`OWNER`, `ADMIN`, `MODERATOR`, `MEMBER`, `APPLICANT`) NEVER grant
//!   capabilities by themselves.
//! - Foreign tenants lacking both active `AuthorityState` membership and explicit
//!   `SpacesState::capabilities` fail closed with `404 NOT_FOUND` (`TENANT_NOT_VISIBLE`).
//! - Explicitly `Status::Revoked` memberships in `AuthorityState` fail closed even if
//!   stale capabilities remain in `SpacesState`.
//! - Visible tenants missing the required explicit capability fail closed with
//!   `403 FORBIDDEN` (`CAPABILITY_REQUIRED`).
//! - `BOOTSTRAP_RESTRICTED` sessions are rejected fail-closed with `403 FORBIDDEN`.
//! - Blocking entry sanctions (`MANUAL` / `SPAM` / `ABUSE` in `IN_FORCE`) are checked
//!   directly against `EntryControlState::restrictions` and never lifted by grant actions.
//! - Uses caller-supplied `now_secs` only; zero ambient system-clock reads.

use super::{
    SpaceContext, ensure_not_bootstrap,
    model::{SpaceCapability, SpacesError, SpacesState, is_valid_opaque_id},
};
use crate::{
    authority::model::{AuthorityState, Status},
    core_ops::entry::model::{EntryControlState, RestrictionCause, RestrictionState},
};

pub const ACTION_INITIAL_SPACES_PUBLISH: &str = "community.initial_spaces.publish";
pub const ACTION_INITIAL_SPACES_READ: &str = "community.initial_spaces.read";
pub const ACTION_SPACE_LIST: &str = "space.list";
pub const ACTION_SPACES_INTEREST_SAVE: &str = "spaces.interest.save";
pub const ACTION_GRANT_READ: &str = "grant.read";
pub const ACTION_ACCESS_MANAGE: &str = "access.manage";
pub const ACTION_GRANT_GRANT: &str = "grant.grant";
pub const ACTION_GRANT_REVOKE: &str = "grant.revoke";
pub const ACTION_GRANT_EXPIRE: &str = "grant.expire";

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

fn has_any_space_capability(spaces: &SpacesState, tenant_id: &str, subject_id: &str) -> bool {
    SpaceCapability::ALL
        .iter()
        .any(|&cap| spaces.has_capability(tenant_id, subject_id, cap))
}

/// Returns `true` iff `cause` represents an independent moderation sanction
/// (`MANUAL` | `SPAM` | `ABUSE`) that blocks space requests and access grants.
/// `RestrictionCause::Onboarding` is NOT a blocking moderation sanction.
pub const fn is_blocking_sanction_cause(cause: RestrictionCause) -> bool {
    matches!(
        cause,
        RestrictionCause::Manual | RestrictionCause::Spam | RestrictionCause::Abuse
    )
}

/// Returns `true` iff `subject_id` has any active (`IN_FORCE`) blocking moderation
/// sanction (`MANUAL` | `SPAM` | `ABUSE`) in `tenant_id` within `EntryControlState`.
pub fn has_blocking_entry_sanction(
    entry: &EntryControlState,
    tenant_id: &str,
    subject_id: &str,
) -> bool {
    if !is_valid_actor_or_tenant(tenant_id) || !is_valid_actor_or_tenant(subject_id) {
        return false;
    }
    entry.restrictions.values().any(|r| {
        r.tenant_id == tenant_id
            && r.subject_id == subject_id
            && r.state == RestrictionState::InForce
            && is_blocking_sanction_cause(r.cause)
    })
}

/// Time-aware variant of `has_blocking_entry_sanction` that ignores sanctions whose
/// explicit `expires_at_secs` has already passed at `now_secs`.
pub fn has_blocking_entry_sanction_at(
    entry: &EntryControlState,
    tenant_id: &str,
    subject_id: &str,
    now_secs: i64,
) -> bool {
    if !is_valid_actor_or_tenant(tenant_id) || !is_valid_actor_or_tenant(subject_id) {
        return false;
    }
    entry.restrictions.values().any(|r| {
        r.tenant_id == tenant_id
            && r.subject_id == subject_id
            && r.state == RestrictionState::InForce
            && is_blocking_sanction_cause(r.cause)
            && r.expires_at_secs.is_none_or(|exp| exp > now_secs)
    })
}

/// Returns a deterministic summary reason for the first active (`IN_FORCE`) blocking
/// moderation sanction (`MANUAL` | `SPAM` | `ABUSE`) on `(tenant_id, subject_id)`, or
/// `None` if no blocking sanction is in force.
pub fn blocking_sanction_reason(
    entry: &EntryControlState,
    tenant_id: &str,
    subject_id: &str,
) -> Option<String> {
    if !is_valid_actor_or_tenant(tenant_id) || !is_valid_actor_or_tenant(subject_id) {
        return None;
    }
    entry
        .restrictions
        .values()
        .find(|r| {
            r.tenant_id == tenant_id
                && r.subject_id == subject_id
                && r.state == RestrictionState::InForce
                && is_blocking_sanction_cause(r.cause)
        })
        .map(|r| {
            let trimmed = r.reason.trim();
            if trimmed.is_empty() {
                r.cause.as_str().to_owned()
            } else {
                format!("{}: {}", r.cause.as_str(), trimmed)
            }
        })
}

/// Evaluates whether `subject_id` holds explicit role-free `cap` in `tenant_id`.
///
/// Role labels NEVER grant capabilities by themselves. Explicitly revoked memberships in
/// `AuthorityState` fail closed even if stale `SpacesState::capabilities` remain.
pub fn has_space_capability(
    authority: &AuthorityState,
    spaces: &SpacesState,
    tenant_id: &str,
    subject_id: &str,
    cap: SpaceCapability,
    now_secs: i64,
) -> bool {
    let _ = now_secs;
    if !is_valid_actor_or_tenant(tenant_id) || !is_valid_actor_or_tenant(subject_id) {
        return false;
    }
    if is_membership_revoked(authority, tenant_id, subject_id) {
        return false;
    }
    spaces.has_capability(tenant_id, subject_id, cap)
}

/// Ensures `subject_id` has visibility into `tenant_id`; isolates foreign tenants (and
/// revoked memberships / invalid identifiers) with `404 NOT_FOUND`.
pub fn ensure_tenant_visible(
    authority: &AuthorityState,
    spaces: &SpacesState,
    tenant_id: &str,
    subject_id: &str,
    now_secs: i64,
) -> Result<(), SpacesError> {
    let _ = now_secs;
    if !is_valid_actor_or_tenant(tenant_id) || !is_valid_actor_or_tenant(subject_id) {
        return Err(SpacesError::not_found("TENANT_NOT_VISIBLE"));
    }
    if is_membership_revoked(authority, tenant_id, subject_id) {
        return Err(SpacesError::not_found("TENANT_NOT_VISIBLE"));
    }
    if has_any_space_capability(spaces, tenant_id, subject_id)
        || has_active_authority_membership(authority, tenant_id, subject_id)
    {
        Ok(())
    } else {
        Err(SpacesError::not_found("TENANT_NOT_VISIBLE"))
    }
}

/// Enforces tenant visibility (`404 NOT_FOUND` if foreign or revoked) and explicit
/// role-free capability (`403 FORBIDDEN` when visible but missing `cap`).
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

/// Enforces non-bootstrap session (`403 FORBIDDEN`), authenticated non-empty `subject_id`
/// (`401 UNAUTHENTICATED`), tenant visibility (`404 NOT_FOUND`), and explicit capability
/// (`403 FORBIDDEN`).
pub fn require_session_space_capability(
    authority: &AuthorityState,
    spaces: &SpacesState,
    ctx: &SpaceContext<'_>,
    tenant_id: &str,
    cap: SpaceCapability,
) -> Result<(), SpacesError> {
    ensure_not_bootstrap(ctx)?;
    if !is_valid_actor_or_tenant(ctx.subject_id) {
        return Err(SpacesError::unauthenticated("SUBJECT_REQUIRED"));
    }
    require_space_capability(
        authority,
        spaces,
        tenant_id,
        ctx.subject_id,
        cap,
        ctx.now_secs,
    )
}

/// Computes the deterministic, role-free set of DEV-31 action/capability strings held by
/// `subject_id` in `tenant_id`, derived exclusively from `SpacesState::capabilities`
/// (never from role labels).
pub fn permitted_actions_for_subject(
    authority: &AuthorityState,
    spaces: &SpacesState,
    tenant_id: &str,
    subject_id: &str,
    now_secs: i64,
) -> Vec<&'static str> {
    if !is_valid_actor_or_tenant(tenant_id) || !is_valid_actor_or_tenant(subject_id) {
        return Vec::new();
    }
    if ensure_tenant_visible(authority, spaces, tenant_id, subject_id, now_secs).is_err() {
        return Vec::new();
    }

    let mut out = Vec::new();
    if has_space_capability(
        authority,
        spaces,
        tenant_id,
        subject_id,
        SpaceCapability::CommunityInitialSpacesPublish,
        now_secs,
    ) {
        out.push(ACTION_INITIAL_SPACES_PUBLISH);
    }
    if has_space_capability(
        authority,
        spaces,
        tenant_id,
        subject_id,
        SpaceCapability::CommunityInitialSpacesRead,
        now_secs,
    ) {
        out.push(ACTION_INITIAL_SPACES_READ);
    }
    if has_space_capability(
        authority,
        spaces,
        tenant_id,
        subject_id,
        SpaceCapability::SpaceList,
        now_secs,
    ) {
        out.push(ACTION_SPACE_LIST);
        out.push(ACTION_SPACES_INTEREST_SAVE);
    }
    if has_space_capability(
        authority,
        spaces,
        tenant_id,
        subject_id,
        SpaceCapability::GrantRead,
        now_secs,
    ) {
        out.push(ACTION_GRANT_READ);
    }
    if has_space_capability(
        authority,
        spaces,
        tenant_id,
        subject_id,
        SpaceCapability::AccessManage,
        now_secs,
    ) {
        out.push(ACTION_ACCESS_MANAGE);
        out.push(ACTION_GRANT_GRANT);
        out.push(ACTION_GRANT_REVOKE);
        out.push(ACTION_GRANT_EXPIRE);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        authority::model::{Membership, Role},
        core_ops::{
            entry::model::{
                ModerationRestrictionRecord, RESOURCE_ALPHA_PRIMARY, RestrictionDimensions,
            },
            spaces::model::{DEV31_SEED_TS_SECS, seed_dev31_fixtures},
        },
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

    fn seeded_env() -> (AuthorityState, SpacesState) {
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

        let mut spaces = SpacesState::default();
        seed_dev31_fixtures(&mut spaces, DEV31_SEED_TS_SECS);
        (authority, spaces)
    }

    fn add_restriction(
        entry: &mut EntryControlState,
        id: &str,
        tenant_id: &str,
        subject_id: &str,
        cause: RestrictionCause,
        state: RestrictionState,
        reason: &str,
        expires_at_secs: Option<i64>,
    ) {
        entry.restrictions.insert(
            id.to_owned(),
            ModerationRestrictionRecord {
                id: id.to_owned(),
                version: 1,
                created_at_secs: DEV31_SEED_TS_SECS,
                updated_at_secs: DEV31_SEED_TS_SECS,
                tenant_id: tenant_id.to_owned(),
                subject_id: subject_id.to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                rule_version_id: None,
                cause,
                reason_class: cause.as_str().to_owned(),
                reason: reason.to_owned(),
                dimensions: RestrictionDimensions {
                    send_messages: true,
                    send_media: true,
                    join: false,
                },
                expires_at_secs,
                state,
                apply_operation_id: format!("op-{id}"),
                lift_operation_id: None,
            },
        );
    }

    fn sample_ctx(subject_id: &'static str, session_purpose: &'static str) -> SpaceContext<'static> {
        SpaceContext {
            subject_id,
            session_id: "sess-dev31-authz-1",
            session_purpose,
            session_expires_at_secs: DEV31_SEED_TS_SECS + 900,
            audience_bot_id: "bot-dev25-alpha",
            locale: "en",
            correlation_id: "corr-dev31-authz-1",
            now_secs: DEV31_SEED_TS_SECS,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }

    #[test]
    fn role_free_capabilities_separate_owner_moderator_member_and_role_only() {
        let (mut authority, spaces) = seeded_env();
        let now = DEV31_SEED_TS_SECS;

        // Owner & Admin hold full manage capabilities.
        assert_eq!(
            permitted_actions_for_subject(&authority, &spaces, "proj-alpha", "subj-dev25-owner", now),
            vec![
                ACTION_INITIAL_SPACES_PUBLISH,
                ACTION_INITIAL_SPACES_READ,
                ACTION_SPACE_LIST,
                ACTION_SPACES_INTEREST_SAVE,
                ACTION_GRANT_READ,
                ACTION_ACCESS_MANAGE,
                ACTION_GRANT_GRANT,
                ACTION_GRANT_REVOKE,
                ACTION_GRANT_EXPIRE,
            ]
        );

        // Moderator can read policy/list/read grants, but CANNOT publish or manage grants (403).
        assert_eq!(
            permitted_actions_for_subject(&authority, &spaces, "proj-alpha", "subj-dev25-mod", now),
            vec![
                ACTION_INITIAL_SPACES_READ,
                ACTION_SPACE_LIST,
                ACTION_SPACES_INTEREST_SAVE,
                ACTION_GRANT_READ,
            ]
        );
        for denied_cap in [
            SpaceCapability::CommunityInitialSpacesPublish,
            SpaceCapability::AccessManage,
        ] {
            let err = require_space_capability(
                &authority,
                &spaces,
                "proj-alpha",
                "subj-dev25-mod",
                denied_cap,
                now,
            )
            .expect_err("moderator must be denied publish and access.manage");
            assert_eq!(err.status, 403);
            assert_eq!(err.code, "FORBIDDEN");
            assert_eq!(err.detail_code, "CAPABILITY_REQUIRED");
        }

        // Member can list spaces & save interests, but CANNOT read/manage grants or publish (403).
        assert_eq!(
            permitted_actions_for_subject(&authority, &spaces, "proj-alpha", "subj-dev25-member", now),
            vec![ACTION_SPACE_LIST, ACTION_SPACES_INTEREST_SAVE]
        );
        for denied_cap in [
            SpaceCapability::CommunityInitialSpacesPublish,
            SpaceCapability::CommunityInitialSpacesRead,
            SpaceCapability::GrantRead,
            SpaceCapability::AccessManage,
        ] {
            let err = require_space_capability(
                &authority,
                &spaces,
                "proj-alpha",
                "subj-dev25-member",
                denied_cap,
                now,
            )
            .expect_err("member must be denied staff capabilities");
            assert_eq!(err.status, 403);
            assert_eq!(err.code, "FORBIDDEN");
        }

        // Role::Owner in AuthorityState WITHOUT explicit SpacesState capabilities gets 403 (never granted by role).
        add_membership(
            &mut authority,
            "mem-role-only-owner",
            "proj-alpha",
            "subj-role-only-owner",
            Role::Owner,
            Status::Active,
        );
        assert!(ensure_tenant_visible(&authority, &spaces, "proj-alpha", "subj-role-only-owner", now).is_ok());
        assert!(
            permitted_actions_for_subject(&authority, &spaces, "proj-alpha", "subj-role-only-owner", now)
                .is_empty()
        );
        for cap in SpaceCapability::ALL {
            let err = require_space_capability(
                &authority,
                &spaces,
                "proj-alpha",
                "subj-role-only-owner",
                cap,
                now,
            )
            .expect_err("role label alone must not grant capability");
            assert_eq!(err.status, 403);
            assert_eq!(err.code, "FORBIDDEN");
        }
    }

    #[test]
    fn cross_tenant_isolation_and_revoked_membership_fail_closed_with_404() {
        let (mut authority, spaces) = seeded_env();
        let now = DEV31_SEED_TS_SECS;

        // Foreign tenant proj-beta owner cannot see or act on proj-alpha (404), and vice versa.
        for (tenant_id, subject_id) in [
            ("proj-alpha", "subj-dev25-foreign"),
            ("proj-beta", "subj-dev25-owner"),
            ("proj-unknown", "subj-dev25-owner"),
            ("", "subj-dev25-owner"),
            ("proj-alpha", "   "),
        ] {
            let vis_err = ensure_tenant_visible(&authority, &spaces, tenant_id, subject_id, now)
                .expect_err("foreign/invalid tenant must fail with 404");
            assert_eq!(vis_err.status, 404);
            assert_eq!(vis_err.code, "NOT_FOUND");
            assert_eq!(vis_err.detail_code, "TENANT_NOT_VISIBLE");

            for cap in SpaceCapability::ALL {
                let err = require_space_capability(
                    &authority,
                    &spaces,
                    tenant_id,
                    subject_id,
                    cap,
                    now,
                )
                .expect_err("foreign tenant capability check must return 404");
                assert_eq!(err.status, 404);
                assert_eq!(err.code, "NOT_FOUND");
            }
            assert!(
                permitted_actions_for_subject(&authority, &spaces, tenant_id, subject_id, now)
                    .is_empty()
            );
        }

        // Revoked AuthorityState membership fails closed even with stale SpacesState capabilities.
        authority
            .memberships
            .get_mut("mem-alpha-admin")
            .expect("admin membership seeded")
            .status = Status::Revoked;

        assert!(!has_space_capability(
            &authority,
            &spaces,
            "proj-alpha",
            "subj-dev25-admin",
            SpaceCapability::AccessManage,
            now,
        ));
        let rev_err = require_space_capability(
            &authority,
            &spaces,
            "proj-alpha",
            "subj-dev25-admin",
            SpaceCapability::SpaceList,
            now,
        )
        .expect_err("revoked member must fail closed with 404");
        assert_eq!(rev_err.status, 404);
        assert_eq!(rev_err.detail_code, "TENANT_NOT_VISIBLE");
        assert!(
            permitted_actions_for_subject(&authority, &spaces, "proj-alpha", "subj-dev25-admin", now)
                .is_empty()
        );
    }

    #[test]
    fn blocking_entry_sanctions_detect_manual_spam_abuse_and_ignore_onboarding_or_lifted() {
        let mut entry = EntryControlState::default();
        let now = DEV31_SEED_TS_SECS;

        // Onboarding restriction alone is NOT a blocking moderation sanction.
        add_restriction(
            &mut entry,
            "rest-onb-1",
            "proj-alpha",
            "subj-dev25-member",
            RestrictionCause::Onboarding,
            RestrictionState::InForce,
            "Awaiting onboarding approval",
            None,
        );
        assert!(!has_blocking_entry_sanction(
            &entry,
            "proj-alpha",
            "subj-dev25-member"
        ));
        assert!(blocking_sanction_reason(&entry, "proj-alpha", "subj-dev25-member").is_none());

        // Lifted MANUAL sanction does NOT block.
        add_restriction(
            &mut entry,
            "rest-lifted-1",
            "proj-alpha",
            "subj-dev25-member",
            RestrictionCause::Manual,
            RestrictionState::Lifted,
            "Previously resolved",
            None,
        );
        assert!(!has_blocking_entry_sanction(
            &entry,
            "proj-alpha",
            "subj-dev25-member"
        ));

        // Active MANUAL / SPAM / ABUSE sanctions block strictly within their tenant.
        for (idx, (cause, subject_id, reason)) in [
            (RestrictionCause::Manual, "subj-sanction-manual", "Manual moderator block"),
            (RestrictionCause::Spam, "subj-sanction-spam", "Automated spam filter"),
            (RestrictionCause::Abuse, "subj-sanction-abuse", "Abuse escalation"),
        ]
        .iter()
        .enumerate()
        {
            add_restriction(
                &mut entry,
                &format!("rest-block-{idx}"),
                "proj-alpha",
                subject_id,
                *cause,
                RestrictionState::InForce,
                reason,
                Some(now + 3600),
            );
            assert!(has_blocking_entry_sanction(&entry, "proj-alpha", subject_id));
            assert!(has_blocking_entry_sanction_at(
                &entry,
                "proj-alpha",
                subject_id,
                now
            ));
            assert!(!has_blocking_entry_sanction_at(
                &entry,
                "proj-alpha",
                subject_id,
                now + 3600
            ));
            assert!(!has_blocking_entry_sanction(&entry, "proj-beta", subject_id));
            let summary = blocking_sanction_reason(&entry, "proj-alpha", subject_id)
                .expect("blocking sanction reason present");
            assert!(summary.contains(cause.as_str()));
            assert!(summary.contains(reason));
        }
    }

    #[test]
    fn bootstrap_session_and_blank_subject_rejected_cleanly() {
        let (authority, spaces) = seeded_env();

        let boot_ctx = sample_ctx("subj-dev25-owner", "BOOTSTRAP_RESTRICTED");
        let boot_err = require_session_space_capability(
            &authority,
            &spaces,
            &boot_ctx,
            "proj-alpha",
            SpaceCapability::SpaceList,
        )
        .expect_err("bootstrap session must fail with 403");
        assert_eq!(boot_err.status, 403);
        assert_eq!(boot_err.code, "FORBIDDEN");
        assert_eq!(boot_err.detail_code, "BOOTSTRAP_SESSION_RESTRICTED");

        let blank_ctx = sample_ctx("   ", "STANDARD");
        let blank_err = require_session_space_capability(
            &authority,
            &spaces,
            &blank_ctx,
            "proj-alpha",
            SpaceCapability::SpaceList,
        )
        .expect_err("blank subject must fail with 401");
        assert_eq!(blank_err.status, 401);
        assert_eq!(blank_err.code, "UNAUTHENTICATED");

        let std_ctx = sample_ctx("subj-dev25-owner", "STANDARD");
        assert!(
            require_session_space_capability(
                &authority,
                &spaces,
                &std_ctx,
                "proj-alpha",
                SpaceCapability::CommunityInitialSpacesPublish,
            )
            .is_ok()
        );
    }
}
