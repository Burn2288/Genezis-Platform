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
pub struct MfaHarness {
    dispatcher: Dispatcher,
    roster: SyntheticRoster,
}
pub(crate) struct MfaPorts {
    pub(crate) uow: IdentityUnitOfWork,
    pub(crate) actor: VerifiedActor,
    pub(crate) roster: SyntheticRoster,
}
impl MfaHarness {
    pub fn new(roster: SyntheticRoster) -> Result<Self, RegistryError> {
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
        let reg = execution::mfa_registration().map_err(|_| RegistryError::InvalidDescriptor)?;
        let snapshot =
            RegistryCandidate::build(vec![reg])?.into_snapshot("1".parse().expect("constant"));
        Ok(Self {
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
        mut resolver: SecretResolver,
        deadline: tokio::time::Instant,
    ) -> Result<DispatchResponse, DispatchError> {
        let prepared = self.dispatcher.prepare(request)?;
        if prepared.command_id() != "dev11.fixture.mfa.execute.v1" {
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
        let source = PolicySource::session_shared(context);
        self.dispatcher
            .dispatch_prepared_mfa(
                prepared,
                &source,
                MfaPorts {
                    uow,
                    actor,
                    roster: self.roster.clone(),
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
    let operation = serde_json::from_str(argument)
        .map_err(|_| ExecutionError::new(ExecutionErrorKind::InvalidInput))?;
    let mut locked = crate::mfa::store::lock(&mut ports.uow, &ports.actor)
        .await
        .map_err(|_| denied())?;
    let clock = ports
        .uow
        .db_utc()
        .await
        .map_err(ExecutionError::transaction_error)?;
    let detail = crate::mfa::service::apply(
        &mut ports.uow,
        &ports.actor,
        &ports.roster,
        &mut locked.state,
        operation,
        clock.value(),
    )
    .await
    .map_err(|_| denied())?;
    let version = locked.version.checked_add(1).ok_or_else(denied)?;
    let counter = locked.state.counter;
    let (completion, receipt) =
        crate::mfa::store::write(&mut ports.uow, &ports.actor, locked, "MFA_FUNCTIONAL")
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
