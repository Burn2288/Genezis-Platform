//! Owned local transaction foundation. Observation and fixture execution confer no authority.
use super::PostgresConnection;
use std::{collections::BTreeSet, fmt, future::Future, pin::Pin, sync::Arc};
use tokio::time::Instant;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CommitStatus {
    NotAttempted,
    Rejected,
    NotConfirmed,
    Confirmed,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TransactionErrorKind {
    AuthorityUnavailable,
    InvalidState,
    ScopeMismatch,
    CompletionRequired,
    VersionConflict,
    IdempotencyConflict,
    RequiredAuditUnavailable,
    SerializationFailure,
    Deadlock,
    ConstraintViolation,
    PermissionDenied,
    DeadlineExceeded,
    StorageUnavailable,
    CommitNotConfirmed,
    CommitRejected,
    CommitConfirmedCleanupFailed,
    InvalidRequest,
    PhysicalRepresentationUnavailable,
    ReplayDenied,
    RetentionExpired,
    InvalidReceipt,
    Busy,
    BindingMismatch,
}
#[derive(Clone, Copy, Eq, PartialEq)]
pub struct TransactionError {
    kind: TransactionErrorKind,
    status: CommitStatus,
}
impl TransactionError {
    pub(crate) fn new(kind: TransactionErrorKind) -> Self {
        Self {
            kind,
            status: CommitStatus::NotAttempted,
        }
    }
    fn terminal(kind: TransactionErrorKind, status: CommitStatus) -> Self {
        Self { kind, status }
    }
    pub fn kind(&self) -> TransactionErrorKind {
        self.kind
    }
    pub fn commit_status(&self) -> CommitStatus {
        self.status
    }
}
impl fmt::Debug for TransactionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TransactionError")
            .field("kind", &self.kind)
            .field("commit_status", &self.status)
            .finish()
    }
}
impl fmt::Display for TransactionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "TRANSACTION_UNAVAILABLE:{:?}:{:?}",
            self.kind, self.status
        )
    }
}
impl std::error::Error for TransactionError {}

pub fn require_product_transaction_authority() -> Result<(), TransactionError> {
    Err(TransactionError::new(
        TransactionErrorKind::AuthorityUnavailable,
    ))
}

/// Opaque comparison handle, not actor/scope authority or an owned transaction.
pub(crate) struct TransactionBinding {
    identity: Arc<()>,
}
impl TransactionBinding {
    pub(crate) fn matches(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.identity, &other.identity)
    }
    fn retained(&self) -> Self {
        Self {
            identity: Arc::clone(&self.identity),
        }
    }
}
pub(crate) struct CompletionObligation {
    binding: TransactionBinding,
    number: u64,
}
pub(crate) struct CommitReceipt {
    binding: TransactionBinding,
}
impl CommitReceipt {
    pub(crate) fn matches_binding(&self, binding: &TransactionBinding) -> bool {
        self.binding.matches(binding)
    }
}
pub(crate) struct RollbackReceipt {
    _private: (),
}

/// The sets live in the UOW, so dropping a port's token cannot waive completion.
#[derive(Default)]
struct Obligations {
    next: u64,
    pending: BTreeSet<u64>,
}
impl Obligations {
    fn register(
        &mut self,
        binding: TransactionBinding,
    ) -> Result<CompletionObligation, TransactionError> {
        self.next = self
            .next
            .checked_add(1)
            .ok_or_else(|| TransactionError::new(TransactionErrorKind::StorageUnavailable))?;
        self.pending.insert(self.next);
        Ok(CompletionObligation {
            binding,
            number: self.next,
        })
    }
    fn complete(&self) -> bool {
        self.pending.is_empty()
    }
}

pub(crate) struct UnitOfWork {
    connection: Option<PostgresConnection>,
    deadline: Instant,
    binding: TransactionBinding,
    active: bool,
    poison: Option<TransactionErrorKind>,
    obligations: Obligations,
}

/// Cancellation of a borrowed storage future must destroy the socket even if
/// its caller retains the UOW. Disarm only after the operation has resolved.
struct StorageAwait<'a> {
    connection: &'a mut Option<PostgresConnection>,
    resolved: bool,
}
impl Drop for StorageAwait<'_> {
    fn drop(&mut self) {
        if !self.resolved {
            self.connection.take();
        }
    }
}

pub(crate) type StorageFuture<'a, T> =
    Pin<Box<dyn Future<Output = Result<T, sqlx::Error>> + Send + 'a>>;
impl UnitOfWork {
    #[cfg(target_os = "linux")]
    async fn begin_internal(
        connection: PostgresConnection,
        deadline: Instant,
    ) -> Result<Self, TransactionError> {
        let mut uow = Self {
            connection: Some(connection),
            deadline,
            binding: TransactionBinding {
                identity: Arc::new(()),
            },
            active: true,
            poison: None,
            obligations: Obligations::default(),
        };
        let result = uow
            .run(|conn| {
                Box::pin(async move {
                    sqlx::query("BEGIN ISOLATION LEVEL READ COMMITTED")
                        .execute(&mut *conn)
                        .await?;
                    sqlx::query("SET LOCAL search_path=pg_catalog")
                        .execute(conn)
                        .await?;
                    Ok(())
                })
            })
            .await;
        if let Err(error) = result {
            let _ = uow.rollback().await;
            return Err(error);
        }
        Ok(uow)
    }
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    pub(crate) async fn begin_isolated(
        connection: PostgresConnection,
        deadline: Instant,
    ) -> Result<Self, TransactionError> {
        Self::begin_internal(connection, deadline).await
    }
    #[cfg(target_os = "linux")]
    pub(crate) async fn begin_core_ops_functional(
        connection: PostgresConnection,
        deadline: Instant,
    ) -> Result<Self, TransactionError> {
        Self::begin_internal(connection, deadline).await
    }
    pub(crate) fn binding(&self) -> TransactionBinding {
        self.binding.retained()
    }
    pub(crate) fn matches_binding(&self, binding: &TransactionBinding) -> bool {
        self.binding.matches(binding)
    }
    pub(crate) fn fail(&mut self, reason: TransactionErrorKind) {
        self.poison.get_or_insert(reason);
    }
    pub(crate) fn deadline(&self) -> Instant {
        self.deadline
    }
    fn check(&self) -> Result<(), TransactionError> {
        if let Some(reason) = self.poison {
            return Err(TransactionError::new(reason));
        }
        if !self.active || self.connection.is_none() {
            return Err(TransactionError::new(TransactionErrorKind::InvalidState));
        }
        if Instant::now() >= self.deadline {
            return Err(TransactionError::new(
                TransactionErrorKind::DeadlineExceeded,
            ));
        }
        Ok(())
    }
    /// Storage implementation plumbing only. All asynchronous SQL must use run.
    /// Never return this reference through a handler or isolated facade.
    pub(crate) fn storage_connection(
        &mut self,
    ) -> Result<&mut sqlx::PgConnection, TransactionError> {
        self.check()?;
        self.connection
            .as_mut()
            .ok_or_else(|| TransactionError::new(TransactionErrorKind::InvalidState))?
            .connection_mut()
            .map_err(|_| TransactionError::new(TransactionErrorKind::StorageUnavailable))
    }
    /// Fixed trusted storage closures only, no network/transaction-control SQL.
    /// Captures must own their parameters; no borrowed row/stream escapes T.
    pub(crate) async fn run<T, F>(&mut self, operation: F) -> Result<T, TransactionError>
    where
        F: for<'a> FnOnce(&'a mut sqlx::PgConnection) -> StorageFuture<'a, T>,
    {
        self.check()?;
        // If this future is cancelled, the guard destroys the socket and the
        // outstanding poison remains. No cancelled operation may be committed.
        self.poison = Some(TransactionErrorKind::StorageUnavailable);
        let mut guard = StorageAwait {
            connection: &mut self.connection,
            resolved: false,
        };
        let conn = guard
            .connection
            .as_mut()
            .ok_or_else(|| TransactionError::new(TransactionErrorKind::InvalidState))?
            .connection_mut()
            .map_err(|_| TransactionError::new(TransactionErrorKind::StorageUnavailable))?;
        let result = tokio::time::timeout_at(self.deadline, operation(conn)).await;
        guard.resolved = true;
        match result {
            Ok(Ok(value)) => {
                self.poison = None;
                Ok(value)
            }
            Ok(Err(error)) => {
                let kind = classify(&error);
                self.poison = Some(kind);
                Err(TransactionError::new(kind))
            }
            Err(_) => {
                guard.connection.take();
                self.active = false;
                self.poison = Some(TransactionErrorKind::DeadlineExceeded);
                Err(TransactionError::new(
                    TransactionErrorKind::DeadlineExceeded,
                ))
            }
        }
    }
    /// S3 retains its claim obligation; S2 transfers its mutation obligation to S4.
    /// A discarded token cannot clear the durable-in-context outstanding set.
    pub(crate) fn register_obligation(&mut self) -> Result<CompletionObligation, TransactionError> {
        self.check()?;
        let binding = self.binding();
        let result = self.obligations.register(binding);
        if let Err(error) = &result {
            self.poison = Some(error.kind());
        }
        result
    }
    pub(crate) fn resolve_obligation(
        &mut self,
        token: CompletionObligation,
    ) -> Result<(), TransactionError> {
        self.check()?;
        if !self.matches_binding(&token.binding) || !self.obligations.pending.remove(&token.number)
        {
            self.fail(TransactionErrorKind::ScopeMismatch);
            return Err(TransactionError::new(TransactionErrorKind::ScopeMismatch));
        }
        Ok(())
    }
    pub(crate) fn require_complete(&mut self) -> Result<(), TransactionError> {
        self.check()?;
        if !self.obligations.complete() {
            self.fail(TransactionErrorKind::CompletionRequired);
            return Err(TransactionError::new(
                TransactionErrorKind::CompletionRequired,
            ));
        }
        Ok(())
    }
    pub(crate) async fn commit(
        self,
        completion: super::transaction_audit::RequiredCompletion,
    ) -> Result<CommitReceipt, TransactionError> {
        self.commit_bound(completion.binding()).await
    }
    /// DEV10's sealed fixed Session writer completion, never a loose binding.
    pub(crate) async fn commit_session(
        self,
        completion: crate::identity::store::SessionCompletion,
    ) -> Result<CommitReceipt, TransactionError> {
        self.commit_bound(completion.transaction_binding()).await
    }
    #[cfg(target_os = "linux")]
    pub(crate) async fn commit_mfa(self, completion: crate::mfa::store::MfaCompletion) -> Result<CommitReceipt, TransactionError> {
        self.commit_bound(completion.binding()).await
    }
    /// Only the fixed private bootstrap writer can produce this audited token.
    /// Borrowing retains its commit-confirmation witness for the identity owner;
    /// the owned transaction still commits at most once through the same gate.
    #[cfg(target_os = "linux")]
    pub(crate) async fn commit_bootstrap_source(
        self,
        completion: &crate::identity::bootstrap_storage::SourceCompletion,
    ) -> Result<CommitReceipt, TransactionError> {
        self.commit_bound(completion.transaction_binding()).await
    }
    async fn commit_bound(
        mut self,
        binding: &TransactionBinding,
    ) -> Result<CommitReceipt, TransactionError> {
        let checked = if !self.matches_binding(binding) {
            self.fail(TransactionErrorKind::ScopeMismatch);
            Err(TransactionError::new(TransactionErrorKind::ScopeMismatch))
        } else {
            self.require_complete()
        };
        if let Err(error) = checked {
            let _ = self.rollback().await;
            return Err(error);
        }
        // A swallowed SQL error must not turn COMMIT's ROLLBACK command tag
        // into success. Only fixed storage ports can access the transaction.
        if let Err(error) = self
            .run(|conn| {
                Box::pin(async move {
                    sqlx::query("SELECT 1").execute(conn).await?;
                    Ok(())
                })
            })
            .await
        {
            let _ = self.rollback().await;
            return Err(error);
        }
        if Instant::now() >= self.deadline {
            let _ = self.rollback().await;
            return Err(TransactionError::new(
                TransactionErrorKind::DeadlineExceeded,
            ));
        }
        // Once sent, absence of acknowledgement is never asserted rollback.
        let committed = tokio::time::timeout_at(self.deadline, async {
            let conn = self
                .connection
                .as_mut()
                .ok_or(sqlx::Error::Protocol(String::new()))?
                .connection_mut()
                .map_err(|_| sqlx::Error::Protocol(String::new()))?;
            sqlx::query("COMMIT").execute(conn).await
        })
        .await;
        self.active = false;
        let terminal = match committed {
            Ok(Ok(_)) => Ok(()),
            Ok(Err(error)) if definitive_commit_rejection(&error) => {
                Err(TransactionError::terminal(
                    TransactionErrorKind::CommitRejected,
                    CommitStatus::Rejected,
                ))
            }
            _ => Err(TransactionError::terminal(
                TransactionErrorKind::CommitNotConfirmed,
                CommitStatus::NotConfirmed,
            )),
        };
        let closed = self.close_connection().await;
        match terminal {
            Err(error) => Err(error),
            Ok(()) if closed.is_err() => Err(TransactionError::terminal(
                TransactionErrorKind::CommitConfirmedCleanupFailed,
                CommitStatus::Confirmed,
            )),
            Ok(()) => Ok(CommitReceipt {
                binding: self.binding(),
            }),
        }
    }
    pub(crate) async fn rollback(mut self) -> Result<RollbackReceipt, TransactionError> {
        // Deliberately bypass logical poison to attempt terminal cleanup.
        let rolled = if self.active {
            tokio::time::timeout_at(self.deadline, async {
                let conn = self
                    .connection
                    .as_mut()
                    .ok_or_else(|| TransactionError::new(TransactionErrorKind::StorageUnavailable))?
                    .connection_mut()
                    .map_err(|_| TransactionError::new(TransactionErrorKind::StorageUnavailable))?;
                sqlx::query("ROLLBACK")
                    .execute(conn)
                    .await
                    .map_err(|_| TransactionError::new(TransactionErrorKind::StorageUnavailable))?;
                Ok::<(), TransactionError>(())
            })
            .await
            .unwrap_or_else(|_| {
                Err(TransactionError::new(
                    TransactionErrorKind::DeadlineExceeded,
                ))
            })
        } else {
            Err(TransactionError::new(TransactionErrorKind::InvalidState))
        };
        self.active = false;
        let closed = self.close_connection().await;
        rolled?;
        closed?;
        Ok(RollbackReceipt { _private: () })
    }
    async fn close_connection(&mut self) -> Result<(), TransactionError> {
        let connection = self
            .connection
            .take()
            .ok_or_else(|| TransactionError::new(TransactionErrorKind::StorageUnavailable))?;
        tokio::time::timeout_at(self.deadline, connection.close())
            .await
            .map_err(|_| TransactionError::new(TransactionErrorKind::DeadlineExceeded))?
            .map_err(|_| TransactionError::new(TransactionErrorKind::StorageUnavailable))
    }
}
fn classify(error: &sqlx::Error) -> TransactionErrorKind {
    use TransactionErrorKind::*;
    match error.as_database_error().and_then(|e| e.code()).as_deref() {
        Some("40001") => SerializationFailure,
        Some("40P01") => Deadlock,
        Some(code) if code.starts_with("23") => ConstraintViolation,
        Some("42501") => PermissionDenied,
        Some("57014") => DeadlineExceeded,
        _ => StorageUnavailable,
    }
}
fn definitive_commit_rejection(error: &sqlx::Error) -> bool {
    matches!(
        error.as_database_error().and_then(|e| e.code()).as_deref(),
        Some("40001" | "40P01" | "23502" | "23503" | "23505" | "23514" | "23P01")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn binding() -> TransactionBinding {
        TransactionBinding {
            identity: Arc::new(()),
        }
    }
    #[test]
    fn dropped_pending_tokens_cannot_waive_claim_or_audit_obligations() {
        let mut ledger = Obligations::default();
        drop(ledger.register(binding()).unwrap());
        drop(ledger.register(binding()).unwrap());
        assert!(!ledger.complete());
        assert_eq!(ledger.pending.len(), 2);
    }
    #[test]
    fn scope_identity_is_unique_and_retained_handle_is_same_scope() {
        let first = binding();
        assert!(first.matches(&first.retained()));
        assert!(!first.matches(&binding()));
    }
    #[test]
    fn obligation_sequence_exhaustion_cannot_reuse_a_token() {
        let mut ledger = Obligations {
            next: u64::MAX,
            ..Default::default()
        };
        assert_eq!(
            ledger.register(binding()).err().unwrap().kind(),
            TransactionErrorKind::StorageUnavailable
        );
        assert!(ledger.complete());
    }
    #[test]
    fn production_always_denies_without_a_commit_claim() {
        let error = require_product_transaction_authority().unwrap_err();
        assert_eq!(error.kind(), TransactionErrorKind::AuthorityUnavailable);
        assert_eq!(error.commit_status(), CommitStatus::NotAttempted);
    }
    #[test]
    fn commit_uncertainty_and_confirmed_cleanup_failure_are_distinct() {
        let uncertain = TransactionError::terminal(
            TransactionErrorKind::CommitNotConfirmed,
            CommitStatus::NotConfirmed,
        );
        let cleanup = TransactionError::terminal(
            TransactionErrorKind::CommitConfirmedCleanupFailed,
            CommitStatus::Confirmed,
        );
        assert_ne!(uncertain, cleanup);
        assert_eq!(uncertain.commit_status(), CommitStatus::NotConfirmed);
        assert_eq!(cleanup.commit_status(), CommitStatus::Confirmed);
        assert!(!format!("{uncertain:?} {cleanup}").contains("postgresql://"));
    }
}

#[cfg(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
pub mod isolated;
