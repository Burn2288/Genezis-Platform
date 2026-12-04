//! BYOB gateway over actual current Session, Registry, Dispatcher and MFA UOW.
use super::{
    dispatcher::{DispatchError, DispatchRequest, DispatchResponse, Dispatcher},
    execution::{self, ExecutionError, ExecutionErrorKind, ExecutionPorts},
    identity_session::{SessionCurrentContext, SessionGateway},
    mfa::{PeerSession, SyntheticRoster},
    policy::PolicySource,
    project_team::Nominations,
    registry::{RegistryCandidate, RegistryError},
};
use crate::{
    byob::{
        custody::{FixtureBot, PrivateCustody, SyntheticProvider, SyntheticToken},
        resources::{
            BotRights,
            synthetic::{SyntheticResource, SyntheticResourceProvider},
        },
    },
    identity::{
        audience::{BoundBootstrapSubject, ServerVerifiedSubject, TrustedSessionIngress},
        session::{CookiePurpose, PreparedSessionMac, PrivateCookieFrame, SessionPurpose},
        store::{CookiePreflight, IdentityUnitOfWork},
    },
    mfa::{shared::VerifiedActor, step_up::ActorBinding},
    postgres::PostgresConnection,
    secret_resolver::SecretResolver,
};
use std::{path::Path, sync::Arc};
pub const COMMAND: &str = "dev14.fixture.byob.execute.v1";
pub const INTAKE_COMMAND: &str = "dev14.fixture.byob.intake.v1";
pub struct ByobHarness {
    dispatcher: Dispatcher,
    roster: SyntheticRoster,
    nominations: Arc<Nominations>,
    adapters: Arc<Adapters>,
}
pub(crate) struct Adapters {
    pub(crate) custody: PrivateCustody,
    pub(crate) provider: SyntheticProvider,
    pub(crate) resources: SyntheticResourceProvider,
}
pub(crate) struct ByobPorts {
    pub(crate) uow: IdentityUnitOfWork,
    pub(crate) actor: VerifiedActor,
    pub(crate) step_actor: ActorBinding,
    pub(crate) peer: Option<VerifiedActor>,
    pub(crate) roster: SyntheticRoster,
    pub(crate) nominations: Arc<Nominations>,
    pub(crate) adapters: Arc<Adapters>,
    pub(crate) context: Arc<SessionCurrentContext>,
}
pub(crate) struct PrivateIntakePorts {
    common: ByobPorts,
    token: SyntheticToken,
}
impl ByobHarness {
    pub fn fixture(
        sources: Vec<Arc<BoundBootstrapSubject>>,
        root: &Path,
    ) -> Result<Self, RegistryError> {
        let roster = super::project_team::ProjectTeamHarness::new(sources.clone())?.roster();
        let actors = sources
            .iter()
            .enumerate()
            .map(|(i, s)| {
                (
                    s.reserved_identity_id().to_owned(),
                    format!("dev14.provider.actor.{i}"),
                )
            })
            .collect();
        let resources = [
            ("dev14.resource.a", "-140001", 0),
            ("dev14.resource.extra", "-140002", 0),
            ("dev14.resource.b", "-140003", 1),
        ]
        .into_iter()
        .map(|(id, chat, slot)| SyntheticResource {
            resource_id: id.into(),
            provider_chat_id: chat.into(),
            bot_id: "900001".into(),
            controller_provider_actor_id: format!("dev14.provider.actor.{slot}"),
            rights: BotRights {
                is_administrator: true,
                can_invite_users: true,
                can_restrict_members: true,
                can_delete_messages: true,
                can_post_messages: false,
            },
        })
        .collect();
        let invalid = || RegistryError::InvalidDescriptor;
        let adapters = Arc::new(Adapters {
            custody: PrivateCustody::open(root).map_err(|_| invalid())?,
            provider: SyntheticProvider::fixture().map_err(|_| invalid())?,
            resources: SyntheticResourceProvider::new(actors, resources).map_err(|_| invalid())?,
        });
        let regs = vec![
            execution::byob_registration().map_err(|_| invalid())?,
            execution::byob_intake_registration().map_err(|_| invalid())?,
        ];
        let snapshot =
            RegistryCandidate::build(regs)?.into_snapshot("1".parse().expect("constant"));
        Ok(Self {
            dispatcher: Dispatcher::from_snapshot(Arc::new(snapshot)),
            roster,
            nominations: Arc::new(
                sources
                    .into_iter()
                    .map(|s| (s.reserved_identity_id().to_owned(), s))
                    .collect(),
            ),
            adapters,
        })
    }
    pub fn fixture_input(&self, bot: FixtureBot) -> SyntheticToken {
        self.adapters.provider.fixture_input(bot)
    }
    pub async fn dispatch(
        &self,
        request: DispatchRequest,
        subject: ServerVerifiedSubject,
        ingress: TrustedSessionIngress,
        cookie_name: &str,
        cookie_value: &str,
        connection: PostgresConnection,
        resolver: SecretResolver,
        peer: Option<PeerSession>,
        deadline: tokio::time::Instant,
    ) -> Result<DispatchResponse, DispatchError> {
        self.route(
            request,
            subject,
            ingress,
            cookie_name,
            cookie_value,
            connection,
            resolver,
            peer,
            None,
            deadline,
        )
        .await
    }
    pub async fn dispatch_intake(
        &self,
        request: DispatchRequest,
        subject: ServerVerifiedSubject,
        ingress: TrustedSessionIngress,
        cookie_name: &str,
        cookie_value: &str,
        connection: PostgresConnection,
        resolver: SecretResolver,
        peer: Option<PeerSession>,
        token: SyntheticToken,
        deadline: tokio::time::Instant,
    ) -> Result<DispatchResponse, DispatchError> {
        self.route(
            request,
            subject,
            ingress,
            cookie_name,
            cookie_value,
            connection,
            resolver,
            peer,
            Some(token),
            deadline,
        )
        .await
    }
    async fn route(
        &self,
        request: DispatchRequest,
        subject: ServerVerifiedSubject,
        ingress: TrustedSessionIngress,
        cookie_name: &str,
        cookie_value: &str,
        connection: PostgresConnection,
        mut resolver: SecretResolver,
        peer: Option<PeerSession>,
        token: Option<SyntheticToken>,
        deadline: tokio::time::Instant,
    ) -> Result<DispatchResponse, DispatchError> {
        let prepared = self.dispatcher.prepare(request)?;
        if prepared.command_id()
            != if token.is_some() {
                INTAKE_COMMAND
            } else {
                COMMAND
            }
        {
            return Err(prepared.refuse_policy());
        }
        let ingress = Arc::new(ingress);
        let preflight =
            CookiePreflight::from_ingress(&ingress).map_err(|_| prepared.refuse_policy())?;
        if cookie_name != preflight.access_name() {
            return Err(prepared.refuse_policy());
        }
        let frame = PrivateCookieFrame::decode(cookie_value, CookiePurpose::Access)
            .map_err(|_| prepared.refuse_policy())?;
        let service = PreparedSessionMac::prepare(preflight, &mut resolver)
            .map_err(|_| prepared.refuse_policy())?;
        let mut uow = IdentityUnitOfWork::begin_isolated(connection, deadline)
            .await
            .map_err(|e| prepared.refuse_transaction(e))?;
        let sources = uow
            .lock_identity_sources(&subject)
            .await
            .map_err(|e| prepared.refuse_transaction(e))?;
        let session = uow
            .lock_session(frame.session_id().as_str())
            .await
            .map_err(|e| prepared.refuse_transaction(e))?
            .ok_or_else(|| prepared.refuse_policy())?;
        let clock = uow
            .db_utc()
            .await
            .map_err(|e| prepared.refuse_transaction(e))?;
        let config = uow
            .cookie_configuration(&sources, &ingress)
            .map_err(|e| prepared.refuse_transaction(e))?;
        let context = Arc::new(
            SessionGateway::unavailable()
                .authenticate_current(
                    &uow,
                    &sources,
                    &session,
                    &clock,
                    Arc::clone(&ingress),
                    &frame,
                    &service,
                    &config,
                )
                .map_err(|_| prepared.refuse_policy())?,
        );
        let actor = context
            .mfa_actor(&uow)
            .map_err(|_| prepared.refuse_policy())?;
        let step_actor = if actor.purpose() == SessionPurpose::BootstrapRestricted {
            ActorBinding::project_restricted(&actor)
        } else {
            ActorBinding::from_actor(&actor)
        }
        .map_err(|_| prepared.refuse_policy())?;
        let peer = if let Some(peer) = peer {
            if peer.cookie_name != cookie_name {
                return Err(prepared.refuse_policy());
            }
            let p_ingress = Arc::new(peer.ingress);
            let p_sources = uow
                .lock_identity_sources(&peer.subject)
                .await
                .map_err(|e| prepared.refuse_transaction(e))?;
            let p_frame = PrivateCookieFrame::decode(&peer.cookie_value, CookiePurpose::Access)
                .map_err(|_| prepared.refuse_policy())?;
            let p_session = uow
                .lock_session(p_frame.session_id().as_str())
                .await
                .map_err(|e| prepared.refuse_transaction(e))?
                .ok_or_else(|| prepared.refuse_policy())?;
            let clock = uow
                .db_utc()
                .await
                .map_err(|e| prepared.refuse_transaction(e))?;
            let p_config = uow
                .cookie_configuration(&p_sources, &p_ingress)
                .map_err(|e| prepared.refuse_transaction(e))?;
            let p_context = SessionGateway::unavailable()
                .authenticate_current(
                    &uow, &p_sources, &p_session, &clock, p_ingress, &p_frame, &service, &p_config,
                )
                .map_err(|_| prepared.refuse_policy())?;
            Some(
                p_context
                    .mfa_actor(&uow)
                    .map_err(|_| prepared.refuse_policy())?,
            )
        } else {
            None
        };

        let source = PolicySource::session_shared(Arc::clone(&context));
        let common = ByobPorts {
            uow,
            actor,
            step_actor,
            peer,
            roster: self.roster.clone(),
            nominations: Arc::clone(&self.nominations),
            adapters: Arc::clone(&self.adapters),
            context,
        };
        let ports = match token {
            Some(token) => {
                ExecutionPorts::ByobIntake(Box::new(PrivateIntakePorts { common, token }))
            }
            None => ExecutionPorts::Byob(Box::new(common)),
        };
        self.dispatcher
            .dispatch_prepared_byob(prepared, &source, ports, deadline)
            .await
    }
}
pub(crate) async fn execute(
    p: ByobPorts,
    id: &str,
    argument: &str,
) -> Result<(Vec<u8>, Option<crate::postgres::unit_of_work::CommitStatus>), ExecutionError> {
    run(p, id, argument, None).await
}
pub(crate) async fn execute_private(
    p: PrivateIntakePorts,
    id: &str,
    argument: &str,
) -> Result<(Vec<u8>, Option<crate::postgres::unit_of_work::CommitStatus>), ExecutionError> {
    run(p.common, id, argument, Some(p.token)).await
}
async fn run(
    mut p: ByobPorts,
    id: &str,
    argument: &str,
    token: Option<SyntheticToken>,
) -> Result<(Vec<u8>, Option<crate::postgres::unit_of_work::CommitStatus>), ExecutionError> {
    let denied = || ExecutionError::new(ExecutionErrorKind::PolicyDenied);
    let request = serde_json::from_str(argument)
        .map_err(|_| ExecutionError::new(ExecutionErrorKind::InvalidInput))?;
    let mut locked = crate::mfa::store::lock(&mut p.uow, &p.actor)
        .await
        .map_err(|_| denied())?;
    let receipt = crate::mfa::service::fresh("byob").map_err(|_| denied())?;
    let detail = crate::byob::service::apply(
        &mut p.uow,
        &p.actor,
        &p.step_actor,
        p.peer.as_ref(),
        &p.roster,
        &p.nominations,
        &p.adapters,
        &mut locked,
        request,
        token,
        &receipt,
    )
    .await
    .map_err(|_| denied())?;
    let version = locked.version.checked_add(1).ok_or_else(denied)?;
    let (completion, receipt) =
        crate::mfa::store::write(&mut p.uow, &p.actor, locked, "BYOB_FUNCTIONAL", receipt)
            .await
            .map_err(|_| denied())?;
    p.uow
        .commit_mfa(completion)
        .await
        .map_err(ExecutionError::transaction_error)?;
    let wire=serde_json::to_vec(&serde_json::json!({"request_id":id,"scope_id":p.context.scope_id(),"result":{"receipt_id":receipt,"version":version,"counter":0,"detail":detail.to_string()}})).map_err(|_|ExecutionError::confirmed_output_failure())?;
    Ok((
        wire,
        Some(crate::postgres::unit_of_work::CommitStatus::Confirmed),
    ))
}
