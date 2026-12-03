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
