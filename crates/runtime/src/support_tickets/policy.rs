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
