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
        id_ok(&self.id)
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
        id_ok(&self.id)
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
const SCHEMA_CHECK: &str = r#"SELECT EXISTS(SELECT 1 FROM public.schema_migrations WHERE checksum::text=$1 AND status='APPLIED' AND finished_at IS NOT NULL AND isfinite(finished_at)) AND (SELECT array_agg(c.relname||':'||a.attname||':'||pg_catalog.format_type(a.atttypid,a.atttypmod)||':'||a.attnotnull::text ORDER BY c.relname,a.attname) FROM pg_catalog.pg_class c JOIN pg_catalog.pg_namespace n ON n.oid=c.relnamespace JOIN pg_catalog.pg_attribute a ON a.attrelid=c.oid WHERE n.nspname='identity_private' AND c.relkind='r' AND a.attnum>0 AND NOT a.attisdropped) = ARRAY['bootstrap_assertion_use:admission_id:text:true','bootstrap_assertion_use:assertion_mac:text:true','bootstrap_assertion_use:client_id:text:true','bootstrap_assertion_use:consumed_at:timestamp with time zone:true','bootstrap_assertion_use:context_id:text:true','bootstrap_assertion_use:deployment_id:text:true','bootstrap_assertion_use:expires_at:timestamp with time zone:true','bootstrap_assertion_use:identity_id:text:true','bootstrap_assertion_use:mac_key_version:bigint:true','bootstrap_assertion_use:nonce_hash:text:true','bootstrap_assertion_use:provider_issuer:text:true','bootstrap_receipt:body:jsonb:true','bootstrap_receipt:body_sha256:text:true','bootstrap_receipt:context_id:text:true','bootstrap_receipt:created_at:timestamp with time zone:true','bootstrap_receipt:deployment_id:text:true','bootstrap_receipt:id:text:true','bootstrap_receipt:kind:text:true','bootstrap_session_consume:admission_id:text:true','bootstrap_session_consume:bootstrap_nomination_id:text:true','bootstrap_session_consume:command_id:text:true','bootstrap_session_consume:committed_at:timestamp with time zone:true','bootstrap_session_consume:context_id:text:true','bootstrap_session_consume:deployment_id:text:true','bootstrap_session_consume:final_receipt_id:text:true','bootstrap_session_consume:identity_id:text:true','bootstrap_session_consume:mutation_receipt_id:text:true','bootstrap_session_consume:nomination_receipt_id:text:true','bootstrap_session_consume:provider_binding_id:text:true','bootstrap_session_consume:session_id:text:true','bootstrap_telegram_admission:assertion_mac:text:true','bootstrap_telegram_admission:audience:text:true','bootstrap_telegram_admission:auth_generation:bigint:true','bootstrap_telegram_admission:client_id:text:true','bootstrap_telegram_admission:consume_receipt_id:text:false','bootstrap_telegram_admission:context_id:text:true','bootstrap_telegram_admission:created_at:timestamp with time zone:true','bootstrap_telegram_admission:deployment_id:text:true','bootstrap_telegram_admission:existing_provider_binding_id:text:false','bootstrap_telegram_admission:existing_provider_binding_version:bigint:false','bootstrap_telegram_admission:expires_at:timestamp with time zone:true','bootstrap_telegram_admission:final_receipt_id:text:false','bootstrap_telegram_admission:id:text:true','bootstrap_telegram_admission:identity_admission:text:true','bootstrap_telegram_admission:identity_epoch:bigint:true','bootstrap_telegram_admission:identity_id:text:true','bootstrap_telegram_admission:identity_link_receipt_id:text:false','bootstrap_telegram_admission:jwks_sha256:text:true','bootstrap_telegram_admission:mac_key_version:bigint:true','bootstrap_telegram_admission:nomination_digest:text:false','bootstrap_telegram_admission:nonce_hash:text:true','bootstrap_telegram_admission:oidc_subject_sha256:text:true','bootstrap_telegram_admission:policy_sha256:text:true','bootstrap_telegram_admission:policy_version:bigint:true','bootstrap_telegram_admission:prospective_project_id:text:false','bootstrap_telegram_admission:provider:text:true','bootstrap_telegram_admission:provider_expires_at:bigint:true','bootstrap_telegram_admission:provider_issued_at:bigint:true','bootstrap_telegram_admission:provider_key_id:text:true','bootstrap_telegram_admission:provider_key_sha256:text:true','bootstrap_telegram_admission:provider_subject:text:true','bootstrap_telegram_admission:state:text:true','bootstrap_telegram_admission:trust_registry_version:bigint:true','bootstrap_telegram_admission:updated_at:timestamp with time zone:true','bootstrap_telegram_admission:verified_at:timestamp with time zone:true','bootstrap_telegram_admission:version:bigint:true','bootstrap_telegram_context:admission_id:text:false','bootstrap_telegram_context:auth_generation:bigint:true','bootstrap_telegram_context:bootstrap_audience:text:true','bootstrap_telegram_context:candidate_receipt_id:text:false','bootstrap_telegram_context:client_id:text:true','bootstrap_telegram_context:consume_receipt_id:text:false','bootstrap_telegram_context:created_at:timestamp with time zone:true','bootstrap_telegram_context:csrf_hash:text:true','bootstrap_telegram_context:deployment_id:text:true','bootstrap_telegram_context:expires_at:timestamp with time zone:true','bootstrap_telegram_context:final_receipt_id:text:false','bootstrap_telegram_context:id:text:true','bootstrap_telegram_context:identity_bot_id:text:true','bootstrap_telegram_context:initiator_hash:text:true','bootstrap_telegram_context:mac_key_version:bigint:true','bootstrap_telegram_context:nonce_hash:text:true','bootstrap_telegram_context:policy_sha256:text:true','bootstrap_telegram_context:policy_version:bigint:true','bootstrap_telegram_context:state:text:true','bootstrap_telegram_context:trust_registry_version:bigint:true','bootstrap_telegram_context:updated_at:timestamp with time zone:true','bootstrap_telegram_context:version:bigint:true']::text[] AND NOT EXISTS(SELECT 1 FROM pg_catalog.pg_namespace n CROSS JOIN LATERAL aclexplode(COALESCE(n.nspacl,acldefault('n',n.nspowner))) a WHERE n.nspname='identity_private' AND a.grantee=0) AND NOT EXISTS(SELECT 1 FROM pg_catalog.pg_class c JOIN pg_catalog.pg_namespace n ON n.oid=c.relnamespace CROSS JOIN LATERAL aclexplode(COALESCE(c.relacl,acldefault('r',c.relowner))) a WHERE n.nspname='identity_private' AND (a.grantee=0 OR c.relowner<>n.nspowner))"#;
