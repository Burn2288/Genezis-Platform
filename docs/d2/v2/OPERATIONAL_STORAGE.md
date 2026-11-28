# Operational persistence and phase-zero installation

Normative documentary specification, owner Operations controller. Closed inventory for build/config/installation/AEAD bookkeeping only; product aggregates remain S3-owned. All IDs opaque strings1…128, versions positive integers, times UTC. JSON records use [operational records schema](schemas/operational-records.schema.json). SQL below is design DDL, not executable migration delivery.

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
 key_id varchar(128) PRIMARY KEY, deployment_id varchar(128) NOT NULL, generation bigint NOT NULL CHECK(generation>0),
 purpose text NOT NULL CHECK(purpose IN ('SECRET','BACKUP')), secret_ref varchar(256) NOT NULL,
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

Phase0Installer is a separate executable mode in the same binary; no ingress, worker, Registry or MOD02 startup occurs. `genezis-core config install --config FILE --release MANIFEST --installation-permit-fd N --installation-trust ABS_FILE` parses schema/defaults, verifies release and externally mounted installation issuer registry supplied by --installation-trust ABS_FILE (mode0600 root/installer owner, no symlink), independent of config trust-registry resolution, verifies Ed25519 permit signature/digest/deployment/expiry before any write. It resolves DB ref with the strict file resolver. It acquires advisory lock keyed deployment+phase0. An empty DB schema0 receives only the nine phase0 operational tables above including schema_migrations metadata in one DB transaction, with manifest phase0_checksum. phase0_checksum hashes migrations/phase0.sql artifact bytes, whose SQL contains no own checksum. Release manifest holds the digest; installer inserts it as BootstrapMetadata parameter. Phase0 SQL checksum is a required real release artifact digest; unknown tables/nonempty DB without recognized metadata are RESTORE_LOCKED. This phase does not need ActiveConfig or tenant authorization.

Then under same exclusive installation lock, transaction inserts consumed permit, ConfigRevision1 ACTIVE with expected_parent0 and installation receipt, ActiveConfig1/generation1, ConfigAudit INSTALL and BootstrapMetadata INSTALLED. If permit invalid, no phase0 write occurs. Crash before phase0 commit leaves schema0; retry same valid permit starts again. Crash after phase0 commit but before install TX leaves PHASE0_READY; retry re-verifies signature/expiry and checksum, then installs. Crash during install TX rolls back all its records. Crash after install commit returns same receipt for same permit+digest even after permit expiry, after signature verification; it cannot grant new config. Same permit with other digest, other permit with existing ActiveConfig or partially edited metadata closes with RESTORE_LOCKED, exit78. Repair requires separate installation authority review; controller cannot invent missing consumed marker.

`genezis-core migrate plan|apply|status --config FILE --release MANIFEST --installation-permit-fd N` is allowed only in INSTALLED/MIGRATING phase, using the already consumed matching installation receipt and digest; this reference authorises only completion of the specified migration target. It does not consume new tenant proof. apply obtains migration lock, sets MIGRATING, applies ordered transactional migrations with checksums and per-migration commit. On crash, completed migration rows persist, interrupted SQL transaction rolls back. Retry verifies all checksums and resumes next sequence. Drift/unknown partial SQL becomes RESTORE_LOCKED. Final TX sets READY. After READY, migration commands require --auth-fd with ConfigMigrate OP capability/JIT/proof and migration plan digest approval; installation permit cannot authorise upgrades.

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

DEKs are generated by KeyCustodian, stored only behind immutable versioned secret refs. Custodian records generation before use; key bytes excluded from operational DB. Restore begins RESTORE_LOCKED, compares key generation/revocation and nonce ledger to authoritative external custody journal. Old active key is retired after restore; new DEK generation required before encryption, preventing rolled-back nonce allocation from reuse. Read/decrypt old SEALED ciphertext may use retained decrypt-only retired key under scope. Missing custody journal keeps encryption closed. No GC of nonce records while that key can encrypt; key retirement+maximum ciphertext/backup expiry permits documented GC. This protocol enforces uniqueness with durable constraints and restore rotation, rather than probabilistic claims.


Installer authority and locks are operational controls: installation DB role may create only the listed phase0 metadata and specified product migration schemas, is provided by separate mounted installer DB reference, and is disabled after READY. Runtime DB role cannot CREATE/ALTER, insert installation consumption or edit migration metadata. Role names and grants are installation inputs checked against declared permissions. Advisory install/migration locks are transaction/session locks with no persisted row, keyed by SHA256(deployment_id || lane) first63bits; lock lifetime ends on session loss. BootstrapMetadata state and immutable checksums provide durable recovery authority. This is explicit N/A for a lock row. Config controller cannot impersonate installer; KeyCustodian alone changes key status.
