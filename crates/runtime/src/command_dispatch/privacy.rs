//! Isolated DEV-22 Privacy, Export & Restore Barrier dispatch harness over
//! the real Registry, Dispatcher, PolicySource, SessionGateway, and IdentityUnitOfWork.
//! OP sessions are strictly rejected at PolicySource::admit (`WrongRealm`).
use super::{
    dispatcher::{DispatchError, DispatchRequest, DispatchResponse, Dispatcher},
    execution::{self, ExecutionError, ExecutionErrorKind, ExecutionPorts},
    identity_session::{SessionCurrentContext, SessionGateway},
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
    op_case::session::OpSessionHandle,
    postgres::{PostgresConnection, unit_of_work::CommitStatus},
    privacy::{
        authority::VerifiedPrivacyActor,
        model::{ExternalPrivacyControlState, PrivacyError},
        service::PrivacyRequest,
    },
    secret_resolver::SecretResolver,
};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

pub const COMMAND: &str = "dev22.fixture.privacy.execute.v1";

pub(crate) struct PrivacyPorts {
    pub(crate) uow: IdentityUnitOfWork,
    pub(crate) actor: VerifiedActor,
    pub(crate) privacy_actor: VerifiedPrivacyActor,
    pub(crate) context: Arc<SessionCurrentContext>,
    pub(crate) storage_root: PathBuf,
    pub(crate) control_backup: Arc<Mutex<Option<ExternalPrivacyControlState>>>,
}

pub struct PrivacyHarness {
    dispatcher: Dispatcher,
    storage_root: PathBuf,
    control_backup: Arc<Mutex<Option<ExternalPrivacyControlState>>>,
}

impl PrivacyHarness {
    pub fn fixture(storage_root: PathBuf) -> Result<Self, RegistryError> {
        let invalid = || RegistryError::InvalidDescriptor;
        let reg = execution::privacy_registration().map_err(|_| invalid())?;
        let snapshot =
            RegistryCandidate::build(vec![reg])?.into_snapshot("1".parse().expect("constant"));
        Ok(Self {
            dispatcher: Dispatcher::from_snapshot(Arc::new(snapshot)),
            storage_root,
            control_backup: Arc::new(Mutex::new(None)),
        })
    }

    pub fn storage_root(&self) -> &Path {
        &self.storage_root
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
        let sources = match uow.lock_identity_sources(&subject).await {
            Ok(v) => v,
            Err(e) => {
                let _ = uow.rollback().await;
                return Err(prepared.refuse_transaction(e));
            }
        };
        let session = match uow.lock_session(frame.session_id().as_str()).await {
            Ok(Some(v)) => v,
            Ok(None) => {
                let _ = uow.rollback().await;
                return Err(prepared.refuse_policy());
            }
            Err(e) => {
                let _ = uow.rollback().await;
                return Err(prepared.refuse_transaction(e));
            }
        };
        let clock = match uow.db_utc().await {
            Ok(v) => v,
            Err(e) => {
                let _ = uow.rollback().await;
                return Err(prepared.refuse_transaction(e));
            }
        };
        let config = match uow.cookie_configuration(&sources, &ingress) {
            Ok(v) => v,
            Err(e) => {
                let _ = uow.rollback().await;
                return Err(prepared.refuse_transaction(e));
            }
        };
        let context = match SessionGateway::unavailable().authenticate_current(
            &uow,
            &sources,
            &session,
            &clock,
            Arc::clone(&ingress),
            &frame,
            &service,
            &config,
        ) {
            Ok(v) => Arc::new(v),
            Err(_) => {
                let _ = uow.rollback().await;
                return Err(prepared.refuse_policy());
            }
        };
        let actor = match context.mfa_actor(&uow) {
            Ok(v) => v,
            Err(_) => {
                let _ = uow.rollback().await;
                return Err(prepared.refuse_policy());
            }
        };
        let privacy_actor = VerifiedPrivacyActor::from_session_ctx(&context);

        let source = PolicySource::session_shared(Arc::clone(&context));
        let ports = ExecutionPorts::Privacy(Box::new(PrivacyPorts {
            uow,
            actor,
            privacy_actor,
            context,
            storage_root: self.storage_root.clone(),
            control_backup: Arc::clone(&self.control_backup),
        }));
        self.dispatcher
            .dispatch_prepared_byob(prepared, &source, ports, deadline)
            .await
    }

    /// Authenticates a genuine DEV-21 OP Session (`OpServerContext`) and submits
    /// it through the real `Dispatcher` onto the product privacy lane, proving
    /// fail-closed realm separation (`PolicyError::WrongRealm` ->
    /// `DispatchErrorCode::Forbidden`, `handler_calls == 0`, `execution_entered == false`).
    pub(crate) async fn dispatch_with_op_session(
        &self,
        request: DispatchRequest,
        session_handle: &OpSessionHandle,
        connection: PostgresConnection,
        mut resolver: SecretResolver,
        deadline: tokio::time::Instant,
    ) -> Result<DispatchResponse, DispatchError> {
        let prepared = self.dispatcher.prepare(request)?;
        if prepared.command_id() != COMMAND {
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
        let source = PolicySource::op_session(ctx);
        let outcome = self
            .dispatcher
            .dispatch_prepared_byob(prepared, &source, ExecutionPorts::read_only(), deadline)
            .await;
        let _ = uow.rollback().await;
        outcome
    }
}

fn map_privacy_error(error: PrivacyError) -> ExecutionError {
    match error {
        PrivacyError::InvalidRequest => ExecutionError::new(ExecutionErrorKind::InvalidInput),
        PrivacyError::StorageUnavailable | PrivacyError::ControlUnavailable => {
            ExecutionError::new(ExecutionErrorKind::PortUnavailable)
        }
        PrivacyError::Unauthenticated
        | PrivacyError::Forbidden
        | PrivacyError::WrongRealm
        | PrivacyError::PurposeDenied
        | PrivacyError::RestoreLocked
        | PrivacyError::StaleGeneration
        | PrivacyError::QuorumIncomplete
        | PrivacyError::VersionConflict
        | PrivacyError::IdempotencyConflict
        | PrivacyError::Expired
        | PrivacyError::NotFound
        | PrivacyError::InvalidState
        | PrivacyError::RetentionActive
        | PrivacyError::RedactionViolation
        | PrivacyError::ExportQuotaExceeded
        | PrivacyError::ReceiptLimitExceeded => ExecutionError::new(ExecutionErrorKind::PolicyDenied),
    }
}

pub(crate) async fn execute(
    mut p: PrivacyPorts,
    id: &str,
    argument: &str,
) -> Result<(Vec<u8>, Option<CommitStatus>), ExecutionError> {
    let request: PrivacyRequest = match serde_json::from_str(argument) {
        Ok(v) => v,
        Err(_) => {
            let _ = p.uow.rollback().await;
            return Err(ExecutionError::new(ExecutionErrorKind::InvalidInput));
        }
    };
    let mut locked = match crate::mfa::store::lock(&mut p.uow, &p.actor).await {
        Ok(v) => v,
        Err(_) => {
            let _ = p.uow.rollback().await;
            return Err(ExecutionError::new(ExecutionErrorKind::PortUnavailable));
        }
    };
    let receipt = match crate::mfa::service::fresh("privacy") {
        Ok(v) => v,
        Err(_) => {
            let _ = p.uow.rollback().await;
            return Err(ExecutionError::new(ExecutionErrorKind::PolicyDenied));
        }
    };
    let outcome = match crate::privacy::service::execute_command(
        &mut p.uow,
        &mut locked,
        &p.storage_root,
        &p.control_backup,
        &p.privacy_actor,
        request,
        false,
    )
    .await
    {
        Ok(v) => v,
        Err(e) => {
            let _ = p.uow.rollback().await;
            return Err(map_privacy_error(e));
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
    // Bound the COMPLETE escaped wire before any commit; never commit a write
    // whose result cannot pass this exact route's 64KiB transport contract.
    let wire = match serde_json::to_vec(&serde_json::json!({
        "request_id": id,
        "scope_id": p.context.scope_id(),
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
        let (completion, _receipt) = match crate::mfa::store::write(
            &mut p.uow,
            &p.actor,
            locked,
            "PRIVACY_FUNCTIONAL",
            receipt,
        )
        .await
        {
            Ok(v) => v,
            Err(_) => {
                let _ = p.uow.rollback().await;
                return Err(ExecutionError::new(ExecutionErrorKind::PolicyDenied));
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
    use std::path::PathBuf;

    #[test]
    fn privacy_registration_constructs_actual_harness() {
        // Configuration only: no actor, Session, policy allow, DB or scenario.
        assert!(super::PrivacyHarness::fixture(PathBuf::from("/tmp/dev22-privacy-unit")).is_ok());
    }
}
