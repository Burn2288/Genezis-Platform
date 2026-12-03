# DEV-08 S4 normative review

Status: REVIEWED_PROPOSAL_ONLY; no production implementation, tests or independent PASS. Personally performed in the existing Stream4 session, without agents/delegation. Base `e235e7c64d75cbc8a2023b845ddb889b8168989c`, tree `8469aac530d9547a8c3395fcc753841fee5a2dba`; verified frozen `docs/d2/v2` tree `edc8f929ceea476e7a3a269e6417b69d10247f5f`. Branch `dev/dev-08-stream-4`. The new explicit DEV08 assignment supersedes historical DEV08 NOT_AUTHORIZED; Chief owns the master AGENTS/ownership update, S4 does not edit it.

## Dependency and authority findings

Task2/3: `docs/roadmap/TASKS.md:28–56` defines the Core skeleton as dependency of transaction/audit foundation, with commit/rollback/replay probes and mandatory-audit failure denial. Its historical task status text is not proof of missing accepted DEV07 code or permission to complete all remaining task2 features. Accepted connection.rs:86–110 provides environment-free SQLx configuration, VerifyFull TLS, disabled statement logging and an owned connection. Reuse it through S1; do not introduce a connection pool/subsystem. Accepted startup.rs retains DatabaseAuthorityUnavailable; migration.rs production apply_next still denies AuthorityUnavailable. Observation-only SchemaObservation is not a writable product UnitOfWork.

Missing production Registry/PDP/proof/config/install/admission producers cannot be replaced with booleans, actor IDs, public DTOs or persisted idempotency records. DEV08 may exercise fixed synthetic owner ports on disposable PostgreSQL16.8; production remains fail-closed. No implicit installation, product schema deployment, full ConfigController/MFA/OP_CASE or DEV09. Proposed sole source path is postgres/transaction_audit.rs, pending Chief's exact ownership and module export coordination.

## Normative trace (line references at the exact base)

| Local requirement ID | Frozen source | Required consequence |
| --- | --- | --- |
| S4-ATOMIC | 10_DELIVERY_STATES.md:15–19; 03_ARCHITECTURE.md:68,77–89 | Authorizing checks, owner mutation, receipt, required audit, declared event/outbox share one primary local transaction; audit failure denies/rolls back all. External IO stays outside. |
| S4-RECEIPT | 10_DELIVERY_STATES.md:11–19,81,103; 09_DATA.md:1000; INTERNAL_PROTOCOLS.json:6464 (IP-mutation-receipt.write.v1) | Durable actual receipt binds trusted scope/actor/command/intent/payload digest/aggregate/version. COMMITTED is derived publication, no independent mutable receipt state. Result follows the declared result target, not every changed record. |
| S4-AUDIT | 03_ARCHITECTURE.md:34,68; 09_DATA.md:639; INTERNAL_PROTOCOLS.json:3143–3309 (IP-audit-event.write.v1); audit_event.entity.schema.json | Fixed registered transition, actual aggregate/version and redacted closed metadata. Append-only audit through owner port; no arbitrary JSON/log sink or client-created proof. |
| S4-VERSION | 09_DATA.md:5; 10_DELIVERY_STATES.md:9–13 | Positive versions; create1, update n+1 under CAS; failed guard changes nothing. No new universal numeric ceiling. Actual committed target version binds audit/result. |
| S4-REPLAY | 10_DELIVERY_STATES.md:13,19; 03_ARCHITECTURE.md:89 | Exact scoped semantic key/digest; same payload returns original authorized receipt/version after current visibility/privacy checks; different payload conflicts. No duplicate mutation/audit on replay. Receipt is not authorization. |
| S4-REALMS | 09_DATA.md:2302–2304,2442–2445; OPERATIONAL_STORAGE.md:3,79–95; 12_AUTH_PRIVACY.md:174 | Product MutationReceipt and private OpMutationReceipt/ConfigAudit remain distinct. No fake tenant/global-owner scope or OP principal alias. Existing documented OP_CASE bridge does not authorize a generic OP writer. |
| S4-PRIVACY | 09_DATA.md:5; INTERNAL_PROTOCOLS.json:3185–3200; 15_ACCEPTANCE.md:24 | Closed metadata, no secrets/raw SQL/parameters/driver text/DSN/user payload in diagnostics. Required audit failure is fixed safe error, not success. Evidence pins source and actual exit. |

References describe requirements, not implemented product tables. SQL in 09_DATA is documentary design; DEV08 fixtures must explicitly materialize only approved synthetic tables and must not run all D2 DDL.

## A–P integration plan (NOT_RUN)

| DEV08 criterion | S4 contribution / expected real PostgreSQL observation |
| --- | --- |
| A | Locked build with exact source and approved ports; no dependency changes. |
| B | Observer on a separate connection sees mutation, result/receipt and audit only after acknowledged COMMIT. |
| C | Explicit rollback leaves none of that operation's rows. |
| D | Stale expected version produces no mutation/audit/receipt/result. |
| E | Two actual concurrent CAS writers: one accepted result/audit tuple, loser conflict. |
| F | Winner version/value/audit agree; no lost update or audit of losing write. |
| G | Same authorized replay returns original result/receipt/version; no additional mutation/audit. |
| H | Changed payload for same key conflicts, original tuple unchanged. |
| I | Concurrent same-key calls serialize; exactly one protected tuple commits. |
| J | Deterministic audit INSERT failure after tentative mutation/result write; rollback all; verify from fresh connection. |
| K | Reject foreign scope/transaction/aggregate/version/result binding; success has exact persisted joins. |
| L | Commit failure/connection loss never emits Committed result; unknown commit status is indeterminate, never blind retry. |
| M | Production constructor remains unavailable; forged bool/DTO/audit or replay cannot mint authority; compile-fail tests where feasible. |
| N | Sensitive marker/SQL/payload/driver failures do not appear in Display/Debug/logs; inspect actual evidence outputs. |
| O | Existing startup unavailable-authority behavior and 256/257 admission boundary preserved. |
| P | Preserve290 ordinary names/multiplicity,11 isolated names,160 executions,68+21+8+2 rows and DEV01–07 regressions. S5 inventories exact new totals. |

Fixtures planned: fixed synthetic tenant A/B, product aggregate with positive version, original receipt/result, append-only audit, unique semantic idempotency row. Test-only audit constraint failure, actual concurrent connections and connection loss at COMMIT; no mock substitutes for J/K/L. Separate OP negative fixture proves product ports reject OP material, not a new OP implementation. S5 owns shared fixture files; S4 requests only its future unit tests in the proposed source module unless Chief allocates another path.

## Consumed input SHA256

| Path | SHA256 |
| --- | --- |
| `AGENTS.md` | `d5df0d6a46f27e80a00bf883f4f940a858b97130ce9b4e337de7861a6ea42ece` |
| `docs/roadmap/TASKS.md` | `a48c926fc765e5f0a20181814967108dc87646d0626c4ff1fd24ee1c416ea825` |
| `ROADMAP.md` | `cfc8e0c9f8da943d4cad81ac9117a2524a85e1fcc7b641de2e21ebc4fb64780a` |
| `docs/d2/v2/03_ARCHITECTURE.md` | `ac66b2c65187ee56d09f722840c37b169ea5fa9b618c066d59e285a4eeb44962` |
| `docs/d2/v2/09_DATA.md` | `ab08ab22392087e960f2abd4317da9672ddada95f5285261c762fd4acc45fed8` |
| `docs/d2/v2/10_DELIVERY_STATES.md` | `645ebc15a0c77d39d9b407c0f966d196f0c63ca69037f5e19741eb79d03c19bf` |
| `docs/d2/v2/INTERNAL_PROTOCOLS.json` | `23d43877a2288f74f859c15b027d4fcbca170c5bc090147b802881e040de35da` |
| `docs/d2/v2/OPERATIONAL_STORAGE.md` | `9247fab5892fda17ae7bd48c6978d76885619726451028dbd579a87688411ab7` |
| `docs/d2/v2/12_AUTH_PRIVACY.md` | `38c8dd54858c49008ffb6e54c96972a0f66116569f262be54099f0e356426394` |
| `docs/d2/v2/15_ACCEPTANCE.md` | `4ec2b35292d8d65bb1862cba733499f6781d1707376deab6b63b351a3023efd7` |
| `docs/d2/v2/DATA_DICTIONARY.csv` | `06ff2fa39c3ed746baa4c9e1b30bb94be3136cd398cb0f211bed15cbca2cf456` |
| `docs/d2/v2/schemas/audit_event.entity.schema.json` | `974c1222de533463598aaade0ce7a5c8f3f0ec8e395dc6856435dc2477f29cdf` |
| `docs/d2/v2/schemas/mutation_receipt.entity.schema.json` | `dfa727f98864433be83429c828592715d1e27d62a1571d4278c89e4c9c062110` |
| `crates/runtime/src/postgres/connection.rs` | `81769236c200485aae983b3454301e420c2bd5d9945e957d4ccb06d0023fcabe` |
| `crates/runtime/src/postgres/mod.rs` | `600ec0f56064e0063e2314203d0fd7c431cc175055e5703151db173ef56b2eef` |
| `crates/runtime/src/postgres/startup.rs` | `4efae9b57ac2ed07de5ff001ef4f16eeedfdff38d5fe897733934193cd02cac0` |
| `crates/runtime/src/postgres/migration.rs` | `ac693ff41826b053d725633350304ea154ee1bbfc54e0eb957949d6615a80c0b` |
