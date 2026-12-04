//! Explicit synthetic event operator over the actual current Session gateway.
use super::{
    dispatcher::{DispatchError, DispatchRequest, DispatchResponse, Dispatcher},
    execution::{self, ExecutionError, ExecutionErrorKind, ExecutionPorts},
    identity_session::{SessionCurrentContext, SessionGateway},
    policy::PolicySource,
    registry::{RegistryCandidate, RegistryError},
};
use crate::{
    byob::custody::PrivateCustody,
    effect_outbox::executor::{CommittedExecution, ExecutionReceipt, SyntheticExecutor},
    identity::{
        audience::{ServerVerifiedSubject, TrustedSessionIngress},
        session::{CookiePurpose, PreparedSessionMac, PrivateCookieFrame},
        store::{CookiePreflight, IdentityUnitOfWork},
    },
    mfa::shared::VerifiedActor,
    postgres::PostgresConnection,
    secret_resolver::SecretResolver,
};
use std::{
    path::Path,
    sync::{Arc, Mutex},
};
pub const COMMAND: &str = "dev17.fixture.effects.execute.v1";
pub struct EffectOutboxHarness {
    dispatcher: Dispatcher,
    adapters: Arc<Adapters>,
}
pub(crate) struct Adapters {
    pub(crate) custody: PrivateCustody,
    pub(crate) executor: SyntheticExecutor,
}
pub(crate) struct EffectOutboxPorts {
    pub(crate) uow: IdentityUnitOfWork,
    pub(crate) actor: VerifiedActor,
    pub(crate) context: Arc<SessionCurrentContext>,
    pub(crate) adapters: Arc<Adapters>,
    pub(crate) input_receipt: Option<ExecutionReceipt>,
    pub(crate) output: Arc<Mutex<Option<CommittedExecution>>>,
}
pub struct OutboxResponse {
    response: DispatchResponse,
    work: Option<CommittedExecution>,
}
impl OutboxResponse {
    pub fn response(&self) -> &DispatchResponse {
        &self.response
    }
    pub(crate) fn into_parts(self) -> (DispatchResponse, Option<CommittedExecution>) {
        (self.response, self.work)
    }
}
impl EffectOutboxHarness {
    pub(crate) fn execute_committed(
        &self,
        work: CommittedExecution,
    ) -> crate::mfa::shared::MfaResult<ExecutionReceipt> {
        self.adapters.executor.execute(work)
    }
    pub fn fixture(root: &Path) -> Result<Self, RegistryError> {
        let invalid = || RegistryError::InvalidDescriptor;
        let reg = execution::effect_outbox_registration().map_err(|_| invalid())?;
        let snapshot =
            RegistryCandidate::build(vec![reg])?.into_snapshot("1".parse().expect("constant"));
        Ok(Self {
            dispatcher: Dispatcher::from_snapshot(Arc::new(snapshot)),
            adapters: Arc::new(Adapters {
                custody: PrivateCustody::open(root).map_err(|_| invalid())?,
                executor: SyntheticExecutor::fixture(),
            }),
        })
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
        deadline: tokio::time::Instant,
    ) -> Result<OutboxResponse, DispatchError> {
        self.route(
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
    pub(crate) async fn dispatch_complete(
        &self,
        request: DispatchRequest,
        subject: ServerVerifiedSubject,
        ingress: TrustedSessionIngress,
        cookie_name: &str,
        cookie_value: &str,
        connection: PostgresConnection,
        resolver: SecretResolver,
        receipt: ExecutionReceipt,
        deadline: tokio::time::Instant,
    ) -> Result<OutboxResponse, DispatchError> {
        self.route(
            request,
            subject,
            ingress,
            cookie_name,
            cookie_value,
            connection,
            resolver,
            Some(receipt),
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
        input_receipt: Option<ExecutionReceipt>,
        deadline: tokio::time::Instant,
    ) -> Result<OutboxResponse, DispatchError> {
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

        let source = PolicySource::session_shared(Arc::clone(&context));
        let output = Arc::new(Mutex::new(None));
        let ports = ExecutionPorts::EffectOutbox(Box::new(EffectOutboxPorts {
            uow,
            actor,
            context,
            adapters: Arc::clone(&self.adapters),
            input_receipt,
            output: Arc::clone(&output),
        }));
        let response = self
            .dispatcher
            .dispatch_prepared_byob(prepared, &source, ports, deadline)
            .await?;
        let work = output.lock().expect("private work mutex").take();
        Ok(OutboxResponse { response, work })
    }
}
pub(crate) async fn execute(
    mut p: EffectOutboxPorts,
    id: &str,
    argument: &str,
) -> Result<(Vec<u8>, Option<crate::postgres::unit_of_work::CommitStatus>), ExecutionError> {
    let denied = || ExecutionError::new(ExecutionErrorKind::PolicyDenied);
    let request = serde_json::from_str(argument)
        .map_err(|_| ExecutionError::new(ExecutionErrorKind::InvalidInput))?;
    let mut locked = crate::mfa::store::lock(&mut p.uow, &p.actor)
        .await
        .map_err(|_| denied())?;
    let receipt = crate::mfa::service::fresh("effect-outbox").map_err(|_| denied())?;
    let outcome = crate::effect_outbox::service::apply(
        &mut p.uow,
        &p.actor,
        &p.adapters,
        &mut locked,
        request,
        p.input_receipt,
    )
    .await
    .map_err(|_| denied())?;
    let version = locked.version.checked_add(1).ok_or_else(denied)?;
    let (completion, receipt) = crate::mfa::store::write(
        &mut p.uow,
        &p.actor,
        locked,
        "EFFECT_OUTBOX_FUNCTIONAL",
        receipt,
    )
    .await
    .map_err(|_| denied())?;
    let committed = p
        .uow
        .commit_mfa(completion)
        .await
        .map_err(ExecutionError::transaction_error)?;
    let detail = outcome.detail;
    if let Some(pending) = outcome.pending {
        let work = pending
            .release(&committed)
            .map_err(|_| ExecutionError::confirmed_output_failure())?;
        *p.output.lock().expect("private work mutex") = Some(work);
    }
    let wire=serde_json::to_vec(&serde_json::json!({"request_id":id,"scope_id":p.context.scope_id(),"result":{"receipt_id":receipt,"version":version,"counter":0,"detail":detail.to_string()}})).map_err(|_|ExecutionError::confirmed_output_failure())?;
    Ok((
        wire,
        Some(crate::postgres::unit_of_work::CommitStatus::Confirmed),
    ))
}
