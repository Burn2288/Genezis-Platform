# S3 R2 common SQL admission — source and scoped unit handoff

Scope only DEV07-A2-02, directives62093/62094. Exact Chief bootstrap
a7230b46202fd72a4297582a180d9066c2672e9d/tree98661b457687c92ddc5c03792bf39dcbc413b228,
base cc43428ff1c55999766e86fcdd38be54cc31920c. Mandatory R2 prompt, authorization,
ownership, allowlist and matrix read; SHA-256 inputs in own evidence INPUTS.json.
No R1 architecture gate/reproduction repeated. Worked personally, no new AI/session.

## Source for integration

9f814a9296ee0c9cbcbc2b4ea93ba0df6a300a23,
tree8f7d66f63b9bd8ec6747353d72e074d503c5c283,
branch dev/dev-07-r2-stream-3. Only migration.rs/migration_tests.rs differ from
bootstrap. This is component source, NOT qualified X7doubleprime. Source commit
was pushed before scoped tests/evidence for S5's native composition.

Existing supported_effects validation was extracted unchanged into private
validate_fixture_effects, called inside the existing parse_fixture_sql before
successful return. Both fixture_sql and supported_effects now consume that same
admitted parse. No new parser/API, no truncation or grammar expansion. Identifier
String::len is byte count; current lexer accepts ASCII unquoted identifiers.

All pre-existing per-statement-set representation restrictions are shared:
- Table identifier <=63 bytes and unique normalized table names (including
  unqualified/public-qualified aliases and case folding).
- Column identifier <=63 bytes and unique normalized column names per table.
- At most one inline PRIMARY KEY per table.
- Existing grammar/lexer, transaction-control, unsupported statements and syntax
  retain their previous fixed errors; representation failures are UnsupportedSql.

The executor's existing full-plan validation calls fixture_sql before accessing
connection/BEGIN/acquire. The second fixture_sql call before execution cannot
bypass admission. Rejected signed SQL therefore cannot start its migration TX,
lock or DDL. SQL that is representable but fails against actual DB contents still
uses the unchanged SqlFailed rollback path. S5's approved distinct-CREATE plus
pre-existing SECOND table fixture is necessary; no validator bypass was added.
Cross-step/actual pre-existing object collisions remain runtime SQL failures, not
an invitation to infer catalog state in this pure per-SQL admission.

No edits to scope/fence/deadline/cleanup, ledger checks, signed suffix, exclusive
xact lock/30s, atomic SQL+APPLIED/rollback, production AuthorityUnavailable,
inspection/startup/connection or any public API. No phase0/Cargo/vendor/CLI/frozen
D2/old programs changes. Main/history unchanged; no merge/deployment/DEV08.

## Targeted unit evidence and exact assertion disposition

Default and dev07-isolated-harness native commands each passed17/17,0 failed,
142 filtered. These are two configurations of the SAME17 names, not34 independent
cases. Rust/Cargo1.85 toolchain and locked dependencies used. Raw commands, exits,
stdout/stderr and source/tree/hash bindings are in evidence/stream-3/unit and
feature-unit. No SQL or Docker resources were created in these Rust-only runs;
cleanup is not applicable. S5 owns actual PG16.8 same-DB boundary/composition,
refusal unchanged catalog/ledger and preserved SqlFailed rollback proofs.

Name unsupported_structural_effects_do_not_expand_or_change_execution_grammar is
preserved for discovery. Its old assertions deliberately accepted executor SQL
that observer rejected;62093 explicitly authorizes fixing that mistaken criterion.
Both now reject UnsupportedSql. Exact old/new function text and normative mapping
are preserved in R1_ASSERTION_BEFORE.rs.txt / R1_ASSERTION_AFTER.rs.txt and
ASSERTION_MAPPING.json. All OTHER old test bytes, including the original ten,
are unchanged. Three meaningful new tests cover table63/64, column63/64 and
normalized duplicate/multiple-PK admission, with positive distinct CREATE control.
No unrelated assertion/name/denominator weakened or replaced.

## Remaining and progress

S3 assigned source+unit/evidence delivery complete; source/evidence applicability
and hashes supplied. S5 actual targeted acceptance, Chief integrated source/control
freeze, one full qualification and later delivery/audits remain. No full CI run
here; no claim of native PostgreSQL acceptance or READY_FOR_R2_REAUDIT yet.

R2 weights10/25/25/30/10: this publication supports baseline10+implementation25=
35% (+35pp from initial0), offered to Chief for aggregate acceptance. Targeted PG25,
full qualification30 and package delivery10 are unclaimed. S3 assigned component
100% delivered; S5 current progress not assessed here; S1/S2/S4 remain stopped.
Historical R1 engineering100 and independent audit verdicts are separate.
achieved_level=NONE; production_ready=false.
