# Chief exact R1 API decision

Gate closure: S4 FINAL_READBACK at 24df627e80c55837b1adbff83d358fd403888100 actually consumed the approved 557c1fba inputs; Chief recomputed all three blob SHA-256 values. IMPLEMENTATION_GATE.json records closure and explicit implementation authorization at 25% (+10 percentage points). The conditional wording below records the prior design decision and is now satisfied. Assigned owners may implement this same approved API; no new authority or broader scope is granted.

Chief accepts actual T01 using CHIEF_T01_VERIFICATION.json: 155 artifact hashes, all 14,873 historical source entries, three raw execution stages and cleanup checked read-only against Git objects. This is engineering evidence, not independent PASS. Design agreement is based on S1 COMMON_SEAM_AGREEMENT, S2 SEAM_RECONCILIATION_ACK and BASE_INSPECTION agreement, S3 SEAM_RECONCILIATION, and S4 ORCHESTRATION_READBACK/PENDING_SEAM_DECISIONS. The six S4 decisions are resolved below. Before production starts, S4's final acknowledgment of this same exact form must be published; Chief then sends explicit implementation authorization to the existing owners.

## Sole editor and exact signatures

S3 alone edits migration.rs/migration_tests.rs. `SchemaObservation<'release>` owns the existing PostgresConnection, borrows the exact VerifiedInstalledRelease, and retains the original absolute deadline, private unique ObservationBinding, transaction/fence state and Option<VerifiedAppliedPrefix<'release>>. Private constructors/fields; no serializable or caller-created proof.

```rust
// Existing Result alias means Result<T, MigrationError>.
impl<'release> SchemaObservation<'release> {
    pub(crate) async fn begin(connection: PostgresConnection,
        release: &'release VerifiedInstalledRelease,
        deadline: tokio::time::Instant) -> Result<Self>;
    pub(crate) fn connection_mut(&mut self) -> Result<&mut sqlx::PgConnection>;
    pub(crate) fn binding(&self) -> ObservationBinding;
    pub(crate) fn matches_binding(&self, binding: &ObservationBinding) -> bool;
    pub(crate) async fn verify_applied_prefix(&mut self) -> Result<()>;
    pub(crate) fn applied_prefix(&self) -> Result<&VerifiedAppliedPrefix<'release>>;
    pub(crate) async fn close(self) -> Result<()>;
}
```

ObservationBinding is the privately created Arc identity of one scope; pointer equality distinguishes different scopes. Prefix stays inside its owning scope and cannot be passed as a separate S2 argument. Failed/repeated verification clears stale proof. S3 effect types/getters are exactly AppliedTableEffect (schema/name/columns), AppliedColumnEffect (name/column_type/not_null/primary_key), AppliedColumnType::{BigInt,Integer,Text,Boolean}, and prefix.schema()/tables(), as recorded in S3's accepted reconciliation. Use the same restricted parser for execution and read-only derivation; no SQL execution to infer expected structure. Preserve execution grammar/denials; unsupported physical effects deny recognition.

S2 alone edits inspection.rs/inspection_tests.rs:

```rust
pub(crate) async fn observe_in_scope(scope: &mut SchemaObservation<'_>,
    request: &InspectionRequest) -> Result<CatalogObservation, InspectionError>;
pub(crate) fn validate_applied_catalog(scope: &SchemaObservation<'_>,
    observation: CatalogObservation) -> Result<DatabaseInspection, InspectionError>;
impl CatalogObservation {
    pub(crate) fn phase0_exact(&self) -> bool;
    pub(crate) fn is_blank(&self) -> bool;
    pub(crate) fn base_inspection(&self) -> &DatabaseInspection;
}
```

Facts are private and bound to that scope. Validation consumes them and reads the retained prefix through the same scope after checking binding. base_inspection is an early-denial read-only view, never a final migrated-catalog proof. Keep actual privilege completeness distinct from deferred catalog completeness; never clear real privilege, marker, restore, shape or observation-limit failures. Preserve all exact mandatory phase0 shapes and all existing public standalone APIs.

S4 alone edits existing startup.rs/optional startup_tests.rs. Sequence: consume connection into scope → collect catalog/base → preserve blank/schema0, invalid phase0, profile, identity/checksum/restore denials before any invalid ledger read → verify actual signed applied prefix → validate full catalog against phase0 plus exact applied effects → existing compatibility checks → successful scope close → PrerequisitesVerified and unchanged DatabaseAuthorityUnavailable. No second startup implementation. Only declared physical paths may change.

## Snapshot, errors and cleanup

Acquire one shared SESSION try-fence on the unchanged deployment/fixed migration-lane key before BEGIN or the first retained data snapshot. Conflict is existing InProgress; no waiting on an old snapshot. Then one REPEATABLE READ READ ONLY transaction and fixed pg_catalog search path covers all physical/privilege/identity/ledger observations. Executor exclusive xact lock, atomic SQL+APPLIED, signed suffix, rollback and actual 30s lock timeout remain unchanged.

Use the existing absolute startup 30s deadline across connect, observation and cleanup. Ordinary success/error paths attempt rollback, checked true unlock and consuming close; failures still destroy the owned connection and deny. Cancellation owns/drops the socket, including begin cancellation; no borrowed reusable session, pooled connection or spawned cleanup task. Backend release on disconnect is eventual and must be measured by S5, not assumed synchronous.

Fixed errors follow S3 SEAM_RECONCILIATION: try-fence conflict InProgress; deadline/connection/query/rollback/unlock/close failure StorageUnavailable; absent prefix InvalidLedger; actual ledger/parser errors retain existing variants. S2 mismatched binding/absent proof is InvalidRequest, physical mismatch retains existing state/issues and IO limits retain fixed existing errors. S4 maps existing variants to existing blockers. Cleanup failure never promotes prerequisites.

## Acceptance and preserved scope

S1 reviews the actual diff and lifecycle evidence; no driver/dependency/vendor/TLS edits. S5 actual T02–T10 uses the existing public startup and signed isolated executor on the same DB, including real contention, cancellation cleanup and read-only before/after. Necessary old positive-fixture repairs preserve every old ID/assertion/expected outcome and require an exact mapping. No artificial prefix, name-list trust or replay DDL during startup. Unknown/missing/drift/future objects remain closed.

Full corrected exact-source qualification is mandatory after owner implementation and targeted acceptance. Original counters, cases, isolated names/invocations, HELP, F01/A2-01/A2-02, privacy and cleanup remain required. X7′/D7′/H7′/C7′ are not yet frozen. Production apply/admission remain unavailable, no READY/listeners/snapshot publication. Main/frozen D2/old tuple unchanged; no merge/deployment/DEV-08 or achieved level.
