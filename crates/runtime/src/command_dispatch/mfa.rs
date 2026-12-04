//! Explicit synthetic fixture authority. Never built into default/production.
use super::{
    dispatcher::{DispatchError, DispatchRequest, DispatchResponse, Dispatcher},
    execution::{self, ExecutionError, ExecutionErrorKind},
    identity_session::SessionGateway,
    policy::PolicySource,
    registry::{RegistryCandidate, RegistryError},
};
use crate::{
    identity::{
        audience::{ServerVerifiedSubject, TrustedSessionIngress},
        session::{CookiePurpose, PreparedSessionMac, PrivateCookieFrame},
        store::{CookiePreflight, IdentityUnitOfWork},
    },
    mfa::shared::VerifiedActor,
    postgres::PostgresConnection,
    secret_resolver::SecretResolver,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Server-installed fixture roles, constructed from actual established identities.
/// No HTTP operation can edit this roster or claim a reviewer role.
#[derive(Clone, Serialize, Deserialize)]
pub struct SyntheticRoster {
    pub target: String,
    pub reviewer_one: String,
    pub reviewer_two: String,
    pub invited: String,
}
impl SyntheticRoster {
    pub(crate) fn reviewer(&self, id: &str) -> bool {
        id == self.reviewer_one || id == self.reviewer_two
    }
    pub(crate) fn participant(&self, id: &str) -> bool {
        id == self.target || id == self.invited
    }
}
pub struct PeerSession {
    pub subject: ServerVerifiedSubject,
    pub ingress: TrustedSessionIngress,
    pub cookie_name: String,
    pub cookie_value: String,
}

pub struct MfaHarness {
    command: &'static str,
    dispatcher: Dispatcher,
    roster: SyntheticRoster,
}
pub(crate) struct MfaPorts {
    authority:bool,
    pub(crate) uow: IdentityUnitOfWork,
    pub(crate) actor: VerifiedActor,
    pub(crate) roster: SyntheticRoster,
    pub(crate) step_actor: crate::mfa::step_up::ActorBinding,
    pub(crate) peer: Option<VerifiedActor>,
}
impl MfaHarness {
    pub fn new(roster: SyntheticRoster) -> Result<Self, RegistryError> { Self::build(roster,false) }
    pub(crate) fn authority(roster:SyntheticRoster)->Result<Self,RegistryError> {Self::build(roster,true)}
    fn build(roster: SyntheticRoster, authority:bool) -> Result<Self, RegistryError> {
        let ids = [
            &roster.target,
            &roster.reviewer_one,
            &roster.reviewer_two,
            &roster.invited,
        ];
        if ids.iter().any(|id| id.is_empty())
            || ids.iter().enumerate().any(|(i, id)| ids[..i].contains(id))
        {
            return Err(RegistryError::InvalidDescriptor);
        }
        let reg = if authority {execution::authority_registration()} else {execution::mfa_registration()}.map_err(|_| RegistryError::InvalidDescriptor)?;
        let snapshot =
            RegistryCandidate::build(vec![reg])?.into_snapshot("1".parse().expect("constant"));
        Ok(Self {
            command:if authority {"dev12.fixture.authority.execute.v1"} else {"dev11.fixture.mfa.execute.v1"},
            dispatcher: Dispatcher::from_snapshot(Arc::new(snapshot)),
            roster,
        })
    }
    #[allow(clippy::too_many_arguments)]
    pub async fn dispatch(
        &self,
        request: DispatchRequest,
        subject: ServerVerifiedSubject,
        ingress: TrustedSessionIngress,
        cookie_name: &str,
        cookie_value: &str,
        connection: PostgresConnection,
        resolver: SecretResolver,
        deadline: tokio::time::Instant,
    ) -> Result<DispatchResponse, DispatchError> {
        self.dispatch_with_peer(
            request,
            subject,
            ingress,
            cookie_name,
            cookie_value,
            connection,
            resolver,
            None,
            deadline,
        )
        .await
    }
    #[allow(clippy::too_many_arguments)]
    pub async fn dispatch_with_peer(
        &self,
        request: DispatchRequest,
        subject: ServerVerifiedSubject,
        ingress: TrustedSessionIngress,
        cookie_name: &str,
        cookie_value: &str,
        connection: PostgresConnection,
        mut resolver: SecretResolver,
        peer: Option<PeerSession>,
        deadline: tokio::time::Instant,
    ) -> Result<DispatchResponse, DispatchError> {
        let prepared = self.dispatcher.prepare(request)?;
        if prepared.command_id() != self.command {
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
        let locked = uow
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
                    &uow, &sources, &locked, &clock, ingress, &frame, &service, &config,
                )
                .map_err(|_| prepared.refuse_policy())?,
        );
        let actor = context
            .mfa_actor(&uow)
            .map_err(|_| prepared.refuse_policy())?;
        let step_actor = context
            .mfa_step_binding(&actor)
            .map_err(|_| prepared.refuse_policy())?;
        let peer = if let Some(peer) = peer {
            if peer.cookie_name != cookie_name {
                return Err(prepared.refuse_policy());
            }
            let ingress = Arc::new(peer.ingress);
            let sources = uow
                .lock_identity_sources(&peer.subject)
                .await
                .map_err(|e| prepared.refuse_transaction(e))?;
            let frame = PrivateCookieFrame::decode(&peer.cookie_value, CookiePurpose::Access)
                .map_err(|_| prepared.refuse_policy())?;
            let locked = uow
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
            let peer_context = SessionGateway::unavailable()
                .authenticate_current(
                    &uow, &sources, &locked, &clock, ingress, &frame, &service, &config,
                )
                .map_err(|_| prepared.refuse_policy())?;
            Some(
                peer_context
                    .mfa_actor(&uow)
                    .map_err(|_| prepared.refuse_policy())?,
            )
        } else {
            None
        };
        let source = PolicySource::session_shared(context);
        self.dispatcher
            .dispatch_prepared_mfa(
                prepared,
                &source,
                MfaPorts {
                    authority:self.command=="dev12.fixture.authority.execute.v1",
                    uow,
                    actor,
                    roster: self.roster.clone(),
                    step_actor,
                    peer,
                },
                deadline,
            )
            .await
    }
}
pub(crate) async fn execute(
    mut ports: MfaPorts,
    request_id: &str,
    argument: &str,
    _deadline: tokio::time::Instant,
) -> Result<(Vec<u8>, Option<crate::postgres::unit_of_work::CommitStatus>), ExecutionError> {
    let denied = || ExecutionError::new(ExecutionErrorKind::PolicyDenied);
    let operation:crate::mfa::service::Operation = serde_json::from_str(argument)
        .map_err(|_| ExecutionError::new(ExecutionErrorKind::InvalidInput))?;
    if ports.authority != matches!(&operation,crate::mfa::service::Operation::Authority{..}) {return Err(denied());}
    let mut locked = crate::mfa::store::lock(&mut ports.uow, &ports.actor)
        .await
        .map_err(|_| denied())?;
    let clock = ports
        .uow
        .db_utc()
        .await
        .map_err(ExecutionError::transaction_error)?;
    let receipt_id = crate::mfa::service::fresh("mutation").map_err(|_| denied())?;
    let detail = crate::mfa::service::apply(
        &mut ports.uow,
        &ports.actor,
        &ports.roster,
        &ports.step_actor,
        ports.peer.as_ref(),
        &mut locked.state,
        operation,
        clock.value(),
        &receipt_id,
    )
    .await
    .map_err(|_| denied())?;
    let version = locked.version.checked_add(1).ok_or_else(denied)?;
    let counter = locked.state.counter;
    let (completion, receipt) = crate::mfa::store::write(
        &mut ports.uow,
        &ports.actor,
        locked,
        "MFA_FUNCTIONAL",
        receipt_id,
    )
    .await
    .map_err(|_| denied())?;
    ports
        .uow
        .commit_mfa(completion)
        .await
        .map_err(ExecutionError::transaction_error)?;
    let wire=serde_json::to_vec(&serde_json::json!({"request_id":request_id,"scope_id":"dev10.fixture.tenant.a","result":{"receipt_id":receipt,"version":version,"counter":counter,"detail":detail.to_string()}})).map_err(|_|ExecutionError::confirmed_output_failure())?;
    Ok((
        wire,
        Some(crate::postgres::unit_of_work::CommitStatus::Confirmed),
    ))
}
