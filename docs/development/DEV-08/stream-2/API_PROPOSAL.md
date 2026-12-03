# DEV-08 S2 API proposal — pending Chief common seam approval

Only S2-owned record_version.rs/cas.rs and this stream's reports. No source mutation. S1 owns UoW/context/commit-error/exports; S3 replay/semantic-key serialization; S4 audit/result consistency; S5 synthetic DB schema and actual A–P qualification. This proposes exact names for reconciliation, not a new product contract.

## Logical and physical version types (record_version.rs)

```rust
use genezis_contracts::PositiveInteger;
#[derive(Clone, Eq, PartialEq, Ord, PartialOrd)]
pub struct RecordVersion { /* private PositiveInteger; redacted Debug, no Display */ }
impl RecordVersion {
    pub fn one() -> Self;
    pub fn from_positive(value: PositiveInteger) -> Self; // infallible; no numeric cap
    pub fn positive(&self) -> &PositiveInteger; // explicit DTO access, not diagnostics
    pub fn postgres_compatibility(&self) -> Result<(), VersionError>;
    pub(crate) fn to_postgres(&self) -> Result<PgRecordVersion, VersionError>;
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VersionError { PhysicalRepresentationUnavailable, InvalidStoredVersion }
pub(crate) struct PgRecordVersion { /* private i64, valid positive bigint only */ }
impl PgRecordVersion {
    pub(crate) fn from_stored(value: i64) -> Result<Self, VersionError>;
    pub(crate) fn bind_value(&self) -> i64;
    pub(crate) fn logical(&self) -> RecordVersion;
    pub(crate) fn successor(&self) -> Result<Self, VersionError>;
}
```

No second JSON number parser; callers parse with accepted PositiveInteger. No f64/JS-safe/u64 cap. PgRecordVersion.successor is explicitly physical, not a universal mathematical-version maximum. Exact i64 projection can use existing PositiveInteger Ord and compact Display internally after bound comparison; no Display/Debug of caller values in errors. Logical values/opaque IDs may be returned only through approved result/receipt DTO fields, not blanket diagnostics. No credentials/payloads/query text/server errors in errors or Debug. No Serialize/Deserialize needed for S2 wrappers; common DTO owner controls wire numbers.

## Fixed transactional CAS ports (cas.rs)

Product owner ports/auth producers are not implemented in DEV08. Use one explicit synthetic transaction probe backend, not a dynamic generic product writer. Fixed table `public.dev08_fixture_record` (fixture-only, never added to phase0/product migrations): tagged scope kind+ID from S1 context, record_id, positive bigint version, nonsecret payload_sha256 char64; composite PK(scope_kind,scope_id,record_id). Fixture role/schema setup is isolated S5 admin preparation, not authorized installation. No arbitrary schema/table/column/where clauses in any caller argument. Future real owner adapters must supply their own fixed SQL and exact D2 guards; this probe is not a generic tenant DAO.

```rust
// Exact proposed S1 dependency names, to be reconciled in API_SEAMS:
use super::unit_of_work::{MutationContext, TxError};
use genezis_contracts::OpaqueId;

pub(crate) struct ProbeRecordKey { /* private record selector only; never scope/authority */ }
impl ProbeRecordKey {
    pub(crate) fn new(record_id: OpaqueId) -> Self;
}
pub(crate) struct PendingRecordVersion { /* private selected record/version; uncommitted */ }
impl PendingRecordVersion {
    pub(crate) fn version(&self) -> &RecordVersion;
}
pub(crate) enum CasError {
    VersionConflict, AlreadyExists, NotFound,
    PhysicalRepresentationUnavailable, InvalidStoredVersion,
    Transaction(TxError),
}
pub(crate) async fn create_probe_record(
    tx: &mut MutationContext<'_>, key: &ProbeRecordKey,
    payload_sha256: &[u8; 32],
) -> Result<PendingRecordVersion, CasError>;
pub(crate) async fn compare_and_swap_probe_record(
    tx: &mut MutationContext<'_>, key: &ProbeRecordKey,
    expected: &RecordVersion, payload_sha256: &[u8; 32],
) -> Result<PendingRecordVersion, CasError>;
```

PendingRecordVersion has no public constructor/Serialize/Display/unredacted Debug and is not successful commit evidence. Internal getters allow S3/S4 to PREPARE the same-transaction receipt/audit; delivery must wait for S1's acknowledged commit and committed result type. A pending return must never be rendered as public success. No CAS-specific COMMIT/ROLLBACK, pool/connect/secret reread, spawned task or nested independent transaction.

Required S1 interaction (names proposed, mechanics must be agreed before code): context provides crate-only borrowed connection/TX query access and an immutable tagged scope captured at UoW admission; public callers cannot construct MutationContext from a raw connection or claimed scope. Context records a fatal failure/poison and prevents commit after any failed guard/physical-range/storage error, even if a caller ignores S2's Result. S1 owns rollback/cancellation and typed TxError (safe codes, no raw driver source); S2 marks failure before returning an error. S1 production start remains AuthorityUnavailable until genuine required admission exists. An explicit debug-only isolated producer can create fixture contexts/scopes; it grants no product/OP authority. Chief/S1 choose exact test-only exposure/feature and exports; S2 will not edit Cargo/lib/mod or use DEV07's feature to silently claim DEV08 production authorization.

Two SQL statements are fixed typed ports:

```sql
INSERT INTO public.dev08_fixture_record
(scope_kind,scope_id,record_id,version,payload_sha256)
VALUES ($1,$2,$3,1,$4)
ON CONFLICT (scope_kind,scope_id,record_id) DO NOTHING
RETURNING version;

UPDATE public.dev08_fixture_record
SET payload_sha256=$4,version=version+1
WHERE scope_kind=$1 AND scope_id=$2 AND record_id=$3
  AND version=$5 AND version<9223372036854775807
RETURNING version;
```

$1/$2 come only from the context; key is a selector within that scope. New CREATE always returns1; expected1 sentinel/CREATE mode is handled explicitly by the coordinating command, not inferred as update-if-exists. Duplicate target is AlreadyExists and poisons this mutation TX; no ON CONFLICT DO UPDATE. Probe IDs are synthetic fixture selectors only. A future real create owner allocates its CSPRNG identity once after S3 serializes the semantic absent-create key (canonical NULL target, never empty/sentinel identity); replay never allocates a replacement ID. S3 must resolve a legitimate same-key replay BEFORE calling these ports.

UPDATE binds a range-checked physical expected value. Zero affected rows is NEVER success. Classify with a fixed same-scope `SELECT version ... FOR UPDATE` within the same TX: no visible target→NotFound; actual!=expected→VersionConflict; actual==expected==MAX→PhysicalRepresentationUnavailable. A matching non-MAX row appearing only after the zero-row UPDATE (for example a concurrent absent-create race) still yields VersionConflict, never success or an unconditional retry. Classification does not authorize or decide an unconditional write, and no actual row/version is disclosed in error. Do not precompute expected+1 and report overflow before proving it matches actual: stale MAX must remain a conflict. More than one returned row or invalid returned version is invariant/storage failure + poison. SQL's atomic predicate, not an earlier unlocked SELECT, decides the CAS winner.

No-lost-update witness uses two actual READ COMMITTED transactions targeting the same row/version: one provisional+committed v2, one VersionConflict, exactly one payload/result/audit set. S1 isolation choice must be fixed in common seams. Under a stronger snapshot isolation PostgreSQL40001 may instead be a typed transaction rollback; never hide it as success or blindly retry outside current admission/idempotency. Multi-record owner CAS order remains its normative coordinator order, not a new global lock architecture. Any failed second guard must poison/rollback all earlier writes in this UoW.

## Replay, audit and authority boundary

S3 stores the original PendingRecordVersion in its same-TX receipt; after acknowledged commit same-key/same-semantic-payload/current visibility returns that receipt's original version even if object later advances. Replay never calls successor/CAS and never substitutes a fresh version read. Expected version is part of semantic payload (10_DELIVERY_STATES:13); a changed expected version under the same key is not a retry of the original request. Different payload conflicts before mutation. S4 mandatory audit/result linkage runs inside the same S1 transaction. Audit failure, CAS conflict, duplicate create, physical exhaustion or unknown commit cannot leave partial aggregate/result/receipt/audit success. Commit-unknown is S1's explicit unresolved outcome, never permission to rerun CAS with a guessed newer expected version.

Selectors/version/digest/reference possession alone is not authority. No public SQL escape/boolean permit/HTTP route. Privacy checks and authorization of replay remain owner responsibilities and unavailable production prerequisites keep the whole contour closed. S2 does not implement full UoW, idempotency, mandatory audit, real product owner ports, registry or startup activation.

## Concrete A–P scenario plan (all NOT_RUN)

| Group | Proposed actual witness / expected |
| --- | --- |
| A | Locked existing toolchain build after agreed modules; unchanged dependencies/vendor. |
| B/C | Probe create1/update2 commits with S1; explicit rollback removes aggregate/result/audit. No provisional success delivery. |
| D | Stale expected1 after2 gives VersionConflict; no version/payload/receipt/audit change. Multi-write TX with later conflict rolls back earlier writes. |
| E/F | Two real PG sessions race from1; one final2, other conflict/rollback, exactly one update. No unlocked-read lost update. |
| G/H/I | S3 same-key replay returns original2 after later object3; changed payload/expected version conflicts; concurrent identical key executes once. |
| J/K | S4 audit failure rolls back S2 write; successful mutation/receipt/audit agree on exact new version. |
| L | Real SQL/transaction/commit-unknown errors give no success; S1 poison prevents commit if CAS error ignored. |
| M | Production start remains denied; fixture selector of another scope cannot mutate it; no caller SQL identifiers or forged context. |
| N | Debug/errors exclude record/scope/payload/DSN/driver text; large numbers never leak through error formatting. |
| O/P | Accepted startup still closed; preserve290 ordinary multiplicity,11 isolated names/160 executions,68+21+8+2 rows and all legacy/R1/R2/admission checks. S5 full exact-source pass only after integration. |

Additional numeric witnesses for D/E/L: accept mathematical1, 9007199254740992, MAX−1, MAX, MAX+1 and huge exponent without expansion; exact equality of equivalent accepted numeric tokens; reject stored0/negative. Persist MAX−1→MAX exactly; matching MAX update fails with no residual writes; stale MAX against smaller actual gives VersionConflict; above-MAX logical expected remains a valid RecordVersion but this storage adapter returns physical unavailability without SQL mutation. CREATE collision is not replay/upsert, update-missing is not create. These are storage/transaction semantics, so database cases require actual PostgreSQL16.8, not mock credit.

## Chief decisions required for implementation

Confirm S2's two source paths/inline tests, shared S1 context/query/poison/error signatures and exact fixed probe fixture schema; reconcile context tagged scope with S3 key semantics and S4 pending result/audit. Confirm fail-closed physical bigint limitation (no new universal cap/no DDL change) and production versus isolated exposure. Assign root exports/test feature only to their actual owner. No source edits or expensive regression run precede these seams. All approved work continues within DEV08 without another auditor permission request.
