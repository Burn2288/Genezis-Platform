# S5 — initial DEV07 normative readback and proposed seams

Status: INITIAL_READBACK_ENVIRONMENT_VERIFIED_SHARED_SEAMS_PENDING.
Engineering stream5 only; no subagents/new sessions/reviewers, independent audit
or additional product scope. No production/source, manifest/lock, legacy drivers,
master documents, main or frozen D2 have been edited. This branch is from exact
bootstrap9b28081d079f35c0a49e6b7b7826e5bc01f17e94, with accepted main06dd02ce
and tree99dc22c5391b864486bed72c5f06ebc3d7515489 verified as its ancestor.
No full qualification or CI dispatch occurred. No database or credentials exist yet.

## Normative inventory and readback

NORMATIVE_INVENTORY.json hashes16 required documents/schemas from frozen D2
subtree edc8f929ceea476e7a3a269e6417b69d10247f5f. Full files were read; operative
requirements and exclusions for S5 are:

- BUILD_RUN_CONFIG §§1/2:Rust/Cargo1.85,edition2024,PG16.8,sqlx0.8.3
  runtime-tokio-rustls/postgres/migrate,rustls0.23.23,Tokio1.43.0. Compilation
  must not need DB connectivity. Actual release artifact SQL bytes bind checksum;
  phase0 is not positive sequence1. Source dependency inventory currently has
  no sqlx/Tokio/rustls in72-package Cargo.lock; S1 alone changes pins/manifests.
- BUILD_RUN_CONFIG §§3/4/6/9:release/deployment and actual SecretResolver precede
  DB/TLS, schema compatibility and migration-state checks. Require real30s lock
  contention/timeout. Schema0 cannot serve; no implicit migrations, no new READY,
  authority/epochs/privacy/restore/audit/CAS/listener admission. Existing secret
  mode/UID/root/cache/revocation contracts remain, including closed A201/A202.
- OPERATIONAL_STORAGE initial DDL:exact eight tables schema_migrations,
  bootstrap_metadata,installation_permit_consumption,config_revision,
  active_config,process_config_application,config_audit,crypto_key_generation.
  No ninth custody_nonce_counter/OP/product table in phase0. Exact PK/FK/UNIQUE/
  CHECK/types and deployment scope; SQL hash is external, not embedded in itself.
  String/hex constraints delegated to repository boundary are not silently
  invented as new SQL checks. Test fixture DDL execution is not installation.
- SchemaMigration operational schema:APPLIED/IN_PROGRESS,version>0,64 lowercase
  hex checksum,release ID,UTC start/nullable finish. Product MOD04 migration
  DRAFT/RUNNING/PAUSED states are a different domain and must not be substituted.
- BUILD_RUN_CONFIG §6 / OPERATIONAL_STORAGE migration protocol:contiguous
  positive checksummed prefix; missing/unknown/drift/contradictory/unfinished
  state denies. Exclusive lock keyed deployment+migration lane,30s. DDL and
  success metadata share one transaction; SQL failure rolls back both;
  nontransactional execution denied. No authorizing bool/reset/hidden CLI.
- RELEASE_TRUST / OP_SECURITY:verified installed release and full plan do not
  replace InstallationIssuer permit or current ConfigMigrate proof/descriptor.
  These unavailable producers keep production writes/admission closed. Harness
  privilege and connection success cannot mint genuine descriptor authority.
- 03_ARCHITECTURE / 09_DATA / 10_DELIVERY_STATES / 08_CONTRACTS:one primary PG
  transaction domain,closed typed owner ports,atomic metadata and actual SQL,
  no external-effect transaction fiction or arbitrary application SQL endpoint.
- 15_ACCEPTANCE / DATA_DICTIONARY / OPERATIONAL_INVENTORY / level+trace matrices:
  every result needs norm/subject/command/exit/evidence; real DB semantics cannot
  be marked PASS by a mock or documentary mapping. FUNCTIONAL_TEST is target,
  achieved level remains NONE; DEV08 is not authorized.

S5 exclusively owns dev07 integration tests,DEV07 qualification/fixtures,new
DEV07 workflow controls and stream5 reports. S1 owns manifests/lib/module root;
S2/S3/S4 own their production files. No extra path reassignment requested yet.

## Environment facts, not DB acceptance

The registry manifest selected linux/amd64:
`docker.io/library/postgres@sha256:e75c0253ec375a157657c75bbb1705a8bbdd844d5f258973f9e3eb33cfcd9e33`.
Actual image config ID is2698c2096ca78a41ae7477580afb30fe36d5368564511b2ea593dbfb26401fdd.
Pulled exact digest and ran only `postgres --version` in a readonly/network-none
`--rm` container:PostgreSQL16.8 (Debian16.8-1.pgdg120+1). The named container's
absence was checked afterward. No PostgreSQL server/database was started.
Managed Docker socket works, client/daemon29.9.2; actual Rust/Cargo1.85.0 and
OpenSSL3.5.7 are available. Registry raw manifest and timed command exits/stdout/
stderr are under environment/. Initial registry-probe duration was not recorded;
its metadata explicitly says so. This is not a successful TLS/SQL/lock test.

## Exact Rust seams proposed for confirmation

S1's initial seam approval in Chief75ce971 and readback952eeb8 is consumed as-is:

```rust
use genezis_runtime::postgres::{
    PrimaryTarget,TlsPolicy,ConnectionParameters,PostgresConnection,DbError,
};
// Proposed imports are root re-exports owned by S1, not S5 production edits.
PrimaryTarget::new(&str,u16,&str) -> Result<PrimaryTarget,DbError>;
TlsPolicy::verify_full(&[u8]) -> Result<TlsPolicy,DbError>;
ConnectionParameters::from_resolved(
    &genezis_runtime::secret_resolver::SecretValue,&PrimaryTarget,&TlsPolicy,
) -> Result<ConnectionParameters,DbError>;
PostgresConnection::connect(ConnectionParameters)
    -> impl Future<Output=Result<PostgresConnection,DbError>>;
PostgresConnection::close(self) -> impl Future<Output=Result<(),DbError>>;
```

S5 requests the following **proposed** test-facing boundaries for S2/S3/S4
confirmation before relying on concrete names. These do not assert prior approval:

```rust
// S2; bounded observations only, never permission tokens or raw SQL handles.
use genezis_runtime::postgres::inspection::{
    inspect_database,DbInspectionRequest,DbInspection,InspectionError,
};
pub async fn inspect_database(
    connection:&mut PostgresConnection, request:&DbInspectionRequest,
) -> Result<DbInspection,InspectionError>;

// S3; read-only ledger/compatibility plus deployment-scoped30s lock.
use genezis_runtime::postgres::migration::{
    inspect_migrations,MigrationInspection,MigrationError,MigrationLock,
    MigrationInspectionRequest,SchemaMigration,
    // IsolatedMigrationFixture is exported only with dev07-test-harness.
};
pub async fn inspect_migrations(
    connection:&mut PostgresConnection,request:&MigrationInspectionRequest,
) -> Result<MigrationInspection,MigrationError>;
pub async fn acquire_migration_lock<'a>(
    connection:&'a mut PostgresConnection,
    deployment:&genezis_contracts::OpaqueId,
) -> Result<MigrationLock<'a>,MigrationError>;

// S3 only; explicit nondefault Cargo feature dev07-test-harness (S1 owns manifest).
// Not cfg(test)-fake connection/port and not available in default product build.
#[cfg(feature="dev07-test-harness")]
pub async fn apply_isolated_transaction(
    connection:&mut PostgresConnection,
    deployment:&genezis_contracts::OpaqueId,
    migration:&IsolatedMigrationFixture,
) -> Result<SchemaMigration,MigrationError>;
// Same module, same feature; fixture-only constructor validates version,
// release ID, checksum and transactional flag, never creates production authority.
#[cfg(feature="dev07-test-harness")]
impl IsolatedMigrationFixture {
    pub fn new(version:u64,release_id:&str,checksum:&str,sql:&[u8],transactional:bool)
        -> Result<Self,MigrationError>;
}
```

S3 can choose an equivalent already-proposed API; the requirement is a reachable
real SQL+ledger transaction for external isolated qualification without making
PostgresConnection's raw PgConnection/query handle public. psql/docker-exec is
used only for operator fixture provisioning and independent postcondition reads,
not as a replacement implementation of the migration coordinator. No need for
S5 to edit manifests,lib.rs or migration.rs. If S3 keeps this only crate-private,
S3 must instead own a feature-enabled finite entrypoint callable by S5's runner;
crate-private connection access cannot be consumed by integration tests directly.

S4's exact async startup signature/status types are still awaited. S5 requires a
callable existing lifecycle extension after actual installed release verification
and required secret resolution, consuming independently provisioned target+CA.
It must return distinct observations DB_CONNECTED/DB_PREREQUISITES_VERIFIED/
FURTHER_AUTHORITY_UNAVAILABLE/NOT_READY, not grant READY. No synthetic release,
new config keys,DSN-selected trust,alternate startup or bool authority adapter.
Production target/CA/current descriptor source unavailable => admission stays
closed; explicit isolated harness supplies observation inputs only. No additional
leaf/SPKI/database-instance attestation is claimed by CA+DNS verify-full.

## Concrete uncertainties to resolve through Chief

1. Confirm S2 observation request/result names, recognized marker extraction and
   effective privilege profile semantics. No invented deployment-marker table;
   BootstrapMetadata is the existing contract. Empty DB is schema0/uninstalled,
   not a fabricated recognized deployment or successful signed descriptor.
2. Confirm S3 external test-only feature/function and validated fixture constructor
   or provide its equivalent. Advisory lock namespace/lane and30s must be fixed;
   no shortened test timeout or freely authorizing production token.
3. Confirm S4 async lifecycle import/signature and protected target/CA input
   boundary. S5 will test actual production startup integration, not reconstruct
   an alternative chain that bypasses the existing SecretPort/release ordering.
4. Confirm wrapper strategy below:legacy exact scripts are reused through their
   documented arguments/subroutines, while new X7 inventory/allowlist/collector
   live only in DEV07. Do not edit old pins or spoof their execution environment.

## Safe continuation while shared seams are pending

Synthetic private-fixture and A–R plans are ACCEPTANCE_FIXTURE_PLAN.md and
QUALIFICATION_WRAPPER_PLAN.md. All A–R actual results remain NOT_RUN. Next is
independent harness source preparation/environment checks within S5 ownership;
no shared production edits. Full locked build/regression/CI waits for Chief's X7
freeze and single dispatch. Only targeted environment/owned tests are allowed now.

## Progress/readback

DEV07: ░░░░░░░░░░░░░░░░░░░░0% confirmed floor (+0pp; Chief owns global weights).
S1: ░░░░░░░░░░░░░░░░░░░░0% last published readback; approval now observed,
    implementation completion not inferred by S5.
S2: ░░░░░░░░░░░░░░░░░░░░0% confirmed floor, no implementation result received.
S3: ░░░░░░░░░░░░░░░░░░░░0% confirmed floor, no implementation result received.
S4: ░░░░░░░░░░░░░░░░░░░░0% confirmed floor, no implementation result received.
S5: ░░░░░░░░░░░░░░░░░░░░0% (+0pp):environment/normative facts complete;
    shared seams and actual A–R qualification remain open, no intent credit.
This conservative ledger does not override Chief's global stream percentages.
Engineering progress is separate from pending independent audits and merge.
