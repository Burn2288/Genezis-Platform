# S1 DEV-08 normative review

Status: DESIGN_REVIEW_DELIVERED / IMPLEMENTATION_NOT_STARTED. Base e235e7c64d75cbc8a2023b845ddb889b8168989c, tree 8469aac530d9547a8c3395fcc753841fee5a2dba. Frozen docs/d2/v2 tree verified edc8f929ceea476e7a3a269e6417b69d10247f5f. New branch dev/dev-08-stream-1 starts at that exact base. Chief preliminary ownership/seams at 9b75975a were read; they are constraints awaiting exact signatures. Only own documents change. Chief owns updating AGENTS.md with the new permanent directive; S1 does not edit that foreign file. Personally performed, no subagents/new sessions/delegation.

## Task 2/3 dependency decision

ROADMAP.md:22–23 and docs/roadmap/TASKS.md:28–55 place transaction foundation after Core scaffold. Task 3's minimum is actual commit/rollback/replay over documented atomic sets, with mandatory audit failure preventing protected success. Task 2's historical status prose does not establish a fully installed production system. DEV08 authorization supersedes old DEV08 prohibitions, not the existing runtime authority denials.

Accepted DEV07 supplies one env-free PostgresConnection, VerifyFull/exclusive configured CA, resolved credential parsing and consuming close (connection.rs:61–110), bounded read-only catalog observation, signed migration history and coordinated snapshot/fence. startup.rs:133–222 ends in DatabaseAuthorityUnavailable even when prerequisites are verified. migration.rs:576–581 production apply remains AuthorityUnavailable. No installed product writer/admission/Registry authority follows from those observations. MigrationCoordinator/SchemaObservation is read-only/executor infrastructure, not a product UnitOfWork.

Therefore implement transaction machinery with no production-active constructor and exercise it through existing nondefault dev07-isolated-harness + debug_assertions + Linux contour. Do not silently add an alternate connection subsystem, pool, installer, schema migration, credentials path, arbitrary runtime SQL facade or authorization token. Product table shapes required by S2–S4 are S5 disposable fixture DDL, not auto-created production tables. Missing installer/current actor/scope/authority prerequisites remain a concrete production blocker; they do not block authorized fixture execution. No new auditor permission request is needed for routine type reconciliation by Chief.

## Normative sources and requirement mapping

References are line numbers at the exact base; D2 text takes precedence over these summaries. DEV08-S1-* are proposed local trace IDs, not invented D2 identifiers.

| Local requirement | Normative source | Implication for S1 |
| --- | --- | --- |
| DEV08-S1-OWN | 03_ARCHITECTURE.md:33,64,66–76 | MOD06 coordinates one transaction; each owner uses closed typed storage port; handler has no common SQL handle; no network call under SQL locks. |
| DEV08-S1-ATOMIC | 03_ARCHITECTURE.md:78–80; 10_DELIVERY_STATES.md:15–19 | Authorizing checks/current epochs, mutation receipt, aggregate, required audit and any event/outbox form one local atomic set. Audit failure denies admission; proof consumption belongs in this set when applicable. |
| DEV08-S1-VERSION | 10_DELIVERY_STATES.md:9–11; 09_DATA.md:5,14; 15_ACCEPTANCE.md:48/X-06:127 | Create version1; CAS n→n+1; failed guard changes nothing; no lost update. Logical positive integers vs physical bigint handled explicitly by S2, not a made-up universal version cap. |
| DEV08-S1-REPLAY | 10_DELIVERY_STATES.md:13; 09_DATA.md:529 onward,2236–2261; 15_ACCEPTANCE.md:X-06:127 | Tagged authority scope/actor/trusted child/version/nullable target/key; semantic input includes expected version; same receipt/version on eligible replay; no replay-as-authorization; rollback leaves no success/replay residue. |
| DEV08-S1-AUDIT | 03_ARCHITECTURE.md:68,80; 09_DATA.md:639 onward,1000 onward; 10_DELIVERY_STATES.md:17 | Required audit and immutable mutation/result receipt share transaction. No generic audit JSON or OP/product authority equivalence. |
| DEV08-S1-PORT | INTERNAL_PROTOCOLS.json:10,124,283–286 (representative typed owner procedure); 03_ARCHITECTURE.md:66,72 | Expected version/current authority checked under fixed owner queries; stable lock order; VERSION_CONFLICT is business conflict, not a successful no-op. No public raw connection/repository executor. |
| DEV08-S1-OPS | OPERATIONAL_STORAGE.md:9,12,15,77–81,107 | Existing operational migration/config/source authority is distinct. UOW does not make installer/config/native receipt or source descriptor available. |
| DEV08-S1-EVIDENCE | 15_ACCEPTANCE.md:X-06; IMPLEMENTATION_LEVEL_MATRIX.csv header and FUNCTIONAL_TEST rows; DEV08 assignment A–P | Real PostgreSQL commit/rollback/concurrency evidence, exact source and regression inventories; fixture result is not global achieved-level or production readiness. |

Read DATA_DICTIONARY field inventory and source-level version/receipt definitions as owner-specific contracts: S1 must not add version schemas or replay fields. D2 has many product-specific atomic sets; DEV08 builds their narrow shared transaction mechanism and does not claim their handlers/proof/Registry/custody/MFA are implemented.

## SQLx and lifecycle findings for implementation

Existing PostgresConnection owns Option<PgConnection> and has only crate-private mutable access. Borrowed sqlx::Transaction<'c,Postgres> cannot be stored beside its owner without self-reference. SQLx0.8.3 Transaction owns MaybePoolConnection which here accepts a borrowed connection or PoolConnection, not a bare owned PgConnection (vendor/sqlx-core/src/transaction.rs:72–94; pool/maybe.rs:5–41). Do not use unsafe lifetime widening, self-referential struct or introduce a pool solely to bypass this.

Preferred implementation retains owned PostgresConnection, issues fixed BEGIN/COMMIT/ROLLBACK on its private connection and exposes only internal trusted storage access. SQLx Transaction Drop queues rollback (transaction.rs:244–256); it does not await rollback or certify completion. Cancellation must drop the owned socket; server cleanup is eventual. Each explicit terminal operation consumes UOW and closes the connection under the original caller deadline, including failures; no borrowed session returned to callers and no detached cleanup task.

Important false-success edge: PostgreSQL COMMIT in an aborted transaction can complete as ROLLBACK. A plain Ok from executing COMMIT is insufficient if an earlier error was swallowed. Ports must poison UOW on SQL/domain failure, and commit must verify the live transaction is not aborted before sending COMMIT. Only fixed storage ports may use the connection; they must never execute transaction control or swallow failure. Deferred constraint failure at COMMIT is failure; transport loss after sending COMMIT is indeterminate, never presumed rollback or success. No blind automatic retry of possibly committed mutations.

Concrete limit: this lifecycle is single-primary local PostgreSQL only. No distributed transaction or external I/O atomicity. Deadlines are operational limits, not new D2 authority/expiry rules. An inherited absolute deadline bounds waits and cleanup but does not forcibly preempt arbitrary synchronous CPU work. Commit acknowledgement and successful cleanup must precede public result delivery; uncertain or acknowledged-but-cleanup-failed outcomes require exact durable receipt reconciliation before retry/result delivery.

## A–P planned evidence, not executed results

Each future row must carry exact source SHA, normative ID, expected/actual, command exit and raw path in S5's matrix. All current actual fields are NOT_RUN; no old expensive run was repeated for this review.

| Check | Expected probe / responsibility |
| --- | --- |
| A | Locked clean compile after integration, default and nondefault harness; S5/Chief. |
| B | Actual aggregate+result+required audit committed once; second connection sees all only after confirmation; S1/S4/S5. |
| C | Explicit rollback and dropped/cancelled UOW leave no aggregate/result/audit/replay residue after bounded backend cleanup; S1/S5. |
| D | Stale expected version fails; no mutation or successful receipt; S2/S5 with UOW poison/rollback. |
| E | Two actual PG connections race same expected version; one wins, other conflicts; S2/S5. |
| F | Winner advances once; no lost update/partial loser audit/result; S1/S2/S4/S5. |
| G | Eligible identical semantic key returns original committed result/version; fresh visibility separately required; S3/S5. |
| H | Same key, changed semantic payload denied; no second result/mutation; S3/S5. |
| I | Concurrent same semantic key serializes before create; one committed result; rollback releases claim; S3/S5. |
| J | Real required-audit insert failure aborts all protected writes, no success; S4/S5. |
| K | Persisted result/receipt/audit refer to same operation/scope/version and commit; S4/S5. |
| L | PG statement error, swallowed-aborted-tx attempt, deferred COMMIT constraint failure, disconnect/cancel around commit produce no false success. Unknown commit stays unknown, not asserted rollback. S1/S5; proxy/barrier choice requires exact reproducible trigger. |
| M | Production active UOW unavailable; raw SQL/context/fixture capabilities not reachable in default/release build; scope and audit completion bindings reject substitution. S1/S4/S5. |
| N | SQLSTATE mapped to closed errors; no raw database error, SQL, DSN, payload or secrets in Display/Debug/logs; S1/S5. |
| O | Existing startup still stops at unavailable authority; no READY/listener/snapshot/admission enabled by UOW; S1/S5. |
| P | Preserve 290 ordinary Counter, 11 isolated names/160 executions and accepted 68+21+8+2 matrices; old inputs/assertions untouched. Run required regression once on final integrated source, not for document-only delivery; S5/Chief. |

S1 design handoff complete; implementation awaits exact Chief common API/ownership publication, while fixture/error/lifecycle plans above are available now. No production source changed, no achieved level or independent PASS claimed. Progress credit remains unassigned pending Chief's agreed per-stream weights; global last confirmed0%, S1 last confirmed0%, other stream states not inferred.
