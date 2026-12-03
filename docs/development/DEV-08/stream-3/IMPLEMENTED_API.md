# S3 implemented API checkpoint (storage implementation continues)

Actual owned idempotency.rs types/getters published now for S2/S4. No composed
build claim yet: module wiring/UOW/schema/audit sources are parallel dependencies.
No dummy claim/complete/replay SQL implementations are supplied in this checkpoint.

ReplayClaim getters: binding()->&TransactionBinding, claim_id/scope_kind/scope_id/
actor_id/command_id/payload_sha256/expected_version_text()->&str;
tenant_id/global_owner_id/target()->Option<&str>; contract_version()->i64;
expected_version()->&genezis_contracts::PositiveInteger; payload_value()->i64.
S2 may parse expected_version_text into its RecordVersion or add a read-only
conversion from PositiveInteger; no numeric narrowing through float.
PendingResult and ReplayResult getters: binding(),record_id(),version()->i64,
mutation_receipt_id(),audit_event_id(),event_id(); PendingResult also claim_id(),
payload_sha256(). All are crate-only, fields private, redacted Debug, no constructor
or owned raw JSON getter for callers.

SelectedReplayContext::fixture(FixtureScope,FixtureActor,FixtureChild) is feature+
debug+Linux only. Selectors finite:TenantA/B,GlobalOwnerA/B;ActorA/B;Create/Update.
IDs:fixture-tenant-a/b,fixture-owner-a/b,fixture-actor-a/b;
commands dev08.fixture.create.v1 / dev08.fixture.update.v1; contract_version1.
These are synthetic descriptor identities, not real product child authority.
production_context() unconditionally AuthorityUnavailable before DB access.

CanonicalMutation::fixture(key:String,target:Option<String>,expected:&str,value:i64)
->Result<Self,TransactionError>. This finite nonsecret fixture input creates its
own canonical digest; no raw JSON/digest injection. PositiveInteger exact normalized
string and i64 value exact string are included in internal JCS envelope along with
target/contractversion; no binary64 rounding. Correlation request ID is absent.
Claim retains context/key/target/expected/digest and same-TX claim obligation.

Required S4 AuditedMutation read-only getters to finish SQL: binding,claim_id,
payload_sha256,record_id,version(i64),mutation_receipt_id,audit_event_id,event_id.
S3 constructs exact closed JSON from those actual same-TX values, not caller JSON.

Peer discrepancy noted, NOT silently resolved by inventing schema: S5's currently
published schema at a551a605 uses dev08_fixture.* tables/authority_fact/privacy_fact
and aggregate(value); Chief approved API uses public.dev08_fixture_* and record
(payload_sha256). S1 checkpoint eb90b921 uses ClaimObligation/register_claim/
resolve_claim rather than common CompletionObligation names; S3 follows actual S1
claim API (no new UOW). Before SQL integration Chief/S5 must publish authoritative
physical schema and authority/privacy/restore fields. S3 continues pure unit/helper
implementation meanwhile; no source in another owner's files is edited.

## Checkpoint 2 — actual shared storage functions implemented

S5 e967f476 now publishes the six approved public tables; S1 090dffde now publishes
CompletionObligation/register_obligation/resolve_obligation and supplemental errors.
The earlier physical/API discrepancies above are historical and resolved by those
owners' bytes. S3 now uses these actual APIs, UOW.run for every SQL await, fixed
public schema, actual authority allowed/revoked/deleted/restore/expiry row lock,
semantic INSERT ON CONFLICT + fresh READ COMMITTED lock/reread, complete's closed
same-audited-result persistence and fresh replay exact receipt/audit/event joins.
No external constructor/result JSON or authorization callback. Every local failure
poisons UOW; driver/timeouts handled by UOW.run. In-flight claim obligations remain
unresolved until complete or valid existing-row path. Expired identities not reused.

Actual S4 getter spelling b577d7f6 is supported without new authority:
ReplayClaim::payload_digest alias; PendingResult::{aggregate_id,aggregate_version,
payload_digest,receipt_id,audit_id}; ReplayResult::{aggregate_id,aggregate_version,
receipt_id,audit_id}. Original checkpoint getter spellings remain read-only aliases.
AuditedMutation consumed through S4 actual binding/claim_id/aggregate_id/
aggregate_version/payload_digest/receipt_id/audit_id/event_id getters.

Closed stored JSON exactly record_id:string,version:positive i64,
mutation_receipt_id:string,audit_event_id:string,event_id:string; unknown keys and
malformed/duplicate fields denied. No arbitrary personal field is stored; deletion/
revocation/privacy unavailable denies replay rather than exposing cached content.
Canonical request finite value is a nonsecret i64 fixture payload, not arbitrary
product JSON. Context fixture constructor feature+debug+Linux only; no product
caller can instantiate closed context/claim/result. Production context still denies.

Pure tests appended: exact normalized expected integers (including >2^53 and
above-bigint), nullable target/key partition, closed result tamper rejection,
redacted diagnostics/product authority. A composed compile/runtime result is not
claimed until the actual S1/S2/S4 modules and S5 schema are integrated/tested.
S4 must use semantic_claim_id in all three inserts as required by the now-published
schema; its b577d7f6 SQL omitted that nonnull column. No S4 edit performed by S3.

## Actual first composed build attempt (failure preserved)

Temporary composed source53fa2d3e35336c5f6cd86cfcfe16b183a6fabf13 /
d0da568d540f7e245eec5130d8d4173652b521ed merged exact real S1/S2/S4/S5 branches
with S3 source0c92b8cc, no extracted or mocked module. `cargo test --locked -p
genezis-runtime --lib postgres::idempotency::` exit101. Nine E0599 errors originate
in S4 transaction_audit.rs requiring S2 PendingMutation::payload_digest and
aggregate_version, while S2 publishes payload_sha256 and post_version. No S3
compiler error was reported; that is NOT a passed S3 test. Raw command/source/tree/
stdout/stderr/hashes are in evidence/stream-3/compose-01. S3 does not edit either
foreign file; S4 should consume actual S2 post_version().to_postgres()/payload_sha256
or Chief coordinate exact read-only aliases with S2. Retesting requires actual
owner correction, no local dummy API or assertion suppression.

## Composed tests resolved

Actual S4 owner4f014821 corrected CAS method consumption; compose-02 then exposed
own expected-version Display/sentinel issue. S3 fixed it in2cd591c8 and added the
explicit guard test in dabc1344; actual default/feature each5passed in compose-03.
Final compose-04 includes S1 full facade6462cb11 and also5passed. Exact full SHA/
tree/source applicability/raw logs are in COMPONENT_HANDOFF.md and own evidence.
Earlier mismatch/failure paragraphs are preserved history, not current blockers.
