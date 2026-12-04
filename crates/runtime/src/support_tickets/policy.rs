//! Actual context API: current(authority,actor,uow,SupportProviders,community,DBclock).
//! S1/S3/S4 use context methods require_action, ticket_scope, own_ticket,
//! queue_ticket, assignee_eligible, assignee_or_supervisor, require_supervisor.
//! guard_mutation(ticket,&lifecycle::Mutation,uow,clock) supplies the COMPLETE
//! current permission map for S3, including BOTH review+appeal.review. No states
//! change here; S3 invokes this before S1 store::mutate/replay.
//! Assignee eligibility is Read+Review+Reply from actual staff grants, not a UID
//! allow. list_assignees requires requester Assign. Availability uses
//! staff_available with SupportAvailability, without disclosing staff IDs.
//! DEV20 S2 current ticket policy; existing DEV12 PDP remains the ONLY engine.
//! Exact Action variants published in authority/model.rs: TicketSelf, TicketRead,
//! TicketAssign,TicketReview,TicketReply,TicketEscalate,TicketResolve,TicketClose,
//! TicketReopen,AppealReview,SupportAvailability. Wire names are catalog strings;
//! ordinary ticket assurance SESSION (all new requires_step_up/approval=false).
//! Existing serialized grants DO NOT grow. S4 must include explicit ticket
//! actions in the NEW genuine FIRST_OWNER root producer, then use accepted
//! protected invite/accept/grant for actual staff child grants. Role defaults EMPTY.
//! OWN actual author + ticket.read; QUEUE actual current
//! Owner/Admin/Moderator membership + current scoped ticket.read + configured
//! queue. STAFF_ONLY needs BOTH ticket.reply and ticket.resolve, never role alone.
//! Lifecycle S3 uses the same require_action/author/assignee/supervisor guards;
//! no transitions, author-ID factory, forged is_staff or content logging here.
use crate::{
    authority::model::AuthorityState, identity::store::UowBinding, mfa::shared::VerifiedActor,
};
/// Noncloneable/nonserde; only policy::current may create from actual current
/// Session/PDP and server-configured community. Always recheck same UOW/current
/// grant lineage for reads/mutations/replays; stored ticket data is not authority.
pub(crate) struct CurrentContext<'a> {
    authority: &'a AuthorityState,
    actor: &'a VerifiedActor,
    tenant_id: String,
    community_id: String,
    binding: UowBinding,
    queues: [super::model::Queue; 2],
}

pub(crate) use crate::mfa::shared::MfaError as PolicyError;
use crate::{
    authority::{
        model::{Action, ProjectStatus, Role, Scope, Status},
        policy as authority_policy,
    },
    identity::{
        session::{SessionPurpose, SessionScopeKind},
        store::{DbUtc, IdentityUnitOfWork},
    },
};
type Result<T> = crate::mfa::shared::MfaResult<T>;
impl CurrentContext<'_> {
    pub(crate) fn subject_id(&self) -> &str {
        self.actor.subject_id()
    }
    pub(crate) fn tenant_id(&self) -> &str {
        &self.tenant_id
    }
    pub(crate) fn community_id(&self) -> &str {
        &self.community_id
    }
    pub(crate) fn ensure_current(&self, uow: &IdentityUnitOfWork, clock: &DbUtc) -> Result<()> {
        if !uow.matches_binding(&self.binding)
            || !uow.matches_binding(clock.binding())
            || !self.actor.matches_uow(uow)
            || self.actor.ensure_current(clock.value()).is_err()
            || self.actor.purpose() != SessionPurpose::Standard
            || self.actor.scope_kind() != SessionScopeKind::Tenant
            || self.actor.tenant_id() != Some(self.tenant_id())
        {
            return Err(PolicyError::NotFound);
        }
        let project = self
            .authority
            .projects
            .get(self.tenant_id())
            .ok_or(PolicyError::NotFound)?;
        let member = self
            .authority
            .membership(self.tenant_id(), self.subject_id())
            .ok_or(PolicyError::NotFound)?;
        if project.status != ProjectStatus::Active || member.status != Status::Active {
            return Err(PolicyError::NotFound);
        }
        Ok(())
    }
    pub(crate) fn require_action(
        &self,
        action: Action,
        scope: &Scope,
        uow: &IdentityUnitOfWork,
        clock: &DbUtc,
    ) -> Result<()> {
        self.ensure_current(uow, clock)?;
        if scope.project_id() != self.tenant_id() {
            return Err(PolicyError::NotFound);
        }
        authority_policy::authorize(
            self.authority,
            self.actor,
            uow,
            action,
            scope,
            clock.value(),
        )
        .map_err(|_| PolicyError::NotFound)?;
        Ok(())
    }
    pub(crate) fn require_staff_action(
        &self,
        action: Action,
        scope: &Scope,
        uow: &IdentityUnitOfWork,
        clock: &DbUtc,
    ) -> Result<()> {
        self.require_action(action, scope, uow, clock)?;
        let member = self
            .authority
            .membership(self.tenant_id(), self.subject_id())
            .ok_or(PolicyError::NotFound)?;
        if !matches!(member.role, Role::Owner | Role::Admin | Role::Moderator) {
            return Err(PolicyError::NotFound);
        }
        Ok(())
    }
    /// A supervisor has actual current queue management AND resolution grants;
    /// role name or ticket assignment alone never creates supervisory rights.
    pub(crate) fn require_supervisor(
        &self,
        scope: &Scope,
        uow: &IdentityUnitOfWork,
        clock: &DbUtc,
    ) -> Result<()> {
        self.require_staff_action(Action::TicketAssign, scope, uow, clock)?;
        self.require_staff_action(Action::TicketResolve, scope, uow, clock)
    }
    pub(crate) fn author_action(
        &self,
        author: &str,
        action: Action,
        scope: &Scope,
        uow: &IdentityUnitOfWork,
        clock: &DbUtc,
    ) -> Result<()> {
        if author != self.subject_id() {
            return Err(PolicyError::NotFound);
        }
        self.require_action(action, scope, uow, clock)
    }
    /// S3 invokes with actual STORED assignee, NEVER a caller actor/role flag.
    pub(crate) fn assignee_or_supervisor(
        &self,
        assignee: Option<&str>,
        action: Action,
        scope: &Scope,
        uow: &IdentityUnitOfWork,
        clock: &DbUtc,
    ) -> Result<()> {
        self.require_staff_action(action, scope, uow, clock)?;
        if assignee == Some(self.subject_id()) {
            Ok(())
        } else {
            self.require_supervisor(scope, uow, clock)
        }
    }
    pub(crate) fn staff_only(
        &self,
        scope: &Scope,
        uow: &IdentityUnitOfWork,
        clock: &DbUtc,
    ) -> Result<()> {
        self.require_staff_action(Action::TicketReply, scope, uow, clock)?;
        self.require_staff_action(Action::TicketResolve, scope, uow, clock)
    }
}

use super::model::{Queue, QueueKind, Ticket};
impl<'a> CurrentContext<'a> {
    pub(crate) fn actor(&self) -> &VerifiedActor {
        self.actor
    }
    pub(crate) fn project_scope(&self) -> Scope {
        Scope::Project {
            project_id: self.tenant_id.clone(),
        }
    }
    pub(crate) fn queue(
        &self,
        id: &str,
        uow: &IdentityUnitOfWork,
        clock: &DbUtc,
    ) -> Result<&Queue> {
        self.ensure_current(uow, clock)?;
        self.queues
            .iter()
            .find(|queue| {
                queue.id == id
                    && queue.enabled
                    && queue.tenant_id == self.tenant_id
                    && queue.community_id == self.community_id
            })
            .ok_or(PolicyError::NotFound)
    }
    pub(crate) fn ticket_scope(
        &self,
        ticket: &Ticket,
        uow: &IdentityUnitOfWork,
        clock: &DbUtc,
    ) -> Result<Scope> {
        self.ensure_current(uow, clock)?;
        if ticket.tenant_id != self.tenant_id || ticket.community_id != self.community_id {
            return Err(PolicyError::NotFound);
        }
        self.queue(&ticket.queue_id, uow, clock)?;
        Ok(match &ticket.topic_resource_id {
            Some(resource) => Scope::Resource {
                project_id: self.tenant_id.clone(),
                resource_id: resource.clone(),
            },
            None => self.project_scope(),
        })
    }
    pub(crate) fn own_ticket(
        &self,
        ticket: &Ticket,
        uow: &IdentityUnitOfWork,
        clock: &DbUtc,
    ) -> Result<()> {
        let scope = self.ticket_scope(ticket, uow, clock)?;
        self.author_action(&ticket.author_id, Action::TicketRead, &scope, uow, clock)
    }
    pub(crate) fn queue_ticket(
        &self,
        ticket: &Ticket,
        uow: &IdentityUnitOfWork,
        clock: &DbUtc,
    ) -> Result<()> {
        let scope = self.ticket_scope(ticket, uow, clock)?;
        self.require_staff_action(Action::TicketRead, &scope, uow, clock)
    }
    /// Target candidate eligibility uses real CURRENT membership and the SAME
    /// DEV12 grant-chain PDP, without manufacturing an actor from a target ID.
    pub(crate) fn assignee_eligible(
        &self,
        queue_id: &str,
        subject: &str,
        scope: &Scope,
        uow: &IdentityUnitOfWork,
        clock: &DbUtc,
    ) -> Result<()> {
        self.queue(queue_id, uow, clock)?;
        self.require_staff_action(Action::TicketAssign, scope, uow, clock)?;
        self.candidate_current(queue_id, subject, scope, uow, clock)
    }
    fn candidate_current(
        &self,
        queue_id: &str,
        subject: &str,
        scope: &Scope,
        uow: &IdentityUnitOfWork,
        clock: &DbUtc,
    ) -> Result<()> {
        self.queue(queue_id, uow, clock)?;
        let member = self
            .authority
            .membership(self.tenant_id(), subject)
            .ok_or(PolicyError::NotFound)?;
        if member.status != Status::Active
            || !matches!(member.role, Role::Owner | Role::Admin | Role::Moderator)
        {
            return Err(PolicyError::NotFound);
        }
        for action in [
            Action::TicketRead,
            Action::TicketReview,
            Action::TicketReply,
        ] {
            authority_policy::authorize_member(
                self.authority,
                subject,
                member.role,
                action,
                scope,
                clock.value().timestamp(),
            )
            .map_err(|_| PolicyError::NotFound)?;
        }
        Ok(())
    }
    pub(crate) fn candidate_ids(
        &self,
        queue_id: &str,
        scope: &Scope,
        uow: &IdentityUnitOfWork,
        clock: &DbUtc,
    ) -> Result<Vec<String>> {
        self.queue(queue_id, uow, clock)?;
        self.require_staff_action(Action::TicketAssign, scope, uow, clock)?;
        Ok(self
            .authority
            .memberships
            .values()
            .filter(|member| {
                member.project_id == self.tenant_id
                    && self
                        .assignee_eligible(queue_id, &member.subject_id, scope, uow, clock)
                        .is_ok()
            })
            .map(|member| member.subject_id.clone())
            .collect())
    }
    /// Availability is a support display, not an assignee-ID disclosure. An
    /// ordinary authorized applicant does NOT need ticket.assign to read hours.
    pub(crate) fn staff_available(&self, uow: &IdentityUnitOfWork, clock: &DbUtc) -> Result<bool> {
        let scope = self.project_scope();
        self.require_action(Action::SupportAvailability, &scope, uow, clock)?;
        let queue = &self.queues[0].id;
        Ok(self.authority.memberships.values().any(|member| {
            member.project_id == self.tenant_id
                && self
                    .candidate_current(queue, &member.subject_id, &scope, uow, clock)
                    .is_ok()
        }))
    }
}
/// Configured community/queues are supplied ONLY by S4's closed immutable server
/// provider, never request JSON. It binds them to the genuine current tenant.
#[cfg(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
pub(crate) fn current<'a>(
    authority: &'a AuthorityState,
    actor: &'a VerifiedActor,
    uow: &IdentityUnitOfWork,
    providers: &super::shared::SupportProviders,
    community_id: &str,
    clock: &DbUtc,
) -> Result<CurrentContext<'a>> {
    let tenant_id = actor.tenant_id().ok_or(PolicyError::NotFound)?.to_owned();
    use super::shared::{ESCALATED, GENERAL};
    let queues = [
        Queue {
            id: GENERAL.into(),
            tenant_id: tenant_id.clone(),
            community_id: community_id.into(),
            kind: QueueKind::General,
            enabled: true,
        },
        Queue {
            id: ESCALATED.into(),
            tenant_id: tenant_id.clone(),
            community_id: community_id.into(),
            kind: QueueKind::Escalated,
            enabled: true,
        },
    ];
    let value = CurrentContext {
        authority,
        actor,
        tenant_id,
        community_id: community_id.into(),
        binding: uow.binding(),
        queues,
    };
    value.ensure_current(uow, clock)?;
    if !providers.community_matches(community_id)
        || !providers.queue_matches(GENERAL)
        || !providers.queue_matches(ESCALATED)
    {
        return Err(PolicyError::NotFound);
    }
    Ok(value)
}

impl CurrentContext<'_> {
    /// S3 calls BEFORE S1 store::mutate, including exact receipt replays. Only
    /// current authorization/queue eligibility lives here; state transitions,
    /// expected_version/history/idempotency and the7-day window remain S3/S1.
    pub(crate) fn guard_mutation(
        &self,
        ticket: &Ticket,
        mutation: &super::lifecycle::Mutation,
        uow: &IdentityUnitOfWork,
        clock: &DbUtc,
    ) -> Result<()> {
        use super::lifecycle::Mutation;
        let scope = self.ticket_scope(ticket, uow, clock)?;
        if matches!(mutation, Mutation::Reopen { .. }) && ticket.author_id == self.subject_id() {
            self.own_ticket(ticket, uow, clock)?;
            return self.author_action(&ticket.author_id, Action::TicketReopen, &scope, uow, clock);
        }
        self.queue_ticket(ticket, uow, clock)?;
        match mutation {
            Mutation::Assign { assignee_id, .. } => {
                self.assignee_eligible(&ticket.queue_id, assignee_id, &scope, uow, clock)
            }
            Mutation::StartReview => self.assignee_or_supervisor(
                ticket.assignee_id.as_deref(),
                Action::TicketReview,
                &scope,
                uow,
                clock,
            ),
            Mutation::Escalate {
                target_queue_id, ..
            } => {
                self.queue(target_queue_id, uow, clock)?;
                self.assignee_or_supervisor(
                    ticket.assignee_id.as_deref(),
                    Action::TicketEscalate,
                    &scope,
                    uow,
                    clock,
                )
            }
            Mutation::AppealReview { .. } => {
                self.assignee_or_supervisor(
                    ticket.assignee_id.as_deref(),
                    Action::TicketReview,
                    &scope,
                    uow,
                    clock,
                )?;
                self.require_staff_action(Action::AppealReview, &scope, uow, clock)
            }
            Mutation::Resolve { .. } => self.assignee_or_supervisor(
                ticket.assignee_id.as_deref(),
                Action::TicketResolve,
                &scope,
                uow,
                clock,
            ),
            Mutation::Close => self.assignee_or_supervisor(
                ticket.assignee_id.as_deref(),
                Action::TicketClose,
                &scope,
                uow,
                clock,
            ),
            Mutation::Reopen { .. } => {
                self.require_staff_action(Action::TicketReopen, &scope, uow, clock)?;
                self.require_supervisor(&scope, uow, clock)
            }
        }
    }
}
