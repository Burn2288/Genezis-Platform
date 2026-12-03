# S3 implemented idempotency component — pending integrated PG acceptance

S3 implementation source dabc1344c701018473834a2d6174f4973b643a15 /
dc8ce3227248b1f7e275001e8ce1c447f863ca9d on dev/dev-08-stream-3. Integration
consumes this branch's sole production delta: new postgres/idempotency.rs. Chief
approved base181f292c retained. Only own source/report/evidence paths edited; no
foreign module, Cargo/vendor/old programs/tests/main/frozenD2 changes.

## Implemented behavior

Finite closed synthetic contexts select exact tagged tenant/global-owner, actor,
create/update child and version1. No active product context constructor;
production_context returns AuthorityUnavailable/NotAttempted before SQL. Registry,
installer/product authority and secret-intake/OP/bootstrap lanes are not invented.
The facade's fixture scope selectors are explicitly synthetic, not authorization.

Canonical nonsecret fixture value/target/exact expected version and contractversion
are JCS/SHA256 bound. Expected/value integer tokens are internal exact strings in
the hash envelope, never rounded through binary64; equivalent positive integer
notation normalizes identically. Key is exact semantic namespace, not payload;
NULL create target distinct from nonempty existing target. Original request ID
is absent, no caller digest or arbitrary JSON enters this port. Current D2 child
schema version1 retained in key and digest. Fixture key nonempty is its explicit
closed schema contract, not a new global product requirement.

Claim verifies actual locked fixture authority/current visibility/revocation/
deleted/restore/expiry facts, registers an S1 obligation and INSERTs the semantic
UNIQUE reservation BEFORE aggregate creation. ON CONFLICT waits on that real key;
a new READ COMMITTED statement locks/rereads winner. Changed digest conflicts;
malformed/expired/unfinished receipt denies; no second aggregate or key reclamation.
Same-TX uncommitted CLAIMED row is not durable success; unresolved obligation blocks
commit even if the caller drops the token. Only complete writes COMMITTED with the
exact closed result from S4's actual audited mutation and resolves that obligation.
All guard failures poison UOW; every SQL await runs via S1's original deadline/
cancellation guard. No independent transaction/connection/commit/savepoint.

Completion checks exact UOW/claim/digest/target/version and S4 identity; safe JSON
has only record_id,positive version,mutation_receipt_id,audit_event_id,event_id.
Replay candidate is private and bound to the same UOW/context/digest/target. Fresh
revalidation checks locked actual authority again and joins exact committed receipt,
audit,event/claim/scope/actor/child/digest/aggregate/version relations. It returns
the original saved receipt/version, not a reconstructed current record. Deletion/
revocation/privacy/restore denial emits no cached personal fields; no arbitrary
personal payload is stored. Historical result version survives later CAS.

Expiry is DB created_at+604800seconds; no replay update/extension. Expired identities
are not reused or purged automatically, even if retained for unresolved/backup/
privacy references. Every result remains pending until S1 confirmed commit; S4
RequiredCompletion/S1 facade release safe output only after matching CommitReceipt.

## Actual checks, all exact-source bound

Published temporary composed subject f7f715867fb0f5eeccf9cf8ae1a1d47277d03b87 /
fe72ee54a39d3162141cc4ac3c873b9f6172a5dd, branch
 dev/dev-08-s3-composed-check, NOT Chief qualified source. Its owner sources,
actual blobs/SHA-256 of all relevant modules/schema/Cargo inputs and S3-byte equality
are in evidence/stream-3/SOURCE_APPLICABILITY.json. It merges genuine S1/S2/S4/S5
code; no mock UOW, extracted module, fake authority context or local peer repair.

- compose-01: actual native build exit101, nine S2/S4 getter mismatch errors;
  retained, later fixed by actual S4 owner source4f014821.
- compose-02: actual build succeeded but tests exit101,3passed/1failed. Own assertion
  found PositiveInteger Display normalized with e0; create sentinel was also
  incorrectly compared as text. Source2cd591c8 fixes exact mathematical comparison,
  dabc1344 adds explicit mode/normalization guard test. No unrelated test weakened.
- compose-03: exact composed subject ea140f1d0918423c89f9abecf9dd7a6a4d779cbe /
  53fdd65871613ef5e10b080218e8d1ae5e20dd36: default5passed/0failed/173filtered;
  isolated5passed/0failed/173filtered. Five unique tests, not ten independent cases.
- compose-04: final subject f7f71586 above includes actual S1 full isolated facade;
  isolated5passed/0failed/173filtered, exit0. It proves all active executor calls
  compile with actual peers. Default did not need repeating for feature-only
  facade change; identical S3 production/test blob applicability is recorded.

The five tests verify exact normalized/large integer distinctions, NULL target/key
partition, closed stored-result tamper/duplicate/unknown fields, diagnostic redaction
and immediate product denial, plus actual create/update/unknown-child mode guards.
These are actual cargo unit runs, not actual PostgreSQL execution of S3 SQL.
All raw commands/exits/stdout/stderr/hashes are in compose-01…04; no failures omitted.

No Docker/database/credential/container/volume created by S3's Rust-only checks;
cleanup not applicable, no PG cleanup proof inferred. Full regression/CI not run.
S5 owns actual G/H/I concurrency, seven-day boundary, privacy/revocation/restore,
rollback/audit integrity and lost-ack acceptance on integrated PG16.8. Those are
still required before DEV08 qualification; unit evidence does not replace them.

## Handoff state

Done: accepted normative review, real closed source implementation, actual default/
feature composed compile+five unit names with raw evidence. Current: integration
consumption and native S5 acceptance. No remaining source placeholder/dummy success.
No organizational permission blocker; dependencies are actual integration evidence.
S3 is ready to address concrete integrated failures, not claiming package complete.

DEV08 last confirmed10% [██░░░░░░░░░░░░░░░░░░], delta0pp here; aggregate is Chief's.
S3 review10+implemented55=65% [█████████████░░░░░░░], offered for Chief acceptance;
scoped actual PG/evidence25 and final integration10 remain unclaimed. S1/S2/S4/S5
current percentages not reassessed by S3. Historical DEV07 qualification remains
separate. No DEV09/merge/deployment; achieved_level=NONE;production_ready=false.
