//! DEV-30 Wave 2 (S7 ownership): Role-free capability evaluation, cross-tenant isolation
//! (`404 NOT_FOUND` on foreign tenants), presentation-only role labels, request detail
//! visibility, and `allowed_actions` / `permitted_actions` derivation for Decision Queue
//! contracts.
//!
//! Security invariants:
//! - Role labels (`OWNER`, `ADMIN`, `MODERATOR`, `MEMBER`, `APPLICANT`) are strictly
//!   presentation-only and NEVER grant capabilities.
//! - Foreign tenants lacking active `AuthorityState` membership and explicit
//!   `AccessQueueState` grants fail closed with `404 NOT_FOUND` (`TENANT_NOT_VISIBLE`).
//! - Visible tenants missing the required explicit capability fail closed with
//!   `403 FORBIDDEN` (`CAPABILITY_REQUIRED`).
//! - `request.override` is strictly bounded to explicit `AccessCapability::RequestOverride`
//!   grants (never inferred from `Role::Owner`, `Role::Admin`, or `Role::Moderator`).
//! - `BOOTSTRAP_RESTRICTED` sessions are rejected fail-closed with `403 FORBIDDEN`.
//! - Uses caller-supplied `now_secs` only; zero ambient system-clock reads.

use super::{
    AccessContext, ensure_not_bootstrap,
    model::{
        AccessCapability, AccessQueueError, AccessQueueState, AccessRequestRecord,
        AccessRequestState, is_valid_opaque_id,
    },
};
use crate::authority::model::{AuthorityState, Role, Status};

pub const CMD_ACCESS_CANCEL: &str = "CR-06.access.cancel.v1";
pub const CMD_REQUEST_DECIDE: &str = "CR-07.request.decide.v1";
pub const CMD_REQUEST_OVERRIDE: &str = "CR-07.request.override.v1";

const ALL_CAPABILITIES: [AccessCapability; 4] = [
    AccessCapability::AccessRead,
    AccessCapability::RequestDecide,
    AccessCapability::RequestOverride,
    AccessCapability::AccessSelf,
];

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

fn has_any_queue_capability(
    queue: &AccessQueueState,
    tenant_id: &str,
    subject_id: &str,
) -> bool {
    ALL_CAPABILITIES
        .iter()
        .any(|&cap| queue.has_access_capability(tenant_id, subject_id, cap))
}

/// Evaluates whether `subject_id` holds explicit role-free `cap` in `tenant_id`.
///
/// Role labels NEVER grant capabilities by themselves. Explicitly revoked memberships in
/// `AuthorityState` fail closed even if stale queue capabilities remain.
pub fn has_access_capability(
    authority: &AuthorityState,
    queue: &AccessQueueState,
    tenant_id: &str,
    subject_id: &str,
    cap: AccessCapability,
    now_secs: i64,
) -> bool {
    let _ = now_secs;
    if !is_valid_actor_or_tenant(tenant_id) || !is_valid_actor_or_tenant(subject_id) {
        return false;
    }
    if is_membership_revoked(authority, tenant_id, subject_id) {
        return false;
    }
    // FT ownership may have changed since capabilities were issued.
    if cap == AccessCapability::RequestOverride && tenant_id.starts_with("ft-project-") {
        let current_owner = authority.projects.get(tenant_id).is_some_and(|p| {
            p.id == tenant_id && p.owner_subject_id == subject_id && p.ownership_epoch > 0
                && p.status == crate::authority::model::ProjectStatus::Active
        });
        if !current_owner || !has_active_authority_membership(authority, tenant_id, subject_id) {
            return false;
        }
    }
    queue.has_access_capability(tenant_id, subject_id, cap)
}

/// Ensures `subject_id` has visibility into `tenant_id`; isolates foreign tenants (and
/// revoked memberships / invalid identifiers) with `404 NOT_FOUND`.
pub fn ensure_tenant_visible(
    authority: &AuthorityState,
    queue: &AccessQueueState,
    tenant_id: &str,
    subject_id: &str,
    now_secs: i64,
) -> Result<(), AccessQueueError> {
    let _ = now_secs;
    if !is_valid_actor_or_tenant(tenant_id) || !is_valid_actor_or_tenant(subject_id) {
        return Err(AccessQueueError::not_found("TENANT_NOT_VISIBLE"));
    }
    if is_membership_revoked(authority, tenant_id, subject_id) {
        return Err(AccessQueueError::not_found("TENANT_NOT_VISIBLE"));
    }
    if has_any_queue_capability(queue, tenant_id, subject_id)
        || has_active_authority_membership(authority, tenant_id, subject_id)
    {
        Ok(())
    } else {
        Err(AccessQueueError::not_found("TENANT_NOT_VISIBLE"))
    }
}

/// Enforces tenant visibility (`404 NOT_FOUND` if foreign) and explicit role-free
/// capability (`403 FORBIDDEN` when visible but missing `cap`).
pub fn require_access_capability(
    authority: &AuthorityState,
    queue: &AccessQueueState,
    tenant_id: &str,
    subject_id: &str,
    cap: AccessCapability,
    now_secs: i64,
) -> Result<(), AccessQueueError> {
    ensure_tenant_visible(authority, queue, tenant_id, subject_id, now_secs)?;
    if has_access_capability(authority, queue, tenant_id, subject_id, cap, now_secs) {
        Ok(())
    } else {
        Err(AccessQueueError::forbidden("CAPABILITY_REQUIRED"))
    }
}

/// Enforces non-bootstrap session (`403 FORBIDDEN`), authenticated non-empty `subject_id`
/// (`401 UNAUTHENTICATED`), tenant visibility (`404 NOT_FOUND`), and explicit capability
/// (`403 FORBIDDEN`).
pub fn require_session_access_capability(
    authority: &AuthorityState,
    queue: &AccessQueueState,
    ctx: &AccessContext<'_>,
    tenant_id: &str,
    cap: AccessCapability,
) -> Result<(), AccessQueueError> {
    ensure_not_bootstrap(ctx)?;
    if !is_valid_actor_or_tenant(ctx.subject_id) {
        return Err(AccessQueueError::unauthenticated("SUBJECT_REQUIRED"));
    }
    require_access_capability(
        authority,
        queue,
        tenant_id,
        ctx.subject_id,
        cap,
        ctx.now_secs,
    )
}

/// Presentation-only role label recorded in `DecisionHistoryEntry::actor_role_label`.
/// NEVER used for authorization decisions.
pub fn actor_role_label(
    authority: &AuthorityState,
    tenant_id: &str,
    subject_id: &str,
) -> &'static str {
    if !is_valid_actor_or_tenant(tenant_id) || !is_valid_actor_or_tenant(subject_id) {
        return "APPLICANT";
    }
    match authority
        .membership(tenant_id, subject_id)
        .filter(|m| m.status == Status::Active)
        .map(|m| m.role)
    {
        Some(Role::Owner) => "OWNER",
        Some(Role::Admin) => "ADMIN",
        Some(Role::Moderator) => "MODERATOR",
        Some(Role::Member) => "MEMBER",
        None => "APPLICANT",
    }
}

/// Returns `true` iff `subject_id` is allowed to view the detail of `record`:
/// - `record.tenant_id` is visible to `subject_id` (foreign tenants return `false`), AND
/// - caller holds explicit `access.read` in `record.tenant_id`, OR
/// - caller holds explicit `access.self` in `record.tenant_id` AND owns `record`.
pub fn can_view_request_detail(
    authority: &AuthorityState,
    queue: &AccessQueueState,
    record: &AccessRequestRecord,
    subject_id: &str,
    now_secs: i64,
) -> bool {
    if !is_valid_actor_or_tenant(&record.tenant_id) || !is_valid_actor_or_tenant(subject_id) {
        return false;
    }
    if ensure_tenant_visible(authority, queue, &record.tenant_id, subject_id, now_secs).is_err() {
        return false;
    }
    if has_access_capability(
        authority,
        queue,
        &record.tenant_id,
        subject_id,
        AccessCapability::AccessRead,
        now_secs,
    ) {
        return true;
    }
    record.subject_id == subject_id
        && has_access_capability(
            authority,
            queue,
            &record.tenant_id,
            subject_id,
            AccessCapability::AccessSelf,
            now_secs,
        )
}

// FT reviewers retain applicant actions but cannot decide their own requests.
pub(super) fn is_ft_applicant(record: &AccessRequestRecord, subject_id: &str) -> bool {
    record.tenant_id.starts_with("ft-project-") && record.subject_id == subject_id
}

/// Computes allowed Frozen D2 command IDs (`CR-07.request.decide.v1`,
/// `CR-07.request.override.v1`, `CR-06.access.cancel.v1`) for `record` and `subject_id`.
///
/// Foreign tenants always receive an empty action list. `CR-07.request.override.v1` is
/// emitted ONLY for decided requests when explicit `AccessCapability::RequestOverride` is
/// granted.
pub fn allowed_actions_for_request(
    authority: &AuthorityState,
    queue: &AccessQueueState,
    record: &AccessRequestRecord,
    subject_id: &str,
    now_secs: i64,
) -> Vec<&'static str> {
    if !is_valid_actor_or_tenant(&record.tenant_id) || !is_valid_actor_or_tenant(subject_id) {
        return Vec::new();
    }
    if ensure_tenant_visible(authority, queue, &record.tenant_id, subject_id, now_secs).is_err() {
        return Vec::new();
    }

    let mut actions = Vec::new();
    let reviewer = !is_ft_applicant(record, subject_id);
    if reviewer && record.state == AccessRequestState::Pending
        && has_access_capability(
            authority,
            queue,
            &record.tenant_id,
            subject_id,
            AccessCapability::RequestDecide,
            now_secs,
        )
    {
        actions.push(CMD_REQUEST_DECIDE);
    }
    if reviewer && record.state.is_decided()
        && has_access_capability(
            authority,
            queue,
            &record.tenant_id,
            subject_id,
            AccessCapability::RequestOverride,
            now_secs,
        )
    {
        actions.push(CMD_REQUEST_OVERRIDE);
    }
    if record.state == AccessRequestState::Pending
        && record.subject_id == subject_id
        && has_access_capability(
            authority,
            queue,
            &record.tenant_id,
            subject_id,
            AccessCapability::AccessSelf,
            now_secs,
        )
    {
        actions.push(CMD_ACCESS_CANCEL);
    }
    actions
}

/// Computes the explicit DEV-30 capability strings held by `subject_id` in `tenant_id`.
pub fn permitted_actions_for_subject(
    authority: &AuthorityState,
    queue: &AccessQueueState,
    tenant_id: &str,
    subject_id: &str,
    now_secs: i64,
) -> Vec<&'static str> {
    if !is_valid_actor_or_tenant(tenant_id) || !is_valid_actor_or_tenant(subject_id) {
        return Vec::new();
    }
    if ensure_tenant_visible(authority, queue, tenant_id, subject_id, now_secs).is_err() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for cap in ALL_CAPABILITIES {
        if has_access_capability(authority, queue, tenant_id, subject_id, cap, now_secs) {
            out.push(cap.as_str());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        authority::model::Membership,
        core_ops::{
            access_queue::model::{
                DEV30_SEED_TS_SECS, SEED_REQUEST_ALPHA_1, SEED_REQUEST_BETA_1, seed_dev30_fixtures,
            },
            entry::model::EntryControlState,
            onboarding::model::SUBJECT_APPLICANT_2,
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

    #[test]
    fn personal_override_requires_current_owner_and_explicit_capability() {
        use crate::authority::model::{Project, ProjectStatus};
        let tenant = "ft-project-test";
        let mut auth = AuthorityState::default();
        let mut queue = AccessQueueState::default();
        add_membership(&mut auth, "m", tenant, "owner", Role::Owner, Status::Active);
        auth.projects.insert(tenant.into(), Project {
            id: tenant.into(), owner_subject_id: "owner".into(), ownership_epoch: 1,
            status: ProjectStatus::Active, version: 1,
        });
        let check = |a: &AuthorityState, q: &AccessQueueState| has_access_capability(
            a, q, tenant, "owner", AccessCapability::RequestOverride, DEV30_SEED_TS_SECS,
        );
        assert!(!check(&auth, &queue));
        queue.grant_capabilities(tenant, "owner", &["request.override"]);
        assert!(check(&auth, &queue));
        auth.projects.get_mut(tenant).unwrap().owner_subject_id = "successor".into();
        assert!(!check(&auth, &queue));
    }

    fn seeded_fixture_env() -> (AuthorityState, AccessQueueState) {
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

        let mut queue = AccessQueueState::default();
        let entry = EntryControlState::default();
        seed_dev30_fixtures(&mut queue, &entry, DEV30_SEED_TS_SECS);
        (authority, queue)
    }

    fn sample_ctx(subject_id: &'static str, session_purpose: &'static str) -> AccessContext<'static> {
        AccessContext {
            subject_id,
            session_id: "sess-dev30-authz-1",
            session_purpose,
            session_expires_at_secs: DEV30_SEED_TS_SECS + 900,
            audience_bot_id: "bot-dev25-alpha",
            locale: "en",
            correlation_id: "corr-dev30-authz-1",
            now_secs: DEV30_SEED_TS_SECS,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }

    #[test]
    fn owner_override_allowed_on_decided_requests_and_decide_on_pending() {
        let (authority, queue) = seeded_fixture_env();
        let now = DEV30_SEED_TS_SECS;

        assert_eq!(
            actor_role_label(&authority, "proj-alpha", "subj-dev25-owner"),
            "OWNER"
        );
        assert!(
            require_access_capability(
                &authority,
                &queue,
                "proj-alpha",
                "subj-dev25-owner",
                AccessCapability::AccessRead,
                now,
            )
            .is_ok()
        );
        assert!(
            require_access_capability(
                &authority,
                &queue,
                "proj-alpha",
                "subj-dev25-owner",
                AccessCapability::RequestDecide,
                now,
            )
            .is_ok()
        );
        assert!(
            require_access_capability(
                &authority,
                &queue,
                "proj-alpha",
                "subj-dev25-owner",
                AccessCapability::RequestOverride,
                now,
            )
            .is_ok()
        );
        assert_eq!(
            permitted_actions_for_subject(&authority, &queue, "proj-alpha", "subj-dev25-owner", now),
            vec!["access.read", "request.decide", "request.override"]
        );

        let pending = queue.requests[SEED_REQUEST_ALPHA_1].clone();
        assert_eq!(
            allowed_actions_for_request(&authority, &queue, &pending, "subj-dev25-owner", now),
            vec![CMD_REQUEST_DECIDE]
        );

        let mut approved = pending.clone();
        approved.state = AccessRequestState::Approved;
        assert_eq!(
            allowed_actions_for_request(&authority, &queue, &approved, "subj-dev25-owner", now),
            vec![CMD_REQUEST_OVERRIDE]
        );

        let mut declined = pending.clone();
        declined.state = AccessRequestState::Declined;
        assert_eq!(
            allowed_actions_for_request(&authority, &queue, &declined, "subj-dev25-owner", now),
            vec![CMD_REQUEST_OVERRIDE]
        );

        let mut cancelled = pending;
        cancelled.state = AccessRequestState::Cancelled;
        assert!(
            allowed_actions_for_request(&authority, &queue, &cancelled, "subj-dev25-owner", now)
                .is_empty()
        );
    }

    #[test]
    fn admin_and_moderator_decide_allowed_but_override_strictly_denied() {
        let (authority, queue) = seeded_fixture_env();
        let now = DEV30_SEED_TS_SECS;

        let pending = queue.requests[SEED_REQUEST_ALPHA_1].clone();
        let mut decided = pending.clone();
        decided.state = AccessRequestState::Declined;

        for (subject_id, expected_label) in [
            ("subj-dev25-admin", "ADMIN"),
            ("subj-dev25-mod", "MODERATOR"),
        ] {
            assert_eq!(
                actor_role_label(&authority, "proj-alpha", subject_id),
                expected_label
            );
            assert!(
                require_access_capability(
                    &authority,
                    &queue,
                    "proj-alpha",
                    subject_id,
                    AccessCapability::AccessRead,
                    now,
                )
                .is_ok()
            );
            assert!(
                require_access_capability(
                    &authority,
                    &queue,
                    "proj-alpha",
                    subject_id,
                    AccessCapability::RequestDecide,
                    now,
                )
                .is_ok()
            );

            let override_err = require_access_capability(
                &authority,
                &queue,
                "proj-alpha",
                subject_id,
                AccessCapability::RequestOverride,
                now,
            )
            .expect_err("admin/moderator must be denied request.override");
            assert_eq!(override_err.status, 403);
            assert_eq!(override_err.code, "FORBIDDEN");
            assert_eq!(override_err.detail_code, "CAPABILITY_REQUIRED");

            assert_eq!(
                permitted_actions_for_subject(&authority, &queue, "proj-alpha", subject_id, now),
                vec!["access.read", "request.decide"]
            );
            assert_eq!(
                allowed_actions_for_request(&authority, &queue, &pending, subject_id, now),
                vec![CMD_REQUEST_DECIDE]
            );
            assert!(
                allowed_actions_for_request(&authority, &queue, &decided, subject_id, now)
                    .is_empty(),
                "admin/moderator must NEVER receive override action on decided requests"
            );
        }
    }

    #[test]
    fn role_label_alone_never_grants_override_or_queue_capabilities() {
        let mut authority = AuthorityState::default();
        add_membership(
            &mut authority,
            "mem-role-only-owner",
            "proj-alpha",
            "subj-role-only-owner",
            Role::Owner,
            Status::Active,
        );
        let queue = AccessQueueState::default();
        let now = DEV30_SEED_TS_SECS;

        assert_eq!(
            actor_role_label(&authority, "proj-alpha", "subj-role-only-owner"),
            "OWNER"
        );
        // Active membership makes the tenant visible, so missing grants return 403 (not 404).
        assert!(ensure_tenant_visible(&authority, &queue, "proj-alpha", "subj-role-only-owner", now).is_ok());

        for cap in ALL_CAPABILITIES {
            assert!(!has_access_capability(
                &authority,
                &queue,
                "proj-alpha",
                "subj-role-only-owner",
                cap,
                now,
            ));
            let err = require_access_capability(
                &authority,
                &queue,
                "proj-alpha",
                "subj-role-only-owner",
                cap,
                now,
            )
            .expect_err("role label alone must not grant capability");
            assert_eq!(err.status, 403);
            assert_eq!(err.code, "FORBIDDEN");
        }
        assert!(
            permitted_actions_for_subject(&authority, &queue, "proj-alpha", "subj-role-only-owner", now)
                .is_empty()
        );
    }

    #[test]
    fn member_and_applicant_queue_denied_with_403_while_own_pending_allows_cancel() {
        let (authority, queue) = seeded_fixture_env();
        let now = DEV30_SEED_TS_SECS;

        assert_eq!(
            actor_role_label(&authority, "proj-alpha", "subj-dev25-member"),
            "MEMBER"
        );
        assert_eq!(
            actor_role_label(&authority, "proj-alpha", "subj-dev25-applicant"),
            "APPLICANT"
        );
        assert_eq!(
            actor_role_label(&authority, "proj-alpha", SUBJECT_APPLICANT_2),
            "APPLICANT"
        );

        for subject_id in ["subj-dev25-member", "subj-dev25-applicant", SUBJECT_APPLICANT_2] {
            assert!(
                require_access_capability(
                    &authority,
                    &queue,
                    "proj-alpha",
                    subject_id,
                    AccessCapability::AccessSelf,
                    now,
                )
                .is_ok()
            );
            for staff_cap in [
                AccessCapability::AccessRead,
                AccessCapability::RequestDecide,
                AccessCapability::RequestOverride,
            ] {
                let err = require_access_capability(
                    &authority,
                    &queue,
                    "proj-alpha",
                    subject_id,
                    staff_cap,
                    now,
                )
                .expect_err("member/applicant must be denied staff capabilities");
                assert_eq!(err.status, 403);
                assert_eq!(err.code, "FORBIDDEN");
            }
            assert_eq!(
                permitted_actions_for_subject(&authority, &queue, "proj-alpha", subject_id, now),
                vec!["access.self"]
            );
        }

        let pending = queue.requests[SEED_REQUEST_ALPHA_1].clone();
        assert_eq!(
            allowed_actions_for_request(&authority, &queue, &pending, SUBJECT_APPLICANT_2, now),
            vec![CMD_ACCESS_CANCEL]
        );
        assert!(
            allowed_actions_for_request(&authority, &queue, &pending, "subj-dev25-applicant", now)
                .is_empty()
        );
        assert!(
            allowed_actions_for_request(&authority, &queue, &pending, "subj-dev25-member", now)
                .is_empty()
        );

        let mut decided = pending;
        decided.state = AccessRequestState::Approved;
        assert!(
            allowed_actions_for_request(&authority, &queue, &decided, SUBJECT_APPLICANT_2, now)
                .is_empty()
        );
    }

    #[test]
    fn foreign_tenant_isolated_fail_closed_with_404() {
        let (authority, queue) = seeded_fixture_env();
        let now = DEV30_SEED_TS_SECS;

        let alpha_req = &queue.requests[SEED_REQUEST_ALPHA_1];
        let beta_req = &queue.requests[SEED_REQUEST_BETA_1];

        for (tenant_id, subject_id, record) in [
            ("proj-alpha", "subj-dev25-foreign", alpha_req),
            ("proj-beta", "subj-dev25-owner", beta_req),
            ("proj-unknown", "subj-dev25-owner", alpha_req),
        ] {
            let vis_err = ensure_tenant_visible(&authority, &queue, tenant_id, subject_id, now)
                .expect_err("foreign tenant must return 404");
            assert_eq!(vis_err.status, 404);
            assert_eq!(vis_err.code, "NOT_FOUND");
            assert_eq!(vis_err.detail_code, "TENANT_NOT_VISIBLE");

            for cap in ALL_CAPABILITIES {
                let err = require_access_capability(
                    &authority,
                    &queue,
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
                permitted_actions_for_subject(&authority, &queue, tenant_id, subject_id, now)
                    .is_empty()
            );
            if tenant_id == record.tenant_id {
                assert!(
                    allowed_actions_for_request(&authority, &queue, record, subject_id, now)
                        .is_empty()
                );
                assert!(!can_view_request_detail(
                    &authority, &queue, record, subject_id, now
                ));
            }
        }
    }

    #[test]
    fn revoked_membership_fails_closed_even_with_stale_queue_grants() {
        let (mut authority, queue) = seeded_fixture_env();
        let now = DEV30_SEED_TS_SECS;

        authority
            .memberships
            .get_mut("mem-alpha-admin")
            .expect("admin membership seeded")
            .status = Status::Revoked;

        assert_eq!(
            actor_role_label(&authority, "proj-alpha", "subj-dev25-admin"),
            "APPLICANT"
        );
        assert!(!has_access_capability(
            &authority,
            &queue,
            "proj-alpha",
            "subj-dev25-admin",
            AccessCapability::RequestDecide,
            now,
        ));
        let err = require_access_capability(
            &authority,
            &queue,
            "proj-alpha",
            "subj-dev25-admin",
            AccessCapability::AccessRead,
            now,
        )
        .expect_err("revoked member must fail closed");
        assert_eq!(err.status, 404);
        assert_eq!(err.detail_code, "TENANT_NOT_VISIBLE");
        assert!(!can_view_request_detail(
            &authority,
            &queue,
            &queue.requests[SEED_REQUEST_ALPHA_1],
            "subj-dev25-admin",
            now,
        ));
    }

    #[test]
    fn bootstrap_session_and_empty_subject_rejected_cleanly() {
        let (authority, queue) = seeded_fixture_env();

        let boot_ctx = sample_ctx("subj-dev25-owner", "BOOTSTRAP_RESTRICTED");
        let boot_err = require_session_access_capability(
            &authority,
            &queue,
            &boot_ctx,
            "proj-alpha",
            AccessCapability::AccessRead,
        )
        .expect_err("bootstrap session must be rejected");
        assert_eq!(boot_err.status, 403);
        assert_eq!(boot_err.code, "FORBIDDEN");
        assert_eq!(boot_err.detail_code, "BOOTSTRAP_SESSION_RESTRICTED");

        let empty_ctx = sample_ctx("   ", "STANDARD");
        let empty_err = require_session_access_capability(
            &authority,
            &queue,
            &empty_ctx,
            "proj-alpha",
            AccessCapability::AccessRead,
        )
        .expect_err("empty subject must fail with 401");
        assert_eq!(empty_err.status, 401);
        assert_eq!(empty_err.code, "UNAUTHENTICATED");

        let std_ctx = sample_ctx("subj-dev25-owner", "STANDARD");
        assert!(
            require_session_access_capability(
                &authority,
                &queue,
                &std_ctx,
                "proj-alpha",
                AccessCapability::RequestOverride,
            )
            .is_ok()
        );
    }

    #[test]
    fn can_view_request_detail_enforces_reviewer_self_and_cross_tenant_boundaries() {
        let (authority, queue) = seeded_fixture_env();
        let now = DEV30_SEED_TS_SECS;
        let alpha_req = &queue.requests[SEED_REQUEST_ALPHA_1];
        let beta_req = &queue.requests[SEED_REQUEST_BETA_1];

        // Reviewers with access.read can view same-tenant request detail.
        assert!(can_view_request_detail(
            &authority,
            &queue,
            alpha_req,
            "subj-dev25-owner",
            now,
        ));
        assert!(can_view_request_detail(
            &authority,
            &queue,
            alpha_req,
            "subj-dev25-admin",
            now,
        ));
        assert!(can_view_request_detail(
            &authority,
            &queue,
            alpha_req,
            "subj-dev25-mod",
            now,
        ));

        // Own applicant with access.self can view their own request detail.
        assert!(can_view_request_detail(
            &authority,
            &queue,
            alpha_req,
            SUBJECT_APPLICANT_2,
            now,
        ));

        // Other same-tenant applicant or member without access.read cannot view it.
        assert!(!can_view_request_detail(
            &authority,
            &queue,
            alpha_req,
            "subj-dev25-applicant",
            now,
        ));
        assert!(!can_view_request_detail(
            &authority,
            &queue,
            alpha_req,
            "subj-dev25-member",
            now,
        ));

        // Cross-tenant isolation: foreign owner cannot view alpha; alpha owner cannot view beta.
        assert!(!can_view_request_detail(
            &authority,
            &queue,
            alpha_req,
            "subj-dev25-foreign",
            now,
        ));
        assert!(!can_view_request_detail(
            &authority,
            &queue,
            beta_req,
            "subj-dev25-owner",
            now,
        ));
        assert!(can_view_request_detail(
            &authority,
            &queue,
            beta_req,
            "subj-dev25-foreign",
            now,
        ));

        // Invalid / empty identifiers always fail closed.
        assert!(!can_view_request_detail(
            &authority, &queue, alpha_req, "", now,
        ));
    }
}
