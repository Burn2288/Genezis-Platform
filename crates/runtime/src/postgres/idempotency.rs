//! Closed local replay storage. Fixture selection is never product authority.
use super::unit_of_work::{ClaimObligation, TransactionBinding, TransactionError, TransactionErrorKind, UnitOfWork};
use genezis_contracts::PositiveInteger;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::Row;
use std::{fmt, str::FromStr};

type Result<T> = std::result::Result<T, TransactionError>;

// Finite synthetic selectors, not client-selected production actor/scope/Registry.
#[derive(Clone, Copy)]
pub enum FixtureScope { TenantA, TenantB, GlobalOwnerA, GlobalOwnerB }
#[derive(Clone, Copy)]
pub enum FixtureActor { ActorA, ActorB }
#[derive(Clone, Copy)]
pub enum FixtureChild { Create, Update }

pub(crate) struct SelectedReplayContext {
    scope_kind: &'static str, scope_id: &'static str,
    tenant_id: Option<&'static str>, global_owner_id: Option<&'static str>,
    actor_id: &'static str, command_id: &'static str,
}
impl SelectedReplayContext {
    #[cfg(all(feature="dev07-isolated-harness", debug_assertions, target_os="linux"))]
    pub(crate) fn fixture(scope: FixtureScope, actor: FixtureActor, child: FixtureChild) -> Self {
        let (scope_kind, scope_id, tenant_id, global_owner_id) = match scope {
            FixtureScope::TenantA => ("TENANT", "fixture-tenant-a", Some("fixture-tenant-a"), None),
            FixtureScope::TenantB => ("TENANT", "fixture-tenant-b", Some("fixture-tenant-b"), None),
            FixtureScope::GlobalOwnerA => ("GLOBAL_OWNER", "fixture-owner-a", None, Some("fixture-owner-a")),
            FixtureScope::GlobalOwnerB => ("GLOBAL_OWNER", "fixture-owner-b", None, Some("fixture-owner-b")),
        };
        Self { scope_kind, scope_id, tenant_id, global_owner_id,
            actor_id: match actor { FixtureActor::ActorA => "fixture-actor-a", FixtureActor::ActorB => "fixture-actor-b" },
            command_id: match child { FixtureChild::Create => "dev08.fixture.create.v1", FixtureChild::Update => "dev08.fixture.update.v1" } }
    }
    pub(crate) fn scope_kind(&self) -> &str { self.scope_kind }
    pub(crate) fn scope_id(&self) -> &str { self.scope_id }
    pub(crate) fn tenant_id(&self) -> Option<&str> { self.tenant_id }
    pub(crate) fn global_owner_id(&self) -> Option<&str> { self.global_owner_id }
    pub(crate) fn actor_id(&self) -> &str { self.actor_id }
    pub(crate) fn command_id(&self) -> &str { self.command_id }
    pub(crate) fn contract_version(&self) -> i64 { 1 }
    fn retained(&self) -> Self {
        Self { scope_kind:self.scope_kind,scope_id:self.scope_id,tenant_id:self.tenant_id,
            global_owner_id:self.global_owner_id,actor_id:self.actor_id,command_id:self.command_id }
    }
}

pub(crate) fn production_context() -> Result<SelectedReplayContext> {
    Err(TransactionError::new(TransactionErrorKind::AuthorityUnavailable))
}

pub(crate) struct CanonicalMutation {
    key: String, target: Option<String>, expected: PositiveInteger,
    expected_text: String, payload_value: i64, digest: String,
}
impl CanonicalMutation {
    pub(crate) fn fixture(key: String, target: Option<String>, expected: &str, value: i64) -> Result<Self> {
        // Bounded fixture contract: no generic secret-bearing JSON or raw caller digest.
        if key.is_empty() || key.chars().count()>2048 || target.as_ref().is_some_and(|s| s.is_empty() || s.chars().count()>2048) {
            return Err(TransactionError::new(TransactionErrorKind::InvalidRequest));
        }
        let expected = PositiveInteger::from_str(expected).map_err(|_| TransactionError::new(TransactionErrorKind::InvalidRequest))?;
        let expected_text = expected.to_string();
        // Exact integer tokens are internal strings in the canonical hash envelope;
        // this avoids JCS binary64 rounding and does not change any wire schema.
        let envelope = serde_json::json!({"input":{"value_exact":value.to_string()},"target":target,
            "expected_version_exact":expected_text,"contract_version":1});
        let canonical = serde_json_canonicalizer::to_vec(&envelope)
            .map_err(|_| TransactionError::new(TransactionErrorKind::InvalidRequest))?;
        let digest = format!("{:x}",Sha256::digest(canonical));
        Ok(Self { key,target,expected,expected_text,payload_value:value,digest })
    }
}

pub(crate) struct ReplayClaim {
    binding: TransactionBinding, obligation: ClaimObligation,
    context: SelectedReplayContext, id: String, request: CanonicalMutation,
}
impl ReplayClaim {
    pub(crate) fn binding(&self) -> &TransactionBinding { &self.binding }
    pub(crate) fn claim_id(&self) -> &str { &self.id }
    pub(crate) fn scope_kind(&self) -> &str { self.context.scope_kind() }
    pub(crate) fn scope_id(&self) -> &str { self.context.scope_id() }
    pub(crate) fn tenant_id(&self) -> Option<&str> { self.context.tenant_id() }
    pub(crate) fn global_owner_id(&self) -> Option<&str> { self.context.global_owner_id() }
    pub(crate) fn actor_id(&self) -> &str { self.context.actor_id() }
    pub(crate) fn command_id(&self) -> &str { self.context.command_id() }
    pub(crate) fn contract_version(&self) -> i64 { self.context.contract_version() }
    pub(crate) fn target(&self) -> Option<&str> { self.request.target.as_deref() }
    pub(crate) fn expected_version(&self) -> &PositiveInteger { &self.request.expected }
    pub(crate) fn expected_version_text(&self) -> &str { &self.request.expected_text }
    pub(crate) fn payload_sha256(&self) -> &str { &self.request.digest }
    pub(crate) fn payload_value(&self) -> i64 { self.request.payload_value }
}

// Only the fixed audit writer can supply these IDs from its actual persisted rows.
// Deserialization is private storage verification; unknown keys/types are denied.
#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct ClosedResult {
    record_id: String, version: i64, mutation_receipt_id: String,
    audit_event_id: String, event_id: String,
}
pub(crate) struct ReplayCandidate {
    binding: TransactionBinding, context: SelectedReplayContext,
    id: String, digest: String, target: Option<String>, result: ClosedResult,
}
pub(crate) struct PendingResult {
    binding: TransactionBinding, claim_id: String, digest: String, result: ClosedResult,
}
pub(crate) struct ReplayResult {
    binding: TransactionBinding, result: ClosedResult,
}
impl PendingResult {
    pub(crate) fn binding(&self) -> &TransactionBinding { &self.binding }
    pub(crate) fn claim_id(&self) -> &str { &self.claim_id }
    pub(crate) fn payload_sha256(&self) -> &str { &self.digest }
    pub(crate) fn record_id(&self) -> &str { &self.result.record_id }
    pub(crate) fn version(&self) -> i64 { self.result.version }
    pub(crate) fn mutation_receipt_id(&self) -> &str { &self.result.mutation_receipt_id }
    pub(crate) fn audit_event_id(&self) -> &str { &self.result.audit_event_id }
    pub(crate) fn event_id(&self) -> &str { &self.result.event_id }
}
impl ReplayResult {
    pub(crate) fn binding(&self) -> &TransactionBinding { &self.binding }
    pub(crate) fn record_id(&self) -> &str { &self.result.record_id }
    pub(crate) fn version(&self) -> i64 { self.result.version }
    pub(crate) fn mutation_receipt_id(&self) -> &str { &self.result.mutation_receipt_id }
    pub(crate) fn audit_event_id(&self) -> &str { &self.result.audit_event_id }
    pub(crate) fn event_id(&self) -> &str { &self.result.event_id }
}
pub(crate) enum ClaimOutcome { Claimed(ReplayClaim), Existing(ReplayCandidate) }
macro_rules! redacted {
    ($($t:ty),* $(,)?) => {$ (impl fmt::Debug for $t { fn fmt(&self,f:&mut fmt::Formatter<'_>)->fmt::Result {f.write_str(concat!(stringify!($t),"([redacted])"))} })*};
}
redacted!(SelectedReplayContext,CanonicalMutation,ReplayClaim,ReplayCandidate,PendingResult,ReplayResult,ClaimOutcome);

fn reject<T>(uow: &mut UnitOfWork, kind: TransactionErrorKind) -> Result<T> {
    uow.fail(kind); Err(TransactionError::new(kind))
}
