# S1 final qualification inputs — static engineering confirmation

Scope of this turn: read source, identify own feature-only ordinary tests and native lifecycle acceptance inputs; no tests, discovery, build, collector, selfcheck or CI executed. Only this new document is authored. Engineering confirmation of S1's own component, not independent audit. After publication S1 stops this assignment.

## Exact consumed revisions

| Role | Commit | Tree |
| --- | --- | --- |
| Requested S5 qualification source | 9c5694964d8522b8a6d6f32315897dc99efda047 | 0f1d99ef804c9d65d61f39b3cb9188aa5f802507 |
| S1 implementation | ae64fc01a18bda55b905904b70f51177db356f59 | 591aa52e09d6b3bf80d82709f84ae9111106df40 |
| Earlier actual S1–S4 check composition | a2e9f697b6db4e338f49409a546e96a8537f3b67 | 6c3e7cc048dcf4bca850811fbd83159290749372 |

S1 UoW blob is 0252570d7232c8e2ce1fceeefb188a946d9437cc; isolated facade blob is 42071517336b7242a1852a95e98a43ea73de4107, identical at ae64fc01 and a2e9f697. S5 9c569496 does not itself contain those S1 files; it is a qualification implementation input, not already the final integrated X8. No final X8 SHA/tree is supplied by this assignment, so none is invented here. Chief must freeze the actual integrated source/control and bind all following evidence to that revision, not relabel earlier a2e9f697 results as X8 execution.

Read S5 native test, native_cases.json (32 cases), dev08_run.py, dev08_collect.py, dev08_inventory.py, dev08_native_driver.py, dev08_native_environment.py, dev08_native_facts.py, dev08_ack_fault.py, dev08_ack_proxy.py and retained DEV07 runner/environment relevant sections at the exact requested source. Line references below are at those revisions. Runtime behavior was not replayed in this turn.

## Two feature-only ordinary S1 tests

These are the ONLY two tests in unit_of_work/isolated.rs::tests at ae64fc01. They are ordinary #[test], not #[ignore]. Their enclosing isolated module is gated by all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"). They are separate from the five non-feature-only UoW unit tests, the old 11 isolated names/160 calls, and the cfg-selected dev08_transaction_real ignored integration target.

1. `postgres::unit_of_work::isolated::tests::fixture_request_validation_happens_before_connection_or_sql` — rejects empty semantic key and nonpositive expected version as InvalidRequest before any connection/SQL.
2. `postgres::unit_of_work::isolated::tests::diagnostic_format_never_contains_request_key_or_payload` — redacted Debug excludes fixture request key/value and committed receipt text.

Proposed exact final-X8 command, to be run by the qualification owner from a clean Linux checkout of frozen X8, with normal pinned toolchain/dependency environment and no RUSTFLAGS/native cfg injection. NOT EXECUTED by S1 here:

```sh
: "${DEV08_FROZEN_SOURCE:?set to Chief frozen X8 commit}"
test "$(git rev-parse HEAD)" = "$DEV08_FROZEN_SOURCE"
cargo +1.85.0 test -p genezis-runtime --lib --locked \
  --features dev07-isolated-harness \
  postgres::unit_of_work::isolated::tests:: -- --nocapture
```

This filter runs exactly these two tests for the pinned unchanged S1 blob; it does not run native fixtures or old tests. Acceptance: actual exit0, Counter of executed `test NAME ... ok` exactly the two names above once each, 2 passed/0 failed/0 ignored, guarded raw stdout/stderr, exact command/env/source/tree/input hashes. Listing names or compiling --no-run does not satisfy execution. Do not add --ignored or --include-ignored. If X8 changes these source inputs, rederive the expected list before freeze; never silently accept a different count.

### Confirmed qualification wiring gap QI-S1-01

At S5 9c569496, retained DEV07 qualification/run.py:62 executes default `cargo test --workspace --locked`; :65 only lists feature inventory/ignored names. dev08_run.py compiles the cfg-selected integration target with --test/--no-run and executes native cases, not the feature library ordinary tests. dev08_collect.py:26 fixes the full command list to old-regression/native-build/private-uow/private-binding/native-driver/native-selfcheck. dev08_inventory.py::full_paths has no feature-unit command logs. Thus these two tests are discovered but not executed by that full wrapper.

Required before claiming complete final qualification: S5/Chief add the above actual feature-unit step, finite raw paths and exact-name receipt to their owned runner/collector/inventory/control/source pins, and check them in the final result. Preserve old runner bytes and its historical counters; record the two feature-only ordinary executions separately from default ordinary results and old isolated counters. S1 makes no foreign edit. Prior seven-test evidence at a2e9f697 includes these tests, but is not evidence that the final X8 wrapper executes them.

## Native cancellation/deadline conditions

Existing source-defined cases:

| Case | Source request / expected client result | Required state/cleanup result |
| --- | --- | --- |
| L-deadline | fault=wait, deadline_ms=100; Error DeadlineExceeded, CommitStatus NotAttempted | No Committed outcome or safe fields; no durable record/claim/result/receipt/audit/event change; eventual backend absence. |
| L-cancellation | fault=cancel, default UoW budget15000ms; borrowed SQL future cancelled at min(original deadline, now+50ms); Error DeadlineExceeded, CommitStatus NotAttempted | Same unchanged atomic-set snapshot and eventual backend absence; no successful rollback/commit claim. |
| C-drop | DropAfterMutation; DroppedWithoutCommit | Unchanged final state after backend release, not claimed synchronous/acknowledged rollback. |
| C-rollback | RollbackAfterMutation; RolledBack | Actual checked rollback/close, unchanged final state. |
| C-claim-obligation / C-audit-obligation | CompletionRequired; no normal result | Dropped claim/extra obligation cannot waive completion; unchanged whole atomic set. |
| K-foreign-completion | ScopeMismatch | Genuine first-UoW completion rejected by second; no durable mutation/output. |

S1 source isolated.rs:218–247 performs actual pg_sleep(60) after a new claim, with the inherited absolute deadline; cancel branch wraps the borrowed run future in the earlier50ms cutoff. UnitOfWork::run has the connection-destruction guard and poison; final error path never delivers PendingOutput. S5 snapshot collector checks same database, full finite table facts/links, exact errors, no ingress syscalls and eventual zero backend count. Those are useful actual checks, not a timing proof by themselves.

### Concrete native timing/observer gaps QI-S1-02 / QI-S1-03

QI-S1-02: dev08_transaction_real.rs::execute records no operation/stage elapsed time or reached-sleep marker; dev08_native_facts.py::validate_case checks error kind but has no elapsed assertion for L-deadline/L-cancellation. Driver elapsed_seconds is whole Docker/native invocation overhead. Both missing the50ms cancellation cutoff and reaching the default15s budget can still yield the same DeadlineExceeded label; a100ms deadline expiring during BEGIN/claim can pass without proving the sleep/cancellation path. The80/90s subprocess timeouts are not evidence of100/50ms UoW behavior.

For a final timing claim, retain source-bound reached-stage evidence and monotonic elapsed from the actual UoW/borrowed-run boundary, with a predetermined engineering tolerance that distinguishes the intended100/50ms path from15/60s fallback. No exact hard-realtime or whole-container50ms claim is appropriate. If no such evidence is added, describe these cases narrowly as typed refusal+state/cleanup checks and keep deadline/cancellation timing unqualified. An additional synchronized PG wait observation or sanitized fixed phase marker can establish the executed stage; select the exact owner change before X8 freeze, not after a failing run.

QI-S1-03: native_driver.py:72–78 polls at most60 times with25ms sleeps, but each env.sql delegates to retained Environment.run's default120s subprocess timeout. BACKEND_ABSENCE.json stores attempt/count only, with no elapsed/observation timestamp; collector requires merely final count0. This is not a demonstrated seconds-scale total cleanup bound (worst per-query allowance can dominate). For bounded eventual cleanup evidence, define one monotonic observer deadline, cap each query by remaining budget, retain timestamps/elapsed+query exit/count, and validate the final absence within that window. Do not assert Rust Drop synchronously removes PostgreSQL backend/locks. client_connection_check_interval=100ms is configured and confirmed by S5; it aids disconnect detection but is not the measured release time or a UoW statement timeout.

## Actual COMMIT ambiguity conditions

L-commit-ack-loss uses proxy=true/deadline30000ms. Unlike a mocked failure flag, dev08_ack_fault.py:8–34 installs a deferred trigger taking advisory key81008001, holds that key in an independent transaction, observes actual genezis-core COMMIT waiting on it, then arms the opaque TLS relay hold BEFORE releasing the DB barrier. It reads the durable snapshot while the native process is still pending, verifies withheld response bytes, then orders drop. dev08_ack_proxy.py is a byte-bounded opaque relay, not TLS termination or a fabricated COMMIT response.

Accept this case only with all source-bound actual evidence together:

- Real COMMIT/advisory wait observed while the client process remains pending; barrier holder acknowledgment and orderly release retained.
- Hold control acknowledgment before barrier release; durable complete linked record/idempotency COMMITTED/receipt/audit/event set independently observed before dropping client response. Same database/rows/digest/version verified; no count-only inference of successful SQL.
- Positive held_bytes and server_bytes > forwarded_server_bytes while mode=hold and native still pending; relay termination/drop report with closed pair and no persisted packet buffers; bounded actual command exits/cleanup.
- Client outcome exactly Error/CommitNotConfirmed/NotConfirmed and NO receipt/record/version/replay success fields. Durable rows survive and equal the after snapshot. Unknown client acknowledgement is neither RolledBack nor Committed, and is never an excuse to run a second mutation.
- All raw paths, controls and binary/source hashes match final X8; no proxy-smoke or former temporary composition is substituted for the final native invocation.

The existing native_facts.py ack-loss branch checks that exact client outcome, durable-before-drop equality, held-byte counters, actual COMMIT wait marker and linked final state. This supports the intended distinction: server commit can be durable while the caller correctly receives no confirmed result. These are conditions derived from code, not a claim S1 executed or independently accepted the case in this turn.

### Terminal branch coverage limits QI-S1-04

The32-case input has L-sql-error and L-swallowed-sql-error before COMMIT plus L-commit-ack-loss. It has no native case provoking definitive deferred-constraint rejection at COMMIT (CommitRejected/Rejected), nor acknowledged COMMIT followed specifically by close failure (CommitConfirmedCleanupFailed/Confirmed). S1 code distinguishes both branches, but the earlier unit test checks error-type distinction only. Do not describe all terminal branches as native-covered. If the final acceptance claims branch coverage, add real synchronized PG/transport witnesses through their owners before freeze; otherwise retain this explicit limitation. L-swallowed-sql-error tests the aborted-transaction preflight, not a server rejection of an actual sent COMMIT.

ACK-loss has one request only; each following case resets fixture tables. It therefore does not demonstrate same-semantic-key recovery/replay following this exact ambiguous commit. G-original-replay proves ordinary committed replay separately. No automatic retry is performed by the facade. Keep ambiguity-safe denial and post-ambiguity recovery coverage separate; add the latter only if that recovery claim is made.

## Handoff and stop

Concrete action requests go to Chief/S5-owned wrapper/collector/observer inputs; no foreign files were changed. S1's only new file in this task is FINAL_QUALIFICATION_INPUTS.md. No accepted checks rerun and no independent PASS, completed native timing proof, final X8 identity or extra implementation credit asserted. Last confirmed DEV08 floor10% (+0); individual stream percentages remain Chief's accounting. S1 completes this static preparation assignment and stops; main/D2/DEV09/deployment unchanged and no new AI process created.
