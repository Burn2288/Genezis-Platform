//! DEV-30 Wave 2 (S7 ownership): Role-free capability evaluation, cross-tenant isolation
//! (`404 NOT_FOUND` on foreign tenants), presentation-only role labels, and `allowed_actions`
//! / `permitted_actions` derivation for Decision Queue contracts.
//!
//! Initial Wave 1 seam stub scaffolded by S1 (with minimal working defaults so Wave 2
//! peers `S2`/`S4`/`S5`/`S6` can call these seams immediately); S7 owns full hardening
//! and unit tests in Wave 2.
#![allow(dead_code, unused_variables)]

use super::model::{
    AccessCapability, AccessQueueError, AccessQueueState, AccessRequestRecord, AccessRequestState,
};
use crate::authority::model::{AuthorityState, Role, Status};

/// Evaluates whether `subject_id` holds explicit role-free `cap` in `tenant_id`.
/// Role labels NEVER grant capabilities by themselves.
pub fn has_access_capability(
    authority: &AuthorityState,
    queue: &AccessQueueState,
    tenant_id: &str,
    subject_id: &str,
    cap: AccessCapability,
    now_secs: i64,
) -> bool {
    let _ = (authority, now_secs);
    queue.has_access_capability(tenant_id, subject_id, cap)
}

/// Ensures `subject_id` has visibility into `tenant_id`; isolates foreign tenants with `404 NOT_FOUND`.
pub fn ensure_tenant_visible(
    authority: &AuthorityState,
    queue: &AccessQueueState,
    tenant_id: &str,
    subject_id: &str,
    now_secs: i64,
) -> Result<(), AccessQueueError> {
    let _ = now_secs;
    let has_any_queue_cap = queue.has_access_capability(
        tenant_id,
        subject_id,
        AccessCapability::AccessRead,
    ) || queue.has_access_capability(
        tenant_id,
        subject_id,
        AccessCapability::RequestDecide,
    ) || queue.has_access_capability(
        tenant_id,
        subject_id,
        AccessCapability::RequestOverride,
    ) || queue.has_access_capability(
        tenant_id,
        subject_id,
        AccessCapability::AccessSelf,
    );
    let has_membership = authority
        .membership(tenant_id, subject_id)
        .is_some_and(|m| m.status == Status::Active);
    if has_any_queue_cap || has_membership {
        Ok(())
    } else {
        Err(AccessQueueError::not_found("TENANT_NOT_VISIBLE"))
    }
}

/// Enforces tenant visibility (`404 NOT_FOUND` if foreign) and explicit capability (`403 FORBIDDEN`).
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

/// Presentation-only role label recorded in `DecisionHistoryEntry::actor_role_label`.
/// NEVER used for authorization decisions.
pub fn actor_role_label(
    authority: &AuthorityState,
    tenant_id: &str,
    subject_id: &str,
) -> &'static str {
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

/// Computes allowed Frozen D2 command IDs (`CR-07.request.decide.v1`,
/// `CR-07.request.override.v1`, `CR-06.access.cancel.v1`) for `record` and `subject_id`.
pub fn allowed_actions_for_request(
    authority: &AuthorityState,
    queue: &AccessQueueState,
    record: &AccessRequestRecord,
    subject_id: &str,
    now_secs: i64,
) -> Vec<&'static str> {
    let mut actions = Vec::new();
    if record.state == AccessRequestState::Pending
        && has_access_capability(
            authority,
            queue,
            &record.tenant_id,
            subject_id,
            AccessCapability::RequestDecide,
            now_secs,
        )
    {
        actions.push("CR-07.request.decide.v1");
    }
    if record.state.is_decided()
        && has_access_capability(
            authority,
            queue,
            &record.tenant_id,
            subject_id,
            AccessCapability::RequestOverride,
            now_secs,
        )
    {
        actions.push("CR-07.request.override.v1");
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
        actions.push("CR-06.access.cancel.v1");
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
    let mut out = Vec::new();
    for cap in [
        AccessCapability::AccessRead,
        AccessCapability::RequestDecide,
        AccessCapability::RequestOverride,
        AccessCapability::AccessSelf,
    ] {
        if has_access_capability(authority, queue, tenant_id, subject_id, cap, now_secs) {
            out.push(cap.as_str());
        }
    }
    out
}
