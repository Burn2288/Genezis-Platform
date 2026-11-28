# Operational persistence and phase-zero installation

Normative documentary specification, owner Operations controller. Closed inventory of9 application operational tables,3 external custody tables and3 signed/snapshot external record types for build/config/installation/AEAD bookkeeping only; product aggregates remain S3-owned. All IDs opaque strings1…128, versions positive integers, times UTC. JSON records use [operational records schema](schemas/operational-records.schema.json). SQL below is design DDL, not executable migration delivery.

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
| NonceAllocation | (key_id,nonce_hex) PK; EncryptionCoordinator | Immutable allocation before encryption; payload_id unique per key, status ALLOCATED/SEALED/ABANDONED. Never GC while key or decryptable ciphertext exists; retain through backup horizon. |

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
 config_digest char(64) NOT NULL, issuer_id varchar(128) NOT NULL, key_id varchar(128) NOT NULL,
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
 applied_version bigint NOT NULL, mode text NOT NULL CHECK(mode IN ('ingress','worker','all')),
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
CREATE TABLE nonce_allocation (
 key_id varchar(128) NOT NULL REFERENCES crypto_key_generation, nonce_hex char(24) NOT NULL,
 payload_id varchar(128) NOT NULL, status text NOT NULL CHECK(status IN ('ALLOCATED','SEALED','ABANDONED')),
 created_at timestamptz NOT NULL, ciphertext_digest char(64), PRIMARY KEY(key_id,nonce_hex), UNIQUE(key_id,payload_id)
);
```

Strings in SQL must satisfy schema min/max and hex constraints at repository boundary. normalized_config is exactly schema-validated materialized deployment config, contains refs only, and is integrity protected by digest; no arbitrary extensions. Parent uniqueness/CAS is authoritative. Index config_revision(deployment_id,status), process_config_application(deployment_id,heartbeat_at), nonce_allocation(key_id,status) support bounded scans. Config ledger snapshot and authoritative config/crypto revocation journal are backup dependencies.

## Blank-DB phase zero and installation protocol

Phase0Installer is a separate executable mode in the same binary; no ingress, worker, Registry or MOD02 startup occurs. `genezis-core config install --config FILE --release MANIFEST --installation-permit-fd N --installation-trust ABS_FILE --installer-db-ref file:///installer_db?version=1 --db-source-descriptor ABS_FILE` parses schema/defaults, verifies release and externally mounted installation issuer registry supplied by --installation-trust ABS_FILE (mode0600 root/installer owner, no symlink), independent of config trust-registry resolution, verifies Ed25519 permit signature/digest/deployment/expiry before any write. It resolves DB ref with the strict file resolver. It acquires advisory lock keyed deployment+phase0. An empty DB schema0 receives only the nine phase0 operational tables above including schema_migrations metadata in one DB transaction, with manifest phase0_checksum. phase0_checksum hashes migrations/phase0.sql artifact bytes, whose SQL contains no own checksum. Release manifest holds the digest; installer inserts it as BootstrapMetadata parameter. Phase0 SQL checksum is a required real release artifact digest; unknown tables/nonempty DB without recognized metadata are RESTORE_LOCKED. This phase does not need ActiveConfig or tenant authorization.

Then under same exclusive installation lock, transaction inserts consumed permit, ConfigRevision1 ACTIVE with expected_parent0 and installation receipt, ActiveConfig1/generation1, ConfigAudit INSTALL and BootstrapMetadata INSTALLED. If permit invalid, no phase0 write occurs. Crash before phase0 commit leaves schema0; retry same valid permit starts again. Crash after phase0 commit but before install TX leaves PHASE0_READY; retry re-verifies signature/expiry and checksum, then installs. Crash during install TX rolls back all its records. Crash after install commit returns same receipt for same permit+digest even after permit expiry, after signature verification; it cannot grant new config. Same permit with other digest, other permit with existing ActiveConfig or partially edited metadata closes with RESTORE_LOCKED, exit78. Repair requires separate installation authority review; controller cannot invent missing consumed marker.

`genezis-core migrate plan|apply|status --config FILE --release MANIFEST --installation-permit-fd N --installation-trust ABS_FILE --installer-db-ref file:///installer_db?version=1 --db-source-descriptor ABS_FILE` is allowed only in INSTALLED/MIGRATING phase, using the already consumed matching installation receipt and digest; this reference authorises only completion of the specified migration target. It does not consume new tenant proof. apply obtains migration lock, sets MIGRATING, applies ordered transactional migrations with checksums and per-migration commit. On crash, completed migration rows persist, interrupted SQL transaction rolls back. Retry verifies all checksums and resumes next sequence. Drift/unknown partial SQL becomes RESTORE_LOCKED. Final TX sets READY. After READY, migration commands require --auth-fd with ConfigMigrate OP capability/JIT/proof and migration plan digest approval; installation permit cannot authorise upgrades.

Complete future order: build+verify release → config install → migrate plan/apply/status → serve all synthetic → probes. serve before READY returns NOT_READY and never opens product routes. Initial MOD02 first-owner enrollment is subsequent product bootstrap and grants no automatic authority from installation. During READY startup controller reads ActiveConfig then validates MOD02 auth roots; trusted installation authority is never an OP session. Config propose/apply/status are unavailable until READY; installation receipt/status is a separate offline redacted report, not controller bypass.

## Controller command table and durable application

| Command | Required CLI and auth | Exact effect |
| --- | --- | --- |
| config propose | --config NEXT --expected-version N --case CASE --auth-fd N | ConfigRead+ConfigPropose case-bound OP JIT; verify current visibility and file, returns digest/changed keys, no revision persisted. |
| config apply | same plus --release MANIFEST | ConfigApply, fresh proof and independent approval where required, bound config digest/parent; full TX writes revision N+1 and audit, consumes local-only proof receipt, CAS active pointer for hot-only changes. Static changes create PENDING_RESTART, pointer remains N. |
| config status | --config CURRENT --auth-fd N | ConfigRead+case-bound JIT; only redacted version/digest/readiness and pending revision. No write or proof consumption. |

No command silently omits auth-fd. Config apply retries same request_id/digest return receipt under current visibility; changed payload is IDEMPOTENCY_CONFLICT. Pending static revision reserves versionN+1 under deployment lock; another apply conflicts until activation/rejection. Restart loader selects pending revision only with matching file+digest/release and verifies dependencies before activation TX CAS N→N+1. Failed readiness leaves pending revision and old pointer; application remains NOT_READY until restart with old active config or successful activation. Each process writes applied_version only after complete snapshot swap. Controller compares live registered process versions before declaring convergence; missing heartbeat>30s means process NOT_READY, not successful rollout.

## Guarded AES-GCM nonce allocation

Random96 is a candidate, never a uniqueness proof. For every encryption, coordinator selects ACTIVE key generation, creates random96 candidate and attempts unique INSERT(key_id,nonce_hex,payload_id) ALLOCATED in durable transaction before encryption. Collision retries at most8 candidates; exhaustion fails CRYPTO_NONCE_ALLOCATION_FAILED with no ciphertext. Same payload retry reads own existing allocation and sealed digest; an ALLOCATED record after crash is ABANDONED and a new payload_id/allocation is used, never re-encrypted under uncertain prior nonce. Encryption outside SQL produces ciphertext with authenticated purpose/deployment/key generation/payload ID. Seal TX stores digest/status; publish pointer only after SEALED. Crash after ciphertext but before seal leaves unpublished orphan for deletion, allocation remains burned. A payload update always has a new payload_id.

Product DEKs are generated by KeyCustodian and persisted as WrappedKeyMaterial in the independent custody DB; CryptoKeyGeneration uses the internal immutable custody-key locator. Only WRAP_ONLY root KEKs use mounted versioned secret refs. Custodian records generation before use; key bytes excluded from operational DB. Restore begins RESTORE_LOCKED, compares key generation/revocation and nonce ledger to authoritative external custody journal. Old active key is retired after restore; new DEK generation required before encryption, preventing rolled-back nonce allocation from reuse. Read/decrypt old SEALED ciphertext may use retained decrypt-only retired key under scope. Missing custody journal keeps encryption closed. No GC of nonce records while that key can encrypt; key retirement+maximum ciphertext/backup expiry permits documented GC. This protocol enforces uniqueness with durable constraints and restore rotation, rather than probabilistic claims.


Installer authority and locks are operational controls: installation DB role may create only the listed phase0 metadata and specified product migration schemas, is provided by separate mounted installer DB reference, and is disabled after READY. Runtime DB role cannot CREATE/ALTER, insert installation consumption or edit migration metadata. Role names and grants are installation inputs checked against declared permissions. Advisory install/migration locks are transaction/session locks with no persisted row, keyed by SHA256(deployment_id || lane) first63bits; lock lifetime ends on session loss. BootstrapMetadata state and immutable checksums provide durable recovery authority. This is explicit N/A for a lock row. Config controller cannot impersonate installer; KeyCustodian alone changes key status.

## Exact installer and maintenance credential inputs

The complete install invocation is `genezis-core config install --config FILE --release MANIFEST --installation-permit-fd N --installation-trust ABS_FILE --installer-db-ref file:///installer_db?version=1 --db-source-descriptor ABS_FILE`. Initial `migrate plan|apply|status` uses all these flags, including --installer-db-ref and --db-source-descriptor. After READY, invocation is `genezis-core migrate plan|apply|status --config FILE --release MANIFEST --auth-fd N --maintenance-db-ref file:///maintenance_db?version=2 --db-source-descriptor ABS_FILE`; initial installation uses --installer-db-ref, and post-READY uses --maintenance-db-ref; the two flags are mutually exclusive and descriptor.kind must match INSTALLER/MAINTENANCE. Ref is opaque locator only, never DSN/password/key bytes in argv. CLI ref is outside the unchanged materialized runtime config digest and cannot replace database_ref for serve.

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

Initial provisioning creates genesis ACTIVATE_KEY sequence1, previous_hash64zero, head version1, store_generation1, max_key_generation1 in one trusted custody installation transaction. This does not put actual DEK bytes in journal. NonceAllocation remains per-key application ledger, but after application restore old keys become decrypt-only before any encryption. Restore controller reads current independently durable custody head H and records observed sequence/hash/store_generation in restore evidence. It CAS-appends RESTORE_FENCE with store_generation H+1, retiring every PRODUCT_DEK generation <=H.max_key_generation; WRAP_ONLY roots retain only their independently authorized key-wrapping role, then creates new DEK via ACTIVATE_KEY generation H.max_key_generation+1. It verifies head inclusion and application restore barrier binds this exact external head before encrypt/serve. Concurrent fence or key activation invalidates stale CAS; re-read and repeat with stricter retirement. App snapshot's old custody sequence is evidence only, never authority to roll head backward. Missing/wrong deployment/signature/hash chain or custody head below previously sealed external checkpoint keeps RESTORE_LOCKED. Application restore cannot restore custody DB. Custody DB disaster requires independently retained signed checkpoint and complete newer journal recovery; missing tail means crypto remains closed until a new reviewed key domain with all prior generations permanently decrypt-only, never guessing last nonce state.

Bounded storage: max100000 entries per deployment segment, max16KiB decoded entry, max4096 live key generations. Reaching bound blocks new writes with CUSTODY_CAPACITY until authenticated checkpoint/compaction. CHECKPOINT seals head, retired-generation floor and referenced key inventory into signed immutable snapshot on separately retained custody volume. Segments may archive after snapshot verification, but no journal/key metadata deletion while any ciphertext, unresolved operation or retained backup refers to its generation. Minimum retention is backup30d+7d and any unresolved reference, whichever longer. Checkpoint and current head must survive application restore and use separate daily custody backup; restore barrier requires current authoritative primary, not merely yesterday's custody snapshot. Full recovery time may exceed target and is reported as breach rather than bypass. These are external storage/permissions/durability requirements with concrete failure outcome.

Operational writer mapping to existing modules: ConfigRevision/ActiveConfig MOD01; BootstrapMetadata/InstallationPermitConsumption/SchemaMigration/ProcessConfigApplication and installation/migration coordination MOD06; ConfigAudit MOD07; CryptoKeyGeneration/custody journal MOD03 with MOD06 allocation requests. Authorization remains MOD02. These are adapters/coordinators inside existing modules, not a new logical module. BYOB dynamic encrypted custody uses CUSTODY-LEDGER-1 SECRET generations; staged ciphertext TTL300s and intake receipt TTL300s, active records until rotate/disconnect, expiry cleanup and30d encrypted backup obey current revocation/store-generation restore fence. No plaintext token in SQL/audit/export/plain backup.

CustodyCheckpoint uses strict operational schema fields, mounted under independent custody_snapshot_root/deployment_id/checkpoint_id.json, mode0600 custodian owner, write temporary→fsync file→atomic rename→fsync directory. Snapshot and CHECKPOINT append both must be verified before segment archival. record_type participates in JCS signed payload; signature alone excluded from signing bytes. DB source descriptors and journal/checkpoints reject decoded Ed25519 signatures not64bytes and duplicate JSON keys. Custody DB resource capacity bound is100000 entries/segment and max4096 referenced keys/checkpoint; no arbitrary metadata.

### External allocation authority and stale-worker fence

CUSTODY-LEDGER-1 additionally owns ExternalNonceReservation in the independent custody DB. This supersedes any interpretation that restored application NonceAllocation alone authorises encryption: application row is a projection/receipt only. Every encrypt request calls custodian ReserveNonce with deployment_id,key_id,key_generation,store_generation,payload_id,expected_head_version,nonce96 candidate,case authority reference. Custodian checks active generation and current store fence, locks head, inserts unique(key_id,nonce_hex) and unique(key_id,payload_id), increments head version and allocation_sequence, and appends NONCE_RESERVED entry in the same durable transaction before returning reservation_id and signed receipt. Generation retirement or RESTORE_FENCE invalidates outstanding unsealed reservations atomically; stale worker cannot obtain encryption because custodian alone holds DEK and performs AEAD after rechecking current reservation/generation/fence. No DEK bytes are released to worker. Retire can race only with already performed encrypt; its ciphertext still requires seal under current reservation/fence or remains inaccessible orphan. New store cannot reuse old key for encryption. Custodian receipt grants encryption bookkeeping only and is never an OP/JIT/tenant capability.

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
