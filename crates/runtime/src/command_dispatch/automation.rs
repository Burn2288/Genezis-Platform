//! Explicit synthetic event operator over the actual current Session gateway.
use super::{
    dispatcher::{DispatchError, DispatchRequest, DispatchResponse, Dispatcher},
    execution::{self, ExecutionError, ExecutionErrorKind, ExecutionPorts},
    identity_session::{SessionCurrentContext, SessionGateway},
    policy::PolicySource,
    registry::{RegistryCandidate, RegistryError},
};
use crate::rule_automation::ledger::CommittedReservation;
use crate::{
    byob::custody::PrivateCustody,
    event_inbox::shared::SyntheticBotAdapter,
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
    collections::BTreeMap,
    path::Path,
    sync::{Arc, Mutex},
};
struct CachedReservation {
    work: CommittedReservation,
    subject: String,
    session: String,
}
type WorkCache = Arc<Mutex<BTreeMap<String, CachedReservation>>>;
pub const COMMAND: &str = "dev19.fixture.automation.execute.v1";
pub struct AutomationHarness {
    dispatcher: Dispatcher,
    adapters: Arc<Adapters>,
    work: WorkCache,
}
use super::rules::Adapters;
pub(crate) struct AutomationPorts {
    pub(crate) uow: IdentityUnitOfWork,
    pub(crate) actor: VerifiedActor,
    pub(crate) context: Arc<SessionCurrentContext>,
    pub(crate) adapters: Arc<Adapters>,
    work: WorkCache,
}
impl AutomationHarness {
    pub fn fixture(root: &Path) -> Result<Self, RegistryError> {
        let invalid = || RegistryError::InvalidDescriptor;
        let reg = execution::automation_registration().map_err(|_| invalid())?;
        let snapshot =
            RegistryCandidate::build(vec![reg])?.into_snapshot("1".parse().expect("constant"));
        Ok(Self {
            dispatcher: Dispatcher::from_snapshot(Arc::new(snapshot)),
            work: Arc::new(Mutex::new(BTreeMap::new())),
            adapters: Arc::new(Adapters {
                custody: PrivateCustody::open(root).map_err(|_| invalid())?,
                ingress: SyntheticBotAdapter::fixture(),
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
        let ports = ExecutionPorts::Automation(Box::new(AutomationPorts {
            uow,
            actor,
            context,
            adapters: Arc::clone(&self.adapters),
            work: Arc::clone(&self.work),
        }));
        self.dispatcher
            .dispatch_prepared_byob(prepared, &source, ports, deadline)
            .await
    }
}
pub(crate) async fn execute(
    mut p: AutomationPorts,
    id: &str,
    argument: &str,
) -> Result<(Vec<u8>, Option<crate::postgres::unit_of_work::CommitStatus>), ExecutionError> {
    let denied = || ExecutionError::new(ExecutionErrorKind::PolicyDenied);
    let request: crate::rule_automation::shared::Request = serde_json::from_str(argument)
        .map_err(|_| ExecutionError::new(ExecutionErrorKind::InvalidInput))?;
    let mut locked = crate::mfa::store::lock(&mut p.uow, &p.actor)
        .await
        .map_err(|_| denied())?;
    let receipt = crate::mfa::service::fresh("automation").map_err(|_| denied())?;
    let outcome = match request {
        crate::rule_automation::shared::Request::Core(request) => {
            let work = if let crate::rule_automation::service::Request::Complete { evaluation_id } =
                &request
            {
                let mut cache = p.work.lock().expect("private E1 cache");
                if cache.get(evaluation_id).is_some_and(|entry| {
                    entry.subject == p.actor.subject_id() && entry.session == p.actor.session_id()
                }) {
                    cache.remove(evaluation_id).map(|entry| entry.work)
                } else {
                    None
                }
            } else {
                None
            };
            crate::rule_automation::service::apply(
                &mut p.uow,
                &p.actor,
                &p.adapters,
                &mut locked,
                request,
                work,
            )
            .await
            .map_err(|_| denied())?
        }
        crate::rule_automation::shared::Request::Kill {
            resource_id,
            expected_epoch,
            enabled,
        } => {
            let clock = p
                .uow
                .db_utc()
                .await
                .map_err(ExecutionError::transaction_error)?;
            let value = crate::rule_automation::kill::set(
                &mut locked.state.automation_kill,
                &locked.state.authority,
                &p.actor,
                &p.uow,
                &resource_id,
                expected_epoch,
                enabled,
                &clock,
            )
            .map_err(|_| denied())?;
            crate::rule_automation::service::Outcome {
                detail: serde_json::json!({"kill":value}),
                mutated: true,
                pending: None,
            }
        }
        crate::rule_automation::shared::Request::KillRead { resource_id } => {
            let clock = p
                .uow
                .db_utc()
                .await
                .map_err(ExecutionError::transaction_error)?;
            let value = crate::rule_automation::kill::read(
                &locked.state.automation_kill,
                &locked.state.authority,
                &p.actor,
                &p.uow,
                &resource_id,
                &clock,
            )
            .map_err(|_| denied())?;
            crate::rule_automation::service::Outcome {
                detail: serde_json::json!({"kill":value}),
                mutated: false,
                pending: None,
            }
        }
    };
    let version = if outcome.mutated {
        locked.version.checked_add(1).ok_or_else(denied)?
    } else {
        locked.version
    };
    let receipt = if outcome.mutated {
        let (completion, receipt) = crate::mfa::store::write(
            &mut p.uow,
            &p.actor,
            locked,
            "AUTOMATION_FUNCTIONAL",
            receipt,
        )
        .await
        .map_err(|_| denied())?;
        let committed = p
            .uow
            .commit_mfa(completion)
            .await
            .map_err(ExecutionError::transaction_error)?;
        if let Some(pending) = outcome.pending {
            let id = pending.handle().evaluation_id.clone();
            let work = pending
                .release(&committed)
                .map_err(|_| ExecutionError::confirmed_output_failure())?;
            p.work.lock().expect("private E1 cache").insert(
                id,
                CachedReservation {
                    work,
                    subject: p.actor.subject_id().into(),
                    session: p.actor.session_id().into(),
                },
            );
        }
        receipt
    } else {
        p.uow
            .rollback()
            .await
            .map_err(ExecutionError::transaction_error)?;
        receipt
    };
    let detail = outcome.detail;
    let wire=serde_json::to_vec(&serde_json::json!({"request_id":id,"scope_id":p.context.scope_id(),"result":{"receipt_id":receipt,"version":version,"counter":0,"detail":detail.to_string()}})).map_err(|_|ExecutionError::confirmed_output_failure())?;
    Ok((
        wire,
        Some(if outcome.mutated {
            crate::postgres::unit_of_work::CommitStatus::Confirmed
        } else {
            crate::postgres::unit_of_work::CommitStatus::NotAttempted
        }),
    ))
}
