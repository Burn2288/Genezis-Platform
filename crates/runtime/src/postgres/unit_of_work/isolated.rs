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
