//! Actual restricted/project Session gateway, same Registry/Dispatcher/UOW.
use super::{
    dispatcher::{DispatchError, DispatchRequest, DispatchResponse, Dispatcher},
    execution::{self, ExecutionError, ExecutionErrorKind},
    identity_session::{SessionCurrentContext, SessionGateway},
    mfa::{PeerSession, SyntheticRoster},
    policy::PolicySource,
    registry::{RegistryCandidate, RegistryError},
};
use crate::{
    identity::{
        audience::{BoundBootstrapSubject, ServerVerifiedSubject, TrustedSessionIngress},
        session::{
            CookiePurpose, PendingCookieDelivery, PreparedSessionMac, PrivateCookieFrame,
            PrivateCookieHeaders, SessionPurpose,
        },
        store::{CookiePreflight, CurrentSources, IdentityUnitOfWork, LockedSessionRows},
    },
    mfa::{shared::VerifiedActor, step_up::ActorBinding},
    postgres::PostgresConnection,
    secret_resolver::SecretResolver,
};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};
pub const COMMAND: &str = "dev13.fixture.project-team.execute.v1";
pub type Nominations = BTreeMap<String, Arc<BoundBootstrapSubject>>;
pub struct ProjectTeamHarness {
    dispatcher: Dispatcher,
    roster: SyntheticRoster,
    nominations: Arc<Nominations>,
}
pub struct ProjectTeamResponse {
    response: DispatchResponse,
    headers: Option<PrivateCookieHeaders>,
}
impl ProjectTeamResponse {
    pub fn response(&self) -> &DispatchResponse {
        &self.response
    }
    pub fn deliver(self, sink: impl FnOnce(&str, &str)) -> bool {
        if let Some(h) = self.headers {
            h.deliver(sink);
            true
        } else {
            false
        }
    }
}
pub(crate) struct ProjectTeamPorts<'op> {
    pub(crate) uow: IdentityUnitOfWork,
    pub(crate) actor: VerifiedActor,
    pub(crate) roster: SyntheticRoster,
    pub(crate) nominations: Arc<Nominations>,
    pub(crate) step_actor: ActorBinding,
    pub(crate) peer: Option<VerifiedActor>,
    pub(crate) context: Arc<SessionCurrentContext>,
    pub(crate) sources: CurrentSources,
    pub(crate) session: LockedSessionRows,
    subject: ServerVerifiedSubject,
    ingress: Arc<TrustedSessionIngress>,
    service: &'op PreparedSessionMac<'op>,
    output: PostgresConnection,
    delivery: Arc<Mutex<Option<PrivateCookieHeaders>>>,
}
impl ProjectTeamHarness {
    /// Four actual sealed source objects; no public UID/role/confirmed constructor.
    pub fn new(sources: Vec<Arc<BoundBootstrapSubject>>) -> Result<Self, RegistryError> {
        if sources.len() != 4 {
            return Err(RegistryError::InvalidDescriptor);
        }
        let ids: Vec<_> = sources
            .iter()
            .map(|s| s.reserved_identity_id().to_owned())
            .collect();
        if ids.iter().enumerate().any(|(i, id)| ids[..i].contains(id)) {
            return Err(RegistryError::InvalidDescriptor);
        }
        let roster = SyntheticRoster {
            target: ids[0].clone(),
            reviewer_one: ids[1].clone(),
            reviewer_two: ids[2].clone(),
            invited: ids[3].clone(),
        };
        let nominations = Arc::new(
            sources
                .into_iter()
                .map(|s| (s.reserved_identity_id().to_owned(), s))
                .collect(),
        );
        let reg =
            execution::project_team_registration().map_err(|_| RegistryError::InvalidDescriptor)?;
        let snapshot =
            RegistryCandidate::build(vec![reg])?.into_snapshot("1".parse().expect("constant"));
        Ok(Self {
            dispatcher: Dispatcher::from_snapshot(Arc::new(snapshot)),
            roster,
            nominations,
        })
    }
    pub fn roster(&self) -> SyntheticRoster {
        self.roster.clone()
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
        output: PostgresConnection,
        mut resolver: SecretResolver,
        peer: Option<PeerSession>,
        deadline: tokio::time::Instant,
    ) -> Result<ProjectTeamResponse, DispatchError> {
        let prepared = self.dispatcher.prepare(request)?;
        if prepared.command_id() != COMMAND {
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
        let delivery = Arc::new(Mutex::new(None));
        let response = self
            .dispatcher
            .dispatch_prepared_project_team(
                prepared,
                &source,
                ProjectTeamPorts {
                    uow,
                    actor,
                    roster: self.roster.clone(),
                    nominations: Arc::clone(&self.nominations),
                    step_actor,
                    peer,
                    context,
                    sources,
                    session,
                    subject,
                    ingress,
                    service: &service,
                    output,
                    delivery: Arc::clone(&delivery),
                },
                deadline,
            )
            .await?;
        let headers = delivery.lock().expect("delivery mutex").take();
        Ok(ProjectTeamResponse { response, headers })
    }
}
pub(crate) async fn execute(
    mut p: ProjectTeamPorts<'_>,
    request_id: &str,
    argument: &str,
    deadline: tokio::time::Instant,
) -> Result<(Vec<u8>, Option<crate::postgres::unit_of_work::CommitStatus>), ExecutionError> {
    let denied = || ExecutionError::new(ExecutionErrorKind::PolicyDenied);
    let request = serde_json::from_str(argument)
        .map_err(|_| ExecutionError::new(ExecutionErrorKind::InvalidInput))?;
    let mut locked = crate::mfa::store::lock(&mut p.uow, &p.actor)
        .await
        .map_err(|_| denied())?;
    let receipt_id = crate::mfa::service::fresh("project-team").map_err(|_| denied())?;
    let result = crate::project_team::service::apply(
        &mut p.uow,
        &p.actor,
        &p.roster,
        &p.nominations,
        &p.step_actor,
        p.peer.as_ref(),
        &p.session,
        &mut locked,
        request,
        &receipt_id,
    )
    .await
    .map_err(|_| denied())?;
    let scope = p.context.scope_id().to_owned();
    let version = locked.version.checked_add(1).ok_or_else(denied)?;
    let transition = if let Some(admission) = result.transition {
        let clock = p
            .uow
            .db_utc()
            .await
            .map_err(ExecutionError::transaction_error)?;
        let config = p
            .uow
            .cookie_configuration(&p.sources, &p.ingress)
            .map_err(ExecutionError::transaction_error)?;
        let (change, pending) = crate::identity::session::plan_project_transition(
            &p.uow,
            p.context.project_authenticated(),
            admission,
            &p.sources,
            &clock,
            &p.ingress,
            p.service,
            &config,
        )
        .map_err(|_| denied())?;
        let completion = p
            .uow
            .write_session_update(
                change,
                &p.sources,
                &p.subject,
                &p.ingress,
                sha(argument.as_bytes()),
                sha(receipt_id.as_bytes()),
                p.service,
                &config,
            )
            .await
            .map_err(ExecutionError::transaction_error)?;
        Some((completion, pending))
    } else {
        None
    };
    let (mfa, receipt) = crate::mfa::store::write(
        &mut p.uow,
        &p.actor,
        locked,
        "PROJECT_TEAM_FUNCTIONAL",
        receipt_id,
    )
    .await
    .map_err(|_| denied())?;
    if let Some((completion, pending)) = transition {
        let committed = p
            .uow
            .commit_project(mfa, completion, &p.subject, &p.ingress, p.service)
            .await
            .map_err(ExecutionError::transaction_error)?;
        let mut output = IdentityUnitOfWork::begin_isolated(p.output, deadline)
            .await
            .map_err(|_| ExecutionError::confirmed_output_failure())?;
        let sources = output
            .lock_identity_sources(&p.subject)
            .await
            .map_err(|_| ExecutionError::confirmed_output_failure())?;
        let session = output
            .lock_session(committed.session_id())
            .await
            .map_err(|_| ExecutionError::confirmed_output_failure())?
            .ok_or_else(ExecutionError::confirmed_output_failure)?;
        let clock = output
            .db_utc()
            .await
            .map_err(|_| ExecutionError::confirmed_output_failure())?;
        let config = output
            .cookie_configuration(&sources, &p.ingress)
            .map_err(|_| ExecutionError::confirmed_output_failure())?;
        let headers = pending
            .release(
                &committed, &output, &sources, &session, &clock, &p.ingress, p.service, &config,
            )
            .map_err(|_| ExecutionError::confirmed_output_failure())?;
        output
            .rollback()
            .await
            .map_err(|_| ExecutionError::confirmed_output_failure())?;
        *p.delivery.lock().expect("delivery mutex") = Some(headers);
    } else {
        p.uow
            .commit_mfa(mfa)
            .await
            .map_err(ExecutionError::transaction_error)?;
    }
    let wire=serde_json::to_vec(&serde_json::json!({"request_id":request_id,"scope_id":scope,"result":{"receipt_id":receipt,"version":version,"counter":0,"detail":result.detail.to_string()}})).map_err(|_|ExecutionError::confirmed_output_failure())?;
    Ok((
        wire,
        Some(crate::postgres::unit_of_work::CommitStatus::Confirmed),
    ))
}
fn sha(bytes: &[u8]) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes).into()
}
