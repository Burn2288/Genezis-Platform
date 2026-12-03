//! Finite synthetic transaction composition, never production authority.
use super::{TransactionError, TransactionErrorKind};
use crate::postgres::idempotency::{CanonicalMutation, FixtureChild};
pub use crate::postgres::idempotency::{FixtureActor, FixtureScope};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FixtureOperation { Create, Update }
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FixtureFault {
    None, RollbackAfterMutation, DropAfterMutation, DropClaim,
    DropObligationBeforeCommit, StatementErrorBeforeCommit,
    SwallowedStatementErrorBeforeCommit, WaitDuringQuery, CancelDuringQuery,
}
pub struct FixtureTransactionRequest {
    scope: FixtureScope, actor: FixtureActor, operation: FixtureOperation,
    canonical: CanonicalMutation, fault: FixtureFault,
}
impl FixtureTransactionRequest {
    pub fn create(scope: FixtureScope, actor: FixtureActor, key: String, value: i64) -> Result<Self, TransactionError> {
        Ok(Self { scope, actor, operation: FixtureOperation::Create,
            canonical: CanonicalMutation::fixture(key, None, "1", value)?, fault: FixtureFault::None })
    }
    pub fn update(scope: FixtureScope, actor: FixtureActor, key: String, target: String, expected_version: String, value: i64) -> Result<Self, TransactionError> {
        Ok(Self { scope, actor, operation: FixtureOperation::Update,
            canonical: CanonicalMutation::fixture(key, Some(target), &expected_version, value)?, fault: FixtureFault::None })
    }
    pub fn with_fault(mut self, fault: FixtureFault) -> Self { self.fault = fault; self }
    fn child(&self) -> FixtureChild { match self.operation { FixtureOperation::Create => FixtureChild::Create, FixtureOperation::Update => FixtureChild::Update } }
}
pub struct FixtureCommittedOutcome { receipt: String, aggregate: String, version: i64, replay: bool }
impl FixtureCommittedOutcome {
    pub fn receipt_id(&self) -> &str { &self.receipt }
    pub fn aggregate_id(&self) -> &str { &self.aggregate }
    pub fn aggregate_version(&self) -> i64 { self.version }
    pub fn is_replay(&self) -> bool { self.replay }
}
pub enum FixtureTransactionResult { Committed(FixtureCommittedOutcome), RolledBack, DroppedWithoutCommit }

use super::UnitOfWork;
use crate::postgres::{cas, idempotency, transaction_audit, PostgresConnection};
use tokio::time::Instant;

enum PreparedStep {
    Complete(transaction_audit::RequiredCompletion, bool),
    Rollback,
    Drop,
}

/// The sole normal fixture entry. It consumes the supplied accepted connection.
pub async fn execute_fixture(
    connection: PostgresConnection,
    request: FixtureTransactionRequest,
    deadline: Instant,
) -> Result<FixtureTransactionResult, TransactionError> {
    let mut uow = UnitOfWork::begin_isolated(connection, deadline).await?;
    let fault = request.fault;
    let prepared = match prepare(&mut uow, request).await {
        Ok(value) => value,
        Err(error) => { let _ = uow.rollback().await; return Err(error); }
    };
    match prepared {
        PreparedStep::Rollback => {
            uow.rollback().await?;
            Ok(FixtureTransactionResult::RolledBack)
        }
        PreparedStep::Drop => {
            drop(uow);
            Ok(FixtureTransactionResult::DroppedWithoutCommit)
        }
        PreparedStep::Complete(completion, replay) => {
            let pending = match completion.pending_output(&mut uow) {
                Ok(value) => value,
                Err(error) => { let _ = uow.rollback().await; return Err(error); }
            };
            match fault {
                FixtureFault::DropObligationBeforeCommit => {
                    // A real registered obligation, deliberately discarded.
                    // Even a genuine S4 completion cannot waive this obligation.
                    let extra = uow.register_obligation()?;
                    drop(extra);
                }
                FixtureFault::StatementErrorBeforeCommit => {
                    let _failed = uow.run(|conn| Box::pin(async move {
                        sqlx::query("SELECT 1 / 0").execute(conn).await?; Ok(())
                    })).await;
                }
                FixtureFault::SwallowedStatementErrorBeforeCommit => {
                    // Explicit negative fixture: simulate a broken storage port
                    // hiding the server error. Production ports MUST NOT do this.
                    uow.run(|conn| Box::pin(async move {
                        let _failed = sqlx::query("SELECT 1 / 0").execute(conn).await;
                        Ok(())
                    })).await?;
                }
                _ => {}
            }
            let committed = uow.commit(completion).await?;
            let (receipt, aggregate, version) = pending.confirmed_result(&committed)?;
            Ok(FixtureTransactionResult::Committed(FixtureCommittedOutcome {
                receipt, aggregate, version, replay,
            }))
        }
    }
}

async fn prepare(uow: &mut UnitOfWork, request: FixtureTransactionRequest) -> Result<PreparedStep, TransactionError> {
    let context = idempotency::SelectedReplayContext::fixture(request.scope, request.actor, request.child());
    let outcome = idempotency::claim(uow, &context, &request.canonical).await?;
    match outcome {
        idempotency::ClaimOutcome::Existing(candidate) => {
            if request.fault != FixtureFault::None {
                uow.fail(TransactionErrorKind::InvalidRequest);
                return Err(TransactionError::new(TransactionErrorKind::InvalidRequest));
            }
            let replay = idempotency::revalidate_replay(uow, candidate).await?;
            let completion = transaction_audit::prepare_replay(uow, replay)?;
            Ok(PreparedStep::Complete(completion, true))
        }
        idempotency::ClaimOutcome::Claimed(claim) => {
            if request.fault == FixtureFault::DropClaim {
                drop(claim);
                // The exact error must be CompletionRequired. An unexpectedly
                // empty outstanding set yields InvalidState, not a false pass.
                uow.require_complete()?;
                uow.fail(TransactionErrorKind::InvalidState);
                return Err(TransactionError::new(TransactionErrorKind::InvalidState));
            }
            if matches!(request.fault, FixtureFault::WaitDuringQuery | FixtureFault::CancelDuringQuery) {
                let deadline = uow.deadline();
                let sleep = uow.run(|conn| Box::pin(async move {
                    sqlx::query("SELECT pg_catalog.pg_sleep(60)").execute(conn).await?; Ok(())
                }));
                if request.fault == FixtureFault::CancelDuringQuery {
                    let cutoff = deadline.min(Instant::now() + std::time::Duration::from_millis(50));
                    match tokio::time::timeout_at(cutoff, sleep).await {
                        Ok(result) => result?,
                        Err(_) => {
                            uow.fail(TransactionErrorKind::DeadlineExceeded);
                            return Err(TransactionError::new(TransactionErrorKind::DeadlineExceeded));
                        }
                    }
                } else { sleep.await?; }
            }
            let mutation = match request.operation {
                FixtureOperation::Create => cas::create_probe_record(uow, &claim).await?,
                FixtureOperation::Update => cas::compare_and_swap_probe_record(uow, &claim).await?,
            };
            match request.fault {
                FixtureFault::RollbackAfterMutation => return Ok(PreparedStep::Rollback),
                FixtureFault::DropAfterMutation => return Ok(PreparedStep::Drop),
                _ => {}
            }
            let audited = transaction_audit::record_required_audit(uow, &mutation, &claim).await?;
            let result = idempotency::complete(uow, claim, &audited).await?;
            let completion = transaction_audit::bind_outcome(uow, mutation, audited, result)?;
            Ok(PreparedStep::Complete(completion, false))
        }
    }
}

/// Closed two-connection negative probe, not a completion constructor or pool.
/// Both connections are supplied through the same accepted DEV07 connection API.
pub async fn probe_cross_completion(
    connection: PostgresConnection,
    other: PostgresConnection,
    request: FixtureTransactionRequest,
    deadline: Instant,
) -> Result<FixtureTransactionResult, TransactionError> {
    let mut first = UnitOfWork::begin_isolated(connection, deadline).await?;
    let prepared = prepare(&mut first, request).await;
    let completion = match prepared {
        Ok(PreparedStep::Complete(value, _)) => value,
        Ok(_) => { let _ = first.rollback().await; drop(other); return Err(TransactionError::new(TransactionErrorKind::InvalidRequest)); }
        Err(error) => { let _ = first.rollback().await; drop(other); return Err(error); }
    };
    let second = match UnitOfWork::begin_isolated(other, deadline).await {
        Ok(value) => value,
        Err(error) => { let _ = first.rollback().await; return Err(error); }
    };
    let attempted = second.commit(completion).await;
    let cleanup = first.rollback().await;
    match attempted {
        Err(error) => Err(error),
        Ok(_) => { cleanup?; Err(TransactionError::new(TransactionErrorKind::InvalidState)) }
    }
}
