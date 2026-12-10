//! B08-R2 primary-UOW private bootstrap STORAGE, not provider/receipt authority.
//! Exact base eded8ba7. S1 declares this sibling in identity/mod.rs.
//! Row DTOs below mirror frozen closed storage shapes; only actual SQL creates
//! Locked<T>/SchemaGate. No serde/Clone constructor for those proofs. S1/S3/S5
//! MUST check current policy, external auth generation/readiness/privacy and
//! signatures; stored IDs/JSON/current-row metadata never substitute for them.
//! All SQL goes through the existing IdentityUnitOfWork::mfa_kernel(). No pool,
//! startup DDL, seeding, network call, direct COMMIT or cookie producer here.
use super::store::{DbUtc, IdentityUnitOfWork, UowBinding};
use crate::postgres::unit_of_work::{TransactionError, TransactionErrorKind};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
pub(crate) type Result<T> = std::result::Result<T, TransactionError>;
pub(crate) const MAX_SAFE_INTEGER: i64 = 9_007_199_254_740_991;
pub(crate) const MIGRATION_SQL: &str =
    include_str!("../../../../migrations/20261210_identity_bootstrap.sql");
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum ContextState {
    Issued,
    Verified,
    Bound,
    Consumed,
    Expired,
    Revoked,
}
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum AdmissionState {
    Verified,
    Bound,
    Consumed,
    Expired,
    Revoked,
}
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum IdentityAdmission {
    CreateReserved,
    ExistingExactBinding,
}
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum ReceiptKind {
    Candidate,
    Nomination,
    Final,
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ContextRow {
    pub(crate) id: String,
    pub(crate) version: i64,
    pub(crate) created_at: DateTime<Utc>,
    pub(crate) updated_at: DateTime<Utc>,
    pub(crate) deployment_id: String,
    pub(crate) state: ContextState,
    pub(crate) bootstrap_audience: String,
    pub(crate) client_id: String,
    pub(crate) identity_bot_id: String,
    pub(crate) policy_version: i64,
    pub(crate) policy_sha256: String,
    pub(crate) trust_registry_version: i64,
    pub(crate) nonce_hash: String,
    pub(crate) initiator_hash: String,
    pub(crate) csrf_hash: String,
    pub(crate) mac_key_version: i64,
    pub(crate) expires_at: DateTime<Utc>,
    pub(crate) admission_id: Option<String>,
    pub(crate) candidate_receipt_id: Option<String>,
    pub(crate) final_receipt_id: Option<String>,
    pub(crate) consume_receipt_id: Option<String>,
    pub(crate) auth_generation: i64,
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AdmissionRow {
    pub(crate) id: String,
    pub(crate) version: i64,
    pub(crate) created_at: DateTime<Utc>,
    pub(crate) updated_at: DateTime<Utc>,
    pub(crate) deployment_id: String,
    pub(crate) state: AdmissionState,
    pub(crate) context_id: String,
    pub(crate) identity_id: String,
    pub(crate) identity_admission: IdentityAdmission,
    pub(crate) identity_link_receipt_id: (),
    pub(crate) identity_epoch: i64,
    pub(crate) existing_provider_binding_id: Option<String>,
    pub(crate) existing_provider_binding_version: Option<i64>,
    pub(crate) provider: String,
    pub(crate) provider_subject: String,
    pub(crate) oidc_subject_sha256: String,
    pub(crate) audience: String,
    pub(crate) client_id: String,
    pub(crate) nonce_hash: String,
    pub(crate) assertion_mac: String,
    pub(crate) mac_key_version: i64,
    pub(crate) jwks_sha256: String,
    pub(crate) policy_version: i64,
    pub(crate) policy_sha256: String,
    pub(crate) trust_registry_version: i64,
    pub(crate) provider_issued_at: i64,
    pub(crate) verified_at: DateTime<Utc>,
    pub(crate) expires_at: DateTime<Utc>,
    pub(crate) nomination_digest: Option<String>,
    pub(crate) prospective_project_id: Option<String>,
    pub(crate) final_receipt_id: Option<String>,
    pub(crate) consume_receipt_id: Option<String>,
    pub(crate) auth_generation: i64,
    pub(crate) provider_key_id: String,
    pub(crate) provider_key_sha256: String,
    pub(crate) provider_expires_at: i64,
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ReceiptRecord {
    pub(crate) id: String,
    pub(crate) deployment_id: String,
    pub(crate) context_id: String,
    pub(crate) kind: ReceiptKind,
    pub(crate) body: Value,
    pub(crate) body_sha256: String,
    pub(crate) created_at: DateTime<Utc>,
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AssertionUse {
    pub(crate) deployment_id: String,
    pub(crate) provider_issuer: String,
    pub(crate) client_id: String,
    pub(crate) nonce_hash: String,
    pub(crate) assertion_mac: String,
    pub(crate) mac_key_version: i64,
    pub(crate) context_id: String,
    pub(crate) admission_id: String,
    pub(crate) identity_id: String,
    pub(crate) consumed_at: DateTime<Utc>,
    pub(crate) expires_at: DateTime<Utc>,
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SessionConsume {
    pub(crate) deployment_id: String,
    pub(crate) context_id: String,
    pub(crate) admission_id: String,
    pub(crate) final_receipt_id: String,
    pub(crate) nomination_receipt_id: String,
    pub(crate) identity_id: String,
    pub(crate) provider_binding_id: String,
    pub(crate) session_id: String,
    pub(crate) bootstrap_nomination_id: String,
    pub(crate) mutation_receipt_id: String,
    pub(crate) command_id: String,
    pub(crate) committed_at: DateTime<Utc>,
}

fn id_ok(s: &str) -> bool {
    !s.is_empty() && s.chars().count() <= 128 && !s.contains('\0')
}
fn hash_ok(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn decimal_ok(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 20
        && s.as_bytes()[0] != b'0'
        && s.bytes().all(|b| b.is_ascii_digit())
}
fn reject<T>(u: &mut IdentityUnitOfWork, kind: TransactionErrorKind) -> Result<T> {
    u.fail(kind);
    Err(TransactionError::new(kind))
}
fn same(u: &mut IdentityUnitOfWork, b: &UowBinding, c: &DbUtc) -> Result<()> {
    if !u.matches_binding(b) || !u.matches_binding(c.binding()) {
        return reject(u, TransactionErrorKind::BindingMismatch);
    }
    Ok(())
}
impl ContextRow {
    pub(crate) fn valid(&self) -> bool {
        self.shape_links()
            && id_ok(&self.id)
            && (0 < self.version && self.version <= MAX_SAFE_INTEGER)
            && id_ok(&self.deployment_id)
            && id_ok(&self.bootstrap_audience)
            && decimal_ok(&self.client_id)
            && decimal_ok(&self.identity_bot_id)
            && (0 < self.policy_version && self.policy_version <= MAX_SAFE_INTEGER)
            && hash_ok(&self.policy_sha256)
            && (0 < self.trust_registry_version && self.trust_registry_version <= MAX_SAFE_INTEGER)
            && hash_ok(&self.nonce_hash)
            && hash_ok(&self.initiator_hash)
            && hash_ok(&self.csrf_hash)
            && (0 < self.mac_key_version && self.mac_key_version <= MAX_SAFE_INTEGER)
            && self.admission_id.as_deref().is_none_or(id_ok)
            && self.candidate_receipt_id.as_deref().is_none_or(id_ok)
            && self.final_receipt_id.as_deref().is_none_or(id_ok)
            && self.consume_receipt_id.as_deref().is_none_or(id_ok)
            && (0 < self.auth_generation && self.auth_generation <= MAX_SAFE_INTEGER)
    }
}
impl AdmissionRow {
    pub(crate) fn valid(&self) -> bool {
        self.shape_links()
            && id_ok(&self.id)
            && (0 < self.version && self.version <= MAX_SAFE_INTEGER)
            && id_ok(&self.deployment_id)
            && id_ok(&self.context_id)
            && id_ok(&self.identity_id)
            && (0 < self.identity_epoch && self.identity_epoch <= MAX_SAFE_INTEGER)
            && self
                .existing_provider_binding_id
                .as_deref()
                .is_none_or(id_ok)
            && self
                .existing_provider_binding_version
                .is_none_or(|v| 0 < v && v <= MAX_SAFE_INTEGER)
            && id_ok(&self.provider)
            && self.provider == "TELEGRAM"
            && decimal_ok(&self.provider_subject)
            && hash_ok(&self.oidc_subject_sha256)
            && id_ok(&self.audience)
            && decimal_ok(&self.client_id)
            && hash_ok(&self.nonce_hash)
            && hash_ok(&self.assertion_mac)
            && (0 < self.mac_key_version && self.mac_key_version <= MAX_SAFE_INTEGER)
            && hash_ok(&self.jwks_sha256)
            && (0 < self.policy_version && self.policy_version <= MAX_SAFE_INTEGER)
            && hash_ok(&self.policy_sha256)
            && (0 < self.trust_registry_version && self.trust_registry_version <= MAX_SAFE_INTEGER)
            && (0 <= self.provider_issued_at && self.provider_issued_at <= MAX_SAFE_INTEGER)
            && self.nomination_digest.as_deref().is_none_or(hash_ok)
            && self.prospective_project_id.as_deref().is_none_or(id_ok)
            && self.final_receipt_id.as_deref().is_none_or(id_ok)
            && self.consume_receipt_id.as_deref().is_none_or(id_ok)
            && (0 < self.auth_generation && self.auth_generation <= MAX_SAFE_INTEGER)
            && id_ok(&self.provider_key_id)
            && hash_ok(&self.provider_key_sha256)
            && (0 < self.provider_expires_at && self.provider_expires_at <= MAX_SAFE_INTEGER)
    }
}
impl ReceiptRecord {
    pub(crate) fn valid(&self) -> bool {
        id_ok(&self.id)
            && id_ok(&self.deployment_id)
            && id_ok(&self.context_id)
            && hash_ok(&self.body_sha256)
    }
}
impl AssertionUse {
    pub(crate) fn valid(&self) -> bool {
        id_ok(&self.deployment_id)
            && id_ok(&self.provider_issuer)
            && self.provider_issuer == "https://oauth.telegram.org"
            && decimal_ok(&self.client_id)
            && hash_ok(&self.nonce_hash)
            && hash_ok(&self.assertion_mac)
            && (0 < self.mac_key_version && self.mac_key_version <= MAX_SAFE_INTEGER)
            && id_ok(&self.context_id)
            && id_ok(&self.admission_id)
            && id_ok(&self.identity_id)
    }
}
impl SessionConsume {
    pub(crate) fn valid(&self) -> bool {
        id_ok(&self.deployment_id)
            && id_ok(&self.context_id)
            && id_ok(&self.admission_id)
            && id_ok(&self.final_receipt_id)
            && id_ok(&self.nomination_receipt_id)
            && id_ok(&self.identity_id)
            && id_ok(&self.provider_binding_id)
            && id_ok(&self.session_id)
            && id_ok(&self.bootstrap_nomination_id)
            && id_ok(&self.mutation_receipt_id)
            && id_ok(&self.command_id)
            && self.command_id == "CR-02.bootstrap.session.establish.v1"
    }
}

/// Locked SQL data only; intentionally not Clone, Deserialize or a provider fact.
pub(crate) struct Locked<T> {
    row: T,
    binding: UowBinding,
}
impl<T> Locked<T> {
    pub(crate) fn row(&self) -> &T {
        &self.row
    }
    pub(crate) fn binding(&self) -> &UowBinding {
        &self.binding
    }
    pub(crate) fn matches(&self, u: &IdentityUnitOfWork) -> bool {
        u.matches_binding(&self.binding)
    }
}
pub(crate) struct SchemaGate {
    binding: UowBinding,
}
impl SchemaGate {
    pub(crate) fn matches(&self, u: &IdentityUnitOfWork) -> bool {
        u.matches_binding(&self.binding)
    }
}
/// Signed migration ledger checksum AND actual private tables/ACLs; never DDL.
/// Normal primary readiness/installed-release admission still belongs to S1.
pub(crate) async fn require_schema(u: &mut IdentityUnitOfWork, c: &DbUtc) -> Result<SchemaGate> {
    if !u.matches_binding(c.binding()) {
        return reject(u, TransactionErrorKind::BindingMismatch);
    }
    let sha = format!("{:x}", Sha256::digest(MIGRATION_SQL.as_bytes()));
    let ok = u
        .mfa_kernel()
        .run(move |conn| {
            Box::pin(async move {
                sqlx::query_scalar::<_, bool>(SCHEMA_CHECK)
                    .bind(sha)
                    .fetch_one(conn)
                    .await
            })
        })
        .await?;
    if !ok {
        return reject(u, TransactionErrorKind::PhysicalRepresentationUnavailable);
    }
    Ok(SchemaGate {
        binding: u.binding(),
    })
}
pub(crate) async fn lock_context(
    u: &mut IdentityUnitOfWork,
    g: &SchemaGate,
    c: &DbUtc,
    id: &str,
) -> Result<Locked<ContextRow>> {
    same(u, &g.binding, c)?;
    if !id_ok(id) {
        return reject(u, TransactionErrorKind::InvalidRequest);
    }
    let id = id.to_owned();
    let raw=u.mfa_kernel().run(move|conn|Box::pin(async move{
  sqlx::query_scalar::<_,String>("SELECT row_to_json(c)::text FROM identity_private.bootstrap_telegram_context c WHERE id=$1 FOR UPDATE").bind(id).fetch_optional(conn).await
 })).await?;
    let row: ContextRow = match raw.and_then(|s| serde_json::from_str(&s).ok()) {
        Some(r) => r,
        None => return reject(u, TransactionErrorKind::InvalidState),
    };
    if !row.valid() {
        return reject(u, TransactionErrorKind::PhysicalRepresentationUnavailable);
    }
    Ok(Locked {
        row,
        binding: u.binding(),
    })
}
pub(crate) async fn lock_admission(
    u: &mut IdentityUnitOfWork,
    c: &DbUtc,
    ctx: &Locked<ContextRow>,
) -> Result<Option<Locked<AdmissionRow>>> {
    same(u, &ctx.binding, c)?;
    let Some(id) = ctx.row.admission_id.clone() else {
        return Ok(None);
    };
    let raw=u.mfa_kernel().run(move|conn|Box::pin(async move{
  sqlx::query_scalar::<_,String>("SELECT row_to_json(a)::text FROM identity_private.bootstrap_telegram_admission a WHERE id=$1 FOR UPDATE").bind(id).fetch_optional(conn).await
 })).await?;
    let row: AdmissionRow = match raw.and_then(|s| serde_json::from_str(&s).ok()) {
        Some(r) => r,
        None => return reject(u, TransactionErrorKind::InvalidState),
    };
    if !row.valid() || row.context_id != ctx.row.id || row.deployment_id != ctx.row.deployment_id {
        return reject(u, TransactionErrorKind::InvalidState);
    }
    Ok(Some(Locked {
        row,
        binding: u.binding(),
    }))
}
pub(crate) const SCHEMA_CHECK: &str = r#"SELECT EXISTS(SELECT 1 FROM public.schema_migrations WHERE checksum::text=$1 AND status='APPLIED' AND finished_at IS NOT NULL AND isfinite(finished_at)) AND (SELECT array_agg(c.relname||':'||a.attname||':'||pg_catalog.format_type(a.atttypid,a.atttypmod)||':'||a.attnotnull::text ORDER BY c.relname::text COLLATE "C",a.attname::text COLLATE "C") FROM pg_catalog.pg_class c JOIN pg_catalog.pg_namespace n ON n.oid=c.relnamespace JOIN pg_catalog.pg_attribute a ON a.attrelid=c.oid WHERE n.nspname='identity_private' AND c.relkind='r' AND a.attnum>0 AND NOT a.attisdropped) = ARRAY['bootstrap_assertion_use:admission_id:text:true','bootstrap_assertion_use:assertion_mac:text:true','bootstrap_assertion_use:client_id:text:true','bootstrap_assertion_use:consumed_at:timestamp with time zone:true','bootstrap_assertion_use:context_id:text:true','bootstrap_assertion_use:deployment_id:text:true','bootstrap_assertion_use:expires_at:timestamp with time zone:true','bootstrap_assertion_use:identity_id:text:true','bootstrap_assertion_use:mac_key_version:bigint:true','bootstrap_assertion_use:nonce_hash:text:true','bootstrap_assertion_use:provider_issuer:text:true','bootstrap_receipt:body:jsonb:true','bootstrap_receipt:body_sha256:text:true','bootstrap_receipt:context_id:text:true','bootstrap_receipt:created_at:timestamp with time zone:true','bootstrap_receipt:deployment_id:text:true','bootstrap_receipt:id:text:true','bootstrap_receipt:kind:text:true','bootstrap_session_consume:admission_id:text:true','bootstrap_session_consume:bootstrap_nomination_id:text:true','bootstrap_session_consume:command_id:text:true','bootstrap_session_consume:committed_at:timestamp with time zone:true','bootstrap_session_consume:context_id:text:true','bootstrap_session_consume:deployment_id:text:true','bootstrap_session_consume:final_receipt_id:text:true','bootstrap_session_consume:identity_id:text:true','bootstrap_session_consume:mutation_receipt_id:text:true','bootstrap_session_consume:nomination_receipt_id:text:true','bootstrap_session_consume:provider_binding_id:text:true','bootstrap_session_consume:session_id:text:true','bootstrap_source_mutation:admission_version:bigint:false','bootstrap_source_mutation:context_id:text:true','bootstrap_source_mutation:context_version:bigint:true','bootstrap_source_mutation:created_at:timestamp with time zone:true','bootstrap_source_mutation:id:text:true','bootstrap_source_mutation:payload_sha256:text:true','bootstrap_source_mutation:port:text:true','bootstrap_telegram_admission:assertion_mac:text:true','bootstrap_telegram_admission:audience:text:true','bootstrap_telegram_admission:auth_generation:bigint:true','bootstrap_telegram_admission:client_id:text:true','bootstrap_telegram_admission:consume_receipt_id:text:false','bootstrap_telegram_admission:context_id:text:true','bootstrap_telegram_admission:created_at:timestamp with time zone:true','bootstrap_telegram_admission:deployment_id:text:true','bootstrap_telegram_admission:existing_provider_binding_id:text:false','bootstrap_telegram_admission:existing_provider_binding_version:bigint:false','bootstrap_telegram_admission:expires_at:timestamp with time zone:true','bootstrap_telegram_admission:final_receipt_id:text:false','bootstrap_telegram_admission:id:text:true','bootstrap_telegram_admission:identity_admission:text:true','bootstrap_telegram_admission:identity_epoch:bigint:true','bootstrap_telegram_admission:identity_id:text:true','bootstrap_telegram_admission:identity_link_receipt_id:text:false','bootstrap_telegram_admission:jwks_sha256:text:true','bootstrap_telegram_admission:mac_key_version:bigint:true','bootstrap_telegram_admission:nomination_digest:text:false','bootstrap_telegram_admission:nonce_hash:text:true','bootstrap_telegram_admission:oidc_subject_sha256:text:true','bootstrap_telegram_admission:policy_sha256:text:true','bootstrap_telegram_admission:policy_version:bigint:true','bootstrap_telegram_admission:prospective_project_id:text:false','bootstrap_telegram_admission:provider:text:true','bootstrap_telegram_admission:provider_expires_at:bigint:true','bootstrap_telegram_admission:provider_issued_at:bigint:true','bootstrap_telegram_admission:provider_key_id:text:true','bootstrap_telegram_admission:provider_key_sha256:text:true','bootstrap_telegram_admission:provider_subject:text:true','bootstrap_telegram_admission:state:text:true','bootstrap_telegram_admission:trust_registry_version:bigint:true','bootstrap_telegram_admission:updated_at:timestamp with time zone:true','bootstrap_telegram_admission:verified_at:timestamp with time zone:true','bootstrap_telegram_admission:version:bigint:true','bootstrap_telegram_context:admission_id:text:false','bootstrap_telegram_context:auth_generation:bigint:true','bootstrap_telegram_context:bootstrap_audience:text:true','bootstrap_telegram_context:candidate_receipt_id:text:false','bootstrap_telegram_context:client_id:text:true','bootstrap_telegram_context:consume_receipt_id:text:false','bootstrap_telegram_context:created_at:timestamp with time zone:true','bootstrap_telegram_context:csrf_hash:text:true','bootstrap_telegram_context:deployment_id:text:true','bootstrap_telegram_context:expires_at:timestamp with time zone:true','bootstrap_telegram_context:final_receipt_id:text:false','bootstrap_telegram_context:id:text:true','bootstrap_telegram_context:identity_bot_id:text:true','bootstrap_telegram_context:initiator_hash:text:true','bootstrap_telegram_context:mac_key_version:bigint:true','bootstrap_telegram_context:nonce_hash:text:true','bootstrap_telegram_context:policy_sha256:text:true','bootstrap_telegram_context:policy_version:bigint:true','bootstrap_telegram_context:state:text:true','bootstrap_telegram_context:trust_registry_version:bigint:true','bootstrap_telegram_context:updated_at:timestamp with time zone:true','bootstrap_telegram_context:version:bigint:true']::text[] AND NOT EXISTS(SELECT 1 FROM pg_catalog.pg_namespace n CROSS JOIN LATERAL aclexplode(COALESCE(n.nspacl,acldefault('n',n.nspowner))) a WHERE n.nspname='identity_private' AND a.grantee=0) AND NOT EXISTS(SELECT 1 FROM pg_catalog.pg_class c JOIN pg_catalog.pg_namespace n ON n.oid=c.relnamespace CROSS JOIN LATERAL aclexplode(COALESCE(c.relacl,acldefault('r',c.relowner))) a WHERE n.nspname='identity_private' AND (a.grantee=0 OR c.relowner<>n.nspowner)) AND (SELECT count(*) FROM pg_catalog.pg_index i JOIN pg_catalog.pg_class idx ON idx.oid=i.indexrelid JOIN pg_catalog.pg_namespace n ON n.oid=idx.relnamespace WHERE n.nspname='identity_private' AND i.indisunique AND i.indisvalid AND idx.relname IN ('bootstrap_telegram_context_pkey','bootstrap_telegram_admission_context_id_key','bootstrap_live_provider_tuple','bootstrap_receipt_context_id_kind_key','bootstrap_assertion_use_pkey','bootstrap_session_consume_pkey','bootstrap_session_consume_context_id_key','bootstrap_session_consume_session_id_key'))=8 AND (SELECT count(*) FROM pg_catalog.pg_trigger t JOIN pg_catalog.pg_class c ON c.oid=t.tgrelid JOIN pg_catalog.pg_namespace n ON n.oid=c.relnamespace WHERE n.nspname='identity_private' AND NOT t.tgisinternal AND t.tgenabled='O' AND t.tgname IN ('bootstrap_receipt_immutable','bootstrap_assertion_immutable','bootstrap_consume_immutable'))=3 AND NOT EXISTS(SELECT 1 FROM pg_catalog.pg_class c JOIN pg_catalog.pg_namespace n ON n.oid=c.relnamespace WHERE n.nspname='identity_private' AND c.relkind='r' AND (NOT has_table_privilege(current_user,c.oid,'SELECT') OR NOT has_table_privilege(current_user,c.oid,'INSERT') OR (c.relname IN ('bootstrap_telegram_context','bootstrap_telegram_admission') AND NOT has_table_privilege(current_user,c.oid,'UPDATE'))))"#;

use super::principal::{
    IdentityEpoch, IdentityId, IdentityRecord, IdentityState, ProviderBindingRecord,
    ProviderBindingState, ProviderTuple,
};
use crate::postgres::unit_of_work::{CommitReceipt, CompletionObligation, TransactionBinding};
use genezis_contracts::{OpaqueId, PositiveInteger};
use sqlx::Row;

/// Actual primary tuple/identity metadata. Existing principal types are reused;
/// this does not construct ServerVerifiedSubject/BoundBootstrapSubject.
pub(crate) struct ProviderIdentityLock {
    binding: UowBinding,
    context_id: String,
    tuple: ProviderTuple,
    provider: Option<ProviderBindingRecord>,
    identity: Option<IdentityRecord>,
}
impl ProviderIdentityLock {
    pub(crate) fn binding(&self) -> &UowBinding {
        &self.binding
    }
    pub(crate) fn tuple(&self) -> &ProviderTuple {
        &self.tuple
    }
    pub(crate) fn provider(&self) -> Option<&ProviderBindingRecord> {
        self.provider.as_ref()
    }
    pub(crate) fn identity(&self) -> Option<&IdentityRecord> {
        self.identity.as_ref()
    }
}
/// Native kernel completion. ROOT/S1 must wire a sealed commit entry to the
/// existing commit_bound; do NOT fake MfaCompletion or issue cookies early.
pub(crate) struct SourceCompletion {
    binding: TransactionBinding,
    receipt_id: String,
    context_id: String,
    context_version: i64,
}
impl SourceCompletion {
    pub(crate) fn transaction_binding(&self) -> &TransactionBinding {
        &self.binding
    }
    pub(crate) fn confirm(self, committed: &CommitReceipt) -> Result<SourceMutationReceipt> {
        if !committed.matches_binding(&self.binding) {
            return Err(TransactionError::new(TransactionErrorKind::BindingMismatch));
        }
        Ok(SourceMutationReceipt {
            receipt_id: self.receipt_id,
            context_id: self.context_id,
            context_version: self.context_version,
        })
    }
}
pub(crate) struct SourceMutationReceipt {
    pub(crate) receipt_id: String,
    pub(crate) context_id: String,
    pub(crate) context_version: i64,
}
fn encode<T: Serialize>(u: &mut IdentityUnitOfWork, v: &T) -> Result<String> {
    match serde_json::to_string(v) {
        Ok(s) => Ok(s),
        Err(_) => reject(u, TransactionErrorKind::InvalidRequest),
    }
}
fn step_version(u: &mut IdentityUnitOfWork, v: i64) -> Result<i64> {
    if !(1..MAX_SAFE_INTEGER).contains(&v) {
        return reject(u, TransactionErrorKind::VersionConflict);
    }
    Ok(v + 1)
}
fn state_text<T: Serialize>(state: &T) -> String {
    serde_json::to_value(state)
        .expect("closed enum")
        .as_str()
        .expect("closed string")
        .to_owned()
}
fn fresh_id() -> Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::getrandom(&mut bytes)
        .map_err(|_| TransactionError::new(TransactionErrorKind::StorageUnavailable))?;
    Ok(format!(
        "bs-{}",
        bytes.iter().map(|b| format!("{b:02x}")).collect::<String>()
    ))
}
async fn advisory(u: &mut IdentityUnitOfWork, domain: &[u8], parts: &[&str]) -> Result<()> {
    let mut hash = Sha256::new();
    hash.update(domain);
    for value in parts {
        hash.update((value.len() as u64).to_be_bytes());
        hash.update(value.as_bytes());
    }
    let digest: [u8; 32] = hash.finalize().into();
    let key = i64::from_be_bytes(digest[..8].try_into().expect("eight"));
    u.mfa_kernel()
        .run(move |conn| {
            Box::pin(async move {
                sqlx::query("SELECT pg_catalog.pg_advisory_xact_lock($1)")
                    .bind(key)
                    .execute(conn)
                    .await?;
                Ok(())
            })
        })
        .await
}
fn live(u: &mut IdentityUnitOfWork, ctx: &Locked<ContextRow>, clock: &DbUtc) -> Result<()> {
    same(u, &ctx.binding, clock)?;
    if ctx.row.expires_at <= clock.value()
        || matches!(
            ctx.row.state,
            ContextState::Expired | ContextState::Revoked | ContextState::Consumed
        )
    {
        return reject(u, TransactionErrorKind::RetentionExpired);
    }
    Ok(())
}
fn lineage(
    u: &mut IdentityUnitOfWork,
    c: &DbUtc,
    ctx: &Locked<ContextRow>,
    a: &Locked<AdmissionRow>,
    p: &ProviderIdentityLock,
) -> Result<()> {
    live(u, ctx, c)?;
    same(u, &a.binding, c)?;
    same(u, &p.binding, c)?;
    if ctx.row.admission_id.as_deref() != Some(&a.row.id)
        || a.row.context_id != ctx.row.id
        || p.context_id != ctx.row.id
        || a.row.expires_at <= c.value()
        || a.row.audience != p.tuple.audience()
        || a.row.provider_subject != p.tuple.provider_subject()
    {
        return reject(u, TransactionErrorKind::InvalidReceipt);
    }
    Ok(())
}

/// Begin's count-and-insert is atomic across devices/deployments. No eviction or
/// automatic schema initialization. CSPRNG nonce/handle hashes come from S1/S3.
pub(crate) async fn begin_context(
    u: &mut IdentityUnitOfWork,
    g: &SchemaGate,
    c: &DbUtc,
    mut row: ContextRow,
) -> Result<(Locked<ContextRow>, SourceCompletion)> {
    same(u, &g.binding, c)?;
    if !row.valid()
        || row.version != 1
        || row.state != ContextState::Issued
        || row.admission_id.is_some()
        || row.candidate_receipt_id.is_some()
        || row.final_receipt_id.is_some()
        || row.consume_receipt_id.is_some()
    {
        return reject(u, TransactionErrorKind::InvalidRequest);
    }
    advisory(u, b"GENEZIS/BOOTSTRAP/GLOBAL-QUOTA/v1\0", &[]).await?;
    let now = u.db_utc().await?;
    if row.expires_at <= now.value()
        || row.expires_at > now.value() + chrono::Duration::seconds(300)
    {
        return reject(u, TransactionErrorKind::RetentionExpired);
    }
    let deployment = row.deployment_id.clone();
    let initiator = row.initiator_hash.clone();
    let instant = now.value().to_rfc3339();
    let counts=u.mfa_kernel().run(move|conn|Box::pin(async move{
        sqlx::query_as::<_,(i64,i64,i64,i64,i64)>("SELECT count(*),count(*) FILTER(WHERE state IN ('ISSUED','VERIFIED','BOUND') AND expires_at>$3::text::timestamptz),count(*) FILTER(WHERE deployment_id=$1 AND created_at>$3::text::timestamptz-interval '60 seconds'),count(*) FILTER(WHERE deployment_id=$1 AND initiator_hash=$2 AND created_at>$3::text::timestamptz-interval '60 seconds'),count(*) FILTER(WHERE deployment_id=$1 AND initiator_hash=$2 AND state IN ('ISSUED','VERIFIED','BOUND') AND expires_at>$3::text::timestamptz) FROM identity_private.bootstrap_telegram_context")
        .bind(deployment).bind(initiator).bind(instant).fetch_one(conn).await
    })).await?;
    if counts.0 >= 100_000 || counts.1 >= 1000 || counts.2 >= 100 || counts.3 >= 10 || counts.4 >= 3
    {
        return reject(u, TransactionErrorKind::Busy);
    }
    row.created_at = now.value();
    row.updated_at = now.value();
    let obligation = u.mfa_kernel().register_obligation()?;
    let json = encode(u, &row)?;
    u.mfa_kernel().run(move|conn|Box::pin(async move {sqlx::query("INSERT INTO identity_private.bootstrap_telegram_context SELECT n.* FROM jsonb_populate_record(NULL::identity_private.bootstrap_telegram_context,$1::text::jsonb) n").bind(json).execute(conn).await?;Ok(())})).await?;
    let completion = audit(
        u,
        &now,
        &row,
        None,
        "identity.bootstrap.telegram.begin.v1",
        obligation,
    )
    .await?;
    Ok((
        Locked {
            row,
            binding: u.binding(),
        },
        completion,
    ))
}
/// Exact lock order context -> admission (if present) -> provider tuple ->
/// InternalIdentity. Uses the SAME advisory domain as native identity/store.rs.
pub(crate) async fn lock_provider_identity(
    u: &mut IdentityUnitOfWork,
    c: &DbUtc,
    ctx: &Locked<ContextRow>,
    admission: Option<&Locked<AdmissionRow>>,
    subject: &str,
) -> Result<ProviderIdentityLock> {
    same(u, &ctx.binding, c)?;
    match (&ctx.row.admission_id, admission) {
        (None, None) => {}
        (Some(id), Some(a)) if id == &a.row.id && a.row.context_id == ctx.row.id => {
            same(u, &a.binding, c)?;
        }
        _ => return reject(u, TransactionErrorKind::InvalidState),
    }
    if !decimal_ok(subject) {
        return reject(u, TransactionErrorKind::InvalidRequest);
    }
    let tuple = match ProviderTuple::telegram(&ctx.row.bootstrap_audience, subject) {
        Ok(v) => v,
        Err(_) => return reject(u, TransactionErrorKind::InvalidRequest),
    };
    advisory(
        u,
        b"GENEZIS/DEV10/PROVIDER-TUPLE/v1\0",
        &["TELEGRAM", tuple.audience(), tuple.provider_subject()],
    )
    .await?;
    let audience = tuple.audience().to_owned();
    let external = subject.to_owned();
    let raw=u.mfa_kernel().run(move|conn|Box::pin(async move {sqlx::query("SELECT id,version,identity_id,provider,audience,provider_subject,pg_catalog.to_char(verified_at AT TIME ZONE 'UTC','YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') AS verified_at,state FROM dev10_identity.provider_binding WHERE provider='TELEGRAM' AND audience=$1 AND provider_subject=$2 FOR UPDATE").bind(audience).bind(external).fetch_optional(conn).await})).await?;
    let provider = if let Some(row) = raw {
        let parsed = (|| -> Option<ProviderBindingRecord> {
            let version: i64 = row.try_get("version").ok()?;
            if !(1..=MAX_SAFE_INTEGER).contains(&version) {
                return None;
            }
            let status: String = row.try_get("state").ok()?;
            if status != "VERIFIED" {
                return None;
            }
            Some(ProviderBindingRecord::from_storage(
                OpaqueId::try_from(row.try_get::<String, _>("id").ok()?).ok()?,
                version.to_string().parse::<PositiveInteger>().ok()?,
                IdentityId::parse_selector(row.try_get::<String, _>("identity_id").ok()?).ok()?,
                tuple.clone(),
                DateTime::parse_from_rfc3339(&row.try_get::<String, _>("verified_at").ok()?)
                    .ok()?
                    .with_timezone(&Utc),
                ProviderBindingState::Verified,
            ))
        })();
        match parsed {
            Some(v) => Some(v),
            None => return reject(u, TransactionErrorKind::AuthorityUnavailable),
        }
    } else {
        None
    };
    let identity = if let Some(p) = &provider {
        let id = p.identity_id().as_str().to_owned();
        let row=u.mfa_kernel().run(move|conn|Box::pin(async move {sqlx::query("SELECT id,version,identity_epoch,state FROM dev10_identity.internal_identity WHERE id=$1 FOR UPDATE").bind(id).fetch_optional(conn).await})).await?;
        let parsed = row.and_then(|r| {
            let v: i64 = r.try_get("version").ok()?;
            let e: i64 = r.try_get("identity_epoch").ok()?;
            let state: String = r.try_get("state").ok()?;
            if !(1..=MAX_SAFE_INTEGER).contains(&v)
                || !(1..=MAX_SAFE_INTEGER).contains(&e)
                || state != "ESTABLISHED"
            {
                return None;
            }
            Some(IdentityRecord::from_storage(
                IdentityId::parse_selector(r.try_get::<String, _>("id").ok()?).ok()?,
                v.to_string().parse().ok()?,
                IdentityEpoch::from_value(e.to_string().parse().ok()?),
                IdentityState::Established,
            ))
        });
        match parsed {
            Some(v) => Some(v),
            None => return reject(u, TransactionErrorKind::AuthorityUnavailable),
        }
    } else {
        None
    };
    Ok(ProviderIdentityLock {
        binding: u.binding(),
        context_id: ctx.row.id.clone(),
        tuple,
        provider,
        identity,
    })
}

/// Immutable receipt snapshot. Current signature/registry verification is S5's
/// mandatory responsibility before this DATA may feed a closed source factory.
pub(crate) async fn read_receipt(
    u: &mut IdentityUnitOfWork,
    c: &DbUtc,
    ctx: &Locked<ContextRow>,
    kind: ReceiptKind,
) -> Result<Option<ReceiptRecord>> {
    same(u, &ctx.binding, c)?;
    let id = ctx.row.id.clone();
    let kind = state_text(&kind);
    let raw=u.mfa_kernel().run(move|conn|Box::pin(async move{sqlx::query_scalar::<_,String>("SELECT row_to_json(r)::text FROM identity_private.bootstrap_receipt r WHERE context_id=$1 AND kind=$2 FOR SHARE").bind(id).bind(kind).fetch_optional(conn).await})).await?;
    let Some(raw) = raw else { return Ok(None) };
    let record: ReceiptRecord = match serde_json::from_str(&raw) {
        Ok(v) => v,
        Err(_) => return reject(u, TransactionErrorKind::InvalidReceipt),
    };
    if !record.valid() || !receipt_body_valid(&record) {
        return reject(u, TransactionErrorKind::InvalidReceipt);
    }
    Ok(Some(record))
}
/// Nonconstructible same-UOW immutable receipt lock, for S5 lineage checks.
pub(crate) async fn lock_receipt(
    u: &mut IdentityUnitOfWork,
    c: &DbUtc,
    ctx: &Locked<ContextRow>,
    kind: ReceiptKind,
) -> Result<Option<Locked<ReceiptRecord>>> {
    Ok(read_receipt(u, c, ctx, kind).await?.map(|row| Locked {
        row,
        binding: u.binding(),
    }))
}

async fn insert_receipt(
    u: &mut IdentityUnitOfWork,
    ctx: &ContextRow,
    mut row: ReceiptRecord,
    c: &DbUtc,
) -> Result<ReceiptRecord> {
    row.created_at = c.value();
    if !row.valid()
        || row.context_id != ctx.id
        || row.deployment_id != ctx.deployment_id
        || !receipt_body_valid(&row)
    {
        return reject(u, TransactionErrorKind::InvalidReceipt);
    }
    let json = encode(u, &row)?;
    u.mfa_kernel().run(move|conn|Box::pin(async move {sqlx::query("INSERT INTO identity_private.bootstrap_receipt SELECT n.* FROM jsonb_populate_record(NULL::identity_private.bootstrap_receipt,$1::text::jsonb) n").bind(json).execute(conn).await?;Ok(())})).await?;
    Ok(row)
}
async fn save_context(
    u: &mut IdentityUnitOfWork,
    locked: &mut Locked<ContextRow>,
    next: ContextRow,
) -> Result<()> {
    let before = &locked.row;
    let mut old_json = serde_json::to_value(before).expect("row");
    let mut new_json = serde_json::to_value(&next).expect("row");
    for key in [
        "version",
        "state",
        "updated_at",
        "expires_at",
        "admission_id",
        "candidate_receipt_id",
        "final_receipt_id",
        "consume_receipt_id",
    ] {
        old_json.as_object_mut().expect("row").remove(key);
        new_json.as_object_mut().expect("row").remove(key);
    }
    let transitions = matches!(
        (before.state, next.state),
        (
            ContextState::Issued,
            ContextState::Verified | ContextState::Expired | ContextState::Revoked
        ) | (
            ContextState::Verified,
            ContextState::Bound | ContextState::Expired | ContextState::Revoked
        ) | (
            ContextState::Bound,
            ContextState::Consumed | ContextState::Expired | ContextState::Revoked
        )
    );
    if !locked.matches(u)
        || !next.valid()
        || old_json != new_json
        || !transitions
        || next.version != step_version(u, before.version)?
        || next.expires_at > before.expires_at
        || before
            .admission_id
            .as_ref()
            .is_some_and(|x| next.admission_id.as_ref() != Some(x))
        || before
            .candidate_receipt_id
            .as_ref()
            .is_some_and(|x| next.candidate_receipt_id.as_ref() != Some(x))
        || before
            .final_receipt_id
            .as_ref()
            .is_some_and(|x| next.final_receipt_id.as_ref() != Some(x))
        || before
            .consume_receipt_id
            .as_ref()
            .is_some_and(|x| next.consume_receipt_id.as_ref() != Some(x))
    {
        return reject(u, TransactionErrorKind::VersionConflict);
    }
    let json = encode(u, &next)?;
    let id = before.id.clone();
    let version = before.version;
    let state = state_text(&before.state);
    let count=u.mfa_kernel().run(move|conn|Box::pin(async move{sqlx::query("UPDATE identity_private.bootstrap_telegram_context t SET version=n.version,state=n.state,updated_at=n.updated_at,expires_at=n.expires_at,admission_id=n.admission_id,candidate_receipt_id=n.candidate_receipt_id,final_receipt_id=n.final_receipt_id,consume_receipt_id=n.consume_receipt_id FROM jsonb_populate_record(NULL::identity_private.bootstrap_telegram_context,$1::text::jsonb) n WHERE t.id=$2 AND t.version=$3 AND t.state=$4").bind(json).bind(id).bind(version).bind(state).execute(conn).await.map(|r|r.rows_affected())})).await?;
    if count != 1 {
        return reject(u, TransactionErrorKind::VersionConflict);
    }
    locked.row = next;
    Ok(())
}
async fn save_admission(
    u: &mut IdentityUnitOfWork,
    locked: &mut Locked<AdmissionRow>,
    next: AdmissionRow,
) -> Result<()> {
    let before = &locked.row;
    let mut old_json = serde_json::to_value(before).expect("row");
    let mut new_json = serde_json::to_value(&next).expect("row");
    for key in [
        "version",
        "state",
        "updated_at",
        "expires_at",
        "nomination_digest",
        "prospective_project_id",
        "final_receipt_id",
        "consume_receipt_id",
    ] {
        old_json.as_object_mut().expect("row").remove(key);
        new_json.as_object_mut().expect("row").remove(key);
    }
    let transitions = matches!(
        (before.state, next.state),
        (
            AdmissionState::Verified,
            AdmissionState::Verified
                | AdmissionState::Bound
                | AdmissionState::Expired
                | AdmissionState::Revoked
        ) | (
            AdmissionState::Bound,
            AdmissionState::Consumed | AdmissionState::Expired | AdmissionState::Revoked
        )
    );
    if !locked.matches(u)
        || !next.valid()
        || old_json != new_json
        || !transitions
        || next.version != step_version(u, before.version)?
        || next.expires_at > before.expires_at
        || before
            .nomination_digest
            .as_ref()
            .is_some_and(|x| next.nomination_digest.as_ref() != Some(x))
        || before
            .prospective_project_id
            .as_ref()
            .is_some_and(|x| next.prospective_project_id.as_ref() != Some(x))
        || before
            .final_receipt_id
            .as_ref()
            .is_some_and(|x| next.final_receipt_id.as_ref() != Some(x))
        || before
            .consume_receipt_id
            .as_ref()
            .is_some_and(|x| next.consume_receipt_id.as_ref() != Some(x))
    {
        return reject(u, TransactionErrorKind::VersionConflict);
    }
    let json = encode(u, &next)?;
    let id = before.id.clone();
    let version = before.version;
    let state = state_text(&before.state);
    let count=u.mfa_kernel().run(move|conn|Box::pin(async move{sqlx::query("UPDATE identity_private.bootstrap_telegram_admission t SET version=n.version,state=n.state,updated_at=n.updated_at,expires_at=n.expires_at,nomination_digest=n.nomination_digest,prospective_project_id=n.prospective_project_id,final_receipt_id=n.final_receipt_id,consume_receipt_id=n.consume_receipt_id FROM jsonb_populate_record(NULL::identity_private.bootstrap_telegram_admission,$1::text::jsonb) n WHERE t.id=$2 AND t.version=$3 AND t.state=$4").bind(json).bind(id).bind(version).bind(state).execute(conn).await.map(|r|r.rows_affected())})).await?;
    if count != 1 {
        return reject(u, TransactionErrorKind::VersionConflict);
    }
    locked.row = next;
    Ok(())
}
async fn audit(
    u: &mut IdentityUnitOfWork,
    c: &DbUtc,
    ctx: &ContextRow,
    admission: Option<&AdmissionRow>,
    port: &'static str,
    obligation: CompletionObligation,
) -> Result<SourceCompletion> {
    let id = match fresh_id() {
        Ok(v) => v,
        Err(_) => return reject(u, TransactionErrorKind::StorageUnavailable),
    };
    let context = ctx.id.clone();
    let version = ctx.version;
    let av = admission.map(|a| a.version);
    let now = c.value().to_rfc3339();
    let digest = format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&(port, &ctx.id, ctx.version, av)).expect("fixed audit"))
    );
    let saved = id.clone();
    let copied = context.clone();
    u.mfa_kernel().run(move|conn|Box::pin(async move{sqlx::query("INSERT INTO identity_private.bootstrap_source_mutation(id,context_id,context_version,admission_version,port,payload_sha256,created_at) VALUES($1,$2,$3,$4,$5,$6,$7::text::timestamptz)").bind(saved).bind(copied).bind(version).bind(av).bind(port).bind(digest).bind(now).execute(conn).await?;Ok(())})).await?;
    u.mfa_kernel().resolve_obligation(obligation)?;
    Ok(SourceCompletion {
        binding: u.mfa_kernel().binding(),
        receipt_id: id,
        context_id: context,
        context_version: version,
    })
}

impl ContextRow {
    fn shape_links(&self) -> bool {
        let a = self.admission_id.is_some();
        let c = self.candidate_receipt_id.is_some();
        let f = self.final_receipt_id.is_some();
        let used = self.consume_receipt_id.is_some();
        self.created_at <= self.updated_at
            && self.created_at < self.expires_at
            && self.expires_at <= self.created_at + chrono::Duration::seconds(300)
            && match self.state {
                ContextState::Issued => !a && !c && !f && !used,
                ContextState::Verified => a && c && !f && !used,
                ContextState::Bound => a && c && f && !used,
                ContextState::Consumed => a && c && f && used,
                ContextState::Expired | ContextState::Revoked => !used,
            }
    }
}
impl AdmissionRow {
    fn shape_links(&self) -> bool {
        let binding = match self.identity_admission {
            IdentityAdmission::CreateReserved => {
                self.existing_provider_binding_id.is_none()
                    && self.existing_provider_binding_version.is_none()
                    && self.identity_epoch == 1
            }
            IdentityAdmission::ExistingExactBinding => {
                self.existing_provider_binding_id.is_some()
                    && self.existing_provider_binding_version.is_some()
            }
        };
        binding
            && self.created_at <= self.updated_at
            && self.verified_at <= self.updated_at
            && self.verified_at < self.expires_at
            && self.expires_at.timestamp() <= self.provider_expires_at
            && self.provider_issued_at < self.provider_expires_at
            && self.nomination_digest.is_some() == self.prospective_project_id.is_some()
            && match self.state {
                AdmissionState::Verified => {
                    self.final_receipt_id.is_none() && self.consume_receipt_id.is_none()
                }
                AdmissionState::Bound => {
                    self.nomination_digest.is_some()
                        && self.final_receipt_id.is_some()
                        && self.consume_receipt_id.is_none()
                }
                AdmissionState::Consumed => {
                    self.nomination_digest.is_some()
                        && self.final_receipt_id.is_some()
                        && self.consume_receipt_id.is_some()
                }
                AdmissionState::Expired | AdmissionState::Revoked => {
                    self.consume_receipt_id.is_none()
                }
            }
    }
}
fn utc_text(value: &Value) -> bool {
    value.as_str().is_some_and(|s| {
        s.len() <= 40 && s.ends_with('Z') && DateTime::parse_from_rfc3339(s).is_ok()
    })
}
fn receipt_expiry(r: &ReceiptRecord) -> Option<DateTime<Utc>> {
    r.body
        .get("expires_at")
        .and_then(Value::as_str)
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|t| t.with_timezone(&Utc))
}
fn body_string<'a>(r: &'a ReceiptRecord, key: &str) -> Option<&'a str> {
    r.body.get(key).and_then(Value::as_str)
}
fn receipt_matches_admission(r: &ReceiptRecord, a: &AdmissionRow, ctx: &ContextRow) -> bool {
    body_string(r, "admission_id") == Some(a.id.as_str())
        && body_string(r, "identity_id") == Some(a.identity_id.as_str())
        && body_string(r, "provider") == Some("TELEGRAM")
        && body_string(r, "provider_subject") == Some(a.provider_subject.as_str())
        && body_string(r, "audience") == Some(a.audience.as_str())
        && body_string(r, "client_id") == Some(a.client_id.as_str())
        && body_string(r, "identity_bot_id") == Some(ctx.identity_bot_id.as_str())
        && body_string(r, "policy_sha256") == Some(a.policy_sha256.as_str())
        && body_string(r, "nonce_hash") == Some(a.nonce_hash.as_str())
        && body_string(r, "proof_mac") == Some(a.assertion_mac.as_str())
        && r.body["identity_epoch"].as_i64() == Some(a.identity_epoch)
        && r.body["policy_version"].as_i64() == Some(a.policy_version)
        && r.body["mac_key_version"].as_i64() == Some(a.mac_key_version)
        && r.body["auth_generation"].as_i64() == Some(a.auth_generation)
        && r.body["trust_registry_version"].as_i64() == Some(a.trust_registry_version)
}
fn signature_shape(v: &Value) -> bool {
    let Some(o) = v.as_object() else { return false };
    o.len() == 5
        && ["issuer_id", "key_id"]
            .iter()
            .all(|k| o.get(*k).and_then(Value::as_str).is_some_and(id_ok))
        && o.get("key_version")
            .and_then(Value::as_i64)
            .is_some_and(|n| (1..=MAX_SAFE_INTEGER).contains(&n))
        && o.get("algorithm").and_then(Value::as_str) == Some("Ed25519")
        && o.get("value").and_then(Value::as_str).is_some_and(|s| {
            s.len() == 86
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
        })
}
fn receipt_body_valid(r: &ReceiptRecord) -> bool {
    let Some(o) = r.body.as_object() else {
        return false;
    };
    if body_string(r, "receipt_id") != Some(r.id.as_str())
        || body_string(r, "context_id") != Some(r.context_id.as_str())
    {
        return false;
    }
    // Closed signed objects contain only ASCII field names, strings/nulls/safe
    // integers. serde's ordered Value serialization here equals their JCS bytes;
    // actual signature/current issuer/key/role checks still MUST be done by S5.
    let Ok(bytes) = serde_json::to_vec(&r.body) else {
        return false;
    };
    if bytes.len() > 32768 || format!("{:x}", Sha256::digest(&bytes)) != r.body_sha256 {
        return false;
    }
    match r.kind {
        ReceiptKind::Candidate => {
            o.len() == 24
                && o.get("receipt_id")
                    .and_then(Value::as_str)
                    .is_some_and(id_ok)
                && o.get("kind") == Some(&serde_json::json!("VERIFIED_TELEGRAM_CANDIDATE"))
                && o.get("deployment_id")
                    .and_then(Value::as_str)
                    .is_some_and(id_ok)
                && o.get("context_id")
                    .and_then(Value::as_str)
                    .is_some_and(id_ok)
                && o.get("admission_id")
                    .and_then(Value::as_str)
                    .is_some_and(id_ok)
                && o.get("identity_id")
                    .and_then(Value::as_str)
                    .is_some_and(id_ok)
                && o.get("identity_admission")
                    .and_then(Value::as_str)
                    .is_some_and(|s| matches!(s, "CREATE_RESERVED" | "EXISTING_EXACT_BINDING"))
                && o.get("identity_link_receipt_id")
                    .is_some_and(Value::is_null)
                && o.get("identity_epoch")
                    .and_then(Value::as_i64)
                    .is_some_and(|n| (1..=MAX_SAFE_INTEGER).contains(&n))
                && o.get("provider") == Some(&serde_json::json!("TELEGRAM"))
                && o.get("provider_subject")
                    .and_then(Value::as_str)
                    .is_some_and(decimal_ok)
                && o.get("audience").and_then(Value::as_str).is_some_and(id_ok)
                && o.get("identity_bot_id")
                    .and_then(Value::as_str)
                    .is_some_and(decimal_ok)
                && o.get("client_id")
                    .and_then(Value::as_str)
                    .is_some_and(decimal_ok)
                && o.get("nonce_hash")
                    .and_then(Value::as_str)
                    .is_some_and(hash_ok)
                && o.get("proof_mac")
                    .and_then(Value::as_str)
                    .is_some_and(hash_ok)
                && o.get("mac_key_version")
                    .and_then(Value::as_i64)
                    .is_some_and(|n| (1..=MAX_SAFE_INTEGER).contains(&n))
                && o.get("policy_version")
                    .and_then(Value::as_i64)
                    .is_some_and(|n| (1..=MAX_SAFE_INTEGER).contains(&n))
                && o.get("policy_sha256")
                    .and_then(Value::as_str)
                    .is_some_and(hash_ok)
                && o.get("trust_registry_version")
                    .and_then(Value::as_i64)
                    .is_some_and(|n| (1..=MAX_SAFE_INTEGER).contains(&n))
                && o.get("verified_at").is_some_and(utc_text)
                && o.get("expires_at").is_some_and(utc_text)
                && o.get("signature").is_some_and(signature_shape)
                && o.get("auth_generation")
                    .and_then(Value::as_i64)
                    .is_some_and(|n| (1..=MAX_SAFE_INTEGER).contains(&n))
        }
        ReceiptKind::Nomination => {
            o.len() == 14
                && o.get("receipt_id")
                    .and_then(Value::as_str)
                    .is_some_and(id_ok)
                && o.get("kind") == Some(&serde_json::json!("BOOTSTRAP_NOMINATION"))
                && o.get("candidate_receipt_id")
                    .and_then(Value::as_str)
                    .is_some_and(id_ok)
                && o.get("context_id")
                    .and_then(Value::as_str)
                    .is_some_and(id_ok)
                && o.get("subject_id")
                    .and_then(Value::as_str)
                    .is_some_and(id_ok)
                && o.get("bootstrap_audience")
                    .and_then(Value::as_str)
                    .is_some_and(id_ok)
                && o.get("prospective_project_id")
                    .and_then(Value::as_str)
                    .is_some_and(id_ok)
                && o.get("nomination_digest")
                    .and_then(Value::as_str)
                    .is_some_and(hash_ok)
                && o.get("issued_at").is_some_and(utc_text)
                && o.get("expires_at").is_some_and(utc_text)
                && o.get("signature").is_some_and(signature_shape)
                && o.get("reviewer_id")
                    .and_then(Value::as_str)
                    .is_some_and(id_ok)
                && o.get("reviewer_identity_ref")
                    .and_then(Value::as_str)
                    .is_some_and(id_ok)
                && o.get("reviewer_registry_version")
                    .and_then(Value::as_i64)
                    .is_some_and(|n| (1..=MAX_SAFE_INTEGER).contains(&n))
        }
        ReceiptKind::Final => {
            o.len() == 30
                && o.get("receipt_id")
                    .and_then(Value::as_str)
                    .is_some_and(id_ok)
                && o.get("kind") == Some(&serde_json::json!("INDEPENDENT_TELEGRAM_BOOTSTRAP"))
                && o.get("nomination_receipt_id")
                    .and_then(Value::as_str)
                    .is_some_and(id_ok)
                && o.get("nomination_digest")
                    .and_then(Value::as_str)
                    .is_some_and(hash_ok)
                && o.get("prospective_project_id")
                    .and_then(Value::as_str)
                    .is_some_and(id_ok)
                && o.get("deployment_id")
                    .and_then(Value::as_str)
                    .is_some_and(id_ok)
                && o.get("context_id")
                    .and_then(Value::as_str)
                    .is_some_and(id_ok)
                && o.get("admission_id")
                    .and_then(Value::as_str)
                    .is_some_and(id_ok)
                && o.get("identity_id")
                    .and_then(Value::as_str)
                    .is_some_and(id_ok)
                && o.get("identity_admission")
                    .and_then(Value::as_str)
                    .is_some_and(|s| matches!(s, "CREATE_RESERVED" | "EXISTING_EXACT_BINDING"))
                && o.get("identity_link_receipt_id")
                    .is_some_and(Value::is_null)
                && o.get("identity_epoch")
                    .and_then(Value::as_i64)
                    .is_some_and(|n| (1..=MAX_SAFE_INTEGER).contains(&n))
                && o.get("provider") == Some(&serde_json::json!("TELEGRAM"))
                && o.get("provider_subject")
                    .and_then(Value::as_str)
                    .is_some_and(decimal_ok)
                && o.get("audience").and_then(Value::as_str).is_some_and(id_ok)
                && o.get("identity_bot_id")
                    .and_then(Value::as_str)
                    .is_some_and(decimal_ok)
                && o.get("client_id")
                    .and_then(Value::as_str)
                    .is_some_and(decimal_ok)
                && o.get("nonce_hash")
                    .and_then(Value::as_str)
                    .is_some_and(hash_ok)
                && o.get("proof_mac")
                    .and_then(Value::as_str)
                    .is_some_and(hash_ok)
                && o.get("mac_key_version")
                    .and_then(Value::as_i64)
                    .is_some_and(|n| (1..=MAX_SAFE_INTEGER).contains(&n))
                && o.get("policy_version")
                    .and_then(Value::as_i64)
                    .is_some_and(|n| (1..=MAX_SAFE_INTEGER).contains(&n))
                && o.get("policy_sha256")
                    .and_then(Value::as_str)
                    .is_some_and(hash_ok)
                && o.get("trust_registry_version")
                    .and_then(Value::as_i64)
                    .is_some_and(|n| (1..=MAX_SAFE_INTEGER).contains(&n))
                && o.get("verified_at").is_some_and(utc_text)
                && o.get("expires_at").is_some_and(utc_text)
                && o.get("signature").is_some_and(signature_shape)
                && o.get("auth_generation")
                    .and_then(Value::as_i64)
                    .is_some_and(|n| (1..=MAX_SAFE_INTEGER).contains(&n))
                && o.get("reviewer_id")
                    .and_then(Value::as_str)
                    .is_some_and(id_ok)
                && o.get("reviewer_identity_ref")
                    .and_then(Value::as_str)
                    .is_some_and(id_ok)
                && o.get("reviewer_registry_version")
                    .and_then(Value::as_i64)
                    .is_some_and(|n| (1..=MAX_SAFE_INTEGER).contains(&n))
        }
    }
}

/// Actual inserted private reservation; no InternalIdentity is created for the
/// CREATE_RESERVED branch. The kernel obligation survives dropping this token:
/// no signed candidate/context CAS means no commit, even via another completion.
pub(crate) struct PendingCandidate {
    admission: Locked<AdmissionRow>,
    context: ContextRow,
    obligation: CompletionObligation,
}
impl PendingCandidate {
    pub(crate) fn admission(&self) -> &Locked<AdmissionRow> {
        &self.admission
    }
}

/// Network/provider verification must finish before locks. All authority inputs
/// are sealed actual peer outputs; IDs and admission fields are derived here.
pub(crate) async fn reserve_pending_candidate(
    u: &mut IdentityUnitOfWork,
    c: &DbUtc,
    ctx: &Locked<ContextRow>,
    authenticated: &super::bootstrap_service::AuthenticatedBootstrapContext,
    policy: &super::bootstrap_policy::BootstrapPolicy,
    verified: &super::bootstrap_provider::VerifiedProviderAssertion,
    p: &ProviderIdentityLock,
) -> Result<PendingCandidate> {
    same(u, &ctx.binding, c)?;
    same(u, &p.binding, c)?;
    let now = u.db_utc().await?;
    live(u, ctx, &now)?;
    if authenticated.ensure_current(u, &now, ctx, policy).is_err()
        || verified
            .ensure_policy_current(policy, now.value().timestamp())
            .is_err()
        || ctx.row.state != ContextState::Issued
        || p.context_id != ctx.row.id
        || p.tuple.provider_subject() != verified.provider_subject()
        || p.tuple.audience() != ctx.row.bootstrap_audience
        || verified.nonce_hash() != ctx.row.nonce_hash
        || now.value().timestamp() < verified.jwks_checked_at()
        || now.value().timestamp() - verified.jwks_checked_at() >= 60
    {
        return reject(u, TransactionErrorKind::AuthorityUnavailable);
    }
    let fail = || TransactionError::new(TransactionErrorKind::InvalidReceipt);
    let (identity_id, identity_epoch, branch, binding_id, binding_version) =
        match (&p.provider, &p.identity) {
            (None, None) => (
                fresh_id()?,
                1,
                IdentityAdmission::CreateReserved,
                None,
                None,
            ),
            (Some(b), Some(i))
                if i.state() == IdentityState::Established
                    && b.state() == ProviderBindingState::Verified =>
            {
                (
                    i.id().as_str().to_owned(),
                    i.epoch().to_pg_i64().map_err(|_| fail())?,
                    IdentityAdmission::ExistingExactBinding,
                    Some(b.id().as_str().to_owned()),
                    Some(super::principal::positive_to_pg_i64(b.version()).map_err(|_| fail())?),
                )
            }
            _ => return reject(u, TransactionErrorKind::AuthorityUnavailable),
        };
    let to_utc = |t| DateTime::from_timestamp(t, 0).ok_or_else(fail);
    let parse_utc = |t: &str| {
        DateTime::parse_from_rfc3339(t)
            .map(|v| v.with_timezone(&Utc))
            .map_err(|_| fail())
    };
    let doc = policy.document();
    let issuer = match policy.signing_issuer(false, now.value().timestamp()) {
        Ok(v) => v,
        Err(_) => return reject(u, TransactionErrorKind::AuthorityUnavailable),
    };
    let expires = ctx
        .row
        .expires_at
        .min(to_utc(verified.expires_at())?)
        .min(parse_utc(&doc.expires_at)?)
        .min(parse_utc(&issuer.expires_at)?);
    let a = AdmissionRow {
        id: fresh_id()?,
        version: 1,
        created_at: now.value(),
        updated_at: now.value(),
        deployment_id: ctx.row.deployment_id.clone(),
        state: AdmissionState::Verified,
        context_id: ctx.row.id.clone(),
        identity_id,
        identity_admission: branch,
        identity_link_receipt_id: (),
        identity_epoch,
        existing_provider_binding_id: binding_id,
        existing_provider_binding_version: binding_version,
        provider: "TELEGRAM".into(),
        provider_subject: verified.provider_subject().into(),
        oidc_subject_sha256: format!("{:x}", Sha256::digest(verified.oidc_subject().as_bytes())),
        audience: ctx.row.bootstrap_audience.clone(),
        client_id: ctx.row.client_id.clone(),
        nonce_hash: ctx.row.nonce_hash.clone(),
        assertion_mac: verified.proof_mac().into(),
        mac_key_version: ctx.row.mac_key_version,
        jwks_sha256: verified.jwks_sha256().into(),
        policy_version: ctx.row.policy_version,
        policy_sha256: ctx.row.policy_sha256.clone(),
        trust_registry_version: ctx.row.trust_registry_version,
        provider_issued_at: verified.issued_at(),
        verified_at: to_utc(verified.verified_at())?,
        expires_at: to_utc(expires.timestamp())?,
        nomination_digest: None,
        prospective_project_id: None,
        final_receipt_id: None,
        consume_receipt_id: None,
        auth_generation: ctx.row.auth_generation,
        provider_key_id: verified.key_id().into(),
        provider_key_sha256: verified.key_sha256().into(),
        provider_expires_at: verified.expires_at(),
    };
    let assertion = AssertionUse {
        deployment_id: a.deployment_id.clone(),
        provider_issuer: "https://oauth.telegram.org".into(),
        client_id: a.client_id.clone(),
        nonce_hash: a.nonce_hash.clone(),
        assertion_mac: a.assertion_mac.clone(),
        mac_key_version: a.mac_key_version,
        context_id: a.context_id.clone(),
        admission_id: a.id.clone(),
        identity_id: a.identity_id.clone(),
        consumed_at: now.value(),
        expires_at: a.expires_at,
    };
    if !a.valid() || !assertion.valid() || a.expires_at <= now.value() {
        return reject(u, TransactionErrorKind::InvalidReceipt);
    }
    let obligation = u.mfa_kernel().register_obligation()?;
    let admission_json = encode(u, &a)?;
    let assertion_json = encode(u, &assertion)?;
    let raw = u.mfa_kernel().run(move|conn|Box::pin(async move {
        sqlx::query("INSERT INTO identity_private.bootstrap_telegram_admission SELECT n.* FROM jsonb_populate_record(NULL::identity_private.bootstrap_telegram_admission,$1::text::jsonb) n").bind(admission_json).execute(&mut *conn).await?;
        sqlx::query("INSERT INTO identity_private.bootstrap_assertion_use SELECT n.* FROM jsonb_populate_record(NULL::identity_private.bootstrap_assertion_use,$1::text::jsonb) n").bind(assertion_json).execute(&mut *conn).await?;
        sqlx::query_scalar::<_,String>("SELECT row_to_json(a)::text FROM identity_private.bootstrap_telegram_admission a WHERE id=$1 FOR UPDATE").bind(a.id).fetch_one(conn).await
    })).await?;
    let row: AdmissionRow = match serde_json::from_str(&raw) {
        Ok(v) => v,
        Err(_) => return reject(u, TransactionErrorKind::InvalidReceipt),
    };
    if !row.valid() {
        return reject(u, TransactionErrorKind::InvalidReceipt);
    }
    Ok(PendingCandidate {
        admission: Locked {
            row,
            binding: u.binding(),
        },
        context: ctx.row.clone(),
        obligation,
    })
}

/// Consume the actual pending reservation after S5 signs its SQL-created row.
/// No new reservation/identity/expiry is chosen from the signed JSON.
pub(crate) async fn finish_candidate(
    u: &mut IdentityUnitOfWork,
    c: &DbUtc,
    ctx: &mut Locked<ContextRow>,
    pending: PendingCandidate,
    authenticated: &super::bootstrap_service::AuthenticatedBootstrapContext,
    policy: &super::bootstrap_policy::BootstrapPolicy,
    candidate: ReceiptRecord,
) -> Result<(Locked<AdmissionRow>, SourceCompletion)> {
    same(u, &ctx.binding, c)?;
    same(u, &pending.admission.binding, c)?;
    let now = u.db_utc().await?;
    live(u, ctx, &now)?;
    let a = pending.admission.row();
    if authenticated.ensure_current(u, &now, ctx, policy).is_err()
        || pending.context != ctx.row
        || ctx.row.state != ContextState::Issued
        || a.expires_at <= now.value()
        || candidate.kind != ReceiptKind::Candidate
        || !receipt_matches_admission(&candidate, a, &ctx.row)
        || receipt_expiry(&candidate) != Some(a.expires_at)
    {
        return reject(u, TransactionErrorKind::InvalidReceipt);
    }
    let saved = insert_receipt(u, &ctx.row, candidate, &now).await?;
    let mut next = ctx.row.clone();
    next.version = step_version(u, next.version)?;
    next.updated_at = now.value();
    next.expires_at = a.expires_at;
    next.state = ContextState::Verified;
    next.admission_id = Some(a.id.clone());
    next.candidate_receipt_id = Some(saved.id);
    save_context(u, ctx, next).await?;
    let completion = audit(
        u,
        &now,
        &ctx.row,
        Some(a),
        "identity.bootstrap.telegram.verify.v1",
        pending.obligation,
    )
    .await?;
    Ok((pending.admission, completion))
}
/// Exact verified-JWT replay comparison; result is stored DATA/status only.
/// Service rechecks private handle/current policy before invoking this read.
pub(crate) async fn candidate_replay(
    u: &mut IdentityUnitOfWork,
    c: &DbUtc,
    ctx: &Locked<ContextRow>,
    a: &Locked<AdmissionRow>,
    assertion_mac: &str,
    provider_subject: &str,
) -> Result<ReceiptRecord> {
    same(u, &ctx.binding, c)?;
    same(u, &a.binding, c)?;
    if matches!(
        ctx.row.state,
        ContextState::Issued | ContextState::Revoked | ContextState::Expired
    ) || a.row.context_id != ctx.row.id
        || ctx.row.admission_id.as_deref() != Some(&a.row.id)
        || a.row.assertion_mac != assertion_mac
        || a.row.provider_subject != provider_subject
    {
        return reject(u, TransactionErrorKind::IdempotencyConflict);
    }
    match read_receipt(u, c, ctx, ReceiptKind::Candidate).await? {
        Some(row) => Ok(row),
        None => reject(u, TransactionErrorKind::InvalidReceipt),
    }
}
pub(crate) async fn persist_nomination(
    u: &mut IdentityUnitOfWork,
    c: &DbUtc,
    ctx: &Locked<ContextRow>,
    a: &mut Locked<AdmissionRow>,
    p: &ProviderIdentityLock,
    nomination: ReceiptRecord,
) -> Result<SourceCompletion> {
    let now = u.db_utc().await?;
    lineage(u, &now, ctx, a, p)?;
    let expiry = receipt_expiry(&nomination);
    if a.row.state != AdmissionState::Verified
        || a.row.nomination_digest.is_some()
        || nomination.kind != ReceiptKind::Nomination
        || body_string(&nomination, "candidate_receipt_id")
            != ctx.row.candidate_receipt_id.as_deref()
        || body_string(&nomination, "subject_id") != Some(&a.row.identity_id)
        || body_string(&nomination, "bootstrap_audience") != Some(&a.row.audience)
        || body_string(&nomination, "reviewer_identity_ref") == Some(&a.row.identity_id)
        || expiry.is_none_or(|v| v <= now.value() || v > a.row.expires_at)
    {
        return reject(u, TransactionErrorKind::InvalidReceipt);
    }
    same(u, &a.binding, c)?;
    let obligation = u.mfa_kernel().register_obligation()?;
    let saved = insert_receipt(u, &ctx.row, nomination, &now).await?;
    let mut next = a.row.clone();
    next.version = step_version(u, next.version)?;
    next.updated_at = now.value();
    next.expires_at = expiry.expect("checked");
    next.nomination_digest = body_string(&saved, "nomination_digest").map(str::to_owned);
    next.prospective_project_id = body_string(&saved, "prospective_project_id").map(str::to_owned);
    save_admission(u, a, next).await?;
    audit(
        u,
        &now,
        &ctx.row,
        Some(&a.row),
        "identity.bootstrap.nomination.issue.v1",
        obligation,
    )
    .await
}
pub(crate) async fn bind_final(
    u: &mut IdentityUnitOfWork,
    c: &DbUtc,
    ctx: &mut Locked<ContextRow>,
    a: &mut Locked<AdmissionRow>,
    p: &ProviderIdentityLock,
    final_receipt: ReceiptRecord,
) -> Result<SourceCompletion> {
    same(u, &ctx.binding, c)?;
    let now = u.db_utc().await?;
    lineage(u, &now, ctx, a, p)?;
    let nomination = match read_receipt(u, &now, ctx, ReceiptKind::Nomination).await? {
        Some(v) => v,
        None => return reject(u, TransactionErrorKind::InvalidReceipt),
    };
    let expiry = receipt_expiry(&final_receipt);
    if ctx.row.state != ContextState::Verified
        || a.row.state != AdmissionState::Verified
        || final_receipt.kind != ReceiptKind::Final
        || !receipt_matches_admission(&final_receipt, &a.row, &ctx.row)
        || body_string(&final_receipt, "nomination_receipt_id") != Some(&nomination.id)
        || body_string(&final_receipt, "nomination_digest") != a.row.nomination_digest.as_deref()
        || body_string(&final_receipt, "prospective_project_id")
            != a.row.prospective_project_id.as_deref()
        || ["reviewer_id", "reviewer_identity_ref"]
            .iter()
            .any(|key| final_receipt.body.get(*key) != nomination.body.get(*key))
        || final_receipt.body.get("reviewer_registry_version")
            != nomination.body.get("reviewer_registry_version")
        || expiry.is_none_or(|v| {
            v <= now.value()
                || v > a.row.expires_at
                || receipt_expiry(&nomination).is_none_or(|n| v > n)
        })
    {
        return reject(u, TransactionErrorKind::InvalidReceipt);
    }
    let obligation = u.mfa_kernel().register_obligation()?;
    let saved = insert_receipt(u, &ctx.row, final_receipt, &now).await?;
    let mut next = a.row.clone();
    next.version = step_version(u, next.version)?;
    next.updated_at = now.value();
    next.state = AdmissionState::Bound;
    next.expires_at = expiry.expect("checked");
    next.final_receipt_id = Some(saved.id.clone());
    save_admission(u, a, next).await?;
    let mut next = ctx.row.clone();
    next.version = step_version(u, next.version)?;
    next.updated_at = now.value();
    next.state = ContextState::Bound;
    next.expires_at = a.row.expires_at;
    next.final_receipt_id = Some(saved.id);
    save_context(u, ctx, next).await?;
    audit(
        u,
        &now,
        &ctx.row,
        Some(&a.row),
        "identity.bootstrap.telegram.bind.v1",
        obligation,
    )
    .await
}
pub(crate) async fn read_consume(
    u: &mut IdentityUnitOfWork,
    c: &DbUtc,
    ctx: &Locked<ContextRow>,
) -> Result<Option<SessionConsume>> {
    same(u, &ctx.binding, c)?;
    let context = ctx.row.id.clone();
    let raw=u.mfa_kernel().run(move|conn|Box::pin(async move {sqlx::query_scalar::<_,String>("SELECT row_to_json(r)::text FROM identity_private.bootstrap_session_consume r WHERE context_id=$1").bind(context).fetch_optional(conn).await})).await?;
    let Some(raw) = raw else { return Ok(None) };
    let row: SessionConsume = match serde_json::from_str(&raw) {
        Ok(v) => v,
        Err(_) => return reject(u, TransactionErrorKind::InvalidReceipt),
    };
    if !row.valid()
        || ctx.row.state != ContextState::Consumed
        || ctx.row.consume_receipt_id.as_deref() != Some(&row.mutation_receipt_id)
        || ctx.row.final_receipt_id.as_deref() != Some(&row.final_receipt_id)
    {
        return reject(u, TransactionErrorKind::InvalidReceipt);
    }
    Ok(Some(row))
}
/// SQL-backed current reservation/receipt witness plus an outstanding native
/// consume obligation. It is move-only, non-serializable and not a Session.
/// S5 must claim it once at its final closed source factory, retaining the token
/// for the native writer and complete_consume in this very transaction.
pub(crate) struct PendingConsume {
    binding: UowBinding,
    context: ContextRow,
    admission: AdmissionRow,
    provider: ProviderIdentityLock,
    candidate: Locked<ReceiptRecord>,
    nomination: Locked<ReceiptRecord>,
    final_receipt: Locked<ReceiptRecord>,
    bootstrap_nomination_id: String,
    obligation: CompletionObligation,
    source_claimed: bool,
}
impl PendingConsume {
    pub(crate) fn candidate(&self) -> &Locked<ReceiptRecord> {
        &self.candidate
    }
    pub(crate) fn nomination(&self) -> &Locked<ReceiptRecord> {
        &self.nomination
    }
    pub(crate) fn final_receipt(&self) -> &Locked<ReceiptRecord> {
        &self.final_receipt
    }
    pub(crate) fn provider_identity(&self) -> &ProviderIdentityLock {
        &self.provider
    }
    pub(crate) fn bootstrap_nomination_id(&self) -> &str {
        &self.bootstrap_nomination_id
    }
    pub(crate) fn ensure_current(
        &self,
        u: &IdentityUnitOfWork,
        c: &DbUtc,
        ctx: &Locked<ContextRow>,
        a: &Locked<AdmissionRow>,
        authenticated: &super::bootstrap_service::AuthenticatedBootstrapContext,
        policy: &super::bootstrap_policy::BootstrapPolicy,
    ) -> Result<()> {
        if !u.matches_binding(&self.binding)
            || !u.matches_binding(c.binding())
            || !ctx.matches(u)
            || !a.matches(u)
            || ctx.row != self.context
            || a.row != self.admission
            || self.context.state != ContextState::Bound
            || self.admission.state != AdmissionState::Bound
            || c.value() >= self.context.expires_at
            || c.value() >= self.admission.expires_at
            || authenticated.ensure_current(u, c, ctx, policy).is_err()
        {
            return Err(TransactionError::new(
                TransactionErrorKind::AuthorityUnavailable,
            ));
        }
        Ok(())
    }
    /// Call exactly once INSIDE the genuine S5 factory before constructing its
    /// bound subject. This is a local linear-use guard, never a caller ready flag.
    pub(crate) fn claim_source(
        &mut self,
        u: &mut IdentityUnitOfWork,
        c: &DbUtc,
        ctx: &Locked<ContextRow>,
        a: &Locked<AdmissionRow>,
        authenticated: &super::bootstrap_service::AuthenticatedBootstrapContext,
        policy: &super::bootstrap_policy::BootstrapPolicy,
    ) -> Result<()> {
        if self.source_claimed
            || self
                .ensure_current(u, c, ctx, a, authenticated, policy)
                .is_err()
        {
            return reject(u, TransactionErrorKind::ReplayDenied);
        }
        self.source_claimed = true;
        Ok(())
    }
}

/// Refuse stale alias snapshots in the same transaction, as well as a competing
/// transaction's CAS. Lock order remains context then admission.
async fn current_source_rows(
    u: &mut IdentityUnitOfWork,
    ctx: &Locked<ContextRow>,
    a: &Locked<AdmissionRow>,
) -> Result<()> {
    let cid = ctx.row.id.clone();
    let aid = a.row.id.clone();
    let (cr, ar) = u.mfa_kernel().run(move|conn|Box::pin(async move {
        let c = sqlx::query_scalar::<_,String>("SELECT row_to_json(c)::text FROM identity_private.bootstrap_telegram_context c WHERE id=$1 FOR UPDATE")
            .bind(cid).fetch_one(&mut *conn).await?;
        let a = sqlx::query_scalar::<_,String>("SELECT row_to_json(a)::text FROM identity_private.bootstrap_telegram_admission a WHERE id=$1 FOR UPDATE")
            .bind(aid).fetch_one(conn).await?;
        Ok((c,a))
    })).await?;
    if serde_json::from_str::<ContextRow>(&cr).ok().as_ref() != Some(&ctx.row)
        || serde_json::from_str::<AdmissionRow>(&ar).ok().as_ref() != Some(&a.row)
    {
        return reject(u, TransactionErrorKind::VersionConflict);
    }
    Ok(())
}

/// Must precede the first native Session: real BOUND locks, live reservation,
/// actual immutable receipt rows, current authenticated S1 runtime guard. S5
/// still verifies all signatures/issuer/reviewer/key lineage before source claim.
pub(crate) async fn prepare_consume(
    u: &mut IdentityUnitOfWork,
    c: &DbUtc,
    ctx: &Locked<ContextRow>,
    a: &Locked<AdmissionRow>,
    authenticated: &super::bootstrap_service::AuthenticatedBootstrapContext,
    policy: &super::bootstrap_policy::BootstrapPolicy,
) -> Result<PendingConsume> {
    same(u, &ctx.binding, c)?;
    same(u, &a.binding, c)?;
    current_source_rows(u, ctx, a).await?;
    let now = u.db_utc().await?;
    if authenticated.ensure_current(u, &now, ctx, policy).is_err()
        || ctx.row.state != ContextState::Bound
        || a.row.state != AdmissionState::Bound
    {
        return reject(u, TransactionErrorKind::AuthorityUnavailable);
    }
    let provider = lock_provider_identity(u, &now, ctx, Some(a), &a.row.provider_subject).await?;
    lineage(u, &now, ctx, a, &provider)?;
    let branch_ok = match (
        &provider.provider,
        &provider.identity,
        a.row.identity_admission,
    ) {
        (None, None, IdentityAdmission::CreateReserved) => a.row.identity_epoch == 1,
        (Some(b), Some(i), IdentityAdmission::ExistingExactBinding) => {
            a.row.identity_id == i.id().as_str()
                && i.epoch().to_pg_i64().ok() == Some(a.row.identity_epoch)
                && a.row.existing_provider_binding_id.as_deref() == Some(b.id().as_str())
                && super::principal::positive_to_pg_i64(b.version()).ok()
                    == a.row.existing_provider_binding_version
        }
        _ => false,
    };
    if !branch_ok {
        return reject(u, TransactionErrorKind::AuthorityUnavailable);
    }
    if a.row.identity_admission == IdentityAdmission::CreateReserved {
        let id = a.row.identity_id.clone();
        let vacant = u.mfa_kernel().run(move|conn|Box::pin(async move {
            sqlx::query_scalar::<_,bool>("SELECT NOT EXISTS(SELECT 1 FROM dev10_identity.internal_identity WHERE id=$1)")
                .bind(id).fetch_one(conn).await
        })).await?;
        if !vacant {
            return reject(u, TransactionErrorKind::VersionConflict);
        }
    }
    let candidate = match lock_receipt(u, &now, ctx, ReceiptKind::Candidate).await? {
        Some(v) => v,
        None => return reject(u, TransactionErrorKind::InvalidReceipt),
    };
    let nomination = match lock_receipt(u, &now, ctx, ReceiptKind::Nomination).await? {
        Some(v) => v,
        None => return reject(u, TransactionErrorKind::InvalidReceipt),
    };
    let final_receipt = match lock_receipt(u, &now, ctx, ReceiptKind::Final).await? {
        Some(v) => v,
        None => return reject(u, TransactionErrorKind::InvalidReceipt),
    };
    if ctx.row.candidate_receipt_id.as_deref() != Some(candidate.row.id.as_str())
        || ctx.row.final_receipt_id.as_deref() != Some(final_receipt.row.id.as_str())
        || a.row.final_receipt_id.as_deref() != Some(final_receipt.row.id.as_str())
        || body_string(&nomination.row, "candidate_receipt_id") != Some(candidate.row.id.as_str())
        || body_string(&final_receipt.row, "nomination_receipt_id")
            != Some(nomination.row.id.as_str())
        || !receipt_matches_admission(&candidate.row, &a.row, &ctx.row)
        || !receipt_matches_admission(&final_receipt.row, &a.row, &ctx.row)
        || [&candidate.row, &nomination.row, &final_receipt.row]
            .iter()
            .any(|r| receipt_expiry(r).is_none_or(|t| t <= now.value()))
    {
        return reject(u, TransactionErrorKind::InvalidReceipt);
    }
    let bootstrap_nomination_id = fresh_id()?;
    let obligation = u.mfa_kernel().register_obligation()?;
    Ok(PendingConsume {
        binding: u.binding(),
        context: ctx.row.clone(),
        admission: a.row.clone(),
        provider,
        candidate,
        nomination,
        final_receipt,
        bootstrap_nomination_id,
        obligation,
        source_claimed: false,
    })
}

/// The move-only pre-Session permit can ONLY be resolved after the actual native
/// writer completion, audited source consumption and BOUND->CONSUMED CAS succeed.
pub(crate) async fn complete_consume(
    u: &mut IdentityUnitOfWork,
    c: &DbUtc,
    ctx: &mut Locked<ContextRow>,
    a: &mut Locked<AdmissionRow>,
    pending: PendingConsume,
    authenticated: &super::bootstrap_service::AuthenticatedBootstrapContext,
    policy: &super::bootstrap_policy::BootstrapPolicy,
    native: &super::store::SessionCompletion,
    consume: SessionConsume,
) -> Result<SourceCompletion> {
    let now = u.db_utc().await?;
    if !pending.source_claimed
        || pending
            .ensure_current(u, &now, ctx, a, authenticated, policy)
            .is_err()
        || !u.matches_binding(c.binding())
        || consume.bootstrap_nomination_id != pending.bootstrap_nomination_id
        || consume.final_receipt_id != pending.final_receipt.row.id
        || consume.nomination_receipt_id != pending.nomination.row.id
    {
        return reject(u, TransactionErrorKind::InvalidReceipt);
    }
    current_source_rows(u, ctx, a).await?;
    let completion =
        complete_consume_rows(u, &now, ctx, a, &pending.provider, native, consume).await?;
    u.mfa_kernel().resolve_obligation(pending.obligation)?;
    Ok(completion)
}

/// Called ONLY after S1's actual native Session writer in this SAME UOW. The
/// source factory/signatures/readiness/current generation are independently
/// rechecked by S1/S5 before this fixed storage handoff and matching commit.
async fn complete_consume_rows(
    u: &mut IdentityUnitOfWork,
    c: &DbUtc,
    ctx: &mut Locked<ContextRow>,
    a: &mut Locked<AdmissionRow>,
    p: &ProviderIdentityLock,
    native: &super::store::SessionCompletion,
    mut consume: SessionConsume,
) -> Result<SourceCompletion> {
    same(u, &ctx.binding, c)?;
    if !u.mfa_kernel().matches_binding(native.transaction_binding()) {
        return reject(u, TransactionErrorKind::BindingMismatch);
    }
    let now = u.db_utc().await?;
    lineage(u, &now, ctx, a, p)?;
    let nomination = match read_receipt(u, &now, ctx, ReceiptKind::Nomination).await? {
        Some(v) => v,
        None => return reject(u, TransactionErrorKind::InvalidReceipt),
    };
    if !consume.valid()
        || ctx.row.state != ContextState::Bound
        || a.row.state != AdmissionState::Bound
        || consume.context_id != ctx.row.id
        || consume.admission_id != a.row.id
        || consume.deployment_id != ctx.row.deployment_id
        || consume.identity_id != a.row.identity_id
        || Some(consume.final_receipt_id.as_str()) != ctx.row.final_receipt_id.as_deref()
        || consume.nomination_receipt_id != nomination.id
    {
        return reject(u, TransactionErrorKind::InvalidReceipt);
    }
    let identity = consume.identity_id.clone();
    let sid = consume.session_id.clone();
    let bid = consume.provider_binding_id.clone();
    let nid = consume.bootstrap_nomination_id.clone();
    let rid = consume.mutation_receipt_id.clone();
    let epoch = a.row.identity_epoch;
    let audience = a.row.audience.clone();
    let subject = a.row.provider_subject.clone();
    // Admission deadlines gate this write, not the native Session hard lifetime.
    let created_binding = a.row.identity_admission == IdentityAdmission::CreateReserved;
    let verified_at = a.row.verified_at.to_rfc3339();
    let existing_version = a.row.existing_provider_binding_version;
    let joined=u.mfa_kernel().run(move|conn|Box::pin(async move {
        sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM dev10_identity.session s JOIN dev10_identity.internal_identity i ON i.id=s.subject_id JOIN dev10_identity.provider_binding b ON b.identity_id=i.id JOIN dev10_identity.session_receipt r ON r.session_id=s.id AND r.actor_id=i.id AND r.session_version=s.version JOIN dev10_identity.session_audit audit ON audit.receipt_id=r.id AND audit.session_id=s.id AND audit.actor_id=i.id AND audit.operation=r.operation AND audit.session_version=s.version AND audit.generation=r.generation WHERE s.id=$1 AND i.id=$2 AND b.id=$3 AND s.bootstrap_nomination_id=$4 AND r.id=$5 AND i.identity_epoch=$6 AND s.identity_epoch=$6 AND s.privacy_epoch=$6 AND s.audience=$7 AND b.audience=$7 AND b.provider_subject=$8 AND b.provider='TELEGRAM' AND b.state='VERIFIED' AND i.state='ESTABLISHED' AND s.state='BOOTSTRAP' AND s.purpose='BOOTSTRAP_RESTRICTED' AND s.scope_kind='GLOBAL_OWNER' AND s.global_owner_id=i.id AND s.tenant_id IS NULL AND s.expires_at>pg_catalog.clock_timestamp() AND s.hard_expires_at>=s.expires_at AND r.identity_epoch=i.identity_epoch AND r.generation=s.refresh_generation AND (NOT $9::bool OR b.verified_at=$10::text::timestamptz) AND ($11::bigint IS NULL OR b.version=$11) AND r.operation='CR-02.bootstrap.session.establish.v1')")
        .bind(sid).bind(identity).bind(bid).bind(nid).bind(rid).bind(epoch).bind(audience).bind(subject).bind(created_binding).bind(verified_at).bind(existing_version).fetch_one(conn).await
    })).await?;
    if !joined {
        return reject(u, TransactionErrorKind::RequiredAuditUnavailable);
    }
    consume.committed_at = now.value();
    let obligation = u.mfa_kernel().register_obligation()?;
    let json = encode(u, &consume)?;
    u.mfa_kernel().run(move|conn|Box::pin(async move {sqlx::query("INSERT INTO identity_private.bootstrap_session_consume SELECT n.* FROM jsonb_populate_record(NULL::identity_private.bootstrap_session_consume,$1::text::jsonb) n").bind(json).execute(conn).await?;Ok(())})).await?;
    let mut next = a.row.clone();
    next.version = step_version(u, next.version)?;
    next.updated_at = now.value();
    next.state = AdmissionState::Consumed;
    next.consume_receipt_id = Some(consume.mutation_receipt_id.clone());
    save_admission(u, a, next).await?;
    let mut next = ctx.row.clone();
    next.version = step_version(u, next.version)?;
    next.updated_at = now.value();
    next.state = ContextState::Consumed;
    next.consume_receipt_id = Some(consume.mutation_receipt_id);
    save_context(u, ctx, next).await?;
    audit(
        u,
        &now,
        &ctx.row,
        Some(&a.row),
        "identity.bootstrap.telegram.consume.v1",
        obligation,
    )
    .await
}
/// Denial only. CONSUMED is immutable; its Session revoke uses native epochs.
pub(crate) async fn terminalize(
    u: &mut IdentityUnitOfWork,
    c: &DbUtc,
    ctx: &mut Locked<ContextRow>,
    mut admission: Option<&mut Locked<AdmissionRow>>,
    terminal: ContextState,
) -> Result<Option<SourceCompletion>> {
    same(u, &ctx.binding, c)?;
    let now = u.db_utc().await?;
    if !matches!(terminal, ContextState::Expired | ContextState::Revoked) {
        return reject(u, TransactionErrorKind::InvalidRequest);
    }
    if matches!(
        ctx.row.state,
        ContextState::Consumed | ContextState::Expired | ContextState::Revoked
    ) {
        return Ok(None);
    }
    if terminal == ContextState::Expired && ctx.row.expires_at > now.value() {
        return reject(u, TransactionErrorKind::InvalidState);
    }
    if ctx.row.admission_id.is_some() != admission.is_some() {
        return reject(u, TransactionErrorKind::InvalidState);
    }
    let obligation = u.mfa_kernel().register_obligation()?;
    if let Some(a) = admission.as_deref_mut() {
        same(u, &a.binding, &now)?;
        if Some(a.row.id.as_str()) != ctx.row.admission_id.as_deref() {
            return reject(u, TransactionErrorKind::InvalidReceipt);
        }
        let mut next = a.row.clone();
        next.version = step_version(u, next.version)?;
        next.updated_at = now.value();
        next.state = if terminal == ContextState::Expired {
            AdmissionState::Expired
        } else {
            AdmissionState::Revoked
        };
        save_admission(u, a, next).await?;
    }
    let mut next = ctx.row.clone();
    next.version = step_version(u, next.version)?;
    next.updated_at = now.value();
    next.state = terminal;
    save_context(u, ctx, next).await?;
    Ok(Some(
        audit(
            u,
            &now,
            &ctx.row,
            admission.as_deref().map(|a| &a.row),
            "identity.bootstrap.telegram.revoke.v1",
            obligation,
        )
        .await?,
    ))
}
pub(crate) async fn expired_context_ids(
    u: &mut IdentityUnitOfWork,
    g: &SchemaGate,
    c: &DbUtc,
    limit: i64,
) -> Result<Vec<String>> {
    same(u, &g.binding, c)?;
    if !(1..=256).contains(&limit) {
        return reject(u, TransactionErrorKind::InvalidRequest);
    }
    let now = u.db_utc().await?.value().to_rfc3339();
    u.mfa_kernel().run(move|conn|Box::pin(async move {sqlx::query_scalar::<_,String>("SELECT id FROM identity_private.bootstrap_telegram_context WHERE state IN ('ISSUED','VERIFIED','BOUND') AND expires_at<=$1::text::timestamptz ORDER BY id LIMIT $2").bind(now).bind(limit).fetch_all(conn).await})).await
}
