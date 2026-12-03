# DEV-08 API seams — under normative coordination

This initial document fixes constraints, not final Rust signatures. Stream proposals are prepared independently; Chief resolves exact common signatures before implementation/integration. Do not invent authority to unblock a call.

- Reuse accepted PostgresConnection and its TLS/config/resolver path. No second connection subsystem or public raw PgConnection export.
- S1 explicit owned transaction context, consuming commit/rollback, no success receipt before confirmed COMMIT. Errors redacted and typed; ambiguous commit never declared rollback or success.
- S2 create version1, atomic expected-version conditional change n to n+1, no partial write/conflict and no artificial universal version cap. Resolve logical positive integer vs physical D2 bigint faithfully.
- S3 tagged scope/actor/trusted child/contract version/nullable target/key semantic identity; canonical payload includes expected version; current replay eligibility required. No replay equals authorization.
- S4 protected mutation, immutable result receipt and mandatory audit share S1 transaction; missing audit aborts whole transaction; product and OP authority distinct. No external I/O while SQL locks held.
- Existing production prerequisite gaps stay fail-closed. Debug-only nondefault isolated harness may exercise real SQL but does not produce product authority. Every accessible API must preserve this boundary.
- S5 fixtures use real PostgreSQL16.8, fresh disposable scope, cleanup/privacy receipts, bounded deterministic concurrency, exact source/program pinning and retained historical inventories. Tests must use implemented API and assert catalog/state, not count-only summaries.

Pending: exact S1-S4 proposals and normative requirement references. No auditor type-name permission gate is introduced.
