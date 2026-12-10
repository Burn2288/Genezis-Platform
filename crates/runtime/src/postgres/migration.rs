//! Read-only schema inspection and closed migration admission.
//! An explicit debug-only harness is infrastructure, never installation authority.
#[cfg(all(feature = "dev07-isolated-harness", not(debug_assertions)))]
compile_error!("dev07-isolated-harness is forbidden in non-debug builds");
use super::PostgresConnection;
#[cfg(target_os = "linux")]
use crate::installed_release_verifier::VerifiedInstalledRelease;
use sha2::{Digest, Sha256};
use sqlx::{Connection, Row};
use std::{collections::BTreeMap, fmt};

// Read-only effects of the existing restricted grammar; never mutation authority.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum AppliedColumnType {
    BigInt,
    Integer,
    Text,
    Boolean,
}
pub(crate) struct AppliedColumnEffect {
    name: String,
    column_type: AppliedColumnType,
    not_null: bool,
    primary_key: bool,
}
impl AppliedColumnEffect {
    pub(crate) fn name(&self) -> &str {
        &self.name
    }
    pub(crate) fn column_type(&self) -> AppliedColumnType {
        self.column_type
    }
    pub(crate) fn not_null(&self) -> bool {
        self.not_null
    }
    pub(crate) fn primary_key(&self) -> bool {
        self.primary_key
    }
}
pub(crate) struct AppliedTableEffect {
    name: String,
    columns: Vec<AppliedColumnEffect>,
}
impl AppliedTableEffect {
    pub(crate) fn schema(&self) -> &str {
        "public"
    }
    pub(crate) fn name(&self) -> &str {
        &self.name
    }
    pub(crate) fn columns(&self) -> &[AppliedColumnEffect] {
        &self.columns
    }
}
fn supported_effects(sql: &[u8]) -> Result<Vec<AppliedTableEffect>> {
    parse_fixture_sql(sql).map(|(_, tables)| tables)
}
// One admission for execution and observation: never let PostgreSQL truncate a
// name or execute effects that the retained-prefix observer cannot represent.
fn validate_fixture_effects(tables: &[AppliedTableEffect]) -> Result<()> {
    let mut names = std::collections::BTreeSet::new();
    for table in tables {
        if table.columns.len() > 256 {
            return Err(MigrationError::UnsupportedSql);
        }
        if table.name.len() > 63 || !names.insert(table.name.as_str()) {
            return Err(MigrationError::UnsupportedSql);
        }
        let mut columns = std::collections::BTreeSet::new();
        let mut keys = 0;
        for column in &table.columns {
            if column.name.len() > 63 || !columns.insert(column.name.as_str()) {
                return Err(MigrationError::UnsupportedSql);
            }
            keys += usize::from(column.primary_key);
        }
        if keys > 1 {
            return Err(MigrationError::UnsupportedSql);
        }
    }
    Ok(())
}
#[cfg(target_os = "linux")]
pub(crate) struct ObservationBinding {
    identity: std::sync::Arc<()>,
}
#[cfg(target_os = "linux")]
pub(crate) struct VerifiedAppliedPrefix<'release> {
    _release: &'release VerifiedInstalledRelease,
    schema: SchemaInspection,
    tables: Vec<AppliedTableEffect>,
    bootstrap: bool,
}
#[cfg(target_os = "linux")]
impl VerifiedAppliedPrefix<'_> {
    pub(crate) fn schema(&self) -> &SchemaInspection {
        &self.schema
    }
    pub(crate) fn has_bootstrap(&self) -> bool {
        self.bootstrap
    }
    pub(crate) fn tables(&self) -> &[AppliedTableEffect] {
        &self.tables
    }
}
#[cfg(target_os = "linux")]
pub(crate) struct SchemaObservation<'release> {
    connection: PostgresConnection,
    release: &'release VerifiedInstalledRelease,
    deadline: tokio::time::Instant,
    binding: ObservationBinding,
    key: i64,
    transaction: bool,
    fenced: bool,
    prefix: Option<VerifiedAppliedPrefix<'release>>,
}
#[cfg(target_os = "linux")]
impl<'release> SchemaObservation<'release> {
    pub(crate) async fn begin(
        connection: PostgresConnection,
        release: &'release VerifiedInstalledRelease,
        deadline: tokio::time::Instant,
    ) -> Result<Self> {
        // Ownership precedes the first await, including acquisition cancellation.
        let mut scope = Self {
            connection,
            release,
            deadline,
            binding: ObservationBinding {
                identity: std::sync::Arc::new(()),
            },
            key: lock_key(release.deployment_id()),
            transaction: false,
            fenced: false,
            prefix: None,
        };
        let result = tokio::time::timeout_at(deadline, async {
            let key = scope.key;
            let acquired: bool =
                sqlx::query_scalar("SELECT pg_catalog.pg_try_advisory_lock_shared($1)")
                    .bind(key)
                    .fetch_one(scope.connection_mut()?)
                    .await
                    .map_err(storage)?;
            if !acquired {
                return Err(MigrationError::InProgress);
            }
            scope.fenced = true;
            // Fence acquired BEFORE BEGIN/first retained MVCC snapshot.
            sqlx::query("BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY")
                .execute(scope.connection_mut()?)
                .await
                .map_err(storage)?;
            scope.transaction = true;
            sqlx::query("SET LOCAL search_path=pg_catalog")
                .execute(scope.connection_mut()?)
                .await
                .map_err(storage)?;
            Ok(())
        })
        .await
        .unwrap_or(Err(MigrationError::StorageUnavailable));
        match result {
            Ok(()) => Ok(scope),
            Err(error) => {
                // Even ambiguous acquisition/BEGIN errors consume and close socket.
                let cleaned = scope.close().await;
                if cleaned.is_err() {
                    Err(MigrationError::StorageUnavailable)
                } else {
                    Err(error)
                }
            }
        }
    }
    pub(crate) fn connection_mut(&mut self) -> Result<&mut sqlx::PgConnection> {
        if tokio::time::Instant::now() >= self.deadline {
            return Err(MigrationError::StorageUnavailable);
        }
        self.connection
            .connection_mut()
            .map_err(|_| MigrationError::StorageUnavailable)
    }
    pub(crate) fn binding(&self) -> ObservationBinding {
        ObservationBinding {
            identity: std::sync::Arc::clone(&self.binding.identity),
        }
    }
    pub(crate) fn matches_binding(&self, binding: &ObservationBinding) -> bool {
        std::sync::Arc::ptr_eq(&self.binding.identity, &binding.identity)
    }
    pub(crate) async fn verify_applied_prefix(&mut self) -> Result<()> {
        self.prefix = None;
        let deadline = self.deadline;
        tokio::time::timeout_at(deadline, async {
            let release = self.release;
            let schema = inspect_connection(self.connection_mut()?, release, false).await?;
            schema.require_serve_compatible()?;
            let mut tables = Vec::new();
            let mut bootstrap = false;
            let mut names = std::collections::BTreeSet::new();
            // Complete verified inventory, not just this release's permission suffix.
            for step in release.release().integrity().numbered_sql() {
                if step.sequence() <= schema.current_version() {
                    // This separately represented private schema is admitted
                    // ONLY by exact signed bytes and actual same-snapshot gate.
                    // No generic grammar extension or arbitrary schema allowance.
                    if step.sql_bytes()
                        == crate::identity::bootstrap_storage::MIGRATION_SQL.as_bytes()
                    {
                        if bootstrap
                            || !super::inspection::observe_bootstrap_catalog(self.connection_mut()?)
                                .await
                                .map_err(|_| MigrationError::InvalidLedger)?
                        {
                            return Err(MigrationError::InvalidLedger);
                        }
                        bootstrap = true;
                        continue;
                    }
                    for table in supported_effects(step.sql_bytes())? {
                        if !names.insert(table.name.clone()) {
                            return Err(MigrationError::UnsupportedSql);
                        }
                        tables.push(table);
                    }
                }
            }
            self.prefix = Some(VerifiedAppliedPrefix {
                _release: release,
                schema,
                tables,
                bootstrap,
            });
            Ok(())
        })
        .await
        .unwrap_or(Err(MigrationError::StorageUnavailable))
    }
    pub(crate) fn applied_prefix(&self) -> Result<&VerifiedAppliedPrefix<'release>> {
        if tokio::time::Instant::now() >= self.deadline {
            return Err(MigrationError::StorageUnavailable);
        }
        self.prefix.as_ref().ok_or(MigrationError::InvalidLedger)
    }
    pub(crate) async fn close(mut self) -> Result<()> {
        self.prefix = None;
        let deadline = self.deadline;
        let mut failed = false;
        if self.transaction {
            let result = tokio::time::timeout_at(deadline, async {
                sqlx::query("ROLLBACK")
                    .execute(self.connection_mut()?)
                    .await
                    .map_err(storage)?;
                Ok::<_, MigrationError>(())
            })
            .await;
            failed |= !matches!(result, Ok(Ok(())));
        }
        if self.fenced {
            let key = self.key;
            let result = tokio::time::timeout_at(deadline, async {
                sqlx::query_scalar::<_, bool>("SELECT pg_catalog.pg_advisory_unlock_shared($1)")
                    .bind(key)
                    .fetch_one(self.connection_mut()?)
                    .await
                    .map_err(storage)
            })
            .await;
            failed |= !matches!(result, Ok(Ok(true)));
        }
        // Consuming close attempted even if rollback/unlock failed. Cancellation
        // drops the owned driver; backend releases when it observes disconnect.
        let closed = tokio::time::timeout_at(deadline, self.connection.close()).await;
        if failed || !matches!(closed, Ok(Ok(()))) {
            Err(MigrationError::StorageUnavailable)
        } else {
            Ok(())
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MigrationState {
    Empty,
    Applied,
    InProgress,
    StaleNeedsInspection,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MigrationError {
    StorageUnavailable,
    InvalidLedger,
    UnknownVersion,
    SequenceGap,
    ChecksumDrift,
    InvalidTimestamp,
    InProgress,
    StaleNeedsInspection,
    IncompatibleSchema,
    MissingTrustedHistory,
    NonTransactional,
    TransactionControl,
    UnsupportedSql,
    LockTimeout,
    SqlFailed,
    AuthorityUnavailable,
}
impl fmt::Display for MigrationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "MIGRATION_INVALID:{self:?}")
    }
}
impl std::error::Error for MigrationError {}
type Result<T> = std::result::Result<T, MigrationError>;
#[derive(Debug)]
pub struct SchemaInspection {
    current_version: u64,
    state: MigrationState,
    compatible: bool,
}
impl SchemaInspection {
    pub fn current_version(&self) -> u64 {
        self.current_version
    }
    pub fn state(&self) -> MigrationState {
        self.state
    }
    pub fn require_serve_compatible(&self) -> Result<()> {
        match self.state {
            MigrationState::InProgress => Err(MigrationError::InProgress),
            MigrationState::StaleNeedsInspection => Err(MigrationError::StaleNeedsInspection),
            _ if self.current_version == 0 || !self.compatible => {
                Err(MigrationError::IncompatibleSchema)
            }
            _ => Ok(()),
        }
    }
}
struct LedgerRow {
    version: i64,
    checksum: String,
    release_id: String,
    started: Option<i64>,
    finished: Option<i64>,
    status: String,
}
struct KnownStep<'a> {
    sequence: u64,
    checksum: &'a str,
    transactional: bool,
    sql: &'a [u8],
}
fn lock_key(deployment: &str) -> i64 {
    let mut h = Sha256::new();
    h.update(b"genezis.advisory.v1\0");
    for value in [deployment.as_bytes(), b"schema-migration-v1".as_slice()] {
        h.update((value.len() as u64).to_be_bytes());
        h.update(value);
    }
    i64::from_be_bytes(h.finalize()[..8].try_into().expect("fixed SHA256 prefix"))
}
fn hex64(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|c| c.is_ascii_digit() || matches!(c, b'a'..=b'f'))
}
fn evaluate(
    rows: Vec<LedgerRow>,
    known: &[KnownStep<'_>],
    now: i64,
    live_lock: bool,
    compatible: impl Fn(u64) -> bool,
) -> Result<SchemaInspection> {
    let mut inventory = BTreeMap::new();
    for step in known {
        if step.sequence == 0
            || !hex64(step.checksum)
            || inventory.insert(step.sequence, step).is_some()
        {
            return Err(MigrationError::InvalidLedger);
        }
        if !step.transactional {
            return Err(MigrationError::NonTransactional);
        }
        if format!("{:x}", Sha256::digest(step.sql)) != step.checksum {
            return Err(MigrationError::ChecksumDrift);
        }
    }
    let mut ordered = BTreeMap::new();
    for row in rows {
        let version = u64::try_from(row.version)
            .ok()
            .filter(|v| *v > 0)
            .ok_or(MigrationError::InvalidLedger)?;
        if ordered.insert(version, row).is_some() {
            return Err(MigrationError::InvalidLedger);
        }
    }
    let mut current = 0u64;
    let mut previous_finish = None;
    let mut state = MigrationState::Empty;
    for (version, row) in ordered {
        let next = current.checked_add(1).ok_or(MigrationError::SequenceGap)?;
        if version != next
            || matches!(
                state,
                MigrationState::InProgress | MigrationState::StaleNeedsInspection
            )
        {
            return Err(MigrationError::SequenceGap);
        }
        let step = inventory
            .get(&version)
            .ok_or(MigrationError::MissingTrustedHistory)?;
        if !hex64(&row.checksum) || row.checksum != step.checksum {
            return Err(MigrationError::ChecksumDrift);
        }
        genezis_contracts::OpaqueId::try_from(row.release_id)
            .map_err(|_| MigrationError::InvalidLedger)?;
        let started = row.started.ok_or(MigrationError::InvalidTimestamp)?;
        if started > now || previous_finish.is_some_and(|p| started < p) {
            return Err(MigrationError::InvalidTimestamp);
        }
        match row.status.as_str() {
            "APPLIED" => {
                let finished = row.finished.ok_or(MigrationError::InvalidTimestamp)?;
                if finished < started || finished > now {
                    return Err(MigrationError::InvalidTimestamp);
                }
                previous_finish = Some(finished);
                current = version;
                state = MigrationState::Applied;
            }
            "IN_PROGRESS" => {
                if row.finished.is_some() {
                    return Err(MigrationError::InvalidTimestamp);
                }
                state = if live_lock {
                    MigrationState::InProgress
                } else {
                    MigrationState::StaleNeedsInspection
                };
            }
            _ => return Err(MigrationError::InvalidLedger),
        }
    }
    if live_lock
        && !matches!(
            state,
            MigrationState::InProgress | MigrationState::StaleNeedsInspection
        )
    {
        // Uncommitted IN_PROGRESS rows are invisible to other sessions. The
        // actual live coordinator lock must block startup even in that window.
        state = MigrationState::InProgress;
    }
    Ok(SchemaInspection {
        current_version: current,
        state,
        compatible: compatible(current),
    })
}
fn storage(_: sqlx::Error) -> MigrationError {
    MigrationError::StorageUnavailable
}
async fn matching_lock(tx: &mut sqlx::PgConnection, key: i64) -> Result<bool> {
    sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_catalog.pg_locks WHERE locktype='advisory' AND database=(SELECT oid FROM pg_catalog.pg_database WHERE datname=pg_catalog.current_database()) AND classid::bigint=$1 AND objid::bigint=$2 AND objsubid=1 AND granted AND mode='ExclusiveLock')")
        .bind(((key as u64)>>32) as i64).bind(((key as u64)&0xffff_ffff) as i64).fetch_one(&mut *tx).await.map_err(storage)
}

#[cfg(target_os = "linux")]
async fn inspect_connection(
    tx: &mut sqlx::PgConnection,
    verified: &VerifiedInstalledRelease,
    owns_migration_lock: bool,
) -> Result<SchemaInspection> {
    let integrity = verified.release().integrity();
    let known: Vec<_> = integrity
        .numbered_sql()
        .iter()
        .map(|m| KnownStep {
            sequence: m.sequence(),
            checksum: m.checksum(),
            transactional: m.transactional(),
            sql: m.sql_bytes(),
        })
        .collect();
    let exists: bool =
        sqlx::query_scalar("SELECT pg_catalog.to_regclass('public.schema_migrations') IS NOT NULL")
            .fetch_one(&mut *tx)
            .await
            .map_err(storage)?;
    if !exists {
        let unexpected:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_catalog.pg_class c JOIN pg_catalog.pg_namespace n ON n.oid=c.relnamespace WHERE n.nspname NOT IN ('pg_catalog','information_schema') AND n.nspname NOT LIKE 'pg_toast%' AND n.nspname NOT LIKE 'pg_temp%' AND c.relkind IN ('r','p','v','m','S','f'))").fetch_one(&mut *tx).await.map_err(storage)?;
        if unexpected {
            return Err(MigrationError::InvalidLedger);
        }
        return Ok(SchemaInspection {
            current_version: 0,
            state: MigrationState::Empty,
            compatible: false,
        });
    }
    let lineage =
        sqlx::query("SELECT deployment_id,phase0_checksum FROM public.bootstrap_metadata")
            .fetch_all(&mut *tx)
            .await
            .map_err(storage)?;
    if lineage.len() != 1
        || lineage[0]
            .try_get::<String, _>("deployment_id")
            .map_err(storage)?
            != verified.deployment_id()
        || lineage[0]
            .try_get::<String, _>("phase0_checksum")
            .map_err(storage)?
            != integrity.phase0_checksum()
    {
        return Err(MigrationError::InvalidLedger);
    }
    let limit = i64::try_from(known.len())
        .ok()
        .and_then(|n| n.checked_add(1))
        .ok_or(MigrationError::InvalidLedger)?;
    let raw=sqlx::query("SELECT version,checksum::text,release_id,pg_catalog.isfinite(started_at) AS started_finite,(finished_at IS NULL OR pg_catalog.isfinite(finished_at)) AS finished_finite,CASE WHEN pg_catalog.isfinite(started_at) THEN (extract(epoch FROM started_at)*1000000)::bigint END AS started,CASE WHEN pg_catalog.isfinite(finished_at) THEN (extract(epoch FROM finished_at)*1000000)::bigint END AS finished,status FROM public.schema_migrations ORDER BY version LIMIT $1")
        .bind(limit).fetch_all(&mut *tx).await.map_err(storage)?;
    if raw.len() > known.len() {
        return Err(MigrationError::MissingTrustedHistory);
    }
    let mut rows = Vec::new();
    rows.try_reserve(raw.len())
        .map_err(|_| MigrationError::StorageUnavailable)?;
    for r in raw {
        if r.try_get::<Option<bool>, _>("started_finite")
            .map_err(storage)?
            != Some(true)
            || r.try_get::<Option<bool>, _>("finished_finite")
                .map_err(storage)?
                != Some(true)
        {
            return Err(MigrationError::InvalidTimestamp);
        }
        rows.push(LedgerRow {
            version: r.try_get("version").map_err(storage)?,
            checksum: r.try_get("checksum").map_err(storage)?,
            release_id: r.try_get("release_id").map_err(storage)?,
            started: r.try_get("started").map_err(storage)?,
            finished: r.try_get("finished").map_err(storage)?,
            status: r.try_get("status").map_err(storage)?,
        });
    }
    let now: i64 = sqlx::query_scalar(
        "SELECT (extract(epoch FROM pg_catalog.clock_timestamp())*1000000)::bigint",
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(storage)?;
    let live =
        !owns_migration_lock && matching_lock(tx, lock_key(verified.deployment_id())).await?;
    evaluate(rows, &known, now, live, |v| {
        v >= integrity.migration_plan().from_schema
            && integrity.schema_min().compare_u64(v) != std::cmp::Ordering::Greater
            && integrity.schema_max().compare_u64(v) != std::cmp::Ordering::Less
    })
}
#[cfg(target_os = "linux")]
async fn inspect_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    verified: &VerifiedInstalledRelease,
    owns_migration_lock: bool,
) -> Result<SchemaInspection> {
    inspect_connection(&mut *tx, verified, owns_migration_lock).await
}

#[cfg(target_os = "linux")]
pub(crate) async fn inspect_schema(
    connection: &mut PostgresConnection,
    verified: &VerifiedInstalledRelease,
) -> Result<SchemaInspection> {
    let raw = connection
        .connection_mut()
        .map_err(|_| MigrationError::StorageUnavailable)?;
    let mut tx = raw.begin().await.map_err(storage)?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
    sqlx::query("SET LOCAL search_path=pg_catalog")
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
    let result = inspect_tx(&mut tx, verified, false).await;
    tx.rollback().await.map_err(storage)?;
    result
}
#[cfg(target_os = "linux")]
pub(crate) async fn apply_next(
    _connection: &mut PostgresConnection,
    _verified: &VerifiedInstalledRelease,
) -> Result<SchemaInspection> {
    Err(MigrationError::AuthorityUnavailable)
}

/// Explicit maintenance operation, never called by startup. Installation
/// signature AND live independent OP ConfigMigrate authority are required.
/// The only executable payload here is the exact new empty private schema;
/// arbitrary signed SQL continues through its own historical admission path.
#[cfg(target_os = "linux")]
pub async fn apply_signed_bootstrap(
    connection: &mut PostgresConnection,
    authorization_path: &std::path::Path,
    release_trust_path: &std::path::Path,
    op_authority_store_path: &std::path::Path,
    auth: &crate::core_ops::migrate::MigrateAuth,
) -> Result<SchemaInspection> {
    use crate::{
        core_ops::migrate::{MIGRATE_ADVISORY_LOCK_KEY, verify_migrate_authority},
        identity::bootstrap_storage::MIGRATION_SQL,
        installed_release_verifier::verify_installed_release_identity,
        release_authorization::TrustedTime,
    };
    let verified = verify_installed_release_identity(authorization_path, release_trust_path)
        .map_err(|_| MigrationError::MissingTrustedHistory)?;
    let integrity = verified.release().integrity();
    let plan = integrity.migration_plan();
    // One authorized step per call/proof, with the complete signed history still
    // inspected by inspect_tx. No filename or runtime flag selects SQL bytes.
    if plan.migrations.len() != 1
        || plan.migration_target != integrity.migration_target()
        || plan.from_schema.checked_add(1) != Some(plan.migration_target)
    {
        return Err(MigrationError::UnsupportedSql);
    }
    let selected = &plan.migrations[0];
    let step = integrity
        .numbered_sql()
        .iter()
        .find(|m| m.sequence() == selected.sequence && m.path() == selected.path)
        .ok_or(MigrationError::MissingTrustedHistory)?;
    if selected.sequence != plan.migration_target
        || !selected.transactional
        || !step.transactional()
    {
        return Err(MigrationError::NonTransactional);
    }
    let checksum = format!("{:x}", Sha256::digest(MIGRATION_SQL.as_bytes()));
    if step.sql_bytes() != MIGRATION_SQL.as_bytes()
        || step.checksum() != checksum
        || selected.sha256 != checksum
    {
        return Err(MigrationError::ChecksumDrift);
    }
    let raw = connection
        .connection_mut()
        .map_err(|_| MigrationError::StorageUnavailable)?;
    let mut tx = raw.begin().await.map_err(storage)?;
    let work: Result<SchemaInspection> = async {
        sqlx::query("SET LOCAL search_path=public").execute(&mut *tx).await.map_err(sql_error)?;
        sqlx::query("SET LOCAL lock_timeout='30s'").execute(&mut *tx).await.map_err(sql_error)?;
        sqlx::query("SET LOCAL statement_timeout='30s'").execute(&mut *tx).await.map_err(sql_error)?;
        // Same OP maintenance fence as core_ops::migrate, then the existing
        // deployment lane shared by startup observation and migration inspection.
        sqlx::query("SELECT pg_catalog.pg_advisory_xact_lock($1)")
            .bind(MIGRATE_ADVISORY_LOCK_KEY).execute(&mut *tx).await.map_err(sql_error)?;
        acquire(&mut tx, lock_key(verified.deployment_id())).await?;
        let before = inspect_tx(&mut tx, &verified, true).await?;
        // This is maintenance of an installed lineage, never phase-0 install
        // permission or a restore barrier bypass; no READY marker is written.
        let state: String = sqlx::query_scalar("SELECT state FROM public.bootstrap_metadata WHERE deployment_id=$1")
            .bind(verified.deployment_id()).fetch_one(&mut *tx).await.map_err(storage)?;
        if !matches!(state.as_str(), "INSTALLED" | "MIGRATING" | "READY") {
            return Err(MigrationError::AuthorityUnavailable);
        }
        match before.state() {
            MigrationState::InProgress => return Err(MigrationError::InProgress),
            MigrationState::StaleNeedsInspection => return Err(MigrationError::StaleNeedsInspection),
            _ => {},
        }
        let now: i64 = sqlx::query_scalar("SELECT floor(extract(epoch FROM pg_catalog.clock_timestamp()))::bigint")
            .fetch_one(&mut *tx).await.map_err(storage)?;
        // Do not accept the freely serializable VerifiedOpAuthority DTO as a
        // capability. Invoke the actual persisted OP verifier ourselves.
        verify_migrate_authority(auth,op_authority_store_path,integrity.release_id(),
            plan.migration_target,verified.deployment_id(),now,false)
            .map_err(|_|MigrationError::AuthorityUnavailable)?;
        let next = next_plan_sequence(before.current_version(),plan.from_schema,plan.migration_target)?;
        if next.is_none() {
            let shape = super::inspection::observe_bootstrap_catalog(&mut *tx).await
                .map_err(|_|MigrationError::InvalidLedger)?;
            if !shape { return Err(MigrationError::InvalidLedger); }
            before.require_serve_compatible()?;
            return Ok(before);
        }
        if before.current_version() > 0 { before.require_serve_compatible()?; }
        if next != Some(step.sequence())
            || integrity.schema_min().compare_u64(step.sequence()) == std::cmp::Ordering::Greater
            || integrity.schema_max().compare_u64(step.sequence()) == std::cmp::Ordering::Less {
            return Err(MigrationError::IncompatibleSchema);
        }
        let version = i64::try_from(step.sequence()).map_err(|_|MigrationError::InvalidLedger)?;
        sqlx::query("INSERT INTO public.schema_migrations(version,checksum,release_id,started_at,finished_at,status) VALUES($1,$2,$3,pg_catalog.clock_timestamp(),NULL,'IN_PROGRESS')")
            .bind(version).bind(&checksum).bind(integrity.release_id()).execute(&mut *tx).await.map_err(sql_error)?;
        // Execute the retained signed artifact bytes, not a path reread or the
        // compiled constant. Equality above is a closed admission, not a seed.
        let sql = std::str::from_utf8(step.sql_bytes()).map_err(|_|MigrationError::UnsupportedSql)?;
        sqlx::raw_sql(sql).execute(&mut *tx).await.map_err(sql_error)?;
        let count: i64 = sqlx::query_scalar("SELECT (SELECT count(*) FROM identity_private.bootstrap_telegram_context)+(SELECT count(*) FROM identity_private.bootstrap_telegram_admission)+(SELECT count(*) FROM identity_private.bootstrap_receipt)+(SELECT count(*) FROM identity_private.bootstrap_assertion_use)+(SELECT count(*) FROM identity_private.bootstrap_session_consume)+(SELECT count(*) FROM identity_private.bootstrap_source_mutation)")
            .fetch_one(&mut *tx).await.map_err(storage)?;
        if count != 0 { return Err(MigrationError::InvalidLedger); }
        let changed = sqlx::query("UPDATE public.schema_migrations SET finished_at=pg_catalog.clock_timestamp(),status='APPLIED' WHERE version=$1 AND checksum=$2 AND release_id=$3 AND status='IN_PROGRESS'")
            .bind(version).bind(&checksum).bind(integrity.release_id()).execute(&mut *tx).await.map_err(sql_error)?;
        if changed.rows_affected()!=1 { return Err(MigrationError::InvalidLedger); }
        let shape = super::inspection::observe_bootstrap_catalog(&mut *tx).await
            .map_err(|_|MigrationError::InvalidLedger)?;
        if !shape { return Err(MigrationError::InvalidLedger); }
        let result = inspect_tx(&mut tx,&verified,true).await?;
        result.require_serve_compatible()?;
        // Re-run the actual installed custody/signature/current registry verifier
        // after SQL and lock waits; a previously valid in-memory release is not
        // proof of today's trusted files. Refuse any selected-release change.
        let fresh = verify_installed_release_identity(authorization_path,release_trust_path)
            .map_err(|_|MigrationError::MissingTrustedHistory)?;
        let fi = fresh.release().integrity();
        if fresh.deployment_id()!=verified.deployment_id()
            || fi.release_manifest_sha256()!=integrity.release_manifest_sha256()
            || fi.migration_plan_sha256()!=integrity.migration_plan_sha256()
            || fi.phase0_checksum()!=integrity.phase0_checksum()
            || fi.release_id()!=integrity.release_id() {
            return Err(MigrationError::ChecksumDrift);
        }
        let (now, stamp): (i64,String) = sqlx::query_as("SELECT floor(extract(epoch FROM pg_catalog.clock_timestamp()))::bigint,to_char(pg_catalog.clock_timestamp() AT TIME ZONE 'UTC','YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"')")
            .fetch_one(&mut *tx).await.map_err(storage)?;
        fresh.release().recheck_at(TrustedTime::KnownUtc(&stamp))
            .map_err(|_|MigrationError::AuthorityUnavailable)?;
        // Recheck all current OP epochs/roster/approval/proof expiry and consume
        // this step's single-use proof only after its SQL has succeeded. OP's
        // persisted proof may remain consumed if DB commit fails: fail closed,
        // never claim rollback/retry as a successful maintenance operation.
        verify_migrate_authority(auth,op_authority_store_path,integrity.release_id(),
            plan.migration_target,verified.deployment_id(),now,true)
            .map_err(|_|MigrationError::AuthorityUnavailable)?;
        Ok(result)
    }.await;
    match work {
        Ok(value) => {
            tx.commit().await.map_err(sql_error)?;
            Ok(value)
        }
        Err(error) => {
            tx.rollback().await.map_err(storage)?;
            Err(error)
        }
    }
}

#[cfg(test)]
#[path = "migration_tests.rs"]
mod tests;

#[derive(Debug, PartialEq, Eq)]
enum Token {
    Word(String),
    Quoted,
    Literal,
    Punct(u8),
}
/// Lexer understands strings, quoted identifiers, dollar quotes and nested
/// comments. Unsupported constructs are tokenized then denied, never stripped
/// in a way that could turn transaction control into permitted SQL.
fn lex(sql: &str) -> Result<Vec<Token>> {
    let b = sql.as_bytes();
    let mut i = 0;
    let mut out = Vec::new();
    while i < b.len() {
        if b[i].is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b[i..].starts_with(b"--") {
            i += 2;
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b[i..].starts_with(b"/*") {
            i += 2;
            let mut depth = 1usize;
            while i < b.len() && depth > 0 {
                if b[i..].starts_with(b"/*") {
                    depth = depth.checked_add(1).ok_or(MigrationError::UnsupportedSql)?;
                    i += 2;
                } else if b[i..].starts_with(b"*/") {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            if depth != 0 {
                return Err(MigrationError::UnsupportedSql);
            }
            continue;
        }
        if matches!(b[i], b'\'' | b'"') {
            let quote = b[i];
            i += 1;
            let mut closed = false;
            while i < b.len() {
                if b[i] == b'\\' {
                    return Err(MigrationError::UnsupportedSql);
                }
                if b[i] == quote {
                    i += 1;
                    if i < b.len() && b[i] == quote {
                        i += 1;
                        continue;
                    }
                    closed = true;
                    break;
                }
                i += 1;
            }
            if !closed {
                return Err(MigrationError::UnsupportedSql);
            }
            out.push(if quote == b'\'' {
                Token::Literal
            } else {
                Token::Quoted
            });
            continue;
        }
        if b[i] == b'$' {
            let start = i;
            i += 1;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            if i >= b.len() || b[i] != b'$' {
                return Err(MigrationError::UnsupportedSql);
            }
            i += 1;
            let tag = &b[start..i];
            let found = b[i..]
                .windows(tag.len())
                .position(|w| w == tag)
                .ok_or(MigrationError::UnsupportedSql)?;
            i += found + tag.len();
            out.push(Token::Literal);
            continue;
        }
        if b[i].is_ascii_alphabetic() || b[i] == b'_' {
            let start = i;
            i += 1;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            out.push(Token::Word(sql[start..i].to_ascii_lowercase()));
            continue;
        }
        if b"(),.;".contains(&b[i]) {
            out.push(Token::Punct(b[i]));
            i += 1;
            continue;
        }
        return Err(MigrationError::UnsupportedSql);
    }
    Ok(out)
}
fn word(tokens: &[Token], i: usize, expected: &str) -> bool {
    matches!(tokens.get(i),Some(Token::Word(s)) if s==expected)
}
fn identifier(tokens: &[Token], i: usize) -> bool {
    matches!(tokens.get(i),Some(Token::Word(s)) if !matches!(s.as_str(),"begin"|"commit"|"rollback"|"end"|"savepoint"|"release"|"abort"|"prepare"|"transaction"|"set"))
}
fn parse_fixture_sql(sql: &[u8]) -> Result<(&str, Vec<AppliedTableEffect>)> {
    let sql = std::str::from_utf8(sql).map_err(|_| MigrationError::UnsupportedSql)?;
    let t = lex(sql)?;
    for token in &t {
        if let Token::Word(s) = token {
            if matches!(
                s.as_str(),
                "begin"
                    | "start"
                    | "commit"
                    | "rollback"
                    | "abort"
                    | "end"
                    | "savepoint"
                    | "release"
                    | "prepare"
            ) {
                return Err(MigrationError::TransactionControl);
            }
        }
    }
    let mut i = 0;
    let mut count = 0;
    let mut tables = Vec::new();
    while i < t.len() {
        if !word(&t, i, "create") || !word(&t, i + 1, "table") {
            return Err(MigrationError::UnsupportedSql);
        }
        i += 2;
        if word(&t, i, "public") && t.get(i + 1) == Some(&Token::Punct(b'.')) {
            i += 2;
        }
        if !matches!(t.get(i),Some(Token::Word(s)) if s.starts_with("dev07_fixture_") && s.len()>14)
        {
            return Err(MigrationError::UnsupportedSql);
        }
        let name = match &t[i] {
            Token::Word(s) => s.clone(),
            _ => unreachable!(),
        };
        let mut columns = Vec::new();
        i += 1;
        if t.get(i) != Some(&Token::Punct(b'(')) {
            return Err(MigrationError::UnsupportedSql);
        }
        i += 1;
        loop {
            if !identifier(&t, i) {
                return Err(MigrationError::UnsupportedSql);
            }
            let column_name = match &t[i] {
                Token::Word(s) => s.clone(),
                _ => unreachable!(),
            };
            i += 1;
            if !matches!(t.get(i),Some(Token::Word(s)) if matches!(s.as_str(),"bigint"|"integer"|"text"|"boolean"))
            {
                return Err(MigrationError::UnsupportedSql);
            }
            let column_type = match &t[i] {
                Token::Word(s) => match s.as_str() {
                    "bigint" => AppliedColumnType::BigInt,
                    "integer" => AppliedColumnType::Integer,
                    "text" => AppliedColumnType::Text,
                    _ => AppliedColumnType::Boolean,
                },
                _ => unreachable!(),
            };
            let mut primary_key = false;
            let mut not_null = false;
            i += 1;
            if word(&t, i, "primary") && word(&t, i + 1, "key") {
                primary_key = true;
                i += 2;
            }
            if word(&t, i, "not") && word(&t, i + 1, "null") {
                not_null = true;
                i += 2;
            }
            columns.push(AppliedColumnEffect {
                name: column_name,
                column_type,
                not_null: not_null || primary_key,
                primary_key,
            });
            match t.get(i) {
                Some(Token::Punct(b',')) => {
                    i += 1;
                }
                Some(Token::Punct(b')')) => {
                    i += 1;
                    break;
                }
                _ => return Err(MigrationError::UnsupportedSql),
            }
        }
        tables.push(AppliedTableEffect { name, columns });
        count += 1;
        if i < t.len() {
            if t.get(i) != Some(&Token::Punct(b';')) {
                return Err(MigrationError::UnsupportedSql);
            }
            i += 1;
        }
    }
    if count == 0 {
        return Err(MigrationError::UnsupportedSql);
    }
    validate_fixture_effects(&tables)?;
    Ok((sql, tables))
}
fn fixture_sql(sql: &[u8]) -> Result<&str> {
    parse_fixture_sql(sql).map(|(sql, _)| sql)
}
fn next_plan_sequence(current: u64, from: u64, target: u64) -> Result<Option<u64>> {
    if current < from {
        return Err(MigrationError::SequenceGap);
    }
    if current > target {
        return Err(MigrationError::MissingTrustedHistory);
    }
    if current == target {
        return Ok(None);
    }
    current
        .checked_add(1)
        .map(Some)
        .ok_or(MigrationError::SequenceGap)
}
fn sql_error(error: sqlx::Error) -> MigrationError {
    if error
        .as_database_error()
        .and_then(|e| e.code())
        .is_some_and(|c| c == "55P03")
    {
        MigrationError::LockTimeout
    } else {
        MigrationError::SqlFailed
    }
}
async fn acquire(tx: &mut sqlx::Transaction<'_, sqlx::Postgres>, key: i64) -> Result<()> {
    sqlx::query("SET LOCAL lock_timeout='30s'")
        .execute(&mut **tx)
        .await
        .map_err(sql_error)?;
    sqlx::query("SELECT pg_catalog.pg_advisory_xact_lock($1)")
        .bind(key)
        .execute(&mut **tx)
        .await
        .map_err(sql_error)?;
    Ok(())
}

#[cfg(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
pub mod isolated {
    use super::*;
    /// A signed fixture release verified by the SAME installed verification.
    /// This does not carry installation/maintenance authority.
    pub struct FixtureRelease {
        verified: VerifiedInstalledRelease,
    }
    impl fmt::Debug for FixtureRelease {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("FixtureRelease([redacted; isolated only])")
        }
    }
    pub fn verify_fixture_release(
        authorization: &std::path::Path,
        release_trust: &std::path::Path,
    ) -> Result<FixtureRelease> {
        crate::installed_release_verifier::verify_installed_release_identity(
            authorization,
            release_trust,
        )
        .map(|verified| FixtureRelease { verified })
        .map_err(|_| MigrationError::MissingTrustedHistory)
    }
    pub async fn inspect_fixture(
        connection: &mut PostgresConnection,
        release: &FixtureRelease,
    ) -> Result<SchemaInspection> {
        inspect_schema(connection, &release.verified).await
    }
    pub async fn production_denial_fixture(
        connection: &mut PostgresConnection,
        release: &FixtureRelease,
    ) -> Result<SchemaInspection> {
        apply_next(connection, &release.verified).await
    }
    pub struct FixtureLock<'a> {
        tx: sqlx::Transaction<'a, sqlx::Postgres>,
    }
    impl FixtureLock<'_> {
        pub async fn release(self) -> Result<()> {
            self.tx.rollback().await.map_err(storage)
        }
    }
    /// Actual fixed-lane transaction lock. No arbitrary key or timeout input.
    pub async fn acquire_fixture_lock<'a>(
        connection: &'a mut PostgresConnection,
        release: &FixtureRelease,
    ) -> Result<FixtureLock<'a>> {
        let raw = connection
            .connection_mut()
            .map_err(|_| MigrationError::StorageUnavailable)?;
        let mut tx = raw.begin().await.map_err(storage)?;
        if let Err(e) = acquire(&mut tx, lock_key(release.verified.deployment_id())).await {
            tx.rollback().await.map_err(storage)?;
            return Err(e);
        }
        Ok(FixtureLock { tx })
    }
    pub async fn apply_next_fixture(
        connection: &mut PostgresConnection,
        release: &FixtureRelease,
    ) -> Result<SchemaInspection> {
        let verified = &release.verified;
        let integrity = verified.release().integrity();
        // Reject unrecognized SQL/nontransactional work before any TX/lock.
        let plan = integrity.migration_plan();
        if plan.migration_target != integrity.migration_target() {
            return Err(MigrationError::InvalidLedger);
        }
        for selected in &plan.migrations {
            if !selected.transactional {
                return Err(MigrationError::NonTransactional);
            }
            let step = integrity
                .numbered_sql()
                .iter()
                .find(|s| s.sequence() == selected.sequence && s.path() == selected.path)
                .ok_or(MigrationError::MissingTrustedHistory)?;
            if !step.transactional() {
                return Err(MigrationError::NonTransactional);
            }
            if format!("{:x}", Sha256::digest(step.sql_bytes())) != step.checksum()
                || step.checksum() != selected.sha256
            {
                return Err(MigrationError::ChecksumDrift);
            }
            fixture_sql(step.sql_bytes())?;
        }
        let raw = connection
            .connection_mut()
            .map_err(|_| MigrationError::StorageUnavailable)?;
        let mut tx = raw.begin().await.map_err(storage)?;
        let work:Result<SchemaInspection>=async {
            sqlx::query("SET LOCAL search_path=public").execute(&mut *tx).await.map_err(sql_error)?;
            acquire(&mut tx,lock_key(verified.deployment_id())).await?;
            let previous=inspect_tx(&mut tx,verified,true).await?;
            match previous.state() {MigrationState::InProgress=>return Err(MigrationError::InProgress),MigrationState::StaleNeedsInspection=>return Err(MigrationError::StaleNeedsInspection),_=>{}}
            if previous.current_version()>0 {previous.require_serve_compatible()?;}
            let Some(next)=next_plan_sequence(previous.current_version(),plan.from_schema,plan.migration_target)? else {return Ok(previous);};
            if integrity.schema_min().compare_u64(next)==std::cmp::Ordering::Greater || integrity.schema_max().compare_u64(next)==std::cmp::Ordering::Less {return Err(MigrationError::IncompatibleSchema);}
            let selected=plan.migrations.iter().find(|s|s.sequence==next).ok_or(MigrationError::MissingTrustedHistory)?;
            let step=integrity.numbered_sql().iter().find(|s|s.sequence()==next && s.path()==selected.path && s.checksum()==selected.sha256).ok_or(MigrationError::MissingTrustedHistory)?;
            let version=i64::try_from(next).map_err(|_|MigrationError::InvalidLedger)?;
            sqlx::query("INSERT INTO public.schema_migrations(version,checksum,release_id,started_at,finished_at,status) VALUES($1,$2,$3,pg_catalog.clock_timestamp(),NULL,'IN_PROGRESS')")
                .bind(version).bind(step.checksum()).bind(integrity.release_id()).execute(&mut *tx).await.map_err(sql_error)?;
            sqlx::raw_sql(fixture_sql(step.sql_bytes())?).execute(&mut *tx).await.map_err(sql_error)?;
            let changed=sqlx::query("UPDATE public.schema_migrations SET finished_at=pg_catalog.clock_timestamp(),status='APPLIED' WHERE version=$1 AND status='IN_PROGRESS'")
                .bind(version).execute(&mut *tx).await.map_err(sql_error)?;
            if changed.rows_affected()!=1{return Err(MigrationError::InvalidLedger);}
            inspect_tx(&mut tx,verified,true).await
        }.await;
        match work {
            Ok(value) => {
                tx.commit().await.map_err(sql_error)?;
                Ok(value)
            }
            Err(error) => {
                tx.rollback().await.map_err(storage)?;
                Err(error)
            }
        }
    }
}
