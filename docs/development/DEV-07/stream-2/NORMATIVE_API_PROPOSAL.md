# DEV07 S2 normative inventory and exact seam proposal

Status: DOCS_ONLY / PENDING_CHIEF_SEAM_CONFIRMATION. No production edits or DB qualification claimed. Bootstrap: 9b28081d079f35c0a49e6b7b7826e5bc01f17e94; accepted main: 06dd02ce55f27cd5c202ab285d6942adb286bc2a. Frozen D2 subtree verified unchanged: edc8f929ceea476e7a3a269e6417b69d10247f5f. Owner task publication: 75ce971; approved S1 proposal: 952eeb8. Full task read, including exclusions, required regressions and two independent audits. This is S2's initial reviewable handoff within the already authorized full DEV07.

## Normative readback

OPERATIONAL_STORAGE.md read through all 413 lines, including late SEC08, OP-entry, cold recovery, config source, native receipt and shared host-lock amendments. Its first Design DDL SQL block alone defines phase0. Exactly eight tables: schema_migrations, bootstrap_metadata, installation_permit_consumption, config_revision, active_config, process_config_application, config_audit, crypto_key_generation. Later custody/OP/cold/campaign/bootstrap/native tables are expressly outside phase0. Even custody_nonce_counter in the introductory inventory is not a ninth phase0 table.

Preserve every column, SQL type, nullability, PK, FK, UNIQUE and CHECK literally from that block. No sequence1 row, seed authority, checksum literal, ConfigRevision or bootstrap marker INSERT in the artifact. SHA256 is over actual SQL bytes and is compared with independently verified release manifest/authorization; the installer would bind BootstrapMetadata.phase0_checksum as a parameter. Existing installed release verifier remains the owner of artifact/release trust. Test-only execution inside an explicit transaction proves SQL behavior, not authorized installation.

The operational-records schema adds boundary requirements beyond the SQL block: opaque strings 1..128 characters, lowercase hex64/40, positive counters, UTC-Z time, strict materialized deployment config, exact enums and CryptoKeyGeneration role/purpose/ref branch. ConfigAudit.action is a closed schema enum though literal SQL is text. These must not be silently advertised as SQL CHECKs. S2 validates observed marker fields it reads; S3 validates ledger fields; future typed writers must validate their entire record. No generic writer is opened by DEV07. DATA_DICTIONARY has 1397 product field rows and no matching eight operational record families; OPERATIONAL_INVENTORY + operational-records schema supply those operational fields. Inventory has 21 record families, not 21 phase0 tables. Exact selected definitions/DDL/hashes are in INVENTORY.json.

BUILD_RUN_CONFIG §§1/2/3/6/9: pinned PostgreSQL16.8/Rust1.85/sqlx0.8.3, dynamic queries, compile without DB; release/deployment verification precedes secrets and TLS connection; blank DB is schema0 and cannot serve; phase0 is separate from positive migrations. Startup never applies DDL. Lock and ledger inspection belong to S3; no duplicate implementation here. Temporary installer/maintenance inputs do not enter runtime config digest. Runtime cannot inherit their DDL capability.

03_ARCHITECTURE: one product primary; module-owned fixed ports, distinct independent custody/OP/cold authority. 09_DATA and DATA_DICTIONARY retain product ownership; no product table is imported into phase0. 08_CONTRACTS/10_DELIVERY_STATES product migration campaigns are distinct from schema migration infrastructure; no new public contract/state is introduced. 15_ACCEPTANCE A-77 requires actual clean-room build/config/migration evidence; scoped foundation does not complete it. IMPLEMENTATION_LEVEL_MATRIX FC-CORE-ARCH keeps achieved NONE across all three levels; REQUIREMENTS_TRACEABILITY binds the build/operational contracts and does not grant execution authority.

OPERATIONAL_STORAGE exact installer inputs: signed DbSourceDescriptor binds instance/name/deployment/credential/profile and max1h expiry; pinned TLS server identity + deployment marker checked before writes. Empty deployment binding occurs once under installer lock. Schema defines kind INSTALLER/MAINTENANCE and profiles INSTALL_PHASE0/MAINTENANCE_MIGRATE only. BUILD_RUN walkthrough also names RUNTIME, without extending that closed descriptor schema. S2's Runtime enum is an observation policy, never a fabricated RUNTIME signed descriptor.

RELEASE_TRUST: actual file bytes and current independently trusted signature, not caller hashes, authenticate phase0. OP_SECURITY: postREADY migration additionally requires current OP case/JIT/approval/fresh step proof, receipt/audit atomicity and deadlines. Those authorities are unavailable in DEV07 foundation. No inspection result authorizes installation, migration, Config CAS, READY or listener activation.

## Exact proposed API for S1/S3/S4/S5

Defined in `postgres::inspection` (S1 owns module declaration/re-export). Existing `genezis_contracts::OpaqueId` is reused. All structs have private fields, no Deserialize/Serialize/Display and redacted Debug. Enums below are Copy + Debug + Eq + PartialEq. Result construction is private. Request construction validates selectors only, never trust.

```rust
use genezis_contracts::OpaqueId;
use super::connection::PostgresConnection;

pub enum PermissionProfile { InstallPhase0, MaintenanceMigrate, Runtime }
pub struct InspectionRequest { /* bounded observation selectors */ }
impl InspectionRequest {
    pub fn new(
        expected_database: &str,
        expected_deployment: &OpaqueId,
        expected_phase0_sha256: &str,
        profile: PermissionProfile,
        declared_schemas: &[&str],
    ) -> Result<Self, InspectionError>;
}
pub async fn inspect_database(
    connection: &mut PostgresConnection,
    request: &InspectionRequest,
) -> Result<DatabaseInspection, InspectionError>;

pub enum InspectionError {
    InvalidRequest, ConnectionClosed, QueryFailed, Timeout, ObservationLimit,
}
pub enum DatabaseState {
    Blank, Phase0Ready, Installed, Migrating, Ready, RestoreLocked,
    UnexpectedNonempty,
}
pub enum ObservationMatch { Matches, Mismatch, Unavailable }
pub enum PrivilegeAssessment { WithinObservedProfile, Denied, Incomplete }
pub enum ProductionAdmission { DescriptorAuthorityUnavailable }
pub enum InspectionIssue {
    DatabaseNameMismatch, DeploymentMismatch, Phase0ChecksumMismatch,
    UnexpectedObjects, InvalidPhase0Shape, InvalidMarker, MissingMarker,
    Superuser, BypassRls, CreateDatabase, CreateRole, Replication,
    DangerousMembership, DatabaseOwnership, DatabaseCreate, SchemaOwnership,
    UndeclaredSchemaCreate, RuntimeSchemaCreate, RuntimeRelationOwnership,
    MaintenanceOpPrivateDdl, PublicCreate, ExcessObjectPrivilege,
    IncompletePrivilegeCoverage,
}
pub struct DatabaseInspection { /* only inspection constructs */ }
impl DatabaseInspection {
    pub fn state(&self) -> DatabaseState;
    pub fn database_name_match(&self) -> ObservationMatch;
    pub fn deployment_match(&self) -> ObservationMatch;
    pub fn phase0_checksum_match(&self) -> ObservationMatch;
    pub fn privileges(&self) -> PrivilegeAssessment;
    pub fn issues(&self) -> &[InspectionIssue];
    pub fn production_admission(&self) -> ProductionAdmission;
}
```

S1 approved `connection_mut()` is crate-only. Inspection borrows it for fixed parameterized SELECT/catalog SQL in a read-only repeatable-read transaction with bounded timeout and guaranteed rollback/commit on completion; no arbitrary SQL input, SET ROLE, GRANT, DDL, row modification, resolver reread or public raw PgConnection. Transaction settings are not persistent database mutations. SQLx server errors are discarded into fixed safe errors, never displayed. No DB/role/schema names or marker contents enter diagnostics. S4 consumes the getters and S3's separate ledger compatibility result. Even Ready + matching marker + WithinObservedProfile yields DescriptorAuthorityUnavailable; S4 must retain NOT_READY/current missing-authority state. `WithinObservedProfile` means the checked local observation set, never verified descriptor permissions.

Request bounds proposed: database nonempty <=128 characters; checksum exact lowercase hex64; 1..16 distinct schema names, each nonempty <=63 UTF8 bytes, no NUL; deployment uses existing OpaqueId unchanged. SQL uses bound names/catalog OIDs, never identifier interpolation. These caps bound inspection resources and are not new config/schema fields. Catalog collection caps proposed: 256 schemas, 1024 roles, 4096 user relations, 4096 noninternal routines, 256 extension/object summaries; excess returns ObservationLimit and cannot become a positive profile. Maximum 32 unique issues; no raw catalog vector escapes. One whole-call 30s bound; statement deadline and transaction cleanup must agree with S1 connection lifecycle. Chief may tighten resource caps without changing D2.

## Identity, recognition and privilege query plan

- Observe current_database(), session_user/current_user, database OID and local server endpoint/version. `database_instance_id` is not present in the eight-table DDL, and PostgreSQL OID/address/name is not signed instance identity. Do not query privileged pg_control_system or invent an instance marker. S1 verify-full CA/name is transport observation; descriptor/leaf-pin provenance remains unavailable. No caller-supplied identity flag can attest the instance.
- Enumerate non-system namespaces, relations (including views/sequences/foreign/partitioned tables), noninternal routines, types and extensions. An otherwise empty default public namespace and built-in plpgsql do not make a DB installed. Extra nonempty namespace/object or unexpected extension cannot be silently ignored. Blank means no user payload; schema0/no deployment marker.
- Recognize all eight expected tables in the selected phase0 schema by exact catalog columns/types/nullability/PK/FK/unique/check structure, not merely names or a ready string. Inspect marker only after validating relation identity/type/shape. No SELECT from caller-controlled view/function masquerading as bootstrap_metadata. Read at most two marker rows; zero/multiple/invalid IDs, malformed checksum/version/time/state are unavailable/invalid. Compare exact expected deployment/hash. State names are persisted observations only. Missing/mismatching marker or partial shape is UnexpectedNonempty, not installed. A correctly shaped PHASE0_READY does not need ActiveConfig. Installed/Ready marker does not itself prove installation receipt or active config; downstream authority remains closed.
- Extra signed positive-migration tables will eventually be legitimate. DEV07 has no authenticated target-schema fingerprint: report unexpected objects conservatively; do not claim a generic eight-table recognizer validates every future schema. S3 remains ledger owner. Chief must confirm this bounded recognized-state policy for S4/S5 fixtures.
- Inspect both authenticated session role and effective role; evaluate direct and inherited effective privileges using PostgreSQL has_*_privilege and pg_has_role, plus pg_auth_members membership/inherit/set chains. NOINHERIT does not make reachable SET ROLE safe. Detect reachable superuser/BYPASSRLS/CREATEDB/CREATEROLE/REPLICATION and dangerous built-in read/write/server-file/program roles. Do not infer safety from current_user flags alone or direct ACL entries alone.
- Inspect pg_database ownership and CREATE, schema ownership/USAGE/CREATE (including PUBLIC ACL and inherited PUBLIC grants), relation ownership/privileges and routine EXECUTE/security-definer hazards. Ownership permits DDL even absent an explicit GRANT. PUBLIC schema and membership in database-owner roles must be included. Database CREATE permits undeclared-schema creation and is excessive. Database TEMP is reported in coverage; temporary-object policy must be explicit, not confused with app-schema DDL.
- INSTALL_PHASE0: CREATE only in selected declared/preprovisioned app/operational schemas; no DB/role creation or global unsafe attributes. MAINTENANCE_MIGRATE: same bounded schema DDL observation, additionally no op_private ALTER path (BUILD_RUN_CONFIG OP-entry). RUNTIME: no schema CREATE or ownership/SET ROLE ownership enabling ALTER, no migration DML (schema_migrations/bootstrap_metadata/permit consumption), no write to immutable config_revision/config_audit through generic SQL grants. Exact future fixed-port grants are not invented. Existing installed database ownership or DDL rights inherited through a role denies runtime.
- Other database object ACLs are not visible through this connection, and arbitrary SECURITY DEFINER bodies/extension code are not proved harmless by catalog flags. Unknown or excessive reachable capability yields Incomplete/Denied; production remains closed regardless. This is an explicit coverage limit, not a promise of complete cluster isolation.

## Chief decisions required before production edits

1. Confirm exact API above, private result construction, S1 borrow and S4 getter consumption. No signed descriptor implementation or new trusted config fields.
2. **Literal DDL versus immutability:** OPERATIONAL_STORAGE says ConfigRevision/permit/checksum immutable, while literal Design DDL has no trigger and permits ConfigRevision.status transitions. Proposed phase0 is literal eight-table block; no invented triggers/functions/indexes. DEV07 opens no operational writers, and runtime inspection denies generic immutable-row writes. Future owner ports must preserve immutable payload with allowed status/CAS transitions. If DB triggers are required now, Chief must supply exact scope/allowed columns and reconcile literal artifact requirement before S2 edits. Also confirm auxiliary config/process indexes are deferred from literal phase0; custody_nonce index cannot be created without its excluded table.
3. **Instance and schema trust:** no normative database_instance_id storage/TLS descriptor verifier exists. Confirm explicit unavailable authority; no replacement ninth marker/column or privileged system identifier. Confirm phase0 schema `public` for fixtures (DDL unqualified, controlled harness search_path); production declared schemas remain observation selectors until trusted descriptor source exists.
4. Confirm conservative unexpected-object recognition above and bounded catalog limits. Confirm PUBLIC CREATE denied for all profiles (grant selected role directly instead), TEMP treatment, and runtime generic immutable-table/migration DML denial. These are inspection policy decisions, not newly signed profiles.

## Real PostgreSQL acceptance plan / S5 handoff

All rows currently NOT_RUN. S5 executes actual PostgreSQL16.8 with S1 TLS connections, exact image digest and synthetic credentials. Parser/unit tests will not receive DB-semantic credit. Fixture roles/databases are created by isolated admin setup, never production inspection.

- E/identity: wrong database, wrong/multiple marker, absent marker, malformed checksum/version/time, extra schema/table/view/routine/type/extension, partial/spoofed eight-table shape, known literal shape for each persisted marker state. Compare before/after catalogs/rows to prove inspection writes nothing; test SQL failure/timeout/closed connection.
- E/privileges: direct/inherited/NOINHERIT+SET membership, session/current-role distinction, superuser/BYPASSRLS/CREATEDB/CREATEROLE/REPLICATION, dangerous built-in memberships, db/schema/table ownership, PUBLIC/default schema CREATE, undeclared schema CREATE, runtime ALTER ownership, migration-ledger write, immutable-table write, maintenance op_private DDL, catalog overflow/incomplete visibility. Least-privilege fixtures separately cover all three profiles; observing them never authorizes DDL.
- F/G/H: bind artifact SHA256 to verified release bytes; altered SQL denies even with recomputed caller hash. Execute literal SQL in explicitly isolated test transaction, assert exactly eight names and exact columns/constraints/catalogs; exercise PK/UNIQUE duplicates, all FK paths, every CHECK boundary, NOT NULL/type/length failures and complete rollback after injected failure. Distinguish SQL-enforced cases from future repository-boundary schema rules. No fabricated installation PASS.
- O/P/Q: S4 actual startup order and NOT_READY; no implicit DDL or positive signed authority. Errors/Debug/evidence contain fixed codes, no DSN/credential/role/marker payload. S3 ledger/lock/TX tests and full accepted regressions remain their owners' responsibility; S2 targeted checks precede Chief X7 source freeze, full qualification only after freeze.

S2 proposed progress weights:20% approved normative/API agreement;30% exact phase0 and artifact binding;30% actual read-only inspection;20% targeted verification/handoff. This document does not earn approval-dependent completion. S2 [░░░░░░░░░░░░░░░░░░░░] 0% (+0pp). Completed: normative/source inventory and proposed typed seam. Current: Chief shared-seam review. Remaining: implementation and real verification. Blocker: coordination confirmation required by OWNERSHIP, not missing owner permission. Overall DEV07 and other streams' figures remain Chief-owned.
