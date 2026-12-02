# Proposed S3 Rust seams — Chief confirmation required

Names below are concrete proposals, not already implemented APIs. S1 owns module/
manifest exports and opaque connection type. Use `PgSession` as the proposed S1
name; Chief can normalize it consistently before production edits.

```rust
// S1-owned: raw driver access is crate-only, never a public arbitrary SQL port.
pub struct PgSession { /* private sqlx::PgConnection + connection observation */ }
impl PgSession {
    pub(crate) fn connection_mut(&mut self) -> &mut sqlx::PgConnection;
}

// S3-owned closed, redacted observations; no Serialize/raw SQL/credential Debug.
pub struct SchemaInspection { /* current_version, readiness and state */ }
pub enum MigrationState { Empty, Applied, InProgress, StaleNeedsInspection }
pub enum MigrationError {
    StorageUnavailable, InvalidLedger, UnknownVersion, SequenceGap,
    ChecksumDrift, InvalidTimestamp, InProgress, StaleNeedsInspection,
    IncompatibleSchema, MissingTrustedHistory, NonTransactional,
    TransactionControl, LockTimeout, SqlFailed, AuthorityUnavailable,
}
impl SchemaInspection {
    pub fn current_version(&self) -> u64;
    pub fn state(&self) -> MigrationState;
    pub fn require_serve_compatible(&self) -> Result<(), MigrationError>;
}

// S4-owned producer extends the same closed VerifiedInstalledRelease operation.
// This type must own immutable verified bytes and actual numbered SQL inventory.
// It is not constructed by config, public MigrationPlan or expected hash strings.
pub(crate) struct VerifiedMigrationContext { /* closed */ }
impl VerifiedInstalledRelease {
    pub(crate) fn migration_context(&self) -> &VerifiedMigrationContext;
}

// S3-owned; only reads DB. S4 startup calls after S1/S2 checks.
pub(crate) async fn inspect_schema(
    session: &mut PgSession,
    verified: &VerifiedMigrationContext,
) -> Result<SchemaInspection, MigrationError>;

// No positive authority type/constructor or bool argument is manufactured.
// Until real installation/maintenance authority exists, this returns denial
// before any lock, transaction, DDL or metadata write.
pub(crate) async fn apply_next(
    session: &mut PgSession,
    verified: &VerifiedMigrationContext,
) -> Result<SchemaInspection, MigrationError>; // AuthorityUnavailable

// Explicit isolated harness ONLY; absent from production default public API.
#[cfg(all(feature = "dev07-isolated-harness", debug_assertions))]
pub mod isolated {
    pub struct FixtureRelease { /* private VerifiedMigrationContext */ }
    pub fn verify_fixture_release(
        authorization: &std::path::Path,
        release_trust: &std::path::Path,
    ) -> Result<FixtureRelease, MigrationError>;
    // Calls the SAME existing installed verification and closed metadata seam;
    // no second verifier, arbitrary context/root override or expected hash input.
    pub async fn apply_next_fixture(
        session: &mut PgSession,
        verified: &FixtureRelease,
    ) -> Result<SchemaInspection, MigrationError>;
}
```

Private context fields needed: deployment OpaqueId, release ID, schema_min/max,
phase0 checksum, from_schema/target, exact canonical signed plan/hash and complete
trusted numbered SQL inventory including existing prefix. S4/S1 export these via
closed getters; S3 never reparses expected facts from config or untrusted paths.
Owned SQL bytes avoid TOCTOU. If direct crate-only types prevent S5 integration,
provide feature-only wrappers over SAME private functions rather than publicizing
connection internals or adding an alternative verifier.

## Explicit decisions requested

1. Confirm S1 PgSession name/private connection accessor and S4 verified context
   producer ownership. Existing integrity/manifest modules lack needed metadata;
   assign any new physical editor explicitly. Proposed context path can live in
   S4's installed verifier module, not a second release verification system.
2. Full checksum history versus plan suffix: current canonical_plan covers only
   versions above from_schema. Confirm full numbered inventory from signed actual
   manifest payloads is retained for ledger drift checks. Missing trusted history
   must deny, not silently trust old rows. Older compatible artifacts with DB
   versions beyond their migration_target need a normative trusted-history input;
   do not invent one or silently forbid all documented rollback compatibility.
3. Confirm stale=no matching live lock, not a locally invented age timeout. A live
   lock plus IN_PROGRESS still denies startup; a lone IN_PROGRESS is inspection.
4. Confirm debug-only opt-in feature `dev07-isolated-harness`, default disabled,
   with compile_error on feature+non-debug builds. S1 alone declares the feature.
   Normal release qualification has no mutation harness; S5 separately builds the
   harness debug artifact. No CLI, env authority bypass or positive bool token.
5. SQL safety: reject nontransactional flags before starting. Restricted harness
   only supports an explicit SQL subset and rejects transaction-control commands,
   procedural execution (DO/CALL/functions/procedures), COPY/session/role commands,
   external query mechanisms and CONCURRENTLY operations. A real lexer must honor
   quotes/dollar strings/nested comments, not substring matching. A claim of general
   arbitrary SQL safety is not made. Approve conservative fixture-DDL subset and
   any parser dependency through S1 if needed; do not broaden SQL support silently.
6. Timestamps can be selected as finite UTC integer microseconds with DB time from
   one consistent read transaction, avoiding extra sqlx chrono dependency feature.
   Alternatively S1 may approve sqlx chrono feature against existing chrono pin.

## Lock / transaction design

Private advisory key: stable SHA256 domain+length-framed deployment bytes+closed
schema-migration lane; first64bits interpreted as PostgreSQL signed bigint, with
explicit domain separation. PG advisory namespace is already database scoped.
Hash collisions only conservatively serialize unrelated work; no release escape.
Acquire transaction-scoped exclusive lock on SAME connection/transaction after
`SET LOCAL lock_timeout='30s'`; no caller-selectable timeout/key. Timeout maps to
LockTimeout and transaction rollback. Never leak a session-scoped lock through a
pool. Actual PostgreSQL contention tests are required.

Within the transaction re-read/validate ledger and exact next trusted step, insert
IN_PROGRESS locally, execute permitted verified SQL bytes, mark APPLIED with
server timestamps, and commit SQL+success row together. Any SQL/validation error
rolls back both. Previous committed steps persist. Transaction-control SQL must
not be able to commit ahead of the success row. No persisted pre-step success,
no arbitrary proof or permit fields, no automatic startup migration.
