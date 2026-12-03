-- Isolated DEV08 fixture projection, NOT a production migration or authority.
-- D2 09_DATA:529,639,1000,2241; 10_DELIVERY_STATES:7-21.
-- Operator creates in disposable TLS PG16.8 only. Runtime never owns this schema.
CREATE SCHEMA dev08_fixture;
CREATE DOMAIN dev08_fixture.opaque_id AS text CHECK(length(VALUE) BETWEEN 1 AND 128);

CREATE TABLE dev08_fixture.authority_fact (
 id dev08_fixture.opaque_id PRIMARY KEY,
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL CHECK(isfinite(created_at)),
 updated_at timestamptz NOT NULL CHECK(isfinite(updated_at)),
 scope_kind text NOT NULL CHECK(scope_kind IN ('TENANT','GLOBAL_OWNER')),
 tenant_id dev08_fixture.opaque_id, global_owner_id dev08_fixture.opaque_id,
 scope_id text GENERATED ALWAYS AS (COALESCE(tenant_id::text,global_owner_id::text)) STORED,
 CHECK ((scope_kind='TENANT' AND tenant_id IS NOT NULL AND global_owner_id IS NULL)
 OR (scope_kind='GLOBAL_OWNER' AND tenant_id IS NULL AND global_owner_id IS NOT NULL)),
 actor_id dev08_fixture.opaque_id NOT NULL, command_id text NOT NULL CHECK(command_id<>''), contract_version bigint NOT NULL CHECK(contract_version>0), epoch bigint NOT NULL CHECK(epoch>0), allowed boolean NOT NULL, expires_at timestamptz NOT NULL CHECK(isfinite(expires_at))
);

CREATE TABLE dev08_fixture.privacy_fact (
 id dev08_fixture.opaque_id PRIMARY KEY,
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL CHECK(isfinite(created_at)),
 updated_at timestamptz NOT NULL CHECK(isfinite(updated_at)),
 scope_kind text NOT NULL CHECK(scope_kind IN ('TENANT','GLOBAL_OWNER')),
 tenant_id dev08_fixture.opaque_id, global_owner_id dev08_fixture.opaque_id,
 scope_id text GENERATED ALWAYS AS (COALESCE(tenant_id::text,global_owner_id::text)) STORED,
 CHECK ((scope_kind='TENANT' AND tenant_id IS NOT NULL AND global_owner_id IS NULL)
 OR (scope_kind='GLOBAL_OWNER' AND tenant_id IS NULL AND global_owner_id IS NOT NULL)),
 actor_id dev08_fixture.opaque_id NOT NULL, target_key text, revoked boolean NOT NULL, deleted boolean NOT NULL, epoch bigint NOT NULL CHECK(epoch>0), CHECK(target_key IS NULL OR target_key<>'')
);

CREATE TABLE dev08_fixture.aggregate (
 id dev08_fixture.opaque_id PRIMARY KEY,
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL CHECK(isfinite(created_at)),
 updated_at timestamptz NOT NULL CHECK(isfinite(updated_at)),
 scope_kind text NOT NULL CHECK(scope_kind IN ('TENANT','GLOBAL_OWNER')),
 tenant_id dev08_fixture.opaque_id, global_owner_id dev08_fixture.opaque_id,
 scope_id text GENERATED ALWAYS AS (COALESCE(tenant_id::text,global_owner_id::text)) STORED,
 CHECK ((scope_kind='TENANT' AND tenant_id IS NOT NULL AND global_owner_id IS NULL)
 OR (scope_kind='GLOBAL_OWNER' AND tenant_id IS NULL AND global_owner_id IS NOT NULL)),
 owner_actor_id dev08_fixture.opaque_id NOT NULL, value bigint NOT NULL, UNIQUE(scope_kind,scope_id,id)
);

CREATE TABLE dev08_fixture.mutation_receipt (
 id dev08_fixture.opaque_id PRIMARY KEY,
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL CHECK(isfinite(created_at)),
 updated_at timestamptz NOT NULL CHECK(isfinite(updated_at)),
 scope_kind text NOT NULL CHECK(scope_kind IN ('TENANT','GLOBAL_OWNER')),
 tenant_id dev08_fixture.opaque_id, global_owner_id dev08_fixture.opaque_id,
 scope_id text GENERATED ALWAYS AS (COALESCE(tenant_id::text,global_owner_id::text)) STORED,
 CHECK ((scope_kind='TENANT' AND tenant_id IS NOT NULL AND global_owner_id IS NULL)
 OR (scope_kind='GLOBAL_OWNER' AND tenant_id IS NULL AND global_owner_id IS NOT NULL)),
 actor_id dev08_fixture.opaque_id NOT NULL, command_id text NOT NULL, intent_id dev08_fixture.opaque_id NOT NULL, payload_digest text NOT NULL CHECK(payload_digest ~ '^[0-9a-f]{64}$'), aggregate_id dev08_fixture.opaque_id NOT NULL, aggregate_version bigint NOT NULL CHECK(aggregate_version>0), committed_at timestamptz NOT NULL CHECK(isfinite(committed_at)), UNIQUE(scope_kind,scope_id,id), FOREIGN KEY(scope_kind,scope_id,aggregate_id) REFERENCES dev08_fixture.aggregate(scope_kind,scope_id,id) DEFERRABLE INITIALLY DEFERRED
);

CREATE TABLE dev08_fixture.audit_event (
 id dev08_fixture.opaque_id PRIMARY KEY,
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL CHECK(isfinite(created_at)),
 updated_at timestamptz NOT NULL CHECK(isfinite(updated_at)),
 scope_kind text NOT NULL CHECK(scope_kind IN ('TENANT','GLOBAL_OWNER')),
 tenant_id dev08_fixture.opaque_id, global_owner_id dev08_fixture.opaque_id,
 scope_id text GENERATED ALWAYS AS (COALESCE(tenant_id::text,global_owner_id::text)) STORED,
 CHECK ((scope_kind='TENANT' AND tenant_id IS NOT NULL AND global_owner_id IS NULL)
 OR (scope_kind='GLOBAL_OWNER' AND tenant_id IS NULL AND global_owner_id IS NOT NULL)),
 actor_id dev08_fixture.opaque_id NOT NULL, event_type text NOT NULL, aggregate_id dev08_fixture.opaque_id NOT NULL, aggregate_version bigint NOT NULL CHECK(aggregate_version>0), correlation_id dev08_fixture.opaque_id NOT NULL, mutation_receipt_id dev08_fixture.opaque_id NOT NULL, safe_metadata jsonb NOT NULL CHECK(jsonb_typeof(safe_metadata)='object'), FOREIGN KEY(scope_kind,scope_id,mutation_receipt_id) REFERENCES dev08_fixture.mutation_receipt(scope_kind,scope_id,id) DEFERRABLE INITIALLY DEFERRED, UNIQUE(scope_kind,scope_id,mutation_receipt_id)
);

CREATE TABLE dev08_fixture.domain_event (
 id dev08_fixture.opaque_id PRIMARY KEY,
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL CHECK(isfinite(created_at)),
 updated_at timestamptz NOT NULL CHECK(isfinite(updated_at)),
 scope_kind text NOT NULL CHECK(scope_kind IN ('TENANT','GLOBAL_OWNER')),
 tenant_id dev08_fixture.opaque_id, global_owner_id dev08_fixture.opaque_id,
 scope_id text GENERATED ALWAYS AS (COALESCE(tenant_id::text,global_owner_id::text)) STORED,
 CHECK ((scope_kind='TENANT' AND tenant_id IS NOT NULL AND global_owner_id IS NULL)
 OR (scope_kind='GLOBAL_OWNER' AND tenant_id IS NULL AND global_owner_id IS NOT NULL)),
 actor_id dev08_fixture.opaque_id NOT NULL, event_type text NOT NULL, aggregate_id dev08_fixture.opaque_id NOT NULL, aggregate_version bigint NOT NULL CHECK(aggregate_version>0), mutation_receipt_id dev08_fixture.opaque_id NOT NULL, FOREIGN KEY(scope_kind,scope_id,mutation_receipt_id) REFERENCES dev08_fixture.mutation_receipt(scope_kind,scope_id,id) DEFERRABLE INITIALLY DEFERRED, UNIQUE(scope_kind,scope_id,mutation_receipt_id)
);

CREATE TABLE dev08_fixture.idempotency_record (
 id dev08_fixture.opaque_id PRIMARY KEY,
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL CHECK(isfinite(created_at)),
 updated_at timestamptz NOT NULL CHECK(isfinite(updated_at)),
 scope_kind text NOT NULL CHECK(scope_kind IN ('TENANT','GLOBAL_OWNER')),
 tenant_id dev08_fixture.opaque_id, global_owner_id dev08_fixture.opaque_id,
 scope_id text GENERATED ALWAYS AS (COALESCE(tenant_id::text,global_owner_id::text)) STORED,
 CHECK ((scope_kind='TENANT' AND tenant_id IS NOT NULL AND global_owner_id IS NULL)
 OR (scope_kind='GLOBAL_OWNER' AND tenant_id IS NULL AND global_owner_id IS NOT NULL)),
 actor_id dev08_fixture.opaque_id NOT NULL, command_id text NOT NULL CHECK(command_id<>''), contract_version bigint NOT NULL CHECK(contract_version>0), target_key text CHECK(target_key IS NULL OR length(target_key)>0), client_key text NOT NULL CHECK(client_key<>''), payload_digest text NOT NULL CHECK(payload_digest ~ '^[0-9a-f]{64}$'), result jsonb, expires_at timestamptz NOT NULL CHECK(isfinite(expires_at)), state text NOT NULL, mutation_receipt_id dev08_fixture.opaque_id, CHECK(state<>'COMMITTED' OR (result IS NOT NULL AND mutation_receipt_id IS NOT NULL)), FOREIGN KEY(scope_kind,scope_id,mutation_receipt_id) REFERENCES dev08_fixture.mutation_receipt(scope_kind,scope_id,id) DEFERRABLE INITIALLY DEFERRED
);

CREATE UNIQUE INDEX dev08_semantic_once ON dev08_fixture.idempotency_record
(scope_kind,COALESCE(tenant_id::text,''),COALESCE(global_owner_id::text,''),actor_id,command_id,contract_version,COALESCE(target_key,''),client_key);
-- No grants, roles, credentials or seed authority are created here.
-- Operator assigns least privileges to fixed test ports after schema verification.
