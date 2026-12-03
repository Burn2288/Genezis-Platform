# DEV-08 S5 normative review

Status: REVIEW_AND_PROPOSAL_COMPLETE; implementation/qualification NOT_RUN. Exact base e235e7c64d75cbc8a2023b845ddb889b8168989c / tree8469aac530d9547a8c3395fcc753841fee5a2dba; D2 subtree edc8f929ceea476e7a3a269e6417b69d10247f5f. New direct DEV-08 instruction supersedes historical DEV08 NOT_AUTHORIZED. No main/D2/source/old-check modifications. Work performed personally, no delegation or new AI sessions.

## Task2 → Task3 dependency

`docs/roadmap/TASKS.md:28–41` describes the buildable Core skeleton, explicitly incomplete handlers and FUNCTIONAL_TEST preparation; lines43–59 require UoW/version/CAS/idempotency/audit and commit/rollback/replay probes. Historical task-card status text is not proof of absent accepted DEV07 code or a new authorization gate. DEV08 implements bounded Task3 foundations, not all unfinished Task2 infrastructure.

Accepted `crates/runtime/src/postgres/connection.rs:96–110` owns the connection and exposes connection_mut only crate-internally. Reuse it; do not introduce a pool, alternate connector, raw connection in public handlers or connection-string API. `postgres/migration.rs` coordinates migration admission, locks, SQL/APPLIED and rollback; it is not a product UoW or a production capability. `postgres/startup.rs:205–224` closes observation scope and returns PrerequisitesVerified/DatabaseAuthorityUnavailable even after successful observation. Keep that failure, exit semantics, cleanup and absence of published ready snapshot.

Missing full installer, trusted Registry descriptor/Identity/OP authority, proof consumption and production activation are real prerequisites. Neither a DB connection nor a synthetic fixture can mint them. Production entry stays fail-closed. A sealed debug-only isolated lane may exercise fixed transaction scenarios with synthetic scoped facts; it must not be callable as a production authority bypass.

## Normative decisions and references

All D2 paths below are relative to `docs/d2/v2/` at the frozen subtree. Lines are human review anchors; protocol IDs and schema pointers are semantic bindings.

| Binding | Exact source | Consequence for S5 |
| --- | --- | --- |
| DEV08-UOW | 03_ARCHITECTURE.md:60–88; 10_DELIVERY_STATES.md:15–21 | Closed owner storage ports; no public generic SQL handle. Protected mutation, receipt, audit, event and required outbox share one local transaction. Authority rows locked/revalidated before commit. External adapters outside TX. |
| DEV08-VERSION | 10_DELIVERY_STATES.md:7–13; DATA_DICTIONARY.csv:303 | Create1, CAS n→n+1; failed guard changes nothing. Replay returns original receipt/version, fresh read returns current version. Positive exact integers; never binary64/u64 global narrowing. Physical BIGINT columns in DDL are table adapter constraints, not universal wire-version authority. |
| DEV08-IDEM | 09_DATA.md:529–547,2241–2250; 10_DELIVERY_STATES.md:13 | Semantic key = tagged scope + actor + trusted selected child command + contract version + typed target + client key. NULL absent-create target has null-safe uniqueness; empty target rejected. Digest includes canonical input/target/expected version. Claim before aggregate creation. Same payload replay, changed payload IDEMPOTENCY_CONFLICT. Concurrent winner lock/re-read or bounded pending, no duplicate execution. |
| DEV08-REPLAY | 10_DELIVERY_STATES.md:13; 09_DATA.md:2250 | Recheck current visibility, deletion, scope and revocation before result delivery. Receipt retention7 days; expired replay needs current read/new explicit intent. No resurrection or implicit authorization. |
| DEV08-AUDIT | 03_ARCHITECTURE.md:68,72; 09_DATA.md:1531–1533,1757 | Required redacted audit and safe result in same TX as mutation/event/receipt. Failed audit cannot leave protected mutation successful. No fabricated Operation for local mutation. |
| DEV08-IP | INTERNAL_PROTOCOLS.json:2141,3143,6464 | IP-idempotency-record.write.v1, IP-audit-event.write.v1, IP-mutation-receipt.write.v1: typed writer contracts/schemas; generic fixture is not implementation of all product writers. |
| DEV08-OP | OPERATIONAL_STORAGE.md:3–19 | Eight phase-zero operational tables do not grant tenant authority; operational writers and product owners remain separate. Design DDL is not automatic migration permission. |
| DEV08-EVIDENCE | 15_ACCEPTANCE.md:30–32; IMPLEMENTATION_LEVEL_MATRIX.csv:317 | Semantic concurrency/authorization needs actual execution beyond JSON schema checks; evidence binds source, case, trusted context, expected/actual, exit, atomic writes and cleanup. FUNCTIONAL_TEST target is not achieved level. |

## Concrete qualification boundaries

Use actual PG16.8/160008 with verify-full TLS, pinned existing image digest, private random credentials, separate operator setup role and fixed non-superuser runtime role, no host ports. Fresh run-owned tables/schema and exact fixed SQL are test setup only. Do not edit phase0, old migration fixtures, old acceptance or Cargo/vendor. Native calls must go through actual S1–S4 typed paths; operator SQL is observation/setup, never substituted transaction implementation.

Concurrency uses independent actual PostgreSQL connections and explicit barriers; no sleep-only proof, no mock transaction. Capture ordered rows, counts, versions and IDs before/after, exact audit/event/receipt linkage. Commit transport ambiguity must produce an unconfirmed outcome with no reported success; a later authorized semantic replay may resolve committed state, never blind mutation replay. Test-only deterministic failpoints cannot enter normal builds or accept arbitrary external SQL.

Privacy guard registers run secrets before persistence/hash; retain bounded diagnostic codes, not SQL error text, payload, DSN, tokens or secret refs. Native traces must not capture read/write buffers. Explicit command exit/timing and source/tree, complete finite output allowlist, cleanup absence checks and tamper controls are required. No test yet executed; preparation vectors are NOT_RUN.

## Regression and delivery contract

Retain exact290 ordinary Counter, exact11 isolated names and160 old per-name executions, plus old68+21+8+2 requirements. Seal actual accepted DEV07 result/raw inventory from immutable delivery after Chief identifies its authoritative receipt; do not reconstruct execution counts from discovered names. Keep the 256/257 and real SqlFailed rollback proofs and all DEV01–06 checks unchanged. New DEV08 names/calls/rows are additional and counted from raw successful outputs.

Freeze source and all consumed programs/fixtures, exact Git modes/blobs/SHA256, tool/runtime identities and external control before one necessary full integrated run. Delivery contains raw facts; separate reporting points to it. Later reports do not cause costly test replay or retroactive attribution. Do not claim independent PASS, merge readiness, DEV09 or production activation.

Review dependency remaining: Chief publishes physical OWNERSHIP/API_SEAMS/CRITERIA and exact selected storage/authority seam; then S5 implements its owned harness/fixtures/collector/workflow against those imports. This is the explicitly requested source coordination boundary, not a request for renewed auditor authorization. Independent fixture/qualification design is supplied now.
