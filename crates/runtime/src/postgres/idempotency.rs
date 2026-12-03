//! Closed local replay storage. Fixture selection is never product authority.
use super::unit_of_work::{
    CompletionObligation, TransactionBinding, TransactionError, TransactionErrorKind, UnitOfWork,
};
use genezis_contracts::PositiveInteger;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::Row;
use std::{fmt, str::FromStr};

type Result<T> = std::result::Result<T, TransactionError>;

// Finite synthetic selectors, not client-selected production actor/scope/Registry.
#[derive(Clone, Copy)]
pub enum FixtureScope {
    TenantA,
    TenantB,
    GlobalOwnerA,
    GlobalOwnerB,
}
#[derive(Clone, Copy)]
pub enum FixtureActor {
    ActorA,
    ActorB,
}
#[derive(Clone, Copy)]
pub enum FixtureChild {
    Create,
    Update,
}

pub(crate) struct SelectedReplayContext {
    scope_kind: &'static str,
    scope_id: &'static str,
    tenant_id: Option<&'static str>,
    global_owner_id: Option<&'static str>,
    actor_id: &'static str,
    command_id: &'static str,
}
impl SelectedReplayContext {
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    pub(crate) fn fixture(scope: FixtureScope, actor: FixtureActor, child: FixtureChild) -> Self {
        let (scope_kind, scope_id, tenant_id, global_owner_id) = match scope {
            FixtureScope::TenantA => ("TENANT", "fixture-tenant-a", Some("fixture-tenant-a"), None),
            FixtureScope::TenantB => ("TENANT", "fixture-tenant-b", Some("fixture-tenant-b"), None),
            FixtureScope::GlobalOwnerA => (
                "GLOBAL_OWNER",
                "fixture-owner-a",
                None,
                Some("fixture-owner-a"),
            ),
            FixtureScope::GlobalOwnerB => (
                "GLOBAL_OWNER",
                "fixture-owner-b",
                None,
                Some("fixture-owner-b"),
            ),
        };
        Self {
            scope_kind,
            scope_id,
            tenant_id,
            global_owner_id,
            actor_id: match actor {
                FixtureActor::ActorA => "fixture-actor-a",
                FixtureActor::ActorB => "fixture-actor-b",
            },
            command_id: match child {
                FixtureChild::Create => "dev08.fixture.create.v1",
                FixtureChild::Update => "dev08.fixture.update.v1",
            },
        }
    }
    pub(crate) fn scope_kind(&self) -> &str {
        self.scope_kind
    }
    pub(crate) fn scope_id(&self) -> &str {
        self.scope_id
    }
    pub(crate) fn tenant_id(&self) -> Option<&str> {
        self.tenant_id
    }
    pub(crate) fn global_owner_id(&self) -> Option<&str> {
        self.global_owner_id
    }
    pub(crate) fn actor_id(&self) -> &str {
        self.actor_id
    }
    pub(crate) fn command_id(&self) -> &str {
        self.command_id
    }
    pub(crate) fn contract_version(&self) -> i64 {
        1
    }
    fn retained(&self) -> Self {
        Self {
            scope_kind: self.scope_kind,
            scope_id: self.scope_id,
            tenant_id: self.tenant_id,
            global_owner_id: self.global_owner_id,
            actor_id: self.actor_id,
            command_id: self.command_id,
        }
    }
}

pub(crate) fn production_context() -> Result<SelectedReplayContext> {
    Err(TransactionError::new(
        TransactionErrorKind::AuthorityUnavailable,
    ))
}

pub(crate) struct CanonicalMutation {
    key: String,
    target: Option<String>,
    expected: PositiveInteger,
    expected_text: String,
    payload_value: i64,
    digest: String,
}
impl CanonicalMutation {
    pub(crate) fn fixture(
        key: String,
        target: Option<String>,
        expected: &str,
        value: i64,
    ) -> Result<Self> {
        // Bounded fixture contract: no generic secret-bearing JSON or raw caller digest.
        if key.is_empty()
            || key.chars().count() > 2048
            || target
                .as_ref()
                .is_some_and(|s| s.is_empty() || s.chars().count() > 2048)
        {
            return Err(TransactionError::new(TransactionErrorKind::InvalidRequest));
        }
        let expected = PositiveInteger::from_str(expected)
            .map_err(|_| TransactionError::new(TransactionErrorKind::InvalidRequest))?;
        let expected_text = expected.to_string();
        // Exact integer tokens are internal strings in the canonical hash envelope;
        // this avoids JCS binary64 rounding and does not change any wire schema.
        let envelope = serde_json::json!({"input":{"value_exact":value.to_string()},"target":target,
            "expected_version_exact":expected_text,"contract_version":1});
        let canonical = serde_json_canonicalizer::to_vec(&envelope)
            .map_err(|_| TransactionError::new(TransactionErrorKind::InvalidRequest))?;
        let digest = format!("{:x}", Sha256::digest(canonical));
        Ok(Self {
            key,
            target,
            expected,
            expected_text,
            payload_value: value,
            digest,
        })
    }
}

pub(crate) struct ReplayClaim {
    binding: TransactionBinding,
    obligation: CompletionObligation,
    context: SelectedReplayContext,
    id: String,
    request: CanonicalMutation,
}
impl ReplayClaim {
    pub(crate) fn binding(&self) -> &TransactionBinding {
        &self.binding
    }
    pub(crate) fn claim_id(&self) -> &str {
        &self.id
    }
    pub(crate) fn scope_kind(&self) -> &str {
        self.context.scope_kind()
    }
    pub(crate) fn scope_id(&self) -> &str {
        self.context.scope_id()
    }
    pub(crate) fn tenant_id(&self) -> Option<&str> {
        self.context.tenant_id()
    }
    pub(crate) fn global_owner_id(&self) -> Option<&str> {
        self.context.global_owner_id()
    }
    pub(crate) fn actor_id(&self) -> &str {
        self.context.actor_id()
    }
    pub(crate) fn command_id(&self) -> &str {
        self.context.command_id()
    }
    pub(crate) fn contract_version(&self) -> i64 {
        self.context.contract_version()
    }
    pub(crate) fn target(&self) -> Option<&str> {
        self.request.target.as_deref()
    }
    pub(crate) fn expected_version(&self) -> &PositiveInteger {
        &self.request.expected
    }
    pub(crate) fn expected_version_text(&self) -> &str {
        &self.request.expected_text
    }
    pub(crate) fn payload_sha256(&self) -> &str {
        &self.request.digest
    }
    pub(crate) fn payload_digest(&self) -> &str {
        &self.request.digest
    }
    pub(crate) fn payload_value(&self) -> i64 {
        self.request.payload_value
    }
}

// Only the fixed audit writer can supply these IDs from its actual persisted rows.
// Deserialization is private storage verification; unknown keys/types are denied.
#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct ClosedResult {
    record_id: String,
    version: i64,
    mutation_receipt_id: String,
    audit_event_id: String,
    event_id: String,
}
pub(crate) struct ReplayCandidate {
    binding: TransactionBinding,
    context: SelectedReplayContext,
    id: String,
    digest: String,
    target: Option<String>,
    result: ClosedResult,
}
pub(crate) struct PendingResult {
    binding: TransactionBinding,
    claim_id: String,
    digest: String,
    result: ClosedResult,
}
pub(crate) struct ReplayResult {
    binding: TransactionBinding,
    result: ClosedResult,
}
impl PendingResult {
    pub(crate) fn binding(&self) -> &TransactionBinding {
        &self.binding
    }
    pub(crate) fn claim_id(&self) -> &str {
        &self.claim_id
    }
    pub(crate) fn payload_sha256(&self) -> &str {
        &self.digest
    }
    pub(crate) fn record_id(&self) -> &str {
        &self.result.record_id
    }
    pub(crate) fn version(&self) -> i64 {
        self.result.version
    }
    pub(crate) fn mutation_receipt_id(&self) -> &str {
        &self.result.mutation_receipt_id
    }
    pub(crate) fn audit_event_id(&self) -> &str {
        &self.result.audit_event_id
    }
    pub(crate) fn event_id(&self) -> &str {
        &self.result.event_id
    }
}
impl ReplayResult {
    pub(crate) fn binding(&self) -> &TransactionBinding {
        &self.binding
    }
    pub(crate) fn record_id(&self) -> &str {
        &self.result.record_id
    }
    pub(crate) fn version(&self) -> i64 {
        self.result.version
    }
    pub(crate) fn mutation_receipt_id(&self) -> &str {
        &self.result.mutation_receipt_id
    }
    pub(crate) fn audit_event_id(&self) -> &str {
        &self.result.audit_event_id
    }
    pub(crate) fn event_id(&self) -> &str {
        &self.result.event_id
    }
}
pub(crate) enum ClaimOutcome {
    Claimed(ReplayClaim),
    Existing(ReplayCandidate),
}
macro_rules! redacted {
    ($($t:ty),* $(,)?) => {$ (impl fmt::Debug for $t { fn fmt(&self,f:&mut fmt::Formatter<'_>)->fmt::Result {f.write_str(concat!(stringify!($t),"([redacted])"))} })*};
}
redacted!(
    SelectedReplayContext,
    CanonicalMutation,
    ReplayClaim,
    ReplayCandidate,
    PendingResult,
    ReplayResult,
    ClaimOutcome
);

fn reject<T>(uow: &mut UnitOfWork, kind: TransactionErrorKind) -> Result<T> {
    uow.fail(kind);
    Err(TransactionError::new(kind))
}

impl CanonicalMutation {
    fn retained(&self) -> Self {
        Self {
            key: self.key.clone(),
            target: self.target.clone(),
            expected: self.expected.clone(),
            expected_text: self.expected_text.clone(),
            payload_value: self.payload_value,
            digest: self.digest.clone(),
        }
    }
}
impl ClosedResult {
    fn decode(raw: &str) -> std::result::Result<Self, TransactionErrorKind> {
        let result: Self =
            serde_json::from_str(raw).map_err(|_| TransactionErrorKind::InvalidReceipt)?;
        if result.version <= 0
            || [
                &result.record_id,
                &result.mutation_receipt_id,
                &result.audit_event_id,
                &result.event_id,
            ]
            .iter()
            .any(|id| id.is_empty() || id.chars().count() > 128)
        {
            return Err(TransactionErrorKind::InvalidReceipt);
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn request(expected: &str, value: i64) -> CanonicalMutation {
        CanonicalMutation::fixture("test-key".into(), None, expected, value).unwrap()
    }
    #[test]
    fn canonical_request_preserves_exact_expected_integer_and_nonsecret_value() {
        assert_eq!(request("1", 4).digest, request("1.0e0", 4).digest);
        assert_ne!(
            request("9007199254740992", 4).digest,
            request("9007199254740993", 4).digest
        );
        assert_ne!(
            request("1", 9007199254740992).digest,
            request("1", 9007199254740993).digest
        );
        assert_ne!(request("1", 4).digest, request("2", 4).digest);
        assert_ne!(request("1", 4).digest, request("1", 5).digest);
        assert_eq!(
            request("9223372036854775808", 4).expected_text,
            "9223372036854775808e0"
        );
    }
    #[test]
    fn canonical_null_target_is_distinct_and_key_is_not_payload() {
        let absent = request("1", 4);
        let mut other_key = absent.retained();
        other_key.key = "other-key".into();
        assert_eq!(absent.digest, other_key.digest);
        let existing =
            CanonicalMutation::fixture("test-key".into(), Some("record-a".into()), "1", 4).unwrap();
        assert_ne!(absent.digest, existing.digest);
        assert!(
            CanonicalMutation::fixture("test-key".into(), Some(String::new()), "1", 4).is_err()
        );
        assert!(CanonicalMutation::fixture(String::new(), None, "1", 4).is_err());
        assert!(CanonicalMutation::fixture("k".repeat(2049), None, "1", 4).is_err());
    }
    #[test]
    fn saved_result_requires_exact_closed_safe_shape() {
        let valid = r#"{"record_id":"r","version":1,"mutation_receipt_id":"m","audit_event_id":"a","event_id":"e"}"#;
        assert!(ClosedResult::decode(valid).is_ok());
        assert!(ClosedResult::decode(&valid.replace("\"version\":1", "\"version\":0")).is_err());
        assert!(
            ClosedResult::decode(&valid.replace("\"record_id\":\"r\"", "\"record_id\":\"\""))
                .is_err()
        );
        assert!(
            ClosedResult::decode(&valid.replace(
                "\"event_id\":\"e\"",
                "\"event_id\":\"e\",\"secret\":\"canary\""
            ))
            .is_err()
        );
        assert!(
            ClosedResult::decode(&valid.replace("\"version\":1", "\"version\":1,\"version\":2"))
                .is_err()
        );
    }
    #[test]
    fn input_and_closed_context_diagnostics_do_not_disclose_values() {
        let request = CanonicalMutation::fixture(
            "private-key-canary".into(),
            Some("private-target-canary".into()),
            "1",
            12345,
        )
        .unwrap();
        let text = format!("{request:?}");
        assert!(!text.contains("private"));
        assert!(!text.contains("12345"));
        let error = production_context().unwrap_err();
        assert_eq!(error.kind(), TransactionErrorKind::AuthorityUnavailable);
        assert!(!format!("{error:?}").contains("canary"));
    }
}

// Compatibility spellings selected by the actual audit writer; immutable only.
impl PendingResult {
    pub(crate) fn aggregate_id(&self) -> &str {
        self.record_id()
    }
    pub(crate) fn aggregate_version(&self) -> i64 {
        self.version()
    }
    pub(crate) fn payload_digest(&self) -> &str {
        self.payload_sha256()
    }
    pub(crate) fn receipt_id(&self) -> &str {
        self.mutation_receipt_id()
    }
    pub(crate) fn audit_id(&self) -> &str {
        self.audit_event_id()
    }
}
impl ReplayResult {
    pub(crate) fn aggregate_id(&self) -> &str {
        self.record_id()
    }
    pub(crate) fn aggregate_version(&self) -> i64 {
        self.version()
    }
    pub(crate) fn receipt_id(&self) -> &str {
        self.mutation_receipt_id()
    }
    pub(crate) fn audit_id(&self) -> &str {
        self.audit_event_id()
    }
}

/// The fixture authority is an actual locked database row, not a caller permit.
async fn current_visibility(uow: &mut UnitOfWork, context: &SelectedReplayContext) -> Result<()> {
    let kind = context.scope_kind.to_owned();
    let scope = context.scope_id.to_owned();
    let actor = context.actor_id.to_owned();
    let child = context.command_id.to_owned();
    let fact=uow.run(move |conn| Box::pin(async move {
        sqlx::query("SELECT allowed AND NOT revoked AND NOT deleted AND restore_ready AND epoch>0 AND version>0 AND pg_catalog.isfinite(expires_at) AND expires_at>pg_catalog.clock_timestamp() AS admitted FROM public.dev08_fixture_authority WHERE scope_kind=$1 AND scope_id=$2 AND actor_id=$3 AND command_id=$4 AND contract_version=1 FOR SHARE")
            .bind(kind).bind(scope).bind(actor).bind(child).fetch_optional(conn).await?
            .map(|r| r.try_get::<bool,_>("admitted")).transpose()
    })).await?;
    if fact != Some(true) {
        return reject(uow, TransactionErrorKind::ReplayDenied);
    }
    Ok(())
}

fn valid_fixture_mode(context: &SelectedReplayContext, request: &CanonicalMutation) -> bool {
    match context.command_id {
        "dev08.fixture.create.v1" => {
            request.target.is_none()
                && request.expected
                    == PositiveInteger::from_str("1").expect("fixed positive integer")
        }
        "dev08.fixture.update.v1" => request.target.is_some(),
        _ => false,
    }
}

pub(crate) async fn claim(
    uow: &mut UnitOfWork,
    context: &SelectedReplayContext,
    request: &CanonicalMutation,
) -> Result<ClaimOutcome> {
    if !valid_fixture_mode(context, request) {
        return reject(uow, TransactionErrorKind::InvalidRequest);
    }
    current_visibility(uow, context).await?;
    let obligation = uow.register_obligation()?;
    let kind = context.scope_kind.to_owned();
    let tenant = context.tenant_id.map(str::to_owned);
    let owner = context.global_owner_id.map(str::to_owned);
    let actor = context.actor_id.to_owned();
    let child = context.command_id.to_owned();
    let target = request.target.clone();
    let key = request.key.clone();
    let digest = request.digest.clone();
    let inserted=uow.run(move |conn| Box::pin(async move {
        sqlx::query_scalar::<_,String>("INSERT INTO public.dev08_fixture_idempotency_record(id,version,created_at,updated_at,scope_kind,tenant_id,global_owner_id,actor_id,command_id,contract_version,target_key,client_key,payload_digest,result,expires_at,state) SELECT pg_catalog.gen_random_uuid()::text,1,t,t,$1,$2,$3,$4,$5,1,$6,$7,$8,NULL,t+interval '604800 seconds','CLAIMED' FROM (SELECT pg_catalog.clock_timestamp() AS t) AS instant ON CONFLICT DO NOTHING RETURNING id")
            .bind(kind).bind(tenant).bind(owner).bind(actor).bind(child).bind(target).bind(key).bind(digest).fetch_optional(conn).await
    })).await?;
    if let Some(id) = inserted {
        return Ok(ClaimOutcome::Claimed(ReplayClaim {
            binding: uow.binding(),
            obligation,
            context: context.retained(),
            id,
            request: request.retained(),
        }));
    }
    // At READ COMMITTED this is a NEW statement snapshot after the UNIQUE wait.
    let kind = context.scope_kind.to_owned();
    let tenant = context.tenant_id.map(str::to_owned);
    let owner = context.global_owner_id.map(str::to_owned);
    let actor = context.actor_id.to_owned();
    let child = context.command_id.to_owned();
    let target = request.target.clone();
    let key = request.key.clone();
    let row=uow.run(move |conn| Box::pin(async move {
        sqlx::query("SELECT id,payload_digest,result::text AS result,mutation_receipt_id,state,expires_at<=pg_catalog.clock_timestamp() AS expired,pg_catalog.isfinite(created_at) AND pg_catalog.isfinite(updated_at) AND pg_catalog.isfinite(expires_at) AND created_at<=pg_catalog.clock_timestamp() AND updated_at>=created_at AND expires_at=created_at+interval '604800 seconds' AND version=1 AS valid FROM public.dev08_fixture_idempotency_record WHERE scope_kind=$1 AND tenant_id IS NOT DISTINCT FROM $2 AND global_owner_id IS NOT DISTINCT FROM $3 AND actor_id=$4 AND command_id=$5 AND contract_version=1 AND target_key IS NOT DISTINCT FROM $6 AND client_key=$7 FOR UPDATE")
            .bind(kind).bind(tenant).bind(owner).bind(actor).bind(child).bind(target).bind(key).fetch_optional(conn).await?
            .map(|r| Ok::<_,sqlx::Error>((r.try_get::<String,_>("id")?,r.try_get::<String,_>("payload_digest")?,r.try_get::<Option<String>,_>("result")?,r.try_get::<Option<String>,_>("mutation_receipt_id")?,r.try_get::<String,_>("state")?,r.try_get::<bool,_>("expired")?,r.try_get::<bool,_>("valid")?))).transpose()
    })).await?;
    let Some((id, digest, raw, receipt, state, expired, valid)) = row else {
        return reject(uow, TransactionErrorKind::InvalidReceipt);
    };
    if !valid {
        return reject(uow, TransactionErrorKind::InvalidReceipt);
    }
    if expired {
        return reject(uow, TransactionErrorKind::RetentionExpired);
    }
    if digest != request.digest {
        return reject(uow, TransactionErrorKind::IdempotencyConflict);
    }
    if state != "COMMITTED" {
        return reject(uow, TransactionErrorKind::Busy);
    }
    let result = match raw.as_deref().map(ClosedResult::decode) {
        Some(Ok(result)) => result,
        _ => return reject(uow, TransactionErrorKind::InvalidReceipt),
    };
    if receipt.as_deref() != Some(result.mutation_receipt_id.as_str()) {
        return reject(uow, TransactionErrorKind::InvalidReceipt);
    }
    // No new claim on the existing branch; its temporary obligation is resolved
    // only after the actual locked receipt has passed all shape/digest checks.
    uow.resolve_obligation(obligation)?;
    Ok(ClaimOutcome::Existing(ReplayCandidate {
        binding: uow.binding(),
        context: context.retained(),
        id,
        digest,
        target: request.target.clone(),
        result,
    }))
}

pub(crate) async fn complete(
    uow: &mut UnitOfWork,
    claim: ReplayClaim,
    audited: &super::transaction_audit::AuditedMutation,
) -> Result<PendingResult> {
    if !uow.matches_binding(&claim.binding)
        || !uow.matches_binding(audited.binding())
        || claim.id != audited.claim_id()
        || claim.request.digest != audited.payload_digest()
        || claim
            .target()
            .is_some_and(|target| target != audited.aggregate_id())
    {
        return reject(uow, TransactionErrorKind::BindingMismatch);
    }
    let version = audited.aggregate_version();
    let expected = if claim.target().is_none() {
        version == 1
    } else {
        version > 1
            && PositiveInteger::from_str(&(version - 1).to_string())
                .ok()
                .as_ref()
                == Some(&claim.request.expected)
    };
    if !expected {
        return reject(uow, TransactionErrorKind::InvalidReceipt);
    }
    current_visibility(uow, &claim.context).await?;
    let result = ClosedResult {
        record_id: audited.aggregate_id().to_owned(),
        version,
        mutation_receipt_id: audited.receipt_id().to_owned(),
        audit_event_id: audited.audit_id().to_owned(),
        event_id: audited.event_id().to_owned(),
    };
    let raw = match serde_json::to_string(&result) {
        Ok(s) => s,
        Err(_) => return reject(uow, TransactionErrorKind::InvalidReceipt),
    };
    if ClosedResult::decode(&raw).is_err() {
        return reject(uow, TransactionErrorKind::InvalidReceipt);
    }
    let id = claim.id.clone();
    let digest = claim.request.digest.clone();
    let receipt = result.mutation_receipt_id.clone();
    let changed=uow.run(move |conn| Box::pin(async move {
        Ok(sqlx::query("UPDATE public.dev08_fixture_idempotency_record SET result=$1::jsonb,mutation_receipt_id=$2,state='COMMITTED',updated_at=pg_catalog.clock_timestamp() WHERE id=$3 AND payload_digest=$4 AND state='CLAIMED' AND expires_at>pg_catalog.clock_timestamp()")
            .bind(raw).bind(receipt).bind(id).bind(digest).execute(conn).await?.rows_affected())
    })).await?;
    if changed != 1 {
        return reject(uow, TransactionErrorKind::InvalidReceipt);
    }
    uow.resolve_obligation(claim.obligation)?;
    Ok(PendingResult {
        binding: uow.binding(),
        claim_id: claim.id,
        digest: claim.request.digest,
        result,
    })
}

pub(crate) async fn revalidate_replay(
    uow: &mut UnitOfWork,
    candidate: ReplayCandidate,
) -> Result<ReplayResult> {
    if !uow.matches_binding(&candidate.binding) {
        return reject(uow, TransactionErrorKind::BindingMismatch);
    }
    current_visibility(uow, &candidate.context).await?;
    let id = candidate.id;
    let digest = candidate.digest;
    let context = candidate.context;
    let receipt = candidate.result.mutation_receipt_id.clone();
    let audit = candidate.result.audit_event_id.clone();
    let event = candidate.result.event_id.clone();
    let record = candidate.result.record_id.clone();
    let version = candidate.result.version;
    let kind = context.scope_kind.to_owned();
    let scope = context.scope_id.to_owned();
    let actor = context.actor_id.to_owned();
    let child = context.command_id.to_owned();
    let target = candidate.target;
    let valid = uow
        .run(move |conn| {
            Box::pin(async move {
                sqlx::query_scalar::<_, bool>(REPLAY_LINK_SQL)
                    .bind(id)
                    .bind(digest)
                    .bind(receipt)
                    .bind(audit)
                    .bind(event)
                    .bind(record)
                    .bind(version)
                    .bind(kind)
                    .bind(scope)
                    .bind(actor)
                    .bind(child)
                    .bind(target)
                    .fetch_one(conn)
                    .await
            })
        })
        .await?;
    if !valid {
        return reject(uow, TransactionErrorKind::InvalidReceipt);
    }
    Ok(ReplayResult {
        binding: uow.binding(),
        result: candidate.result,
    })
}

const REPLAY_LINK_SQL: &str = r#"
SELECT EXISTS(
 SELECT 1 FROM public.dev08_fixture_idempotency_record i
 JOIN public.dev08_fixture_mutation_receipt r ON r.id=i.mutation_receipt_id AND r.scope_kind=i.scope_kind AND r.scope_id=i.scope_id
 JOIN public.dev08_fixture_audit_event a ON a.mutation_receipt_id=r.id AND a.scope_kind=r.scope_kind AND a.scope_id=r.scope_id
 JOIN public.dev08_fixture_event e ON e.mutation_receipt_id=r.id AND e.scope_kind=r.scope_kind AND e.scope_id=r.scope_id
 WHERE i.id=$1 AND i.payload_digest=$2 AND i.state='COMMITTED' AND i.expires_at>pg_catalog.clock_timestamp()
 AND r.id=$3 AND a.id=$4 AND e.id=$5 AND r.aggregate_id=$6 AND r.aggregate_version=$7
 AND i.scope_kind=$8 AND i.scope_id=$9 AND i.actor_id=$10 AND i.command_id=$11 AND i.contract_version=1 AND i.target_key IS NOT DISTINCT FROM $12
 AND r.semantic_claim_id=i.id AND a.semantic_claim_id=i.id AND e.semantic_claim_id=i.id
 AND r.actor_id=i.actor_id AND r.command_id=i.command_id AND r.payload_digest=i.payload_digest
 AND a.actor_id=i.actor_id AND e.actor_id=i.actor_id AND a.aggregate_id=r.aggregate_id AND e.aggregate_id=r.aggregate_id
 AND a.aggregate_version=r.aggregate_version AND e.aggregate_version=r.aggregate_version
 AND i.result->>'record_id'=r.aggregate_id AND (i.result->>'version')::bigint=r.aggregate_version
 AND i.result->>'mutation_receipt_id'=r.id AND i.result->>'audit_event_id'=a.id AND i.result->>'event_id'=e.id
)
"#;

#[cfg(test)]
mod mode_tests {
    use super::*;
    #[test]
    fn absent_create_requires_mathematical_one_not_display_spelling() {
        let mut context = SelectedReplayContext {
            scope_kind: "TENANT",
            scope_id: "fixture-tenant-a",
            tenant_id: Some("fixture-tenant-a"),
            global_owner_id: None,
            actor_id: "fixture-actor-a",
            command_id: "dev08.fixture.create.v1",
        };
        let one = CanonicalMutation::fixture("k".into(), None, "1.0e0", 5).unwrap();
        assert!(valid_fixture_mode(&context, &one));
        let two = CanonicalMutation::fixture("k".into(), None, "2", 5).unwrap();
        assert!(!valid_fixture_mode(&context, &two));
        let target = CanonicalMutation::fixture("k".into(), Some("record".into()), "1", 5).unwrap();
        assert!(!valid_fixture_mode(&context, &target));
        context.command_id = "dev08.fixture.update.v1";
        assert!(valid_fixture_mode(&context, &target));
        assert!(!valid_fixture_mode(&context, &one));
        context.command_id = "unregistered";
        assert!(!valid_fixture_mode(&context, &target));
    }
}
