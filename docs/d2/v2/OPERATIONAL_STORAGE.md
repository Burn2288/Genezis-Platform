# Operational persistence and phase-zero installation

Normative documentary specification, owner Operations controller. The phase-zero subset has8 application operational tables. Current OPERATIONAL_INVENTORY plus its explicit OP_INVENTORY/COLD_RESTORE_INVENTORY references define the full deployment inventory; historical counts of external record types are not a current denominator. S3 owns product aggregates and custody_nonce_counter projection. All IDs opaque strings1…128, versions positive integers, times UTC. JSON records use [operational records schema](schemas/operational-records.schema.json). SQL below is design DDL, not executable migration delivery.

## Inventory, keys, writers and lifetime

| Record | Key / writer / purpose | Concurrency, retention, restore |
| --- | --- | --- |
| SchemaMigration | version PK; Phase0Installer metadata, then MigrationCoordinator | migration filename/checksum/release/status/UTC fields; checksum immutable, transactionally committed completion. Restore verifies each before READY. |
| BootstrapMetadata | deployment_id PK; Phase0Installer | One exclusive install advisory lock. Phase0 checksum fixed in release manifest; mismatch RESTORE_LOCKED. Never grants tenant authority. |
| InstallationPermitConsumption | permit_id PK, deployment_id unique; Phase0Installer | One config digest, one signature issuer/key and expiry; consumed marker retained for installation lifetime plus backup lifetime. Replay same digest reads receipt, changed digest denied. |
| ConfigRevision | (deployment_id,version) PK; authenticated ConfigController | Immutable normalized nonsecret JSON and digest, expected_parent version, actor/case receipt and state. CAS ActiveConfig. Audit and required proof consumption share transaction after MOD02 available. |
| ActiveConfig | deployment_id PK; installer version1, later ConfigController | FK ConfigRevision, current version and generation. Updates locked row, require expected version. |
| ProcessConfigApplication | (deployment_id,process_instance_id) PK; process only own row | applied_version FK, mode, release_id, heartbeat UTC, readiness. Restart uses new random instance ID; old rows expire after7d only if process lease ended. |
| ConfigAudit | audit_id PK; controller/installer in same TX | Redacted action, config digest/version, case/actor or installation authority, timestamp. Retain90d minimum and unresolved case lifetime. |
| CryptoKeyGeneration | key_id PK; KeyCustodian | Opaque secret ref+version, generation, purpose, status; no key bytes. Cannot reactivate retired generation after restore. |
| custody_nonce_counter | id PK; MOD03 local projection per S3 §09 | Signed external head projection only, next_counter=allocation_highwatermark; no local allocator. S3 owns schema/DDL; external reservation remains authoritative. |

All operational records are deployment-scoped, inaccessible through tenant APIs. Status returns only deployment configuration version/digest/mode/readiness after ConfigRead capability and scoped OP JIT; never secret refs, issuer material or normalized JSON. SQL access is through fixed controller ports, no arbitrary SQL handler.

## Design DDL constraints

```sql
CREATE TABLE schema_migrations (
 version bigint PRIMARY KEY CHECK(version>0), checksum char(64) NOT NULL, release_id varchar(128) NOT NULL,
 started_at timestamptz NOT NULL, finished_at timestamptz,
 status text NOT NULL CHECK(status IN ('APPLIED','IN_PROGRESS'))
);
CREATE TABLE bootstrap_metadata (
 deployment_id varchar(128) PRIMARY KEY,
 phase0_checksum char(64) NOT NULL,
 state text NOT NULL CHECK(state IN ('PHASE0_READY','INSTALLED','MIGRATING','READY','RESTORE_LOCKED')),
 version bigint NOT NULL CHECK(version>0), created_at timestamptz NOT NULL
);
CREATE TABLE installation_permit_consumption (
 permit_id varchar(128) PRIMARY KEY, deployment_id varchar(128) UNIQUE NOT NULL REFERENCES bootstrap_metadata,
 config_digest char(64) NOT NULL, release_manifest_sha256 char(64) NOT NULL, release_authorization_sha256 char(64) NOT NULL, migration_target bigint NOT NULL CHECK(migration_target>0), migration_plan_sha256 char(64) NOT NULL, phase0_checksum char(64) NOT NULL, source_tree char(40) NOT NULL, issuer_id varchar(128) NOT NULL, key_id varchar(128) NOT NULL,
 consumed_at timestamptz NOT NULL, permit_expires_at timestamptz NOT NULL,
 receipt_id varchar(128) UNIQUE NOT NULL
);
CREATE TABLE config_revision (
 deployment_id varchar(128) NOT NULL REFERENCES bootstrap_metadata, version bigint NOT NULL CHECK(version>0),
 expected_parent bigint NOT NULL CHECK(expected_parent>=0), digest char(64) NOT NULL,
 normalized_config jsonb NOT NULL, case_id varchar(128), actor_ref varchar(128), installation_receipt_id varchar(128),
 created_at timestamptz NOT NULL, status text NOT NULL CHECK(status IN ('VALIDATED','PENDING_RESTART','ACTIVE','REJECTED')),
 PRIMARY KEY(deployment_id,version), CHECK((actor_ref IS NOT NULL AND case_id IS NOT NULL) OR installation_receipt_id IS NOT NULL)
);
CREATE TABLE active_config (
 deployment_id varchar(128) PRIMARY KEY REFERENCES bootstrap_metadata, version bigint NOT NULL,
 generation bigint NOT NULL CHECK(generation>0), FOREIGN KEY(deployment_id,version) REFERENCES config_revision
);
CREATE TABLE process_config_application (
 deployment_id varchar(128) NOT NULL, process_instance_id varchar(128) NOT NULL,
 applied_version bigint NOT NULL, mode text NOT NULL CHECK(mode IN ('ingress','worker','all','op-auth')),
 release_id varchar(128) NOT NULL, heartbeat_at timestamptz NOT NULL,
 readiness text NOT NULL CHECK(readiness IN ('READY','NOT_READY','DRAINING')),
 PRIMARY KEY(deployment_id,process_instance_id), FOREIGN KEY(deployment_id,applied_version) REFERENCES config_revision
);
CREATE TABLE config_audit (
 audit_id varchar(128) PRIMARY KEY, deployment_id varchar(128) NOT NULL, config_version bigint NOT NULL,
 digest char(64) NOT NULL, authority_ref varchar(128) NOT NULL, action text NOT NULL,
 occurred_at timestamptz NOT NULL, FOREIGN KEY(deployment_id,config_version) REFERENCES config_revision
);
CREATE TABLE crypto_key_generation (
 key_id varchar(128) PRIMARY KEY, deployment_id varchar(128) NOT NULL, key_role text NOT NULL CHECK(key_role IN ('WRAP_ONLY','PRODUCT_DEK')), generation bigint NOT NULL CHECK(generation>0),
 purpose text NOT NULL CHECK(purpose IN ('KEY_WRAP','SECRET','BACKUP')), secret_ref varchar(256) NOT NULL,
 status text NOT NULL CHECK(status IN ('ACTIVE','RETIRED','REVOKED')), created_at timestamptz NOT NULL,
 UNIQUE(deployment_id,purpose,generation)
);

```

Strings in SQL must satisfy schema min/max and hex constraints at repository boundary. normalized_config is exactly schema-validated materialized deployment config, contains refs only, and is integrity protected by digest; no arbitrary extensions. Parent uniqueness/CAS is authoritative. Index config_revision(deployment_id,status), process_config_application(deployment_id,heartbeat_at), custody_nonce_counter(id,version) support bounded scans. Config ledger snapshot and authoritative config/crypto revocation journal are backup dependencies.

## Blank-DB phase zero and installation protocol

Phase0Installer is a separate executable mode in the same binary; no ingress, worker, Registry or MOD02 startup occurs. `genezis-core config install --config FILE --release MANIFEST --release-authorization AUTH_FILE --release-trust TRUST_FILE --installation-permit-fd N --installation-trust ABS_FILE --installer-db-ref file:///installer_db?version=1 --db-source-descriptor ABS_FILE` parses schema/defaults, verifies release and externally mounted installation issuer registry supplied by --installation-trust ABS_FILE (mode0600 root/installer owner, no symlink), independent of config trust-registry resolution, verifies Ed25519 permit signature/digest/deployment/expiry before any write. It resolves DB ref with the strict file resolver. It acquires advisory lock keyed deployment+phase0. An empty DB schema0 receives only the eight phase0 operational tables above including schema_migrations metadata in one DB transaction, with manifest phase0_checksum. phase0_checksum hashes migrations/phase0.sql artifact bytes, whose SQL contains no own checksum. Release manifest holds the digest; installer inserts it as BootstrapMetadata parameter. Phase0 SQL checksum is a required real release artifact digest; unknown tables/nonempty DB without recognized metadata are RESTORE_LOCKED. This phase does not need ActiveConfig or tenant authorization.

Then under same exclusive installation lock, transaction inserts consumed permit, ConfigRevision1 ACTIVE with expected_parent0 and installation receipt, ActiveConfig1/generation1, ConfigAudit INSTALL and BootstrapMetadata INSTALLED. If permit invalid, no phase0 write occurs. Crash before phase0 commit leaves schema0; retry same valid permit starts again. Crash after phase0 commit but before install TX leaves PHASE0_READY; retry re-verifies signature/expiry and checksum, then installs. Crash during install TX rolls back all its records. Crash after install commit returns same receipt for same permit+digest even after permit expiry, after signature verification; it cannot grant new config. Same permit with other digest, other permit with existing ActiveConfig or partially edited metadata closes with RESTORE_LOCKED, exit78. Repair requires separate installation authority review; controller cannot invent missing consumed marker.

`genezis-core migrate plan|apply|status --config FILE --release MANIFEST --release-authorization AUTH_FILE --release-trust TRUST_FILE --installation-permit-fd N --installation-trust ABS_FILE --installer-db-ref file:///installer_db?version=1 --db-source-descriptor ABS_FILE` is allowed only in INSTALLED/MIGRATING phase, using the already consumed matching installation receipt and digest; this reference authorises only completion of the specified migration target. It does not consume new tenant proof. apply obtains migration lock, sets MIGRATING, applies ordered transactional migrations with checksums and per-migration commit. On crash, completed migration rows persist, interrupted SQL transaction rolls back. Retry verifies all checksums and resumes next sequence. Drift/unknown partial SQL becomes RESTORE_LOCKED. Final TX sets READY. After READY, migration commands require --auth-fd with ConfigMigrate OP capability/JIT/proof and migration plan digest approval; installation permit cannot authorise upgrades.

Complete future order: build+verify release → config install → migrate plan/apply/status → serve all synthetic → probes. serve before READY returns NOT_READY and never opens product routes. Initial MOD02 first-owner enrollment is subsequent product bootstrap and grants no automatic authority from installation. During READY startup controller reads ActiveConfig then validates MOD02 auth roots; trusted installation authority is never an OP session. Config propose/apply/status are unavailable until READY; installation receipt/status is a separate offline redacted report, not controller bypass.

## Controller command table and durable application

| Command | Required CLI and auth | Exact effect |
| --- | --- | --- |
| config status READ | --request FILE --auth-fd N --out-fd M; protected current config/release loader inputs | config.native.read.v1, ConfigRead/READ; safe current tuple, no proof consumption. |
| config propose | --request FILE --auth-fd N --out-fd M; --config NEXT plus approved release/authorization/trust | config.native.propose.v1, ConfigPropose/PROPOSE and ConfigRead visibility; safe changed names only, no persisted revision. |
| config apply | Same bounded request/FD/out + verified candidate file/release inputs | config.native.apply.v1, ConfigApply/APPLY; same-primary fresh proof+ConfigNativeReceipt+ConfigRevision/ConfigAudit/OpMutationReceipt; hot CAS or PENDING_RESTART. |
| config activate | --request FILE --auth-fd N --out-fd M; stored original APPLY and exact pending candidate/dependencies | config.native.activate.v1, ConfigApply/ACTIVATE with NEW current proof/JIT/independent approval; CAS active pointer/mark ACTIVE/audit/receipt atomically. Startup has no implicit activation authority. |
| config status STATUS | --request FILE --auth-fd N --out-fd M with original_request_id | config.native.status.v1, ConfigRead/STATUS; immutable original receipt plus current active tuple, or NOT_COMMITTED; never resumes write. |

Exact native request/FD/result/error, digest domains, protected loader inputs/limits and current authority are BUILD_RUN_CONFIG §10 and S4 OP_SECURITY CONFIG-NATIVE-V1 / schemas/op-config-native.schema.json. Existing Config keys/writers remain unchanged. unique(deployment,actor,request_id) and exact canonical equality serialize mutation replay; changed payload conflicts. ConfigNativeReceipt/actual OpMutationReceipt/proof bind and ConfigAudit commit in the same primary UOW. No product Operation or duplicate Config controller.

Pending STATIC revision reserves candidate N+1; concurrent apply conflicts until explicit activation/rejection. Restart loader preflights stored candidate but cannot activate it; config.native.activate requires fresh current independent ConfigApply admission. Failed preflight leaves pending/old pointer and NOT_READY. Successful activation is durable even if a later process fails; current active rollback must itself follow verified compatible authority. Each live ProcessConfigApplication.applied_version follows actual snapshot swap; >30s missing heartbeat is NOT_READY, not convergence. Safe original receipt replay has no new proof consume/deadline renewal/secret re-emission.

## Guarded AES-GCM nonce allocation

ExternalNonceReservation in independent CUSTODY-LEDGER-1 is the only allocation authority. Application custody_nonce_counter maps S3 §09 fields id/version/created_at/updated_at/wrapping_key_version/nonce_prefix/next_counter, with id stable external head reference, next_counter allocation_highwatermark and nonce_prefix display-only. Local SQL cannot allocate nonce. Reserve/Encrypt/Seal outside SQL burn external reservation on failed encryption or SQL publication. Every reseal uses new credential_version/payload_id and fresh nonce. Full external protocol follows below.

## Exact installer and maintenance credential inputs

The complete install invocation is `genezis-core config install --config FILE --release MANIFEST --release-authorization AUTH_FILE --release-trust TRUST_FILE --installation-permit-fd N --installation-trust ABS_FILE --installer-db-ref file:///installer_db?version=1 --db-source-descriptor ABS_FILE`. Initial `migrate plan|apply|status` uses all these flags, including --installer-db-ref and --db-source-descriptor. After READY, invocation is `genezis-core migrate plan|apply|status --config FILE --release MANIFEST --release-authorization AUTH_FILE --release-trust TRUST_FILE --auth-fd N --maintenance-db-ref file:///maintenance_db?version=2 --db-source-descriptor ABS_FILE`; initial installation uses --installer-db-ref, and post-READY uses --maintenance-db-ref; the two flags are mutually exclusive and descriptor.kind must match INSTALLER/MAINTENANCE. Ref is opaque locator only, never DSN/password/key bytes in argv. CLI ref is outside the unchanged materialized runtime config digest and cannot replace database_ref for serve.

DB source descriptor is signed JCS Ed25519 JSON per operational schema: descriptor_id,kind,version,deployment_id,database_instance_id,database_name,credential_ref,custody_db_ref,permission_profile,issued_at,expires_at,issuer_id,key_id,signature. Installer verifies signature from explicit installation-trust registry; maintenance verifies current deployment authority/JIT and matching signed descriptor. DB instance identity is compared with pinned TLS server identity and database deployment marker before writes. Empty database binds installation deployment_id once under phase0 lock; marker mismatch denies access. Required profiles INSTALL_PHASE0 and MAINTENANCE_MIGRATE permit CREATE/ALTER only declared application/operational schemas, no other DB/role creation, no superuser/BYPASSRLS; RUNTIME profile cannot migrate. Real grants are checked by read-only privilege inspection and descriptor permissions before any DDL. Descriptor is mounted read-only0600, owner installer UID; expiry max1h, deployment and target release/plan approval are checked before each migration transaction. Missing/expired descriptor exits78 and RESTORE_LOCKED/NOT_READY. At completion or failure, privileged credential is revoked/disabled by separate custody authority; inability to verify revocation leaves deployment maintenance case open and no serve activation. A later upgrade obtains a fresh versioned descriptor and credential, never reuses disabled initial installer. Actual grant/revoke evidence belongs launch execution, not invented documentation.

## External custody journal CUSTODY-LEDGER-1

Custody state is physically separate PostgreSQL16 database/volume and access role from application DB, with no application backup restore operation permitted on it. Initial provisioning locates custody storage through signed DB source descriptor.custody_db_ref. Runtime locates it through custody_connection_descriptor_ref and signed CustodyConnectionDescriptor; its independent credential/instance identity remains valid after installer disable. Both are strict versioned references resolved privately; no credential payload enters application config. Custody DB has deployment marker and TLS pinned instance identity checked like maintenance DB. Only KeyCustodian port writes, MOD03 reads scoped secret generations, MOD06 encryption coordinator requests allocation through this port, MOD01 controls case authorization, MOD07 records audit. No generic shared writer exists. Runtime tenant handlers and app DB restore role have no custody DB grants. Custody role can SELECT/INSERT journal and CAS its deployment head, cannot DELETE/UPDATE entries or alter schema. Separate administrative role creates journal schema and is removed after provisioning.

Journal entries and head are bounded strict records in operational schema. Entry sequence is positive monotonic per deployment, event PREPARE_KEY/ACTIVATE_KEY/RETIRE_KEY/REVOKE_KEY/RESTORE_FENCE/CHECKPOINT/NONCE_RESERVED, key_id nullable for fence/checkpoint, key_generation positive, store_generation positive, previous_hash/entry_hash SHA256, occurred_at UTC, case_id and writer_ref. Hash is SHA256 of RFC8785 canonical entry excluding entry_hash/signature; Ed25519 signature covers hash. No key bytes. Head contains deployment_id,version,last_sequence,last_hash,max_key_generation,store_generation,min_retired_generation and updated_at. Signature issuer key comes from immutable trusted custody issuer registry. Serialisable transaction locks head, validates expected version/hash, inserts next sequence and updates head CAS atomically with audit receipt; mismatch returns CUSTODY_CAS_CONFLICT, retries only after fresh head and authority. Product key generation allocation CAS-appends PREPARE_KEY and increments max_key_generation before generation/wrapping; ACTIVATE_KEY can activate only that same reserved key ID/generation with SEALED material. Trusted root genesis is the only direct initial ACTIVATE_KEY. Unique deployment+generation forbids aliasing keys. Entry append and head commit require synchronous_commit=on and durable primary storage before acknowledgement. Custody outage blocks encryption/key activation and restore release, never falls back to app DB.

```sql
CREATE TABLE custody_head (
 deployment_id varchar(128) PRIMARY KEY, version bigint NOT NULL CHECK(version>0), last_sequence bigint NOT NULL CHECK(last_sequence>0),
 last_hash char(64) NOT NULL, max_key_generation bigint NOT NULL CHECK(max_key_generation>0),
 store_generation bigint NOT NULL CHECK(store_generation>0), min_retired_generation bigint NOT NULL CHECK(min_retired_generation>=0), allocation_highwatermark bigint NOT NULL CHECK(allocation_highwatermark>=0), updated_at timestamptz NOT NULL
);
CREATE TABLE custody_entry (
 deployment_id varchar(128) NOT NULL, sequence bigint NOT NULL CHECK(sequence>0), expected_head_version bigint NOT NULL CHECK(expected_head_version>=0),
 event text NOT NULL CHECK(event IN ('ACTIVATE_KEY','RETIRE_KEY','REVOKE_KEY','RESTORE_FENCE','CHECKPOINT','NONCE_RESERVED','PREPARE_KEY')),
 material_version bigint, key_role text NOT NULL CHECK(key_role IN ('WRAP_ONLY','PRODUCT_DEK')), reservation_id varchar(128), allocation_sequence bigint, key_id varchar(128), key_generation bigint NOT NULL CHECK(key_generation>0), store_generation bigint NOT NULL CHECK(store_generation>0),
 previous_hash char(64) NOT NULL, entry_hash char(64) NOT NULL, occurred_at timestamptz NOT NULL,
 case_id varchar(128), service_policy_id varchar(128), service_policy_revision bigint, source_operation_ref varchar(128),
 authority_kind text NOT NULL CHECK(authority_kind IN ('OP_CASE','SERVICE_POLICY')), writer_ref varchar(128) NOT NULL, signature varchar(128) NOT NULL,
 PRIMARY KEY(deployment_id,sequence), UNIQUE(deployment_id,entry_hash),
 CHECK((event='NONCE_RESERVED' AND reservation_id IS NOT NULL AND allocation_sequence>0) OR (event<>'NONCE_RESERVED' AND reservation_id IS NULL AND allocation_sequence IS NULL))
);
CREATE UNIQUE INDEX custody_generation_activation ON custody_entry(deployment_id,key_generation) WHERE event='ACTIVATE_KEY';
```

Initial provisioning creates genesis ACTIVATE_KEY sequence1, previous_hash64zero, head version1, store_generation1, max_key_generation1 in one trusted custody installation transaction. This does not put actual DEK bytes in journal. custody_nonce_counter remains local signed-head projection, but after application restore old keys become decrypt-only before any encryption. Restore controller reads current independently durable custody head H and records observed sequence/hash/store_generation in restore evidence. It CAS-appends RESTORE_FENCE with store_generation H+1, retiring every PRODUCT_DEK generation <=H.max_key_generation; WRAP_ONLY roots retain only their independently authorized key-wrapping role, then creates new DEK via ACTIVATE_KEY generation H.max_key_generation+1. It verifies head inclusion and application restore barrier binds this exact external head before encrypt/serve. Concurrent fence or key activation invalidates stale CAS; re-read and repeat with stricter retirement. App snapshot's old custody sequence is evidence only, never authority to roll head backward. Missing/wrong deployment/signature/hash chain or custody head below previously sealed external checkpoint keeps RESTORE_LOCKED. Application restore cannot restore custody DB. Custody DB disaster requires independently retained signed checkpoint and complete newer journal recovery; missing tail means crypto remains closed until a new reviewed key domain with all prior generations permanently decrypt-only, never guessing last nonce state.

Bounded storage: max100000 entries per deployment segment, max16KiB decoded entry, max4096 live key generations. Reaching bound blocks new writes with CUSTODY_CAPACITY until authenticated checkpoint/compaction. CHECKPOINT seals head, retired-generation floor and referenced key inventory into signed immutable snapshot on separately retained custody volume. Segments may archive after snapshot verification, but no journal/key metadata deletion while any ciphertext, unresolved operation or retained backup refers to its generation. Minimum retention is backup30d+7d and any unresolved reference, whichever longer. Checkpoint and current head must survive application restore and use separate daily custody backup; restore barrier requires current authoritative primary, not merely yesterday's custody snapshot. Full recovery time may exceed target and is reported as breach rather than bypass. These are external storage/permissions/durability requirements with concrete failure outcome.

Operational writer mapping to existing modules: ConfigRevision/ActiveConfig MOD01; BootstrapMetadata/InstallationPermitConsumption/SchemaMigration/ProcessConfigApplication and installation/migration coordination MOD06; ConfigAudit MOD07; CryptoKeyGeneration/custody journal MOD03 with MOD06 allocation requests. Authorization remains MOD02. These are adapters/coordinators inside existing modules, not a new logical module. BYOB dynamic encrypted custody uses CUSTODY-LEDGER-1 SECRET generations; staged ciphertext TTL300s and intake receipt TTL300s, active records until rotate/disconnect, expiry cleanup and30d encrypted backup obey current revocation/store-generation restore fence. No plaintext token in SQL/audit/export/plain backup.

CustodyCheckpoint uses strict operational schema fields, mounted under independent custody_snapshot_root/deployment_id/checkpoint_id.json, mode0600 custodian owner, write temporary→fsync file→atomic rename→fsync directory. Snapshot and CHECKPOINT append both must be verified before segment archival. record_type participates in JCS signed payload; signature alone excluded from signing bytes. DB source descriptors and journal/checkpoints reject decoded Ed25519 signatures not64bytes and duplicate JSON keys. Custody DB resource capacity bound is100000 entries/segment and max4096 referenced keys/checkpoint; no arbitrary metadata.

### External allocation authority and stale-worker fence

CUSTODY-LEDGER-1 additionally owns ExternalNonceReservation in the independent custody DB. This supersedes any interpretation that restored application custody_nonce_counter alone authorises encryption: application row is a projection/receipt only. Every encrypt request calls custodian ReserveNonce with deployment_id,key_id,key_generation,store_generation,payload_id,expected_head_version,nonce96 candidate,case authority reference. Custodian checks active generation and current store fence, locks head, inserts unique(key_id,nonce_hex) and unique(key_id,payload_id), increments head version and allocation_sequence, and appends NONCE_RESERVED entry in the same durable transaction before returning reservation_id and signed receipt. Generation retirement or RESTORE_FENCE invalidates outstanding unsealed reservations atomically; stale worker cannot obtain encryption because custodian alone holds DEK and performs AEAD after rechecking current reservation/generation/fence. No DEK bytes are released to worker. Retire can race only with already performed encrypt; its ciphertext still requires seal under current reservation/fence or remains inaccessible orphan. New store cannot reuse old key for encryption. Custodian receipt grants encryption bookkeeping only and is never an OP/JIT/tenant capability.

```sql
CREATE TABLE external_nonce_reservation (
 reservation_id varchar(128) PRIMARY KEY, deployment_id varchar(128) NOT NULL,
 key_id varchar(128) NOT NULL, key_generation bigint NOT NULL CHECK(key_generation>0), store_generation bigint NOT NULL CHECK(store_generation>0),
 nonce_hex char(24) NOT NULL, key_role text NOT NULL CHECK(key_role IN ('WRAP_ONLY','PRODUCT_DEK')), purpose text NOT NULL CHECK(purpose IN ('KEY_WRAP','SECRET','BACKUP')), payload_id varchar(128) NOT NULL, allocation_sequence bigint NOT NULL CHECK(allocation_sequence>0),
 status text NOT NULL CHECK(status IN ('RESERVED','SEALED','ABANDONED','FENCED')), created_at timestamptz NOT NULL,
 ciphertext_digest char(64), UNIQUE(key_id,nonce_hex), UNIQUE(key_id,payload_id), UNIQUE(deployment_id,allocation_sequence)
);
```

Head adds allocation_highwatermark nonnegative integer. NONCE_RESERVED event increments it; key lifecycle events preserve it. Restore compares independent head allocation_highwatermark and never accepts application receipt sequence above/missing from authoritative journal. Enumeration uses cursor(deployment_id,sequence), limit1…256; never unbounded query. At most1024 RESERVED records/deployment, excess returns CUSTODY_CAPACITY without allocation; expiry after300s marks ABANDONED and burns nonce permanently while key retained. Outage, CAS loss, missing current generation or audit failure blocks reserve/encrypt/seal. External allocation records survive application DB restore and retain through key/ciphertext/backup/unresolved horizons; checkpoint includes allocation_highwatermark and all retained reservation segments. Logs contain reservation IDs/generation/count/code only, no DEK/plaintext/token/ciphertext payload. Ciphertext storage is separately encrypted object payload, digest only in journal.

Runtime custody connection is independent of temporary installer DB source descriptor. Static config custody_connection_descriptor_ref resolves versioned signed CustodyConnectionDescriptor with descriptor_id,version,deployment_id,custody_instance_id,tls_server_name,credential_ref,role_profile=CUSTODIAN_RUNTIME,issued_at,expires_at,issuer_id,key_id,signature. Runtime expiry is bounded30d and rotation is static restart with fresh descriptor; startup and each custody request validate signature/expiry/deployment/TLS pin and current revocation. Credential grants only custodian fixed append/CAS/reserve/seal ports; no installer DDL/admin grants. Secret resolver loads credential internally. This remains usable after installer disabled and does not inherit its1h authority. Missing descriptor fails SECRET_UNAVAILABLE and blocks encryption/restore release.

NONCE_RESERVED CustodyEntry reservation_id/allocation_sequence references ExternalNonceReservation unique reservation and deployment allocation sequence, committed in the same external transaction. FK(deployment_id,allocation_sequence) references external_nonce_reservation(deployment_id,allocation_sequence); reservation_id must match that row by FK(reservation_id) and repository equality check under head lock. Journal entry hash thus binds immutable reservation content through immutable row identity; nonce/payload/key/generation row never changes after allocation, only status/digest seal. Non-nonce events require null reservation fields.

Custody authority is strict union OP_CASE{case_id,approval_receipt_ref} or SERVICE_POLICY{deployment_policy_id,revision,allowed_purpose:SECRET|BACKUP|KEY_WRAP,source_operation_ref}. OP_CASE verifies current OP/JIT/approval for manual custody administration. Scheduled backup and admitted BYOB intake use SERVICE_POLICY resolved only by MOD03 from active deployment policy and durable admitted source operation/job; client cannot choose policy or source. Policy fixes allowed purpose and writer port, current deployment/store generation and key scope; it creates no tenant capability. Authority is checked before each reserve/encrypt/seal. Journal case_id is nullable for SERVICE_POLICY, which instead stores service_policy_id/revision/source_operation_ref; OP_CASE sets these null. CustodyEntry schema and inventory enforce branch fields.

ReserveNonce request schema is operational-records#/$defs/CustodyReserveRequest, authority union #/$defs/CustodyAuthority. Result is reservation_id,allocation_sequence,head_version,store_generation,receipt_hash/signature; all IDs bounded128, versions positive, hashes64hex, Ed25519 signatures86base64url. Missing authority/current generation yields denial, capacity/CAS yields typed safe code and no allocation. Encrypt/Seal take reservation_id,expected head/store generation and same authority, never plaintext through ordinary controller/public API. Secret intake payload remains restricted MOD03 secure adapter.

## Dynamic wrapped DEK material under mounted KEK

Immutable mounted root KEK is a distinct WRAP_ONLY key, supplied through static versioned secret reference in CustodyConnectionDescriptor.kek_ref with kek_id/version and role WRAP_ONLY. It is never a product SECRET/BACKUP key and cannot encrypt/decrypt product payload. Custodian resolves it inside its restricted process; no worker receives KEK or DEK bytes. Read-only mounts need no runtime writes. Custodian generates each new DEK as32 random bytes using getrandom; dynamic DEK material is stored only as wrapped ciphertext in independent custody DB WrappedKeyMaterial, with typed schema below. CryptoKeyGeneration.secret_ref for dynamic keys is an internal `custody-key:<key_id>:<material_version>` locator, not a new mounted file.

Creation order: CAS-append PREPARE_KEY with the new key_id, positive material_version and max_key_generation+1; that durable transaction advances the head highwatermark before any key bytes are generated. Then generate DEK32 in protected memory; reserve KEK wrapping nonce using external nonce journal under kek_id with purpose KEY_WRAP, current KEK version and WRAP_ONLY role. Journal reservation only stores metadata, uses external signing authority and does not encrypt itself, so no wrapping recursion exists. AES256-GCM wraps32byte DEK with KEK; AAD is RFC8785 {deployment_id,key_id,material_version,key_generation,purpose,kek_id,kek_version,reservation_id}. Ciphertext length48bytes includes16byte tag, encoded unpadded base64url64chars. Persist WrappedKeyMaterial SEALED with nonce/reservation/AAD digest and wrapping receipt in external transaction, then ACTIVATE_KEY references exact material_version and ciphertext digest. Activation may only reference existing SEALED material of same deployment/generation/purpose. Only then product encryption can use new DEK. Crash before wrap burns reservation and wipes uncommitted DEK; retry uses new key_id/generation/nonce. Crash after material commit before activation leaves sealed orphan, never active automatically; reviewed same-case completion may activate matching material, otherwise orphan is retired and retained until reference/backup horizon then removed. No active pointer may reference absent wrapped bytes.

Custodian decrypts wrapped material only after checking current key role/purpose/status and current restore/privacy fence. Encryption additionally requires ACTIVE product generation; decrypt-only RETIRED keys may unwrap only previously SEALED authorized ciphertext; plaintext DEK is memory-only, wiped after bounded request/cache lifetime60s and immediately on revoke/fence. Wrapped keys and nonce ledger survive application restore. Restore retires product SECRET/BACKUP DEKs, but WRAP_ONLY KEK may continue wrapping fresh DEKs using external unique nonce journal. KEK cannot be promoted to product encryption. Old KEK version remains decrypt-only for retained wrapped materials after explicit static KEK rotation; new mounted KEK reference/version is a separately authorised deployment input, not automatic generation or fabricated file. Rewrap uses fresh nonce under new KEK and a new immutable material_version before pointer switch; prior versions remain for restore reference until safe retention expiry. Loss of required KEK or wrapped row closes decrypt/restore, no regeneration of prior random DEK is attempted.

```sql
CREATE TABLE wrapped_key_material (
 key_id varchar(128) NOT NULL, material_version bigint NOT NULL CHECK(material_version>0), deployment_id varchar(128) NOT NULL,
 key_generation bigint NOT NULL CHECK(key_generation>0), purpose text NOT NULL CHECK(purpose IN ('SECRET','BACKUP')),
 kek_id varchar(128) NOT NULL, kek_version bigint NOT NULL CHECK(kek_version>0), reservation_id varchar(128) NOT NULL UNIQUE,
 nonce_hex char(24) NOT NULL, wrapped_dek varchar(64) NOT NULL, aad_digest char(64) NOT NULL, ciphertext_digest char(64) NOT NULL,
 status text NOT NULL CHECK(status IN ('SEALED','RETIRED','REVOKED')), created_at timestamptz NOT NULL,
 PRIMARY KEY(key_id,material_version), UNIQUE(deployment_id,key_generation,material_version)
);
```

ExternalNonceReservation.key_role is WRAP_ONLY or PRODUCT_DEK and purpose KEY_WRAP/SECRET/BACKUP. WRAP_ONLY requires KEY_WRAP; PRODUCT_DEK requires SECRET/BACKUP and active product fence. Key generation journal registration of mounted KEK is a trusted provisioning entry with role WRAP_ONLY, not a DEK generation. Root KEK authority is validated against static signed descriptor and exact key version; it does not depend on wrapped material. Journal entry ACTIVATE_KEY carries material_version nullable only for WRAP_ONLY; product activation requires positive material_version FK WrappedKeyMaterial. All ciphertext bytes here are encrypted key material, access restricted to custodian, excluded from audit/general diagnostics/export. Dynamic ciphertext storage uses existing independent custody DB durability and retention through every wrapped-key/product-ciphertext/backup reference. This extends the operational inventory; it is a normative design, not product code.

Service KEY_WRAP authority is derived only by MOD03 from the currently approved key-creation/rewrap job and exact parent SECRET/BACKUP policy or OP case. It authorizes WRAP_ONLY use for one WrappedKeyMaterial identity, never arbitrary product encryption. Trusted descriptor root KEK registration and product DEK generations share a monotonic allocation ledger but retain distinct roles.

CustodyConnectionDescriptor also supplies dedup_hmac_key_ref and dedup_key_version for private HMAC-SHA256 idempotency. It is an independently generated32-byte mounted key, never the AES KEK/DEK or public key. The current version signs new admissions; retained earlier versions verify same-key replay for at least7d and dependent live admissions/receipts. Missing old key yields safe TEMPORARILY_UNAVAILABLE without allocating a replacement admission. HMAC never leaves protected custody metadata.

ReserveNonce output and safe error are closed operational-records definitions CustodyReserveResult/CustodyError; append/seal failures disclose no secret input or key material. CAS retry reloads current head and reauthorizes; generation/authority denial is never an automatic credential retry.

PREPARE_KEY reserves the key ID/generation permanently even if generation/wrapping later fails. Concurrent preparers serialize on custody head; crash never rolls back the external highwatermark. ACTIVATE_KEY requires this exact reservation and matching SEALED WrappedKeyMaterial, then records activation without allocating another generation. Abandoned prepared generation is retired by authenticated append and cannot be reused. The activation uniqueness index and typed custodian checks enforce one activation per reserved generation.


## CE-R1-16 selected Stage A application custody mapping

Chief selected S3 ef8e164 CE_R1_16_STAGE_A, its review and §09. Canonical Registry children CR-01.custody.intake.v1 and CR-01.custody.status.v1 share manifest2 transport; no separate AD intake endpoint. Restricted application schema stores custody_intake,sealed_credential,custody_receipt,custody_nonce_counter. Same application PG gives real local T0/T1 proof/idempotency/receipt atomicity; key journal and wrapped DEKs stay external and never participate in SQL distributed transactions. Runtime custody_connection_descriptor_ref connects external key/journal only, not BYOB payload DB.

T0: trusted SECRET_INTAKE parser bounds token, performs preliminary authority read, obtains external SEALED encrypted candidate with bot_idNULL AAD, then short local TX rechecks authority/epochs and persists encrypted PENDING_VALIDATION credential, intake, keyed semantic MAC/idempotency, admission mutation receipt and actual proof LOCAL_MUTATION binding. No SQL lock spans external custodian call. Concurrent revoke aborts local TX, leaving burned inaccessible external allocation. Only then fenced worker decrypts transiently and calls read-only getMe. Timeout is RETRYABLE_VALIDATION, no usable receipt or membership UNKNOWN. T1 after proven bot identity obtains fresh external reservation and reseals verified bot-bound AAD, then rechecks same bound proof/control/fence/epochs and atomically writes STAGED credential, VERIFIED intake and one ISSUED custody receipt. No second proof consume. Status finds original request locator without token resubmission. Stage/rotate CAS-consume receipt and current authority in same binding transaction.

CE-R1-CUSTODY-01 at5ab1c8abdded9347c9df9afc81d1693b2ea48848: intake/candidate validity<=300s from T0; receipt expiry=min(publication+300s,intake expiry). Unused/failed/revoked live candidate ciphertext is purged after the earlier terminal invalidation or candidate expiry, scan interval<=60s, batch<=256; hard expiry purge deadline<=created_at+360s. ACTIVE is excluded. A missed deadline is a reportable privacy/operations breach and never authorizes secret use. Nonsecret tombstones37d+ and encrypted backups30d remain separate; current restore/key/revocation denial prevents resurrection. External nonce/key metadata retains its own reference/backup horizon. This replaces rejected24h candidate retention.


## SEC08 release and installation trust

[RELEASE_TRUST](RELEASE_TRUST.md) and schemas/release-authorization.schema.json are normative for release authorization and installation permit; no competing signature contract here. All install and migrate invocations additionally require --release-authorization FILE --release-trust FILE. Trusted installed ReleaseSigner registry role must validate signed authorization binding canonical manifest SHA256/source commit/tree/target migration/ordered migration plan/phase0/deployment/channel/trust-registry version/expiry. InstallationIssuer permit binds exact config digest, deployment, manifest digest, authorization digest, migration target/plan/phase0 and source tree with expiry<=1h. --installation-trust may explicitly select same immutable registry file only if both roles/scopes are present; implicit trust reuse forbidden.

InstallationPermitConsumption stores release_manifest_sha256,release_authorization_sha256,migration_target,migration_plan_sha256,phase0_checksum,source_tree alongside config digest/permit authority. Replay compares every field. After consumed exact matching commit, expired permit allows read-only existing receipt only. It never authorises new migration work or resumed installation transactions after expiry; without current valid installation authority the deployment stays RESTORE_LOCKED; this stage defines no expired-permit renewal/resumption path. Missing commit or partial phase0 cannot use expired permit to write. No digest-only artifact verification replaces signed authorization.

## Stage B external PrepareCase adoption

Canonical ports are custody.prepare.admit.v1 and custody.prepare.status.v1 from S3 3bced1b1685152710aaab829ff0eb1aceaf4f396 [source-closed schema](https://github.com/Burn2288/Genezis-Platform/blob/3bced1b1685152710aaab829ff0eb1aceaf4f396/docs/d2/v2/schemas/custody-prepare-port.schema.json). These are trusted MOD03 SERVICE_POLICY ports, not new public Registry commands. PrepareCase below copies exact canonical case fields and stores exact schema-validated source_request/signed_result; no token/preimage. Binding_id, idempotency_key, control evidence and assertion refs retained within source_request immutable canonical JSON. Signed_result is exact current result case/signature/correlation; fields duplicated in columns must equal projection, enforced by repository and schema-check before every write.

```sql
CREATE TABLE custody_prepare_case (
 prepare_ref varchar(128) NOT NULL,
 version bigint NOT NULL CHECK(version>=1),
 tenant_id varchar(128) NOT NULL,
 actor_id varchar(128) NOT NULL,
 audience varchar(128) NOT NULL,
 purpose varchar(128) NOT NULL CHECK(purpose IN ('STAGE','ROTATE')),
 intent_id varchar(128) NOT NULL,
 proof_id varchar(128) NOT NULL,
 payload_mac char(64) NOT NULL,
 mac_key_version bigint NOT NULL CHECK(mac_key_version>=1),
 resource_id varchar(128) NOT NULL,
 expected_binding_version bigint NOT NULL CHECK(expected_binding_version>=1),
 expected_credential_epoch bigint NOT NULL CHECK(expected_credential_epoch>=0),
 session_epoch bigint NOT NULL CHECK(session_epoch>=1),
 binding_epoch bigint NOT NULL CHECK(binding_epoch>=1),
 privacy_epoch bigint NOT NULL CHECK(privacy_epoch>=1),
 authorization_revision bigint NOT NULL CHECK(authorization_revision>=1),
 service_policy_revision bigint NOT NULL CHECK(service_policy_revision>=1),
 candidate_intake_id varchar(128) NOT NULL,
 candidate_credential_id varchar(128) NOT NULL,
 credential_version bigint NOT NULL CHECK(credential_version=1),
 payload_id varchar(128) NOT NULL,
 reservation_ref varchar(128),
 seal_ref varchar(128),
 state varchar(128) NOT NULL CHECK(state IN ('PREPARED','RESERVED','SEALED','PUBLISHED','QUARANTINED','EXPIRED','REVOKED')),
 issued_at timestamptz NOT NULL,
 expires_at timestamptz NOT NULL,
 source_request jsonb NOT NULL, signed_result jsonb NOT NULL,
 PRIMARY KEY(prepare_ref), UNIQUE(proof_id), UNIQUE(tenant_id,actor_id,audience,purpose,intent_id), UNIQUE(candidate_intake_id), UNIQUE(candidate_credential_id), UNIQUE(payload_id)
);
```

External independent custody DB owns this table, writer MOD03 KeyCustodian through fixed prepare port. It is outside application snapshot domain and never a hidden local product table. Transaction locks subject(deployment,verified actor_id) across all tenant/audience variants and resource(tenant_id,resource_id) in canonical sorted lock order, rechecks current service assertion/control/proof/session/binding/privacy/authorization/policy, enforces10 newly admitted prepares per subject rolling60s using issued_at in(now−60s,now], and at most2 live cases per resource; replay does not increment count. Resource quota-live means an unexpired PREPARED/RESERVED/SEALED parent, or a PUBLISHED T0 parent whose possible verified continuation has not reached PUBLISHED or terminal. PUBLISHED T0 cannot allocate its first payload again, but retains the slot while getMe/T1 may still prepare; the phase does not receive a second slot. Parent expiry or phase PUBLISHED/QUARANTINED/EXPIRED/REVOKED ends allocation-live status. Quota checks+insert share SERIALIZABLE transaction and unique constraints. At boundary60s oldest excluded; advisory lock with no row is N/A persisted object. Index(actor_id,issued_at), index(tenant_id,resource_id,state,expires_at) bound scans by quota; GC retains quota evidence for60s even terminal.

Admission expiry=min(proof_expires_at,issued_at+300s). Stable IDs candidate_intake_id,candidate_credential_id,credential_version1,payload_id allocated once. payload_id is canonical opaque encoding of(candidate_credential_id,credential_version), bounded128. Same proof+intent+MAC returns exact existing candidate/reservation/seal, with fresh signed status; changed MAC or binding/context selectors under same identity is IDEMPOTENCY_CONFLICT, proof for another intent is PROOF_BOUND_TO_OTHER_OPERATION. Caller cannot increment version/payload to bypass ambiguous allocation. Unknown reserve/seal burns/quarantines existing case and needs new explicit owner intent/proof, never automatic new case.

CAS transitions(version+1) only PREPARED→RESERVED after exact external allocation; RESERVED→SEALED after exact current seal; SEALED→PUBLISHED on authoritative localT0 receipt confirmation; PREPARED/RESERVED/SEALED→QUARANTINED on uncertain reserve/seal; PREPARED/RESERVED/SEALED→EXPIRED on deadline; any nonterminal→REVOKED on current authority loss. PUBLISHED remains immutable outcome, later current authority still gates resolution; terminal QUARANTINED/EXPIRED/REVOKED never reopen. Direct PREPARED→SEALED/PUBLISHED denied. Signature refresh for unchanged case is read response, not stored state transition. IDs, proof/intent/MAC/context/payload are immutable N/A to updates; only state/version/reservation_ref/seal_ref/signed_result change by typed CAS.

Ed25519 signature verifies RFC8785 exact case plus source request context under current trusted issuer/key/version with custodian prepare scope; valid_until<=case expiry, signed_at<=now, current issuer revocation and service policy checked before ReserveNonce/Encrypt/Seal and localT0. Signature proves authenticity, not current permission. Missing signature/issuer/policy fails closed. No raw proof/token in PrepareCase. LocalT0 compares exact signed case/proof/intent/MAC/resource/epochs and binds real LOCAL_MUTATION receipt once; PUBLISHED confirmation stores original local receipt ID as durable confirmation in typed receipt evidence, never accepts client assertion.

Port errors exactly S3 enum UNAUTHENTICATED,FORBIDDEN,INVALID_REQUEST,NOT_FOUND,VERSION_CONFLICT,IDEMPOTENCY_CONFLICT,PROOF_BOUND_TO_OTHER_OPERATION,RATE_LIMITED,EXPIRED,REVOKED,TEMPORARILY_UNAVAILABLE,CUSTODY_PREPARE_QUARANTINED with correlation_id/retryable. Retryable may re-read same case; it never authorises new allocation after ambiguity. Crash before case commit returns no case; after commit replay same immutable identity. Crash after reserve/seal uncertainty quarantines case; external nonce remains burned. Restore cannot roll case/quota history back; current custody head and proof/issuer authority mandatory. Retain terminal minimal37d and all unresolved key/backup references; source JSON includes safe MAC/context only.

Chief retention ADR overrides S3 StageB stale24h ciphertext prose: authority<=300s, collector interval<=60s, physical unused ciphertext purge no later than created_at+360s, independent of37d nonsecret tombstones and30d encrypted backup. No read/retry extends300/360 boundaries. ACTIVE material is excluded from unused purge and remains revoke/rotate controlled.


### T1 verified reseal bounded continuation

S3 source custody.prepare.admit.v1 case fixes credential_version1/payload identity for T0. It does not literally declare a second PreparePhase or verified-admit port. S4 defines custody.prepare.verified.admit.v1 as required trusted continuation; S3 literal caller/schema binding is PENDING_INTEGRATION, not falsely source-closed. This is not automatic retry or a new owner intent. Request carries parent prepare_ref/expected_version, T0 local_mutation_receipt_id, verified bot_id, current signed getMe verification_attestation_ref and current SERVICE_POLICY context. Custodian verifies parent PUBLISHED and exact T0 receipt through trusted MOD03 receipt port, same proof/intent/MAC/resource/current epochs and current getMe attestation; caller cannot supply an unsigned success. One phase per(parent,VERIFIED_RESEAL), credential_id remains parent candidate, credential_version fixed2, payload_id canonical(credential_id,2). Parent T0 credential_version remains1 and immutable; case record revision increments with CAS (for example PREPARED revision1→RESERVED2→SEALED3→PUBLISHED4). Phase expiry<=parent proof/authority expiry; quotas inherited without another subject admission. A second phase or changed bot/receipt/attestation conflicts.

PreparePhase CAS follows PREPARED→RESERVED→SEALED→PUBLISHED; uncertain reserve/seal→QUARANTINED, expiry→EXPIRED, authority loss→REVOKED. Terminal no reopen/no new payload/version. Reserved nonce binds version2 payload, verified-bot AAD and phase_ref. T1 local verified publication compares phase signature/current authority and exact credential_version2, then confirms phase PUBLISHED with its receipt. Crash/replay same phase reuses exact reservation/seal; ambiguity requires new explicit owner intent/proof, never version3 automatic fallback. Legitimate T1 is distinguishable from forbidden automatic T0 fresh allocation. Port result is signed current PreparePhase using same issuer/context signature rules as parent; errors reuse exact prepare error enum.

```sql
ALTER TABLE custody_prepare_case ADD COLUMN local_receipt_ref varchar(128);
CREATE TABLE custody_prepare_phase (
 phase_ref varchar(128) PRIMARY KEY, prepare_ref varchar(128) NOT NULL REFERENCES custody_prepare_case, version bigint NOT NULL CHECK(version>0),
 kind text NOT NULL CHECK(kind='VERIFIED_RESEAL'), credential_id varchar(128) NOT NULL, credential_version bigint NOT NULL CHECK(credential_version=2),
 payload_id varchar(128) NOT NULL UNIQUE, bot_id varchar(128) NOT NULL, local_mutation_receipt_id varchar(128) NOT NULL,
 verification_attestation_ref varchar(128) NOT NULL, source_case_version bigint NOT NULL CHECK(source_case_version>0), authority_digest char(64) NOT NULL,
 state text NOT NULL CHECK(state IN ('PREPARED','RESERVED','SEALED','PUBLISHED','QUARANTINED','EXPIRED','REVOKED')),
 reservation_ref varchar(128), seal_ref varchar(128), issued_at timestamptz NOT NULL, expires_at timestamptz NOT NULL, UNIQUE(prepare_ref,kind)
);
```

Publish receipt ref is operational confirmation field, not part of S3 signed parent case projection; local_receipt_ref must be nonnull only for PUBLISHED. Signature verification excludes this storage-only ref and verifies exact canonical S3 case/context. Every receipt confirmation is checked against authoritative committed MOD03 source, never public proof.


Verified continuation typed ports: operational-records#/$defs/CustodyVerifiedPrepareRequest/Result/Error define exact request/current context, signed phase result and same S3 error enum. Request carries current S3 context plus parent reference/expected record revision/T0 mutation receipt/verified bot/attestation and service assertion reference. Context and assertion must resolve current authoritative scope/epochs/control/policy, never a client-provided principal. Phase signature covers RFC8785 phase plus request context under same trusted issuer/key/version format as parent; valid_until<=phase expiry. State guard PREPARED has null reservation/seal, RESERVED has reservation only, SEALED/PUBLISHED have both. Terminal states preserve existing refs without inventing them.

MOD03_GETME_VERIFIER emits immutable GetMeVerificationAttestation(version1) after read-only getMe proves safe bot ID for exact parent prepare_ref/credential_id/credential_version1/payload_id/external_reservation_ref/T0 local mutation receipt/current context. No token or provider URL included. The existing trusted MOD03 service assertion signer signs its exact tuple and safe bot identity; issuer key role scope is CustodyGetMeVerification, separately checked with current key version/revocation and expires_at<=parent proof expiry and issued_at+60s. Producer is immutable N/A for updates. Attestation is a verification fact only, creates no decrypt privilege or tenant/OP capability; decrypt already requires current admitted parent reservation. Phase admission resolves attestation through fixed verifier port, verifies signature/current authority and matching source receipt/bot; it cannot accept client-authored success. Immutable attestation JSON is bounded16KiB, kept within parent37d metadata retention; signature expiration prevents new use. S3 typed verifier producer/caller/schema binding remains PENDING_INTEGRATION until its literal source is updated.

Phase immutable guards: phase_ref,prepare_ref,kind,credential_id/version,payload_id,bot_id,T0 receipt,attestation ref,source_case_version,authority_digest and original issued/expiry never change. CAS increments only version/state/reservation/seal. One verified phase consumes at most one fresh nonce identity. Replayed same request returns current signed phase after visibility/current-authority check; changed immutable tuple yields IDEMPOTENCY_CONFLICT, stale expected parent revision VERSION_CONFLICT, expired/current issuer revoked EXPIRED/REVOKED, unknown scoped parent NOT_FOUND. Existing QUARANTINED phase returns CUSTODY_PREPARE_QUARANTINED; never replaces payload on retry.


Nonce-port binding is server-derived: SERVICE_POLICY.source_operation_ref resolves PrepareCase.prepare_ref for T0 SECRET_INTAKE, or PreparePhase.phase_ref for T1 VERIFIED_RESEAL. Policy fixes that port/phase, current parent and exact payload_id/key purpose; a caller cannot choose a different kind by changing a string. ReserveNonce/Encrypt/Seal re-read that exact current record and compare its reservation, payload, expiry, context and parent authority. BACKUP and KEY_WRAP resolve their separately authorized immutable job/plan identity, never an intake case. Generic SERVICE_POLICY permission does not authorize an unprepared token seal.

GetMeVerificationAttestation storage is an immutable external-custodian record, writer MOD03_GETME_VERIFIER through fixed custody.verification.record.v1 append port. It is N/A for state transitions: insert once by attestation_ref, same-key/exact canonical digest replay returns the same fact after current visibility check; changed tuple conflicts. It records an observation only and cannot authorize encryption without the separately checked parent/phase. Full body is validated against GetMeVerificationAttestation, maximum16KiB, and every signed context/value must match its scalar/lookup projection. Only verifier service may append; no UPDATE or tenant read/SQL permission. Retain37d and unresolved/reference horizon; signature expiry does not become extended use authority.

```sql
CREATE TABLE custody_verification_attestation (
 attestation_ref varchar(128) PRIMARY KEY,
 body jsonb NOT NULL CHECK(pg_column_size(body)<=16384),
 body_sha256 char(64) NOT NULL UNIQUE,
 issued_at timestamptz NOT NULL, expires_at timestamptz NOT NULL
);
```

Columns attestation_ref/issued_at/expires_at equal the identically named canonical body properties; body_sha256 is SHA256 of RFC8785 complete signed body. This physical wrapper introduces no duplicate source of field authority. Parent/phase request carries only attestation_ref; verifier port resolves the immutable body and checks current signer/expiry/context before any phase admission. SQL append completes outside provider I/O. Missing fact or current verification denies T1, never falls back to caller bot_id. S3 producer/caller integration remains explicitly pending.

Prepare signatures resolve through the installed trusted_issuer_registry_ref, never a caller key. CustodyPrepare scope permits parent/phase signatures; CustodyGetMeVerification scope permits the immutable safe verifier fact. Signature.key_version identifies the immutable installed registry revision for issuer_id/key_id; current registry must be at least that revision, retain identical key material for that ID and still authorize its scope. Archived revisions alone cannot override current revocation. This maps the source wire field without assuming an undeclared per-key field. Deployment binding comes from the signed custody connection descriptor, service policy and authoritative proof/control lookup in that deployment; foreign environment proof/case references are denied.

custody.verification.record.v1 request and exact replay result are GetMeVerificationAttestation; errors use CustodyVerifiedPrepareError. It is a fixed authenticated verifier append/readback port, not a Registry child or generic SQL/JSON writer. Its immutable nature is N/A for transition IDs; issued/expiry/signature and source tuple still validate on every append/replay/use.

PrepareCase/PreparePhase expiry ends new preparation/allocation/encryption/publication authority. It does not revoke a credential already activated by guarded binding consumption. Decrypting an existing ACTIVE credential uses current binding/credential epoch, scoped trusted service policy and independent current key/revocation/SEALED reservation checks; it cannot obtain a new nonce or replay intake authority. Expired prepare signatures are historical provenance only. No short preparation TTL silently changes ACTIVE lifetime or bypasses later explicit rotation/revoke.


External atomic writer mapping: custody.prepare.admit.v1 inserts PREPARED under case/quota locks; custody.prepare.status.v1 is read-only. ReserveNonce commits external reservation+journal/head CAS+the exact parent/phase RESERVED reference/version in one custody-DB transaction. Encrypt happens inside custodian outside SQL; successful seal commits its digest and case/phase SEALED CAS together. Uncertain encryption/seal never permits nonce re-encryption: QUARANTINED preserves burned identity. Expiry/revoke scheduler is a typed internal case-state CAS over the same records, never a new candidate or public handler. Independent custody-DB transaction does not include application T0/T1.

custody.prepare.publish.confirm.v1 is the fixed authenticated publication-confirmation writer, with closed CustodyPrepareConfirmRequest/Result and same CustodyVerifiedPrepareError. T0_PARENT verifies the authoritative committed application MutationReceipt, intake/proof LOCAL_MUTATION binding, exact case/proof/MAC/resource/payload and expected version before SEALED→PUBLISHED; publication_ref becomes parent.local_receipt_ref. T1_VERIFIED_PHASE verifies the authoritative committed custody_receipt plus VERIFIED intake and matching credential_version2/bot/payload/phase before SEALED→PUBLISHED; publication_ref becomes phase.publication_ref. It never consumes proof again. Ref alone or client success cannot confirm publication. Repeated exact confirmation reads same current result; changed receipt/tuple conflicts. No application SQL lock spans this external call. A missed acknowledgment is reconciled by rereading the committed domain outcome, not duplicate publication or fresh allocation. Current revocation gates still apply; published status records history, not renewed privilege. The S3 exact confirmation/verifier/phase caller binding is part of the explicitly pending integration above.

```sql
ALTER TABLE custody_prepare_phase ADD COLUMN publication_ref varchar(128);
```

## OP-ENTRY-V1 record boundary

[OP_STORAGE](OP_STORAGE.md) and OP_INVENTORY are the exhaustive new separate OP-auth local/external record families. Same primary PG op_private proof/execution/migration UOW is distinct from independently current external_op trust/head. Eight initial generic phase0 tables are unchanged; new OP tables are installed by signed initial migration, not silently folded into those eight or the S3 product97 entities. OpTrustAuthority signatures, not installation roles, provision external trust/head. Initial principal/factor/session comes only from the verified provider import. `op serve` keeps compatible OP schema available through product maintenance. Existing --auth-fd uses exact OpAuthFdEnvelope and private session-secret authentication, not bearer IDs alone. Tenant descriptors and configuration cannot mint OP principals.


## Current post-B custody source (supersedes Stage B open findings)

Reviewed S3 8b10f93e7a70821935ba14e14ba66d98f5b1431d. CUSTODY-RETENTION-3BCED and PREPARE-T1-INTEGRATION are CLOSED_DOCUMENTARY_ON_CURRENT_SOURCE for the exact producer/schema joins in OP_S3_DELTA. T0 prepare_ref and actual receipt confirmation are durable before getMe; full signed safe attestation is persisted before external append, verified_phase_ref before external version2 reseal. T1 confirmation binds actual custody_receipt.id; receipt_usable stays false/EXTERNAL_CONFIRMATION_PENDING until confirmed. Lost acknowledgments reuse exact persisted bodies/refs, never a new proof or version3 fallback.

Never-active candidates retain validity<=300s, scan<=60s, hard T0+360s. A formerly ACTIVE credential revoked later uses revoked_at+60s; expiry is set to revoked_at in the revoke transaction. ACTIVE ciphertext is excluded from orphan purge; tombstones37d+/backup30d/current external denial remain separate. CREATE absent-binding uses server-reserved prospective epoch1 with expected absent version1; NULL issuance proof snapshot stays genuinely inapplicable. Existing targets use locked actual epochs. Earlier3bced1b observations above are historical snapshot evidence. No runtime/provider/SQL or independent whole-product PASS is claimed.


## Independent cold recovery — OP-RECOVERY-01

Cold primary-loss authorization is COLD_RESTORE.md/COLD_RESTORE_STORAGE.md. Independent custody schema1 creates its own empty recovery control/records under trusted provisioning. It is not a ninth phase-zero primary table and is not writable by primary installation/restore roles. Product restore never rewinds control/head/pin/key/nonce/privacy authority.

## D2-RESUME-01: physical ownership and continuation

No new physical table/field is introduced by this S1 build/run revision. Existing schema_migrations/ConfigRevision/ActiveConfig/ProcessConfigApplication/ConfigAudit remain authoritative; OP proof/receipt joins use fixed owner ports in the same primary UOW. Independent custody/cold authority is outside that transaction and primary restore. A completed checksum prefix survives a later step denial; a lost reply reads the exact receipt/prefix, never reruns completed SQL. Installation receipt after expiry is read-only, not authorization to resume unfinished migration. Initial signed entitlement bytes are archived with current source provenance; current revocation/config authority takes precedence over restored projections.

Actual S4 f8db843 aligns OPERATIONAL_INVENTORY ProcessConfigApplication.mode with existing DDL/schema op-auth and includes CampaignMappingRevision. No S1 enum/table copy is created. CONFIG-NATIVE-V1 and RELEASE-SWITCH-V1 supply the previously missing native authority/receipt joins; earlier RESUME_INTERFACE_DELTA witnesses remain historical source-cut evidence. Chief is sole editor of the central DOC-P registry and package manifests.

## DOC-P03/P05 — current source input persistence (S1 disposition of saved WIP)

Authority: CHIEF_ENGINEER_UNDER_OWNER_DELEGATION; documentation only. WIP e0777cf SOURCE_INPUT_STORAGE.md is ACCEPT_WITH_CORRECTIONS into this existing contract; SOURCE_INPUT_INVENTORY.json is ACCEPT_AS_MAPPING_WITH_CORRECTIONS, not a new authority/inventory root. Existing ConfigRevision/ActiveConfig/ProcessConfigApplication/ConfigAudit are the same primary-PG records, keys and owners above. S3 current-config-source.schema.json is a common consumer view of those exact records; it cannot create duplicate tables, writers or permission. Physical operational inventory remains S4 OPERATIONAL_INVENTORY, updated by its owner from the scoped delta in own evidence. No new public function or Config authority is added.

### Immutable campaign mapping record

CampaignMappingRevision is inert operational input for accepted source attribution, not a product identity/capability/entity. Fixed MOD06.config.campaign.publish.v1 receives schemas/campaign-mapping-source.schema.json PublishRequest under existing verified initial installation/config lineage or independently approved postREADY ConfigApply. That route remains conditional on S4's exact Config auth/activation interface; a source file/row or hash supplied by a client is never that authority. Initial signer/OP semantics from old WIP are not selected here.

```sql
-- Design DDL only; existing config_revision/community tables are not duplicated.
CREATE TABLE campaign_mapping_revision (
 deployment_id varchar(128) NOT NULL,
 tenant_id varchar(128) NOT NULL,
 community_id varchar(128) NOT NULL,
 revision bigint NOT NULL CHECK(revision>=1),
 digest char(64) NOT NULL CHECK(digest ~ '^[0-9a-f]{64}$'),
 mapping jsonb NOT NULL CHECK(jsonb_typeof(mapping)='object'),
 config_version bigint NOT NULL CHECK(config_version>=1),
 created_at timestamptz NOT NULL CHECK(isfinite(created_at)),
 PRIMARY KEY(deployment_id,tenant_id,community_id,revision),
 FOREIGN KEY(tenant_id,community_id) REFERENCES community(tenant_id,id)
   DEFERRABLE INITIALLY DEFERRED,
 FOREIGN KEY(deployment_id,config_version) REFERENCES config_revision(deployment_id,version)
   DEFERRABLE INITIALLY DEFERRED,
 CHECK(mapping->>'tenant_id'=tenant_id AND mapping->>'community_id'=community_id)
);
```

Before SQL, the fixed publisher validates closed CampaignMappingBundle, size<=1MiB for both raw input and canonical UTF8 bytes, UTC effective_at, bounded typed IDs/revision, max1000routes, unique route_fingerprint (not merely unique whole route objects), absence of raw invite URL/token and canonical digest. SHA256(RFC8785(bundle)) is mapping_sha256/digest; the bundle contains no hash of its enclosing config/approval. PublishRequest.configuration_version/sha256 must resolve the exact admitted ConfigRevision.version/digest and approved materialized bytes. deployment_id comes only from that verified revision and the pinned primary deployment marker; mapping.tenant_id/community_id resolve the actual same-tenant Community. Row revision equals body revision, row tenant/community equals body IDs. Referencing an existing Community or a digest alone grants nothing. ConfigAudit binds admitted config version/digest and actual existing authority_ref; no new campaign-specific credential is introduced.

In one primary UOW serialize the candidate ConfigRevision and mapping composite key, validate references, insert inert row with DB UTC and original publication config_version. Candidate VALIDATED/PENDING_RESTART may prepublish the row, but returns no claim of current ingress usability. Existing identical key plus canonical digest AND canonical content returns original row/UNCHANGED, never rewrites created_at/config_version/mapping. Changed canonical content or digest at the same key is a conflict, even when a caller supplies a forged equal digest; resolve equality against stored verified content. A later revision is a distinct key, not UPDATE. Digest is not globally unique: deployment/tenant/community/revision identity remains explicit. Publisher compares exact same deployment through every join; cross-deployment ConfigRevision and foreign Community cannot satisfy admission. No file/network I/O occurs under SQL.

### Current-config admission and immutable replay

Mapping source is bounded configuration data, not a secret value: its purpose-specific immutable file loader shares strict URI/root/owner0600/no-symlink rules but permits at most1MiB raw bytes for this schema. The generic credential resolver retains8192-byte limit; no enlarged credential or key input is introduced. Reject duplicate keys, invalid UTF8/non-I-JSON numbers and unknown properties before canonicalization. Resolver verifies immutable ref/version and exact bundle bytes/digest outside SQL. Within the source acceptance UOW, SHARE-lock current ActiveConfig deployment/version/generation through commit. Its selected ConfigRevision must be ACTIVE, with current expected digest and materialized normalized_config; supplied stale version/digest is not upgraded silently. The actual admitting process's own ProcessConfigApplication must match deployment_id, process_instance_id, applied_version=current ActiveConfig.version, current release and READY; heartbeat must be current under the existing30s limit, and mode must support that caller (op-auth does not process product ingress). No arbitrary other READY process can stand in. Configuration activation takes conflicting exclusive/CAS lock, so the admission sees one coherent generation or retries under the current generation. Clock/restore/current authority barriers remain mandatory.

Select the bundle only through that exact current normalized_config.campaign_mapping_ref plus campaign_mapping_sha256. Both optional fields are present together or both absent. Row deployment/tenant/community/body revision and verified digest/content must match the selected bundle, effective_at<=authoritative DB now and actual trusted incoming route fingerprint. Row.config_version retains the original publishing revision; it is provenance, not a demand that every later identical-byte reuse rewrite the row or have row.config_version equal current ActiveConfig.version. A later ACTIVE config may select the same immutable bundle/row after its own independent approval. Current ActiveConfig/process/ref/digest checks still apply to that later admission. Rejected/pending config alone, retained row, stale file, old process heartbeat, wrong deployment/community or mismatching selected digest cannot activate attribution.

If no mapping is configured, or no eligible trusted observed route matches within its exact scope, campaign_id/campaign_revision remain NULL/UNKNOWN together. A configured required input that is missing, malformed, hash-mismatched or unavailable closes that source admission; never fall back to self-report or an arbitrary old row and label it observed. The single configured bundle applies only to its named tenant/Community; this contract invents no cross-tenant mapping list. On accepted new touch, existing MOD04 source writer copies campaign_id/revision as one provenance pair and preserves the independently observed route. A later config/mapping never reinterprets prior accepted touch pairs. Correction/privacy erase follow existing product writer/watermark rules, not a campaign table UPDATE.

Retain immutable mapping/config source bytes and minimal row for90d plus all linked touch/config/backup/replay/unresolved references; expiry/GC never authorizes use or reconstructs erased personal data. Privacy retention takes precedence for actual personal content; this record stores only approved opaque route IDs/fingerprints/campaign IDs, not invitation secrets or user association. Restore reconciles current config/revocations/consumer barriers and the actual new process application before source admission; restored ACTIVE labels or mapping rows alone do not reopen it.

TrustedReviewerRegistry and session-credential-key refs in common config schemas remain inputs to their existing security owners. This mapping-storage disposition does not accept old WIP reviewer/bootstrap/session key authority or supersede S4; their prior open source gaps are superseded by actual S4 f8db843 native closure below; reverse acceptance and full common fixtures remain separate.

## DOC-P01 policy storage / bootstrap transaction owner boundary

bootstrap_telegram_policy_ref plus bootstrap_telegram_policy_sha256 are required immutable STATIC inputs to the existing ConfigRevision.normalized_config/digest and ActiveConfig/process-application admission, not another Config table/controller. Exact bounded protected file, SHA256(RFC8785 closed BootstrapTelegramPolicy), current trusted provisioning/validity/deployment/origin/key/registry checks and missing-input refusal are specified in BUILD_RUN_CONFIG. Preserve independently current policy/signing authority and archive referenced source bytes under existing config/receipt/privacy/backup holds; archived hashes/receipts never override revocation. Do not republish old contexts under a new policy/version.

The five restricted bootstrap record families are S4 OP_INVENTORY.bootstrap_namespace, stored in identity_private primary PG for shared final bootstrap UOW. Exact request/result/error/caller schema and eight ports are OP_INTERNAL_PORTS.bootstrap_namespace. S1 adds no table copy or generic writer. Context/admission/provider tuple reservation and consume/replay/receipt uniqueness, fixed lock order, current signatures/issuer scopes/policy/generation/identity/privacy checks and same-primary identity/ProviderBinding/nomination/Session/receipt/audit consume follow12_AUTH_PRIVACY673a987. No network/verification under SQL locks, no external custody transaction implied. Initial nominal reviewer_id assigns one distinct eligible registry actor while stateISSUED; independent current staged-project review remains downstream. Current key/candidate/nomination context expiry bounds final receipt, replay never renews it. Raw JWT is discarded; purpose-separated hashes/receipts retain S4 expiry+7d or redacted90d+reference/backup horizons with privacy precedence.

Old WIP legacy HMAC login/EXISTING_EXPLICIT_LINK/generic receipt never produces this verified Telegram source. Exact-existing verified provider tuple is distinct from identity merge. Common product writer/source inclusion belongs S3 and needs exact integrated readback. These three source gaps are superseded by actual S4 f8db843 native interfaces/inventory, included below; reverse peer readback remains separate from source existence.

## DOC-P04 — exact ordinary readiness from S4 673a987

One predicate applies to product startup/worker, OP entry, ordinary bootstrap and OP_CASE readers. First require independently current OpAnchorPin/OpAuthorityHead/RecoveryControl, matching valid policy/profile/current auth_generation, safe clock, existing verified installation/config/release/schema/current key/privacy/audit prerequisites and no unresolved restore/migration barrier. Missing current authority or state!=NORMAL denies; NORMAL alone is insufficient.

- Genesis: NORMAL AND fence=0 AND case_id=NULL AND lease_id=NULL, with consistent never-restored history. No RecoveryReadyAck exists or is required. Any fence0 with nonnull case/lease or contradictory history is invalid, not fallback genesis.
- Post-cold: NORMAL AND fence>=1 AND retained COMPLETED case/exact restored target, current-generation signed RecoveryReadyAck/exact final receipt+fence and current privacy/consumer/key/UNKNOWN/OP-invalidation evidence. Missing/wrong/stale evidence denies. RESTORE_LOCKED/REOPEN_PENDING deny even with an old ACK. Head/control generation mirrors update together in custody or readiness closes. Policy update/product snapshot cannot reset fence/history into genesis.

Cold reconciliation also terminalizes restored unconsumed bootstrap context/admission/provider receipt generations and preserves consumed source bindings. A restored nonce/receipt cannot issue another Session; a cold receipt grants no ordinary OP_CASE diagnostic access. Cold proof/lease/ticket/marker/readback semantics remain S4-owned; product DB and external authority commits are separate. RPO24h/backup30d/RTO4 accumulated Mon–Fri07–15UTC hours and effects=false launch boundary remain unchanged.

## Actual S4 native receipt and host ownership — f8db843

S4 OP_STORAGE native receipt DDL/OP_INVENTORY.native_config_namespace are authoritative for op_private.config_native_receipt and op_private.release_switch, not new Config contents/authority. ConfigNativeReceipt immutable PK id, unique deployment/actor/request and actual deferred unique OpMutationReceipt FK; actual same-deployment ConfigAudit and ConfigRevision tuple resolved before commit. ReleaseSwitchRecord PK(deployment,request), one live PREPARED/UNKNOWN deployment+host reservation, immutable source request/actor/case/JIT/auth-generation/expected host generation/deadline and actual prepare receipt. Fixed evidence reconciliation only allows PREPARED→CONFIRMED/NOT_SWITCHED/UNKNOWN and UNKNOWN→CONFIRMED/NOT_SWITCHED. Terminal states cannot regain execution authority; a spent prepare proof is not reset if no host effect happened.

HostReleasePointer/HostSwitchJournal are independently current fixed host durable files, not SQL rows or candidate artifact payload. Single atomic pointer+generation replace, exclusive single writer, fsynced immutable journal-before-switch and exact host/deployment/request/old/new/prepare/hash/deadline checks follow RELEASE_TRUST. Host journal/pointer and SQL prepare/confirmation are different commits; UNKNOWN retains reservation and product stop. Evidence-only SQL confirmation can acknowledge a proven old effect after expiry, not perform a new switch. SQL restore cannot reset host generation/authority or restart PREPARED work.90d minimum plus unresolved/reference/backup retention holds; no bearer/full config in receipts/journal.

Native ports use additive exact table/column/unique/FK/record-schema gate on the accepted signed migrations with existing op_auth_schema_version1, as OP_S3_DELTA specifies. Original login/ConfigMigrate remain under original gates to install those migrations; no Phase0 change, seed OP role, version bump or implicit startup DDL. ConfigMigrateFdEnvelope remains the original arm of the disjoint FD union. Source input/campaign table/current config guards above remain unchanged. Reverse S4 readback uses actual S1 native/build delivery; overall packaging/independent acceptance remain chief/auditor responsibilities.

## S4 reverse readback clarification — shared host lock

Host STATUS/confirmation and EXECUTE share the SAME exclusive host-switch lock. While holding it, EXECUTE rereads actual PREPARED state/current authorization before journal/replace; STATUS reads journal/pointer and commits its evidence-only SQL terminal/UNKNOWN update before releasing it. A terminal NOT_SWITCHED row is never executable by a delayed controller. Host lock may span the bounded SQL evidence update, but no SQL transaction/row lock spans host file I/O. Failure to acquire lock/complete current source or status commit yields UNKNOWN and retains reservation; it cannot permit a second writer. This serializes absent-effect conclusion with possible late execution rather than relying on an unlocked pointer observation.
