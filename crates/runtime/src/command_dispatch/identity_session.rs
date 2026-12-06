//! Session authentication integration boundary, distinct from action authority.
//! No unavailable production producer can be promoted into a fixture source.
use std::fmt;
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SessionGatewayError {
    AuthorityUnavailable,
    InvalidCredential,
    AudienceMismatch,
    ScopeMismatch,
    PurposeDenied,
    StaleSession,
    BindingMismatch,
    StorageUnavailable,
}
/// The ordinary gateway is deliberately not a producer of credentials or grants.
pub(crate) struct SessionGateway {
    _private: (),
}
impl SessionGateway {
    pub(crate) fn unavailable() -> Self {
        Self { _private: () }
    }
    pub(crate) fn require_current_source(&self) -> Result<(), SessionGatewayError> {
        Err(SessionGatewayError::AuthorityUnavailable)
    }
}
impl fmt::Debug for SessionGateway {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SessionGateway([REDACTED])")
    }
}

use crate::identity::{
    audience::TrustedSessionIngress,
    session::{AuthenticatedSession, PrivateCookieFrame, SessionPurpose},
    store::{
        CookieConfiguration, CurrentSources, DbUtc, IdentityUnitOfWork, LockedSessionRows,
        UowBinding,
    },
};
use std::sync::Arc;
/// Actual authenticated Session in one open UOW. This is identity/scope/purpose,
/// not a CapabilityGrant, OP realm, MFA proof or action-policy permission.
pub(crate) struct SessionCurrentContext {
    authenticated: AuthenticatedSession,
    binding: UowBinding,
    ingress: Arc<TrustedSessionIngress>,
    scope_kind: String,
    scope_id: String,
    identity_epoch: i64,
    privacy_epoch: i64,
    session_epoch: i64,
    authority_class: String,
}
#[cfg(target_os = "linux")]
impl SessionGateway {
    pub(crate) fn authenticate_current(
        &self,
        uow: &IdentityUnitOfWork,
        sources: &CurrentSources,
        locked: &LockedSessionRows,
        clock: &DbUtc,
        ingress: Arc<TrustedSessionIngress>,
        frame: &PrivateCookieFrame,
        service: &PreparedSessionMac<'_>,
        config: &CookieConfiguration,
    ) -> Result<SessionCurrentContext, SessionGatewayError> {
        let authenticated = authenticate_access(
            uow, sources, locked, clock, &ingress, frame, service, config,
        )
        .map_err(|_| SessionGatewayError::InvalidCredential)?;
        Self::seal_authenticated(uow, locked, ingress, authenticated)
    }
    pub(crate) fn authenticate_refresh_current(
        &self,
        uow: &IdentityUnitOfWork,
        sources: &CurrentSources,
        locked: &LockedSessionRows,
        clock: &DbUtc,
        ingress: Arc<TrustedSessionIngress>,
        frame: &PrivateCookieFrame,
        service: &PreparedSessionMac<'_>,
        config: &CookieConfiguration,
    ) -> Result<SessionCurrentContext, SessionGatewayError> {
        let authenticated = crate::identity::session::authenticate_refresh(
            uow, sources, locked, clock, &ingress, frame, service, config,
        )
        .map_err(|_| SessionGatewayError::InvalidCredential)?;
        Self::seal_authenticated(uow, locked, ingress, authenticated)
    }
    fn seal_authenticated(
        uow: &IdentityUnitOfWork,
        locked: &LockedSessionRows,
        ingress: Arc<TrustedSessionIngress>,
        authenticated: AuthenticatedSession,
    ) -> Result<SessionCurrentContext, SessionGatewayError> {
        let row = locked.row();
        let scope_id = match row.scope_kind.as_str() {
            "TENANT" => row.tenant_id.as_ref(),
            "GLOBAL_OWNER" => row.global_owner_id.as_ref(),
            _ => None,
        }
        .ok_or(SessionGatewayError::ScopeMismatch)?
        .clone();
        Ok(SessionCurrentContext {
            authenticated,
            binding: uow.binding(),
            ingress,
            scope_kind: row.scope_kind.clone(),
            scope_id,
            identity_epoch: row.identity_epoch,
            privacy_epoch: row.privacy_epoch,
            session_epoch: row.session_epoch,
            authority_class: row.authority_class.clone(),
        })
    }
}
impl SessionCurrentContext {
    pub(crate) fn project_authenticated(&self)->&AuthenticatedSession {&self.authenticated}
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    pub(crate) fn require_isolated_project_team(&self)->Result<(),SessionGatewayError> {
        let now=chrono::DateTime::<chrono::Utc>::from(std::time::SystemTime::now());
        if self.authenticated.credential_purpose()!=crate::identity::session::CookiePurpose::Access
            ||self.ingress.provenance()!=crate::identity::audience::SourceProvenance::IsolatedNonProduction
            ||self.ingress.ensure_current(now).is_err()
            ||!matches!((self.purpose(),self.scope_kind.as_str()),(SessionPurpose::BootstrapRestricted,"GLOBAL_OWNER")|(SessionPurpose::Standard,"TENANT")) {return Err(SessionGatewayError::PurposeDenied);}
        Ok(())
    }
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    pub(crate) fn require_isolated_authority(&self)->Result<(),SessionGatewayError> {
        self.require_isolated_project_team()?;
        if self.purpose()!=SessionPurpose::Standard||self.scope_kind!="TENANT" {return Err(SessionGatewayError::PurposeDenied);}
        Ok(())
    }

    pub(crate) fn mfa_step_binding(&self, actor:&crate::mfa::shared::VerifiedActor)->crate::mfa::shared::MfaResult<crate::mfa::step_up::ActorBinding> {
        crate::mfa::step_up::ActorBinding::from_session(actor,&self.authenticated)
    }
    pub(crate) fn mfa_actor(&self,uow:&IdentityUnitOfWork) -> crate::mfa::shared::MfaResult<crate::mfa::shared::VerifiedActor> {
        crate::mfa::shared::VerifiedActor::from_session(&self.authenticated,uow)
    }
    pub(crate) fn actor_id(&self) -> &str {
        self.authenticated.subject_id().as_str()
    }
    pub(crate) fn session_id(&self) -> &str {
        self.authenticated.session_id().as_str()
    }
    pub(crate) fn scope_kind(&self) -> &str {
        &self.scope_kind
    }
    pub(crate) fn scope_id(&self) -> &str {
        &self.scope_id
    }
    pub(crate) fn purpose(&self) -> SessionPurpose {
        self.authenticated.purpose()
    }
    pub(crate) fn current_epochs(&self) -> (i64, i64, i64) {
        (self.identity_epoch, self.privacy_epoch, self.session_epoch)
    }
    pub(crate) fn check_same_uow(
        &self,
        uow: &IdentityUnitOfWork,
        clock: &DbUtc,
    ) -> Result<(), SessionGatewayError> {
        if !uow.matches_binding(&self.binding) || !uow.matches_binding(clock.binding()) {
            return Err(SessionGatewayError::BindingMismatch);
        }
        self.ingress
            .ensure_current(clock.value())
            .map_err(|_| SessionGatewayError::StaleSession)
    }
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    pub(crate) fn require_isolated_lifecycle(
        &self,
        credential: crate::identity::session::CookiePurpose,
    ) -> Result<(), SessionGatewayError> {
        let now = chrono::DateTime::<chrono::Utc>::from(std::time::SystemTime::now());
        if self.authenticated.credential_purpose() != credential
            || self.purpose() != SessionPurpose::Standard
            || self.scope_kind != "TENANT"
            || self.scope_id != "dev10.fixture.tenant.a"
            || self.authority_class != "MEMBER"
            || self.ingress.provenance()
                != crate::identity::audience::SourceProvenance::IsolatedNonProduction
            || self.ingress.ensure_current(now).is_err()
        {
            return Err(SessionGatewayError::PurposeDenied);
        }
        Ok(())
    }
    /// DEV10 has no ordinary current CapabilityGrant/tenant action-policy source.
    /// Never convert this real Session actor to DEV09's FixtureActor::ActorA.
    pub(crate) fn require_action_authority(&self) -> Result<(), SessionGatewayError> {
        Err(SessionGatewayError::AuthorityUnavailable)
    }
}
impl fmt::Debug for SessionCurrentContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SessionCurrentContext([REDACTED])")
    }
}

#[cfg(target_os = "linux")]
use crate::identity::session::{PreparedSessionMac, authenticate_access};

#[cfg(target_os = "linux")]
pub struct SessionResponse {
    response: super::dispatcher::DispatchResponse,
    headers: crate::identity::session::PrivateCookieHeaders,
}
#[cfg(target_os = "linux")]
impl SessionResponse {
    pub fn response(&self) -> &super::dispatcher::DispatchResponse {
        &self.response
    }
    pub fn deliver(self, sink: impl FnOnce(&str, &str)) {
        self.headers.deliver(sink)
    }
}

#[cfg(target_os = "linux")]
pub(crate) struct BootstrapPorts {
    bound: Arc<crate::identity::audience::BoundBootstrapSubject>,
    ingress: Arc<TrustedSessionIngress>,
    connection: crate::postgres::PostgresConnection,
    output_connection: crate::postgres::PostgresConnection,
    resolver: crate::secret_resolver::SecretResolver,
    delivery: Arc<std::sync::Mutex<Option<crate::identity::session::PrivateCookieHeaders>>>,
}
#[cfg(target_os = "linux")]
pub(crate) async fn dispatch_bootstrap_with_dispatcher(
    dispatcher: &super::dispatcher::Dispatcher,
    request: super::dispatcher::DispatchRequest,
    bound: Arc<crate::identity::audience::BoundBootstrapSubject>,
    ingress: TrustedSessionIngress,
    connection: crate::postgres::PostgresConnection,
    output_connection: crate::postgres::PostgresConnection,
    resolver: crate::secret_resolver::SecretResolver,
    deadline: tokio::time::Instant,
) -> Result<SessionResponse, super::dispatcher::DispatchError> {
    let ingress = Arc::new(ingress);
    let source = super::policy::PolicySource::bootstrap(Arc::clone(&bound), Arc::clone(&ingress));
    let delivery = Arc::new(std::sync::Mutex::new(None));
    let ports = BootstrapPorts {
        bound,
        ingress,
        connection,
        output_connection,
        resolver,
        delivery: Arc::clone(&delivery),
    };
    let response = dispatcher
        .dispatch_identity_bootstrap(request, &source, ports, deadline)
        .await?;
    // Handler success necessarily populated this private slot. No fallback
    // or raw-cookie success constructor is exposed by the facade.
    let headers = delivery
        .lock()
        .expect("private delivery mutex")
        .take()
        .expect("checked bootstrap handler delivery");
    Ok(SessionResponse { response, headers })
}
#[cfg(target_os = "linux")]
pub(super) async fn execute_bootstrap(
    ports: BootstrapPorts,
    request_id: &str,
    request_key: &str,
    deadline: tokio::time::Instant,
) -> Result<
    (Vec<u8>, Option<crate::postgres::unit_of_work::CommitStatus>),
    super::execution::ExecutionError,
> {
    use super::execution::{ExecutionError, ExecutionErrorKind};
    use crate::{
        identity::{session::plan_bootstrap_establish, store::CookiePreflight},
        postgres::unit_of_work::CommitStatus,
    };
    use sha2::{Digest, Sha256};
    let BootstrapPorts {
        bound,
        ingress,
        connection,
        output_connection,
        mut resolver,
        delivery,
    } = ports;
    let refused = || ExecutionError::new(ExecutionErrorKind::PolicyDenied);
    // The only secret resolution occurs before opening SQL UOW/locks.
    let service = PreparedSessionMac::prepare(
        CookiePreflight::from_ingress(&ingress).map_err(|_| refused())?,
        &mut resolver,
    )
    .map_err(|_| refused())?;
    let mut uow = IdentityUnitOfWork::begin_core_ops_functional(connection, deadline)
        .await
        .map_err(ExecutionError::transaction_error)?;
    let (resolved, sources) = uow
        .resolve_bootstrap(&bound)
        .await
        .map_err(ExecutionError::transaction_error)?;
    let config = uow
        .cookie_configuration(&sources, &ingress)
        .map_err(ExecutionError::transaction_error)?;
    let clock = uow
        .db_utc()
        .await
        .map_err(ExecutionError::transaction_error)?;
    let (change, pending) = plan_bootstrap_establish(
        &uow, &resolved, &bound, &sources, &clock, &ingress, &service, &config,
    )
    .map_err(|_| refused())?;
    let mut key = Sha256::new();
    key.update(b"DEV10/BOOTSTRAP/KEY/v1\0");
    key.update((request_key.len() as u64).to_be_bytes());
    key.update(request_key.as_bytes());
    let key: [u8; 32] = key.finalize().into();
    let mut payload = Sha256::new();
    payload.update(b"DEV10/BOOTSTRAP/PAYLOAD/v1\0");
    payload.update(bound.final_receipt_digest());
    let payload: [u8; 32] = payload.finalize().into();
    let completion = uow
        .write_bootstrap_session(
            change, &bound, &sources, &ingress, key, payload, &service, &config,
        )
        .await
        .map_err(ExecutionError::transaction_error)?;
    let receipt = uow
        .commit_current(
            completion,
            bound.subject(),
            &ingress,
            Some(&bound),
            &service,
        )
        .await
        .map_err(ExecutionError::transaction_error)?;
    let confirmed = || ExecutionError::confirmed_output_failure();
    let mut output = IdentityUnitOfWork::begin_core_ops_functional(output_connection, deadline)
        .await
        .map_err(|_| confirmed())?;
    let sources = output
        .lock_identity_sources(bound.subject())
        .await
        .map_err(|_| confirmed())?;
    let locked = output
        .lock_session(receipt.session_id())
        .await
        .map_err(|_| confirmed())?
        .ok_or_else(confirmed)?;
    let clock = output.db_utc().await.map_err(|_| confirmed())?;
    let config = output
        .cookie_configuration(&sources, &ingress)
        .map_err(|_| confirmed())?;
    let headers = pending
        .release(
            &receipt, &output, &sources, &locked, &clock, &ingress, &service, &config,
        )
        .map_err(|_| confirmed())?;
    output.rollback().await.map_err(|_| confirmed())?;
    let wire=serde_json::to_vec(&serde_json::json!({"request_id":request_id,"scope_id":bound.reserved_identity_id(),"result":{"receipt_id":receipt.receipt_id(),"session_id":receipt.session_id(),"version":receipt.session_version()}})).map_err(|_|confirmed())?;
    // Held privately until SAME Dispatcher has checked result schema, envelope,
    // current policy, selected registration and deadline. Error drops the slot.
    *delivery.lock().map_err(|_| confirmed())? = Some(headers);
    Ok((wire, Some(CommitStatus::Confirmed)))
}

#[cfg(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
pub mod isolated {
    use super::super::{
        dispatcher::{DispatchError, DispatchRequest, DispatchResponse, Dispatcher},
        execution,
        policy::PolicySource,
        registry::{RegistryCandidate, RegistryError},
    };
    use super::*;
    use crate::{
        identity::audience::BoundBootstrapSubject, postgres::PostgresConnection,
        secret_resolver::SecretResolver,
    };
    pub use super::SessionResponse;
    pub struct SessionHarness {
        dispatcher: Dispatcher,
    }
    pub struct RefreshResponse {
        response: DispatchResponse,
        delivery: CheckedRefreshDelivery,
    }
    impl RefreshResponse {
        pub fn response(&self) -> &DispatchResponse {
            &self.response
        }
        /// Replay/reuse results have no credentials; this never guesses a bearer.
        pub fn deliver(self, sink: impl FnOnce(&str, &str)) -> bool {
            match self.delivery {
                CheckedRefreshDelivery::Rotated(headers) => {
                    headers.deliver(sink);
                    true
                }
                _ => false,
            }
        }
    }
    impl SessionHarness {
        pub fn new() -> Result<Self, RegistryError> {
            let registration = execution::identity_bootstrap_registration()
                .map_err(|_| RegistryError::InvalidDescriptor)?;
            let application = execution::identity_application_registration()
                .map_err(|_| RegistryError::InvalidDescriptor)?;
            let revoke = execution::identity_revoke_registration()
                .map_err(|_| RegistryError::InvalidDescriptor)?;
            let refresh = execution::identity_refresh_registration()
                .map_err(|_| RegistryError::InvalidDescriptor)?;
            let snapshot =
                RegistryCandidate::build(vec![registration, application, revoke, refresh])?
                    .into_snapshot("1".parse().expect("constant"));
            Ok(Self {
                dispatcher: Dispatcher::from_snapshot(Arc::new(snapshot)),
            })
        }
        pub async fn dispatch_refresh(
            &self,
            request: DispatchRequest,
            subject: crate::identity::audience::ServerVerifiedSubject,
            ingress: TrustedSessionIngress,
            cookie_name: &str,
            cookie_value: &str,
            connection: PostgresConnection,
            output_connection: PostgresConnection,
            mut resolver: SecretResolver,
            deadline: tokio::time::Instant,
        ) -> Result<RefreshResponse, DispatchError> {
            use crate::identity::{
                session::{CookiePurpose, PrivateCookieFrame},
                store::CookiePreflight,
            };
            let prepared = self.dispatcher.prepare(request)?;
            if prepared.command_id() != "dev10.fixture.session.refresh.v1" {
                return Err(prepared.refuse_policy());
            }
            let request_key = prepared
                .idempotency_key()
                .map_err(|_| prepared.refuse_policy())?
                .to_owned();
            let ingress = Arc::new(ingress);
            let subject = Arc::new(subject);
            let preflight =
                CookiePreflight::from_ingress(&ingress).map_err(|_| prepared.refuse_policy())?;
            if cookie_name != preflight.refresh_name() {
                return Err(prepared.refuse_policy());
            }
            let frame = PrivateCookieFrame::decode(cookie_value, CookiePurpose::Refresh)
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
            let (key, payload) = refresh_digests(&request_key, frame.session_id().as_str());
            let (admission, source, history) = match SessionGateway::unavailable()
                .authenticate_refresh_current(
                    &uow,
                    &sources,
                    &locked,
                    &clock,
                    Arc::clone(&ingress),
                    &frame,
                    &service,
                    &config,
                ) {
                Ok(context) => {
                    let context = Arc::new(context);
                    (
                        RefreshAdmission::Current(Arc::clone(&context)),
                        PolicySource::session_shared(context),
                        None,
                    )
                }
                Err(_) => {
                    let history = uow
                        .lock_refresh_use(&sources, &locked, frame.generation())
                        .await
                        .map_err(|e| prepared.refuse_transaction(e))?
                        .ok_or_else(|| prepared.refuse_policy())?;
                    let clock = uow
                        .db_utc()
                        .await
                        .map_err(|e| prepared.refuse_transaction(e))?;
                    let context = Arc::new(
                        ConsumedRefreshContext::authenticate(
                            &uow,
                            &sources,
                            &locked,
                            &history,
                            &clock,
                            Arc::clone(&ingress),
                            &frame,
                            &service,
                            &config,
                            key,
                            payload,
                        )
                        .map_err(|_| prepared.refuse_policy())?,
                    );
                    (
                        RefreshAdmission::Consumed(Arc::clone(&context)),
                        PolicySource::consumed(context),
                        Some(history),
                    )
                }
            };
            let delivery = Arc::new(std::sync::Mutex::new(None));
            let ports = RefreshPorts {
                uow,
                sources,
                locked,
                history,
                frame,
                admission,
                subject,
                ingress,
                service: &service,
                output_connection,
                delivery: Arc::clone(&delivery),
                key,
                payload,
            };
            let response = self
                .dispatcher
                .dispatch_prepared_refresh(prepared, &source, ports, deadline)
                .await?;
            let result = delivery
                .lock()
                .map_err(|_| response.refuse_output())?
                .take()
                .ok_or_else(|| response.refuse_output())?;
            Ok(RefreshResponse {
                response,
                delivery: result,
            })
        }
        pub async fn dispatch_revoke(
            &self,
            request: DispatchRequest,
            subject: crate::identity::audience::ServerVerifiedSubject,
            ingress: TrustedSessionIngress,
            cookie_name: &str,
            cookie_value: &str,
            connection: PostgresConnection,
            mut resolver: SecretResolver,
            deadline: tokio::time::Instant,
        ) -> Result<DispatchResponse, DispatchError> {
            use crate::identity::{
                session::{CookiePurpose, PrivateCookieFrame},
                store::CookiePreflight,
            };
            let prepared = self.dispatcher.prepare(request)?;
            if prepared.command_id() != "dev10.fixture.session.revoke.v1" {
                return Err(prepared.refuse_policy());
            }
            let request_key = prepared
                .idempotency_key()
                .map_err(|_| prepared.refuse_policy())?
                .to_owned();
            let ingress = Arc::new(ingress);
            let subject = Arc::new(subject);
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
                        &uow,
                        &sources,
                        &locked,
                        &clock,
                        Arc::clone(&ingress),
                        &frame,
                        &service,
                        &config,
                    )
                    .map_err(|_| prepared.refuse_policy())?,
            );
            let source = PolicySource::session_shared(Arc::clone(&context));
            let ports = RevokePorts {
                uow,
                sources,
                context,
                subject,
                ingress,
                service: &service,
                request_key,
            };
            self.dispatcher
                .dispatch_prepared_revoke(prepared, &source, ports, deadline)
                .await
        }
        pub async fn dispatch_application(
            &self,
            request: DispatchRequest,
            subject: crate::identity::audience::ServerVerifiedSubject,
            ingress: TrustedSessionIngress,
            connection: PostgresConnection,
            output_connection: PostgresConnection,
            resolver: SecretResolver,
            deadline: tokio::time::Instant,
        ) -> Result<SessionResponse, DispatchError> {
            let subject = Arc::new(subject);
            let ingress = Arc::new(ingress);
            let source = PolicySource::application(Arc::clone(&subject), Arc::clone(&ingress));
            let delivery = Arc::new(std::sync::Mutex::new(None));
            let ports = ApplicationPorts {
                subject,
                ingress,
                connection,
                output_connection,
                resolver,
                delivery: Arc::clone(&delivery),
            };
            let response = self
                .dispatcher
                .dispatch_identity_application(request, &source, ports, deadline)
                .await?;
            let headers = delivery
                .lock()
                .expect("private delivery mutex")
                .take()
                .expect("checked application handler delivery");
            Ok(SessionResponse { response, headers })
        }
        pub async fn dispatch_bootstrap(
            &self,
            request: DispatchRequest,
            bound: BoundBootstrapSubject,
            ingress: TrustedSessionIngress,
            connection: PostgresConnection,
            output_connection: PostgresConnection,
            resolver: SecretResolver,
            deadline: tokio::time::Instant,
        ) -> Result<SessionResponse, DispatchError> {
            self.dispatch_bootstrap_shared(request,Arc::new(bound),ingress,connection,output_connection,resolver,deadline).await
        }
        pub async fn dispatch_bootstrap_shared(
            &self,
            request: DispatchRequest,
            bound: Arc<BoundBootstrapSubject>,
            ingress: TrustedSessionIngress,
            connection: PostgresConnection,
            output_connection: PostgresConnection,
            resolver: SecretResolver,
            deadline: tokio::time::Instant,
        ) -> Result<SessionResponse, DispatchError> {
            dispatch_bootstrap_with_dispatcher(
                &self.dispatcher,
                request,
                bound,
                ingress,
                connection,
                output_connection,
                resolver,
                deadline,
            )
            .await
        }
    }
}

#[cfg(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
pub(crate) struct ApplicationPorts {
    subject: Arc<crate::identity::audience::ServerVerifiedSubject>,
    ingress: Arc<TrustedSessionIngress>,
    connection: crate::postgres::PostgresConnection,
    output_connection: crate::postgres::PostgresConnection,
    resolver: crate::secret_resolver::SecretResolver,
    delivery: Arc<std::sync::Mutex<Option<crate::identity::session::PrivateCookieHeaders>>>,
}
#[cfg(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
pub(super) async fn execute_application(
    ports: ApplicationPorts,
    request_id: &str,
    request_key: &str,
    deadline: tokio::time::Instant,
) -> Result<
    (Vec<u8>, Option<crate::postgres::unit_of_work::CommitStatus>),
    super::execution::ExecutionError,
> {
    use super::execution::{ExecutionError, ExecutionErrorKind};
    use crate::{
        identity::{session::plan_isolated_application_establish, store::CookiePreflight},
        postgres::unit_of_work::CommitStatus,
    };
    use sha2::{Digest, Sha256};
    let ApplicationPorts {
        subject,
        ingress,
        connection,
        output_connection,
        mut resolver,
        delivery,
    } = ports;
    let refused = || ExecutionError::new(ExecutionErrorKind::PolicyDenied);
    // The only secret resolution occurs before opening SQL UOW/locks.
    let service = PreparedSessionMac::prepare(
        CookiePreflight::from_ingress(&ingress).map_err(|_| refused())?,
        &mut resolver,
    )
    .map_err(|_| refused())?;
    let mut uow = IdentityUnitOfWork::begin_isolated(connection, deadline)
        .await
        .map_err(ExecutionError::transaction_error)?;
    let (resolved, sources) = uow
        .resolve_application(&subject)
        .await
        .map_err(ExecutionError::transaction_error)?;
    let config = uow
        .cookie_configuration(&sources, &ingress)
        .map_err(ExecutionError::transaction_error)?;
    let clock = uow
        .db_utc()
        .await
        .map_err(ExecutionError::transaction_error)?;
    let (change, pending) = plan_isolated_application_establish(
        &uow, &resolved, &subject, &sources, &clock, &ingress, &service, &config,
    )
    .map_err(|_| refused())?;
    let mut key = Sha256::new();
    key.update(b"DEV10/APPLICATION/KEY/v1\0");
    key.update((request_key.len() as u64).to_be_bytes());
    key.update(request_key.as_bytes());
    let key: [u8; 32] = key.finalize().into();
    let mut payload = Sha256::new();
    payload.update(b"DEV10/APPLICATION/PAYLOAD/v1\0");
    payload.update(subject.context_id().as_bytes());
    let payload: [u8; 32] = payload.finalize().into();
    let completion = uow
        .write_isolated_application_session(
            change, &resolved, &sources, &subject, &ingress, key, payload, &service, &config,
        )
        .await
        .map_err(ExecutionError::transaction_error)?;
    let receipt = uow
        .commit_current(completion, &subject, &ingress, None, &service)
        .await
        .map_err(ExecutionError::transaction_error)?;
    let confirmed = || ExecutionError::confirmed_output_failure();
    let mut output = IdentityUnitOfWork::begin_isolated(output_connection, deadline)
        .await
        .map_err(|_| confirmed())?;
    let sources = output
        .lock_identity_sources(&subject)
        .await
        .map_err(|_| confirmed())?;
    let locked = output
        .lock_session(receipt.session_id())
        .await
        .map_err(|_| confirmed())?
        .ok_or_else(confirmed)?;
    let clock = output.db_utc().await.map_err(|_| confirmed())?;
    let config = output
        .cookie_configuration(&sources, &ingress)
        .map_err(|_| confirmed())?;
    let headers = pending
        .release(
            &receipt, &output, &sources, &locked, &clock, &ingress, &service, &config,
        )
        .map_err(|_| confirmed())?;
    output.rollback().await.map_err(|_| confirmed())?;
    let wire=serde_json::to_vec(&serde_json::json!({"request_id":request_id,"scope_id":"dev10.fixture.tenant.a","result":{"receipt_id":receipt.receipt_id(),"session_id":receipt.session_id(),"version":receipt.session_version()}})).map_err(|_|confirmed())?;
    // Held privately until SAME Dispatcher has checked result schema, envelope,
    // current policy, selected registration and deadline. Error drops the slot.
    *delivery.lock().map_err(|_| confirmed())? = Some(headers);
    Ok((wire, Some(CommitStatus::Confirmed)))
}

#[cfg(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
pub(crate) struct RevokePorts<'operation> {
    uow: IdentityUnitOfWork,
    sources: CurrentSources,
    context: Arc<SessionCurrentContext>,
    subject: Arc<crate::identity::audience::ServerVerifiedSubject>,
    ingress: Arc<TrustedSessionIngress>,
    service: &'operation PreparedSessionMac<'operation>,
    request_key: String,
}
#[cfg(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
pub(super) async fn execute_revoke(
    ports: RevokePorts<'_>,
    request_id: &str,
    _deadline: tokio::time::Instant,
) -> Result<
    (Vec<u8>, Option<crate::postgres::unit_of_work::CommitStatus>),
    super::execution::ExecutionError,
> {
    use super::execution::{ExecutionError, ExecutionErrorKind};
    use sha2::{Digest, Sha256};
    let RevokePorts {
        mut uow,
        sources,
        context,
        subject,
        ingress,
        service,
        request_key,
    } = ports;
    let clock = uow
        .db_utc()
        .await
        .map_err(ExecutionError::transaction_error)?;
    context
        .check_same_uow(&uow, &clock)
        .map_err(|_| ExecutionError::new(ExecutionErrorKind::BindingMismatch))?;
    let config = uow
        .cookie_configuration(&sources, &ingress)
        .map_err(ExecutionError::transaction_error)?;
    let change = crate::identity::session::plan_revoke(&uow, &context.authenticated, &clock)
        .map_err(|_| ExecutionError::new(ExecutionErrorKind::PolicyDenied))?;
    let mut key = Sha256::new();
    key.update(b"DEV10/REVOKE/KEY/v1\0");
    key.update((request_key.len() as u64).to_be_bytes());
    key.update(request_key.as_bytes());
    let key: [u8; 32] = key.finalize().into();
    let mut payload = Sha256::new();
    payload.update(b"DEV10/REVOKE/PAYLOAD/v1\0");
    payload.update(context.session_id().as_bytes());
    let payload: [u8; 32] = payload.finalize().into();
    let completion = uow
        .write_session_update(
            change, &sources, &subject, &ingress, key, payload, service, &config,
        )
        .await
        .map_err(ExecutionError::transaction_error)?;
    let receipt = uow
        .commit_current(completion, &subject, &ingress, None, service)
        .await
        .map_err(ExecutionError::transaction_error)?;
    let wire=serde_json::to_vec(&serde_json::json!({"request_id":request_id,"scope_id":context.scope_id(),"result":{"receipt_id":receipt.receipt_id(),"session_id":receipt.session_id(),"version":receipt.session_version()}})).map_err(|_|ExecutionError::confirmed_output_failure())?;
    Ok((
        wire,
        Some(crate::postgres::unit_of_work::CommitStatus::Confirmed),
    ))
}

#[cfg(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
enum ConsumedCredentialProof {
    Replay(crate::identity::session::RefreshReplay),
    Revoke(crate::identity::session::SessionCommitGuard),
}
/// Distinct consumed-credential evidence, NEVER a manufactured AuthenticatedSession.
#[cfg(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
pub(crate) struct ConsumedRefreshContext {
    proof: ConsumedCredentialProof,
    binding: UowBinding,
    ingress: Arc<TrustedSessionIngress>,
    actor: String,
    session: String,
    scope: String,
}
#[cfg(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
impl ConsumedRefreshContext {
    fn authenticate(
        uow: &IdentityUnitOfWork,
        sources: &CurrentSources,
        locked: &LockedSessionRows,
        history: &crate::identity::store::LockedRefreshUse,
        clock: &DbUtc,
        ingress: Arc<TrustedSessionIngress>,
        frame: &PrivateCookieFrame,
        service: &PreparedSessionMac<'_>,
        config: &CookieConfiguration,
        key: [u8; 32],
        payload: [u8; 32],
    ) -> Result<Self, SessionGatewayError> {
        use crate::identity::session::{RefreshReuseDisposition, plan_consumed_refresh};
        // The actual owner HMAC/current-source/ledger check MUST precede this seal.
        let disposition = plan_consumed_refresh(
            uow, sources, locked, history, clock, &ingress, frame, service, config, key, payload,
        )
        .map_err(|_| SessionGatewayError::InvalidCredential)?;
        let proof = match disposition {
            RefreshReuseDisposition::Replay(marker) => ConsumedCredentialProof::Replay(marker),
            RefreshReuseDisposition::Revoke(plan) => ConsumedCredentialProof::Revoke(
                plan.retain_commit_guard(uow)
                    .map_err(|_| SessionGatewayError::BindingMismatch)?,
            ),
        };
        let row = locked.row();
        if row.scope_kind != "TENANT"
            || row.tenant_id.as_deref() != Some("dev10.fixture.tenant.a")
            || row.authority_class != "MEMBER"
            || row.purpose != "STANDARD"
            || ingress.provenance()
                != crate::identity::audience::SourceProvenance::IsolatedNonProduction
        {
            return Err(SessionGatewayError::PurposeDenied);
        }
        Ok(Self {
            proof,
            binding: uow.binding(),
            ingress,
            actor: row.subject_id.clone(),
            session: row.id.clone(),
            scope: "dev10.fixture.tenant.a".to_owned(),
        })
    }
    pub(crate) fn actor_id(&self) -> &str {
        &self.actor
    }
    pub(crate) fn scope_id(&self) -> &str {
        &self.scope
    }
    pub(crate) fn require_current(&self) -> Result<(), SessionGatewayError> {
        let now = chrono::DateTime::<chrono::Utc>::from(std::time::SystemTime::now());
        self.ingress
            .ensure_current(now)
            .map_err(|_| SessionGatewayError::StaleSession)?;
        match &self.proof {
            ConsumedCredentialProof::Replay(marker)
                if marker.session_id().as_str() != self.session =>
            {
                Err(SessionGatewayError::BindingMismatch)
            }
            _ => Ok(()),
        }
    }
    fn check_same_uow(
        &self,
        uow: &IdentityUnitOfWork,
        clock: &DbUtc,
    ) -> Result<(), SessionGatewayError> {
        if !uow.matches_binding(&self.binding) || !uow.matches_binding(clock.binding()) {
            return Err(SessionGatewayError::BindingMismatch);
        }
        self.ingress
            .ensure_current(clock.value())
            .map_err(|_| SessionGatewayError::StaleSession)
    }
}
#[cfg(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
impl fmt::Debug for ConsumedRefreshContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ConsumedRefreshContext([REDACTED])")
    }
}

#[cfg(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
enum RefreshAdmission {
    Current(Arc<SessionCurrentContext>),
    Consumed(Arc<ConsumedRefreshContext>),
}
#[cfg(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
enum CheckedRefreshDelivery {
    Rotated(crate::identity::session::PrivateCookieHeaders),
    Replay,
    Revoked,
}
#[cfg(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
pub(crate) struct RefreshPorts<'operation> {
    uow: IdentityUnitOfWork,
    sources: CurrentSources,
    locked: LockedSessionRows,
    history: Option<crate::identity::store::LockedRefreshUse>,
    frame: PrivateCookieFrame,
    admission: RefreshAdmission,
    subject: Arc<crate::identity::audience::ServerVerifiedSubject>,
    ingress: Arc<TrustedSessionIngress>,
    service: &'operation PreparedSessionMac<'operation>,
    output_connection: crate::postgres::PostgresConnection,
    delivery: Arc<std::sync::Mutex<Option<CheckedRefreshDelivery>>>,
    key: [u8; 32],
    payload: [u8; 32],
}
#[cfg(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
fn refresh_digests(request_key: &str, session_id: &str) -> ([u8; 32], [u8; 32]) {
    use sha2::{Digest, Sha256};
    let mut key = Sha256::new();
    key.update(b"DEV10/REFRESH/KEY/v1\0");
    key.update((request_key.len() as u64).to_be_bytes());
    key.update(request_key.as_bytes());
    let mut payload = Sha256::new();
    payload.update(b"DEV10/REFRESH/PAYLOAD/v1\0");
    payload.update((session_id.len() as u64).to_be_bytes());
    payload.update(session_id.as_bytes());
    (key.finalize().into(), payload.finalize().into())
}
#[cfg(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
pub(super) async fn execute_refresh(
    ports: RefreshPorts<'_>,
    request_id: &str,
    deadline: tokio::time::Instant,
) -> Result<
    (Vec<u8>, Option<crate::postgres::unit_of_work::CommitStatus>),
    super::execution::ExecutionError,
> {
    use super::execution::{ExecutionError, ExecutionErrorKind};
    use crate::{
        identity::session::{RefreshReuseDisposition, plan_consumed_refresh, plan_refresh},
        postgres::unit_of_work::CommitStatus,
    };
    let RefreshPorts {
        mut uow,
        sources,
        locked,
        history,
        frame,
        admission,
        subject,
        ingress,
        service,
        output_connection,
        delivery,
        key,
        payload,
    } = ports;
    let clock = uow
        .db_utc()
        .await
        .map_err(ExecutionError::transaction_error)?;
    let denied = || ExecutionError::new(ExecutionErrorKind::PolicyDenied);
    let scope = match &admission {
        RefreshAdmission::Current(context) => {
            context.check_same_uow(&uow, &clock).map_err(|_| denied())?;
            context.scope_id().to_owned()
        }
        RefreshAdmission::Consumed(context) => {
            context.check_same_uow(&uow, &clock).map_err(|_| denied())?;
            context.scope_id().to_owned()
        }
    };
    let config = uow
        .cookie_configuration(&sources, &ingress)
        .map_err(ExecutionError::transaction_error)?;
    let (receipt_id, session_id, version, generation, outcome, commit) = match admission {
        RefreshAdmission::Current(_) => {
            let (change, pending) = plan_refresh(
                &uow, &sources, &locked, &clock, &ingress, &frame, service, &config, key, payload,
            )
            .map_err(|_| denied())?;
            let generation =
                crate::identity::principal::positive_to_pg_i64(&change.record().refresh_generation)
                    .map_err(|_| denied())?;
            let completion = uow
                .write_session_update(
                    change, &sources, &subject, &ingress, key, payload, service, &config,
                )
                .await
                .map_err(ExecutionError::transaction_error)?;
            let receipt = uow
                .commit_current(completion, &subject, &ingress, None, service)
                .await
                .map_err(ExecutionError::transaction_error)?;
            let confirmed = || ExecutionError::confirmed_output_failure();
            let mut output = IdentityUnitOfWork::begin_isolated(output_connection, deadline)
                .await
                .map_err(|_| confirmed())?;
            let sources = output
                .lock_identity_sources(&subject)
                .await
                .map_err(|_| confirmed())?;
            let row = output
                .lock_session(receipt.session_id())
                .await
                .map_err(|_| confirmed())?
                .ok_or_else(confirmed)?;
            let clock = output.db_utc().await.map_err(|_| confirmed())?;
            let config = output
                .cookie_configuration(&sources, &ingress)
                .map_err(|_| confirmed())?;
            let headers = pending
                .release(
                    &receipt, &output, &sources, &row, &clock, &ingress, service, &config,
                )
                .map_err(|_| confirmed())?;
            output.rollback().await.map_err(|_| confirmed())?;
            *delivery.lock().map_err(|_| confirmed())? =
                Some(CheckedRefreshDelivery::Rotated(headers));
            (
                receipt.receipt_id().to_owned(),
                receipt.session_id().to_owned(),
                receipt.session_version(),
                generation,
                "ROTATED",
                Some(CommitStatus::Confirmed),
            )
        }
        RefreshAdmission::Consumed(_) => {
            let history =
                history.ok_or_else(|| ExecutionError::new(ExecutionErrorKind::PortUnavailable))?;
            // Re-authenticate actual old HMAC/current source at the handler's fresh
            // DB time. Merely selecting a consumed generation never authorizes.
            match plan_consumed_refresh(
                &uow, &sources, &locked, &history, &clock, &ingress, &frame, service, &config, key,
                payload,
            )
            .map_err(|_| denied())?
            {
                RefreshReuseDisposition::Replay(marker) => {
                    let saved = uow
                        .saved_refresh_result(marker, &history, &sources)
                        .await
                        .map_err(ExecutionError::transaction_error)?;
                    uow.rollback()
                        .await
                        .map_err(ExecutionError::transaction_error)?;
                    *delivery.lock().map_err(|_| denied())? = Some(CheckedRefreshDelivery::Replay);
                    (
                        saved.receipt_id().to_owned(),
                        saved.session_id().to_owned(),
                        saved.session_version(),
                        saved.generation(),
                        "REPLAY",
                        Some(CommitStatus::NotAttempted),
                    )
                }
                RefreshReuseDisposition::Revoke(change) => {
                    let generation = crate::identity::principal::positive_to_pg_i64(
                        &change.record().refresh_generation,
                    )
                    .map_err(|_| denied())?;
                    let completion = uow
                        .write_session_update(
                            change, &sources, &subject, &ingress, key, payload, service, &config,
                        )
                        .await
                        .map_err(ExecutionError::transaction_error)?;
                    let receipt = uow
                        .commit_current(completion, &subject, &ingress, None, service)
                        .await
                        .map_err(ExecutionError::transaction_error)?;
                    *delivery
                        .lock()
                        .map_err(|_| ExecutionError::confirmed_output_failure())? =
                        Some(CheckedRefreshDelivery::Revoked);
                    (
                        receipt.receipt_id().to_owned(),
                        receipt.session_id().to_owned(),
                        receipt.session_version(),
                        generation,
                        "REVOKED",
                        Some(CommitStatus::Confirmed),
                    )
                }
            }
        }
    };
    let wire=serde_json::to_vec(&serde_json::json!({"request_id":request_id,"scope_id":scope,"result":{"receipt_id":receipt_id,"session_id":session_id,"version":version,"generation":generation,"outcome":outcome}})).map_err(|_|if commit==Some(CommitStatus::Confirmed){ExecutionError::confirmed_output_failure()}else{ExecutionError::new(ExecutionErrorKind::InvalidOutput)})?;
    Ok((wire, commit))
}
