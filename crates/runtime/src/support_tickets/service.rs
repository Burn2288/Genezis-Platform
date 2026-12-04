//! Closed isolated facade. Domain operations remain exclusively in S1/S2/S3.
use super::{
    create::CreateRequest,
    lifecycle::MutationRequest,
    messages::ReplyRequest,
    read::{self, View},
};
use serde::Deserialize;
use serde_json::Value;
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Request {
    Support { command: Command },
}
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Command {
    Create {
        input: CreateRequest,
    },
    Mutate {
        input: MutationRequest,
    },
    Availability {
        community_id: String,
    },
    Reply {
        input: ReplyRequest,
    },
    List {
        view: View,
        #[serde(default)]
        queue_id: Option<String>,
        #[serde(default)]
        after_id: Option<String>,
        #[serde(default = "page_default")]
        limit: usize,
    },
    Read {
        ticket_id: String,
        view: View,
    },
    Messages {
        ticket_id: String,
        view: View,
        #[serde(default)]
        after_version: u64,
        #[serde(default = "message_default")]
        limit: usize,
    },
    History {
        ticket_id: String,
        view: View,
        #[serde(default)]
        after_version: u64,
        #[serde(default = "page_default")]
        limit: usize,
    },
    Assignees {
        ticket_id: String,
        #[serde(default)]
        after_id: Option<String>,
        #[serde(default = "page_default")]
        limit: usize,
    },
}
fn page_default() -> usize {
    5
}
fn message_default() -> usize {
    1
}
fn page(limit: usize, max: usize) -> crate::mfa::shared::MfaResult<()> {
    if (1..=max).contains(&limit) {
        Ok(())
    } else {
        Err(crate::mfa::shared::MfaError::InvalidInput)
    }
}
pub(crate) struct Outcome {
    pub(crate) detail: Value,
    pub(crate) mutated: bool,
}

use super::{
    model::TicketKind,
    policy,
    shared::{COMMUNITY, SupportProviders},
};
use crate::{
    identity::store::IdentityUnitOfWork,
    mfa::{
        shared::{MfaError, MfaResult, VerifiedActor},
        store::LockedMfa,
    },
};
use serde_json::json;
fn d<T, E>(v: Result<T, E>) -> MfaResult<T> {
    v.map_err(|_| MfaError::Denied)
}
pub(crate) async fn apply(
    uow: &mut IdentityUnitOfWork,
    actor: &VerifiedActor,
    providers: &SupportProviders,
    locked: &mut LockedMfa,
    request: Request,
) -> MfaResult<Outcome> {
    let clock = uow
        .db_utc()
        .await
        .map_err(|_| MfaError::StorageUnavailable)?;
    if !actor.matches_uow(uow) || !locked.matches_uow(uow) {
        return Err(MfaError::Denied);
    }
    let Request::Support { command } = request;
    let community = match &command {
        Command::Create { input } => input.community_id.as_str(),
        Command::Availability { community_id } => community_id.as_str(),
        _ => COMMUNITY,
    };
    let context = d(policy::current(
        &locked.state.authority,
        actor,
        uow,
        providers,
        community,
        &clock,
    ))?;
    match command {
        Command::Create { input } => {
            // The finite own-measure fixture confirms tenant/community only.
            // Never project client-selected resource onto this trusted basis.
            if input.kind == TicketKind::Appeal && input.topic_resource_id.is_some() {
                return Err(MfaError::Denied);
            }
            let mutation = super::create::create(
                &mut locked.state.support,
                &context,
                providers,
                actor,
                uow,
                input,
                &clock,
            )?;
            Ok(Outcome {
                mutated: !mutation.replayed,
                detail: json!({"mutation":mutation}),
            })
        }
        Command::Mutate { input } => {
            let mutation = super::lifecycle::apply(
                &mut locked.state.support,
                &context,
                actor,
                uow,
                input,
                &clock,
            )?;
            Ok(Outcome {
                mutated: !mutation.replayed,
                detail: json!({"mutation":mutation}),
            })
        }
        Command::Reply { input } => {
            let mutation =
                super::messages::reply(&mut locked.state.support, &context, &input, uow, &clock)?;
            Ok(Outcome {
                mutated: !mutation.replayed,
                detail: json!({"mutation":mutation}),
            })
        }
        Command::List {
            view,
            queue_id,
            after_id,
            limit,
        } => {
            page(limit, 5)?;
            let tickets = read::list_tickets(
                &locked.state.support,
                &context,
                view,
                queue_id.as_deref(),
                after_id.as_deref(),
                limit,
                uow,
                &clock,
            )?;
            Ok(Outcome {
                mutated: false,
                detail: json!({"tickets":tickets}),
            })
        }
        Command::Read { ticket_id, view } => {
            let ticket = read::read_ticket(
                &locked.state.support,
                &context,
                &ticket_id,
                view,
                uow,
                &clock,
            )?;
            Ok(Outcome {
                mutated: false,
                detail: json!({"ticket":ticket}),
            })
        }
        Command::Messages {
            ticket_id,
            view,
            after_version,
            limit,
        } => {
            page(limit, 1)?;
            let messages = read::list_messages(
                &locked.state.support,
                &context,
                &ticket_id,
                view,
                after_version,
                limit,
                uow,
                &clock,
            )?;
            Ok(Outcome {
                mutated: false,
                detail: json!({"messages":messages}),
            })
        }
        Command::History {
            ticket_id,
            view,
            after_version,
            limit,
        } => {
            page(limit, 5)?;
            let history = read::list_history(
                &locked.state.support,
                &context,
                &ticket_id,
                view,
                after_version,
                limit,
                uow,
                &clock,
            )?;
            Ok(Outcome {
                mutated: false,
                detail: json!({"history":history}),
            })
        }
        Command::Assignees {
            ticket_id,
            after_id,
            limit,
        } => {
            page(limit, 5)?;
            let assignees = read::list_assignees(
                &locked.state.support,
                &context,
                &ticket_id,
                after_id.as_deref(),
                limit,
                uow,
                &clock,
            )?;
            Ok(Outcome {
                mutated: false,
                detail: json!({"assignees":assignees}),
            })
        }
        Command::Availability { community_id: _ } => {
            d(context.require_action(
                crate::authority::model::Action::SupportAvailability,
                &context.project_scope(),
                uow,
                &clock,
            ))?;
            let staff =
                providers.staff_profile_verified() && d(context.has_available_staff(uow, &clock))?;
            let availability =
                super::availability::project(providers.display_clock(clock.value()), staff);
            Ok(Outcome {
                mutated: false,
                detail: json!({"availability":availability}),
            })
        }
    }
}
