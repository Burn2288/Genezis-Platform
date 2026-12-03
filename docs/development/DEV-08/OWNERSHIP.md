# DEV-08 physical ownership

Chief owns root AGENTS.md and direct docs/development/DEV-08/*.md/json/txt; aggregates API seams, criteria and normative matrix; integrates commits. No ownership transfers implicitly.

| Stream | Sole editable implementation paths | Owned documentation |
|---|---|---|
| S1 | crates/runtime/src/postgres/unit_of_work.rs; postgres/mod.rs; additive connection.rs seams only if needed | DEV-08/stream-1/**; evidence/stream-1/** |
| S2 | crates/runtime/src/postgres/record_version.rs; cas.rs | DEV-08/stream-2/**; evidence/stream-2/** |
| S3 | crates/runtime/src/postgres/idempotency.rs | DEV-08/stream-3/**; evidence/stream-3/** |
| S4 | crates/runtime/src/postgres/transaction_audit.rs | DEV-08/stream-4/**; evidence/stream-4/** |
| S5 | crates/runtime/tests/dev08_transaction_real.rs; DEV-08/qualification/**; DEV-08/fixtures/**; .github/workflows/dev08-qualification.yml | DEV-08/stream-5/**; evidence/stream-5/** |

Each source module owns its own unit tests (inline or separate owned new file by Chief approval). S5 alone edits composed real-PG integration test. Cargo/lock/vendor/old fixtures/checkers/old test outputs unchanged unless a concrete necessity is separately coordinated. S1 owns module exports for all components. No other stream edits foreign files; request exact seam changes through Chief. No full qualification before integration. All five existing streams work personally without subagents/new sessions/reviewers.

S1 additionally owns new crates/runtime/src/postgres/unit_of_work/isolated.rs. S2 PendingMutation is in cas.rs, not record_version.rs. S4 RequiredCompletion and AuditedMutation are in transaction_audit.rs. S5 owns new fixture/schema and fixed fixture authority rows. API_SEAMS.md resolves all proposal names.

## Explicit remaining-work transfer, 2026-12-03

Under the owner's direct instruction to redistribute the remaining work, after
S5 published checkpoint 815feb779fd82ee16294dcbd045a46f1e3b824a6:

| Sole editor | Transferred paths |
| --- | --- |
| S1 | crates/runtime/tests/dev08_transaction_real.rs |
| S3 | DEV-08/qualification/dev08_native_facts.py; dev08_selfcheck.py |
| S4 | DEV-08/qualification/dev08_native_driver.py; dev08_inventory.py; DEV-08/fixtures/native_cases.json |
| S5 | Retains remaining qualification files, workflow and other fixtures |

S5 has been directly notified not to edit the transferred paths. S1/S3/S4
apply their previously published bounded proposals to S5 source
53321a298cf214848d6a342cb950089f0875f3f1, retaining its deferred-COMMIT
case, current ABI, original evidence and attribution. S2 owns only its new
stream-2 metadata helper and documents. Chief integrates exact owner changes,
freezes the final source/control and executes qualification. This is a concrete
transfer, not concurrent editing or additional engineering scope. No stream
starts another native/full run during this preparation; final integrated
qualification remains mandatory.
