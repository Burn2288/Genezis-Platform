//! Additional FT staff provenance check. The caller still authenticates the
//! scoped session and enforces Queue::can_read and each ticket action.
use crate::{
    authority::{
        model::{Action, Role, Scope, Status},
        policy,
    },
    core_ops::ft_projects,
    mfa::MfaState,
    project_team::model::{InvitationStatus, MemberStatus},
};
use sha2::{Digest, Sha256};
use super::super::model::{PortalCapability, PortalState};

const QUEUE: [PortalCapability; 2] = [
    PortalCapability::PortalSupportRead,
    PortalCapability::PortalSupportTeam,
];

pub(crate) fn is_staff_action(cap: &str) -> bool {
    matches!(cap,
        "ticket.assign" | "ticket.review" | "ticket.reply" | "ticket.escalate" |
        "ticket.resolve" | "ticket.close" | "ticket.reopen")
}

// Additional prerequisite shared by the form, invitation and acceptance.
// The parent grant and each delegated action are checked by management_ops.
pub(crate) fn can_delegate(state: &MfaState, tenant: &str, subject: &str, now: i64) -> bool {
    ft_projects::is_personal_project(state, tenant)
        && state.authority.projects.get(tenant).is_some_and(|p| p.owner_subject_id == subject)
        && super::queue::Queue::new(&state.authority, &state.portal, tenant, now).can_read(subject)
}

pub(crate) fn remove_queue(portal: &mut PortalState, tenant: &str, subject: &str) {
    for cap in QUEUE {
        portal.revoke_capability(tenant, subject, cap);
    }
}

// Called only for a newly accepted invitation in the same locked UOW. Never
// adopt a pre-existing portal grant or repair a revocation on replay.
pub(crate) fn attach_queue(
    state: &mut MfaState, tenant: &str, subject: &str, audience: &str,
    invitation: &str, grant: &str, now: i64,
) -> Result<(), ()> {
    let row = state.management_ops.invitations.get(invitation).ok_or(())?;
    if !row.capabilities.iter().any(|c| is_staff_action(c)) {
        return Ok(());
    }
    if row.support_grant_id.is_some() || row.recipient_subject_id != subject
        || row.project_id != tenant || state.portal.is_op_actor(subject)
        || QUEUE.iter().any(|&cap| state.portal.has_capability(tenant, subject, cap))
        || !can_delegate(state, tenant, &row.inviter_subject_id, now)
        || !verify_staff(state, subject, tenant, audience, now)
        || !state.authority.grants.get(grant).is_some_and(|g| g.subject_id == subject
            && g.scope.project_id() == tenant && g.status == Status::Active)
    {
        return Err(());
    }
    state.management_ops.invitations.get_mut(invitation).ok_or(())?.support_grant_id = Some(grant.into());
    state.portal.grant_capabilities(tenant, subject, &QUEUE);
    if !super::queue::Queue::new(&state.authority, &state.portal, tenant, now).can_read(subject) {
        return Err(());
    }
    Ok(())
}

pub(crate) fn verify_staff(
    state: &MfaState,
    subject: &str,
    tenant: &str,
    audience: &str,
    now: i64,
) -> bool {
    let auth = &state.authority;
    let team = &state.project_team;
    let mgmt = &state.management_ops;
    let Some(project) = auth.projects.get(tenant) else {
        return false;
    };
    let owner = &project.owner_subject_id;
    if owner == subject
        || !ft_projects::is_personal_project(state, tenant)
        || ft_projects::verify_personal(state, owner, tenant, audience, now).is_err()
        || !subject
            .strip_prefix("subj-tg-")
            .and_then(|s| s.parse::<u64>().ok())
            .is_some_and(|id| {
                (1..=4_503_599_627_370_495).contains(&id) && subject == format!("subj-tg-{id}")
            })
    {
        return false;
    }

    let Some(member) = auth.membership(tenant, subject) else {
        return false;
    };
    let Some(local) = team.members.get(&member.id) else {
        return false;
    };
    if member.role != Role::Moderator
        || member.status != Status::Active
        || local.status != MemberStatus::Active
        || local.role != member.role
        || local.id != member.id
        || local.subject_id != subject
        || local.project_id != tenant
        || local.epoch != member.epoch
        || local.version != member.version
        || team
            .members
            .values()
            .filter(|m| m.project_id == tenant && m.subject_id == subject)
            .count()
            != 1
    {
        return false;
    }

    let Some(source) = &local.source_invitation_id else {
        return false;
    };
    let Some(inv) = team.invitations.get(source) else {
        return false;
    };
    let Some(record) = mgmt.invitations.get(source) else {
        return false;
    };
    let scope = Scope::Project {
        project_id: tenant.into(),
    };
    if inv.id != *source
        || inv.status != InvitationStatus::Accepted
        || inv.project_id != tenant
        || inv.scope != scope
        || inv.audience != audience
        || inv.membership_id.as_ref() != Some(&member.id)
        || inv.role != Role::Moderator
        || inv.recipient_subject_id != subject
        || inv.issuer_subject_id != *owner
        || inv.ownership_epoch != project.ownership_epoch
        || inv.delegable
        || inv.accepted_at != Some(local.joined_at)
        || local.joined_at > now
        || local.joined_at < record.created_at_secs
        || local.joined_at >= inv.expires_at
        || record.id != *source
        || record.project_id != tenant
        || record.state != "ACCEPTED"
        || record.inviter_subject_id != *owner
        || record.recipient_subject_id != subject
        || record.recipient_selector != subject
        || record.role_label != "MODERATOR"
        || record.resource_id.is_some()
        || record.resource_version.is_some()
        || record.revoked_at_secs.is_some()
        || record.revoked_grant_id.is_some()
        || record.accepted_at_secs != inv.accepted_at
        || record.expires_at_secs != inv.expires_at
        || record.version != inv.version
        || inv.version != 2
        || inv.actions.contains(&Action::CapabilityDelegate)
        || !inv.actions.contains(&Action::TicketRead)
        || !inv.actions.iter().any(|a| {
            matches!(
                a,
                Action::TicketAssign
                    | Action::TicketReview
                    | Action::TicketReply
                    | Action::TicketEscalate
                    | Action::TicketResolve
                    | Action::TicketClose
                    | Action::TicketReopen
            )
        })
        || record.capabilities.len() != inv.actions.len()
        || !inv
            .actions
            .iter()
            .all(|a| record.capabilities.iter().any(|name| name == a.as_str()))
    {
        return false;
    }

    // management_ops::handle_capability_accept binds the pre-accept version
    // in the request digest and returns the exact child grant ID in the receipt.
    let prefix = format!("CR-12.capability.accept.v1:{subject}:");
    let digest = Sha256::new()
        .chain_update(b"DEV26_MGMT_IDEM_PAYLOAD_V1\0")
        .chain_update(format!("cap.accept:{tenant}:{source}:1"))
        .finalize();
    let expected = format!("{digest:x}");
    let mut receipts = mgmt.idempotency.iter().filter(|(key, receipt)| {
        key.starts_with(&prefix) && key.len() > prefix.len() && receipt.payload_sha256 == expected
    });
    let Some((_, receipt)) = receipts.next() else {
        return false;
    };
    let Some(id) = receipt.result["id"].as_str() else {
        return false;
    };
    let Some(grant) = auth.grants.get(id) else {
        return false;
    };
    let Some(parent) = auth.grants.get(&inv.parent_grant_id) else {
        return false;
    };
    if receipts.next().is_some()
        || receipt.result
            != serde_json::json!({
                "id":id, "version":1, "state":"ACTIVE", "invitation_version":inv.version,
                "capabilities":record.capabilities, "role_label":"MODERATOR"
            })
        || grant.id != id
        || grant.version != 1
        || grant.status != Status::Active
        || grant.subject_id != subject
        || grant.issuer_subject_id != *owner
        || grant.scope != scope
        || grant.actions != inv.actions
        || grant.delegable
        || grant.parent_grant_id.as_ref() != Some(&inv.parent_grant_id)
        || grant.subject_epoch != member.epoch
        || grant.issuer_epoch != inv.issuer_epoch
        || grant.ownership_epoch != inv.ownership_epoch
        || grant.expires_at.is_some()
        || parent.id != inv.parent_grant_id
        || parent.parent_grant_id.is_some()
        || parent.subject_id != *owner
        || !parent.actions.contains(&Action::CapabilityDelegate)
        || auth.grants.values().any(|g| {
            g.status == Status::Active
                && g.scope.project_id() == tenant
                && g.subject_id == subject
                && g.id != id
        })
    {
        return false;
    }
    grant.actions.iter().all(|&action| {
        policy::authorize_member(auth, subject, member.role, action, &scope, now).is_ok_and(
            |decision| decision.grant_id == id && decision.grant_version == grant.version,
        )
    })
}
