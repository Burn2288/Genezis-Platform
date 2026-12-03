//! One descriptor-driven dispatch path. Selectors never supply authority.
use std::{fmt, sync::Arc};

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
    Lookup,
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
/// Fixed milestones only; no request IDs, body, selectors or driver text.
#[derive(Clone, PartialEq, Eq)]
pub struct DispatchTrace {
    stages: [Option<DispatchStage>; TRACE_CAPACITY],
    length: usize,
}
impl DispatchTrace {
    fn new() -> Self {
        Self {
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

fn execution_code(kind: execution::ExecutionErrorKind) -> DispatchErrorCode {
    use execution::ExecutionErrorKind::*;
    match kind {
        InvalidInput => DispatchErrorCode::InvalidRequest,
        PolicyDenied => DispatchErrorCode::Forbidden,
        InvalidSchema | UnsupportedSchema | InvalidOutput | BindingMismatch | PortUnavailable
        | TransactionFailed | DeadlineExceeded => DispatchErrorCode::TemporarilyUnavailable,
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

pub struct Dispatcher {
    snapshot: Option<Arc<registry::RegistrySnapshot>>,
}
impl Dispatcher {
    /// Missing production identity/session/MFA/installer remain unavailable.
    pub fn unavailable() -> Self {
        Self { snapshot: None }
    }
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
        )
        .await
    }
    async fn run(
        &self,
        request: DispatchRequest,
        source: &policy::PolicySource,
        ports: execution::ExecutionPorts,
        deadline: tokio::time::Instant,
    ) -> Result<DispatchResponse, DispatchError> {
        let mut trace = DispatchTrace::new();
        trace.push(DispatchStage::Received);
        if request.wire.len() > MAX_BODY_BYTES {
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
        let selected = snapshot.lookup(&request.key).map_err(|_| {
            // A-63: do not reveal unknown-child versus unsupported-version inventory.
            DispatchError::refused(
                DispatchErrorCode::NotFound,
                CommitKnowledge::NotAttempted,
                trace.clone(),
                Refusal::Lookup,
            )
        })?;
        trace.push(DispatchStage::Selected);
        let input = execution::validate_input(&selected, &request.wire).map_err(|error| {
            DispatchError::refused(
                execution_code(error.kind()),
                error
                    .commit_status()
                    .unwrap_or(CommitKnowledge::NotAttempted),
                trace.clone(),
                Refusal::Input,
            )
        })?;
        trace.push(DispatchStage::Validated);
        let invocation = policy::admit(&selected, &input, source).map_err(|error| {
            DispatchError::refused(
                policy_code(error),
                CommitKnowledge::NotAttempted,
                trace.clone(),
                Refusal::Policy,
            )
        })?;
        trace.push(DispatchStage::Admitted);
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
                    execution_code(error.kind()),
                    error
                        .commit_status()
                        .unwrap_or(CommitKnowledge::NotAttempted),
                    trace.clone(),
                    Refusal::Execution,
                )
            })?;
        trace.push(DispatchStage::OutputChecked);
        let commit = checked.commit_knowledge();
        let wire = checked.into_wire();
        if wire.len() > MAX_OUTPUT_BYTES {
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

#[cfg(all(
    test,
    dev09_real_qualification,
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
mod tests {
    use super::*;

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
            Refusal::Lookup,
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
