# S3 R1 normative/API readback — proposal, gate pending

Only DEV07-A2-01; bootstrap e7c086c7a54193a20e9d2d152ba66e11d67d02ef,
historical product X7 47b4d2a5f5d2adaad8f8f586b62a15f5de82e567 /
6a89495e5dc7c401b50ce5126d136a142660d9ea. Historical D7/H7/C7/CI stay immutable.
READBACK_INPUTS.json pins consumed files and verifies all 16 normative inventory
files against their frozen SHA-256. This is design evidence, not execution proof.

## Normative disposition

ENGINEER_PROMPT §§3–6, BUILD_RUN_CONFIG §§3/6, OPERATIONAL_STORAGE and original
DEV07 I/M/O require composition of physical structure, real ledger and trusted
release history. Exact-eight-only recognition cannot accept supported additive
migration objects. A matching name or APPLIED row alone proves neither structure
nor signed lineage. Preserve all phase0 shapes, privileges, role closure,
deployment/checksum/restore checks and exact schema bounds. Never infer schema by
executing SQL. Unknown/unapplied/unsupported effects deny prerequisites.

Release/deployment verification precedes secrets; retain one resolution, TLS
VerifyFull and DEV06 F01/A2-01/A2-02. Production apply_next remains immediate
AuthorityUnavailable; ProductionAdmission stays DescriptorAuthorityUnavailable.
No READY/listeners/snapshot publication/implicit DDL/installation authority.
No DEV08, main/merge/deployment, phase0/Cargo/vendor/CLI/legacy changes.

## Concrete proposed S3 seam (all in postgres/migration.rs)

These are proposed exact signatures, not declarations added to production:

```rust
pub(crate) struct SchemaObservation<'release> {
    // private: owned PostgresConnection, &'release VerifiedInstalledRelease,
    // fixed deployment lock key, read-only TX/fence state,
    // Option<VerifiedAppliedPrefix<'release>>
}
pub(crate) struct VerifiedAppliedPrefix<'release> {
    // private: same verified release reference, SchemaInspection,
    // Vec<AppliedTableEffect>; only built inside its owning observation
}
pub(crate) struct AppliedTableEffect { /* private schema/name/columns */ }
pub(crate) struct AppliedColumnEffect { /* private name/type/nullability/PK */ }
pub(crate) enum AppliedColumnType { BigInt, Integer, Text, Boolean }

impl<'release> SchemaObservation<'release> {
    pub(crate) async fn begin(
        connection: PostgresConnection,
        release: &'release VerifiedInstalledRelease,
    ) -> Result<Self>;
    pub(crate) async fn verify_applied_prefix(&mut self) -> Result<()>;
    pub(crate) fn applied_prefix(&self)
        -> Result<&VerifiedAppliedPrefix<'release>>;
    pub(crate) fn connection_mut(&mut self)
        -> Result<&mut sqlx::PgConnection>;
    pub(crate) async fn close(self) -> Result<()>;
}
impl VerifiedAppliedPrefix<'_> {
    pub(crate) fn schema(&self) -> &SchemaInspection;
    pub(crate) fn tables(&self) -> &[AppliedTableEffect];
}
impl AppliedTableEffect {
    pub(crate) fn schema(&self) -> &str;
    pub(crate) fn name(&self) -> &str;
    pub(crate) fn columns(&self) -> &[AppliedColumnEffect];
}
impl AppliedColumnEffect {
    pub(crate) fn name(&self) -> &str;
    pub(crate) fn column_type(&self) -> AppliedColumnType;
    pub(crate) fn not_null(&self) -> bool;
    pub(crate) fn primary_key(&self) -> bool;
}
```

`Result` is existing module alias with MigrationError. Prefix/effects have no
public fields, constructor, Clone/Deserialize or fixture fabrication hook.
`applied_prefix()` borrows the proof retained by its observation, never transfers
it. There is no API accepting a prefix from another scope/release/DB, row arrays,
bools, expected vectors or caller hashes. S2's combined inspection accepts the
scope only, obtains prefix through it and returns its ordinary DatabaseInspection;
S4 cannot pass a foreign proof. Scope is consumed/closed after combined validation.

Proposed cross-owner signatures, physically edited ONLY by the named owner:

```rust
// S2: crates/runtime/src/postgres/inspection.rs
pub(crate) async fn inspect_observed_database(
    observation: &mut SchemaObservation<'_>,
    request: &InspectionRequest,
) -> Result<DatabaseInspection, InspectionError>;
// S4: existing verify_prerequisites signature/startup.rs stays unchanged;
// its body owns scope -> verifies prefix -> S2 combined inspection -> checks
// compatibility -> closes scope -> existing unavailable-authority outcome.
```

S2's request must match scope's release deployment/checksum; it is policy input,
not proof. S2 compares all physical objects against exact phase0 plus the sealed
applied effects, retaining full privilege/role/catalog checks. S2 must not expose
a detached reusable positive catalog proof. Existing standalone inspect_database
may remain exact-eight-only. Existing inspect_schema/isolated exports remain for
compatibility; startup uses the unified scope rather than composing old snapshots.
`connection_mut` is crate-only query access for the designated S2 observer, not a
public authority; the server transaction enforces READ ONLY. No new driver export,
dependency or module-registration path is required.

## Fence, snapshot and cleanup ordering

1. Consume an idle freshly connected PostgresConnection. Before BEGIN, perform
   `pg_catalog.pg_try_advisory_lock_shared($1)` with existing deployment/fixed-lane
   SHA key. False immediately denies as InProgress; do not wait for a concurrent
   writer to finish and then accept its old snapshot. No data snapshot is retained
   from this autocommit function call.
2. Only after successful acquisition, BEGIN REPEATABLE READ READ ONLY, set local
   search_path=pg_catalog. Ledger and all S2 catalog/privilege/identity/restore
   queries execute on that same connection and transaction. No internal commit,
   reconnection or separate transaction in S2.
3. Session shared fence excludes the existing executor's exclusive xact lock for
   the complete observation. Writer committed before acquisition: new snapshot
   sees it. Writer holding lock: try fails. Writer starting later: blocked until
   observation ends. This specifically avoids snapshot-before-lock false positive.
   Retain actual matching-lock/ledger checks; do not replace with synthetic bool.
4. close always attempts ROLLBACK, explicit pg_advisory_unlock_shared and owned
   connection close; a rollback/unlock failure must still close and deny. Unlock
   false is failure. Do not return/reuse the connection. A canceled begin/query/
   close owns and drops the socket, releasing TX/session fence at server disconnect.
   No async Drop is assumed. S4 retains its one overall30s deadline; cancellation
   cannot leave a session in a pool. S1 must review SQLx raw-connection drop behavior.

Use raw BEGIN/ROLLBACK inside owned wrapper to avoid a self-referential borrowed
Transaction. Track state privately; never hand ownership of raw connection out.
The fence coordinates normative writers only; it does not claim immunity from a
privileged operator bypassing the coordinator. Catalog read-only snapshot and
existing privilege restrictions remain mandatory.

## Prefix derivation and existing parser

Call actual inspect_tx-equivalent ledger logic in the same scope with the same
VerifiedInstalledRelease and complete retained numbered_sql inventory: actual-byte
digests, unique positive contiguous prefix, checksums, history availability,
release-ID shape, finite ordered timestamps, status/live/stale and exact bounds.
Do not construct a positive prefix for schema0, incompatible, progress or stale
states. Do not restrict historic applied inventory to the current plan's suffix;
that suffix limits executor permission, not validated historical objects.

Refactor the existing fixture_sql parser into one private parsed representation
inside migration.rs; executor validation and read-only effect derivation must use
the same lexer/grammar. No second permissive parser. Preserve original accepted
restricted CREATE TABLE syntax and all transaction/nontransactional denials.
Interpret only validated APPLIED sequences' exact signed bytes; exclude future
steps. Derive public schema, normalized unquoted names, exact ordered columns,
BIGINT/INTEGER/TEXT/BOOLEAN, PK and effective NOT NULL (PK implies non-null).
Multiple statements are interpreted in order. Duplicate/conflicting objects,
truncated PostgreSQL identifiers or unsupported/nonrepresentable effects cannot
produce a positive proof; fail closed rather than expanding grammar. S2 compares
relation kind, exact types/nullability/PK and rejects unlisted columns/constraints/
relations, using catalog constraints rather than generated constraint names.

Executor fixed lane, exclusive xact lock, real30s timeout, atomic SQL+APPLIED,
per-step rollback/prefix preservation and signed-plan suffix guard are unchanged.
No SQL executes during effect inference or startup.

## Ownership, remaining work and gate

S3 edits only migration.rs, migration_tests.rs after gate and its own R1 report/
evidence directories now. No missing physical production path is requested.
S2/S4 must accept their exact signatures; S1 reviews connection/fence/cancellation.
Chief must approve the common seam AND accept actual S5 R1-T01 on historical X7
before any S3 production edit. No tests/SQL/CI run in this readback stage.

After gate: implement scope/parser effects; preserve ten old migration unit names
and assertions, add meaningful prefix/parser/order tests; S5 actual T02–T10 must
cover writer held before fence and writer committing around acquisition, physical
unknown/missing/type/constraint/future drift, invalid ledger and no side effects.
Full qualification only after Chief exact corrected source/control freeze.

Confirmed R1 overall floor remains0%, delta0pp; no credit claimed for unapproved
seams. Stream bars on evidence available here: S1 0% / S2 0% / S3 0% / S4 0% /
S5 0% confirmed floor, not an assertion about unpublished work in other chats.
S3 done: published baseline/normative/design readback. Current: common seam gate.
Remaining: implementation, targeted acceptance, frozen full qualification, delivery.
Blockers: Chief seam approval and accepted actual T01. Historical engineering100%
is separate; audit1/audit2 CORRECTIONS_REQUIRED; achieved_level=NONE,
production_ready=false.
