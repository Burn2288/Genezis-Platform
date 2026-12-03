# DEV-07-CORRECTION-R1 ownership

Owner override, 2026-12-02: the owner explicitly instructed Chief to skip further S4 participation. S4 is idle and will not be resumed. Its published startup source 56883883 and evidence 1acafc17 are retained and already integrated. Sole edit ownership of `crates/runtime/src/postgres/startup.rs` and optional `startup_tests.rs` transfers from S4 to Chief for the remaining addressed integration/correction. S1/S2/S3/S5 keep their existing ownership. This changes staffing only: no acceptance item, startup requirement or T02–T10 case is waived, and no new agent/session/stream is created. Earlier S4 assignments below are historical and superseded only for these two paths.

Base is exact qualified X7 `47b4d2a5f5d2adaad8f8f586b62a15f5de82e567`, tree `6a89495e5dc7c401b50ce5126d136a142660d9ea`. Chief branch: `dev/dev-07-correction-r1`. The original X7/D7/H7/C7 and their CI evidence remain immutable. The complete auditor assignment is ENGINEER_PROMPT.txt. This is correction of DEV07-A2-01 within the original DEV-07, not a new DEV package.

Exactly the five existing engineering chats are used. Each works personally; no subagents, extra AI sessions, reviewers or sixth stream. Existing independent auditors remain audit-only. All handoffs use GitHub.

| Sole editor | Physical paths and responsibility |
| --- | --- |
| S1 | R1 stream-1 reports/evidence; preserve connection/TLS/credential boundaries and cross-review the changed observation/transaction seam. Driver, dependencies, vendor and exports remain frozen unless a specific technical need is approved before editing. |
| S2 | `crates/runtime/src/postgres/inspection.rs`, `inspection_tests.rs`; exact phase0 recognition, complete privilege/catalog observations and bounded migrated-catalog validation. `migrations/phase0.sql` is frozen. |
| S3 | `crates/runtime/src/postgres/migration.rs`, `migration_tests.rs`; closed typed verified prefix, reuse of the supported restricted DDL parser, shared read-only/fencing seam and concurrency denial. Mutation authority and executor timeout remain unchanged. |
| S4 | `crates/runtime/src/postgres/startup.rs`, optional new `startup_tests.rs`; integrate into the existing consuming startup continuation. Lifecycle files require a documented need before editing; CLI and HELP are frozen. |
| S5 | `crates/runtime/tests/dev07_r1_composition.rs`; existing `dev07_postgres_real.rs` only necessary fixture/helper setup with old assertions preserved; the exact qualification paths in SOURCE_ALLOWLIST.json; R1 qualification/fixture programs listed there. Actual historical reproduction, R1-T01–T10 and complete qualification evidence. |
| Each S1–S5 | Its own `docs/development/DEV-07/CORRECTION-R1/stream-N/` and `evidence/stream-N/` only. No stream edits another stream's files. |
| Chief | R1 master prompt, ownership, normative/source inventories, API seams, matrix and aggregated results; control workflow/frozen external binding, integration and byte-preserving delivery/reporting. No product edits by Chief. |

Use branches `dev/dev-07-r1-stream-N` from the exact published Chief bootstrap, retaining the X7 base. Do not reset or overwrite previous completed branches/results. New ordinary Git branches/checkouts are tooling, not new AI sessions.

Before production edits: publish normative/API readbacks; Chief must approve the common seam and the actual R1-T01 reproduction. S5 may prepare and execute the historical reproduction on the unchanged X7 once the named harness paths are approved. Do not run full CI before exact corrected source/control freeze.

SOURCE_ALLOWLIST.json is the edit gate. Submit any missing physical path with a concrete need before changing it. Keep all old 281 ordinary names, all eight isolated names, all existing assertions, 68 A–R rows and 66 original cases. A necessary positive-fixture repair must preserve its purpose and expected outcome, with exact before/after coverage mapping; it must not suppress a new check.

Final reporting files are added after qualification in H7′. In particular do not put temporary RESULT.json/ACCEPTANCE_RESULTS.json/FINAL_HANDOFF.md placeholders into the eventual qualified source and then overwrite them after qualification. Source requirement definitions and sealed original reproduction facts remain immutable inputs; current progress is reported in chat and stream evidence until final reporting.
