# S1 UnitOfWork / isolated facade integration handoff

State: IMPLEMENTED_AND_ACTUAL_PEERS_COMPILED; S5_NATIVE_QUALIFICATION_PENDING. No independent audit/production readiness claim. S1 performed this work personally in the existing stream, without subagents/new sessions/delegation. All own production edits are unit_of_work.rs, unit_of_work/isolated.rs and postgres/mod.rs. connection.rs, Cargo/lock/vendor, phase0, old source/checkers/tests, main and frozen D2 are untouched by S1.

## Exact source roles

S1 implementation source ae64fc01a18bda55b905904b70f51177db356f59 / tree 591aa52e09d6b3bf80d82709f84ae9111106df40 is published in dev/dev-08-stream-1. It is the integration input for Chief, not a fully qualified final DEV08 source.

Separate real-source check branch dev/dev-08-s1-check contains composed source a2e9f697b6db4e338f49409a546e96a8537f3b67 / tree 6c3e7cc048dcf4bca850811fbd83159290749372. It merges S1 ae64fc01, actual S2 f2a2fd56a415bbf51b95c9957754f71e7bf172c5, actual S3 dabc1344c701018473834a2d6174f4973b643a15 and actual S4 61e1691a086c24fffdde552b613e07b44d0e03a2. No foreign source was edited to make compilation pass. Imported peer report/fixture histories retain their own ownership. Both source/tree identities are distinct from this report/evidence delivery. Check branch is ordinary Git tooling, not an AI session, final freeze, PR or main merge.

## Implemented lifecycle and boundaries

- Owned existing PostgresConnection, READ COMMITTED fixed manual BEGIN and pg_catalog search path; no self-reference/unsafe/pool/new credential/TLS subsystem. Absolute Instant deadline inherited across every SQL await and consuming terminal cleanup.
- Private unique Arc TransactionBinding; sealed CompletionObligation retained in UOW outstanding set. Tokens have no public constructor/Clone. Discarded claim/mutation/pending token cannot clear an obligation or waive required audit. S3 retains claim token until complete; S2 transfers mutation token to S4 binding.
- run applies original deadline, preserves logical poison and maps database errors to redacted fixed kinds. A cancellation guard drops the actual connection even if only a borrowed SQL future is cancelled while UOW remains retained. Timed-out work cannot return a reusable session. Public facade exposes neither UOW nor connection/SQL callback.
- commit consumes same-TX S4 RequiredCompletion on mutation or freshly validated replay. It checks binding/poison/outstanding obligations/deadline and runs a live preflight query to reject aborted-transaction COMMIT→ROLLBACK false success. Only acknowledged COMMIT plus successful close creates CommitReceipt. Definitive rejection is Rejected; missing acknowledgement after attempt is NotConfirmed; acknowledged commit with failed close is Confirmed plus CommitConfirmedCleanupFailed, withholding normal result. No blind retry or fabricated rollback after ambiguity.
- rollback consumes UOW and requires acknowledged ROLLBACK and checked close for RollbackReceipt. Other failures/drop/cancellation retain no reusable connection and make no synchronous server-release claim.
- Default product authority remains unconditional AuthorityUnavailable/NotAttempted before DB access. Active begin and external fixture facade exist only with existing nondefault dev07-isolated-harness + debug_assertions + Linux. Existing nondebug feature prohibition remains. No default/release authority adapter, installer, Registry, OP capability or product activation is added.

## Facade for S5

FIXTURE_FACADE_API.md and actual isolated.rs are the contract. execute_fixture accepts existing owned connection, closed request and absolute Instant. Request constructors create/update take finite S3 fixture scope/actor, semantic key, i64 nonsecret value, and for update exact target/positive expected-version text. No arbitrary JSON/digest/SQL/table/event/authority bool. Safe output getters expose only actual receipt ID, aggregate ID, i64 physical version and replay flag after confirmed commit. Debug is redacted.

Mutation path: S3 claim → S2 create/CAS → S4 actual receipt/audit/event → S3 complete → S4 bind → retain PendingOutput → S1 commit → PendingOutput.confirmed_result. Existing replay: S3 fresh eligibility → S4 prepare_replay → confirmed read transaction commit → original safe output. No fabricated replay mutation/audit.

Finite faults: RollbackAfterMutation, DropAfterMutation, DropClaim, DropObligationBeforeCommit, StatementErrorBeforeCommit, SwallowedStatementErrorBeforeCommit, WaitDuringQuery, CancelDuringQuery, plus None. Dropped extra obligation attempts commit with genuine completion and must fail CompletionRequired. Swallowed SQL error is an explicit negative fixture simulating a broken port; preflight must deny it. It is not production exception handling. WaitDuringQuery runs actual pg_sleep(60) under original deadline. CancelDuringQuery cancels run at min(original deadline,now+50ms); this is an explicit earlier fixture cutoff, never a refreshed production budget. Cross-completion probe takes two supplied owned connections, prepares a genuine completion in first, attempts second commit (expected ScopeMismatch), then rolls first back.

For audit refusal/deferred constraints/ACK loss/close failure, S5 uses actual bounded PG/role/proxy faults with the normal path. No simulated acknowledgement-loss result is injected by facade. After drop/cancel/deadline, independently observe actual backend/transaction disappearance and durable state within a bounded eventual window. A DroppedWithoutCommit enum does not certify acknowledged rollback. External cancellation of the whole facade future tests ownership at any await; phase-specific fault synchronization remains S5's responsibility.

## Actual checks and evidence

Final exact check source a2e9f69:

- cargo +1.85.0 check -p genezis-runtime --locked --offline: exit0, default build.
- cargo +1.85.0 test -p genezis-runtime --lib postgres::unit_of_work:: --features dev07-isolated-harness --locked --offline: exit0, seven own tests passed/zero failed/zero ignored. No source-extracted substitute, mocked peer module or dummy completion type used.
- rustfmt1.85 --edition2024 --check on both own UOW files and source/report git diff --check: exit0. Raw cargo stdout retains its original trailing empty line; delivery whitespace check uses git -c core.whitespace=-blank-at-eof diff --cached --check rather than altering hashed raw bytes. Rustfmt was installed in task-owned /tmp toolchain; no repository dependency changed.

Seven tests cover retained obligations after token drop, distinct scope identity, obligation counter exhaustion, unconditional production denial, commit knowledge distinction, pre-SQL request validation and diagnostic redaction. These are unit checks, not real PostgreSQL transaction evidence. Feature compilation also compiles actual facade and actual S2/S3/S4 ports.

Raw stdout/stderr, commands, exact source/tree and consumed runtime/Cargo/phase0 hashes are in evidence/stream-1/composed-03/CHECK_RECORD.json. Earlier actual source compositions b43ace70 (feature compile and five tests) and 3a2d9fb8 (default compile and seven tests) remain separately recorded in composed-01/02. They are not relabelled final tests. Initial missing-peer compilation failures in checkpoint-01/02/03 remain preserved, not hidden. Intermediate uncommitted checkpoint-02 explicitly has no exact-source qualification claim.

No old tests, full CI, real PostgreSQL workload, container/proxy, credential or native case was created/executed by S1 for this handoff. No background task remains; local toolchain/build caches and engineering check worktree retained for ongoing work. Warnings are preserved, not called compile errors.

## Remaining common acceptance

S1 code and exact API are ready for Chief integration and S5 actual execution. B–L real commit/rollback/CAS/replay/audit/uncertain ACK and cleanup cannot be credited from these unit tests. M/N/O/P source boundaries are maintained, but full integrated default/release exposure/privacy/startup/regression evidence remains S5/Chief qualification on frozen final source. No full CI before that integration/freeze. Concrete native/source findings will be fixed within owned S1 paths; no foreign-file repair performed here. No DEV09/merge/deployment/achieved-level authority.

Accounting: Chief NORMATIVE_REVIEW_ACCEPTANCE.json at181f292c confirms baseline_weight_earned10, so last published global DEV08 floor10% (+10 from previous S1-reported0). S1 delivers implementation+facade+actual-peer targeted integration for Chief acceptance; no individual implementation percent is self-awarded. S1 ACTIVE pending common native findings, individual last confirmed floor0 until Chief assigns credit; other stream individual percentages/states are not inferred from Git commit counts. Engineering qualification still pending, production_ready=false, achieved_level=NONE.
