//! Isolated OP_AUTH, OP_CASE, and OP_CASE_READ dispatch harness over the real
//! Registry, Dispatcher, PolicySource, and IdentityUnitOfWork.
//! Tenant Sessions are strictly rejected at PolicySource::admit (`WrongRealm`).
use super::{
    dispatcher::{DispatchError, DispatchRequest, DispatchResponse, Dispatcher},
    execution::{self, ExecutionError, ExecutionErrorKind, ExecutionPorts},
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
    mfa::{shared::MfaError, store::LockedMfa},
    op_case::session::{OpInitiatorHandle, OpServerContext, OpSessionHandle},
    postgres::{PostgresConnection, unit_of_work::CommitStatus},
    secret_resolver::SecretResolver,
};
use std::sync::{Arc, Mutex};

pub const AUTH_COMMAND: &str = "dev21.fixture.op.auth.v1";
pub const CASE_COMMAND: &str = "dev21.fixture.op.case.v1";
pub const READ_COMMAND: &str = "dev21.fixture.op.case.read.v1";

pub(crate) struct OpAuthPorts {
    pub(crate) uow: IdentityUnitOfWork,
    pub(crate) mac_key: Vec<u8>,
    pub(crate) init_handle: Option<(OpInitiatorHandle, String)>,
    pub(crate) session_handle: Option<OpSessionHandle>,
    pub(crate) out_init: Arc<Mutex<Option<(OpInitiatorHandle, String)>>>,
    pub(crate) out_session: Arc<Mutex<Option<OpSessionHandle>>>,
}

pub(crate) struct OpCasePorts {
    pub(crate) uow: IdentityUnitOfWork,
    pub(crate) locked: LockedMfa,
    pub(crate) ctx: Arc<OpServerContext>,
    pub(crate) mac_key: Vec<u8>,
    pub(crate) init_handle: Option<(OpInitiatorHandle, String)>,
    pub(crate) out_init: Arc<Mutex<Option<(OpInitiatorHandle, String)>>>,
}

pub(crate) struct OpCaseReadPorts {
    pub(crate) uow: IdentityUnitOfWork,
    pub(crate) locked: LockedMfa,
    pub(crate) ctx: Arc<OpServerContext>,
    pub(crate) mac_key: Vec<u8>,
}

pub struct OpCaseHarness {
    dispatcher: Dispatcher,
}

impl OpCaseHarness {
    pub fn fixture() -> Result<Self, RegistryError> {
        let invalid = || RegistryError::InvalidDescriptor;
        let regs = vec![
            execution::op_auth_registration().map_err(|_| invalid())?,
            execution::op_case_registration().map_err(|_| invalid())?,
            execution::op_case_read_registration().map_err(|_| invalid())?,
        ];
        let snapshot =
            RegistryCandidate::build(regs)?.into_snapshot("1".parse().expect("constant"));
        Ok(Self {
            dispatcher: Dispatcher::from_snapshot(Arc::new(snapshot)),
        })
    }

    #[allow(clippy::type_complexity)]
    pub(crate) async fn dispatch_auth(
        &self,
        request: DispatchRequest,
        connection: PostgresConnection,
        mut resolver: SecretResolver,
        init_handle: Option<(OpInitiatorHandle, String)>,
        session_handle: Option<OpSessionHandle>,
        deadline: tokio::time::Instant,
    ) -> Result<
        (
            DispatchResponse,
            Option<(OpInitiatorHandle, String)>,
            Option<OpSessionHandle>,
        ),
        DispatchError,
    > {
        let prepared = self.dispatcher.prepare(request)?;
        if prepared.command_id() != AUTH_COMMAND {
            return Err(prepared.refuse_forbidden());
        }
        let mac_key = crate::op_case::shared::resolve_op_mac_key(&mut resolver)
            .map_err(|_| prepared.refuse_policy())?;
        let uow = IdentityUnitOfWork::begin_isolated(connection, deadline)
            .await
            .map_err(|e| prepared.refuse_transaction(e))?;
        let out_init = Arc::new(Mutex::new(None));
        let out_session = Arc::new(Mutex::new(None));
        let source = PolicySource::op_auth();
        let ports = ExecutionPorts::OpAuth(Box::new(OpAuthPorts {
            uow,
            mac_key,
            init_handle,
            session_handle,
            out_init: Arc::clone(&out_init),
            out_session: Arc::clone(&out_session),
        }));
        let response = self
            .dispatcher
            .dispatch_prepared_op(prepared, &source, ports, deadline)
            .await?;
        let delivered_init = out_init.lock().ok().and_then(|mut g| g.take());
        let delivered_session = out_session.lock().ok().and_then(|mut g| g.take());
        Ok((response, delivered_init, delivered_session))
    }

    pub(crate) async fn dispatch_case(
        &self,
        request: DispatchRequest,
        session_handle: &OpSessionHandle,
        connection: PostgresConnection,
        mut resolver: SecretResolver,
        init_handle: Option<(OpInitiatorHandle, String)>,
        deadline: tokio::time::Instant,
    ) -> Result<(DispatchResponse, Option<(OpInitiatorHandle, String)>), DispatchError> {
        let prepared = self.dispatcher.prepare(request)?;
        if prepared.command_id() != CASE_COMMAND {
            return Err(prepared.refuse_forbidden());
        }
        let mac_key = crate::op_case::shared::resolve_op_mac_key(&mut resolver)
            .map_err(|_| prepared.refuse_policy())?;
        let mut uow = IdentityUnitOfWork::begin_isolated(connection, deadline)
            .await
            .map_err(|e| prepared.refuse_transaction(e))?;
        let mut locked = match crate::mfa::store::lock_op(&mut uow).await {
            Ok(v) => v,
            Err(_) => {
                let _ = uow.rollback().await;
                return Err(prepared.refuse_policy());
            }
        };
        let clock = match uow.db_utc().await {
            Ok(v) => v,
            Err(e) => {
                let _ = uow.rollback().await;
                return Err(prepared.refuse_transaction(e));
            }
        };
        let now = clock.value().timestamp();
        let ctx = match crate::op_case::session::authenticate_session(
            &mut locked.state.op_case,
            &mac_key,
            session_handle,
            now,
            uow.binding(),
        ) {
            Ok(v) => Arc::new(v),
            Err(_) => {
                let _ = uow.rollback().await;
                return Err(prepared.refuse_forbidden());
            }
        };
        let source = PolicySource::op_session(Arc::clone(&ctx));
        let out_init = Arc::new(Mutex::new(None));
        let ports = ExecutionPorts::OpCase(Box::new(OpCasePorts {
            uow,
            locked,
            ctx,
            mac_key,
            init_handle,
            out_init: Arc::clone(&out_init),
        }));
        let response = self
            .dispatcher
            .dispatch_prepared_op(prepared, &source, ports, deadline)
            .await?;
        let delivered_init = out_init.lock().ok().and_then(|mut g| g.take());
        Ok((response, delivered_init))
    }

    pub(crate) async fn dispatch_read(
        &self,
        request: DispatchRequest,
        session_handle: &OpSessionHandle,
        connection: PostgresConnection,
        mut resolver: SecretResolver,
        deadline: tokio::time::Instant,
    ) -> Result<DispatchResponse, DispatchError> {
        let prepared = self.dispatcher.prepare(request)?;
        if prepared.command_id() != READ_COMMAND {
            return Err(prepared.refuse_forbidden());
        }
        let mac_key = crate::op_case::shared::resolve_op_mac_key(&mut resolver)
            .map_err(|_| prepared.refuse_policy())?;
        let mut uow = IdentityUnitOfWork::begin_isolated(connection, deadline)
            .await
            .map_err(|e| prepared.refuse_transaction(e))?;
        let mut locked = match crate::mfa::store::lock_op(&mut uow).await {
            Ok(v) => v,
            Err(_) => {
                let _ = uow.rollback().await;
                return Err(prepared.refuse_policy());
            }
        };
        let clock = match uow.db_utc().await {
            Ok(v) => v,
            Err(e) => {
                let _ = uow.rollback().await;
                return Err(prepared.refuse_transaction(e));
            }
        };
        let now = clock.value().timestamp();
        let ctx = match crate::op_case::session::authenticate_session(
            &mut locked.state.op_case,
            &mac_key,
            session_handle,
            now,
            uow.binding(),
        ) {
            Ok(v) => Arc::new(v),
            Err(_) => {
                let _ = uow.rollback().await;
                return Err(prepared.refuse_forbidden());
            }
        };
        let source = PolicySource::op_session(Arc::clone(&ctx));
        let ports = ExecutionPorts::OpCaseRead(Box::new(OpCaseReadPorts {
            uow,
            locked,
            ctx,
            mac_key,
        }));
        self.dispatcher
            .dispatch_prepared_op(prepared, &source, ports, deadline)
            .await
    }

    /// Authenticates an ordinary tenant Session via DEV-10 SessionGateway and
    /// submits it through the real Dispatcher onto an OP lane, proving fail-closed
    /// realm separation (`PolicyError::WrongRealm` -> `DispatchErrorCode::Forbidden`).
    #[allow(clippy::too_many_arguments)]
    pub async fn dispatch_with_tenant_session(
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
        if !matches!(
            prepared.command_id(),
            AUTH_COMMAND | CASE_COMMAND | READ_COMMAND
        ) {
            return Err(prepared.refuse_forbidden());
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
        let source = PolicySource::session_shared(Arc::clone(&context));
        let outcome = self
            .dispatcher
            .dispatch_prepared_op(prepared, &source, ExecutionPorts::read_only(), deadline)
            .await;
        let _ = uow.rollback().await;
        outcome
    }
}

fn map_mfa_error(error: MfaError) -> ExecutionError {
    match error {
        MfaError::InvalidInput => ExecutionError::new(ExecutionErrorKind::InvalidInput),
        MfaError::StorageUnavailable | MfaError::AuthorityUnavailable => {
            ExecutionError::new(ExecutionErrorKind::PortUnavailable)
        }
        MfaError::Denied
        | MfaError::Expired
        | MfaError::Consumed
        | MfaError::NotFound
        | MfaError::Conflict => ExecutionError::new(ExecutionErrorKind::PolicyDenied),
    }
}

pub(crate) async fn execute_auth(
    mut p: OpAuthPorts,
    id: &str,
    argument: &str,
) -> Result<(Vec<u8>, Option<CommitStatus>), ExecutionError> {
    let request: crate::op_case::service::AuthRequest = match serde_json::from_str(argument) {
        Ok(v) => v,
        Err(_) => {
            let _ = p.uow.rollback().await;
            return Err(ExecutionError::new(ExecutionErrorKind::InvalidInput));
        }
    };
    let mut locked = match crate::mfa::store::lock_op(&mut p.uow).await {
        Ok(v) => v,
        Err(e) => {
            let _ = p.uow.rollback().await;
            return Err(map_mfa_error(e));
        }
    };
    let receipt = match crate::mfa::service::fresh("op-auth") {
        Ok(v) => v,
        Err(e) => {
            let _ = p.uow.rollback().await;
            return Err(map_mfa_error(e));
        }
    };
    let outcome = match crate::op_case::service::apply_auth(
        &mut p.uow,
        &mut locked,
        &p.mac_key,
        p.init_handle,
        p.session_handle,
        request,
    )
    .await
    {
        Ok(v) => v,
        Err(e) => {
            let _ = p.uow.rollback().await;
            return Err(map_mfa_error(e));
        }
    };
    let version = if outcome.mutated {
        match locked.version.checked_add(1) {
            Some(v) => v,
            None => {
                let _ = p.uow.rollback().await;
                return Err(ExecutionError::new(ExecutionErrorKind::PolicyDenied));
            }
        }
    } else {
        locked.version
    };
    let wire = match serde_json::to_vec(&serde_json::json!({
        "request_id": id,
        "scope_id": "dev21.op.auth",
        "result": {
            "receipt_id": receipt,
            "version": version,
            "counter": 0,
            "detail": outcome.detail.to_string(),
        }
    })) {
        Ok(w) if w.len() <= 65_536 => w,
        _ => {
            let _ = p.uow.rollback().await;
            return Err(ExecutionError::new(ExecutionErrorKind::InvalidOutput));
        }
    };
    if outcome.mutated {
        let (completion, _receipt) = match crate::mfa::store::write_op(
            &mut p.uow,
            locked,
            "OP_AUTH_FUNCTIONAL",
            receipt,
            &outcome.actor_session,
        )
        .await
        {
            Ok(v) => v,
            Err(e) => {
                let _ = p.uow.rollback().await;
                return Err(map_mfa_error(e));
            }
        };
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
    if let Some(init_delivery) = outcome.init_delivery {
        if let Ok(mut slot) = p.out_init.lock() {
            *slot = Some(init_delivery);
        }
    }
    if let Some(session_delivery) = outcome.session_delivery {
        if let Ok(mut slot) = p.out_session.lock() {
            *slot = Some(session_delivery);
        }
    }
    Ok((
        wire,
        Some(if outcome.mutated {
            CommitStatus::Confirmed
        } else {
            CommitStatus::NotAttempted
        }),
    ))
}

pub(crate) async fn execute_case(
    mut p: OpCasePorts,
    id: &str,
    argument: &str,
) -> Result<(Vec<u8>, Option<CommitStatus>), ExecutionError> {
    let request: crate::op_case::service::CaseRequest = match serde_json::from_str(argument) {
        Ok(v) => v,
        Err(_) => {
            let _ = p.uow.rollback().await;
            return Err(ExecutionError::new(ExecutionErrorKind::InvalidInput));
        }
    };
    let receipt = match crate::mfa::service::fresh("op-case") {
        Ok(v) => v,
        Err(e) => {
            let _ = p.uow.rollback().await;
            return Err(map_mfa_error(e));
        }
    };
    let outcome = match crate::op_case::service::apply_case(
        &mut p.uow,
        &p.ctx,
        &mut p.locked,
        &p.mac_key,
        p.init_handle,
        request,
    )
    .await
    {
        Ok(v) => v,
        Err(e) => {
            let _ = p.uow.rollback().await;
            return Err(map_mfa_error(e));
        }
    };
    let version = if outcome.mutated {
        match p.locked.version.checked_add(1) {
            Some(v) => v,
            None => {
                let _ = p.uow.rollback().await;
                return Err(ExecutionError::new(ExecutionErrorKind::PolicyDenied));
            }
        }
    } else {
        p.locked.version
    };
    let wire = match serde_json::to_vec(&serde_json::json!({
        "request_id": id,
        "scope_id": "dev21.op.case",
        "result": {
            "receipt_id": receipt,
            "version": version,
            "counter": 0,
            "detail": outcome.detail.to_string(),
        }
    })) {
        Ok(w) if w.len() <= 65_536 => w,
        _ => {
            let _ = p.uow.rollback().await;
            return Err(ExecutionError::new(ExecutionErrorKind::InvalidOutput));
        }
    };
    if outcome.mutated {
        let (completion, _receipt) = match crate::mfa::store::write_op(
            &mut p.uow,
            p.locked,
            "OP_CASE_FUNCTIONAL",
            receipt,
            p.ctx.session_id(),
        )
        .await
        {
            Ok(v) => v,
            Err(e) => {
                let _ = p.uow.rollback().await;
                return Err(map_mfa_error(e));
            }
        };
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
    if let Some(init_delivery) = outcome.init_delivery {
        if let Ok(mut slot) = p.out_init.lock() {
            *slot = Some(init_delivery);
        }
    }
    Ok((
        wire,
        Some(if outcome.mutated {
            CommitStatus::Confirmed
        } else {
            CommitStatus::NotAttempted
        }),
    ))
}

pub(crate) async fn execute_read(
    mut p: OpCaseReadPorts,
    id: &str,
    argument: &str,
) -> Result<(Vec<u8>, Option<CommitStatus>), ExecutionError> {
    let request: crate::op_case::service::ReadRequest = match serde_json::from_str(argument) {
        Ok(v) => v,
        Err(_) => {
            let _ = p.uow.rollback().await;
            return Err(ExecutionError::new(ExecutionErrorKind::InvalidInput));
        }
    };
    let receipt = match crate::mfa::service::fresh("op-read") {
        Ok(v) => v,
        Err(e) => {
            let _ = p.uow.rollback().await;
            return Err(map_mfa_error(e));
        }
    };
    let outcome = match crate::op_case::service::apply_read(
        &mut p.uow,
        &p.ctx,
        &mut p.locked,
        &p.mac_key,
        request,
    )
    .await
    {
        Ok(v) => v,
        Err(e) => {
            let _ = p.uow.rollback().await;
            return Err(map_mfa_error(e));
        }
    };
    let version = if outcome.mutated {
        match p.locked.version.checked_add(1) {
            Some(v) => v,
            None => {
                let _ = p.uow.rollback().await;
                return Err(ExecutionError::new(ExecutionErrorKind::PolicyDenied));
            }
        }
    } else {
        p.locked.version
    };
    let wire = match serde_json::to_vec(&serde_json::json!({
        "request_id": id,
        "scope_id": "dev21.op.case",
        "result": {
            "receipt_id": receipt,
            "version": version,
            "counter": 0,
            "detail": outcome.detail.to_string(),
        }
    })) {
        Ok(w) if w.len() <= 65_536 => w,
        _ => {
            let _ = p.uow.rollback().await;
            return Err(ExecutionError::new(ExecutionErrorKind::InvalidOutput));
        }
    };
    if outcome.mutated {
        let (completion, _receipt) = match crate::mfa::store::write_op(
            &mut p.uow,
            p.locked,
            "OP_CASE_READ_AUDIT",
            receipt,
            p.ctx.session_id(),
        )
        .await
        {
            Ok(v) => v,
            Err(e) => {
                let _ = p.uow.rollback().await;
                return Err(map_mfa_error(e));
            }
        };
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
            CommitStatus::Confirmed
        } else {
            CommitStatus::NotAttempted
        }),
    ))
}

#[cfg(test)]
mod tests {
    #[test]
    fn op_case_registration_constructs_actual_harness() {
        assert!(super::OpCaseHarness::fixture().is_ok());
    }
}
