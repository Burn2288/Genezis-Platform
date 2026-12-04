//! Create uses actual current S2 policy and server-installed S4 providers. It
//! stages ticket + first PUBLIC message + OPEN + local event/receipt atomically;
//! S4 still MUST commit existing audit/receipt/UOW before returning success.
use super::{
    model::*,
    policy::CurrentContext,
    shared::{GENERAL, SupportProviders},
    store,
};
use crate::{
    authority::model::{Action, Scope},
    identity::store::{DbUtc, IdentityUnitOfWork},
    mfa::shared::{MfaError, MfaResult, VerifiedActor},
};
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CreateRequest {
    pub(crate) community_id: String,
    pub(crate) kind: TicketKind,
    pub(crate) body: PlainText,
    #[serde(
        default,
        deserialize_with = "optional_id",
        skip_serializing_if = "Option::is_none"
    )]
    pub(crate) restriction_id: Option<String>,
    #[serde(
        default,
        deserialize_with = "optional_id",
        skip_serializing_if = "Option::is_none"
    )]
    pub(crate) topic_resource_id: Option<String>,
    pub(crate) expected_version: u64,
    pub(crate) idempotency_key: String,
}
fn optional_id<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    String::deserialize(d).map(Some)
}
impl CreateRequest {
    pub(crate) fn validate(&self) -> MfaResult<()> {
        store::validate_id(&self.community_id)?;
        store::validate_id(&self.idempotency_key)?;
        if self.expected_version != 1
            || (self.kind == TicketKind::Appeal) != self.restriction_id.is_some()
        {
            return Err(MfaError::InvalidInput);
        }
        if let Some(id) = &self.restriction_id {
            store::validate_id(id)?;
        }
        if let Some(id) = &self.topic_resource_id {
            store::validate_id(id)?;
        }
        Ok(())
    }
}
#[allow(clippy::too_many_arguments)]
pub(crate) fn create(
    state: &mut SupportState,
    context: &CurrentContext<'_>,
    providers: &SupportProviders,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    request: CreateRequest,
    clock: &DbUtc,
) -> MfaResult<MutationOutcome> {
    request.validate()?;
    if context.subject_id() != actor.subject_id()
        || actor.tenant_id() != Some(context.tenant_id())
        || request.community_id != context.community_id()
        || !providers.community_matches(&request.community_id)
        || !providers.queue_matches(GENERAL)
    {
        return Err(MfaError::Denied);
    }
    let scope = match &request.topic_resource_id {
        Some(resource) => Scope::Resource {
            project_id: context.tenant_id().into(),
            resource_id: resource.clone(),
        },
        None => Scope::Project {
            project_id: context.tenant_id().into(),
        },
    };
    context
        .require_action(Action::TicketSelf, &scope, uow, clock)
        .map_err(|_| MfaError::Denied)?;
    let now = clock.value().timestamp();
    let basis = match &request.restriction_id {
        None => None,
        Some(selected) => {
            // Fixed server roster proof identifies the actual TARGET, never an
            // Outbox issuer relabelled as a restriction subject. No caller Basis.
            let own = providers
                .own_measure_id(context.subject_id())
                .ok_or(MfaError::Denied)?;
            if selected != own {
                return Err(MfaError::Denied);
            }
            Some(Basis {
                restriction_id: own.into(),
                version: 1,
                tenant_id: context.tenant_id().into(),
                community_id: context.community_id().into(),
                resource_id: request.topic_resource_id.clone(),
                subject_id: context.subject_id().into(),
                source: BasisSource::SyntheticOwnMeasure,
                external_state: ExternalMeasureState::Unknown,
                observed_at: now,
            })
        }
    };
    let digest = store::digest(&request)?;
    store::mutate(
        state,
        actor,
        uow,
        clock,
        SupportCommand::Create,
        &request.idempotency_key,
        &digest,
        |candidate| {
            let ticket_id = store::fresh_id("ticket")?;
            let message_id = store::fresh_id("message")?;
            if candidate.tickets.contains_key(&ticket_id)
                || candidate.messages.contains_key(&message_id)
            {
                return Err(MfaError::Conflict);
            }
            let message = Message {
                id: message_id.clone(),
                ticket_id: ticket_id.clone(),
                author_id: context.subject_id().into(),
                visibility: Visibility::Public,
                body: request.body.clone(),
                created_at: now,
                ticket_version: 1,
            };
            let ticket = Ticket {
                id: ticket_id.clone(),
                tenant_id: context.tenant_id().into(),
                community_id: context.community_id().into(),
                topic_resource_id: request.topic_resource_id.clone(),
                author_id: context.subject_id().into(),
                kind: request.kind,
                state: TicketState::Open,
                version: 1,
                queue_id: GENERAL.into(),
                assignee_id: None,
                basis,
                review: None,
                resolution: None,
                resolved_at: None,
                closed_at: None,
                message_ids: vec![message_id.clone()],
                history: Vec::new(),
                created_at: now,
                updated_at: now,
            };
            candidate.messages.insert(message_id.clone(), message);
            candidate.tickets.insert(ticket_id.clone(), ticket);
            Ok(store::Change {
                ticket_id,
                message_id: Some(message_id),
                reason_code: None,
            })
        },
    )
}
