# S3 targeted acceptance / fixture plan (NOT_RUN)

S5 supplies disposable PostgreSQL16.8 with pinned image digest, synthetic TLS and
roles. S1/S2 provide connection/identity/phase0 seams. S3 does not install a real
product or grant OP/installation authority. Frozen phase0 SQL is executed only by
S2/S5's labelled isolated harness. Main and frozen D2 remain unchanged.

| Group | Actual PG witness planned |
|---|---|
| schema0 | Empty DB and phase0 with empty ledger both report0; serving denied |
| ranges | Current version at min/max allowed; below/above deny;0 always deny |
| prefix/drift | Applied1..N; gap, unknown sequence, mismatching actual-file checksum deny |
| malformed ledger | Duplicate/version0/status/timestamp contradictions in deliberately corrupted fixture; original constraints also tested by S2/S5 |
| progress | IN_PROGRESS with live matching lock blocks; without lock yields stale inspection; no implicit repair |
| lane locks | Two real connections: same deployment/lane contends and30s timeout; another deployment key independent; rollback/drop releases lock |
| atomic success | Isolated permitted DDL and APPLIED row visible together after commit |
| SQL failure | Error after earlier statement rolls back all step DDL and IN_PROGRESS/success metadata; earlier committed migration preserved |
| escape controls | BEGIN/COMMIT/ROLLBACK/SAVEPOINT/SET/DO/CALL/COPY and nontransactional/concurrent commands reject before work |
| authority | Production apply_next remains AuthorityUnavailable even with valid DB credentials/release; no DDL/ledger writes |
| trusted bytes | Changed SQL fails actual signed digest binding; caller-constructed MigrationPlan not accepted as trusted context |
| privacy | Driver/raw SQL errors mapped to fixed enum; no DSN/password/SQL text, row contents or private identity in output |

Component pure predicates cover row ordering and error classification. They do
not substitute for actual SQL/lock/transaction semantics. No full qualification
before Chief exact source freeze. Preserve failed attempts and command exits.

Environment observed: Docker daemon29.9.2 available; Rust/Cargo1.85.0 installed.
PG16.8 image not yet provisioned in this stream. Baseline workspace has no sqlx,
Tokio or rustls direct entries; S1 alone adds exact normative pins/lock changes.
No DB connection, SQL or network product effect has been executed by S3.
