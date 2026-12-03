# S3 initial normative readback (before production edits)

Bootstrap `9b28081d079f35c0a49e6b7b7826e5bc01f17e94`; accepted main ancestor
`06dd02ce55f27cd5c202ab285d6942adb286bc2a`, tree
`99dc22c5391b864486bed72c5f06ebc3d7515489`. Main ancestry/tree verified locally.
Ownership: only postgres/migration.rs and migration_tests.rs plus stream-3 docs/
evidence. No manifest/lock/root module/lifecycle/phase0/master-document edits.
Updated AGENTS and DEV07 ENGINEER_PROMPT/OWNERSHIP/API_SEAMS read. Prior DEV07
prohibitions are historical and superseded; DEV08 is not authorized.

| Frozen normative input | Binding for S3 |
|---|---|
| BUILD_RUN_CONFIG §1 | PG16.8, sqlx0.8.3, runtime-tokio-rustls/postgres/migrate; dynamic runtime queries; Rust1.85 |
| BUILD_RUN_CONFIG §3 | DB/schema after installed release/deployment/secrets, before further authority; no implicit migrations/READY |
| BUILD_RUN_CONFIG §6 | positive sequence starts1; empty DB schema0; schema ranges positive; contiguous applied prefix/checksum drift fail; deployment+lane exclusive lock30s; SQL+success row same transaction; nontransactional deny |
| BUILD_RUN_CONFIG §9 / OP_SECURITY ConfigMigrate | per-step current scope/proof/deadline/receipt/audit; transaction crossing deadline/revocation rolls back; previous completed steps remain |
| OPERATIONAL_STORAGE Design DDL | schema_migrations: version bigint PK CHECK>0, checksum char64, release_id varchar128, started_at timestamptz NOT NULL, finished_at nullable, status APPLIED/IN_PROGRESS |
| OPERATIONAL_STORAGE inventory/writers | ledger metadata MOD06; phase0 separately checksummed; deployment scoped by recognized DB/bootstrap lineage, not an invented deployment_id ledger column |
| operational-records.schema.json SchemaMigration | closed record; positive integer, lower hex64, nonempty release ID<=128, UTC timestamps; finished nullable; only two statuses |
| RELEASE_TRUST migration plan | signed hash binds canonical version1/from/target/ordered sequence/path/sha256/transactional:true; real bytes hashed, never caller-asserted hash |
| OP_SECURITY §ConfigMigrate | permission to connect/mutate PostgreSQL is not installation permit/OP authority; actual production admission remains unavailable |
| 03_ARCHITECTURE, 09_DATA, 10_DELIVERY_STATES, 08_CONTRACTS, 15_ACCEPTANCE | scoped coordinator in existing modular monolith; no product migration/UOW/dispatch implementation |
| OPERATIONAL_INVENTORY SchemaMigration / DATA_DICTIONARY / level+trace matrices | use operational record, not product migration_plan/migration_progress tables in09_DATA; no achieved-level promotion |

## Existing accepted Rust inputs and observed gap

`contracts::release_manifest::{MigrationStep, MigrationPlan, canonical_plan}`:
step has sequence:u64,path:String,sha256:String,transactional:bool. Plan is public
constructible and serialization-capable; it is not an authority bearer. Canonical
plan accepts only contiguous suffix from from_schema+1 through target and rejects
nontransactional steps. Existing signed manifest integers have their accepted
2^53−1 bound; SQL version bigint is not a reason to reinterpret protocol numbers.

`runtime::release_integrity::verify_integrity` hashes actual snapshot bytes and
checks manifest payloads. VerifiedIntegrity is closed but keeps only release/source
IDs, manifest/plan/phase0 hashes and target; it discards plan steps/SQL bytes/range.
Steps at/below from_schema are skipped when constructing the signed plan suffix.
`VerifiedInstalledRelease` currently retains deployment identity only and is
crate-private. ReleaseManifest validates schema_min/max but does not expose them
as stored typed fields. Therefore neither public MigrationPlan nor config values
can supply a trusted complete ledger checksum inventory or schema range.

Required seam: S4 retains those verified observations from the SAME successful
installed release operation and pinned snapshot bytes, after final auth/key checks.
No second verifier, re-opened untrusted SQL path, or caller-selected expected hash.
Any required additional physical file must be assigned by Chief before editing.

## Inspection policy proposed for approval

- Missing ledger in actually empty DB →schema0 observation, never serve. Missing
  ledger in a purported installed DB →inconsistent; S2 recognition is required.
- Versions positive and unique; APPLIED rows form contiguous prefix from1;
  unknown version/checksum versus trusted full inventory fails closed.
- APPLIED requires finished_at and finished>=started; IN_PROGRESS requires no
  finished_at, and cannot be followed by applied future versions. Invalid status,
  null required data, nonfinite/inconsistent timestamps, duplicate/gap/drift deny.
- Any IN_PROGRESS blocks serve. Without the matching live advisory lock it is
  stale and requires explicit inspection. No arbitrary age cutoff is invented:
  the normative text defines no numeric stale-age threshold.
- Current schema=last contiguous APPLIED version,0 if none. Range inclusive, but
  schema0 always denies serving. Phase0 is not a positive migration row.
- Earlier rows may originate from earlier release IDs: check valid ID shape,
  not equality to today's release_id. Full trusted checksum history is required.
- Domain migration_progress (09_DATA) is outside scope; no new product tables.

## Scope and first-stage completion

Inventory is complete; exact shared API approval remains pending. S3 progress
weights declared before implementation:10 normative inventory,10 confirmed seams,
45 implementation,25 targeted real-PG verification,10 delivery. Current S3=10%.
No production edits, DB mutations, dependency additions or qualification runs yet.
Global DEV07 and other stream progress are Chief-owned and not inferred here.
