//! Corporate project queue. Personal authors and platform operators cannot
//! supply a staff context. Recheck the candidate on every assignment/replay.
use super::*;
use crate::authority::{
    model::{Action, Role, Scope, Status},
    policy,
};

pub(super) struct Queue<'a> {
    authority: &'a AuthorityState,
    portal: &'a PortalState,
    scope: Scope,
    now: i64,
}

impl<'a> Queue<'a> {
    pub(super) fn new(
        authority: &'a AuthorityState,
        portal: &'a PortalState,
        tenant: &str,
        now: i64,
    ) -> Self {
        Self {
            authority,
            portal,
            scope: Scope::Project {
                project_id: tenant.to_owned(),
            },
            now,
        }
    }

    fn allows(&self, subject: &str, actions: &[Action]) -> bool {
        let tenant = self.scope.project_id();
        let Some(member) = self.authority.membership(tenant, subject) else {
            return false;
        };
        member.status == Status::Active
            && matches!(member.role, Role::Owner | Role::Admin | Role::Moderator)
            && !self.portal.is_op_actor(subject)
            && [
                PortalCapability::PortalSupportRead,
                PortalCapability::PortalSupportTeam,
            ]
            .into_iter()
            .all(|cap| {
                authz::has_portal_capability(
                    self.authority,
                    self.portal,
                    tenant,
                    subject,
                    cap,
                    self.now,
                )
            })
            && actions.iter().all(|&action| {
                policy::authorize_member(
                    self.authority,
                    subject,
                    member.role,
                    action,
                    &self.scope,
                    self.now,
                )
                .is_ok()
            })
    }

    pub(super) fn can_read(&self, subject: &str) -> bool {
        self.allows(subject, &[Action::TicketRead])
    }

    pub(super) fn can_review(&self, subject: &str, ticket: &SupportTicketRecord) -> bool {
        ticket.author_subject_id != subject && ticket.assignee_id.as_deref() == Some(subject)
            && self.portal.has_capability(self.scope.project_id(), subject, PortalCapability::PortalSupportAppeal)
            && self.allows(subject, &[Action::TicketRead, Action::TicketReview, Action::AppealReview])
    }

    pub(super) fn can_close(&self, subject: &str, ticket: &SupportTicketRecord) -> bool {
        ticket.author_subject_id != subject
            && self.allows(subject, &[Action::TicketRead, Action::TicketResolve, Action::TicketClose])
            && (ticket.assignee_id.as_deref() == Some(subject) || self.can_assign(subject))
    }

    pub(super) fn can_reopen(&self, subject: &str) -> bool {
        self.allows(subject, &[Action::TicketRead, Action::TicketAssign,
            Action::TicketResolve, Action::TicketReopen])
    }

    pub(super) fn can_reply(&self, subject: &str, internal: bool) -> bool {
        self.allows(subject, &[Action::TicketRead, Action::TicketReply])
            && (!internal || self.allows(subject, &[Action::TicketResolve]))
    }

    pub(super) fn can_escalate(&self, subject: &str, ticket: &SupportTicketRecord) -> bool {
        self.allows(subject, &[Action::TicketRead, Action::TicketEscalate])
            && (ticket.assignee_id.as_deref() == Some(subject)
                || self.allows(subject, &[Action::TicketAssign, Action::TicketResolve]))
    }

    pub(super) fn can_assign(&self, subject: &str) -> bool {
        self.allows(subject, &[Action::TicketRead, Action::TicketAssign])
    }

    pub(super) fn eligible(&self, subject: &str) -> bool {
        self.allows(
            subject,
            &[
                Action::TicketRead,
                Action::TicketReview,
                Action::TicketReply,
            ],
        )
    }

    pub(super) fn candidates(&self, actor: &str) -> Result<BTreeSet<&str>, PortalError> {
        if !self.can_read(actor) {
            return Err(PortalError::forbidden("PROJECT_QUEUE_REQUIRED"));
        }
        if !self.can_assign(actor) {
            return Ok(BTreeSet::new());
        }
        Ok(self
            .authority
            .memberships
            .values()
            .filter(|m| m.project_id == self.scope.project_id() && self.eligible(&m.subject_id))
            .map(|m| m.subject_id.as_str())
            .collect())
    }
}
