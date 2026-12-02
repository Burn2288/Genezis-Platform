# Implemented S3 consumer seam (normalization of approved proposal)

S1 request: `pub mod migration;` in postgres/mod.rs, with existing public
PostgresConnection/ConnectionParameters/PrimaryTarget/TlsPolicy exports retained.
S3 cannot edit that S1-owned file. S4 startup uses crate-only:

```
inspect_schema(&mut PostgresConnection, &VerifiedInstalledRelease)
    -> Result<SchemaInspection, MigrationError> // async
apply_next(&mut PostgresConnection, &VerifiedInstalledRelease)
    -> Result<SchemaInspection, MigrationError> // async, immediate AuthorityUnavailable
```

SchemaInspection exposes current_version(),state(),require_serve_compatible().
The latter returns InProgress/StaleNeedsInspection/IncompatibleSchema or success
for an observed consistent nonzero prefix inside exact verified range. It grants
no authority or READY. An active migration lock also blocks the read admission
when its uncommitted IN_PROGRESS row is still invisible to other sessions.

Consumes actual S4 source153d21d / published9acf3246 metadata getters:
verified.release().integrity().{numbered_sql,schema_min,schema_max,phase0_checksum,
migration_target,release_id}; row.{sequence,checksum,transactional,sql_bytes}.
No reconstructed/caller-claimed migration inventory. Private root type is S1's
PostgresConnection; connection_mut returns Result.

Feature `dev07-isolated-harness`, debug-only, Linux:

- isolated::verify_fixture_release(auth_path,trust_path)->FixtureRelease calls
  existing verify_installed_release_identity. Fixed context/root/trust rules apply.
- inspect_fixture(&mut connection,&fixture) async uses actual read admission.
- production_denial_fixture(...) async exercises the same immediate closed path.
- acquire_fixture_lock(...) async ->FixtureLock; release(self) async. Key and30s
  timeout not caller-selected; guard is a real lock, not migration authority.
- apply_next_fixture(...) async runs one exact next verified SQL step + success
  metadata in one transaction. Explicit rollback on error, transaction lock lifetime.

Release build with the feature is compile_error. Default production has no public
mutation harness or positive authority token. No new CLI/env override.

## Restricted fixture SQL grammar

Only CREATE TABLE [public.]dev07_fixture_NAME (column TYPE [PRIMARY KEY] [NOT NULL],...)
statements are accepted. TYPE is BIGINT/INTEGER/TEXT/BOOLEAN. Multiple such CREATE
statements permit explicit mid-step SQL-failure/rollback tests. No IF NOT EXISTS,
functions, procedural bodies, defaults, triggers, external access, COPY, roles,
transaction control, quoted identifiers or concurrent/nontransactional commands.
The lexer understands strings/dollar quotes/nested comments, so their contents
cannot become executable tokens. Unsupported syntax fails closed; this is not a
claim to support all PostgreSQL DDL or arbitrary signed migration programs.

S5 fixtures must use that finite grammar and actual phase0 schema_migrations /
bootstrap_metadata with matching verified deployment and phase0 checksum. Prefix
rows are validated against full numbered inventory; timestamps are finite database
UTC microseconds; no stale-age cutoff. This is debug infrastructure only, not a
successful installation. Targeted real-PG execution and final compilation are
pending actual composed dependencies/module export, not claimed PASS here.
