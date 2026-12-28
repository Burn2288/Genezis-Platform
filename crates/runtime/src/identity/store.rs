//! Fixed same-primary Identity/Session storage. Rows and IDs never authorize.
//! DEV10 uses the accepted transaction kernel; no direct COMMIT or new pool.
use crate::postgres::{
    PostgresConnection,
    unit_of_work::{
        CommitReceipt, CompletionObligation, TransactionBinding, TransactionError,
        TransactionErrorKind, UnitOfWork,
    },
};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use std::fmt;
use tokio::time::Instant;

type Result<T> = std::result::Result<T, TransactionError>;
/// One live kernel transaction identity; never caller-created/serializable.
pub(crate) struct UowBinding {
    inner: TransactionBinding,
}
impl UowBinding {
    pub(crate) fn matches_commit(
        &self,
        receipt: &crate::postgres::unit_of_work::CommitReceipt,
    ) -> bool {
        receipt.matches_binding(&self.inner)
    }

    pub(crate) fn matches(&self, other: &Self) -> bool {
        self.inner.matches(&other.inner)
    }
}
pub(crate) struct DbUtc {
    binding: UowBinding,
    value: DateTime<Utc>,
}
impl DbUtc {
    pub(crate) fn value(&self) -> DateTime<Utc> {
        self.value
    }
    pub(crate) fn binding(&self) -> &UowBinding {
        &self.binding
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SessionOperation {
    ProjectTransition,
    Establish,
    Refresh,
    Revoke,
    BootstrapConsume,
    Activity,
}
impl SessionOperation {
    pub(crate) fn command_id(self) -> &'static str {
        match self {
            Self::ProjectTransition => "dev13.fixture.project-team.execute.v1",
            Self::Establish => "dev10.fixture.session.establish.v1",
            Self::Refresh => "dev10.fixture.session.refresh.v1",
            Self::Revoke => "dev10.fixture.session.revoke.v1",
            Self::BootstrapConsume => "dev10.fixture.bootstrap.consume.v1",
            Self::Activity => "dev10.fixture.session.activity.v1",
        }
    }
}
/// Minted only after fixed writer verifies actual same-TX rows and audit/result.
/// No public constructor/Clone/Deserialize; kernel consumes this exact type.
pub(crate) struct SessionCompletion {
    binding: UowBinding,
    operation: SessionOperation,
    receipt_id: String,
    session_id: String,
    session_version: i64,
    source_context: String,
    final_digest: Option<[u8; 32]>,
    guard: super::session::SessionCommitGuard,
}
impl SessionCompletion {
    pub(crate) fn session_id(&self) -> &str {
        &self.session_id
    }
    pub(crate) fn receipt_id(&self) -> &str {
        &self.receipt_id
    }

    pub(crate) fn transaction_binding(&self) -> &TransactionBinding {
        &self.binding.inner
    }
}
pub(crate) struct SessionCommitReceipt {
    binding: UowBinding,
    kernel: CommitReceipt,
    operation: SessionOperation,
    receipt_id: String,
    session_id: String,
    session_version: i64,
}
impl SessionCommitReceipt {
    pub(crate) fn matches_binding(&self, binding: &UowBinding) -> bool {
        self.binding.matches(binding) && self.kernel.matches_binding(&binding.inner)
    }
    pub(crate) fn receipt_id(&self) -> &str {
        &self.receipt_id
    }
    pub(crate) fn session_id(&self) -> &str {
        &self.session_id
    }
    pub(crate) fn session_version(&self) -> i64 {
        self.session_version
    }
    pub(crate) fn operation(&self) -> SessionOperation {
        self.operation
    }
    pub(crate) fn commit_status(&self) -> crate::postgres::unit_of_work::CommitStatus {
        crate::postgres::unit_of_work::CommitStatus::Confirmed
    }
}
pub(crate) struct IdentityUnitOfWork {
    kernel: UnitOfWork,
    identity_obligations: Vec<CompletionObligation>,
    bootstrap: Option<BootstrapWriteFence>,
    #[cfg(feature = "ft-provisioning")]
    ft_owner: Option<ft_owner::PendingOwner>,
}
#[cfg(feature = "ft-provisioning")]
#[path = "ft_owner.rs"]
mod ft_owner;
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
mod transfer_parents;
impl IdentityUnitOfWork {
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    pub(crate) async fn commit_project(
        self,
        mfa: crate::mfa::store::MfaCompletion,
        session: SessionCompletion,
        subject: &ServerVerifiedSubject,
        ingress: &TrustedSessionIngress,
        service: &super::session::PreparedSessionMac<'_>,
    ) -> Result<SessionCommitReceipt> {
        if !self.kernel.matches_binding(mfa.binding()) {
            return Err(TransactionError::new(TransactionErrorKind::BindingMismatch));
        }
        self.commit_current(session, subject, ingress, None, service)
            .await
    }
    // Crate-private trusted storage plumbing, never a handler/user connection.
    pub(crate) fn mfa_kernel(&mut self) -> &mut UnitOfWork {
        &mut self.kernel
    }
    #[cfg(target_os = "linux")]
    pub(crate) async fn commit_bootstrap_source(
        self,
        completion: &super::bootstrap_storage::SourceCompletion,
    ) -> Result<CommitReceipt> {
        self.kernel.commit_bootstrap_source(completion).await
    }

    pub(crate) async fn commit_mfa(
        self,
        completion: crate::mfa::store::MfaCompletion,
    ) -> Result<CommitReceipt> {
        self.kernel.commit_mfa(completion).await
    }

    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    pub(crate) async fn begin_isolated(
        connection: PostgresConnection,
        deadline: Instant,
    ) -> Result<Self> {
        let mut kernel = UnitOfWork::begin_isolated(connection, deadline).await?;
        if let Err(error) = kernel
            .run(|conn| {
                Box::pin(async move {
                    sqlx::query("SET LOCAL TIME ZONE 'UTC'")
                        .execute(conn)
                        .await?;
                    Ok(())
                })
            })
            .await
        {
            let _ = kernel.rollback().await;
            return Err(error);
        }
        Ok(Self {
            kernel,
            identity_obligations: Vec::new(),
            bootstrap: None,
            #[cfg(feature = "ft-provisioning")]
            ft_owner: None,
        })
    }
    #[cfg(target_os = "linux")]
    pub(crate) async fn begin_core_ops_functional(
        connection: PostgresConnection,
        deadline: Instant,
    ) -> Result<Self> {
        let mut kernel = UnitOfWork::begin_core_ops_functional(connection, deadline).await?;
        if let Err(error) = kernel
            .run(|conn| {
                Box::pin(async move {
                    sqlx::query("SET LOCAL TIME ZONE 'UTC'")
                        .execute(conn)
                        .await?;
                    Ok(())
                })
            })
            .await
        {
            let _ = kernel.rollback().await;
            return Err(error);
        }
        Ok(Self {
            kernel,
            identity_obligations: Vec::new(),
            bootstrap: None,
            #[cfg(feature = "ft-provisioning")]
            ft_owner: None,
        })
    }
    pub(crate) fn binding(&self) -> UowBinding {
        UowBinding {
            inner: self.kernel.binding(),
        }
    }
    pub(crate) fn matches_binding(&self, binding: &UowBinding) -> bool {
        self.kernel.matches_binding(&binding.inner)
    }
    pub(crate) fn deadline(&self) -> Instant {
        self.kernel.deadline()
    }
    pub(crate) fn fail(&mut self, kind: TransactionErrorKind) {
        self.kernel.fail(kind)
    }
    fn reject<T>(&mut self, kind: TransactionErrorKind) -> Result<T> {
        self.fail(kind);
        Err(TransactionError::new(kind))
    }
    pub(crate) async fn db_utc(&mut self) -> Result<DbUtc> {
        let text=self.kernel.run(|conn|Box::pin(async move {
            sqlx::query_scalar::<_,String>("SELECT pg_catalog.to_char(pg_catalog.clock_timestamp() AT TIME ZONE 'UTC','YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"')").fetch_one(conn).await
        })).await?;
        let value = match DateTime::parse_from_rfc3339(&text) {
            Ok(v) => v.with_timezone(&Utc),
            Err(_) => return self.reject(TransactionErrorKind::StorageUnavailable),
        };
        Ok(DbUtc {
            binding: self.binding(),
            value,
        })
    }
    pub(crate) async fn lock_session(
        &mut self,
        session_id: &str,
    ) -> Result<Option<LockedSessionRows>> {
        if !opaque(session_id) {
            return self.reject(TransactionErrorKind::InvalidRequest);
        }
        let id = session_id.to_owned();
        let raw=self.kernel.run(move |conn|Box::pin(async move{
            sqlx::query_scalar::<_,String>("SELECT pg_catalog.row_to_json(s)::text FROM dev10_identity.session s WHERE s.id=$1 FOR UPDATE").bind(id).fetch_optional(conn).await
        })).await?;
        let Some(raw) = raw else { return Ok(None) };
        let row: SessionRow = match serde_json::from_str(&raw) {
            Ok(v) => v,
            Err(_) => return self.reject(TransactionErrorKind::InvalidState),
        };
        if row.validate().is_err() {
            return self.reject(TransactionErrorKind::InvalidState);
        }
        Ok(Some(LockedSessionRows {
            binding: self.binding(),
            row,
        }))
    }
    pub(crate) async fn rollback(self) -> Result<()> {
        self.kernel.rollback().await.map(|_| ())
    }
    #[cfg(target_os = "linux")]
    pub(crate) async fn commit_current(
        mut self,
        completion: SessionCompletion,
        subject: &ServerVerifiedSubject,
        ingress: &TrustedSessionIngress,
        bound: Option<&BoundBootstrapSubject>,
        service: &super::session::PreparedSessionMac<'_>,
    ) -> Result<SessionCommitReceipt> {
        if !self.matches_binding(&completion.binding)
            || completion.source_context != subject.context_id()
        {
            self.fail(TransactionErrorKind::BindingMismatch);
            let _ = self.rollback().await;
            return Err(TransactionError::new(TransactionErrorKind::BindingMismatch));
        }
        let sources = self.lock_identity_sources(subject).await?;
        let config = self.cookie_configuration_for(&sources, ingress, service.preflight())?;
        let locked = match self.lock_session(&completion.session_id).await? {
            Some(row) => row,
            None => {
                self.fail(TransactionErrorKind::InvalidState);
                let _ = self.rollback().await;
                return Err(TransactionError::new(TransactionErrorKind::InvalidState));
            }
        };
        let clock = self.db_utc().await?;
        if service
            .check_configuration(&config, &self, &clock, ingress)
            .is_err()
        {
            self.fail(TransactionErrorKind::AuthorityUnavailable);
            let _ = self.rollback().await;
            return Err(TransactionError::new(
                TransactionErrorKind::AuthorityUnavailable,
            ));
        }
        let bootstrap_ok = match (completion.final_digest, bound) {
            (Some(digest), Some(proof)) => {
                proof.ensure_current(clock.value()).is_ok()
                    && proof.final_receipt_digest() == digest
                    && proof.subject().context_id() == completion.source_context
            }
            (None, None) => completion.operation != SessionOperation::BootstrapConsume,
            _ => false,
        };
        if !bootstrap_ok
            || completion.source_context != subject.context_id()
            || subject.ensure_ingress(ingress, clock.value()).is_err()
        {
            self.fail(TransactionErrorKind::AuthorityUnavailable);
            let _ = self.rollback().await;
            return Err(TransactionError::new(
                TransactionErrorKind::AuthorityUnavailable,
            ));
        }
        let receipt = completion.receipt_id.clone();
        let session = completion.session_id.clone();
        let version = completion.session_version;
        let operation = completion.operation.command_id();
        let actor = match sources.identity() {
            Some(v) => v.id().as_str().to_owned(),
            None => {
                self.fail(TransactionErrorKind::AuthorityUnavailable);
                let _ = self.rollback().await;
                return Err(TransactionError::new(
                    TransactionErrorKind::AuthorityUnavailable,
                ));
            }
        };
        let audience = subject.audience().as_str().to_owned();
        let final_digest = completion.final_digest.as_ref().map(hex32);
        let current=self.kernel.run(move|conn|Box::pin(async move {
            sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM dev10_identity.session_receipt r JOIN dev10_identity.session_audit a ON a.receipt_id=r.id AND a.operation=r.operation AND a.actor_id=r.actor_id AND a.session_id=r.session_id AND a.session_version=r.session_version AND a.generation=r.generation JOIN dev10_identity.session s ON s.id=r.session_id AND s.subject_id=r.actor_id AND s.version=r.session_version AND s.refresh_generation=r.generation AND s.identity_epoch=r.identity_epoch JOIN dev10_identity.internal_identity i ON i.id=s.subject_id AND i.state='ESTABLISHED' AND i.identity_epoch=s.identity_epoch AND i.identity_epoch=s.privacy_epoch WHERE r.id=$1 AND s.id=$2 AND s.version=$3 AND r.operation=$4 AND s.subject_id=$5 AND s.audience=$6 AND ($7::text IS NULL OR EXISTS(SELECT 1 FROM dev10_identity.bootstrap_consume c WHERE c.receipt_id=r.id AND c.session_id=s.id AND c.identity_id=i.id AND c.identity_epoch=i.identity_epoch AND c.nomination_id=s.bootstrap_nomination_id AND c.final_receipt_digest=$7)))")
                .bind(receipt).bind(session).bind(version).bind(operation).bind(actor).bind(audience).bind(final_digest).fetch_one(conn).await
        })).await?;
        if !current
            || subject
                .ensure_ingress(ingress, self.db_utc().await?.value())
                .is_err()
        {
            self.fail(TransactionErrorKind::AuthorityUnavailable);
            let _ = self.rollback().await;
            return Err(TransactionError::new(
                TransactionErrorKind::AuthorityUnavailable,
            ));
        }
        let terminal_clock = self.db_utc().await?;
        if completion
            .guard
            .revalidate(
                &self,
                &sources,
                &locked,
                &terminal_clock,
                ingress,
                service,
                &config,
            )
            .is_err()
        {
            self.fail(TransactionErrorKind::AuthorityUnavailable);
            let _ = self.rollback().await;
            return Err(TransactionError::new(
                TransactionErrorKind::AuthorityUnavailable,
            ));
        }
        self.commit_closed(completion).await
    }
    pub(crate) async fn commit_current_bootstrap_source(
        self,
        native: SessionCompletion,
        source: super::bootstrap_storage::SourceCompletion,
        subject: &ServerVerifiedSubject,
        ingress: &TrustedSessionIngress,
        bound: &BoundBootstrapSubject,
        service: &super::session::PreparedSessionMac<'_>,
    ) -> Result<SessionCommitReceipt> {
        if !self.kernel.matches_binding(source.transaction_binding()) {
            return Err(TransactionError::new(TransactionErrorKind::BindingMismatch));
        }
        let receipt = self
            .commit_current(native, subject, ingress, Some(bound), service)
            .await?;
        source.confirm(&receipt.kernel)?;
        Ok(receipt)
    }

    async fn commit_closed(self, completion: SessionCompletion) -> Result<SessionCommitReceipt> {
        // Retain only safe output and actual kernel identity before consumption.
        let binding = self.binding();
        if !self.matches_binding(&completion.binding) {
            let mut this = self;
            this.fail(TransactionErrorKind::BindingMismatch);
            let _ = this.rollback().await;
            return Err(TransactionError::new(TransactionErrorKind::BindingMismatch));
        }
        let operation = completion.operation;
        let receipt_id = completion.receipt_id.clone();
        let session_id = completion.session_id.clone();
        let session_version = completion.session_version;
        let kernel = self.kernel.commit_session(completion).await?;
        Ok(SessionCommitReceipt {
            binding,
            kernel,
            operation,
            receipt_id,
            session_id,
            session_version,
        })
    }
}
/// Canonical physical row projection only; constructing data cannot create locks,
/// authenticated context or a Session completion. No Serialize/Debug credential leak.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SessionRow {
    pub(crate) id: String,
    pub(crate) version: i64,
    #[serde(deserialize_with = "deserialize_utc")]
    pub(crate) created_at: DateTime<Utc>,
    #[serde(deserialize_with = "deserialize_utc")]
    pub(crate) updated_at: DateTime<Utc>,
    pub(crate) tenant_id: Option<String>,
    pub(crate) subject_id: String,
    pub(crate) audience: String,
    pub(crate) session_epoch: i64,
    #[serde(deserialize_with = "deserialize_utc")]
    pub(crate) expires_at: DateTime<Utc>,
    pub(crate) state: String,
    pub(crate) scope_kind: String,
    pub(crate) global_owner_id: Option<String>,
    pub(crate) purpose: String,
    pub(crate) bootstrap_nomination_id: Option<String>,
    #[serde(deserialize_with = "deserialize_utc")]
    pub(crate) last_activity_at: DateTime<Utc>,
    #[serde(deserialize_with = "deserialize_utc")]
    pub(crate) hard_expires_at: DateTime<Utc>,
    pub(crate) inactivity_seconds: i64,
    pub(crate) authority_class: String,
    pub(crate) access_token_hash: String,
    pub(crate) refresh_token_hash: String,
    pub(crate) credential_hash_key_version: i64,
    pub(crate) refresh_generation: i64,
    pub(crate) identity_epoch: i64,
    pub(crate) binding_epoch: Option<i64>,
    pub(crate) privacy_epoch: i64,
    pub(crate) audience_source_kind: String,
    pub(crate) audience_binding_id: Option<String>,
}
impl SessionRow {
    pub(crate) fn validate(&self) -> std::result::Result<(), TransactionErrorKind> {
        let valid_scope = match self.scope_kind.as_str() {
            "TENANT" => {
                self.tenant_id.as_ref().is_some_and(|s| opaque(s)) && self.global_owner_id.is_none()
            }
            "GLOBAL_OWNER" => {
                self.tenant_id.is_none() && self.global_owner_id.as_ref().is_some_and(|s| opaque(s))
            }
            _ => false,
        };
        let private_bootstrap = self.purpose == "BOOTSTRAP_RESTRICTED";
        if !opaque(&self.id)
            || !opaque(&self.subject_id)
            || self.audience.is_empty()
            || self.audience.chars().count() > 2048
            || !valid_scope
            || [
                self.version,
                self.session_epoch,
                self.credential_hash_key_version,
                self.refresh_generation,
                self.identity_epoch,
                self.privacy_epoch,
            ]
            .iter()
            .any(|v| *v < 1)
            || self.binding_epoch.is_some_and(|v| v < 1)
            || !digest(&self.access_token_hash)
            || !digest(&self.refresh_token_hash)
            || !matches!(self.state.as_str(), "ACTIVE" | "BOOTSTRAP" | "REVOKED")
            || !matches!(self.purpose.as_str(), "STANDARD" | "BOOTSTRAP_RESTRICTED")
            || (private_bootstrap
                && (self.scope_kind != "GLOBAL_OWNER"
                    || self.authority_class != "BOOTSTRAP"
                    || !self
                        .bootstrap_nomination_id
                        .as_ref()
                        .is_some_and(|v| opaque(v))))
            || (private_bootstrap && self.state == "ACTIVE")
            || (self.state == "BOOTSTRAP" && !private_bootstrap)
            || self.updated_at < self.created_at
            || self.last_activity_at < self.created_at
            || self.hard_expires_at <= self.created_at
        {
            return Err(TransactionErrorKind::InvalidState);
        }
        let (hard, idle) = match self.authority_class.as_str() {
            "PRIVILEGED" | "BOOTSTRAP" => (28800, 900),
            "MEMBER" => (604800, 86400),
            _ => return Err(TransactionErrorKind::InvalidState),
        };
        if self.inactivity_seconds != idle
            || self.hard_expires_at > self.created_at + chrono::Duration::seconds(hard)
            || self.expires_at > self.hard_expires_at
            || self.expires_at > self.last_activity_at + chrono::Duration::seconds(idle)
            || !matches!(
                self.audience_source_kind.as_str(),
                "BOT_BINDING" | "INDEPENDENT_BOOTSTRAP"
            )
            || (self.audience_source_kind == "BOT_BINDING"
                && (!self.audience_binding_id.as_ref().is_some_and(|v| opaque(v))
                    || self.binding_epoch.is_none()))
            || (self.audience_source_kind == "INDEPENDENT_BOOTSTRAP"
                && (self.audience_binding_id.is_some() || self.binding_epoch.is_some()))
        {
            return Err(TransactionErrorKind::InvalidState);
        }
        Ok(())
    }
}
pub(crate) struct LockedSessionRows {
    binding: UowBinding,
    row: SessionRow,
}
impl LockedSessionRows {
    pub(crate) fn binding(&self) -> &UowBinding {
        &self.binding
    }
    pub(crate) fn row(&self) -> &SessionRow {
        &self.row
    }
}
fn opaque(value: &str) -> bool {
    !value.is_empty() && value.chars().count() <= 128 && !value.contains('\0')
}
fn digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
macro_rules! redacted {($($ty:ty),*)=>{$(impl fmt::Debug for $ty{fn fmt(&self,f:&mut fmt::Formatter<'_>)->fmt::Result{f.write_str(concat!(stringify!($ty),"([REDACTED])"))}})*};}
redacted!(
    UowBinding,
    DbUtc,
    SessionCompletion,
    SessionCommitReceipt,
    IdentityUnitOfWork,
    SessionRow,
    LockedSessionRows
);

fn deserialize_utc<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<DateTime<Utc>, D::Error> {
    let text = String::deserialize(d)?;
    let value = DateTime::parse_from_rfc3339(&text)
        .map_err(|_| serde::de::Error::custom("invalid UTC instant"))?;
    if value.offset().local_minus_utc() != 0 {
        return Err(serde::de::Error::custom("non-UTC instant"));
    }
    Ok(value.with_timezone(&Utc))
}

use super::{
    audience::{ConfiguredAudience, ServerVerifiedSubject, SourceProvenance},
    principal::{
        IdentityEpoch, IdentityId, IdentityRecord, IdentityState, ProviderBindingRecord,
        ProviderBindingState, ProviderTuple,
    },
};
use genezis_contracts::{OpaqueId, PositiveInteger};
use sha2::{Digest, Sha256};
use sqlx::Row;
/// Sealed same-UOW current primary reads, not a caller's asserted DTO.
pub(crate) struct CurrentSources {
    binding: UowBinding,
    now: DateTime<Utc>,
    identity: Option<IdentityRecord>,
    provider: Option<ProviderBindingRecord>,
    tuple: ProviderTuple,
    audience: ConfiguredAudience,
}
impl CurrentSources {
    pub(crate) fn binding(&self) -> &UowBinding {
        &self.binding
    }
    pub(crate) fn now(&self) -> DateTime<Utc> {
        self.now
    }
    pub(crate) fn identity(&self) -> Option<&IdentityRecord> {
        self.identity.as_ref()
    }
    pub(crate) fn provider_binding(&self) -> Option<&ProviderBindingRecord> {
        self.provider.as_ref()
    }
    pub(crate) fn tuple(&self) -> &ProviderTuple {
        &self.tuple
    }
    pub(crate) fn audience(&self) -> &ConfiguredAudience {
        &self.audience
    }
}
impl IdentityUnitOfWork {
    /// Resolves/locks an exact verified tuple. Absence is serialized before a
    /// possible create; no client UID, cross-audience search or relink fallback.
    pub(crate) async fn lock_identity_sources(
        &mut self,
        subject: &ServerVerifiedSubject,
    ) -> Result<CurrentSources> {
        let now = self.db_utc().await?.value();
        if subject.ensure_current(now).is_err()
            || subject.provenance() != SourceProvenance::IsolatedNonProduction
        {
            return self.reject(TransactionErrorKind::AuthorityUnavailable);
        }
        let tuple = match ProviderTuple::telegram(
            subject.audience().as_str(),
            subject.provider_subject(),
        ) {
            Ok(v) => v,
            Err(_) => return self.reject(TransactionErrorKind::InvalidRequest),
        };
        if subject.provider() != tuple.provider() {
            return self.reject(TransactionErrorKind::InvalidRequest);
        }
        let provider = tuple.provider().to_owned();
        let audience = tuple.audience().to_owned();
        let external = tuple.provider_subject().to_owned();
        let mut digest = Sha256::new();
        digest.update(b"GENEZIS/DEV10/PROVIDER-TUPLE/v1\0");
        for v in [&provider, &audience, &external] {
            digest.update((v.len() as u64).to_be_bytes());
            digest.update(v.as_bytes());
        }
        let hash: [u8; 32] = digest.finalize().into();
        let lane = i64::from_be_bytes(hash[..8].try_into().expect("eight"));
        self.kernel
            .run(move |conn| {
                Box::pin(async move {
                    sqlx::query("SELECT pg_catalog.pg_advisory_xact_lock($1)")
                        .bind(lane)
                        .execute(conn)
                        .await?;
                    Ok(())
                })
            })
            .await?;
        let row=self.kernel.run(move|conn|Box::pin(async move{
            sqlx::query("SELECT id,version,identity_id,provider,audience,provider_subject,pg_catalog.to_char(verified_at AT TIME ZONE 'UTC','YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') AS verified_at,state FROM dev10_identity.provider_binding WHERE provider=$1 AND audience=$2 AND provider_subject=$3 FOR UPDATE")
                .bind(provider).bind(audience).bind(external).fetch_optional(conn).await
        })).await?;
        let provider = if let Some(row) = row {
            let decoded = (|| -> std::result::Result<ProviderBindingRecord, ()> {
                let id: String = row.try_get("id").map_err(|_| ())?;
                let version: i64 = row.try_get("version").map_err(|_| ())?;
                let identity: String = row.try_get("identity_id").map_err(|_| ())?;
                let provider: String = row.try_get("provider").map_err(|_| ())?;
                let audience: String = row.try_get("audience").map_err(|_| ())?;
                let subject: String = row.try_get("provider_subject").map_err(|_| ())?;
                let time: String = row.try_get("verified_at").map_err(|_| ())?;
                let state: String = row.try_get("state").map_err(|_| ())?;
                if provider != "TELEGRAM" {
                    return Err(());
                }
                let state = match state.as_str() {
                    "VERIFIED" => ProviderBindingState::Verified,
                    "REVOKED" => ProviderBindingState::Revoked,
                    _ => return Err(()),
                };
                Ok(ProviderBindingRecord::from_storage(
                    OpaqueId::try_from(id).map_err(|_| ())?,
                    pg_positive(version)?,
                    IdentityId::parse_selector(identity).map_err(|_| ())?,
                    ProviderTuple::telegram(&audience, &subject).map_err(|_| ())?,
                    DateTime::parse_from_rfc3339(&time)
                        .map_err(|_| ())?
                        .with_timezone(&Utc),
                    state,
                ))
            })();
            match decoded {
                Ok(v) => Some(v),
                Err(_) => return self.reject(TransactionErrorKind::InvalidState),
            }
        } else {
            None
        };
        let identity = if let Some(binding) = &provider {
            let id = binding.identity_id().as_str().to_owned();
            let row=self.kernel.run(move|conn|Box::pin(async move{sqlx::query("SELECT id,version,state,identity_epoch FROM dev10_identity.internal_identity WHERE id=$1 FOR UPDATE").bind(id).fetch_optional(conn).await})).await?;
            let Some(row) = row else {
                return self.reject(TransactionErrorKind::InvalidState);
            };
            let decoded = (|| -> std::result::Result<IdentityRecord, ()> {
                let id: String = row.try_get("id").map_err(|_| ())?;
                let version: i64 = row.try_get("version").map_err(|_| ())?;
                let epoch: i64 = row.try_get("identity_epoch").map_err(|_| ())?;
                let state: String = row.try_get("state").map_err(|_| ())?;
                Ok(IdentityRecord::from_storage(
                    IdentityId::parse_selector(id).map_err(|_| ())?,
                    pg_positive(version)?,
                    IdentityEpoch::from_value(pg_positive(epoch)?),
                    IdentityState::from_storage(&state).map_err(|_| ())?,
                ))
            })();
            match decoded {
                Ok(v) => Some(v),
                Err(_) => return self.reject(TransactionErrorKind::InvalidState),
            }
        } else {
            None
        };
        // Current mutable source may have changed during a lock wait.
        let now = self.db_utc().await?.value();
        if subject.ensure_current(now).is_err() {
            return self.reject(TransactionErrorKind::AuthorityUnavailable);
        }
        Ok(CurrentSources {
            binding: self.binding(),
            now,
            identity,
            provider,
            tuple,
            audience: subject.audience().clone(),
        })
    }
}
fn pg_positive(value: i64) -> std::result::Result<PositiveInteger, ()> {
    if value <= 0 {
        return Err(());
    }
    value.to_string().parse().map_err(|_| ())
}
redacted!(CurrentSources);

use super::audience::TrustedSessionIngress;
use crate::secret_resolver::SecretRef;
/// Explicit nonproduction configuration, not caller cookie names or a raw key.
pub(crate) struct CookieConfiguration {
    binding: UowBinding,
    audience: ConfiguredAudience,
    access_name: &'static str,
    refresh_name: &'static str,
    key_ref: SecretRef,
    authority_epoch: PositiveInteger,
}
impl CookieConfiguration {
    pub(crate) fn binding(&self) -> &UowBinding {
        &self.binding
    }
    pub(crate) fn audience(&self) -> &ConfiguredAudience {
        &self.audience
    }
    pub(crate) fn access_name(&self) -> &str {
        self.access_name
    }
    pub(crate) fn refresh_name(&self) -> &str {
        self.refresh_name
    }
    pub(crate) fn key_ref(&self) -> &SecretRef {
        &self.key_ref
    }
    pub(crate) fn key_version(&self) -> &PositiveInteger {
        self.key_ref.version()
    }
    pub(crate) fn authority_epoch(&self) -> &PositiveInteger {
        &self.authority_epoch
    }
    pub(crate) fn profile_id(&self) -> &'static str {
        if self.audience.provenance() == SourceProvenance::TelegramPlatform
            && self.audience.is_bootstrap()
        {
            "BOOTSTRAP_TELEGRAM_V2_CODEC_V1"
        } else {
            "DEV10_ISOLATED_CODEC_V1"
        }
    }
}
/// Pre-lock trusted finite configuration. It carries no SQL witness or key bytes.
/// Resolve the key from this seal before opening a transaction; bind/recheck below.
pub(crate) struct CookiePreflight {
    audience: ConfiguredAudience,
    key_ref: SecretRef,
}
impl CookiePreflight {
    pub(crate) fn for_bootstrap_policy(
        policy: &super::bootstrap_policy::BootstrapPolicy,
        key_ref: &str,
        version: &PositiveInteger,
    ) -> Result<Self> {
        let audience = super::audience::bootstrap_cookie_audience(policy)
            .map_err(|_| TransactionError::new(TransactionErrorKind::AuthorityUnavailable))?;
        let key_ref = SecretRef::parse(key_ref)
            .map_err(|_| TransactionError::new(TransactionErrorKind::InvalidRequest))?;
        if key_ref.version() != version {
            return Err(TransactionError::new(TransactionErrorKind::InvalidRequest));
        }
        Ok(Self { audience, key_ref })
    }

    pub(crate) fn from_ingress(ingress: &TrustedSessionIngress) -> Result<Self> {
        if ingress.provenance() != SourceProvenance::IsolatedNonProduction
            || ingress
                .ensure_current(DateTime::<Utc>::from(std::time::SystemTime::now()))
                .is_err()
        {
            return Err(TransactionError::new(
                TransactionErrorKind::AuthorityUnavailable,
            ));
        }
        Ok(Self {
            audience: ingress.audience().clone(),
            key_ref: SecretRef::parse("file:///dev10_session_mac?version=1")
                .map_err(|_| TransactionError::new(TransactionErrorKind::InvalidState))?,
        })
    }
    pub(crate) fn audience(&self) -> &ConfiguredAudience {
        &self.audience
    }
    pub(crate) fn access_name(&self) -> &'static str {
        if self.audience.provenance() == SourceProvenance::TelegramPlatform
            && self.audience.is_bootstrap()
        {
            "genezis_session"
        } else {
            "__Host-dev10-access"
        }
    }
    pub(crate) fn refresh_name(&self) -> &'static str {
        if self.audience.provenance() == SourceProvenance::TelegramPlatform
            && self.audience.is_bootstrap()
        {
            "genezis_refresh"
        } else {
            "__Host-dev10-refresh"
        }
    }
    pub(crate) fn key_ref(&self) -> &SecretRef {
        &self.key_ref
    }
    pub(crate) fn key_version(&self) -> &PositiveInteger {
        self.key_ref.version()
    }
    pub(crate) fn authority_epoch(&self) -> PositiveInteger {
        "1".parse().expect("constant")
    }
    pub(crate) fn profile_id(&self) -> &'static str {
        if self.audience.provenance() == SourceProvenance::TelegramPlatform
            && self.audience.is_bootstrap()
        {
            "BOOTSTRAP_TELEGRAM_V2_CODEC_V1"
        } else {
            "DEV10_ISOLATED_CODEC_V1"
        }
    }
    pub(crate) fn matches_configuration(&self, config: &CookieConfiguration) -> bool {
        self.audience == config.audience
            && self.key_version() == config.key_version()
            && self.authority_epoch() == config.authority_epoch
            && self.access_name() == config.access_name()
            && self.refresh_name() == config.refresh_name()
            && self.profile_id() == config.profile_id()
    }
}
redacted!(CookiePreflight);

impl IdentityUnitOfWork {
    pub(crate) fn cookie_configuration_for(
        &mut self,
        source: &CurrentSources,
        ingress: &TrustedSessionIngress,
        profile: &CookiePreflight,
    ) -> Result<CookieConfiguration> {
        if !self.matches_binding(source.binding())
            || ingress.ensure_current(source.now()).is_err()
            || ingress.audience() != source.audience()
            || &profile.audience != ingress.audience()
            || !(ingress.provenance() == SourceProvenance::IsolatedNonProduction
                || ingress.is_verified_bootstrap_source())
        {
            return self.reject(TransactionErrorKind::AuthorityUnavailable);
        }
        Ok(CookieConfiguration {
            binding: self.binding(),
            audience: source.audience.clone(),
            access_name: profile.access_name(),
            refresh_name: profile.refresh_name(),
            key_ref: profile.key_ref.clone(),
            authority_epoch: profile.authority_epoch(),
        })
    }

    pub(crate) fn cookie_configuration(
        &mut self,
        source: &CurrentSources,
        ingress: &TrustedSessionIngress,
    ) -> Result<CookieConfiguration> {
        if !self.matches_binding(source.binding())
            || ingress.ensure_current(source.now()).is_err()
            || ingress.audience() != source.audience()
            || ingress.provenance() != SourceProvenance::IsolatedNonProduction
        {
            return self.reject(TransactionErrorKind::AuthorityUnavailable);
        }
        let key_ref = match SecretRef::parse("file:///dev10_session_mac?version=1") {
            Ok(v) => v,
            Err(_) => return self.reject(TransactionErrorKind::InvalidState),
        };
        Ok(CookieConfiguration {
            binding: self.binding(),
            audience: source.audience.clone(),
            access_name: "__Host-dev10-access",
            refresh_name: "__Host-dev10-refresh",
            key_ref,
            authority_epoch: "1".parse().expect("constant"),
        })
    }
}
redacted!(CookieConfiguration);

#[cfg(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
pub mod isolated {
    pub use crate::command_dispatch::identity_session::isolated::{
        RefreshResponse, SessionHarness, SessionResponse,
    };
    /// Finite request metadata only; this enum never verifies a producer/session.
    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub enum Operation {
        Establish,
        Authenticate,
        Refresh,
        Revoke,
        Activity,
        BootstrapConsume,
    }
    /// No normal production dispatch can construct this fixture transport context.
    pub const SCHEMA_PROFILE: &str = "DEV10_ISOLATED_NONPRODUCTION";
}

use super::principal::{
    CurrentIdentitySnapshot, IdentityResolutionKind, IdentityResolutionPlan, ResolvedSubject,
    plan_application_binding,
};
impl IdentityUnitOfWork {
    /// Application source resolution stays in the same open primary transaction.
    /// The obligation cannot be resolved except by the final Session audit writer.
    pub(crate) async fn resolve_application(
        &mut self,
        subject: &ServerVerifiedSubject,
    ) -> Result<(ResolvedSubject, CurrentSources)> {
        if self.bootstrap.is_some() || !self.identity_obligations.is_empty() {
            return self.reject(TransactionErrorKind::InvalidState);
        }
        let current = self.lock_identity_sources(subject).await?;
        let snapshot = match CurrentIdentitySnapshot::from_current_sources(
            subject,
            &current,
            self.binding(),
        ) {
            Ok(v) => v,
            Err(_) => return self.reject(TransactionErrorKind::AuthorityUnavailable),
        };
        let plan = match plan_application_binding(subject, &snapshot) {
            Ok(v) => v,
            Err(_) => return self.reject(TransactionErrorKind::InvalidState),
        };
        let clock = self.db_utc().await?;
        if plan.recheck_application(subject, &clock).is_err() {
            return self.reject(TransactionErrorKind::AuthorityUnavailable);
        }
        self.apply_identity_plan(plan, subject).await
    }
    async fn apply_identity_plan(
        &mut self,
        plan: IdentityResolutionPlan,
        subject: &ServerVerifiedSubject,
    ) -> Result<(ResolvedSubject, CurrentSources)> {
        if !plan.matches_uow(&self.binding())
            || plan.provenance() != SourceProvenance::IsolatedNonProduction
        {
            return self.reject(TransactionErrorKind::BindingMismatch);
        }
        if plan.kind() == IdentityResolutionKind::CreateReserved {
            let obligation = self.kernel.register_obligation()?;
            self.identity_obligations.push(obligation);
            let id = plan.identity_id().as_str().to_owned();
            let provider = plan.tuple().provider().to_owned();
            let audience = plan.tuple().audience().to_owned();
            let external = plan.tuple().provider_subject().to_owned();
            let context = plan.source_context().to_owned();
            // Exact lane was locked before this plan. A reservation is durable only
            // together with identity/provider/session/audit in this transaction.
            let reserved = self.kernel.run(move |conn| Box::pin(async move {
                sqlx::query_scalar::<_,String>("INSERT INTO dev10_identity.identity_reservation(provider,audience,provider_subject,identity_id,source_context,provenance) VALUES($1,$2,$3,$4,$5,'DEV10_ISOLATED_NONPRODUCTION') ON CONFLICT(provider,audience,provider_subject) DO UPDATE SET identity_id=dev10_identity.identity_reservation.identity_id RETURNING identity_id")
                    .bind(provider).bind(audience).bind(external).bind(id).bind(context).fetch_one(conn).await
            })).await?;
            if reserved != plan.identity_id().as_str() {
                return self.reject(TransactionErrorKind::InvalidState);
            }
            let id = reserved;
            let epoch = match plan.identity_epoch().to_pg_i64() {
                Ok(v) => v,
                Err(_) => {
                    return self.reject(TransactionErrorKind::PhysicalRepresentationUnavailable);
                }
            };
            let version = match super::principal::positive_to_pg_i64(plan.identity_version()) {
                Ok(v) => v,
                Err(_) => {
                    return self.reject(TransactionErrorKind::PhysicalRepresentationUnavailable);
                }
            };
            let verified = plan.verified_at().to_rfc3339();
            let provider_id = match IdentityId::generate() {
                Ok(v) => v.as_str().to_owned(),
                Err(_) => return self.reject(TransactionErrorKind::StorageUnavailable),
            };
            let provider = plan.tuple().provider().to_owned();
            let audience = plan.tuple().audience().to_owned();
            let external = plan.tuple().provider_subject().to_owned();
            self.kernel.run(move |conn| Box::pin(async move {
                sqlx::query("INSERT INTO dev10_identity.internal_identity(id,version,created_at,updated_at,state,identity_epoch) VALUES($1,$2,clock_timestamp(),clock_timestamp(),'ESTABLISHED',$3)")
                    .bind(&id).bind(version).bind(epoch).execute(&mut *conn).await?;
                sqlx::query("INSERT INTO dev10_identity.provider_binding(id,version,created_at,updated_at,identity_id,provider,audience,provider_subject,verified_at,state) VALUES($1,1,clock_timestamp(),clock_timestamp(),$2,$3,$4,$5,$6::text::timestamptz,'VERIFIED')")
                    .bind(provider_id).bind(id).bind(provider).bind(audience).bind(external).bind(verified).execute(conn).await?;
                Ok(())
            })).await?;
        }
        // Re-read actual written/reused rows, not an asserted post-write DTO.
        let current = self.lock_identity_sources(subject).await?;
        let (Some(identity), Some(provider)) = (
            current.identity().cloned(),
            current.provider_binding().cloned(),
        ) else {
            return self.reject(TransactionErrorKind::InvalidState);
        };
        let resolved =
            match ResolvedSubject::from_applied_plan(plan, &self.binding(), identity, provider) {
                Ok(v) => v,
                Err(_) => return self.reject(TransactionErrorKind::InvalidState),
            };
        Ok((resolved, current))
    }
}

use super::session::{
    AudienceSourceKind, AuthorityClass, SessionPurpose, SessionRecord, SessionScopeKind,
    StoredSessionState, VerifiedSessionChange,
};
fn physical_counter(value: &PositiveInteger) -> Result<i64> {
    super::principal::positive_to_pg_i64(value)
        .map_err(|_| TransactionError::new(TransactionErrorKind::PhysicalRepresentationUnavailable))
}
fn hex32(bytes: &[u8; 32]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
/// Internal fixed projection only. No caller JSON or arbitrary SQL is accepted.
fn session_json(row: &SessionRecord) -> Result<serde_json::Value> {
    let optional = |v: &Option<PositiveInteger>| v.as_ref().map(physical_counter).transpose();
    Ok(serde_json::json!({
        "id":row.id.as_str(),"version":physical_counter(&row.version)?,
        "created_at":row.created_at.to_rfc3339(),"updated_at":row.updated_at.to_rfc3339(),
        "tenant_id":row.tenant_id.as_ref().map(OpaqueId::as_str),"subject_id":row.subject_id.as_str(),
        "audience":row.audience,"session_epoch":physical_counter(&row.session_epoch)?,
        "expires_at":row.expires_at.to_rfc3339(),"state":match row.state { StoredSessionState::Active=>"ACTIVE",StoredSessionState::Bootstrap=>"BOOTSTRAP",StoredSessionState::Revoked=>"REVOKED" },
        "scope_kind":match row.scope_kind { SessionScopeKind::Tenant=>"TENANT",SessionScopeKind::GlobalOwner=>"GLOBAL_OWNER" },
        "global_owner_id":row.global_owner_id.as_ref().map(OpaqueId::as_str),
        "purpose":match row.purpose {SessionPurpose::Standard=>"STANDARD",SessionPurpose::BootstrapRestricted=>"BOOTSTRAP_RESTRICTED"},
        "bootstrap_nomination_id":row.bootstrap_nomination_id.as_ref().map(OpaqueId::as_str),
        "last_activity_at":row.last_activity_at.to_rfc3339(),"hard_expires_at":row.hard_expires_at.to_rfc3339(),
        "inactivity_seconds":row.inactivity_seconds,"authority_class":match row.authority_class {AuthorityClass::Privileged=>"PRIVILEGED",AuthorityClass::Member=>"MEMBER",AuthorityClass::Bootstrap=>"BOOTSTRAP"},
        "access_token_hash":hex32(&row.access_token_hash),"refresh_token_hash":hex32(&row.refresh_token_hash),
        "credential_hash_key_version":physical_counter(&row.credential_hash_key_version)?,"refresh_generation":physical_counter(&row.refresh_generation)?,
        "identity_epoch":physical_counter(&row.identity_epoch)?,"binding_epoch":optional(&row.binding_epoch)?,"privacy_epoch":physical_counter(&row.privacy_epoch)?,
        "audience_source_kind":match row.audience_source_kind {AudienceSourceKind::BotBinding=>"BOT_BINDING",AudienceSourceKind::IndependentBootstrap=>"INDEPENDENT_BOOTSTRAP"},
        "audience_binding_id":row.audience_binding_id.as_ref().map(OpaqueId::as_str)
    }))
}
impl IdentityUnitOfWork {
    /// Fixed update writer. Bootstrap establishment has a separate final-source
    /// consume path; this entry deliberately cannot insert a new Session.
    #[cfg(target_os = "linux")]
    pub(crate) async fn write_session_update(
        &mut self,
        change: VerifiedSessionChange,
        source: &CurrentSources,
        subject: &ServerVerifiedSubject,
        ingress: &TrustedSessionIngress,
        request_key_digest: [u8; 32],
        request_payload_digest: [u8; 32],
        service: &super::session::PreparedSessionMac<'_>,
        config: &CookieConfiguration,
    ) -> Result<SessionCompletion> {
        let guard = match change.retain_commit_guard(self) {
            Ok(guard) => guard,
            Err(_) => return self.reject(TransactionErrorKind::BindingMismatch),
        };
        let clock = self.db_utc().await?;
        if change
            .revalidate_for_commit(self, source, &clock, ingress, service, config)
            .is_err()
        {
            return self.reject(TransactionErrorKind::AuthorityUnavailable);
        }
        let row = change.record();
        let identity = source.identity();
        if !self.matches_binding(change.binding())
            || !self.matches_binding(source.binding())
            || subject.ensure_ingress(ingress, clock.value()).is_err()
            || subject.audience() != source.audience()
            || subject.provider() != source.tuple().provider()
            || subject.provider_subject() != source.tuple().provider_subject()
            || row.audience != source.audience().as_str()
            || identity.is_none_or(|v| {
                v.id().as_str() != row.subject_id.as_str()
                    || v.state() != IdentityState::Established
                    || v.epoch().value() != &row.identity_epoch
            })
            || row.privacy_epoch != row.identity_epoch
            || row.validate_shape().is_err()
            || !self.identity_obligations.is_empty()
        {
            return self.reject(TransactionErrorKind::AuthorityUnavailable);
        }
        let operation = change.operation();
        if !matches!(
            operation,
            SessionOperation::Refresh
                | SessionOperation::Revoke
                | SessionOperation::ProjectTransition
        ) {
            return self.reject(TransactionErrorKind::InvalidRequest);
        }
        let Some(expected) = change.expected_version() else {
            return self.reject(TransactionErrorKind::InvalidRequest);
        };
        let expected = physical_counter(expected)?;
        let json = session_json(row)?.to_string();
        let id = row.id.as_str().to_owned();
        let Some(locked) = self.lock_session(&id).await? else {
            return self.reject(TransactionErrorKind::InvalidState);
        };
        if locked.row.version != expected
            || locked.row.subject_id != row.subject_id.as_str()
            || locked.row.refresh_generation > physical_counter(&row.refresh_generation)?
        {
            return self.reject(TransactionErrorKind::InvalidState);
        }
        let obligation = self.kernel.register_obligation()?;
        // Ledger insert is prepared only by an authenticated S3 refresh plan.
        if let Some(used) = change.refresh_use() {
            let ledger_id = IdentityId::generate()
                .map_err(|_| TransactionError::new(TransactionErrorKind::StorageUnavailable))?
                .as_str()
                .to_owned();
            let session = used.session_id.as_str().to_owned();
            let generation = physical_counter(&used.generation)?;
            let hash = hex32(&used.token_hash);
            let key_version = physical_counter(&used.hash_key_version)?;
            let key = hex32(&used.request_key_digest);
            let payload = hex32(&used.request_payload_digest);
            if key != hex32(&request_key_digest)
                || payload != hex32(&request_payload_digest)
                || session != id
            {
                return self.reject(TransactionErrorKind::InvalidRequest);
            }
            let result_generation = physical_counter(&used.result_generation)?;
            let used_at = used.used_at.to_rfc3339();
            let expires = used.expires_at.to_rfc3339();
            let scope = locked.row.scope_kind.clone();
            let tenant = locked.row.tenant_id.clone();
            let owner = locked.row.global_owner_id.clone();
            self.kernel.run(move|conn|Box::pin(async move{
                sqlx::query("INSERT INTO dev10_identity.session_refresh_use(id,version,created_at,updated_at,session_id,scope_kind,tenant_id,global_owner_id,generation,token_hash,hash_key_version,request_key_digest,request_payload_digest,result_generation,used_at,expires_at) VALUES($1,1,$2::text::timestamptz,$2::text::timestamptz,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$2::text::timestamptz,$13::text::timestamptz)")
                    .bind(ledger_id).bind(used_at).bind(session).bind(scope).bind(tenant).bind(owner).bind(generation).bind(hash).bind(key_version).bind(key).bind(payload).bind(result_generation).bind(expires).execute(conn).await?; Ok(())
            })).await?;
        } else if operation == SessionOperation::Refresh {
            return self.reject(TransactionErrorKind::InvalidState);
        }
        let write_id = id.clone();
        let affected=self.kernel.run(move|conn|Box::pin(async move{
            sqlx::query("UPDATE dev10_identity.session s SET version=n.version,updated_at=n.updated_at,session_epoch=n.session_epoch,expires_at=n.expires_at,state=n.state,last_activity_at=n.last_activity_at,tenant_id=n.tenant_id,scope_kind=n.scope_kind,global_owner_id=n.global_owner_id,purpose=n.purpose,authority_class=n.authority_class,inactivity_seconds=n.inactivity_seconds,access_token_hash=n.access_token_hash,refresh_token_hash=n.refresh_token_hash,credential_hash_key_version=n.credential_hash_key_version,refresh_generation=n.refresh_generation FROM jsonb_populate_record(NULL::dev10_identity.session,$1::text::jsonb) n WHERE s.id=$2 AND s.version=$3")
                .bind(json).bind(write_id).bind(expected).execute(conn).await.map(|v|v.rows_affected())
        })).await?;
        if affected != 1 {
            return self.reject(TransactionErrorKind::InvalidState);
        }
        let completion = self
            .append_session_receipt(
                row,
                operation,
                request_key_digest,
                request_payload_digest,
                subject.context_id(),
                guard,
            )
            .await?;
        if subject
            .ensure_ingress(ingress, self.db_utc().await?.value())
            .is_err()
        {
            return self.reject(TransactionErrorKind::AuthorityUnavailable);
        }
        self.kernel.resolve_obligation(obligation)?;
        Ok(completion)
    }
}

#[cfg(all(
    test,
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
mod native_tests {
    use super::*;
    use crate::{
        identity::audience::isolated::{FixtureAuthority, FixtureProbe, FixtureProfile},
        postgres::{ConnectionParameters, PrimaryTarget, TlsPolicy},
        secret_resolver::SecretResolver,
    };
    async fn connect_native() -> PostgresConnection {
        let mut resolver = SecretResolver::open(
            std::path::Path::new("/run/dev10-secrets"),
            "1".parse().unwrap(),
        )
        .unwrap();
        let secret = resolver
            .resolve(
                &SecretRef::parse("file:///database?version=1").unwrap(),
                &"1".parse().unwrap(),
            )
            .unwrap();
        let target = PrimaryTarget::new("dev10-s4-db", 5432, "postgres").unwrap();
        let tls = TlsPolicy::verify_full(&std::fs::read("/ca.crt").unwrap()).unwrap();
        PostgresConnection::connect(
            ConnectionParameters::from_resolved(&secret, &target, &tls).unwrap(),
        )
        .await
        .unwrap()
    }
    #[tokio::test(flavor = "current_thread")]
    #[ignore = "requires DEV10 isolated real PostgreSQL driver"]
    async fn bootstrap_commit_and_current_output_real_pg() {
        let authority = FixtureAuthority::new(FixtureProfile::IndependentBootstrapA).unwrap();
        let early = authority.verify_case(FixtureProbe::Valid).unwrap();
        let bound = authority
            .bind_bootstrap(authority.reserve_bootstrap(early).unwrap())
            .unwrap();
        let ingress = authority.ingress().unwrap();
        let mut resolver = SecretResolver::open(
            std::path::Path::new("/run/dev10-secrets"),
            "1".parse().unwrap(),
        )
        .unwrap();
        let service = super::super::session::PreparedSessionMac::prepare(
            CookiePreflight::from_ingress(&ingress).unwrap(),
            &mut resolver,
        )
        .unwrap();
        let mut uow = IdentityUnitOfWork::begin_isolated(
            connect_native().await,
            Instant::now() + std::time::Duration::from_secs(20),
        )
        .await
        .unwrap();
        let (resolved, sources) = uow.resolve_bootstrap(&bound).await.unwrap();
        let config = uow.cookie_configuration(&sources, &ingress).unwrap();
        let clock = uow.db_utc().await.unwrap();
        let (change, pending) = super::super::session::plan_bootstrap_establish(
            &uow, &resolved, &bound, &sources, &clock, &ingress, &service, &config,
        )
        .unwrap();
        let completion = uow
            .write_bootstrap_session(
                change, &bound, &sources, &ingress, [11; 32], [12; 32], &service, &config,
            )
            .await
            .unwrap();
        let receipt = uow
            .commit_current(
                completion,
                bound.subject(),
                &ingress,
                Some(&bound),
                &service,
            )
            .await
            .unwrap();
        assert_eq!(
            receipt.commit_status(),
            crate::postgres::unit_of_work::CommitStatus::Confirmed
        );
        let mut output = IdentityUnitOfWork::begin_isolated(
            connect_native().await,
            Instant::now() + std::time::Duration::from_secs(20),
        )
        .await
        .unwrap();
        let sources = output.lock_identity_sources(bound.subject()).await.unwrap();
        let locked = output
            .lock_session(receipt.session_id())
            .await
            .unwrap()
            .unwrap();
        let clock = output.db_utc().await.unwrap();
        let config = output.cookie_configuration(&sources, &ingress).unwrap();
        let headers = pending
            .release(
                &receipt, &output, &sources, &locked, &clock, &ingress, &service, &config,
            )
            .unwrap();
        let mut delivered = 0;
        let mut access_wire = String::new();
        headers.deliver(|access, refresh| {
            assert!(access.starts_with("__Host-dev10-access="));
            assert!(refresh.starts_with("__Host-dev10-refresh="));
            assert!(access.contains("HttpOnly"));
            assert!(refresh.contains("SameSite=Strict"));
            access_wire = access
                .split(';')
                .next()
                .unwrap()
                .split_once('=')
                .unwrap()
                .1
                .to_owned();
            delivered += 1;
        });
        assert_eq!(delivered, 1);
        let frame = super::super::session::PrivateCookieFrame::decode(
            &access_wire,
            super::super::session::CookiePurpose::Access,
        )
        .unwrap();
        let context = crate::command_dispatch::identity_session::SessionGateway::unavailable()
            .authenticate_current(
                &output,
                &sources,
                &locked,
                &clock,
                std::sync::Arc::new(ingress),
                &frame,
                &service,
                &config,
            )
            .unwrap();
        context.check_same_uow(&output, &clock).unwrap();
        assert_ne!(context.actor_id(), "fixture-actor-a");
        assert_eq!(context.purpose(), SessionPurpose::BootstrapRestricted);
        use crate::command_dispatch::{
            dispatcher::{DispatchErrorCode, DispatchRequest, Dispatcher},
            execution,
            registry::{
                CommandId, CommandKey, ContractManifest, ContractVersion, RegistryCandidate,
            },
        };
        let registry =
            RegistryCandidate::build(execution::fixture_registrations(false, false).unwrap())
                .unwrap()
                .into_snapshot("1".parse().unwrap());
        let dispatcher = Dispatcher::from_snapshot(std::sync::Arc::new(registry));
        let request=DispatchRequest::new(CommandKey::new(ContractManifest::V2,CommandId::parse_selector("dev09.fixture.echo.v1".to_owned()).unwrap(),ContractVersion::parse_selector("1").unwrap()),serde_json::to_vec(&serde_json::json!({"request_id":"dev10-session-negative","scope_id":context.scope_id(),"input":{"text":"synthetic"}})).unwrap());
        let denied = dispatcher
            .dispatch_session(request, context)
            .await
            .err()
            .expect("Session authentication cannot create action authority");
        assert_eq!(denied.code(), DispatchErrorCode::TemporarilyUnavailable);
        assert_eq!(denied.trace().handler_calls(), 0);
        output.rollback().await.unwrap();
        let mut duplicate = IdentityUnitOfWork::begin_isolated(
            connect_native().await,
            Instant::now() + std::time::Duration::from_secs(20),
        )
        .await
        .unwrap();
        assert!(duplicate.resolve_bootstrap(&bound).await.is_err());
        duplicate.rollback().await.unwrap();
        println!("DEV10_REAL_BOOTSTRAP_CONFIRMED_CURRENT_OUTPUT_ONCE_ONLY");
    }
    #[tokio::test(flavor = "current_thread")]
    #[ignore = "requires DEV10 isolated real PostgreSQL audit fault driver"]
    async fn bootstrap_audit_failure_rolls_back_real_pg() {
        let authority = FixtureAuthority::new(FixtureProfile::IndependentBootstrapA).unwrap();
        let early = authority.verify_case(FixtureProbe::Valid).unwrap();
        let bound = authority
            .bind_bootstrap(authority.reserve_bootstrap(early).unwrap())
            .unwrap();
        let ingress = authority.ingress().unwrap();
        let mut resolver = SecretResolver::open(
            std::path::Path::new("/run/dev10-secrets"),
            "1".parse().unwrap(),
        )
        .unwrap();
        let service = super::super::session::PreparedSessionMac::prepare(
            CookiePreflight::from_ingress(&ingress).unwrap(),
            &mut resolver,
        )
        .unwrap();
        let mut uow = IdentityUnitOfWork::begin_isolated(
            connect_native().await,
            Instant::now() + std::time::Duration::from_secs(20),
        )
        .await
        .unwrap();
        let (resolved, sources) = uow.resolve_bootstrap(&bound).await.unwrap();
        let config = uow.cookie_configuration(&sources, &ingress).unwrap();
        let clock = uow.db_utc().await.unwrap();
        let (change, pending) = super::super::session::plan_bootstrap_establish(
            &uow, &resolved, &bound, &sources, &clock, &ingress, &service, &config,
        )
        .unwrap();
        let result = uow
            .write_bootstrap_session(
                change, &bound, &sources, &ingress, [11; 32], [12; 32], &service, &config,
            )
            .await;
        let error = result.err().expect("required audit failure must deny");
        assert_eq!(error.kind(), TransactionErrorKind::RequiredAuditUnavailable);
        drop(pending);
        uow.rollback().await.unwrap();
        println!("DEV10_REAL_REQUIRED_AUDIT_FAILURE_ROLLED_BACK_NO_DELIVERY");
    }
    #[tokio::test(flavor = "current_thread")]
    #[ignore = "requires DEV10 isolated real PostgreSQL deferred commit fault driver"]
    async fn bootstrap_commit_rejection_real_pg() {
        let authority = FixtureAuthority::new(FixtureProfile::IndependentBootstrapA).unwrap();
        let early = authority.verify_case(FixtureProbe::Valid).unwrap();
        let bound = authority
            .bind_bootstrap(authority.reserve_bootstrap(early).unwrap())
            .unwrap();
        let ingress = authority.ingress().unwrap();
        let mut resolver = SecretResolver::open(
            std::path::Path::new("/run/dev10-secrets"),
            "1".parse().unwrap(),
        )
        .unwrap();
        let service = super::super::session::PreparedSessionMac::prepare(
            CookiePreflight::from_ingress(&ingress).unwrap(),
            &mut resolver,
        )
        .unwrap();
        let mut uow = IdentityUnitOfWork::begin_isolated(
            connect_native().await,
            Instant::now() + std::time::Duration::from_secs(20),
        )
        .await
        .unwrap();
        let (resolved, sources) = uow.resolve_bootstrap(&bound).await.unwrap();
        let config = uow.cookie_configuration(&sources, &ingress).unwrap();
        let clock = uow.db_utc().await.unwrap();
        let (change, pending) = super::super::session::plan_bootstrap_establish(
            &uow, &resolved, &bound, &sources, &clock, &ingress, &service, &config,
        )
        .unwrap();
        let completion = uow
            .write_bootstrap_session(
                change, &bound, &sources, &ingress, [11; 32], [12; 32], &service, &config,
            )
            .await
            .unwrap();
        drop(pending);
        let error = uow
            .commit_current(
                completion,
                bound.subject(),
                &ingress,
                Some(&bound),
                &service,
            )
            .await
            .err()
            .expect("actual deferred commit must reject");
        assert_eq!(
            error.commit_status(),
            crate::postgres::unit_of_work::CommitStatus::Rejected
        );
        println!("DEV10_REAL_DEFERRED_COMMIT_REJECTED_NO_DELIVERY");
    }
    #[tokio::test(flavor = "current_thread")]
    #[ignore = "requires DEV10 isolated real PostgreSQL driver"]
    async fn bootstrap_revoked_before_commit_real_pg() {
        let authority = FixtureAuthority::new(FixtureProfile::IndependentBootstrapA).unwrap();
        let early = authority.verify_case(FixtureProbe::Valid).unwrap();
        let bound = authority
            .bind_bootstrap(authority.reserve_bootstrap(early).unwrap())
            .unwrap();
        let ingress = authority.ingress().unwrap();
        let mut resolver = SecretResolver::open(
            std::path::Path::new("/run/dev10-secrets"),
            "1".parse().unwrap(),
        )
        .unwrap();
        let service = super::super::session::PreparedSessionMac::prepare(
            CookiePreflight::from_ingress(&ingress).unwrap(),
            &mut resolver,
        )
        .unwrap();
        let mut uow = IdentityUnitOfWork::begin_isolated(
            connect_native().await,
            Instant::now() + std::time::Duration::from_secs(20),
        )
        .await
        .unwrap();
        let (resolved, sources) = uow.resolve_bootstrap(&bound).await.unwrap();
        let config = uow.cookie_configuration(&sources, &ingress).unwrap();
        let clock = uow.db_utc().await.unwrap();
        let (change, pending) = super::super::session::plan_bootstrap_establish(
            &uow, &resolved, &bound, &sources, &clock, &ingress, &service, &config,
        )
        .unwrap();
        let completion = uow
            .write_bootstrap_session(
                change, &bound, &sources, &ingress, [11; 32], [12; 32], &service, &config,
            )
            .await
            .unwrap();
        authority
            .transition(crate::identity::audience::isolated::FixtureChange::Revoke)
            .unwrap();
        drop(pending);
        let error = uow
            .commit_current(
                completion,
                bound.subject(),
                &ingress,
                Some(&bound),
                &service,
            )
            .await
            .err()
            .expect("current revoked proof must deny");
        assert_eq!(
            error.commit_status(),
            crate::postgres::unit_of_work::CommitStatus::NotAttempted
        );
        println!("DEV10_REAL_SOURCE_REVOKED_BEFORE_COMMIT_ROLLED_BACK");
    }
    #[tokio::test(flavor = "current_thread")]
    #[ignore = "requires DEV10 isolated real PostgreSQL driver"]
    async fn bootstrap_registry_dispatch_real_pg() {
        use crate::command_dispatch::{
            dispatcher::DispatchRequest,
            registry::{CommandId, CommandKey, ContractManifest, ContractVersion},
        };
        let authority = FixtureAuthority::new(FixtureProfile::IndependentBootstrapA).unwrap();
        let bound = authority
            .bind_bootstrap(
                authority
                    .reserve_bootstrap(authority.verify_case(FixtureProbe::Valid).unwrap())
                    .unwrap(),
            )
            .unwrap();
        let ingress = authority.ingress().unwrap();
        let resolver = SecretResolver::open(
            std::path::Path::new("/run/dev10-secrets"),
            "1".parse().unwrap(),
        )
        .unwrap();
        let request = DispatchRequest::new(
            CommandKey::new(
                ContractManifest::V2,
                CommandId::parse_selector("dev10.fixture.bootstrap.consume.v1".to_owned()).unwrap(),
                ContractVersion::parse_selector("1").unwrap(),
            ),
            br#"{"request_id":"native-dev10","idempotency_key":"synthetic-bootstrap-once"}"#
                .to_vec(),
        );
        let harness = isolated::SessionHarness::new().unwrap();
        let response = harness
            .dispatch_bootstrap(
                request,
                bound,
                ingress,
                connect_native().await,
                connect_native().await,
                resolver,
                Instant::now() + std::time::Duration::from_secs(20),
            )
            .await
            .unwrap();
        assert_eq!(
            response.response().commit_knowledge(),
            crate::postgres::unit_of_work::CommitStatus::Confirmed
        );
        assert_eq!(response.response().trace().handler_calls(), 1);
        assert!(
            response
                .response()
                .trace()
                .stages()
                .any(|s| s == crate::command_dispatch::dispatcher::DispatchStage::OutputChecked)
        );
        let value: serde_json::Value = serde_json::from_slice(response.response().wire()).unwrap();
        assert_eq!(value["request_id"], "native-dev10");
        assert_eq!(value["result"]["version"], 1);
        let mut count = 0;
        response.deliver(|a, r| {
            assert!(a.starts_with("__Host-dev10-access="));
            assert!(r.starts_with("__Host-dev10-refresh="));
            count += 1;
        });
        assert_eq!(count, 1);
        println!("DEV10_REAL_BOOTSTRAP_SAME_REGISTRY_DISPATCHER_SCHEMA_POLICY_COMMIT_OUTPUT");
    }
    #[tokio::test(flavor = "current_thread")]
    #[ignore = "requires DEV10 isolated real PostgreSQL driver"]
    async fn application_registry_dispatch_real_pg() {
        use crate::command_dispatch::{
            dispatcher::DispatchRequest,
            registry::{CommandId, CommandKey, ContractManifest, ContractVersion},
        };
        let authority = FixtureAuthority::new(FixtureProfile::ApplicationTenantA).unwrap();
        let subject = authority.verify_case(FixtureProbe::Valid).unwrap();
        let ingress = authority.ingress().unwrap();
        let resolver = SecretResolver::open(
            std::path::Path::new("/run/dev10-secrets"),
            "1".parse().unwrap(),
        )
        .unwrap();
        let request = DispatchRequest::new(
            CommandKey::new(
                ContractManifest::V2,
                CommandId::parse_selector("dev10.fixture.session.establish.v1".to_owned()).unwrap(),
                ContractVersion::parse_selector("1").unwrap(),
            ),
            br#"{"request_id":"native-dev10","idempotency_key":"synthetic-bootstrap-once"}"#
                .to_vec(),
        );
        let harness = isolated::SessionHarness::new().unwrap();
        let response = harness
            .dispatch_application(
                request,
                subject,
                ingress,
                connect_native().await,
                connect_native().await,
                resolver,
                Instant::now() + std::time::Duration::from_secs(20),
            )
            .await
            .unwrap();
        assert_eq!(
            response.response().commit_knowledge(),
            crate::postgres::unit_of_work::CommitStatus::Confirmed
        );
        assert_eq!(response.response().trace().handler_calls(), 1);
        assert!(
            response
                .response()
                .trace()
                .stages()
                .any(|s| s == crate::command_dispatch::dispatcher::DispatchStage::OutputChecked)
        );
        let value: serde_json::Value = serde_json::from_slice(response.response().wire()).unwrap();
        assert_eq!(value["request_id"], "native-dev10");
        assert_eq!(value["result"]["version"], 1);
        let mut count = 0;
        response.deliver(|a, r| {
            assert!(a.starts_with("__Host-dev10-access="));
            assert!(r.starts_with("__Host-dev10-refresh="));
            count += 1;
        });
        assert_eq!(count, 1);
        println!(
            "DEV10_REAL_MEMBER_ESTABLISH_SAME_REGISTRY_DISPATCHER_SCHEMA_POLICY_COMMIT_OUTPUT"
        );
    }
    async fn open_session_native(
        subject: &ServerVerifiedSubject,
        ingress: &TrustedSessionIngress,
        id: &str,
    ) -> (
        IdentityUnitOfWork,
        CurrentSources,
        LockedSessionRows,
        DbUtc,
        CookieConfiguration,
    ) {
        let mut uow = IdentityUnitOfWork::begin_isolated(
            connect_native().await,
            Instant::now() + std::time::Duration::from_secs(20),
        )
        .await
        .unwrap();
        let sources = uow.lock_identity_sources(subject).await.unwrap();
        let locked = uow.lock_session(id).await.unwrap().unwrap();
        let clock = uow.db_utc().await.unwrap();
        let config = uow.cookie_configuration(&sources, ingress).unwrap();
        (uow, sources, locked, clock, config)
    }
    async fn deliver_native(
        pending: super::super::session::PendingCookieDelivery,
        receipt: &SessionCommitReceipt,
        subject: &ServerVerifiedSubject,
        ingress: &TrustedSessionIngress,
        service: &super::super::session::PreparedSessionMac<'_>,
    ) -> (String, String) {
        let (uow, sources, locked, clock, config) =
            open_session_native(subject, ingress, receipt.session_id()).await;
        let headers = pending
            .release(
                receipt, &uow, &sources, &locked, &clock, ingress, service, &config,
            )
            .unwrap();
        let mut access = String::new();
        let mut refresh = String::new();
        headers.deliver(|a, r| {
            access = a
                .split(';')
                .next()
                .unwrap()
                .split_once('=')
                .unwrap()
                .1
                .to_owned();
            refresh = r
                .split(';')
                .next()
                .unwrap()
                .split_once('=')
                .unwrap()
                .1
                .to_owned();
        });
        uow.rollback().await.unwrap();
        (access, refresh)
    }
    #[tokio::test(flavor = "current_thread")]
    #[ignore = "requires DEV10 isolated real PostgreSQL driver"]
    async fn application_refresh_replay_changed_reuse_real_pg() {
        use super::super::session::{
            CookiePurpose, PreparedSessionMac, PrivateCookieFrame, RefreshReuseDisposition,
            authenticate_access, plan_consumed_refresh, plan_isolated_application_establish,
            plan_refresh,
        };
        let authority = FixtureAuthority::new(FixtureProfile::ApplicationTenantA).unwrap();
        let subject = authority.verify_case(FixtureProbe::Valid).unwrap();
        let ingress = authority.ingress().unwrap();
        let mut resolver = SecretResolver::open(
            std::path::Path::new("/run/dev10-secrets"),
            "1".parse().unwrap(),
        )
        .unwrap();
        let service = PreparedSessionMac::prepare(
            CookiePreflight::from_ingress(&ingress).unwrap(),
            &mut resolver,
        )
        .unwrap();
        let mut uow = IdentityUnitOfWork::begin_isolated(
            connect_native().await,
            Instant::now() + std::time::Duration::from_secs(20),
        )
        .await
        .unwrap();
        let (resolved, sources) = uow.resolve_application(&subject).await.unwrap();
        let clock = uow.db_utc().await.unwrap();
        let config = uow.cookie_configuration(&sources, &ingress).unwrap();
        let (change, pending) = plan_isolated_application_establish(
            &uow, &resolved, &subject, &sources, &clock, &ingress, &service, &config,
        )
        .unwrap();
        let original_hard = change.record().hard_expires_at;
        let original_activity = change.record().last_activity_at;
        let completion = uow
            .write_isolated_application_session(
                change, &resolved, &sources, &subject, &ingress, [31; 32], [32; 32], &service,
                &config,
            )
            .await
            .unwrap();
        let established = uow
            .commit_current(completion, &subject, &ingress, None, &service)
            .await
            .unwrap();
        let (old_access, old_refresh) =
            deliver_native(pending, &established, &subject, &ingress, &service).await;
        let old_access = PrivateCookieFrame::decode(&old_access, CookiePurpose::Access).unwrap();
        let old_refresh = PrivateCookieFrame::decode(&old_refresh, CookiePurpose::Refresh).unwrap();
        let (mut uow, sources, locked, clock, config) =
            open_session_native(&subject, &ingress, established.session_id()).await;
        let (change, pending) = plan_refresh(
            &uow,
            &sources,
            &locked,
            &clock,
            &ingress,
            &old_refresh,
            &service,
            &config,
            [41; 32],
            [42; 32],
        )
        .unwrap();
        assert_eq!(change.record().hard_expires_at, original_hard);
        assert_eq!(change.record().last_activity_at, original_activity);
        let completion = uow
            .write_session_update(
                change, &sources, &subject, &ingress, [41; 32], [42; 32], &service, &config,
            )
            .await
            .unwrap();
        let refreshed = uow
            .commit_current(completion, &subject, &ingress, None, &service)
            .await
            .unwrap();
        let (new_access, _) =
            deliver_native(pending, &refreshed, &subject, &ingress, &service).await;
        let new_access = PrivateCookieFrame::decode(&new_access, CookiePurpose::Access).unwrap();
        let (mut uow, sources, locked, clock, config) =
            open_session_native(&subject, &ingress, established.session_id()).await;
        assert!(
            authenticate_access(
                &uow,
                &sources,
                &locked,
                &clock,
                &ingress,
                &old_access,
                &service,
                &config
            )
            .is_err()
        );
        assert!(
            authenticate_access(
                &uow,
                &sources,
                &locked,
                &clock,
                &ingress,
                &new_access,
                &service,
                &config
            )
            .is_ok()
        );
        let history = uow
            .lock_refresh_use(&sources, &locked, old_refresh.generation())
            .await
            .unwrap()
            .unwrap();
        let clock = uow.db_utc().await.unwrap();
        let marker = match plan_consumed_refresh(
            &uow,
            &sources,
            &locked,
            &history,
            &clock,
            &ingress,
            &old_refresh,
            &service,
            &config,
            [41; 32],
            [42; 32],
        )
        .unwrap()
        {
            RefreshReuseDisposition::Replay(marker) => marker,
            _ => panic!("exact saved request must replay"),
        };
        let saved = uow
            .saved_refresh_result(marker, &history, &sources)
            .await
            .unwrap();
        assert_eq!(saved.receipt_id(), refreshed.receipt_id());
        assert_eq!(saved.session_id(), refreshed.session_id());
        assert_eq!(saved.session_version(), 2);
        assert_eq!(saved.generation(), 2);
        uow.rollback().await.unwrap();
        let (mut uow, sources, locked, clock, config) =
            open_session_native(&subject, &ingress, established.session_id()).await;
        let history = uow
            .lock_refresh_use(&sources, &locked, old_refresh.generation())
            .await
            .unwrap()
            .unwrap();
        let clock = uow.db_utc().await.unwrap();
        let change = match plan_consumed_refresh(
            &uow,
            &sources,
            &locked,
            &history,
            &clock,
            &ingress,
            &old_refresh,
            &service,
            &config,
            [43; 32],
            [42; 32],
        )
        .unwrap()
        {
            RefreshReuseDisposition::Revoke(change) => change,
            _ => panic!("authenticated changed reuse must revoke"),
        };
        let completion = uow
            .write_session_update(
                change, &sources, &subject, &ingress, [43; 32], [42; 32], &service, &config,
            )
            .await
            .unwrap();
        let revoked = uow
            .commit_current(completion, &subject, &ingress, None, &service)
            .await
            .unwrap();
        assert_eq!(revoked.session_version(), 3);
        let (uow, sources, locked, clock, config) =
            open_session_native(&subject, &ingress, established.session_id()).await;
        assert_eq!(locked.row.state, "REVOKED");
        assert_eq!(locked.row.refresh_generation, 2);
        assert_eq!(locked.row.session_epoch, 2);
        assert_eq!(locked.row.hard_expires_at, original_hard);
        assert_eq!(locked.row.last_activity_at, original_activity);
        assert!(
            authenticate_access(
                &uow,
                &sources,
                &locked,
                &clock,
                &ingress,
                &new_access,
                &service,
                &config
            )
            .is_err()
        );
        uow.rollback().await.unwrap();
        println!(
            "DEV10_REAL_MEMBER_REFRESH_ROTATION_SAFE_ORIGINAL_REPLAY_CHANGED_REUSE_REVOCATION"
        );
    }
    #[tokio::test(flavor = "current_thread")]
    #[ignore = "requires DEV10 isolated real PostgreSQL driver"]
    async fn facade_untrusted_fields_and_cross_profile_refuse_before_handler_real_pg() {
        use crate::command_dispatch::{
            dispatcher::{DispatchErrorCode, DispatchRequest},
            registry::{CommandId, CommandKey, ContractManifest, ContractVersion},
        };
        let harness = isolated::SessionHarness::new().unwrap();
        let authority = FixtureAuthority::new(FixtureProfile::IndependentBootstrapA).unwrap();
        let invalid = [
            br#"{"request_id":"deny","idempotency_key":"key","identity_id":"victim"}"#.as_slice(),
            br#"{"request_id":"deny","idempotency_key":"key","scope_id":"victim"}"#.as_slice(),
            br#"{"request_id":"deny","idempotency_key":"key","audience":"foreign"}"#.as_slice(),
            br#"{"request_id":"deny","idempotency_key":"key","trusted":true}"#.as_slice(),
            br#"{"request_id":"deny","idempotency_key":"key","authority_class":"PRIVILEGED"}"#
                .as_slice(),
            br#"{"request_id":"deny","idempotency_key":"first","idempotency_key":"second"}"#
                .as_slice(),
            br#"{"request_id":"deny","idempotency_key":""}"#.as_slice(),
        ];
        for wire in invalid {
            let bound = authority
                .bind_bootstrap(
                    authority
                        .reserve_bootstrap(authority.verify_case(FixtureProbe::Valid).unwrap())
                        .unwrap(),
                )
                .unwrap();
            let ingress = authority.ingress().unwrap();
            let resolver = SecretResolver::open(
                std::path::Path::new("/run/dev10-secrets"),
                "1".parse().unwrap(),
            )
            .unwrap();
            let key = CommandKey::new(
                ContractManifest::V2,
                CommandId::parse_selector("dev10.fixture.bootstrap.consume.v1".to_owned()).unwrap(),
                ContractVersion::parse_selector("1").unwrap(),
            );
            let result = harness
                .dispatch_bootstrap(
                    DispatchRequest::new(key, wire.to_vec()),
                    bound,
                    ingress,
                    connect_native().await,
                    connect_native().await,
                    resolver,
                    Instant::now() + std::time::Duration::from_secs(20),
                )
                .await;
            let error = result
                .err()
                .expect("untrusted authority fields or duplicate JSON must deny");
            assert_eq!(error.code(), DispatchErrorCode::InvalidRequest);
            assert_eq!(error.trace().handler_calls(), 0);
            assert_eq!(
                error.commit_knowledge(),
                crate::postgres::unit_of_work::CommitStatus::NotAttempted
            );
        }
        for (child, version) in [
            ("CR-02", "1"),
            ("dev10.fixture.bootstrap.consume.v1", "2"),
            ("dev10.fixture.session.establish.v1", "1"),
        ] {
            let bound = authority
                .bind_bootstrap(
                    authority
                        .reserve_bootstrap(authority.verify_case(FixtureProbe::Valid).unwrap())
                        .unwrap(),
                )
                .unwrap();
            let ingress = authority.ingress().unwrap();
            let resolver = SecretResolver::open(
                std::path::Path::new("/run/dev10-secrets"),
                "1".parse().unwrap(),
            )
            .unwrap();
            let key = CommandKey::new(
                ContractManifest::V2,
                CommandId::parse_selector(child.to_owned()).unwrap(),
                ContractVersion::parse_selector(version).unwrap(),
            );
            let result = harness
                .dispatch_bootstrap(
                    DispatchRequest::new(
                        key,
                        br#"{"request_id":"deny","idempotency_key":"key"}"#.to_vec(),
                    ),
                    bound,
                    ingress,
                    connect_native().await,
                    connect_native().await,
                    resolver,
                    Instant::now() + std::time::Duration::from_secs(20),
                )
                .await;
            let error = result
                .err()
                .expect("foreign descriptor/version/profile must deny");
            assert_eq!(error.trace().handler_calls(), 0);
            assert_eq!(
                error.commit_knowledge(),
                crate::postgres::unit_of_work::CommitStatus::NotAttempted
            );
        }
        assert!(
            crate::command_dispatch::identity_session::SessionGateway::unavailable()
                .require_current_source()
                .is_err()
        );
        println!(
            "DEV10_REAL_CLOSED_FIELDS_DUPLICATES_FOREIGN_DESCRIPTOR_VERSION_PROFILE_DENIED_BEFORE_HANDLER"
        );
    }
    #[tokio::test(flavor = "current_thread")]
    #[ignore = "requires DEV10 isolated real PostgreSQL identity epoch trigger driver"]
    async fn application_identity_epoch_changed_before_commit_real_pg() {
        use super::super::session::{
            CookiePurpose, PreparedSessionMac, PrivateCookieFrame, RefreshReuseDisposition,
            authenticate_access, plan_consumed_refresh, plan_isolated_application_establish,
            plan_refresh,
        };
        let authority = FixtureAuthority::new(FixtureProfile::ApplicationTenantA).unwrap();
        let subject = authority.verify_case(FixtureProbe::Valid).unwrap();
        let ingress = authority.ingress().unwrap();
        let mut resolver = SecretResolver::open(
            std::path::Path::new("/run/dev10-secrets"),
            "1".parse().unwrap(),
        )
        .unwrap();
        let service = PreparedSessionMac::prepare(
            CookiePreflight::from_ingress(&ingress).unwrap(),
            &mut resolver,
        )
        .unwrap();
        let mut uow = IdentityUnitOfWork::begin_isolated(
            connect_native().await,
            Instant::now() + std::time::Duration::from_secs(20),
        )
        .await
        .unwrap();
        let (resolved, sources) = uow.resolve_application(&subject).await.unwrap();
        let clock = uow.db_utc().await.unwrap();
        let config = uow.cookie_configuration(&sources, &ingress).unwrap();
        let (change, pending) = plan_isolated_application_establish(
            &uow, &resolved, &subject, &sources, &clock, &ingress, &service, &config,
        )
        .unwrap();
        let original_hard = change.record().hard_expires_at;
        let original_activity = change.record().last_activity_at;
        let completion = uow
            .write_isolated_application_session(
                change, &resolved, &sources, &subject, &ingress, [31; 32], [32; 32], &service,
                &config,
            )
            .await
            .unwrap();
        drop(pending);
        assert!(uow.identity_obligations.is_empty());
        let epoch = uow
            .kernel
            .run(|conn| {
                Box::pin(async move {
                    sqlx::query_scalar::<_, i64>(
                        "SELECT identity_epoch FROM dev10_identity.internal_identity",
                    )
                    .fetch_one(conn)
                    .await
                })
            })
            .await
            .unwrap();
        assert_eq!(epoch, 2);
        let error = uow
            .commit_current(completion, &subject, &ingress, None, &service)
            .await
            .err()
            .expect("actual current identity epoch must fence old Session");
        assert_eq!(
            error.commit_status(),
            crate::postgres::unit_of_work::CommitStatus::NotAttempted
        );
        println!("DEV10_REAL_IDENTITY_EPOCH_CHANGED_BEFORE_COMMIT_ALL_ROWS_ROLLED_BACK");
    }
    #[tokio::test(flavor = "current_thread")]
    #[ignore = "requires DEV10 isolated real PostgreSQL driver"]
    async fn application_revoke_same_dispatcher_real_pg() {
        use crate::command_dispatch::{
            dispatcher::DispatchRequest,
            registry::{CommandId, CommandKey, ContractManifest, ContractVersion},
        };
        let request = |child: &str, key: &str| {
            DispatchRequest::new(
                CommandKey::new(
                    ContractManifest::V2,
                    CommandId::parse_selector(child.to_owned()).unwrap(),
                    ContractVersion::parse_selector("1").unwrap(),
                ),
                serde_json::to_vec(
                    &serde_json::json!({"request_id":"native-revoke","idempotency_key":key}),
                )
                .unwrap(),
            )
        };
        let authority = FixtureAuthority::new(FixtureProfile::ApplicationTenantA).unwrap();
        let resolver = || {
            SecretResolver::open(
                std::path::Path::new("/run/dev10-secrets"),
                "1".parse().unwrap(),
            )
            .unwrap()
        };
        let harness = isolated::SessionHarness::new().unwrap();
        let response = harness
            .dispatch_application(
                request("dev10.fixture.session.establish.v1", "establish"),
                authority.verify_case(FixtureProbe::Valid).unwrap(),
                authority.ingress().unwrap(),
                connect_native().await,
                connect_native().await,
                resolver(),
                Instant::now() + std::time::Duration::from_secs(20),
            )
            .await
            .unwrap();
        let mut access = String::new();
        let mut refresh = String::new();
        response.deliver(|a, r| {
            access = a
                .split(';')
                .next()
                .unwrap()
                .split_once('=')
                .unwrap()
                .1
                .to_owned();
            refresh = r
                .split(';')
                .next()
                .unwrap()
                .split_once('=')
                .unwrap()
                .1
                .to_owned();
        });
        let denied = harness
            .dispatch_revoke(
                request("dev10.fixture.session.revoke.v1", "wrong-purpose"),
                authority.verify_case(FixtureProbe::Valid).unwrap(),
                authority.ingress().unwrap(),
                "__Host-dev10-access",
                &refresh,
                connect_native().await,
                resolver(),
                Instant::now() + std::time::Duration::from_secs(20),
            )
            .await
            .err()
            .expect("refresh secret cannot authenticate access purpose");
        assert_eq!(denied.trace().handler_calls(), 0);
        assert_eq!(
            denied.commit_knowledge(),
            crate::postgres::unit_of_work::CommitStatus::NotAttempted
        );
        let response = harness
            .dispatch_revoke(
                request("dev10.fixture.session.revoke.v1", "revoke"),
                authority.verify_case(FixtureProbe::Valid).unwrap(),
                authority.ingress().unwrap(),
                "__Host-dev10-access",
                &access,
                connect_native().await,
                resolver(),
                Instant::now() + std::time::Duration::from_secs(20),
            )
            .await
            .unwrap();
        assert_eq!(
            response.commit_knowledge(),
            crate::postgres::unit_of_work::CommitStatus::Confirmed
        );
        assert_eq!(response.trace().handler_calls(), 1);
        let value: serde_json::Value = serde_json::from_slice(response.wire()).unwrap();
        assert_eq!(value["result"]["version"], 2);
        let again = harness
            .dispatch_revoke(
                request("dev10.fixture.session.revoke.v1", "again"),
                authority.verify_case(FixtureProbe::Valid).unwrap(),
                authority.ingress().unwrap(),
                "__Host-dev10-access",
                &access,
                connect_native().await,
                resolver(),
                Instant::now() + std::time::Duration::from_secs(20),
            )
            .await
            .err()
            .expect("revoked Session must not admit another handler");
        assert_eq!(again.trace().handler_calls(), 0);
        println!("DEV10_REAL_MEMBER_REVOKE_SAME_DISPATCHER_PURPOSE_MAC_AND_REVOKED_COOKIE_DENIED");
    }
    #[tokio::test(flavor = "current_thread")]
    #[ignore = "requires DEV10 isolated real PostgreSQL driver"]
    async fn application_refresh_same_dispatcher_real_pg() {
        use crate::command_dispatch::{
            dispatcher::DispatchRequest,
            registry::{CommandId, CommandKey, ContractManifest, ContractVersion},
        };
        use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
        let request = |child: &str, key: &str| {
            DispatchRequest::new(CommandKey::new(ContractManifest::V2,CommandId::parse_selector(child.to_owned()).unwrap(),ContractVersion::parse_selector("1").unwrap()),serde_json::to_vec(&serde_json::json!({"request_id":"native-shared-refresh","idempotency_key":key})).unwrap())
        };
        let authority = FixtureAuthority::new(FixtureProfile::ApplicationTenantA).unwrap();
        let resolver = || {
            SecretResolver::open(
                std::path::Path::new("/run/dev10-secrets"),
                "1".parse().unwrap(),
            )
            .unwrap()
        };
        let harness = isolated::SessionHarness::new().unwrap();
        let response = harness
            .dispatch_application(
                request("dev10.fixture.session.establish.v1", "establish"),
                authority.verify_case(FixtureProbe::Valid).unwrap(),
                authority.ingress().unwrap(),
                connect_native().await,
                connect_native().await,
                resolver(),
                Instant::now() + std::time::Duration::from_secs(20),
            )
            .await
            .unwrap();
        let mut access = String::new();
        let mut refresh = String::new();
        response.deliver(|a, r| {
            access = a
                .split(';')
                .next()
                .unwrap()
                .split_once('=')
                .unwrap()
                .1
                .to_owned();
            refresh = r
                .split(';')
                .next()
                .unwrap()
                .split_once('=')
                .unwrap()
                .1
                .to_owned();
        });
        let denied = harness
            .dispatch_refresh(
                request("dev10.fixture.session.refresh.v1", "wrong-purpose"),
                authority.verify_case(FixtureProbe::Valid).unwrap(),
                authority.ingress().unwrap(),
                "__Host-dev10-refresh",
                &access,
                connect_native().await,
                connect_native().await,
                resolver(),
                Instant::now() + std::time::Duration::from_secs(20),
            )
            .await
            .err()
            .expect("ACCESS cannot authenticate REFRESH");
        assert_eq!(denied.trace().handler_calls(), 0);
        let rotated = harness
            .dispatch_refresh(
                request("dev10.fixture.session.refresh.v1", "rotate"),
                authority.verify_case(FixtureProbe::Valid).unwrap(),
                authority.ingress().unwrap(),
                "__Host-dev10-refresh",
                &refresh,
                connect_native().await,
                connect_native().await,
                resolver(),
                Instant::now() + std::time::Duration::from_secs(20),
            )
            .await
            .unwrap();
        assert_eq!(
            rotated.response().commit_knowledge(),
            crate::postgres::unit_of_work::CommitStatus::Confirmed
        );
        assert_eq!(rotated.response().trace().handler_calls(), 1);
        let original: serde_json::Value =
            serde_json::from_slice(rotated.response().wire()).unwrap();
        assert_eq!(original["result"]["outcome"], "ROTATED");
        assert_eq!(original["result"]["generation"], 2);
        let mut new_access = String::new();
        let mut delivered = 0;
        assert!(rotated.deliver(|a, _| {
            new_access = a
                .split(';')
                .next()
                .unwrap()
                .split_once('=')
                .unwrap()
                .1
                .to_owned();
            delivered += 1;
        }));
        assert_eq!(delivered, 1);
        let mut forged: serde_json::Value =
            serde_json::from_slice(&URL_SAFE_NO_PAD.decode(&refresh).unwrap()).unwrap();
        let mut secret = forged["secret"].as_str().unwrap().as_bytes().to_vec();
        secret[0] = if secret[0] == b'A' { b'B' } else { b'A' };
        forged["secret"] = serde_json::Value::String(String::from_utf8(secret).unwrap());
        let forged = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&forged).unwrap());
        assert!(
            super::super::session::PrivateCookieFrame::decode(
                &forged,
                super::super::session::CookiePurpose::Refresh
            )
            .is_ok()
        );
        let denied = harness
            .dispatch_refresh(
                request("dev10.fixture.session.refresh.v1", "rotate"),
                authority.verify_case(FixtureProbe::Valid).unwrap(),
                authority.ingress().unwrap(),
                "__Host-dev10-refresh",
                &forged,
                connect_native().await,
                connect_native().await,
                resolver(),
                Instant::now() + std::time::Duration::from_secs(20),
            )
            .await
            .err()
            .expect("guessed consumed secret cannot revoke/replay");
        assert_eq!(denied.trace().handler_calls(), 0);
        let replay = harness
            .dispatch_refresh(
                request("dev10.fixture.session.refresh.v1", "rotate"),
                authority.verify_case(FixtureProbe::Valid).unwrap(),
                authority.ingress().unwrap(),
                "__Host-dev10-refresh",
                &refresh,
                connect_native().await,
                connect_native().await,
                resolver(),
                Instant::now() + std::time::Duration::from_secs(20),
            )
            .await
            .unwrap();
        let saved: serde_json::Value = serde_json::from_slice(replay.response().wire()).unwrap();
        assert_eq!(saved["result"]["outcome"], "REPLAY");
        assert_eq!(
            saved["result"]["receipt_id"],
            original["result"]["receipt_id"]
        );
        assert_eq!(saved["result"]["version"], original["result"]["version"]);
        assert_eq!(
            saved["result"]["generation"],
            original["result"]["generation"]
        );
        assert_eq!(
            replay.response().commit_knowledge(),
            crate::postgres::unit_of_work::CommitStatus::NotAttempted
        );
        let mut leaked = 0;
        assert!(!replay.deliver(|_, _| leaked += 1));
        assert_eq!(leaked, 0);
        let revoked = harness
            .dispatch_refresh(
                request("dev10.fixture.session.refresh.v1", "changed-reuse"),
                authority.verify_case(FixtureProbe::Valid).unwrap(),
                authority.ingress().unwrap(),
                "__Host-dev10-refresh",
                &refresh,
                connect_native().await,
                connect_native().await,
                resolver(),
                Instant::now() + std::time::Duration::from_secs(20),
            )
            .await
            .unwrap();
        let value: serde_json::Value = serde_json::from_slice(revoked.response().wire()).unwrap();
        assert_eq!(value["result"]["outcome"], "REVOKED");
        assert_eq!(value["result"]["version"], 3);
        assert_eq!(value["result"]["generation"], 2);
        assert_eq!(
            revoked.response().commit_knowledge(),
            crate::postgres::unit_of_work::CommitStatus::Confirmed
        );
        assert!(!revoked.deliver(|_, _| leaked += 1));
        assert_eq!(leaked, 0);
        let denied = harness
            .dispatch_revoke(
                request("dev10.fixture.session.revoke.v1", "after-reuse"),
                authority.verify_case(FixtureProbe::Valid).unwrap(),
                authority.ingress().unwrap(),
                "__Host-dev10-access",
                &new_access,
                connect_native().await,
                resolver(),
                Instant::now() + std::time::Duration::from_secs(20),
            )
            .await
            .err()
            .expect("current rotated ACCESS must be revoked");
        assert_eq!(denied.trace().handler_calls(), 0);
        println!("DEV10_REAL_SHARED_DISPATCHER_REFRESH_SAFE_REPLAY_AUTHENTICATED_REUSE_NO_BEARER");
    }
    async fn wait_history_shift_native(phase: u8) {
        let ready = format!("/tmp/dev10-shift-{phase}.ready");
        let go = format!("/tmp/dev10-shift-{phase}.go");
        std::fs::write(ready, b"fixture history adjustment requested").unwrap();
        for _ in 0..400 {
            if std::path::Path::new(&go).exists() {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }
        panic!("native operator history adjustment did not arrive");
    }
    #[tokio::test(flavor = "current_thread")]
    #[ignore = "requires DEV10 isolated real PG phased past-history fixture driver"]
    async fn application_expired_access_refresh_shared_dispatcher_real_pg() {
        use crate::command_dispatch::{
            dispatcher::DispatchRequest,
            registry::{CommandId, CommandKey, ContractManifest, ContractVersion},
        };
        let request = |child: &str, key: &str| {
            DispatchRequest::new(CommandKey::new(ContractManifest::V2,CommandId::parse_selector(child.to_owned()).unwrap(),ContractVersion::parse_selector("1").unwrap()),serde_json::to_vec(&serde_json::json!({"request_id":"native-expired-access","idempotency_key":key})).unwrap())
        };
        let authority = FixtureAuthority::new(FixtureProfile::ApplicationTenantA).unwrap();
        let resolver = || {
            SecretResolver::open(
                std::path::Path::new("/run/dev10-secrets"),
                "1".parse().unwrap(),
            )
            .unwrap()
        };
        let harness = isolated::SessionHarness::new().unwrap();
        let initial = harness
            .dispatch_application(
                request("dev10.fixture.session.establish.v1", "establish"),
                authority.verify_case(FixtureProbe::Valid).unwrap(),
                authority.ingress().unwrap(),
                connect_native().await,
                connect_native().await,
                resolver(),
                Instant::now() + std::time::Duration::from_secs(20),
            )
            .await
            .unwrap();
        let value: serde_json::Value = serde_json::from_slice(initial.response().wire()).unwrap();
        let session_id = value["result"]["session_id"].as_str().unwrap().to_owned();
        let mut access = String::new();
        let mut refresh = String::new();
        initial.deliver(|a, r| {
            access = a
                .split(';')
                .next()
                .unwrap()
                .split_once('=')
                .unwrap()
                .1
                .to_owned();
            refresh = r
                .split(';')
                .next()
                .unwrap()
                .split_once('=')
                .unwrap()
                .1
                .to_owned();
        });
        // No UOW/locks are held during operator-only fixture history setup.
        wait_history_shift_native(1).await;
        let (uow, _, row, clock, _) = open_session_native(
            &authority.verify_case(FixtureProbe::Valid).unwrap(),
            &authority.ingress().unwrap(),
            &session_id,
        )
        .await;
        assert!(row.row.expires_at <= clock.value());
        assert!(row.row.hard_expires_at > clock.value());
        assert!(row.row.last_activity_at + chrono::Duration::seconds(86400) > clock.value());
        uow.rollback().await.unwrap();
        let denied = harness
            .dispatch_revoke(
                request("dev10.fixture.session.revoke.v1", "expired-access-logout"),
                authority.verify_case(FixtureProbe::Valid).unwrap(),
                authority.ingress().unwrap(),
                "__Host-dev10-access",
                &access,
                connect_native().await,
                resolver(),
                Instant::now() + std::time::Duration::from_secs(20),
            )
            .await
            .err()
            .expect("expired ACCESS logout must deny");
        assert_eq!(denied.trace().handler_calls(), 0);
        let rotated = harness
            .dispatch_refresh(
                request("dev10.fixture.session.refresh.v1", "rotate"),
                authority.verify_case(FixtureProbe::Valid).unwrap(),
                authority.ingress().unwrap(),
                "__Host-dev10-refresh",
                &refresh,
                connect_native().await,
                connect_native().await,
                resolver(),
                Instant::now() + std::time::Duration::from_secs(20),
            )
            .await
            .unwrap();
        let original: serde_json::Value =
            serde_json::from_slice(rotated.response().wire()).unwrap();
        assert_eq!(original["result"]["outcome"], "ROTATED");
        assert_eq!(
            rotated.response().commit_knowledge(),
            crate::postgres::unit_of_work::CommitStatus::Confirmed
        );
        // Actual API response is lost before its private delivery sink is called.
        drop(rotated);
        wait_history_shift_native(2).await;
        let replay = harness
            .dispatch_refresh(
                request("dev10.fixture.session.refresh.v1", "rotate"),
                authority.verify_case(FixtureProbe::Valid).unwrap(),
                authority.ingress().unwrap(),
                "__Host-dev10-refresh",
                &refresh,
                connect_native().await,
                connect_native().await,
                resolver(),
                Instant::now() + std::time::Duration::from_secs(20),
            )
            .await
            .unwrap();
        let saved: serde_json::Value = serde_json::from_slice(replay.response().wire()).unwrap();
        assert_eq!(saved["result"]["outcome"], "REPLAY");
        assert_eq!(
            saved["result"]["receipt_id"],
            original["result"]["receipt_id"]
        );
        assert_eq!(saved["result"]["version"], 2);
        assert_eq!(saved["result"]["generation"], 2);
        let mut count = 0;
        assert!(!replay.deliver(|_, _| count += 1));
        assert_eq!(count, 0);
        let revoked = harness
            .dispatch_refresh(
                request("dev10.fixture.session.refresh.v1", "changed-reuse"),
                authority.verify_case(FixtureProbe::Valid).unwrap(),
                authority.ingress().unwrap(),
                "__Host-dev10-refresh",
                &refresh,
                connect_native().await,
                connect_native().await,
                resolver(),
                Instant::now() + std::time::Duration::from_secs(20),
            )
            .await
            .unwrap();
        let result: serde_json::Value = serde_json::from_slice(revoked.response().wire()).unwrap();
        assert_eq!(result["result"]["outcome"], "REVOKED");
        assert_eq!(result["result"]["version"], 3);
        assert_eq!(
            revoked.response().commit_knowledge(),
            crate::postgres::unit_of_work::CommitStatus::Confirmed
        );
        assert!(!revoked.deliver(|_, _| count += 1));
        assert_eq!(count, 0);
        println!(
            "DEV10_REAL_SHARED_EXPIRED_ACCESS_REFRESH_AND_CONSUMED_REUSE_BASIS_LOST_RESPONSE_SECRETLESS"
        );
    }
    /// Requires the isolated driver's TLS PG and mounted resolver custody.
    /// Ignored in ordinary unit runs: no environment-based silent success/skip.
    #[tokio::test(flavor = "current_thread")]
    #[ignore = "requires DEV10 isolated real PostgreSQL driver"]
    async fn application_identity_apply_then_rollback_real_pg() {
        let mut resolver = SecretResolver::open(
            std::path::Path::new("/run/dev10-secrets"),
            "1".parse().unwrap(),
        )
        .unwrap();
        let secret = resolver
            .resolve(
                &SecretRef::parse("file:///database?version=1").unwrap(),
                &"1".parse().unwrap(),
            )
            .unwrap();
        let target = PrimaryTarget::new("dev10-s4-db", 5432, "postgres").unwrap();
        let tls = TlsPolicy::verify_full(&std::fs::read("/ca.crt").unwrap()).unwrap();
        let connection = PostgresConnection::connect(
            ConnectionParameters::from_resolved(&secret, &target, &tls).unwrap(),
        )
        .await
        .unwrap();
        let authority = FixtureAuthority::new(FixtureProfile::ApplicationTenantA).unwrap();
        let subject = authority.verify_case(FixtureProbe::Valid).unwrap();
        let mut uow = IdentityUnitOfWork::begin_isolated(
            connection,
            Instant::now() + std::time::Duration::from_secs(20),
        )
        .await
        .unwrap();
        let result = uow.resolve_application(&subject).await;
        match result {
            Ok((resolved, current)) => {
                assert!(resolved.matches_uow(&uow.binding()));
                assert_eq!(current.identity().unwrap().id(), resolved.identity_id());
                assert_eq!(uow.identity_obligations.len(), 1);
                uow.rollback().await.unwrap();
                println!("DEV10_REAL_IDENTITY_APPLIED_THEN_ROLLED_BACK");
            }
            Err(error) => {
                let _ = uow.rollback().await;
                panic!("fixed identity error: {:?}", error.kind())
            }
        }
    }
}

/// Actual same-UOW consumed-generation lock. Data alone cannot mint this seal.
pub(crate) struct LockedRefreshUse {
    binding: UowBinding,
    record: super::session::SessionRefreshUse,
    session_version: i64,
}
impl LockedRefreshUse {
    pub(crate) fn binding(&self) -> &UowBinding {
        &self.binding
    }
    pub(crate) fn record(&self) -> &super::session::SessionRefreshUse {
        &self.record
    }
    pub(crate) fn session_version(&self) -> i64 {
        self.session_version
    }
}
redacted!(LockedRefreshUse);
fn decode_hex32(value: &str) -> std::result::Result<[u8; 32], ()> {
    if !digest(value) {
        return Err(());
    }
    let mut bytes = [0; 32];
    for (i, slot) in bytes.iter_mut().enumerate() {
        *slot = u8::from_str_radix(&value[2 * i..2 * i + 2], 16).map_err(|_| ())?;
    }
    Ok(bytes)
}
impl IdentityUnitOfWork {
    /// Caller must possess actual locked Session and current identity source;
    /// lookup is still not consumed-token authentication (S3 must verify HMAC).
    pub(crate) async fn lock_refresh_use(
        &mut self,
        sources: &CurrentSources,
        session: &LockedSessionRows,
        generation: &PositiveInteger,
    ) -> Result<Option<LockedRefreshUse>> {
        if !self.matches_binding(sources.binding())
            || !self.matches_binding(session.binding())
            || sources.identity().is_none_or(|v| {
                v.id().as_str() != session.row.subject_id
                    || v.state() != IdentityState::Established
                    || v.epoch().to_pg_i64().ok() != Some(session.row.identity_epoch)
            })
            || session.row.audience != sources.audience().as_str()
        {
            return self.reject(TransactionErrorKind::AuthorityUnavailable);
        }
        let generation = physical_counter(generation)?;
        let id = session.row.id.clone();
        let raw=self.kernel.run(move|conn|Box::pin(async move{
            sqlx::query_scalar::<_,String>("SELECT row_to_json(r)::text FROM dev10_identity.session_refresh_use r WHERE session_id=$1 AND generation=$2 FOR UPDATE")
                .bind(id).bind(generation).fetch_optional(conn).await
        })).await?;
        let Some(raw) = raw else { return Ok(None) };
        let parsed = (|| -> std::result::Result<super::session::SessionRefreshUse, ()> {
            let v: serde_json::Value = serde_json::from_str(&raw).map_err(|_| ())?;
            let text = |key: &str| v.get(key).and_then(serde_json::Value::as_str).ok_or(());
            let number = |key: &str| {
                v.get(key)
                    .and_then(serde_json::Value::as_i64)
                    .ok_or(())
                    .and_then(pg_positive)
            };
            let stamp = |key: &str| {
                DateTime::parse_from_rfc3339(text(key)?)
                    .map(|v| v.with_timezone(&Utc))
                    .map_err(|_| ())
            };
            if text("session_id")? != session.row.id
                || text("scope_kind")? != session.row.scope_kind
                || v.get("tenant_id").and_then(serde_json::Value::as_str)
                    != session.row.tenant_id.as_deref()
                || v.get("global_owner_id").and_then(serde_json::Value::as_str)
                    != session.row.global_owner_id.as_deref()
            {
                return Err(());
            }
            Ok(super::session::SessionRefreshUse {
                session_id: OpaqueId::try_from(text("session_id")?.to_owned()).map_err(|_| ())?,
                generation: number("generation")?,
                token_hash: decode_hex32(text("token_hash")?)?,
                hash_key_version: number("hash_key_version")?,
                request_key_digest: decode_hex32(text("request_key_digest")?)?,
                request_payload_digest: decode_hex32(text("request_payload_digest")?)?,
                result_generation: number("result_generation")?,
                used_at: stamp("used_at")?,
                expires_at: stamp("expires_at")?,
            })
        })();
        let record = match parsed {
            Ok(v) => v,
            Err(_) => return self.reject(TransactionErrorKind::InvalidState),
        };
        if physical_counter(&record.result_generation)? <= generation
            || record.expires_at != session.row.hard_expires_at + chrono::Duration::seconds(604800)
        {
            return self.reject(TransactionErrorKind::InvalidState);
        }
        Ok(Some(LockedRefreshUse {
            binding: self.binding(),
            record,
            session_version: session.row.version,
        }))
    }
}

use super::audience::BoundBootstrapSubject;
struct BootstrapWriteFence {
    context: String,
    admission: String,
    nomination: String,
    identity: String,
    epoch: PositiveInteger,
    final_digest: [u8; 32],
}
redacted!(BootstrapWriteFence);
impl IdentityUnitOfWork {
    async fn lock_named_lane(&mut self, domain: &'static str, selector: &str) -> Result<()> {
        let mut hash = Sha256::new();
        hash.update(b"GENEZIS/DEV10/LOCK/v1\0");
        hash.update((domain.len() as u64).to_be_bytes());
        hash.update(domain.as_bytes());
        hash.update((selector.len() as u64).to_be_bytes());
        hash.update(selector.as_bytes());
        let digest: [u8; 32] = hash.finalize().into();
        let lane = i64::from_be_bytes(digest[..8].try_into().expect("eight"));
        self.kernel
            .run(move |conn| {
                Box::pin(async move {
                    sqlx::query("SELECT pg_advisory_xact_lock($1)")
                        .bind(lane)
                        .execute(conn)
                        .await?;
                    Ok(())
                })
            })
            .await
    }
    /// Final-bound-only bootstrap resolution. Locks absent context/admission
    /// lanes before tuple/identity; nomination follows identity. No early proof.
    pub(crate) async fn resolve_bootstrap(
        &mut self,
        bound: &BoundBootstrapSubject,
    ) -> Result<(ResolvedSubject, CurrentSources)> {
        if self.bootstrap.is_some() || !self.identity_obligations.is_empty() {
            return self.reject(TransactionErrorKind::InvalidState);
        }
        if bound.ensure_current(self.db_utc().await?.value()).is_err() {
            return self.reject(TransactionErrorKind::AuthorityUnavailable);
        }
        self.lock_named_lane("context", bound.subject().context_id())
            .await?;
        self.lock_named_lane("admission", bound.admission_id())
            .await?;
        let context = bound.subject().context_id().to_owned();
        let admission = bound.admission_id().to_owned();
        let used=self.kernel.run(move|conn|Box::pin(async move{
            sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM dev10_identity.bootstrap_consume WHERE context_id=$1 OR admission_id=$2)")
                .bind(context).bind(admission).fetch_one(conn).await
        })).await?;
        if used {
            return self.reject(TransactionErrorKind::InvalidState);
        }
        let current = self.lock_identity_sources(bound.subject()).await?;
        let snapshot = match CurrentIdentitySnapshot::from_bound_bootstrap_sources(
            bound,
            &current,
            self.binding(),
        ) {
            Ok(v) => v,
            Err(_) => return self.reject(TransactionErrorKind::AuthorityUnavailable),
        };
        let plan = match super::principal::plan_bootstrap_binding(bound, &snapshot) {
            Ok(v) => v,
            Err(_) => return self.reject(TransactionErrorKind::InvalidState),
        };
        self.lock_named_lane("nomination", bound.nomination_id())
            .await?;
        if plan
            .recheck_bootstrap(bound, &self.db_utc().await?)
            .is_err()
        {
            return self.reject(TransactionErrorKind::AuthorityUnavailable);
        }
        let result = self.apply_identity_plan(plan, bound.subject()).await?;
        self.bootstrap = Some(BootstrapWriteFence {
            context: bound.subject().context_id().to_owned(),
            admission: bound.admission_id().to_owned(),
            nomination: bound.nomination_id().to_owned(),
            identity: bound.reserved_identity_id().to_owned(),
            epoch: bound.identity_epoch().clone(),
            final_digest: bound.final_receipt_digest(),
        });
        Ok(result)
    }
}

impl IdentityUnitOfWork {
    async fn append_session_receipt(
        &mut self,
        row: &SessionRecord,
        operation: SessionOperation,
        request_key_digest: [u8; 32],
        request_payload_digest: [u8; 32],
        source_context: &str,
        guard: super::session::SessionCommitGuard,
    ) -> Result<SessionCompletion> {
        // Receipts are immutable. UNIQUE(operation, actor_id, key_digest) arbitrates concurrent inserts.
        let claim_actor = row.subject_id.as_str().to_owned();
        let claim_operation = operation.command_id();
        let claim_key = hex32(&request_key_digest);
        let claimed=self.kernel.run(move|conn|Box::pin(async move {
            sqlx::query_scalar::<_,String>("SELECT id FROM dev10_identity.session_receipt WHERE operation=$1 AND actor_id=$2 AND key_digest=$3")
                .bind(claim_operation).bind(claim_actor).bind(claim_key).fetch_optional(conn).await
        })).await?;
        if claimed.is_some() {
            return self.reject(TransactionErrorKind::IdempotencyConflict);
        }
        let receipt = IdentityId::generate()
            .map_err(|_| TransactionError::new(TransactionErrorKind::StorageUnavailable))?
            .as_str()
            .to_owned();
        let audit = IdentityId::generate()
            .map_err(|_| TransactionError::new(TransactionErrorKind::StorageUnavailable))?
            .as_str()
            .to_owned();
        let actor = row.subject_id.as_str().to_owned();
        let version = physical_counter(&row.version)?;
        let generation = physical_counter(&row.refresh_generation)?;
        let epoch = physical_counter(&row.identity_epoch)?;
        let key = hex32(&request_key_digest);
        let payload = hex32(&request_payload_digest);
        let receipt_write = receipt.clone();
        let session_write = row.id.as_str().to_owned();
        let operation_id = operation.command_id();
        let valid=match self.kernel.run(move|conn|Box::pin(async move{
            sqlx::query("INSERT INTO dev10_identity.session_receipt(id,operation,actor_id,session_id,session_version,generation,identity_epoch,key_digest,payload_digest,result,created_at) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,jsonb_build_object('session_id',$4::text,'version',$5::bigint,'generation',$6::bigint),clock_timestamp())")
                .bind(&receipt_write).bind(operation_id).bind(&actor).bind(&session_write).bind(version).bind(generation).bind(epoch).bind(key).bind(payload).execute(&mut *conn).await?;
            sqlx::query("INSERT INTO dev10_identity.session_audit(id,receipt_id,operation,actor_id,session_id,session_version,generation,event_type,created_at) VALUES($1,$2,$3,$4,$5,$6,$7,'dev10.session.mutated.v1',clock_timestamp())")
                .bind(audit).bind(&receipt_write).bind(operation_id).bind(actor).bind(session_write).bind(version).bind(generation).execute(&mut *conn).await?;
            sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM dev10_identity.session_receipt r JOIN dev10_identity.session_audit a ON a.receipt_id=r.id AND a.operation=r.operation AND a.actor_id=r.actor_id AND a.session_id=r.session_id AND a.session_version=r.session_version AND a.generation=r.generation JOIN dev10_identity.session s ON s.id=r.session_id AND s.subject_id=r.actor_id AND s.version=r.session_version AND s.refresh_generation=r.generation AND s.identity_epoch=r.identity_epoch WHERE r.id=$1)").bind(receipt_write).fetch_one(conn).await
        })).await {
            Ok(value)=>value,
            Err(_)=>return self.reject(TransactionErrorKind::RequiredAuditUnavailable),
        };
        if !valid {
            return self.reject(TransactionErrorKind::InvalidState);
        }
        Ok(SessionCompletion {
            binding: self.binding(),
            operation,
            receipt_id: receipt,
            session_id: row.id.as_str().to_owned(),
            session_version: version,
            source_context: source_context.to_owned(),
            final_digest: None,
            guard,
        })
    }
}

impl IdentityUnitOfWork {
    #[cfg(target_os = "linux")]
    pub(crate) async fn write_bootstrap_session(
        &mut self,
        change: VerifiedSessionChange,
        bound: &BoundBootstrapSubject,
        sources: &CurrentSources,
        ingress: &TrustedSessionIngress,
        request_key_digest: [u8; 32],
        request_payload_digest: [u8; 32],
        service: &super::session::PreparedSessionMac<'_>,
        config: &CookieConfiguration,
    ) -> Result<SessionCompletion> {
        let guard = match change.retain_commit_guard(self) {
            Ok(guard) => guard,
            Err(_) => return self.reject(TransactionErrorKind::BindingMismatch),
        };
        let clock = self.db_utc().await?;
        if change
            .revalidate_for_commit(self, sources, &clock, ingress, service, config)
            .is_err()
        {
            return self.reject(TransactionErrorKind::AuthorityUnavailable);
        }
        let row = change.record();
        let Some(fence) = self.bootstrap.take() else {
            return self.reject(TransactionErrorKind::AuthorityUnavailable);
        };
        if !self.matches_binding(change.binding())
            || !self.matches_binding(sources.binding())
            || bound.ensure_current(clock.value()).is_err()
            || bound
                .subject()
                .ensure_ingress(ingress, clock.value())
                .is_err()
            || fence.context != bound.subject().context_id()
            || fence.admission != bound.admission_id()
            || fence.nomination != bound.nomination_id()
            || fence.identity != bound.reserved_identity_id()
            || fence.epoch != *bound.identity_epoch()
            || fence.final_digest != bound.final_receipt_digest()
            || row.subject_id.as_str() != fence.identity
            || row.identity_epoch != fence.epoch
            || row.privacy_epoch != row.identity_epoch
            || row.audience != sources.audience().as_str()
            || sources.identity().is_none_or(|i| {
                i.id().as_str() != fence.identity
                    || i.epoch().value() != &fence.epoch
                    || i.state() != IdentityState::Established
            })
            || change.expected_version().is_some()
            || change.operation() != SessionOperation::BootstrapConsume
            || row.state != StoredSessionState::Bootstrap
            || row.purpose != SessionPurpose::BootstrapRestricted
            || row.bootstrap_nomination_id.as_ref().map(OpaqueId::as_str)
                != Some(fence.nomination.as_str())
            || row.validate_shape().is_err()
            || change.refresh_use().is_some()
        {
            return self.reject(TransactionErrorKind::AuthorityUnavailable);
        }
        let obligation = self.kernel.register_obligation()?;
        let json = session_json(row)?.to_string();
        self.kernel.run(move|conn|Box::pin(async move{
            sqlx::query("INSERT INTO dev10_identity.session SELECT n.* FROM jsonb_populate_record(NULL::dev10_identity.session,$1::text::jsonb) n")
                .bind(json).execute(conn).await?;Ok(())
        })).await?;
        let completion = self
            .append_session_receipt(
                row,
                SessionOperation::BootstrapConsume,
                request_key_digest,
                request_payload_digest,
                bound.subject().context_id(),
                guard,
            )
            .await?;
        let mut completion = completion;
        completion.final_digest = Some(bound.final_receipt_digest());
        let session = completion.session_id.clone();
        let receipt = completion.receipt_id.clone();
        let epoch = physical_counter(&fence.epoch)?;
        let digest = hex32(&fence.final_digest);
        let context = fence.context;
        let admission = fence.admission;
        let nomination = fence.nomination;
        let identity = fence.identity;
        let matched=self.kernel.run(move|conn|Box::pin(async move{
            sqlx::query("INSERT INTO dev10_identity.bootstrap_consume(context_id,admission_id,nomination_id,identity_id,identity_epoch,final_receipt_digest,session_id,receipt_id,consumed_at,provenance) VALUES($1,$2,$3,$4,$5,$6,$7,$8,clock_timestamp(),'DEV10_ISOLATED_NONPRODUCTION')")
                .bind(context).bind(&admission).bind(nomination).bind(identity).bind(epoch).bind(digest).bind(session).bind(receipt).execute(&mut *conn).await?;
            sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM dev10_identity.bootstrap_consume c JOIN dev10_identity.session s ON s.id=c.session_id AND s.subject_id=c.identity_id AND s.identity_epoch=c.identity_epoch AND s.bootstrap_nomination_id=c.nomination_id JOIN dev10_identity.session_receipt r ON r.id=c.receipt_id AND r.session_id=s.id AND r.session_version=s.version JOIN dev10_identity.session_audit a ON a.receipt_id=r.id WHERE c.admission_id=$1 AND s.state='BOOTSTRAP' AND s.purpose='BOOTSTRAP_RESTRICTED')").bind(admission).fetch_one(conn).await
        })).await?;
        if !matched
            || bound.ensure_current(self.db_utc().await?.value()).is_err()
            || bound
                .subject()
                .ensure_ingress(ingress, self.db_utc().await?.value())
                .is_err()
        {
            return self.reject(TransactionErrorKind::AuthorityUnavailable);
        }
        for token in std::mem::take(&mut self.identity_obligations) {
            self.kernel.resolve_obligation(token)?;
        }
        self.kernel.resolve_obligation(obligation)?;
        Ok(completion)
    }
}

#[cfg(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
impl IdentityUnitOfWork {
    /// ONE typed nonproduction Member profile from the actual S3 fixture plan.
    /// No caller role/scope selector and no production application source.
    pub(crate) async fn write_isolated_application_session(
        &mut self,
        change: VerifiedSessionChange,
        resolved: &ResolvedSubject,
        sources: &CurrentSources,
        subject: &ServerVerifiedSubject,
        ingress: &TrustedSessionIngress,
        request_key_digest: [u8; 32],
        request_payload_digest: [u8; 32],
        service: &super::session::PreparedSessionMac<'_>,
        config: &CookieConfiguration,
    ) -> Result<SessionCompletion> {
        let guard = match change.retain_commit_guard(self) {
            Ok(guard) => guard,
            Err(_) => return self.reject(TransactionErrorKind::BindingMismatch),
        };
        let clock = self.db_utc().await?;
        let row = change.record();
        if self.bootstrap.is_some()
            || !self.matches_binding(change.binding())
            || !resolved.matches_uow(&self.binding())
            || resolved.identity_id().as_str() != row.subject_id.as_str()
            || resolved.source_context() != subject.context_id()
            || resolved.identity_epoch().value() != &row.identity_epoch
            || subject.ensure_ingress(ingress, clock.value()).is_err()
            || change
                .revalidate_for_commit(self, sources, &clock, ingress, service, config)
                .is_err()
            || change.expected_version().is_some()
            || change.operation() != SessionOperation::Establish
            || row.state != StoredSessionState::Active
            || row.purpose != SessionPurpose::Standard
            || row.authority_class != AuthorityClass::Member
            || row.scope_kind != SessionScopeKind::Tenant
            || row.tenant_id.as_ref().map(OpaqueId::as_str) != Some("dev10.fixture.tenant.a")
            || ingress.provenance() != SourceProvenance::IsolatedNonProduction
            || subject.audience().is_bootstrap()
        {
            return self.reject(TransactionErrorKind::AuthorityUnavailable);
        }
        let obligation = self.kernel.register_obligation()?;
        let json = session_json(row)?.to_string();
        self.kernel.run(move|conn|Box::pin(async move{
            sqlx::query("INSERT INTO dev10_identity.session SELECT n.* FROM jsonb_populate_record(NULL::dev10_identity.session,$1::text::jsonb) n").bind(json).execute(conn).await?;Ok(())
        })).await?;
        let completion = self
            .append_session_receipt(
                row,
                SessionOperation::Establish,
                request_key_digest,
                request_payload_digest,
                subject.context_id(),
                guard,
            )
            .await?;
        if subject
            .ensure_ingress(ingress, self.db_utc().await?.value())
            .is_err()
        {
            return self.reject(TransactionErrorKind::AuthorityUnavailable);
        }
        for token in std::mem::take(&mut self.identity_obligations) {
            self.kernel.resolve_obligation(token)?;
        }
        self.kernel.resolve_obligation(obligation)?;
        Ok(completion)
    }
}

/// Original persisted safe result only. No bearer, deadline renewal or completion.
pub(crate) struct SavedRefreshResult {
    receipt_id: String,
    session_id: String,
    session_version: i64,
    generation: i64,
}
impl SavedRefreshResult {
    pub(crate) fn receipt_id(&self) -> &str {
        &self.receipt_id
    }
    pub(crate) fn session_id(&self) -> &str {
        &self.session_id
    }
    pub(crate) fn session_version(&self) -> i64 {
        self.session_version
    }
    pub(crate) fn generation(&self) -> i64 {
        self.generation
    }
}
redacted!(SavedRefreshResult);
impl IdentityUnitOfWork {
    pub(crate) async fn saved_refresh_result(
        &mut self,
        marker: super::session::RefreshReplay,
        history: &LockedRefreshUse,
        sources: &CurrentSources,
    ) -> Result<SavedRefreshResult> {
        if !self.matches_binding(history.binding())
            || !self.matches_binding(sources.binding())
            || marker.session_id() != &history.record().session_id
            || marker.generation() != &history.record().result_generation
        {
            return self.reject(TransactionErrorKind::BindingMismatch);
        }
        let Some(identity) = sources.identity() else {
            return self.reject(TransactionErrorKind::AuthorityUnavailable);
        };
        let actor = identity.id().as_str().to_owned();
        let session = marker.session_id().as_str().to_owned();
        let generation = physical_counter(marker.generation())?;
        let key = hex32(&history.record().request_key_digest);
        let payload = hex32(&history.record().request_payload_digest);
        let epoch = identity
            .epoch()
            .to_pg_i64()
            .map_err(|_| TransactionError::new(TransactionErrorKind::InvalidRequest))?;
        let row=self.kernel.run(move|conn|Box::pin(async move{
            sqlx::query("SELECT r.id,r.session_id,r.session_version,r.generation FROM dev10_identity.session_receipt r JOIN dev10_identity.session_audit a ON a.receipt_id=r.id AND a.operation=r.operation AND a.actor_id=r.actor_id AND a.session_id=r.session_id AND a.session_version=r.session_version AND a.generation=r.generation WHERE r.operation='dev10.fixture.session.refresh.v1' AND r.actor_id=$1 AND r.session_id=$2 AND r.generation=$3 AND r.key_digest=$4 AND r.payload_digest=$5 AND r.identity_epoch=$6")
                .bind(actor).bind(session).bind(generation).bind(key).bind(payload).bind(epoch).fetch_optional(conn).await
        })).await?;
        let Some(row) = row else {
            return self.reject(TransactionErrorKind::InvalidState);
        };
        let decoded = (|| -> std::result::Result<SavedRefreshResult, sqlx::Error> {
            Ok(SavedRefreshResult {
                receipt_id: row.try_get("id")?,
                session_id: row.try_get("session_id")?,
                session_version: row.try_get("session_version")?,
                generation: row.try_get("generation")?,
            })
        })();
        match decoded {
            Ok(v) => Ok(v),
            Err(_) => self.reject(TransactionErrorKind::InvalidState),
        }
    }
}

// Explicit platform Telegram provider ports in the EXISTING Identity primary/UOW.
// This small additive registry records real server-installed bot configuration;
// it is NOT a synthetic BYOB binding or an owner/grant inserted through SQL.
// Existing identity/session/provider/receipt/audit tables and constraints stay intact.
// This session has no independent bearer credential. Only the verified parent
// WebApp session can resolve its current child via the locked FT aggregate.
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
impl IdentityUnitOfWork {
    pub(crate) async fn issue_ft_project(
        &mut self, parent: &CurrentTelegramSession, tenant: &str,
    ) -> Result<String> {
        use super::session::{SessionScopeKind, SessionPurpose, StoredSessionState};
        let now = self.db_utc().await?;
        parent.ensure_uow(self, &now)?;
        let mut record = parent.record().clone();
        if record.scope_kind != SessionScopeKind::GlobalOwner
            || record.purpose != SessionPurpose::Standard || record.state != StoredSessionState::Active
            || !tenant.starts_with("ft-project-") || record.bootstrap_nomination_id.is_some() {
            return self.reject(TransactionErrorKind::AuthorityUnavailable);
        }
        let storage = |_| TransactionError::new(TransactionErrorKind::InvalidState);
        record.id = super::principal::IdentityId::generate().map_err(storage)?.as_str().to_owned().try_into().map_err(|_| TransactionError::new(TransactionErrorKind::InvalidState))?;
        record.scope_kind = SessionScopeKind::Tenant;
        record.tenant_id = Some(tenant.to_owned().try_into().map_err(|_| TransactionError::new(TransactionErrorKind::InvalidState))?);
        record.global_owner_id = None;
        record.created_at = now.value();
        record.updated_at = now.value();
        record.last_activity_at = now.value();
        getrandom::getrandom(&mut record.access_token_hash).map_err(|_| TransactionError::new(TransactionErrorKind::StorageUnavailable))?;
        record.refresh_token_hash = record.access_token_hash;
        record.validate_shape().map_err(|_| TransactionError::new(TransactionErrorKind::InvalidState))?;
        let json = session_json(&record)?.to_string();
        self.kernel.run(move |conn| Box::pin(async move {
            sqlx::query("INSERT INTO dev10_identity.session SELECT n.* FROM jsonb_populate_record(NULL::dev10_identity.session,$1::text::jsonb) n")
                .bind(json).execute(conn).await?;
            Ok(())
        })).await?;
        let digest = hex32(&record.access_token_hash);
        self.append_telegram_receipt(&record, "ft.project.session.v1", &digest).await?;
        Ok(record.id.as_str().to_owned())
    }

    pub(crate) async fn ft_project_actor(
        &mut self,
        parent: &CurrentTelegramSession,
        tenant: &str,
        id: &str,
    ) -> Result<crate::mfa::shared::VerifiedActor> {
        self.verified_ft_child(parent, tenant, id)
            .await
            .map(|(actor, _)| actor)
    }

    async fn verified_ft_child(
        &mut self,
        parent: &CurrentTelegramSession,
        tenant: &str,
        id: &str,
    ) -> Result<(crate::mfa::shared::VerifiedActor, SessionRecord)> {
        use super::session::AuthenticatedSession;
        let denied = || TransactionError::new(TransactionErrorKind::AuthorityUnavailable);
        let locked = self.lock_session(id).await?.ok_or_else(denied)?;
        let record = SessionRecord::from_locked(&locked).map_err(|_| denied())?;
        if !ft_child_matches(parent.record(), &record, tenant) {
            return Err(denied());
        }
        let sid = id.to_owned();
        let subject = parent.subject_id().to_owned();
        let admitted: bool = self.kernel.run(move |conn| Box::pin(async move {
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM dev10_identity.session_receipt r JOIN dev10_identity.session_audit a ON a.receipt_id=r.id AND a.operation=r.operation AND a.actor_id=r.actor_id AND a.session_id=r.session_id WHERE r.operation='ft.project.session.v1' AND r.actor_id=$1 AND r.session_id=$2)")
                .bind(subject).bind(sid).fetch_one(conn).await
        })).await?;
        if !admitted {
            return Err(denied());
        }
        let clock = self.db_utc().await?;
        parent.ensure_uow(self, &clock)?;
        let child = CurrentTelegramSession {
            binding: self.binding(),
            record: record.clone(),
            configured_owner: parent.configured_owner,
            claimed_owner: parent.claimed_owner.clone(),
        };
        let session = AuthenticatedSession::from_current_telegram(child, self, &clock)
            .map_err(|_| denied())?;
        let actor = crate::mfa::shared::VerifiedActor::from_session(&session, self)
            .map_err(|_| denied())?;
        Ok((actor, record))
    }

    // The parent is already locked. Lock the child in the same UOW. Only an existing,
    // admitted child can move forward. No credential is delivered for it.
    pub(crate) async fn refresh_ft_child(
        &mut self,
        parent: &CurrentTelegramSession,
        tenant: &str,
        id: &str,
        authority: &crate::authority::model::AuthorityState,
        activity: &DbUtc,
    ) -> Result<Option<i64>> {
        parent.ensure_uow(self, activity)?;
        let (actor, child) = match self.verified_ft_child(parent, tenant, id).await {
            Ok(pair) => pair,
            Err(e) if e.kind() == TransactionErrorKind::AuthorityUnavailable => return Ok(None),
            Err(e) => return Err(e),
        };
        let now = self.db_utc().await?;
        parent.ensure_uow(self, &now)?;
        if crate::byob::binding::authorize_owner(authority, &actor, self, tenant, now.value())
            .is_err()
        {
            return Ok(None);
        }
        let Some(deadline) =
            ft_child_deadline(parent.record(), &child, activity.value(), now.value())
        else {
            return Ok(None);
        };
        let sid = id.to_owned();
        let version = physical_counter(&child.version)?;
        let at = activity.value().to_rfc3339();
        let last = parent.record().last_activity_at.max(child.last_activity_at).to_rfc3339();
        let until = deadline.to_rfc3339();
        let changed = self.kernel.run(move |conn| Box::pin(async move {
            sqlx::query("UPDATE dev10_identity.session
                SET version=version+1, updated_at=$3::text::timestamptz,
                    last_activity_at=$5::text::timestamptz, expires_at=$4::text::timestamptz
                WHERE id=$1 AND version=$2 AND state='ACTIVE' AND purpose='STANDARD'
                  AND date_trunc('second',expires_at)>clock_timestamp() AND hard_expires_at >= $4::text::timestamptz
                  AND last_activity_at + inactivity_seconds * interval '1 second' > clock_timestamp()")
                .bind(sid).bind(version).bind(at).bind(until).bind(last).execute(conn).await
                .map(|result| result.rows_affected())
        })).await?;
        if changed != 1 {
            return self.reject(TransactionErrorKind::VersionConflict);
        }
        Ok(Some(deadline.timestamp()))
    }
}

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
fn ft_child_matches(p: &SessionRecord, record: &SessionRecord, tenant: &str) -> bool {
    p.scope_kind == SessionScopeKind::GlobalOwner
        && record.scope_kind == SessionScopeKind::Tenant
        && record.tenant_id.as_ref().map(|v| v.as_str()) == Some(tenant)
        && record.subject_id == p.subject_id
        && record.audience == p.audience
        && record.audience_binding_id == p.audience_binding_id
        && record.binding_epoch == p.binding_epoch
        && record.identity_epoch == p.identity_epoch
        && record.privacy_epoch == p.privacy_epoch
        && record.session_epoch == p.session_epoch
        && record.expires_at <= p.expires_at
        && record.hard_expires_at <= p.hard_expires_at
        && record.bootstrap_nomination_id.is_none()
}

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
fn ft_child_deadline(
    parent: &SessionRecord,
    child: &SessionRecord,
    activity: DateTime<Utc>,
    now: DateTime<Utc>,
) -> Option<DateTime<Utc>> {
    use super::session::access_deadline;
    // The project row was cloned on activation. An older parent-only
    // rotation must never be used to catch up an unrelated project session.
    if activity > now
        || child.expires_at.timestamp() <= now.timestamp()
        || child.updated_at > activity
        || parent.updated_at > activity
        || child.created_at < parent.created_at
        || child.expires_at != parent.expires_at
        || child.authority_class != parent.authority_class
        || child.audience_source_kind != parent.audience_source_kind
        || child.credential_hash_key_version != parent.credential_hash_key_version
        || child.state != StoredSessionState::Active
        || parent.state != StoredSessionState::Active
        || child.purpose != SessionPurpose::Standard
        || parent.purpose != SessionPurpose::Standard
        || child.check_deadlines(now, true).is_err()
        || parent.check_deadlines(now, true).is_err()
    {
        return None;
    }
    let limit = access_deadline(
        activity,
        parent.hard_expires_at,
        parent.last_activity_at,
        parent.inactivity_seconds,
    )
    .ok()?;
    let next = access_deadline(
        activity,
        child.hard_expires_at,
        child.last_activity_at.max(parent.last_activity_at),
        child.inactivity_seconds,
    )
    .ok()?
    .min(limit);
    (next > child.expires_at).then_some(next)
}

use super::audience::{TELEGRAM_PLATFORM_BINDING_ID, TelegramProviderAdmission};
use super::session::{PendingTelegramSession, TelegramSessionPlan};
pub(crate) struct TelegramIdentity {
    binding: UowBinding,
    subject_id: String,
    epoch: i64,
    owner: bool,
}
impl TelegramIdentity {
    pub(crate) fn binding(&self) -> &UowBinding {
        &self.binding
    }
    pub(crate) fn subject_id(&self) -> &str {
        &self.subject_id
    }
    pub(crate) fn epoch(&self) -> i64 {
        self.epoch
    }
    pub(crate) fn is_owner(&self) -> bool {
        self.owner
    }
}
/// Only a current access-hash/current identity/provider/application join mints it.
pub(crate) struct CurrentTelegramSession {
    binding: UowBinding,
    record: SessionRecord,
    configured_owner: u64,
    claimed_owner: Option<String>,
}
impl CurrentTelegramSession {
    /// Consume the store proof obtained after browser cookie verification.
    /// Re-read current credentials and epochs in the very same transaction;
    /// neither role flags nor caller-supplied identity metadata mint an actor.
    pub(crate) async fn into_verified_actor(
        self,
        uow: &mut IdentityUnitOfWork,
    ) -> Result<crate::mfa::shared::VerifiedActor> {
        let clock = uow.db_utc().await?;
        self.ensure_uow(uow, &clock)?;
        let current = uow
            .current_telegram_session(
                self.record.id.as_str(),
                &hex32(&self.record.access_token_hash),
            )
            .await?;
        let clock = uow.db_utc().await?;
        let session =
            super::session::AuthenticatedSession::from_current_telegram(current, uow, &clock)
                .map_err(|_| TransactionError::new(TransactionErrorKind::AuthorityUnavailable))?;
        crate::mfa::shared::VerifiedActor::from_session(&session, uow)
            .map_err(|_| TransactionError::new(TransactionErrorKind::AuthorityUnavailable))
    }

    pub(crate) fn record(&self) -> &SessionRecord {
        &self.record
    }
    pub(crate) fn subject_id(&self) -> &str {
        self.record.subject_id.as_str()
    }
    pub(crate) fn session_id(&self) -> &str {
        self.record.id.as_str()
    }
    pub(crate) fn configured_owner(&self) -> u64 {
        self.configured_owner
    }
    pub(crate) fn claimed_owner(&self) -> Option<&str> {
        self.claimed_owner.as_deref()
    }
    pub(crate) fn ensure_uow(&self, uow: &IdentityUnitOfWork, clock: &DbUtc) -> Result<()> {
        if !uow.matches_binding(&self.binding)
            || !uow.matches_binding(clock.binding())
            || self.record.check_deadlines(clock.value(), true).is_err()
        {
            return Err(TransactionError::new(
                TransactionErrorKind::AuthorityUnavailable,
            ));
        }
        Ok(())
    }
}
impl IdentityUnitOfWork {
    /// Minimal FUNCTIONAL_TEST additive provider registry, installed atomically
    /// under the existing GLOBAL lock. No ALTER of historical identity schemas,
    /// new pool, migration reset, credential values or raw initData persistence.
    async fn telegram_application(&mut self, proof: &TelegramProviderAdmission) -> Result<()> {
        let clock = self.db_utc().await?;
        if proof.ensure_current(clock.value()).is_err() {
            return self.reject(TransactionErrorKind::AuthorityUnavailable);
        }
        // Schema is installed by the operator. This transaction only binds the verified identity.
        let bot = proof.bot_id().to_string();
        let owner = proof.configured_owner().to_string();
        let origin = proof.subject().audience().origin().to_owned();
        let b = bot.clone();
        let o = owner.clone();
        let p = origin.clone();
        self.kernel.run(move|conn|Box::pin(async move {
            sqlx::query("INSERT INTO dev10_identity.telegram_application(id,bot_id,public_origin,configured_owner_id,version,enabled) VALUES($1,$2,$3,$4,1,true) ON CONFLICT(id) DO NOTHING").bind(TELEGRAM_PLATFORM_BINDING_ID).bind(b).bind(p).bind(o).execute(conn).await?;Ok(())
        })).await?;
        let row:Option<(String,String,String,i64,bool)>=self.kernel.run(|conn|Box::pin(async move {sqlx::query_as("SELECT bot_id,public_origin,configured_owner_id,version,enabled FROM dev10_identity.telegram_application WHERE id=$1 FOR UPDATE").bind(TELEGRAM_PLATFORM_BINDING_ID).fetch_optional(conn).await})).await?;
        if row != Some((bot, origin, owner, 1, true)) {
            return self.reject(TransactionErrorKind::AuthorityUnavailable);
        }
        Ok(())
    }
    pub(crate) async fn admit_telegram_identity(
        &mut self,
        proof: &TelegramProviderAdmission,
    ) -> Result<TelegramIdentity> {
        self.telegram_application(proof).await?;
        let subject = proof.subject_id();
        let s = subject.clone();
        let now = self.db_utc().await?.value().to_rfc3339();
        let stamp = now.clone();
        self.kernel.run(move|conn|Box::pin(async move {
            sqlx::query("INSERT INTO dev10_identity.internal_identity(id,version,created_at,updated_at,state,identity_epoch) VALUES($1,1,$2::text::timestamptz,$2::text::timestamptz,'ESTABLISHED',1) ON CONFLICT(id) DO NOTHING").bind(s).bind(stamp).execute(conn).await?;Ok(())
        })).await?;
        let s = subject.clone();
        let row:Option<(i64,String)>=self.kernel.run(move|conn|Box::pin(async move {sqlx::query_as("SELECT identity_epoch,state FROM dev10_identity.internal_identity WHERE id=$1 FOR UPDATE").bind(s).fetch_optional(conn).await})).await?;
        let Some((epoch, state)) = row else {
            return self.reject(TransactionErrorKind::InvalidState);
        };
        if epoch < 1 || state != "ESTABLISHED" {
            return self.reject(TransactionErrorKind::AuthorityUnavailable);
        }
        let audience = proof.subject().audience().as_str().to_owned();
        let external = proof.user_id().to_string();
        let a = audience.clone();
        let e = external.clone();
        let old:Option<(String,String)>=self.kernel.run(move|conn|Box::pin(async move {sqlx::query_as("SELECT identity_id,state FROM dev10_identity.provider_binding WHERE provider='TELEGRAM' AND audience=$1 AND provider_subject=$2 FOR UPDATE").bind(a).bind(e).fetch_optional(conn).await})).await?;
        if let Some((id, state)) = old {
            if id != subject || state != "VERIFIED" {
                return self.reject(TransactionErrorKind::AuthorityUnavailable);
            }
        } else {
            let id = super::principal::IdentityId::generate()
                .map_err(|_| TransactionError::new(TransactionErrorKind::StorageUnavailable))?
                .as_str()
                .to_owned();
            let s = subject.clone();
            self.kernel.run(move|conn|Box::pin(async move {sqlx::query("INSERT INTO dev10_identity.provider_binding(id,version,created_at,updated_at,identity_id,provider,audience,provider_subject,verified_at,state) VALUES($1,1,$2::text::timestamptz,$2::text::timestamptz,$3,'TELEGRAM',$4,$5,$2::text::timestamptz,'VERIFIED')").bind(id).bind(now).bind(s).bind(audience).bind(external).execute(conn).await?;Ok(())})).await?;
        }
        let owner = self.telegram_owner_claimed().await?.as_deref() == Some(subject.as_str());
        Ok(TelegramIdentity {
            binding: self.binding(),
            subject_id: subject,
            epoch,
            owner,
        })
    }
    pub(crate) async fn telegram_replay_session(
        &mut self,
        proof: &TelegramProviderAdmission,
    ) -> Result<Option<String>> {
        let subject = proof.subject_id();
        let key = proof.replay_key().to_owned();
        self.kernel.run(move|conn|Box::pin(async move {sqlx::query_scalar("SELECT session_id FROM dev10_identity.session_receipt WHERE operation='telegram.webapp.establish.v1' AND actor_id=$1 AND key_digest=$2").bind(subject).bind(key).fetch_optional(conn).await})).await
    }
    pub(crate) async fn current_telegram_session(
        &mut self,
        id: &str,
        access_hash: &str,
    ) -> Result<CurrentTelegramSession> {
        let locked = self
            .lock_session(id)
            .await?
            .ok_or_else(|| TransactionError::new(TransactionErrorKind::AuthorityUnavailable))?;
        if locked.row.access_token_hash != access_hash {
            return self.reject(TransactionErrorKind::AuthorityUnavailable);
        }
        let (row, owner, claimed_owner) = self.telegram_admission_rows(&locked).await?;
        Ok(CurrentTelegramSession {
            binding: self.binding(),
            record: row,
            configured_owner: owner,
            claimed_owner,
        })
    }

    // Shared row checks only. No credential verification or actor creation here.
    async fn telegram_admission_rows(
        &mut self,
        locked: &LockedSessionRows,
    ) -> Result<(SessionRecord, u64, Option<String>)> {
        let clock = self.db_utc().await?;
        let row = SessionRecord::from_locked(locked)
            .map_err(|_| TransactionError::new(TransactionErrorKind::InvalidState))?;
        if !self.matches_binding(locked.binding())
            || row.check_deadlines(clock.value(), true).is_err()
            || locked.row.audience_binding_id.as_deref() != Some(TELEGRAM_PLATFORM_BINDING_ID)
            || locked.row.audience_source_kind != "BOT_BINDING"
        {
            return self.reject(TransactionErrorKind::AuthorityUnavailable);
        }
        let subject = locked.row.subject_id.clone();
        let audience = locked.row.audience.clone();
        let epoch = locked.row.identity_epoch;
        let external = subject
            .strip_prefix("subj-tg-")
            .and_then(|v| v.parse::<u64>().ok())
            .filter(|v| *v > 0)
            .ok_or_else(|| TransactionError::new(TransactionErrorKind::AuthorityUnavailable))?
            .to_string();
        let a = audience.clone();
        let s = subject.clone();
        let identity_ok:bool=self.kernel.run(move|conn|Box::pin(async move {sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM dev10_identity.internal_identity i JOIN dev10_identity.provider_binding p ON p.identity_id=i.id WHERE i.id=$1 AND i.state='ESTABLISHED' AND i.identity_epoch=$2 AND p.provider='TELEGRAM' AND p.state='VERIFIED' AND p.audience=$3 AND p.provider_subject=$4)").bind(s).bind(epoch).bind(a).bind(external).fetch_one(conn).await})).await?;
        let app:Option<(String,i64,bool,String,Option<String>)>=self.kernel.run(|conn|Box::pin(async move {sqlx::query_as("SELECT bot_id,version,enabled,configured_owner_id,claimed_owner_subject_id FROM dev10_identity.telegram_application WHERE id=$1 FOR UPDATE").bind(TELEGRAM_PLATFORM_BINDING_ID).fetch_optional(conn).await})).await?;
        let Some((bot, version, enabled, owner, claimed_owner)) = app else {
            return self.reject(TransactionErrorKind::AuthorityUnavailable);
        };
        if !identity_ok
            || bot != audience
            || version != 1
            || !enabled
            || locked.row.binding_epoch != Some(1)
        {
            return self.reject(TransactionErrorKind::AuthorityUnavailable);
        }
        let owner = owner
            .parse::<u64>()
            .ok()
            .filter(|v| *v > 0)
            .ok_or_else(|| TransactionError::new(TransactionErrorKind::InvalidState))?;
        // Every live session must have the actual same-TX provider admission
        // receipt and audit. A forged SQL Session or fixture cookie is not enough.
        let s = subject.clone();
        let sid = row.id.as_str().to_owned();
        let admitted:bool=self.kernel.run(move|conn|Box::pin(async move {sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM dev10_identity.session_receipt r JOIN dev10_identity.session_audit a ON a.receipt_id=r.id AND a.operation=r.operation AND a.actor_id=r.actor_id AND a.session_id=r.session_id WHERE r.operation='telegram.webapp.establish.v1' AND r.actor_id=$1 AND r.session_id=$2)").bind(s).bind(sid).fetch_one(conn).await})).await?;
        if !admitted {
            return self.reject(TransactionErrorKind::AuthorityUnavailable);
        }
        Ok((row, owner, claimed_owner))
    }
    async fn append_telegram_receipt(
        &mut self,
        record: &SessionRecord,
        operation: &'static str,
        key: &str,
    ) -> Result<String> {
        let id = super::principal::IdentityId::generate()
            .map_err(|_| TransactionError::new(TransactionErrorKind::StorageUnavailable))?
            .as_str()
            .to_owned();
        let audit = super::principal::IdentityId::generate()
            .map_err(|_| TransactionError::new(TransactionErrorKind::StorageUnavailable))?
            .as_str()
            .to_owned();
        let receipt = id.clone();
        let actor = record.subject_id.as_str().to_owned();
        let session = record.id.as_str().to_owned();
        let version = physical_counter(&record.version)?;
        let generation = physical_counter(&record.refresh_generation)?;
        let epoch = physical_counter(&record.identity_epoch)?;
        let key = key.to_owned();
        self.kernel.run(move|conn|Box::pin(async move {
            sqlx::query("INSERT INTO dev10_identity.session_receipt(id,operation,actor_id,session_id,session_version,generation,identity_epoch,key_digest,payload_digest,result,created_at) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$8,jsonb_build_object('session_id',$4::text,'subject_id',$3::text),clock_timestamp())").bind(&receipt).bind(operation).bind(&actor).bind(&session).bind(version).bind(generation).bind(epoch).bind(key).execute(&mut *conn).await?;
            sqlx::query("INSERT INTO dev10_identity.session_audit(id,receipt_id,operation,actor_id,session_id,session_version,generation,event_type,created_at) VALUES($1,$2,$3,$4,$5,$6,$7,'dev10.session.mutated.v1',clock_timestamp())").bind(audit).bind(receipt).bind(operation).bind(actor).bind(session).bind(version).bind(generation).execute(&mut *conn).await?;Ok(())
        })).await?;
        Ok(id)
    }
    pub(crate) async fn stage_telegram_session(
        &mut self,
        proof: &TelegramProviderAdmission,
        identity: &TelegramIdentity,
        plan: TelegramSessionPlan,
    ) -> Result<PendingTelegramSession> {
        let clock = self.db_utc().await?;
        if !plan.matches_uow(self)
            || !self.matches_binding(identity.binding())
            || proof.ensure_current(clock.value()).is_err()
            || identity.subject_id() != plan.record().subject_id.as_str()
            || self.telegram_replay_session(proof).await?.is_some()
        {
            return self.reject(TransactionErrorKind::AuthorityUnavailable);
        }
        let row = plan.record();
        if physical_counter(&row.identity_epoch)? != identity.epoch()
            || row.validate_shape().is_err()
        {
            return self.reject(TransactionErrorKind::InvalidState);
        }
        let json = session_json(row)?.to_string();
        self.kernel.run(move|conn|Box::pin(async move {sqlx::query("INSERT INTO dev10_identity.session SELECT n.* FROM jsonb_populate_record(NULL::dev10_identity.session,$1::text::jsonb) n").bind(json).execute(conn).await?;Ok(())})).await?;
        let receipt = self.append_telegram_receipt(row, "telegram.webapp.establish.v1", proof.replay_key())
            .await?;
        #[cfg(feature = "ft-provisioning")]
        self.ft_complete_initial_owner(proof, row, &receipt).await?;
        #[cfg(not(feature = "ft-provisioning"))]
        let _ = receipt;
        Ok(PendingTelegramSession::staged(plan, self))
    }
    pub(crate) async fn telegram_owner_claimed(&mut self) -> Result<Option<String>> {
        self.kernel.run(|conn|Box::pin(async move {sqlx::query_scalar::<_,Option<String>>("SELECT claimed_owner_subject_id FROM dev10_identity.telegram_application WHERE id=$1 FOR UPDATE").bind(TELEGRAM_PLATFORM_BINDING_ID).fetch_one(conn).await})).await
    }
    /// Authority lifecycle's closed configured-owner permit is mandatory. This
    /// storage routine never selects an owner from request/first visitor data.
    /// Same-UOW CAS for the sealed native FIRST_OWNER session plan. The native
    /// lifecycle MFA write must be committed with this update before delivery.
    /// A production bootstrap source/callsite is not installed here.
    pub(crate) async fn stage_native_first_owner_tenant_session(
        &mut self,
        authenticated: &super::session::AuthenticatedSession,
        plan: TelegramSessionPlan,
    ) -> Result<PendingTelegramSession> {
        let clock = self.db_utc().await?;
        let old = authenticated.record_for_transition();
        let next = plan.record();
        if !authenticated.matches_mfa_uow(self)
            || authenticated.credential_purpose() != super::session::CookiePurpose::Access
            || !plan.matches_uow(self)
            || old.check_deadlines(clock.value(), true).is_err()
            || next.check_deadlines(clock.value(), true).is_err()
            || old.purpose != super::session::SessionPurpose::BootstrapRestricted
            || old.state != StoredSessionState::Bootstrap
            || old.scope_kind != SessionScopeKind::GlobalOwner
            || next.purpose != super::session::SessionPurpose::Standard
            || next.state != StoredSessionState::Active
            || next.scope_kind != SessionScopeKind::Tenant
            || next.bootstrap_nomination_id != old.bootstrap_nomination_id
            || next.id != old.id
            || next.subject_id != old.subject_id
            || next.audience != old.audience
            || next.identity_epoch != old.identity_epoch
            || next.privacy_epoch != old.privacy_epoch
            || next.audience_source_kind != old.audience_source_kind
            || next.audience_binding_id != old.audience_binding_id
            || next.binding_epoch != old.binding_epoch
            || next.credential_hash_key_version != old.credential_hash_key_version
            || next.hard_expires_at != old.hard_expires_at
            || physical_counter(&next.version)?
                != physical_counter(&old.version)?
                    .checked_add(1)
                    .ok_or_else(|| TransactionError::new(TransactionErrorKind::InvalidState))?
            || physical_counter(&next.session_epoch)?
                != physical_counter(&old.session_epoch)?
                    .checked_add(1)
                    .ok_or_else(|| TransactionError::new(TransactionErrorKind::InvalidState))?
            || physical_counter(&next.refresh_generation)?
                != physical_counter(&old.refresh_generation)?
                    .checked_add(1)
                    .ok_or_else(|| TransactionError::new(TransactionErrorKind::InvalidState))?
        {
            return self.reject(TransactionErrorKind::AuthorityUnavailable);
        }
        let version = physical_counter(&old.version)?;
        let id = old.id.as_str().to_owned();
        let access_hash = hex32(&old.access_token_hash);
        let json = session_json(next)?.to_string();
        let affected = self.kernel.run(move |conn| Box::pin(async move {
            sqlx::query("UPDATE dev10_identity.session s SET version=n.version,updated_at=n.updated_at,session_epoch=n.session_epoch,expires_at=n.expires_at,last_activity_at=n.last_activity_at,hard_expires_at=n.hard_expires_at,inactivity_seconds=n.inactivity_seconds,authority_class=n.authority_class,access_token_hash=n.access_token_hash,refresh_token_hash=n.refresh_token_hash,refresh_generation=n.refresh_generation,state=n.state,purpose=n.purpose,scope_kind=n.scope_kind,tenant_id=n.tenant_id,global_owner_id=n.global_owner_id,bootstrap_nomination_id=n.bootstrap_nomination_id FROM jsonb_populate_record(NULL::dev10_identity.session,$1::text::jsonb) n WHERE s.id=$2 AND s.version=$3 AND s.access_token_hash=$4 AND s.state='BOOTSTRAP' AND s.purpose='BOOTSTRAP_RESTRICTED' AND EXISTS(SELECT 1 FROM dev10_identity.internal_identity i WHERE i.id=s.subject_id AND i.state='ESTABLISHED' AND i.identity_epoch=s.identity_epoch AND s.privacy_epoch=i.identity_epoch)")
                .bind(json).bind(id).bind(version).bind(access_hash).execute(conn).await.map(|r| r.rows_affected())
        })).await?;
        if affected != 1 {
            return self.reject(TransactionErrorKind::InvalidState);
        }
        let key = format!(
            "{}:{}",
            authenticated.session_id().as_str(),
            physical_counter(&plan.record().version)?
        );
        self.append_telegram_receipt(plan.record(), "native.first-owner.session.v1", &key)
            .await?;
        Ok(PendingTelegramSession::staged(plan, self))
    }

    pub(crate) async fn stage_telegram_owner(
        &mut self,
        permit: &crate::project_team::project::ConfiguredOwnerPermit,
        current: &CurrentTelegramSession,
        plan: TelegramSessionPlan,
    ) -> Result<PendingTelegramSession> {
        let clock = self.db_utc().await?;
        if !plan.matches_uow(self)
            || permit.ensure_current(self, current, &clock).is_err()
            || plan.record().id.as_str() != current.session_id()
        {
            return self.reject(TransactionErrorKind::AuthorityUnavailable);
        }
        let old = physical_counter(&current.record.version)?;
        let id = current.session_id().to_owned();
        let json = session_json(plan.record())?.to_string();
        let affected=self.kernel.run(move|conn|Box::pin(async move {sqlx::query("UPDATE dev10_identity.session s SET version=n.version,updated_at=n.updated_at,session_epoch=n.session_epoch,expires_at=n.expires_at,last_activity_at=n.last_activity_at,hard_expires_at=n.hard_expires_at,inactivity_seconds=n.inactivity_seconds,authority_class=n.authority_class,access_token_hash=n.access_token_hash,refresh_token_hash=n.refresh_token_hash,refresh_generation=n.refresh_generation FROM jsonb_populate_record(NULL::dev10_identity.session,$1::text::jsonb) n WHERE s.id=$2 AND s.version=$3 AND s.state='ACTIVE'").bind(json).bind(id).bind(old).execute(conn).await.map(|r|r.rows_affected())})).await?;
        if affected != 1 {
            return self.reject(TransactionErrorKind::InvalidState);
        }
        let receipt = self
            .append_telegram_receipt(
                plan.record(),
                "telegram.owner.bootstrap.v1",
                permit.digest(),
            )
            .await?;
        let subject = current.subject_id().to_owned();
        let sid = current.session_id().to_owned();
        let configured = current.configured_owner().to_string();
        let affected=self.kernel.run(move|conn|Box::pin(async move {sqlx::query("UPDATE dev10_identity.telegram_application SET claimed_owner_subject_id=$1,claimed_session_id=$2,owner_receipt_id=$3 WHERE id=$4 AND configured_owner_id=$5 AND claimed_owner_subject_id IS NULL AND enabled AND version=1").bind(subject).bind(sid).bind(receipt).bind(TELEGRAM_PLATFORM_BINDING_ID).bind(configured).execute(conn).await.map(|r|r.rows_affected())})).await?;
        if affected != 1 {
            return self.reject(TransactionErrorKind::AuthorityUnavailable);
        }
        Ok(PendingTelegramSession::staged(plan, self))
    }
}

/// Fresh private cookie/access-hash authentication anchored in actual consumed
/// independent bootstrap source plus current Identity/Provider/Session joins.
pub(crate) struct CurrentNativeBootstrapSession {
    binding: UowBinding,
    record: SessionRecord,
    context_ref: String,
}
impl CurrentNativeBootstrapSession {
    pub(crate) fn bootstrap_context_ref(&self) -> &str {
        &self.context_ref
    }

    pub(crate) fn authenticated_session(
        &self,
        uow: &IdentityUnitOfWork,
        clock: &DbUtc,
    ) -> Result<super::session::AuthenticatedSession> {
        super::session::AuthenticatedSession::from_native_current(self, uow, clock)
            .map_err(|_| TransactionError::new(TransactionErrorKind::AuthorityUnavailable))
    }

    pub(super) fn record(&self) -> &SessionRecord {
        &self.record
    }
    pub(super) fn ensure_uow(&self, uow: &IdentityUnitOfWork, clock: &DbUtc) -> Result<()> {
        if !uow.matches_binding(&self.binding)
            || !uow.matches_binding(clock.binding())
            || self.record.check_deadlines(clock.value(), true).is_err()
        {
            return Err(TransactionError::new(
                TransactionErrorKind::AuthorityUnavailable,
            ));
        }
        Ok(())
    }
    pub(crate) fn into_verified_actor(
        self,
        uow: &IdentityUnitOfWork,
        clock: &DbUtc,
    ) -> Result<crate::mfa::shared::VerifiedActor> {
        let session = super::session::AuthenticatedSession::from_native_current(&self, uow, clock)
            .map_err(|_| TransactionError::new(TransactionErrorKind::AuthorityUnavailable))?;
        crate::mfa::shared::VerifiedActor::from_session(&session, uow)
            .map_err(|_| TransactionError::new(TransactionErrorKind::AuthorityUnavailable))
    }
}
impl IdentityUnitOfWork {
    pub(crate) async fn current_native_bootstrap_session(
        &mut self,
        session_id: &str,
        access_hash: &str,
        authority: &super::bootstrap_service::BootstrapSessionAuthority,
    ) -> Result<CurrentNativeBootstrapSession> {
        let locked = self
            .lock_session(session_id)
            .await?
            .ok_or_else(|| TransactionError::new(TransactionErrorKind::AuthorityUnavailable))?;
        let clock = self.db_utc().await?;
        let row = SessionRecord::from_locked(&locked)
            .map_err(|_| TransactionError::new(TransactionErrorKind::InvalidState))?;
        if locked.row.access_token_hash != access_hash
            || row.audience_source_kind != AudienceSourceKind::IndependentBootstrap
            || row.check_deadlines(clock.value(), true).is_err()
            || authority.ensure_current(clock.value().timestamp()).is_err()
        {
            return self.reject(TransactionErrorKind::AuthorityUnavailable);
        }
        let p = authority.policy();
        let doc = p.document();
        let sid = row.id.as_str().to_owned();
        let subject = row.subject_id.as_str().to_owned();
        let audience = row.audience.clone();
        let nomination = row
            .bootstrap_nomination_id
            .as_ref()
            .map(OpaqueId::as_str)
            .map(str::to_owned)
            .ok_or_else(|| TransactionError::new(TransactionErrorKind::AuthorityUnavailable))?;
        let epoch = physical_counter(&row.identity_epoch)?;
        let generation = authority.auth_generation();
        let deployment = doc.deployment_id.clone();
        let policy_version = i64::try_from(doc.version)
            .map_err(|_| TransactionError::new(TransactionErrorKind::InvalidState))?;
        let policy_digest = p.policy_sha256().to_owned();
        let registry_version = i64::try_from(p.issuer_registry_version())
            .map_err(|_| TransactionError::new(TransactionErrorKind::InvalidState))?;
        // No context/JWT/nomination expiry test here: those delimit admission.
        // The current Session's own idle/access/hard deadlines remain mandatory.
        let context_ref: Option<String> = self.kernel.run(move |conn| Box::pin(async move {
            sqlx::query_scalar("SELECT sc.context_id FROM identity_private.bootstrap_session_consume sc JOIN identity_private.bootstrap_telegram_context c ON c.id=sc.context_id JOIN identity_private.bootstrap_telegram_admission a ON a.id=sc.admission_id AND a.context_id=c.id JOIN dev10_identity.internal_identity i ON i.id=sc.identity_id JOIN dev10_identity.provider_binding pb ON pb.id=sc.provider_binding_id AND pb.identity_id=i.id JOIN dev10_identity.session_receipt sr ON sr.id=sc.mutation_receipt_id AND sr.session_id=sc.session_id JOIN dev10_identity.session_audit sa ON sa.receipt_id=sr.id AND sa.session_id=sr.session_id AND sa.actor_id=sr.actor_id AND sa.operation=sr.operation WHERE sc.session_id=$1 AND sc.identity_id=$2 AND sr.actor_id=$2 AND sc.command_id='CR-02.bootstrap.session.establish.v1' AND sc.bootstrap_nomination_id=$3 AND sc.deployment_id=$4 AND c.deployment_id=$4 AND a.deployment_id=$4 AND c.state='CONSUMED' AND a.state='CONSUMED' AND c.auth_generation=$5 AND a.auth_generation=$5 AND c.policy_version=$6 AND a.policy_version=$6 AND c.policy_sha256=$7 AND a.policy_sha256=$7 AND c.trust_registry_version=$10 AND a.trust_registry_version=$10 AND i.state='ESTABLISHED' AND i.identity_epoch=$8 AND a.identity_epoch=$8 AND a.identity_id=i.id AND pb.provider='TELEGRAM' AND pb.state='VERIFIED' AND pb.audience=$9 AND a.audience=$9 AND pb.provider_subject=a.provider_subject AND c.final_receipt_id=sc.final_receipt_id AND a.final_receipt_id=sc.final_receipt_id AND c.consume_receipt_id=a.consume_receipt_id")
                .bind(sid).bind(subject).bind(nomination).bind(deployment).bind(generation).bind(policy_version).bind(policy_digest).bind(epoch).bind(audience).bind(registry_version).fetch_optional(conn).await
        })).await?;
        let Some(context_ref) = context_ref else {
            return self.reject(TransactionErrorKind::AuthorityUnavailable);
        };
        Ok(CurrentNativeBootstrapSession {
            binding: self.binding(),
            record: row,
            context_ref,
        })
    }
}

impl IdentityUnitOfWork {
    /// A private selector lookup, not a locked source/authority capability.
    pub(crate) async fn bootstrap_context_for_receipt(&mut self, receipt: &str) -> Result<String> {
        let id = receipt.to_owned();
        let context: Option<String> = self
            .kernel
            .run(move |conn| {
                Box::pin(async move {
                    sqlx::query_scalar(
                        "SELECT context_id FROM identity_private.bootstrap_receipt WHERE id=$1",
                    )
                    .bind(id)
                    .fetch_optional(conn)
                    .await
                })
            })
            .await?;
        context.ok_or_else(|| TransactionError::new(TransactionErrorKind::AuthorityUnavailable))
    }
}

/// Locked current provider DATA associated with an already verified Standard
/// Tenant actor. Not a Session/authority constructor; no serde/Clone/raw fields.
pub(crate) struct CurrentTelegramProviderSubject {
    binding: UowBinding,
    subject: String,
    session: String,
    audience: String,
    epochs: super::session::SessionEpochs,
    user_id: u64,
}
impl CurrentTelegramProviderSubject {
    pub(crate) fn telegram_user_id(
        &self, actor: &crate::mfa::shared::VerifiedActor,
        uow: &IdentityUnitOfWork, clock: &DbUtc,
    ) -> Result<u64> {
        if !uow.matches_binding(&self.binding) || !uow.matches_binding(clock.binding())
            || !actor.matches_uow(uow) || actor.ensure_current(clock.value()).is_err()
            || actor.subject_id()!=self.subject || actor.session_id()!=self.session
            || actor.audience()!=self.audience || actor.epochs()!=self.epochs
            || actor.purpose()!=super::session::SessionPurpose::Standard
            || actor.scope_kind()!=super::session::SessionScopeKind::Tenant
            || actor.tenant_id().is_none()
        { return Err(TransactionError::new(TransactionErrorKind::AuthorityUnavailable)); }
        Ok(self.user_id)
    }
}
impl IdentityUnitOfWork {
    /// Sole producer: parameters contain no caller UID, identity, audience or
    /// epoch. All selectors derive from the real same-UOW verified actor.
    pub(crate) async fn current_telegram_provider_subject(
        &mut self, actor: &crate::mfa::shared::VerifiedActor, clock: &DbUtc,
    ) -> Result<CurrentTelegramProviderSubject> {
        if !actor.matches_uow(self) || !self.matches_binding(clock.binding())
            || actor.ensure_current(clock.value()).is_err()
            || actor.purpose()!=super::session::SessionPurpose::Standard
            || actor.scope_kind()!=super::session::SessionScopeKind::Tenant
            || actor.tenant_id().is_none()
        { return self.reject(TransactionErrorKind::AuthorityUnavailable); }
        let subject=actor.subject_id().to_owned(); let session=actor.session_id().to_owned();
        let audience=actor.audience().to_owned(); let tenant=actor.tenant_id().map(str::to_owned);
        let epochs=actor.epochs();
        let identity_epoch=physical_counter(&epochs.identity)?;
        let session_epoch=physical_counter(&epochs.session)?;
        let privacy_epoch=physical_counter(&epochs.privacy)?;
        let rows:Vec<String>=self.kernel.run(move|conn|Box::pin(async move {
            sqlx::query_scalar("SELECT b.provider_subject FROM dev10_identity.provider_binding b JOIN dev10_identity.internal_identity i ON i.id=b.identity_id JOIN dev10_identity.session s ON s.subject_id=i.id WHERE i.id=$1 AND s.id=$2 AND b.audience=$3 AND s.audience=$3 AND s.tenant_id=$4 AND b.provider='TELEGRAM' AND b.state='VERIFIED' AND i.state='ESTABLISHED' AND i.identity_epoch=$5 AND s.identity_epoch=$5 AND s.session_epoch=$6 AND s.privacy_epoch=$7 AND s.state='ACTIVE' AND s.purpose='STANDARD' AND s.scope_kind='TENANT' AND s.expires_at>pg_catalog.clock_timestamp() AND s.hard_expires_at>pg_catalog.clock_timestamp() AND s.last_activity_at+make_interval(secs=>s.inactivity_seconds::double precision)>pg_catalog.clock_timestamp() FOR SHARE OF b,i,s")
                .bind(subject).bind(session).bind(audience).bind(tenant).bind(identity_epoch).bind(session_epoch).bind(privacy_epoch).fetch_all(conn).await
        })).await?;
        if rows.len()!=1 { return self.reject(TransactionErrorKind::AuthorityUnavailable); }
        let value=&rows[0];
        let Some(user_id)=value.parse::<u64>().ok().filter(|v|*v>0 && v.to_string()==*value) else {
            return self.reject(TransactionErrorKind::AuthorityUnavailable);
        };
        Ok(CurrentTelegramProviderSubject{binding:self.binding(),subject:actor.subject_id().into(),session:actor.session_id().into(),audience:actor.audience().into(),epochs:actor.epochs(),user_id})
    }
}

#[cfg(all(test, feature = "ft-provisioning", target_os = "linux"))]
mod ft_refresh_tests {
    use super::*;
    use chrono::Duration;

    fn pair() -> (SessionRecord, SessionRecord) {
        let t: DateTime<Utc> = "2026-12-01T10:00:00.812345Z".parse().unwrap();
        let one = || "1".parse::<PositiveInteger>().unwrap();
        let id = |v: &str| v.to_owned().try_into().unwrap();
        let parent = SessionRecord {
            id: id("tg-session-test"),
            version: one(),
            created_at: t,
            updated_at: t,
            tenant_id: None,
            subject_id: id("subj-tg-42"),
            audience: "bot-1".into(),
            session_epoch: one(),
            expires_at: t + Duration::seconds(900),
            state: StoredSessionState::Active,
            scope_kind: SessionScopeKind::GlobalOwner,
            global_owner_id: Some(id("subj-tg-42")),
            purpose: SessionPurpose::Standard,
            bootstrap_nomination_id: None,
            last_activity_at: t,
            hard_expires_at: t + Duration::seconds(28800),
            inactivity_seconds: 900,
            authority_class: AuthorityClass::Privileged,
            access_token_hash: [1; 32],
            refresh_token_hash: [1; 32],
            credential_hash_key_version: one(),
            refresh_generation: one(),
            identity_epoch: one(),
            binding_epoch: Some(one()),
            privacy_epoch: one(),
            audience_source_kind: AudienceSourceKind::BotBinding,
            audience_binding_id: Some(id(TELEGRAM_PLATFORM_BINDING_ID)),
        };
        let child = SessionRecord {
            id: id("child"),
            tenant_id: Some(id("ft-project-a")),
            scope_kind: SessionScopeKind::Tenant,
            global_owner_id: None,
            ..parent.clone()
        };
        (parent, child)
    }

    #[test]
    fn ft_refresh_bounded_and_live_only() {
        let (mut p, mut c) = pair();
        let at = p.created_at + Duration::seconds(720);
        // A rotation alone cannot prolong an unattended project session.
        assert_eq!(ft_child_deadline(&p, &c, at, at), None);
        p.last_activity_at = at;
        p.updated_at = at;
        assert_eq!(
            ft_child_deadline(&p, &c, at, at),
            Some(at + Duration::seconds(900))
        );
        assert_eq!(ft_child_deadline(&p, &c, at, c.expires_at), None);
        assert_eq!(
            ft_child_deadline(&p, &c, at, at - Duration::seconds(1)),
            None
        );
        p.hard_expires_at = at + Duration::seconds(300);
        c.hard_expires_at = p.hard_expires_at;
        assert_eq!(ft_child_deadline(&p, &c, at, at), Some(p.hard_expires_at));
        c.hard_expires_at -= Duration::seconds(10);
        assert_eq!(ft_child_deadline(&p, &c, at, at), Some(c.hard_expires_at));
        c.expires_at -= Duration::seconds(1);
        assert_eq!(ft_child_deadline(&p, &c, at, at), None);
        c.expires_at = p.expires_at;
        c.state = StoredSessionState::Revoked;
        assert_eq!(ft_child_deadline(&p, &c, at, at), None);
        c.state = StoredSessionState::Active;
        p.state = StoredSessionState::Revoked;
        assert_eq!(ft_child_deadline(&p, &c, at, at), None);
    }

    #[test]
    fn ft_refresh_rejects_mixed_lineage() {
        let (p, c) = pair();
        let matches = |row: &SessionRecord| ft_child_matches(&p, row, "ft-project-a");
        assert!(matches(&c));
        assert!(!ft_child_matches(&p, &c, "ft-project-b"));
        let two = || "2".parse::<PositiveInteger>().unwrap();
        for bad in [
            SessionRecord {
                subject_id: "other".to_owned().try_into().unwrap(),
                ..c.clone()
            },
            SessionRecord {
                audience: "other".into(),
                ..c.clone()
            },
            SessionRecord {
                audience_binding_id: None,
                ..c.clone()
            },
            SessionRecord {
                binding_epoch: Some(two()),
                ..c.clone()
            },
            SessionRecord {
                privacy_epoch: two(),
                ..c.clone()
            },
            SessionRecord {
                identity_epoch: two(),
                ..c.clone()
            },
            SessionRecord {
                session_epoch: two(),
                ..c.clone()
            },
            SessionRecord {
                hard_expires_at: p.hard_expires_at + Duration::seconds(1),
                ..c.clone()
            },
        ] {
            assert!(!matches(&bad));
        }
    }
}
