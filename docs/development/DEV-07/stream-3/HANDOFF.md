# S3 migration foundation handoff

Production code source: `072de885b5dc52dacfa54c2ee196b8f60b9251f7`, tree
`18a3ddb27377dcb136f71e3d0141f5d2bc1eb7bf`.
Only owned migration.rs/migration_tests.rs are implementation changes. S1 owns
module registration/dependencies; S4 owns retained verified release metadata.
No main/frozen-D2/history edits, new CLI or implicit startup migration.

## Implemented

Read-only typed SchemaInspection over actual PostgreSQL rows: contiguous positive
prefix, actual verified checksum inventory, duplicate/gap/unknown/drift denials,
finite UTC microseconds, status/timestamp contradictions, live progress and stale
inspection. Schema0 never serves. Exact ManifestInteger bounds are used without
floating conversion. Trusted history and approved plan are necessary in addition
to schema range. Historical release IDs may differ; their shape stays validated.

Production apply_next immediately returns AuthorityUnavailable before locks/TX/
DDL. No installation/maintenance authority constructor or bool success marker.

Nondefault debug-only `dev07-isolated-harness` verifies signed fixtures through
actual installed verification, keeps SQL bytes from the same closed result,
acquires transaction-scoped deployment/fixed-lane lock with exact30s timeout,
executes only the exact next canonical signed-plan suffix step, and atomically
commits SQL+APPLIED metadata. SQL failures explicitly roll back that step, leaving
previous commits intact. No future signed history source or stale-age threshold.

The explicit lexer/parser supports only the documented CREATE TABLE fixture
subset; transaction controls, nontransactional flags and unsupported statements
close before operation. This is a restricted infrastructure executor, not a full
Phase0Installer, OP proof/receipt/audit producer or arbitrary migration SQL engine.

## Actual targeted evidence

`../evidence/stream-3/RESULT.json` records exact input tuples and raw hashes.

- Native ordinary migration target:10/10,0 failed,139 filtered. Subject
  `a60d4a7f6ccf5c687dacf7d6812e34f1ecc6dd89`, tree
  `b8d5e4a332a8ee45b6bbeb3c074da3edcf973bc7`, published only as the component
  test subject at `dev/dev-07-stream-3-targeted-subject`, NOT Chief X7.
  It is published common sourceb13d78ba with only the two S3 files replaced by
  exact source072de88; blob equality verified.
- Actual PostgreSQL16.8, pinned base digest, real TLS S1 connections and actual
  installed signed fixture verification. Debug source tuple includes actual S1
  c7dc04f5 + S4 metadata153d21d + S3 source072de88, external module-registration
  scaffold included as evidence. No fake connection/context or signature bypass.
- Empty DB/phase0 schema0, valid prefix, signed lower-bound incompatibility,
  gap/drift/unknown history/duplicate corrupted fixture, stale/live progress and
  nonfinite timestamps executed on PostgreSQL.
- Actual DDL AND success row observed after commit. Second CREATE failure rolls
  back all step2 DDL and progress/success row, retaining committed prefix1.
- Same-deployment contention observed30004ms; other deployment key is independent;
  transaction release permits reacquisition. No session-scoped lock leaks.
- Genuinely signed fixture with COMMIT text is rejected by TransactionControl;
  actual ledger remains empty. No manually constructed positive context.
- Default compile and debug feature build passed; release+isolated-feature is
  expected compile_error. Normal release mutation harness cannot be built.
- All disposable containers/volumes removed; credentials and private keys excluded.

The native PostgreSQL operator uses privileged fixture preparation and a separate
oracle connection only to create/corrupt disposable DB states and observe commit/
rollback. These are labelled conditional infrastructure, not authorised product
installation or production privilege admission. The namespace control uses an
operator-computed synthetic other-deployment key, not a new verification bypass.

## Resolved development failures / qualification limits

Initial offline dependency cache miss, a foreign legacy VerifiedInstalledRelease
unit fixture missing S4's new fields, and unused PG apt-repository HTTP403 are
preserved. The first is a labelled observed-output transcription; other failure
logs are raw. S4/Chief source6fc980b fixed the legacy fixture without S3 editing it;
the subsequent native target passed. Only the unused package repository was
removed for Python/OpenSSL installation; the PostgreSQL binary remains16.8.

No full X7 qualification, whole-workspace release build/test, legacy regression
rerun, startup READY assertion, DB source-descriptor admission or independent audit
is claimed here. S5 qualifies Chief's frozen X7 and exact integrated inputs. The
operator's informational NOT_READY label is not an extra startup test result.
All prior DEV01–06 accepted tests and modules remain outside S3 changes.

S3 bounded implementation/targeted handoff=100% (10norms+10confirmed seams+
45implementation+25targeted+10delivery). Overall DEV07/other streams are Chief's
aggregate, not inferred. audit1/audit2 remain separate; achieved_level=NONE;
production_ready=false; DEV08 not authorised.
