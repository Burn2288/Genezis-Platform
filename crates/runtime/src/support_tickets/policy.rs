//! DEV20 S2 current ticket policy; existing DEV12 PDP remains the ONLY engine.
//! Exact Action variants published in authority/model.rs: TicketSelf, TicketRead,
//! TicketAssign,TicketReview,TicketReply,TicketEscalate,TicketResolve,TicketClose,
//! TicketReopen,AppealReview,SupportAvailability. Wire names are catalog strings;
//! ordinary ticket assurance SESSION (all new requires_step_up/approval=false).
//! Existing serialized grants DO NOT grow. S4 must include explicit ticket
//! actions in the NEW genuine FIRST_OWNER root producer, then use accepted
//! protected invite/accept/grant for actual staff child grants. Role defaults EMPTY.
//! Proposed actual-model API: current(state,authority,actor,uow,community,clock)
//! -> CurrentContext; OWN actual author + ticket.read, QUEUE actual current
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
}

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
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PolicyError {
    NotFound,
    Conflict,
    InvalidInput,
}
impl std::fmt::Display for PolicyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "TICKET_POLICY:{self:?}")
    }
}
impl std::error::Error for PolicyError {}
type Result<T> = std::result::Result<T, PolicyError>;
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
