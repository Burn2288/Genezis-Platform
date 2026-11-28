# BYOB custody storage mapping

Design DDL for the three closed records in custody-records.schema.json. S3 integration is required before these ports are admitted by Registry. No migration or product code is delivered. Domain and custody databases are distinct transaction boundaries; cross-store references below are verified through typed ports, never a cross-database SQL FK. Field regex, UTC, decoded-byte and state-dependent checks additionally follow the schemas and BYOB_CUSTODY protocol.

## CustodyIntakeAdmission

Store: domain DB, fixed owner coordinator in BYOB_INVENTORY; authorization MOD02

```sql
CREATE TABLE custody_intake_admission (
 id text NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id)<=128),
 version bigint NOT NULL CHECK(version>=1),
 tenant_id text NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id)<=128),
 resource_id text NOT NULL CHECK(resource_id IS NULL OR length(resource_id)<=128),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 actor_id text NOT NULL CHECK(actor_id IS NULL OR length(actor_id)<=128),
 audience text NOT NULL CHECK(audience IS NULL OR length(audience)<=128),
 purpose text NOT NULL CHECK(purpose IN ('STAGE','ROTATE')),
 target_binding_id text CHECK(target_binding_id IS NULL OR length(target_binding_id)<=128),
 target_version bigint NOT NULL CHECK(target_version>=1),
 intent_id text NOT NULL CHECK(intent_id IS NULL OR length(intent_id)<=128),
 keyed_mac text NOT NULL,
 idempotency_key_digest text NOT NULL,
 mutation_receipt_id text NOT NULL CHECK(mutation_receipt_id IS NULL OR length(mutation_receipt_id)<=128),
 verification_attempt_id text NOT NULL CHECK(verification_attempt_id IS NULL OR length(verification_attempt_id)<=128),
 state text NOT NULL CHECK(state IN ('VERIFYING','FAILED','SEALED','EXPIRED','REVOKED')),
 expires_at timestamptz NOT NULL,
 receipt_id text CHECK(receipt_id IS NULL OR length(receipt_id)<=128),
 safe_reason text CHECK(safe_reason IN ('CREDENTIAL_UNVERIFIED','VERIFICATION_PENDING','AUTHORITY_REVOKED','EXPIRED','SEALED','PROCESS_LOST')),
 gc_claim_id text CHECK(gc_claim_id IS NULL OR length(gc_claim_id)<=128),
 dedup_key_version bigint NOT NULL CHECK(dedup_key_version>=1)
 );
```

## CustodyObject

Store: independent custody DB, MOD03 writer only

```sql
CREATE TABLE custody_object (
 id text NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id)<=128),
 version bigint NOT NULL CHECK(version>=1),
 tenant_id text NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id)<=128),
 resource_id text NOT NULL CHECK(resource_id IS NULL OR length(resource_id)<=128),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 purpose text NOT NULL CHECK(purpose IN ('STAGE','ROTATE')),
 target_binding_id text CHECK(target_binding_id IS NULL OR length(target_binding_id)<=128),
 bot_id text NOT NULL CHECK(bot_id IS NULL OR length(bot_id)<=128),
 generation bigint NOT NULL CHECK(generation>=1),
 state text NOT NULL CHECK(state IN ('STAGED','ACTIVE','REVOKED','EXPIRED','DESTROYED')),
 expires_at timestamptz,
 revoked_at timestamptz,
 issuer_epoch bigint NOT NULL CHECK(issuer_epoch>=1),
 keyed_mac text NOT NULL,
 ciphertext text NOT NULL CHECK(ciphertext IS NULL OR length(ciphertext)<=43692),
 wrapped_key text NOT NULL CHECK(wrapped_key IS NULL OR length(wrapped_key)<=5464),
 nonce text NOT NULL CHECK(nonce IS NULL OR length(nonce)<=32),
 codec_version bigint NOT NULL CHECK(codec_version>=1),
 key_version bigint NOT NULL CHECK(key_version>=1),
 admission_id text NOT NULL CHECK(admission_id IS NULL OR length(admission_id)<=128),
 receipt_id text CHECK(receipt_id IS NULL OR length(receipt_id)<=128),
 lease_owner text CHECK(lease_owner IS NULL OR length(lease_owner)<=128),
 lease_until timestamptz,
 fencing_token bigint NOT NULL CHECK(fencing_token>=1),
 dedup_key_version bigint NOT NULL CHECK(dedup_key_version>=1)
 );
```

## CustodyReceipt

Store: domain DB, fixed owner coordinator in BYOB_INVENTORY; authorization MOD02

```sql
CREATE TABLE custody_receipt (
 id text NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id)<=128),
 version bigint NOT NULL CHECK(version>=1),
 tenant_id text NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id)<=128),
 resource_id text NOT NULL CHECK(resource_id IS NULL OR length(resource_id)<=128),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 admission_id text NOT NULL CHECK(admission_id IS NULL OR length(admission_id)<=128),
 custody_object_id text NOT NULL CHECK(custody_object_id IS NULL OR length(custody_object_id)<=128),
 purpose text NOT NULL CHECK(purpose IN ('STAGE','ROTATE')),
 target_binding_id text CHECK(target_binding_id IS NULL OR length(target_binding_id)<=128),
 target_version bigint NOT NULL CHECK(target_version>=1),
 issuer_subject_id text NOT NULL CHECK(issuer_subject_id IS NULL OR length(issuer_subject_id)<=128),
 issuer_epoch bigint NOT NULL CHECK(issuer_epoch>=1),
 expires_at timestamptz NOT NULL,
 state text NOT NULL CHECK(state IN ('ISSUED','CONSUMED','EXPIRED','REVOKED')),
 consumed_binding_id text CHECK(consumed_binding_id IS NULL OR length(consumed_binding_id)<=128),
 consumed_at timestamptz,
 object_generation bigint NOT NULL CHECK(object_generation>=1),
 ciphertext_digest text NOT NULL
 );
```

## Constraints and write boundaries

```sql
CREATE UNIQUE INDEX intake_semantic_key ON custody_intake_admission(tenant_id,actor_id,intent_id,idempotency_key_digest);
CREATE UNIQUE INDEX custody_receipt_object ON custody_receipt(custody_object_id);
CREATE UNIQUE INDEX custody_receipt_admission ON custody_receipt(admission_id);
ALTER TABLE custody_receipt ADD FOREIGN KEY(admission_id) REFERENCES custody_intake_admission(id);
CREATE UNIQUE INDEX custody_object_admission ON custody_object(admission_id);
```

CustodyObject nonce/key reservation is owned by the external journal, not a second independent allocator. Domain receipt freezes object_generation and ciphertext_digest; resolver checks both against the sealed object and current journal. Its object reference has no cross-DB FK. Admission/receipt writes share the domain transaction and proof MutationReceipt binding; object writes use the independent custody transaction and its lease fence. The domain admission lock and terminal GC claim serialize finish versus orphan destruction exactly as BYOB_CUSTODY specifies. No generic SQL endpoint exists.

SQL grants deny SELECT of ciphertext, wrapped_key, nonce and keyed_mac to tenant/domain read roles. Only private MOD03 custody ports can resolve/decrypt; domain records hold safe opaque references and protected MAC metadata. Inventory and schemas specify every field, bounded type, writer and key. S3 must integrate these names or publish an explicit exact mapping, then rerun schema/transaction vectors. Runtime/live NOT_RUN.
