//! One descriptor-driven dispatch path. Selectors never supply authority.
use std::{
    fmt,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

use super::{execution, policy, registry};

/// A client selector and opaque, untrusted request body. Debug never captures it.
pub struct DispatchRequest {
    key: registry::CommandKey,
    wire: Vec<u8>,
}
impl DispatchRequest {
    pub fn new(key: registry::CommandKey, wire: Vec<u8>) -> Self {
        Self { key, wire }
    }
}
impl fmt::Debug for DispatchRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DispatchRequest([REDACTED])")
    }
}

/// Closed public classification. Registry inventory and source details are hidden.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DispatchErrorCode {
    InvalidRequest,
    NotFound,
    Forbidden,
    TemporarilyUnavailable,
    VersionConflict,
    IdempotencyConflict,
    AuditUnavailable,
}
/// Knowledge about a LOCAL commit, preserving DEV08 categories exactly.
pub use crate::postgres::unit_of_work::CommitStatus as CommitKnowledge;
/// Internal details can be observed only by the closed isolated facade.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Refusal {
    BodyLimit,
    NoSnapshot,
    Deadline,
    Lookup(registry::RegistryError),
    Input,
    Policy,
    Execution,
    Output,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DispatchStage {
    Received,
    Bounded,
    Selected,
    Validated,
    Admitted,
    ExecutionEntered,
    OutputChecked,
    Released,
}
const TRACE_CAPACITY: usize = 8;
// Diagnostic sequence only: not an ID/token/authority source. Process-local,
// bounded, opaque to request data; no global uniqueness promise.
static CORRELATION: AtomicU64 = AtomicU64::new(1);
/// Fixed milestones only; no request IDs, body, selectors or driver text.
#[derive(Clone)]
pub struct DispatchTrace {
    correlation: u64,
    observer: Option<execution::HandlerObserver>,
    selection: Option<registry::SelectedCommand>,
    stages: [Option<DispatchStage>; TRACE_CAPACITY],
    length: usize,
}
impl DispatchTrace {
    fn new() -> Self {
        Self {
            correlation: CORRELATION.fetch_add(1, Ordering::Relaxed),
            observer: None,
            selection: None,
            stages: [None; TRACE_CAPACITY],
            length: 0,
        }
    }
    fn push(&mut self, stage: DispatchStage) {
        if self.length < TRACE_CAPACITY {
            self.stages[self.length] = Some(stage);
            self.length += 1;
        }
    }
    pub fn correlation_id(&self) -> String {
        format!("dispatch-{:016x}", self.correlation)
    }
    /// Actual selected callback/DEV08 entry count, not execution attempts.
    pub fn handler_calls(&self) -> u64 {
        self.observer.as_ref().map_or(0, |o| o.calls())
    }
    pub fn stages(&self) -> impl Iterator<Item = DispatchStage> + '_ {
        self.stages[..self.length].iter().filter_map(|s| *s)
    }
    /// Entering execution is not evidence that a callback or SQL operation ran.
    pub fn execution_entered(&self) -> bool {
        self.stages().any(|s| s == DispatchStage::ExecutionEntered)
    }
}
impl fmt::Debug for DispatchTrace {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.stages()).finish()
    }
}

pub struct DispatchError {
    code: DispatchErrorCode,
    commit: CommitKnowledge,
    trace: DispatchTrace,
    refusal: Refusal,
}
impl DispatchError {
    pub fn code(&self) -> DispatchErrorCode {
        self.code
    }
    pub fn commit_knowledge(&self) -> CommitKnowledge {
        self.commit
    }
    pub fn trace(&self) -> &DispatchTrace {
        &self.trace
    }
    fn refused(
        code: DispatchErrorCode,
        commit: CommitKnowledge,
        trace: DispatchTrace,
        refusal: Refusal,
    ) -> Self {
        Self {
            code,
            commit,
            trace,
            refusal,
        }
    }
}
impl fmt::Debug for DispatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DispatchError")
            .field("code", &self.code)
            .field("commit", &self.commit)
            .finish_non_exhaustive()
    }
}
impl fmt::Display for DispatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "dispatch {:?}", self.code)
    }
}
impl std::error::Error for DispatchError {}

/// Only an S4-checked result can become a successful response.
pub struct DispatchResponse {
    wire: Vec<u8>,
    commit: CommitKnowledge,
    trace: DispatchTrace,
}
impl DispatchResponse {
    pub fn wire(&self) -> &[u8] {
        &self.wire
    }
    pub(super) fn refuse_output(&self) -> DispatchError {
        DispatchError::refused(
            DispatchErrorCode::TemporarilyUnavailable,
            self.commit,
            self.trace.clone(),
            Refusal::Output,
        )
    }
    pub fn into_wire(self) -> Vec<u8> {
        self.wire
    }
    pub fn commit_knowledge(&self) -> CommitKnowledge {
        self.commit
    }
    pub fn trace(&self) -> &DispatchTrace {
        &self.trace
    }
}
impl fmt::Debug for DispatchResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DispatchResponse")
            .field("body", &"[REDACTED]")
            .field("commit", &self.commit)
            .finish_non_exhaustive()
    }
}

fn execution_code(error: &execution::ExecutionError) -> DispatchErrorCode {
    use crate::postgres::unit_of_work::TransactionErrorKind as T;
    if let Some(kind) = error.transaction_kind() {
        return match kind {
            T::VersionConflict => DispatchErrorCode::VersionConflict,
            T::IdempotencyConflict => DispatchErrorCode::IdempotencyConflict,
            T::RequiredAuditUnavailable => DispatchErrorCode::AuditUnavailable,
            T::ScopeMismatch | T::ReplayDenied | T::RetentionExpired => DispatchErrorCode::NotFound,
            T::PermissionDenied => DispatchErrorCode::Forbidden,
            T::InvalidRequest => DispatchErrorCode::InvalidRequest,
            _ => DispatchErrorCode::TemporarilyUnavailable,
        };
    }
    use execution::ExecutionErrorKind::*;
    match error.kind() {
        InvalidInput => DispatchErrorCode::InvalidRequest,
        PolicyDenied => DispatchErrorCode::Forbidden,
        InvalidSchema | UnsupportedSchema | InvalidOutput | BindingMismatch | PortUnavailable
        | TransactionFailed | DeadlineExceeded => DispatchErrorCode::TemporarilyUnavailable,
    }
}

// Synthetic bound error wire is checked but never exposed as product HTTP DTO.
fn checked_error_code(
    selected: &registry::SelectedCommand,
    error: &execution::ExecutionError,
) -> DispatchErrorCode {
    if execution::validate_error(selected, error).is_ok() {
        execution_code(error)
    } else {
        DispatchErrorCode::TemporarilyUnavailable
    }
}

fn policy_code(error: policy::PolicyError) -> DispatchErrorCode {
    use policy::PolicyError::*;
    match error {
        ForeignScope => DispatchErrorCode::NotFound,
        WrongRealm | Denied | Revoked | Expired | UnsupportedLane => DispatchErrorCode::Forbidden,
        AuthorityUnavailable
        | InvalidPolicy
        | BindingMismatch
        | NotReady
        | CurrentWatermarkUnavailable
        | SourceUnavailable => DispatchErrorCode::TemporarilyUnavailable,
    }
}

// Resource bounds are explicit, finite and cannot be changed by request fields.
const MAX_BODY_BYTES: usize = 16 * 1024;
const MAX_OUTPUT_BYTES: usize = 16 * 1024;

enum RunControl<'a> {
    Ordinary(std::marker::PhantomData<&'a ()>),
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    ChangeAfterAdmission(
        &'a policy::isolated::FixturePolicySource,
        policy::isolated::FixturePolicyChange,
    ),
}
impl RunControl<'_> {
    fn ordinary() -> Self {
        Self::Ordinary(std::marker::PhantomData)
    }
    fn apply(self) -> Result<(), policy::PolicyError> {
        match self {
            Self::Ordinary(_) => Ok(()),
            #[cfg(all(
                feature = "dev07-isolated-harness",
                debug_assertions,
                target_os = "linux"
            ))]
            Self::ChangeAfterAdmission(source, change) => source.transition(change),
        }
    }
}

/// Produced only by the existing bounded Registry/schema checks; no caller factory.
pub(super) struct PreparedDispatch {
    selected: registry::SelectedCommand,
    input: execution::ValidatedInput,
    trace: DispatchTrace,
}
impl PreparedDispatch {
    pub(super) fn command_id(&self) -> &str {
        self.selected.descriptor().key().command_id().as_str()
    }
    pub(super) fn idempotency_key(&self) -> Result<&str, execution::ExecutionError> {
        self.input.idempotency_key()
    }
    pub(super) fn refuse_transaction(
        &self,
        error: crate::postgres::unit_of_work::TransactionError,
    ) -> DispatchError {
        let error = execution::ExecutionError::transaction_error(error);
        DispatchError::refused(
            checked_error_code(&self.selected, &error),
            error
                .commit_status()
                .unwrap_or(CommitKnowledge::NotAttempted),
            self.trace.clone(),
            Refusal::Policy,
        )
    }
    pub(super) fn refuse_policy(&self) -> DispatchError {
        DispatchError::refused(
            DispatchErrorCode::TemporarilyUnavailable,
            CommitKnowledge::NotAttempted,
            self.trace.clone(),
            Refusal::Policy,
        )
    }
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    pub(super) fn refuse_forbidden(&self) -> DispatchError {
        DispatchError::refused(
            DispatchErrorCode::Forbidden,
            CommitKnowledge::NotAttempted,
            self.trace.clone(),
            Refusal::Policy,
        )
    }
}
pub struct Dispatcher {
    snapshot: Option<Arc<registry::RegistrySnapshot>>,
}
impl Dispatcher {
    /// Missing production identity/session/MFA/installer remain unavailable.
    pub fn unavailable() -> Self {
        Self { snapshot: None }
    }
    #[cfg(all(feature="dev07-isolated-harness", debug_assertions, target_os="linux"))]
    pub(super) async fn dispatch_prepared_mfa(&self, prepared:PreparedDispatch, source:&policy::PolicySource, ports:super::mfa::MfaPorts, deadline:tokio::time::Instant) -> Result<DispatchResponse,DispatchError> {
        self.run_prepared(prepared,source,execution::ExecutionPorts::Mfa(Box::new(ports)),deadline,RunControl::ordinary()).await
    }
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    pub(crate) async fn dispatch_prepared_project_team(&self,prepared:PreparedDispatch,source:&policy::PolicySource,ports:super::project_team::ProjectTeamPorts<'_>,deadline:tokio::time::Instant)->Result<DispatchResponse,DispatchError>{
        self.run_prepared(prepared,source,execution::ExecutionPorts::ProjectTeam(Box::new(ports)),deadline,RunControl::ordinary()).await
    }
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    pub(crate) async fn dispatch_prepared_byob(&self,prepared:PreparedDispatch,source:&policy::PolicySource,ports:execution::ExecutionPorts<'_>,deadline:tokio::time::Instant)->Result<DispatchResponse,DispatchError>{self.run_prepared(prepared,source,ports,deadline,RunControl::ordinary()).await}
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    pub(crate) async fn dispatch_prepared_op(&self,prepared:PreparedDispatch,source:&policy::PolicySource,ports:execution::ExecutionPorts<'_>,deadline:tokio::time::Instant)->Result<DispatchResponse,DispatchError>{self.run_prepared(prepared,source,ports,deadline,RunControl::ordinary()).await}
    pub(crate) fn from_snapshot(snapshot: Arc<registry::RegistrySnapshot>) -> Self {
        Self {
            snapshot: Some(snapshot),
        }
    }
    /// Ordinary API never constructs fixture authority or opens a DB connection.
    pub async fn dispatch(
        &self,
        request: DispatchRequest,
    ) -> Result<DispatchResponse, DispatchError> {
        self.run(
            request,
            &policy::PolicySource::unavailable(),
            execution::ExecutionPorts::read_only(),
            tokio::time::Instant::now() + std::time::Duration::from_secs(5),
            RunControl::ordinary(),
        )
        .await
    }
    #[allow(dead_code)]
    pub(crate) async fn dispatch_core_ops_functional(
        &self,
        request: DispatchRequest,
    ) -> Result<DispatchResponse, DispatchError> {
        self.run(
            request,
            &policy::PolicySource::core_ops_functional_tenant(),
            execution::ExecutionPorts::read_only(),
            tokio::time::Instant::now() + std::time::Duration::from_secs(5),
            RunControl::ordinary(),
        )
        .await
    }
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    pub(crate) async fn dispatch_identity_bootstrap(
        &self,
        request: DispatchRequest,
        source: &policy::PolicySource,
        ports: super::identity_session::BootstrapPorts,
        deadline: tokio::time::Instant,
    ) -> Result<DispatchResponse, DispatchError> {
        self.run(
            request,
            source,
            execution::ExecutionPorts::IdentityBootstrap(Box::new(ports)),
            deadline,
            RunControl::ordinary(),
        )
        .await
    }
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    pub(crate) async fn dispatch_identity_application(
        &self,
        request: DispatchRequest,
        source: &policy::PolicySource,
        ports: super::identity_session::ApplicationPorts,
        deadline: tokio::time::Instant,
    ) -> Result<DispatchResponse, DispatchError> {
        self.run(
            request,
            source,
            execution::ExecutionPorts::IdentityApplication(Box::new(ports)),
            deadline,
            RunControl::ordinary(),
        )
        .await
    }
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    pub(super) async fn dispatch_prepared_revoke(
        &self,
        prepared: PreparedDispatch,
        source: &policy::PolicySource,
        ports: super::identity_session::RevokePorts<'_>,
        deadline: tokio::time::Instant,
    ) -> Result<DispatchResponse, DispatchError> {
        self.run_prepared(
            prepared,
            source,
            execution::ExecutionPorts::IdentityRevoke(Box::new(ports)),
            deadline,
            RunControl::ordinary(),
        )
        .await
    }
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    pub(super) async fn dispatch_prepared_refresh(
        &self,
        prepared: PreparedDispatch,
        source: &policy::PolicySource,
        ports: super::identity_session::RefreshPorts<'_>,
        deadline: tokio::time::Instant,
    ) -> Result<DispatchResponse, DispatchError> {
        self.run_prepared(
            prepared,
            source,
            execution::ExecutionPorts::IdentityRefresh(Box::new(ports)),
            deadline,
            RunControl::ordinary(),
        )
        .await
    }
    /// Actual Session admission uses the SAME bounded lookup/schema/policy path.
    /// Missing ordinary action authority still denies before any handler.
    pub(crate) async fn dispatch_session(
        &self,
        request: DispatchRequest,
        context: super::identity_session::SessionCurrentContext,
    ) -> Result<DispatchResponse, DispatchError> {
        self.run(
            request,
            &policy::PolicySource::session(context),
            execution::ExecutionPorts::read_only(),
            tokio::time::Instant::now() + std::time::Duration::from_secs(5),
            RunControl::ordinary(),
        )
        .await
    }
    async fn run(
        &self,
        request: DispatchRequest,
        source: &policy::PolicySource,
        ports: execution::ExecutionPorts<'_>,
        deadline: tokio::time::Instant,
        control: RunControl<'_>,
    ) -> Result<DispatchResponse, DispatchError> {
        let prepared = self.prepare(request)?;
        self.run_prepared(prepared, source, ports, deadline, control)
            .await
    }
    /// Shared bounded selection/schema stage. No authentication/SQL/callback.
    pub(super) fn prepare(
        &self,
        request: DispatchRequest,
    ) -> Result<PreparedDispatch, DispatchError> {
        let mut trace = DispatchTrace::new();
        trace.push(DispatchStage::Received);
        let max_body=MAX_BODY_BYTES;
        #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
        let max_body=if matches!(request.key.command_id().as_str(),"dev18.fixture.rules.execute.v1"|"dev19.fixture.automation.execute.v1"|"dev20.fixture.support.execute.v1"|"dev21.fixture.op.auth.v1"|"dev21.fixture.op.case.v1"|"dev21.fixture.op.case.read.v1"|"dev22.fixture.privacy.execute.v1"){65_536}else{max_body};
        if request.wire.len() > max_body {
            return Err(DispatchError::refused(
                DispatchErrorCode::InvalidRequest,
                CommitKnowledge::NotAttempted,
                trace,
                Refusal::BodyLimit,
            ));
        }
        trace.push(DispatchStage::Bounded);
        let snapshot = self.snapshot.as_ref().ok_or_else(|| {
            DispatchError::refused(
                DispatchErrorCode::TemporarilyUnavailable,
                CommitKnowledge::NotAttempted,
                trace.clone(),
                Refusal::NoSnapshot,
            )
        })?;
        let selected = snapshot.lookup(&request.key).map_err(|error| {
            // A-63: do not reveal unknown-child versus unsupported-version inventory.
            DispatchError::refused(
                DispatchErrorCode::NotFound,
                CommitKnowledge::NotAttempted,
                trace.clone(),
                Refusal::Lookup(error),
            )
        })?;
        trace.selection = Some(selected.clone());
        trace.push(DispatchStage::Selected);
        let input = execution::validate_input(&selected, &request.wire).map_err(|error| {
            DispatchError::refused(
                checked_error_code(&selected, &error),
                error
                    .commit_status()
                    .unwrap_or(CommitKnowledge::NotAttempted),
                trace.clone(),
                Refusal::Input,
            )
        })?;
        trace.observer = Some(input.observer());
        trace.push(DispatchStage::Validated);
        Ok(PreparedDispatch {
            selected,
            input,
            trace,
        })
    }
    async fn run_prepared(
        &self,
        prepared: PreparedDispatch,
        source: &policy::PolicySource,
        ports: execution::ExecutionPorts<'_>,
        deadline: tokio::time::Instant,
        control: RunControl<'_>,
    ) -> Result<DispatchResponse, DispatchError> {
        let PreparedDispatch {
            selected,
            input,
            mut trace,
        } = prepared;
        let invocation = policy::admit(&selected, &input, source).map_err(|error| {
            DispatchError::refused(
                policy_code(error),
                CommitKnowledge::NotAttempted,
                trace.clone(),
                Refusal::Policy,
            )
        })?;
        trace.push(DispatchStage::Admitted);
        control
            .apply()
            .and_then(|()| invocation.revalidate(&input))
            .map_err(|error| {
                DispatchError::refused(
                    policy_code(error),
                    CommitKnowledge::NotAttempted,
                    trace.clone(),
                    Refusal::Policy,
                )
            })?;
        // Do not cancel an in-flight mutation with an outer timeout: that would
        // lose commit knowledge. S4 owns the same absolute deadline thereafter.
        if tokio::time::Instant::now() >= deadline {
            return Err(DispatchError::refused(
                DispatchErrorCode::TemporarilyUnavailable,
                CommitKnowledge::NotAttempted,
                trace,
                Refusal::Deadline,
            ));
        }
        trace.push(DispatchStage::ExecutionEntered);
        let checked = execution::execute(invocation, input, ports, deadline)
            .await
            .map_err(|error| {
                DispatchError::refused(
                    checked_error_code(&selected, &error),
                    error
                        .commit_status()
                        .unwrap_or(CommitKnowledge::NotAttempted),
                    trace.clone(),
                    Refusal::Execution,
                )
            })?;
        trace.push(DispatchStage::OutputChecked);
        let commit = checked
            .commit_status()
            .unwrap_or(CommitKnowledge::NotAttempted);
        if !selected.same_registration(checked.selected()) {
            return Err(DispatchError::refused(
                DispatchErrorCode::TemporarilyUnavailable,
                commit,
                trace,
                Refusal::Output,
            ));
        }
        let wire = checked.into_wire();
        let max_output=MAX_OUTPUT_BYTES;
        #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
        let max_output=if matches!(selected.descriptor().key().command_id().as_str(),"dev17.fixture.effects.execute.v1"|"dev18.fixture.rules.execute.v1"|"dev19.fixture.automation.execute.v1"|"dev20.fixture.support.execute.v1"|"dev21.fixture.op.auth.v1"|"dev21.fixture.op.case.v1"|"dev21.fixture.op.case.read.v1"|"dev22.fixture.privacy.execute.v1"){65_536}else{max_output};
        if wire.len() > max_output {
            return Err(DispatchError::refused(
                DispatchErrorCode::TemporarilyUnavailable,
                commit,
                trace,
                Refusal::Output,
            ));
        }
        trace.push(DispatchStage::Released);
        Ok(DispatchResponse {
            wire,
            commit,
            trace,
        })
    }
}

/// Closed fixture facade. There is no arbitrary descriptor, callback or context
/// constructor here; composition supplies only compiled finite registrations.
#[cfg(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
pub mod isolated {
    use super::*;
    pub use policy::isolated::{FixturePolicyChange, FixturePolicyScenario, FixturePolicySource};

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum FixtureSet {
        EchoOnly,
        EchoAndExtension,
        All,
    }

    pub struct FixtureHarness {
        pub(super) dispatcher: Dispatcher,
    }
    impl FixtureHarness {
        // S4 owns the closed compiled registration factory. Exact spelling is
        // aligned to its real implementation before qualification.
        pub fn new(set: FixtureSet) -> Result<Self, registry::RegistryError> {
            let entries = execution::fixture_registrations(
                set != FixtureSet::EchoOnly,
                set == FixtureSet::All,
            )
            .map_err(|_| registry::RegistryError::InvalidDescriptor)?;
            let candidate = registry::RegistryCandidate::build(entries)?;
            let one = "1"
                .parse::<genezis_contracts::PositiveInteger>()
                .expect("static positive generation");
            Ok(Self {
                dispatcher: Dispatcher::from_snapshot(Arc::new(candidate.into_snapshot(one))),
            })
        }
        pub async fn dispatch_read(
            &self,
            request: DispatchRequest,
            source: &FixturePolicySource,
        ) -> Result<DispatchResponse, DispatchError> {
            self.dispatcher
                .run(
                    request,
                    source.source(),
                    execution::ExecutionPorts::read_only(),
                    tokio::time::Instant::now() + std::time::Duration::from_secs(5),
                    RunControl::ordinary(),
                )
                .await
        }
        /// Finite revoke/expiry/readiness transitions only; never a grant callback.
        pub async fn dispatch_read_after_admission_change(
            &self,
            request: DispatchRequest,
            source: &FixturePolicySource,
            change: FixturePolicyChange,
        ) -> Result<DispatchResponse, DispatchError> {
            self.dispatcher
                .run(
                    request,
                    source.source(),
                    execution::ExecutionPorts::read_only(),
                    tokio::time::Instant::now() + std::time::Duration::from_secs(5),
                    RunControl::ChangeAfterAdmission(source, change),
                )
                .await
        }
        pub async fn dispatch_mutation(
            &self,
            request: DispatchRequest,
            source: &FixturePolicySource,
            connection: crate::postgres::PostgresConnection,
            deadline: tokio::time::Instant,
        ) -> Result<DispatchResponse, DispatchError> {
            self.dispatcher
                .run(
                    request,
                    source.source(),
                    execution::ExecutionPorts::protected(
                        connection,
                        crate::postgres::unit_of_work::isolated::FixtureFault::None,
                    ),
                    deadline,
                    RunControl::ordinary(),
                )
                .await
        }
        pub fn fingerprint(&self) -> String {
            self.dispatcher
                .snapshot
                .as_ref()
                .expect("closed fixture snapshot")
                .fingerprint()
                .as_hex()
        }
        pub fn generation(&self) -> String {
            self.dispatcher
                .snapshot
                .as_ref()
                .expect("closed fixture snapshot")
                .generation()
                .to_string()
        }
        pub async fn dispatch_mutation_with_fault(
            &self,
            request: DispatchRequest,
            source: &FixturePolicySource,
            connection: crate::postgres::PostgresConnection,
            fault: crate::postgres::unit_of_work::isolated::FixtureFault,
            deadline: tokio::time::Instant,
        ) -> Result<DispatchResponse, DispatchError> {
            self.dispatcher
                .run(
                    request,
                    source.source(),
                    execution::ExecutionPorts::protected(connection, fault),
                    deadline,
                    RunControl::ordinary(),
                )
                .await
        }
        pub fn registered_count(&self) -> usize {
            self.dispatcher.snapshot.as_ref().map_or(0, |s| s.len())
        }
    }
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum RegistryProbe {
        DuplicateCandidate,
        StaleActivation,
        ActivateExtension,
        ReservedProduct,
        ReservedPrivate,
        ReservedSecret,
    }
    pub struct RegistryProbeResult {
        pub error: Option<registry::RegistryError>,
        pub before_fingerprint: String,
        pub after_fingerprint: String,
        pub before_generation: String,
        pub after_generation: String,
        pub before_count: usize,
        pub after_count: usize,
        pub held_generation: String,
        pub held_count: usize,
    }
    /// Finite composition around the actual S1 candidate/slot algorithms.
    /// Reports raw observations; never a publication permission or PASS flag.
    pub fn probe_registry(
        case: RegistryProbe,
    ) -> Result<RegistryProbeResult, registry::RegistryError> {
        fn entries(
            extension: bool,
        ) -> Result<Vec<registry::TrustedModuleRegistration>, registry::RegistryError> {
            execution::fixture_registrations(extension, false)
                .map_err(|_| registry::RegistryError::InvalidDescriptor)
        }
        fn number(n: &str) -> genezis_contracts::PositiveInteger {
            n.parse().expect("fixed generation")
        }
        let initial =
            registry::RegistryCandidate::build(entries(false)?)?.into_snapshot(number("1"));
        let slot = registry::RegistrySlot::new(initial);
        let held = slot.snapshot()?;
        let before_fingerprint = held.fingerprint().as_hex();
        let before_generation = held.generation().to_string();
        let before_count = held.len();
        let error = match case {
            RegistryProbe::DuplicateCandidate => {
                let mut duplicate = entries(false)?;
                duplicate.extend(entries(false)?);
                registry::RegistryCandidate::build(duplicate).err()
            }
            RegistryProbe::StaleActivation => {
                let candidate = registry::RegistryCandidate::build(entries(true)?)?;
                slot.activate(&number("2"), number("3"), candidate).err()
            }
            RegistryProbe::ActivateExtension => {
                let candidate = registry::RegistryCandidate::build(entries(true)?)?;
                slot.activate(&number("1"), number("2"), candidate).err()
            }
            RegistryProbe::ReservedProduct
            | RegistryProbe::ReservedPrivate
            | RegistryProbe::ReservedSecret => {
                let child = match case {
                    RegistryProbe::ReservedProduct => "CR-01.project.read.v1",
                    RegistryProbe::ReservedPrivate => "CR-02.op.challenge.begin.v1",
                    _ => "CR-01.custody.intake.v1",
                };
                let key = registry::CommandKey::new(
                    registry::ContractManifest::V2,
                    registry::CommandId::parse_selector(child.to_owned())?,
                    registry::ContractVersion::parse_selector("1")?,
                );
                let contract = execution::synthetic_contract("dev09.fixture.echo.v1", number("1"))
                    .map_err(|_| registry::RegistryError::InvalidDescriptor)?;
                registry::CommandDescriptor::new(
                    key,
                    "MOD-06",
                    registry::DispatchLane::Normal,
                    registry::ExecutionKind::Read,
                    policy::PolicySpec::fixture_read(),
                    contract,
                )
                .err()
            }
        };
        let after = slot.snapshot()?;
        Ok(RegistryProbeResult {
            error,
            before_fingerprint,
            before_generation,
            before_count,
            after_fingerprint: after.fingerprint().as_hex(),
            after_generation: after.generation().to_string(),
            after_count: after.len(),
            held_generation: held.generation().to_string(),
            held_count: held.len(),
        })
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum BindingProbe {
        DifferentInput,
        DifferentDescriptor,
    }
    pub struct BindingProbeResult {
        pub error: policy::PolicyError,
        pub handler_calls: u64,
    }
    /// Finite negative probes consume real sealed admission; no token escapes.
    pub fn probe_binding(case: BindingProbe) -> Result<BindingProbeResult, DispatchError> {
        let harness =
            FixtureHarness::new(FixtureSet::EchoAndExtension).map_err(|_| setup_error())?;
        let snapshot = harness
            .dispatcher
            .snapshot
            .as_ref()
            .ok_or_else(setup_error)?;
        fn key(child: &str) -> registry::CommandKey {
            registry::CommandKey::new(
                registry::ContractManifest::V2,
                registry::CommandId::parse_selector(child.to_owned()).expect("fixed child"),
                registry::ContractVersion::parse_selector("1").expect("fixed version"),
            )
        }
        let first = snapshot
            .lookup(&key("dev09.fixture.echo.v1"))
            .map_err(|_| setup_error())?;
        let second = match case {
            BindingProbe::DifferentInput => first.clone(),
            BindingProbe::DifferentDescriptor => snapshot
                .lookup(&key("dev09.fixture.extension.v1"))
                .map_err(|_| setup_error())?,
        };
        let wire = br#"{"request_id":"binding-probe","scope_id":"fixture-tenant-a","input":{"text":"safe"}}"#;
        let a = execution::validate_input(&first, wire).map_err(|_| setup_error())?;
        let b = execution::validate_input(&second, wire).map_err(|_| setup_error())?;
        let observer_a = a.observer();
        let observer_b = b.observer();
        let source = FixturePolicySource::new(FixturePolicyScenario::GrantedTenantA);
        let invocation = policy::admit(&first, &a, source.source()).map_err(|_| setup_error())?;
        let error = match case {
            BindingProbe::DifferentInput => invocation.revalidate(&b).err(),
            BindingProbe::DifferentDescriptor => policy::admit(&first, &b, source.source()).err(),
        }
        .ok_or_else(setup_error)?;
        Ok(BindingProbeResult {
            error,
            handler_calls: observer_a.calls() + observer_b.calls(),
        })
    }
    fn setup_error() -> DispatchError {
        DispatchError::refused(
            DispatchErrorCode::TemporarilyUnavailable,
            CommitKnowledge::NotAttempted,
            DispatchTrace::new(),
            Refusal::Policy,
        )
    }

    pub struct SelectedMetadata {
        pub command_id: String,
        pub contract_version: String,
        pub manifest: registry::ContractManifest,
        pub generation: String,
        pub fingerprint: String,
        pub request_schema: String,
        pub request_sha256: [u8; 32],
        pub result_schema: String,
        pub result_sha256: [u8; 32],
        pub error_schema: String,
        pub error_sha256: [u8; 32],
        pub handler_id: String,
        pub module_owner: String,
        pub kind: registry::ExecutionKind,
        pub lane: registry::DispatchLane,
    }
    /// Immutable registered metadata only, restricted to isolated diagnostics.
    pub fn selected_metadata(trace: &DispatchTrace) -> Option<SelectedMetadata> {
        let selected = trace.selection.as_ref()?;
        let d = selected.descriptor();
        let schemas = d.schemas();
        Some(SelectedMetadata {
            command_id: d.key().command_id().as_str().to_owned(),
            contract_version: d.key().contract_version().value().to_string(),
            manifest: d.key().manifest(),
            generation: selected.generation().to_string(),
            fingerprint: selected.fingerprint().as_hex(),
            request_schema: schemas.request().reference().to_owned(),
            request_sha256: schemas.request().digest(),
            result_schema: schemas.result().reference().to_owned(),
            result_sha256: schemas.result().digest(),
            error_schema: schemas.error().reference().to_owned(),
            error_sha256: schemas.error().digest(),
            handler_id: d.execution().handler_id().to_owned(),
            module_owner: d.module_owner().to_owned(),
            kind: d.kind(),
            lane: d.lane(),
        })
    }

    pub fn lookup_error(error: &DispatchError) -> Option<registry::RegistryError> {
        if let Refusal::Lookup(kind) = error.refusal {
            Some(kind)
        } else {
            None
        }
    }
    /// Restricted fixed refusal detail. This is not a product response field.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum RefusalStage {
        Bounds,
        Registry,
        Schema,
        Policy,
        Deadline,
        Execution,
        Output,
    }
    pub fn refusal_stage(error: &DispatchError) -> RefusalStage {
        match error.refusal {
            Refusal::BodyLimit => RefusalStage::Bounds,
            Refusal::NoSnapshot | Refusal::Lookup(_) => RefusalStage::Registry,
            Refusal::Input => RefusalStage::Schema,
            Refusal::Policy => RefusalStage::Policy,
            Refusal::Deadline => RefusalStage::Deadline,
            Refusal::Execution => RefusalStage::Execution,
            Refusal::Output => RefusalStage::Output,
        }
    }
}

#[cfg(all(
    test,
    dev09_real_qualification,
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
mod tests {
    use super::*;

    use isolated::{FixtureHarness, FixturePolicyScenario, FixturePolicySource, FixtureSet};
    fn key(child: &str, version: &str) -> registry::CommandKey {
        registry::CommandKey::new(
            registry::ContractManifest::V2,
            registry::CommandId::parse_selector(child.to_owned()).unwrap(),
            registry::ContractVersion::parse_selector(version).unwrap(),
        )
    }
    fn read_request(child: &str, version: &str, wire: &[u8]) -> DispatchRequest {
        DispatchRequest::new(key(child, version), wire.to_vec())
    }
    const VALID: &[u8] =
        br#"{"request_id":"r1","scope_id":"fixture-tenant-a","input":{"text":"hello"}}"#;

    #[tokio::test]
    async fn dev09_public_entry_cannot_create_fixture_authority() {
        let harness = FixtureHarness::new(FixtureSet::EchoOnly).unwrap();
        let error = harness
            .dispatcher
            .dispatch(read_request("dev09.fixture.echo.v1", "1", VALID))
            .await
            .unwrap_err();
        assert_eq!(error.code(), DispatchErrorCode::TemporarilyUnavailable);
        assert!(!error.trace().execution_entered());
        assert_eq!(error.commit_knowledge(), CommitKnowledge::NotAttempted);
    }

    #[tokio::test]
    async fn dev09_unknown_and_unsupported_version_are_masked_before_execution() {
        let harness = FixtureHarness::new(FixtureSet::EchoAndExtension).unwrap();
        let source = FixturePolicySource::new(FixturePolicyScenario::GrantedTenantA);
        for (child, version) in [
            ("dev09.fixture.absent.v1", "1"),
            ("dev09.fixture.echo.v1", "2"),
            ("dev09.fixture.echo.v1", "1e100000"),
        ] {
            let error = harness
                .dispatch_read(read_request(child, version, VALID), &source)
                .await
                .unwrap_err();
            assert_eq!(error.code(), DispatchErrorCode::NotFound);
            assert_eq!(
                isolated::lookup_error(&error),
                Some(if child == "dev09.fixture.absent.v1" {
                    registry::RegistryError::UnknownCommand
                } else {
                    registry::RegistryError::UnsupportedCommandVersion
                })
            );
            assert!(!error.trace().execution_entered());
            assert_eq!(error.trace().handler_calls(), 0);
            assert!(!error.trace().stages().any(|s| s == DispatchStage::Selected));
        }
    }

    #[tokio::test]
    async fn dev09_strict_input_refuses_before_policy_or_execution() {
        let harness = FixtureHarness::new(FixtureSet::EchoOnly).unwrap();
        let source = FixturePolicySource::new(FixturePolicyScenario::GrantedTenantA);
        for wire in [
            br#"{"request_id":"r1","scope_id":"fixture-tenant-a","input":{"text":"a","text":"b"}}"#.as_slice(),
            br#"{"request_id":"r1","scope_id":"fixture-tenant-a","input":{"text":null}}"#.as_slice(),
            br#"{"request_id":"r1","scope_id":"fixture-tenant-a","input":{"text":"ok"},"actor":"forged"}"#.as_slice(),
            br#"{"request_id":"r1","scope_id":"fixture-tenant-a","input":{"text":"ok"}}{}"#.as_slice(),
            br#"{"request_id":"r1","scope_id":"fixture-tenant-a","input":{"text":"\ud800"}}"#.as_slice(),
            &[0xff, 0xfe],
        ] {
            let error = harness.dispatch_read(read_request("dev09.fixture.echo.v1", "1", wire), &source)
                .await.unwrap_err();
            assert_eq!(error.code(), DispatchErrorCode::InvalidRequest);
            assert!(!error.trace().execution_entered());
            assert_eq!(error.trace().handler_calls(), 0);
            assert!(!error.trace().stages().any(|s| s == DispatchStage::Admitted));
        }
    }

    #[tokio::test]
    async fn dev09_missing_denied_revoked_and_foreign_sources_never_execute() {
        let harness = FixtureHarness::new(FixtureSet::EchoOnly).unwrap();
        for scenario in [
            FixturePolicyScenario::Denied,
            FixturePolicyScenario::Revoked,
            FixturePolicyScenario::Expired,
            FixturePolicyScenario::MissingSource,
            FixturePolicyScenario::ForeignScope,
            FixturePolicyScenario::ProductAttemptingOp,
            FixturePolicyScenario::OpAttemptingProduct,
            FixturePolicyScenario::NotReady,
            FixturePolicyScenario::CurrentWatermarkUnavailable,
        ] {
            let source = FixturePolicySource::new(scenario);
            let error = harness
                .dispatch_read(read_request("dev09.fixture.echo.v1", "1", VALID), &source)
                .await
                .unwrap_err();
            assert!(!error.trace().execution_entered(), "{scenario:?}");
            assert_eq!(error.trace().handler_calls(), 0, "{scenario:?}");
            assert!(
                error
                    .trace()
                    .stages()
                    .any(|s| s == DispatchStage::Validated)
            );
            assert_eq!(error.commit_knowledge(), CommitKnowledge::NotAttempted);
        }
    }

    #[tokio::test]
    async fn dev09_revoke_after_admission_stops_before_execution() {
        let harness = FixtureHarness::new(FixtureSet::EchoOnly).unwrap();
        let source = FixturePolicySource::new(FixturePolicyScenario::GrantedTenantA);
        let error = harness
            .dispatch_read_after_admission_change(
                read_request("dev09.fixture.echo.v1", "1", VALID),
                &source,
                isolated::FixturePolicyChange::Revoke,
            )
            .await
            .unwrap_err();
        assert_eq!(error.code(), DispatchErrorCode::Forbidden);
        assert!(error.trace().stages().any(|s| s == DispatchStage::Admitted));
        assert!(!error.trace().execution_entered());
        assert_eq!(error.commit_knowledge(), CommitKnowledge::NotAttempted);
    }

    #[tokio::test]
    async fn dev09_extension_uses_same_pipeline_and_its_own_result() {
        let base = FixtureHarness::new(FixtureSet::EchoOnly).unwrap();
        let extension = FixtureHarness::new(FixtureSet::EchoAndExtension).unwrap();
        assert_eq!(base.registered_count(), 1);
        assert_eq!(extension.registered_count(), 2);
        let source = FixturePolicySource::new(FixturePolicyScenario::GrantedTenantA);
        let wire =
            r#"{"request_id":"unicode-r","scope_id":"fixture-tenant-a","input":{"text":"é🦀"}}"#
                .as_bytes();
        let echo = base
            .dispatch_read(read_request("dev09.fixture.echo.v1", "1", wire), &source)
            .await
            .unwrap();
        let length = extension
            .dispatch_read(
                read_request("dev09.fixture.extension.v1", "1", wire),
                &source,
            )
            .await
            .unwrap();
        let e: serde_json::Value = serde_json::from_slice(echo.wire()).unwrap();
        let l: serde_json::Value = serde_json::from_slice(length.wire()).unwrap();
        assert_eq!(e["result"]["echo"], "é🦀");
        assert_eq!(l["result"]["length"], 2);
        assert_eq!(l["request_id"], "unicode-r");
        let selected = isolated::selected_metadata(length.trace()).unwrap();
        assert_eq!(selected.command_id, "dev09.fixture.extension.v1");
        assert_eq!(selected.handler_id, "dev09.extension.read.v1");
        assert_eq!(
            selected
                .contract_version
                .parse::<genezis_contracts::PositiveInteger>()
                .unwrap(),
            "1".parse().unwrap()
        );
        assert_eq!(echo.trace().handler_calls(), 1);
        assert_eq!(length.trace().handler_calls(), 1);
        assert!(l["result"].get("echo").is_none());
        assert_eq!(
            echo.trace().stages().collect::<Vec<_>>(),
            length.trace().stages().collect::<Vec<_>>()
        );
        assert_eq!(
            length.trace().stages().last(),
            Some(DispatchStage::Released)
        );
    }

    #[test]
    fn dev09_finite_registry_probes_observe_atomic_rejection_and_old_snapshot() {
        use isolated::RegistryProbe::*;
        for case in [
            DuplicateCandidate,
            StaleActivation,
            ReservedProduct,
            ReservedPrivate,
            ReservedSecret,
        ] {
            let report = isolated::probe_registry(case).unwrap();
            assert!(report.error.is_some());
            assert_eq!(report.before_fingerprint, report.after_fingerprint);
            assert_eq!(report.before_generation, report.after_generation);
            assert_eq!(report.before_count, report.after_count);
        }
        let report = isolated::probe_registry(ActivateExtension).unwrap();
        assert_eq!(report.error, None);
        assert_ne!(report.before_fingerprint, report.after_fingerprint);
        assert_eq!(
            report
                .after_generation
                .parse::<genezis_contracts::PositiveInteger>()
                .unwrap(),
            "2".parse().unwrap()
        );
        assert_eq!(report.after_count, 2);
        assert_eq!(
            report
                .held_generation
                .parse::<genezis_contracts::PositiveInteger>()
                .unwrap(),
            "1".parse().unwrap()
        );
        assert_eq!(report.held_count, 1);
    }

    #[test]
    fn dev09_real_sealed_binding_probes_refuse_without_handler() {
        for case in [
            isolated::BindingProbe::DifferentInput,
            isolated::BindingProbe::DifferentDescriptor,
        ] {
            let report = isolated::probe_binding(case).unwrap();
            assert_eq!(report.error, policy::PolicyError::BindingMismatch);
            assert_eq!(report.handler_calls, 0);
        }
    }

    #[tokio::test]
    async fn dev09_body_limit_precedes_lookup_and_expired_deadline_precedes_execute() {
        let harness = FixtureHarness::new(FixtureSet::EchoOnly).unwrap();
        let source = FixturePolicySource::new(FixturePolicyScenario::GrantedTenantA);
        let error = harness
            .dispatch_read(
                DispatchRequest::new(
                    key("dev09.fixture.absent.v1", "1"),
                    vec![b' '; MAX_BODY_BYTES + 1],
                ),
                &source,
            )
            .await
            .unwrap_err();
        assert_eq!(error.code(), DispatchErrorCode::InvalidRequest);
        assert_eq!(
            isolated::refusal_stage(&error),
            isolated::RefusalStage::Bounds
        );
        let error = harness
            .dispatcher
            .run(
                read_request("dev09.fixture.echo.v1", "1", VALID),
                source.source(),
                execution::ExecutionPorts::read_only(),
                tokio::time::Instant::now() - std::time::Duration::from_secs(1),
                RunControl::ordinary(),
            )
            .await
            .unwrap_err();
        assert_eq!(
            isolated::refusal_stage(&error),
            isolated::RefusalStage::Deadline
        );
        assert!(!error.trace().execution_entered());
    }

    #[test]
    fn trace_is_bounded_and_never_invents_execution() {
        let mut trace = DispatchTrace::new();
        trace.push(DispatchStage::Received);
        trace.push(DispatchStage::Selected);
        trace.push(DispatchStage::Validated);
        assert!(!trace.execution_entered());
        for _ in 0..100 {
            trace.push(DispatchStage::Bounded);
        }
        assert_eq!(trace.stages().count(), TRACE_CAPACITY);
        assert!(!trace.execution_entered());
    }

    #[test]
    fn safe_error_debug_and_display_do_not_expose_internal_refusal() {
        let error = DispatchError::refused(
            DispatchErrorCode::NotFound,
            CommitKnowledge::NotAttempted,
            DispatchTrace::new(),
            Refusal::Lookup(registry::RegistryError::UnknownCommand),
        );
        let debug = format!("{error:?}");
        assert!(!debug.contains("Lookup"));
        assert!(!format!("{error}").contains("Lookup"));
        assert_eq!(error.code(), DispatchErrorCode::NotFound);
        assert_eq!(error.commit_knowledge(), CommitKnowledge::NotAttempted);
    }

    #[test]
    fn response_debug_never_logs_checked_payload() {
        let response = DispatchResponse {
            wire: b"PRIVATE_RESPONSE_SENTINEL".to_vec(),
            commit: CommitKnowledge::Confirmed,
            trace: DispatchTrace::new(),
        };
        assert!(!format!("{response:?}").contains("PRIVATE_RESPONSE_SENTINEL"));
        assert_eq!(response.wire(), b"PRIVATE_RESPONSE_SENTINEL");
        assert_eq!(response.commit_knowledge(), CommitKnowledge::Confirmed);
    }

    #[test]
    fn output_suppression_preserves_confirmed_commit_knowledge() {
        let error = DispatchError::refused(
            DispatchErrorCode::TemporarilyUnavailable,
            CommitKnowledge::Confirmed,
            DispatchTrace::new(),
            Refusal::Output,
        );
        assert_eq!(error.commit_knowledge(), CommitKnowledge::Confirmed);
        assert_ne!(error.commit_knowledge(), CommitKnowledge::Rejected);
    }
}
