//! Explicit synthetic event operator over the actual current Session gateway.
use super::{
    dispatcher::{DispatchError, DispatchRequest, DispatchResponse, Dispatcher},
    execution::{self, ExecutionError, ExecutionErrorKind, ExecutionPorts},
    identity_session::{SessionCurrentContext, SessionGateway},
    policy::PolicySource,
    registry::{RegistryCandidate, RegistryError},
};
use crate::support_tickets::shared::SupportProviders;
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
use std::sync::Arc;
pub const COMMAND: &str = "dev20.fixture.support.execute.v1";
pub struct SupportHarness {
    dispatcher: Dispatcher,
    providers: Arc<SupportProviders>,
}
pub(crate) struct SupportPorts {
    pub(crate) uow: IdentityUnitOfWork,
    pub(crate) actor: VerifiedActor,
    pub(crate) context: Arc<SessionCurrentContext>,
    pub(crate) providers: Arc<SupportProviders>,
}
impl SupportHarness {
    pub fn fixture(providers: SupportProviders) -> Result<Self, RegistryError> {
        let invalid = || RegistryError::InvalidDescriptor;
        let reg = execution::support_registration().map_err(|_| invalid())?;
        let snapshot =
            RegistryCandidate::build(vec![reg])?.into_snapshot("1".parse().expect("constant"));
        Ok(Self {
            dispatcher: Dispatcher::from_snapshot(Arc::new(snapshot)),
            providers: Arc::new(providers),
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
        mut resolver: SecretResolver,
        deadline: tokio::time::Instant,
    ) -> Result<DispatchResponse, DispatchError> {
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
        let ports = ExecutionPorts::Support(Box::new(SupportPorts {
            uow,
            actor,
            context,
            providers: Arc::clone(&self.providers),
        }));
        self.dispatcher
            .dispatch_prepared_byob(prepared, &source, ports, deadline)
            .await
    }
}
pub(crate) async fn execute(
    mut p: SupportPorts,
    id: &str,
    argument: &str,
) -> Result<(Vec<u8>, Option<crate::postgres::unit_of_work::CommitStatus>), ExecutionError> {
    let denied = || ExecutionError::new(ExecutionErrorKind::PolicyDenied);
    let request: crate::support_tickets::service::Request = serde_json::from_str(argument)
        .map_err(|_| ExecutionError::new(ExecutionErrorKind::InvalidInput))?;
    let mut locked = crate::mfa::store::lock(&mut p.uow, &p.actor)
        .await
        .map_err(|_| denied())?;
    let receipt = crate::mfa::service::fresh("support").map_err(|_| denied())?;
    let outcome = crate::support_tickets::service::apply(
        &mut p.uow,
        &p.actor,
        &p.providers,
        &mut locked,
        request,
    )
    .await
    .map_err(|_| denied())?;
    let version = if outcome.mutated {
        locked.version.checked_add(1).ok_or_else(denied)?
    } else {
        locked.version
    };
    // Bound the COMPLETE escaped wire before any commit; never commit a write
    // whose result cannot pass this exact route's 64KiB transport contract.
    let wire=serde_json::to_vec(&serde_json::json!({"request_id":id,"scope_id":p.context.scope_id(),"result":{"receipt_id":receipt,"version":version,"counter":0,"detail":outcome.detail.to_string()}}))
        .map_err(|_|ExecutionError::new(ExecutionErrorKind::InvalidOutput))?;
    if wire.len() > 65_536 {
        return Err(ExecutionError::new(ExecutionErrorKind::InvalidOutput));
    }
    if outcome.mutated {
        let (completion, _receipt) =
            crate::mfa::store::write(&mut p.uow, &p.actor, locked, "SUPPORT_FUNCTIONAL", receipt)
                .await
                .map_err(|_| denied())?;
        p.uow
            .commit_mfa(completion)
            .await
            .map_err(ExecutionError::transaction_error)?;
    } else {
        p.uow
            .rollback()
            .await
            .map_err(ExecutionError::transaction_error)?;
    }
    Ok((
        wire,
        Some(if outcome.mutated {
            crate::postgres::unit_of_work::CommitStatus::Confirmed
        } else {
            crate::postgres::unit_of_work::CommitStatus::NotAttempted
        }),
    ))
}

#[cfg(test)]
mod tests {
    #[test]
    fn support_registration_constructs_actual_harness() {
        use crate::{command_dispatch::mfa::SyntheticRoster,
            support_tickets::shared::{HoursProfile,SupportProviders}};
        // Configuration only: no actor, Session, policy allow, DB or scenario.
        let providers=SupportProviders::fixture(SyntheticRoster {
            target:"synthetic-target".into(),invited:"synthetic-invited".into(),
            reviewer_one:"synthetic-reviewer-one".into(),reviewer_two:"synthetic-reviewer-two".into(),
        },HoursProfile::UnverifiedStaff);
        assert!(super::SupportHarness::fixture(providers).is_ok());
    }
}
