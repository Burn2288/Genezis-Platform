# S2 R1 normative readback and exact proposed observation seam

Status: PRE_IMPLEMENTATION_PROPOSAL. Only DEV07-A2-01. No production/test edits or test execution. Chief bootstrap e7c086c7a54193a20e9d2d152ba66e11d67d02ef/tree6d829eec513009196aaaaceafcd3145a906f9323; new ordinary branch dev/dev-07-r1-stream-2. Historical X7 47b4d2a5f5d2adaad8f8f586b62a15f5de82e567/tree6a89495e5dc7c401b50ce5126d136a142660d9ea is preserved, as are completed S2 branches and X7/D7/H7/C7 CI. Worked personally; no agents, reviewers, new sessions or delegation.

## Readback and normative basis

Read the entire correction ENGINEER_PROMPT, OWNERSHIP, SOURCE_ALLOWLIST, NORMATIVE_INVENTORY, API_SEAMS and CORRECTION_MATRIX. Frozen D2 hashes are unchanged and checked against the Chief inventory. Revisited BUILD_RUN_CONFIG §§3/6 and OPERATIONAL_STORAGE phase0/migration protocol; applicable operational/release schema and full prior normative inventory remain the same frozen source. BUILD_RUN_CONFIG explicitly permits signed compatible additive migration and requires schema/range checks before later readiness prerequisites. OPERATIONAL_STORAGE's eight tables define phase0, not an assertion that every later installed database contains only eight relations. The artifact remains separate from positive sequence, with actual SQL-byte checksum. Unknown/partial metadata or drift still closes startup; recognized migration objects need their real signed applied lineage.

Source inspection confirms the composition defect: inspection.rs rejects `objects.len()!=TABLES.len()` before reading the marker; startup.rs rejects UnexpectedNonempty before migration::inspect_schema. Migration evaluate already validates ordered actual ledger rows against retained numbered SQL checksums/bytes, timestamps, state and range, but currently yields no sealed structural effects. fixture_sql already permits a deliberately small CREATE TABLE grammar. This source review is NOT the actual R1-T01 reproduction. S5 must commit a signed additive step using the existing isolated executor and invoke historical startup on that same database. Chief acceptance of that actual evidence is a separate production-edit gate.

Read-only interpretation must use existing verified release inventory and the existing lexer/parser; no SQL execution to discover an expected catalog. No new signed manifest, generic SQL analyzer, schema fingerprint subsystem, startup architecture, installer, ConfigController, UOW or CAS. Production apply_next remains AuthorityUnavailable; ProductionAdmission remains DescriptorAuthorityUnavailable; no snapshot publication/listeners/READY or implicit DDL. Release/deployment-before-secret, one resolver lifetime, VerifyFull and DEV06 F01/A2-01/A2-02 remain unchanged. Historical281 ordinary names,8 isolated names,17 historical executions,66 cases and68 A–R rows/legacy counts must survive; this readback does not qualify any of them.

## Physical ownership

S2's only proposed source edits: crates/runtime/src/postgres/inspection.rs and inspection_tests.rs. S2 reports/control here and evidence/stream-2 only. No new production file/export/dependency is needed: inspection/migration/startup modules already exist. migrations/phase0.sql, all Cargo/vendor/CLI/HELP/frozen D2 and old qualification inputs remain frozen. S3 alone owns migration.rs/tests including shared scope, binding and prefix/effect types/parser. S4 alone owns startup.rs/tests integration. S1 cross-reviews ownership/TLS/cancellation without changing its frozen adapter. S5 owns original repro, actual composition/negative/lock tests and qualification. No foreign file will be edited by S2.

## Proposed exact S3-owned seam, for common approval

All new types/functions below are crate-internal; every struct field/constructor is private to its owning module, no Serialize/Deserialize/Clone/Display or raw Debug. An ObservationBinding is an opaque identity for one live scope, not deployment/signature/mutation authority. It can be implemented with a private Arc identity and pointer equality, without dependencies, global config or caller inputs. Prefix/facts retain an opaque binding; callers cannot construct them from vectors/rows/hashes/bools.

```rust
// migration.rs, S3 sole editor. Linux cfg follows VerifiedInstalledRelease.
pub(crate) struct ObservationScope<'release> { /* owned connection, release, binding, deadline, state */ }
pub(crate) struct ObservationBinding { /* private unique scope identity */ }
pub(crate) struct VerifiedAppliedPrefix { /* private binding and parsed APPLIED effects */ }
impl<'release> ObservationScope<'release> {
    pub(crate) async fn begin(
        connection: PostgresConnection,
        verified: &'release VerifiedInstalledRelease,
        deadline: tokio::time::Instant,
    ) -> Result<Self, MigrationError>;
    pub(crate) fn connection_mut(&mut self) -> Result<&mut sqlx::PgConnection, MigrationError>;
    pub(crate) fn binding(&self) -> ObservationBinding;
    pub(crate) fn matches_binding(&self, binding: &ObservationBinding) -> bool;
    pub(crate) async fn verify_applied_prefix(&mut self) -> Result<VerifiedAppliedPrefix, MigrationError>;
    pub(crate) async fn close(self) -> Result<(), MigrationError>;
}
impl VerifiedAppliedPrefix {
    pub(crate) fn matches_binding(&self, binding: &ObservationBinding) -> bool;
    pub(crate) fn schema(&self) -> &SchemaInspection;
    pub(crate) fn tables(&self) -> &[AppliedTable];
}
pub(crate) struct AppliedTable { /* constructed only by S3 restricted parser */ }
pub(crate) struct AppliedColumn { /* constructed only by S3 restricted parser */ }
pub(crate) enum AppliedColumnType { Bigint, Integer, Text, Boolean }
impl AppliedTable {
    pub(crate) fn schema(&self) -> &str;
    pub(crate) fn name(&self) -> &str;
    pub(crate) fn columns(&self) -> &[AppliedColumn];
}
impl AppliedColumn {
    pub(crate) fn name(&self) -> &str;
    pub(crate) fn column_type(&self) -> AppliedColumnType;
    pub(crate) fn not_null(&self) -> bool; // effective NOT NULL, including PK implication
    pub(crate) fn primary_key(&self) -> bool;
}
```

The exact method names can be reconciled with S3's readback before code, but ownership, scope binding and sealed construction are mandatory. S3's `verify_applied_prefix()` has no second caller-selected verified release: it uses the release retained when the scope was opened. It must preserve all existing ledger/range/state/checksum/timestamp/live-lock checks. Effects are derived from actual APPLIED versions1..current, not the entire signed future inventory or only the current release's suffix. Missing retained history, duplicate/colliding table or column identities, invalid/truncated identifiers, unsupported SQL or incomplete ledger cannot produce a supported prefix. It is not sufficient to see an APPLIED row for a table name.

Existing parser subset: CREATE TABLE [public.]dev07_fixture_<suffix> with unquoted columns of bigint/integer/text/boolean, optional inline PRIMARY KEY and NOT NULL. No ALTER/INDEX/sequence/default/user type/CHECK/FK/UNIQUE grammar is added. Project the current parser's successful parse into the exact bounded table effects, rather than separately parsing SQL again in S2. PK implies NOT NULL; its constraint/index structure must be checked. Unsupported historical SQL closes recognition even if the signed checksum/ledger is valid. S3 may reject ambiguous/colliding/too-long subset identifiers more narrowly for structural observation; no expansion of execution authorization is requested. Empty compatible migration range can still require all previously applied trusted history.

## Proposed exact S2-owned seam

```rust
// inspection.rs, S2 sole editor; Linux cfg for the scope-aware path.
pub(crate) struct CatalogObservation { /* private binding, base facts and full bounded catalog */ }
impl CatalogObservation {
    pub(crate) fn phase0_exact(&self) -> bool;
    pub(crate) fn is_blank(&self) -> bool; // complete empty-catalog fact, not missing/invalid base
}
pub(crate) async fn observe_in_scope(
    scope: &mut migration::ObservationScope<'_>,
    request: &InspectionRequest,
) -> Result<CatalogObservation, InspectionError>;
pub(crate) fn validate_applied_catalog(
    scope: &migration::ObservationScope<'_>,
    observation: CatalogObservation,
    prefix: &migration::VerifiedAppliedPrefix,
) -> Result<DatabaseInspection, InspectionError>;
```

`phase0_exact()` is a crate-only physical observation needed to avoid querying an unvalidated ledger relation/view. It is not a schema-completeness or identity/privilege/admission token. observe_in_scope does not open/close its own transaction or lock. It captures binding from the live scope and preserves ALL privileges and ALL relevant catalog facts before final verdict. validate_applied_catalog requires matching live scope/facts/prefix bindings, consumes the facts, performs no SQL and cannot admit an unbound prefix. Scope mismatch returns a fixed error (propose existing InvalidRequest); failed structural comparison produces the existing UnexpectedNonempty/Incomplete + fixed issues. IO/limit errors remain fixed safe InspectionError values; no raw server text, identifiers or SQL in diagnostics. No externally constructible expected-object API is added.

Keep existing public inspect_database(&mut PostgresConnection,&InspectionRequest) and all public getters/enums unchanged. Its standalone exact-eight contract remains, including existing tests. Refactor only its private collection/comparison helpers for reuse; it may use an unbound private catalog-facts helper internally. The startup path is the scope-bound path above. There is never a public "accept additions" flag, supplied expected-object list or constructor for CatalogObservation/VerifiedAppliedPrefix.

## Full catalog and exact comparison obligations

Collect a bounded owned representation (private to inspection.rs) of each relevant relation and its column/constraint/hazard facts while inside the SAME scope snapshot; do not collect just names/OIDs and query structure after scope exit. Preserve existing schema/role/database/catalog caps, whole startup budget and fixed qualified SQL/search_path. The existing helper queries can be reused/reorganized. Total relation limit4096, per-table column/constraint limits256 and all other current caps remain fail-closed; no prefix bypasses them. Unsupported catalog contents remain represented as rejection facts, not discarded.

1. Require the original eight public ordinary persistent phase0 tables and their exact existing column/type namespace/type modifier/nullability/collation/default/identity/generated and PK/FK/UNIQUE/CHECK shapes. All validation/defer/action flags and trigger/rule/inheritance/dropped-column/index hazards remain checked. An extra object cannot repair an invalid phase0 table. Missing/spoofed base shape prevents S3 ledger reads.
2. Preserve marker validation, deployment/name equality, actual include_bytes phase0 binding, finite marker metadata and RESTORE_LOCKED rejection. Read the marker only after its exact physical relation is known. Privilege queries continue to include every extra relation/schema/routine, even if later proved by the prefix; signed SQL does not exempt runtime ownership/DDL rights, inherited/SET membership, column-write, PUBLIC or op_private violations. Unknown routines/extensions/types/other catalog families still deny/incomplete.
3. Build an exact bijection between remaining observed relations and S3 applied table effects. The union must equal phase0 plus the proved prefix, including schema and relation kind, not merely count equality or dev07_fixture_ name patterns. Every expected effect appears once; every observed extra has one corresponding applied effect. Future signed-but-unapplied objects, missing/duplicate/foreign-schema objects and unknown additions fail closed.
4. For each supported applied table require ordinary permanent nonpartitioned/noninherited table with no RLS or unproved trigger/rule/default/generated/identity/extra-index hazards. Match exact column count/order/names, pg_catalog int8/int4/text/bool types, typmod-1, default type collation and effective nullability. Match exactly the subset-derived inline PK (ordered key attnums, nondeferrable, valid backing constraint/index). No additional CHECK/FK/UNIQUE or alternative structure is inferred from names. Zero-PK tables must have no unexplained constraints/indexes. Extra nullable columns or equivalent but unsupported alternate structures are not silently allowed.
5. Only successful full comparison may remove the *deferred catalog-completeness* issue. It must not clear any privilege/identity/phase0/marker/restore/unsupported-object issue accumulated earlier. A schema proof changes no production admission variant. Unsupported additions still fail closed; the fix is bounded support for the executor's existing additive subset, not arbitrary future product schemas.

## Scope ordering and cleanup proposal for S1/S3 review

Prefer S3-owned connection for the complete observation lifetime. Acquire a bounded session shared advisory fence on the existing deployment + fixed schema-migration-v1 key BEFORE BEGIN/read-only REPEATABLE READ snapshot selection. A conflicting normative executor xact-exclusive lock must prevent acquisition; never acquire a fence inside an already-selected old snapshot and later claim it covers a concurrent commit. After fence acquisition, start the single read-only snapshot and fixed local search_path/deadline. No raw connection is returned to S4 for reuse.

S3 can implement the owned scope with explicit fixed BEGIN/ROLLBACK queries on its private connection, avoiding an unsound self-referential struct holding both a connection and a borrowing Transaction. Explicit close rolls back, releases its shared session fence and consumes/closes the connection within the same original deadline. Error/timeout/cancellation drops the owned driver; no reusable connection with a queued rollback or held session fence escapes. S1 must cross-review PostgreSQL backend lock cleanup under actual cancellation, not just Rust Drop reasoning. Existing executor lock key/mode/timeout30s and mutation code remain unchanged. This is a scoped observation owner, not another transaction engine.

S4 sequence within its existing continuation: connect using resolved secret → begin owned scope → S2 collect (is_blank retains the existing schema0/incompatible denial; otherwise phase0_exact is required) → S3 verify actual applied prefix/range → S2 full catalog validation → existing matches/privileges/restore/state/schema serve-compatible checks → close scope → only then PrerequisitesVerified + DatabaseAuthorityUnavailable. No early progress promotion while cleanup fails or deadline expires. Blank/schema0 and invalid phase0 retain their original denials; error mapping must preserve legacy outcomes where semantically equivalent. No new config or release source is introduced.

## Tests and remaining decisions

S5 owns actual R1-T01 on unchanged historical product; S2 will not run a mock or altered-source substitute. After Chief accepts that repro AND approves the shared seam: S2 unit/real catalog tests add strict applied subset cases, missing field/type/nullability/PK/constraint/extra object and cross-scope rejection; preserve all existing names/assertions. S5 executes real same-DB executor→startup R1-T02, unknown/missing/drift/future/ledger/lock/read-only R1-T03–T10 and full exact-source qualification only after Chief freeze. Historical positive seed fixtures need an exact before/after mapping if S5 repairs them; no assertion weakening.

Pending Chief/S3/S1 agreement: exact scope/binding/prefix signatures above; effect getter names/shared ownership; try-lock denial versus bounded waiting/error mapping and cleanup; readiness promotion only after successful scope close. No additional physical path requested. Existing module exports suffice.

Progress: R1 overall last Chief-confirmed floor [░░░░░░░░░░░░░░░░░░░░]0% (+0 confirmed pp); no aggregate credit assigned by S2. S1/S2/S3/S4/S5 last centrally confirmed floors each [░░░░░░░░░░░░░░░░░░░░]0%; these are not assertions about peers' current unpublished work. S2 published completion is this normative/source/API proposal; approval-dependent engineering credit remains unclaimed. Current: common seam/repro acceptance gate. Remaining: implementation, targeted acceptance, frozen full qualification and delivery. Blocker is the explicit OWNERSHIP/API_SEAMS production gate, not lack of owner authorization. Historical DEV07 engineering100 remains historical; achieved_level NONE, production_ready false, no main/merge/deployment/DEV08.
