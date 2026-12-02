# S4 R1 — exact orchestration readback, production gate pending

DEV07-A2-01 only. Historical X7 `47b4d2a5f5d2adaad8f8f586b62a15f5de82e567` / tree `6a89495e5dc7c401b50ce5126d136a142660d9ea`; bootstrap `e7c086c7a54193a20e9d2d152ba66e11d67d02ef` / tree `6d829eec513009196aaaaceafcd3145a906f9323`. Branch `dev/dev-07-r1-stream-4`. No source/test edits, SQL, Cargo tests, reproduction or CI in this readback. Historical branches/results are retained.

Read ENGINEER_PROMPT, OWNERSHIP, SOURCE_ALLOWLIST, NORMATIVE_INVENTORY, API_SEAMS and CORRECTION_MATRIX. Applicable frozen BUILD_RUN_CONFIG §§3/6 and OPERATIONAL_STORAGE require real migration/physical/ledger compatibility before later startup authority, not permanent exact-eight-only classification. All Chief normative input hashes match; READBACK_INPUTS.json pins the exact control/source/peer readback inputs. This is source/design evidence, **not R1-T01 execution or audit closure**.

## Source finding and preserved boundaries

Historical verify_prerequisites calls public S2inspect_database (its own REPEATABLE READ READ ONLY transaction), rejects UnexpectedNonempty, then calls S3inspect_schema (a second transaction). Additional applied objects can therefore be rejected before ledger proof, and composing two snapshots is not a single combined observation. R1 must fix both the accepted additive route and its observation scope, without a parallel startup or another release/parser authority.

S4's sole source edit is postgres/startup.rs; optional startup_tests.rs only if a concrete test need arises. Existing verify_prerequisites signature, ConnectionPolicy, StartupFailure/Blocker/Progress public semantics and consuming continuation stay. No lifecycle/CLI/HELP edit is needed or requested; the corrected HELP phrase stays. No driver/module/Cargo/vendor/phase0/frozenD2/legacy-runner edit. Other files remain their owners': S2inspection.rs/tests, S3migration.rs/tests, S1cross-review, S5actual original/combined tests.

Preserve release -> exact deployment -> one pinned-root SecretPort resolution -> VerifyFull TLS -> DB prerequisites -> unavailable authority. F01/DEV06A2-01/A2-02 are not reopened. No reset, extra secret read, config trust key, public authority/producer, migration SQL execution during observation, snapshot publication, CAS/audit, Registry/module/listener or READY. Production apply_next=AuthorityUnavailable and ProductionAdmission=DescriptorAuthorityUnavailable remain.

## Peer reconciliation and proposed common names

Reviewed S1 `40c93181d7369cef1d48d1e4660f22debd94db5c`, S2 `adad0dfc68387f7ee1ffbf7867bf291126d75546`, S3 `bec398b9f7c2aa767bd7696412f6e2a33d63b5f9` readbacks via GitHub. All agree on owned connection, fence-before-snapshot, no nested transactions, sealed prefix, fail-closed structure and checked cleanup. They do NOT yet define the same exact API: S1StartupObservationScope/S2ObservationScope/S3SchemaObservation; S3begin omits explicit deadline; S2returns a bound prefix while S3retains it; S3proposes a combined inspection after prefix while S2proposes collect -> prefix -> physical compare.

S4 proposes **S3's SchemaObservation name and retained prefix**, **S1/S2's absolute deadline**, and **S2's two-stage collect/compare with opaque observation binding**. This combines existing proposals rather than adding another facade. The binding is one private per-scope identity (for example Arc pointer equality), not an epoch/generation, signed fact or mutation authority. No global counter, raw caller ID or object-list constructor. Chief/S2/S3 confirmation and S1 cross-review are still required; this document does not claim they approved these reconciliations.

```rust,ignore
// S3, migration.rs. All fields private, no public construction/Clone/serialization.
pub(crate) struct SchemaObservation<'r> { /* owns connection + borrows release */ }
pub(crate) struct ObservationBinding { /* private scope identity */ }
pub(crate) struct VerifiedAppliedPrefix<'r> { /* retained inside its owning scope */ }
impl<'r> SchemaObservation<'r> {
    pub(crate) async fn begin(
        connection: PostgresConnection,
        release: &'r VerifiedInstalledRelease,
        deadline: tokio::time::Instant,
    ) -> Result<Self, MigrationError>;
    pub(crate) fn connection_mut(&mut self)
        -> Result<&mut sqlx::PgConnection, MigrationError>;
    pub(crate) fn release(&self) -> &'r VerifiedInstalledRelease;
    pub(crate) fn binding(&self) -> ObservationBinding;
    pub(crate) fn matches_binding(&self, binding: &ObservationBinding) -> bool;
    pub(crate) async fn verify_applied_prefix(&mut self) -> Result<(), MigrationError>;
    pub(crate) fn applied_prefix(&self)
        -> Result<&VerifiedAppliedPrefix<'r>, MigrationError>;
    pub(crate) async fn close(self) -> Result<(), MigrationError>;
}
impl VerifiedAppliedPrefix<'_> {
    pub(crate) fn schema(&self) -> &SchemaInspection;
    pub(crate) fn tables(&self) -> &[AppliedTableEffect];
}
// AppliedTableEffect/AppliedColumnEffect/AppliedColumnType remain S3's proposed
// private parser-derived views, including exact ordered type/NOT NULL/PK facts.

// S2, inspection.rs. All fields/constructors private.
pub(crate) struct CatalogObservation { /* bound base + complete catalog facts */ }
impl CatalogObservation {
    pub(crate) fn is_blank(&self) -> bool;
    pub(crate) fn phase0_exact(&self) -> bool;
    pub(crate) fn base_inspection(&self) -> &DatabaseInspection;
}
pub(crate) async fn observe_in_scope(
    scope: &mut SchemaObservation<'_>, request: &InspectionRequest,
) -> Result<CatalogObservation, InspectionError>;
pub(crate) fn validate_applied_catalog(
    scope: &SchemaObservation<'_>, observation: CatalogObservation,
) -> Result<DatabaseInspection, InspectionError>;
```

S2's base_inspection is a proposed narrow addition to its readback: S4 needs the existing name/privilege/deployment/checksum/restore getters before ledger reads without rejecting *deferred* catalog completeness as though it were a final verdict. It exposes observations only. S2 validates request deployment/checksum against scope.release. validate_applied_catalog checks the live scope binding and reads ONLY scope.applied_prefix internally: no caller prefix/object-vector argument. Thus facts from another scope cannot be paired even for the same DB/release. Prefix lifetime/type alone is insufficient; bind captured S2facts to the exact active scope. Consuming facts prevents replay. Prefix stays borrowed from scope, and final physical comparison is synchronous over captured catalog facts, avoiding a mutable connection borrow overlapping that prefix borrow.

Existing standalone inspect_database and inspect_schema APIs/tests remain compatible; **startup must not call their independent transaction wrappers inside this scope**. Owners refactor their private query helpers for reuse. No nested BEGIN, reconnect, post-close physical read or secondary verifier. Manual fixed BEGIN/ROLLBACK on the owned raw borrow is an acceptable S3 implementation without self-referential Transaction storage, unsafe lifetime extension or vendor change.

## Exact consuming order in existing startup.rs

The existing signature remains:

```rust,ignore
pub(crate) async fn verify_prerequisites(
    config: &EffectiveConfig, release: &VerifiedInstalledRelease,
    credential: &SecretValue, policy: &ConnectionPolicy,
) -> Result<(), StartupFailure>;
```

1. Create one absolute deadline (now+30s), derive S1parameters from the already resolved DatabaseRef and connect under that deadline. Connection failure retains NotConnected. No second resolver or selection.
2. Move the resulting connection into an `async move` assessment future BEFORE any fence await. It owns begin/active scope/cleanup to make cancellation close/drop ownership deterministic; no borrowed connection survives outside the future. Progress is Connected after actual connect.
3. SchemaObservation::begin derives the SAME existing deployment/fixed migration-lane key from its retained release, performs pg_try_advisory_lock_shared **before BEGIN**, then begins one REPEATABLE READ READ ONLY transaction with fixed pg_catalog search_path and bounded local query settings. A conflicting writer returns InProgress immediately; do not wait on a stale preselected data snapshot. The advisory function's preceding autocommit snapshot is not reused for catalog/ledger data.
4. S2observe_in_scope captures complete bounded relevant catalog, phase0, marker/name/deployment/hash/restore and all privilege/role closure observations on that SAME transaction. Before ledger reads, reject invalid base/profile/name/restore facts; blank remains SchemaIncompatible(schema0), nonblank with !phase0_exact is DatabaseInvalid. Do not apply the old final UnexpectedNonempty/whole-issues gate merely because additive objects exist. No unvalidated/spoofed ledger relation is queried.
5. S3verify_applied_prefix reads actual ledger/live-lock state in that same scope, uses its retained VerifiedInstalledRelease and complete signed SQL inventory, validates checksums, sequence, finite ordered time/state/history and exact range, and retains a sealed proof only for a supported compatible APPLIED prefix. No future/unapplied effects, raw expected lists, seeded row as sole proof or suffix-only history. Existing restricted parser is reused for read-only interpretation, never SQL execution.
6. S2validate_applied_catalog consumes the captured bound facts and compares the exact eight phase0 shapes PLUS a bijection with the sealed applied effects: schema/name/kind, exact supported ordered columns/types/nullability/PK/constraints/hazards. Missing/unknown/drift/future/unsupported structures deny. Only deferred completeness can be resolved; no privilege/marker/restore issue may be cleared by a signed prefix. S4 applies the existing final name/privilege/deployment/checksum/state/issues gates and SchemaInspection::require_serve_compatible. ProductionAdmission stays DescriptorAuthorityUnavailable.
7. On every ordinary assessment result, explicitly close the scope within the SAME absolute deadline: ROLLBACK, checked true pg_advisory_unlock_shared exactly once, consuming connection close. No `?` escapes while leaving a live scope outside the cleanup path. Failure of assessment or cleanup never promotes progress. After all proofs AND successful cleanup only, report PrerequisitesVerified followed by existing DatabaseAuthorityUnavailable. No READY. Query/validation error does not become positive merely because close succeeded.

The session fence conflicts with the normative executor's existing exclusive xact lock throughout assessment. Writer before acquisition is refused; writer committed before acquisition is included by the later snapshot; writer arriving later waits until cleanup. Executor lane, actual30s lock timeout and SQL/APPLIED atomicity remain unchanged. This coordinates normative writers, not arbitrary superuser DDL or a new distributed currentness promise after scope close.

## Deadline, cancellation and safe error mapping

Use one outer timeout_at(deadline, owning_assessment_future), including begin/queries/cleanup; pass that same absolute deadline into scope. Never reset30s per stage or leave an unbounded graceful close after timeout. S3 tracks fence/TX state privately, purely for cleanup; failure/partial begin still owns the connection. No pool/connection/Transaction/Row is returned. Drop does not synchronously run async rollback/unlock: it destroys the owned driver/socket, and PostgreSQL releases TX/session locks when disconnect is observed. S1 reviews this exact diff; S5T08/T10 must establish bounded eventual backend/fence cleanup. No detached cleanup task, blocking async Drop or unsafe self-reference.

| Cause | Existing public blocker / exit / progress |
|---|---|
| S1 invalid parameters/credential syntax/trust input | DatabaseInvalid /78 /NotConnected |
| S1 connect failure/timeout | DatabaseUnavailable /69 /NotConnected |
| S2 IO/query/timeout or scope cleanup failure/whole deadline | DatabaseUnavailable /69 /Connected; never PrerequisitesVerified |
| Base phase0/profile/name/deployment/hash/restore invalid, bound-facts mismatch or final catalog rejection | DatabaseInvalid /78 /Connected |
| Blank/schema0 or incompatible range | SchemaIncompatible /78 /Connected |
| S3 InProgress/StaleNeedsInspection, including live fence refusal | MigrationInProgress /69 /Connected |
| S3 invalid sequence/checksum/timestamp/history/unsupported effect/transactional property | MigrationInvalid /78 /Connected |
| Complete combined proof and successful cleanup | DatabaseAuthorityUnavailable /69 /PrerequisitesVerified |

Keep existing fixed diagnostic strings and redact values/SQL/driver errors. No arbitrary lock-conflict75 startup path is invented; migration executor lock timeout remains its own unchanged contract. On simultaneous proof/cleanup failures, cleanup uncertainty must not advertise positive prerequisites; propose DatabaseUnavailable with Connected and private safe diagnostics. Earlier SnapshotError handling is outside this edit and unchanged.

## Ownership, remaining proof and gates

No additional path requested. Source changes, once approved, stay in startup.rs and a genuinely needed startup_tests.rs declared inside that owned module; no S1mod.rs export or dependency required. Shared production implementation is NOT authorized by this proposal. S2/S3 own all their code and exact type definitions; S1 must cross-review connection ownership/cancellation/fence cleanup. Chief resolves the concrete differences above and accepts actual S5historical R1-T01 first.

After both gates: consume exact owner source commits, implement only this existing continuation, target compile/orchestration/error/cleanup paths and run S5 actual same-DB executor -> object/APPLIED -> startup T02–T10. No mocked schema/SQL/lock result counts as PostgreSQL proof. New ordinary test counts come from inventory, not a quota; preserve all281 old ordinary names,8isolated names,17historical executions,66original cases,68A–R rows,35+14old rows and all required legacy counts. FullCI only after Chief freezes corrected source/control. No placeholders RESULT/ACCEPTANCE_RESULTS/FINAL_HANDOFF will be overwritten inside qualified inputs; later actual reports are separate.

## Confirmed progress at this readback

R1 overall last Chief-confirmed floor: ░░░░░░░░░░░░░░░░░░░░ **0% (+0pp)**.

| Stream | Last centrally confirmed floor (not a reassessment of peer work) |
|---|---|
| S1 | ░░░░░░░░░░░░░░░░░░░░ 0% |
| S2 | ░░░░░░░░░░░░░░░░░░░░ 0% |
| S3 | ░░░░░░░░░░░░░░░░░░░░ 0% |
| S4 | ░░░░░░░░░░░░░░░░░░░░ 0% (+0pp; unapproved shared-seam criterion not complete) |
| S5 | ░░░░░░░░░░░░░░░░░░░░ 0% |

Done: published source/normative/peer readback with exact proposed orchestration. Current: common seam and historical reproduction gate. Remaining: approved implementation, actual targeted acceptance, frozen qualification and delivery. Blockers: Chief approval of common API plus accepted S5 R1-T01; this is the explicit OWNERSHIP/API_SEAMS gate, not missing owner authorization of the correction. Historical DEV07engineering100 stays historical; audit1/audit2 CORRECTIONS_REQUIRED, achieved_levelNONE, production_ready=false. No main/frozenD2/merge/deployment/DEV08 changes. Five existing streams only, no agents or new sessions.
