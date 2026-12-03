> Historical checkpoint, superseded by [final S4 handoff](HANDOFF.md). Both ownership/registration gates are resolved; source-pinned final results are in RESULT.json.

# S4 DEV-07 — proposed typed seams, awaiting Chief confirmation

Baseline main `06dd02ce55f27cd5c202ab285d6942adb286bc2a` / tree `99dc22c5391b864486bed72c5f06ebc3d7515489`; bootstrap `9b28081d079f35c0a49e6b7b7826e5bc01f17e94`. No production edits in this proposal. All names below are proposed, not implemented or assumed available from other streams.

## Existing behavior retained

A2-01: installed verification and exact OpaqueId comparison precede secret access. A2-02: the first successful effective-root open binds SecretPort; a changed root returns RestartRequired before open, with prior resolver/current epoch/retired history retained on failure. F01 and all legacy test names remain. Existing `prepare_startup`/snapshot/authority signatures remain compatible; its result continues to mean preparation, never READY. No synthetic public production ports.

## Verified metadata from the SAME snapshot

Current code loses schema_min/max in ReleaseManifest::parse, then loses the accepted plan at VerifiedIntegrity -> VerifiedRelease, then returns only deployment_id from InstalledVerifier. Reading release.json again after installed verification is unacceptable. Proposed propagation:

```rust,ignore
// contracts::release_manifest::ReleaseManifest, validated parser-owned fields:
pub schema_min: ManifestInteger;
pub schema_max: ManifestInteger;
impl ManifestInteger {
    pub fn compare_u64(&self, value: u64) -> std::cmp::Ordering;
} // Exact comparison inside the existing unbounded integer representation.
// Store the already parsed exact integers, without new schema/parser rules.

// runtime::release_integrity, existing private-constructor result:
impl VerifiedIntegrity {
    pub(crate) fn schema_min(&self) -> &ManifestInteger;
    pub(crate) fn schema_max(&self) -> &ManifestInteger;
    pub(crate) fn migration_plan(&self) -> &MigrationPlan;
}
// Keep schema bounds and the exact already computed canonical plan in this result.
// No new independent integrity calculation or filesystem access.

// runtime::release_verification, closed successful authorization composition:
impl VerifiedRelease {
    pub(crate) fn integrity(&self) -> &VerifiedIntegrity;
}
// Retain the same integrity result after authorization equality/signature checks.

// installed_release_verifier, existing closed crate-private type:
impl VerifiedInstalledRelease {
    pub(crate) fn deployment_id(&self) -> &str; // unchanged
    pub(crate) fn release(&self) -> &VerifiedRelease;
    pub(crate) fn selected_manifest_path(&self) -> &std::path::Path;
    // Derive only from same protected context release_root, not CLI config.
}
// Return same VerifiedRelease only after existing final pin/key/auth/time recheck.
```

S3 consumes read-only views of that retained metadata. Exact schema bounds stay ManifestInteger (unbounded normative integers), not lossy f64/i64 casts. Current DB version is bounded by actual PostgreSQL bigint and compared exactly. Existing migration target/sequence bounds remain those already enforced by the accepted verifier. No positive authority is derived from these views; they establish release provenance only.

**Ownership request, before edits:** minimally assign S4 (or name one other editor) for these three existing files solely for the above metadata retention: `crates/contracts/src/release_manifest/mod.rs`, `crates/runtime/src/release_integrity/mod.rs`, `crates/runtime/src/release_verification/mod.rs`. They are outside current S4 ownership. No test-file reassignment is proposed: targeted metadata tests can live in S4 lifecycle_tests and consume existing fixture APIs. If Chief prefers keeping changes in installed_verifier only, an alternative needs one retained immutable snapshot exposed by the filesystem wrapper; do not approve a second read or second verifier merely to avoid this ownership question.

## Async continuation of the accepted lifecycle

Proposed S4 public API (types live in config_snapshot / postgres::startup; internal fields remain private):

```rust,ignore
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DatabaseProgress { NotConnected, Connected, PrerequisitesVerified }
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StartupBlocker {
    Snapshot(SnapshotError), DatabaseUnavailable, DatabaseInvalid,
    SchemaIncompatible, MigrationInProgress, MigrationInvalid,
    DatabaseAuthorityUnavailable, FurtherAuthorityUnavailable,
}
pub struct StartupFailure { /* private progress + blocker, fixed diagnostics */ }
impl StartupFailure {
    pub fn database_progress(&self) -> DatabaseProgress;
    pub fn blocker(&self) -> StartupBlocker;
}
impl StartupPreparation {
    pub fn database_progress(&self) -> DatabaseProgress;
    pub async fn verify_postgres(
        self, policy: &postgres::ConnectionPolicy,
    ) -> Result<Self, StartupFailure>;
}
pub async fn prepare_startup_postgres(
    bytes: &[u8], cli_mode: Option<&str>, release: &ReleasePort<'_>,
    secrets: &mut SecretPort, policy: &postgres::ConnectionPolicy,
) -> Result<StartupPreparation, StartupFailure>;
```

`prepare_startup_postgres` calls the original `prepare_startup` ONCE, then its consuming async continuation. This is one ordered composition, not a second parser/release verifier/startup architecture. Keep verified release metadata with StartupPreparation. Internally retain resolved values tagged by effective_config::Field; select only Field::DatabaseRef for S1, never re-resolve or expose a public secret accessor. Sync preparation reports NotConnected and its remaining ports remain unavailable. After actual connection report Connected; after S2/S3 checks report PrerequisitesVerified ONLY for successfully checked prerequisites, with descriptor-authority gaps explicit. Neither observation grants readiness, publication, CAS, audit, epoch authority, Registry, modules or listeners. `complete_startup` remains closed. Pending database-source authority may instead return DatabaseAuthorityUnavailable while retaining Connected; no fabricated positive status.

Proposed owner APIs to reconcile with S1/S2/S3 (their implementations are exclusively theirs):

```rust,ignore
// S1: private credential borrow, no public driver/DSN leakage.
impl postgres::ConnectionParameters {
    pub fn from_secret(value: &SecretValue, policy: &ConnectionPolicy)
        -> Result<Self, ConnectionError>;
}
pub async fn connect(parameters: ConnectionParameters)
    -> Result<postgres::Connection, ConnectionError>;
impl postgres::Connection { pub async fn close(self) -> Result<(), ConnectionError>; }
// S2: observations, not authority. Exact profile selected by typed enum, never bool.
pub async fn inspect_runtime(
    connection: &mut postgres::Connection, deployment_id: &OpaqueId,
) -> Result<RuntimeInspection, InspectionError>;
// S3: read-only actual ledger/state checks against the verified selected release.
pub(crate) async fn inspect_startup_schema(
    connection: &mut postgres::Connection,
    release: &VerifiedInstalledRelease,
) -> Result<SchemaInspection, MigrationError>;
```

No new bool permits, cloneable success tokens or guessed verified DB source descriptor. The runtime cannot manufacture an INSTALLER/MAINTENANCE signature from config/DB observations. Connection policy must be S1-defined; its normative trust source and credential representation need confirmation, not invented new config fields.

## Actual serve CLI and diagnostics

Proposed compatible additional variant (existing Installed remains unchanged):

```rust,ignore
ReleasePort::SelectedInstalled {
    manifest: &Path, authorization: &Path, release_trust: &Path,
}
```

This variant calls the SAME verifier once, compares manifest to its retained protected selected_manifest_path before secret access, and uses the same deployment-binding check. It never uses the CLI path to select/open a different release. Old Rust callers may keep Installed; actual serve uses SelectedInstalled. Both flow through the same prepare_startup and async continuation. Chief approval pending.


Keep accepted artifact verify command/flags, help/version and exits. Add only normative `serve --mode ingress|worker|all --config ABS_PATH --release ABS_RELEASE_MANIFEST --release-authorization AUTH_FILE --release-trust TRUST_FILE` with unique/exact flags; paths never echo. --release must correspond to the same independently protected installed selection (a path equality/pin check, not an override or second read); Chief must confirm how this relates to fixed context selection. No migrate CLI, sockets, HTTP routes or implicit DDL. Actual serve invokes prepare_startup_postgres and ends NOT_READY once future authority is unavailable.

Proposed fixed code mapping: config/release invalid -> existing exit78; DB parameters/TLS/identity invalid -> exit78; schema0/out-of-range/checksum/ledger invalid -> exit78; migration in-progress/required DB or future authority unavailable -> dependency-unavailable exit69; timeout30s ->69. No production lock acquisition in startup, hence no new lock conflict75 path. Preserve usage64 and invariant70. Failure retains DatabaseProgress; safe fixed messages distinguish DB_CONNECTED, DB_PREREQUISITES_VERIFIED and NOT_READY without DSN/password/IDs/raw SQL/driver Debug. No success exit0 on this unfinished serve contour.

**S1 manifest request:** apps/core needs tokio `rt-multi-thread,time` at normative1.43.0 for a runtime entry/timeout, preferably manual Runtime::Builder to preserve synchronous artifact CLI dispatch. `macros` only if selected by S1/shared dependency plan; no new dependency versions by S4. Runtime crate uses the same workspace Tokio, not a duplicate. Global30s startup dependency budget should be shared with S1 and cancellation/close behavior explicit. No arbitrary TLS downgrade via DSN.

## Questions Chief must settle before production edits

1. Confirm metadata propagation and the three precise additional source paths, or assign their one editor. S4 will not edit them without reassignment.
2. Reconcile concrete S1 connection-policy/secret format and S2/S3 typed error/result names. Frozen database_ref is a secret reference, not a new unsigned DB-source authority. No TLS CA secret fields may be invented in frozen config.
3. Confirm serve --release binding to protected context's release_root/release.json without overriding that selection; proposed safe mismatch78 before secrets.
4. Confirm sync compatibility plus async continuation, safe diagnostic/exit mapping, and that DatabasePrerequisitesVerified denotes only implemented checks, never source-descriptor/epoch/privacy authority.

Full R2 and PostgreSQL acceptance/qualification remain mandatory under S5/Chief. This proposal is not an audit verdict or completed implementation.
