-- DEV08 isolated fixture contract aligned with Chief API_SEAMS 181f292c.
-- NOT a product migration/installer/Identity implementation. No roles or grants.
-- D2 09_DATA:529/639/1000/2241; 10_DELIVERY_STATES:7-21.
CREATE TABLE public.dev08_fixture_record (
 scope_kind text NOT NULL CHECK(scope_kind IN ('TENANT','GLOBAL_OWNER')),
 scope_id varchar(128) NOT NULL CHECK(length(scope_id) BETWEEN 1 AND 128),
 record_id varchar(128) NOT NULL CHECK(length(record_id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 payload_sha256 text NOT NULL CHECK(payload_sha256 ~ '^[0-9a-f]{64}$'),
 created_at timestamptz NOT NULL DEFAULT clock_timestamp() CHECK(isfinite(created_at)),
 updated_at timestamptz NOT NULL DEFAULT clock_timestamp() CHECK(isfinite(updated_at)),
 PRIMARY KEY(scope_kind,scope_id,record_id)
);

CREATE TABLE public.dev08_fixture_idempotency_record (
 id varchar(128) PRIMARY KEY CHECK(length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL CHECK(isfinite(created_at)),
 updated_at timestamptz NOT NULL CHECK(isfinite(updated_at)),
 scope_kind text NOT NULL CHECK(scope_kind IN ('TENANT','GLOBAL_OWNER')),
 tenant_id varchar(128) CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 global_owner_id varchar(128) CHECK(global_owner_id IS NULL OR length(global_owner_id) BETWEEN 1 AND 128),
 scope_id text GENERATED ALWAYS AS (COALESCE(tenant_id,global_owner_id)) STORED,
 CHECK ((scope_kind='TENANT' AND tenant_id IS NOT NULL AND global_owner_id IS NULL)
 OR (scope_kind='GLOBAL_OWNER' AND tenant_id IS NULL AND global_owner_id IS NOT NULL)),
 actor_id varchar(128) NOT NULL CHECK(length(actor_id) BETWEEN 1 AND 128),
 command_id text NOT NULL CHECK(command_id<>''), contract_version bigint NOT NULL CHECK(contract_version>0),
 target_key text CHECK(target_key IS NULL OR target_key<>''), client_key text NOT NULL CHECK(client_key<>''),
 payload_digest text NOT NULL CHECK(payload_digest ~ '^[0-9a-f]{64}$'), result jsonb,
 expires_at timestamptz NOT NULL CHECK(isfinite(expires_at)), state text NOT NULL,
 mutation_receipt_id varchar(128),
 CHECK(state<>'COMMITTED' OR (jsonb_typeof(result)='object' AND result IS NOT NULL AND mutation_receipt_id IS NOT NULL)),
 UNIQUE(scope_kind,scope_id,id)
);

CREATE TABLE public.dev08_fixture_mutation_receipt (
 id varchar(128) PRIMARY KEY CHECK(length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL CHECK(isfinite(created_at)),
 updated_at timestamptz NOT NULL CHECK(isfinite(updated_at)),
 scope_kind text NOT NULL CHECK(scope_kind IN ('TENANT','GLOBAL_OWNER')),
 tenant_id varchar(128) CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 global_owner_id varchar(128) CHECK(global_owner_id IS NULL OR length(global_owner_id) BETWEEN 1 AND 128),
 scope_id text GENERATED ALWAYS AS (COALESCE(tenant_id,global_owner_id)) STORED,
 CHECK ((scope_kind='TENANT' AND tenant_id IS NOT NULL AND global_owner_id IS NULL)
 OR (scope_kind='GLOBAL_OWNER' AND tenant_id IS NULL AND global_owner_id IS NOT NULL)),
 actor_id varchar(128) NOT NULL CHECK(length(actor_id) BETWEEN 1 AND 128),
 command_id text NOT NULL, intent_id varchar(128) NOT NULL CHECK(length(intent_id) BETWEEN 1 AND 128),
 payload_digest text NOT NULL CHECK(payload_digest ~ '^[0-9a-f]{64}$'),
 aggregate_id varchar(128) NOT NULL CHECK(length(aggregate_id) BETWEEN 1 AND 128),
 aggregate_version bigint NOT NULL CHECK(aggregate_version>0),
 committed_at timestamptz NOT NULL CHECK(isfinite(committed_at)),
 semantic_claim_id varchar(128) NOT NULL,
 UNIQUE(scope_kind,scope_id,id),
 FOREIGN KEY(scope_kind,scope_id,aggregate_id) REFERENCES public.dev08_fixture_record(scope_kind,scope_id,record_id) DEFERRABLE INITIALLY DEFERRED,
 FOREIGN KEY(scope_kind,scope_id,semantic_claim_id) REFERENCES public.dev08_fixture_idempotency_record(scope_kind,scope_id,id) DEFERRABLE INITIALLY DEFERRED
);

CREATE TABLE public.dev08_fixture_audit_event (
 id varchar(128) PRIMARY KEY CHECK(length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL CHECK(isfinite(created_at)),
 updated_at timestamptz NOT NULL CHECK(isfinite(updated_at)),
 scope_kind text NOT NULL CHECK(scope_kind IN ('TENANT','GLOBAL_OWNER')),
 tenant_id varchar(128) CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 global_owner_id varchar(128) CHECK(global_owner_id IS NULL OR length(global_owner_id) BETWEEN 1 AND 128),
 scope_id text GENERATED ALWAYS AS (COALESCE(tenant_id,global_owner_id)) STORED,
 CHECK ((scope_kind='TENANT' AND tenant_id IS NOT NULL AND global_owner_id IS NULL)
 OR (scope_kind='GLOBAL_OWNER' AND tenant_id IS NULL AND global_owner_id IS NOT NULL)),
 actor_id varchar(128) NOT NULL CHECK(length(actor_id) BETWEEN 1 AND 128), event_type text NOT NULL,
 aggregate_id varchar(128) NOT NULL CHECK(length(aggregate_id) BETWEEN 1 AND 128), aggregate_version bigint NOT NULL CHECK(aggregate_version>0),
 correlation_id varchar(128) NOT NULL CHECK(length(correlation_id) BETWEEN 1 AND 128),
 safe_metadata jsonb NOT NULL CHECK(jsonb_typeof(safe_metadata)='object'),
 mutation_receipt_id varchar(128) NOT NULL, semantic_claim_id varchar(128) NOT NULL,
 FOREIGN KEY(scope_kind,scope_id,mutation_receipt_id) REFERENCES public.dev08_fixture_mutation_receipt(scope_kind,scope_id,id) DEFERRABLE INITIALLY DEFERRED,
 FOREIGN KEY(scope_kind,scope_id,semantic_claim_id) REFERENCES public.dev08_fixture_idempotency_record(scope_kind,scope_id,id) DEFERRABLE INITIALLY DEFERRED,
 UNIQUE(scope_kind,scope_id,mutation_receipt_id)
);

CREATE TABLE public.dev08_fixture_event (
 id varchar(128) PRIMARY KEY CHECK(length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL CHECK(isfinite(created_at)),
 updated_at timestamptz NOT NULL CHECK(isfinite(updated_at)),
 scope_kind text NOT NULL CHECK(scope_kind IN ('TENANT','GLOBAL_OWNER')),
 tenant_id varchar(128) CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 global_owner_id varchar(128) CHECK(global_owner_id IS NULL OR length(global_owner_id) BETWEEN 1 AND 128),
 scope_id text GENERATED ALWAYS AS (COALESCE(tenant_id,global_owner_id)) STORED,
 CHECK ((scope_kind='TENANT' AND tenant_id IS NOT NULL AND global_owner_id IS NULL)
 OR (scope_kind='GLOBAL_OWNER' AND tenant_id IS NULL AND global_owner_id IS NOT NULL)),
 actor_id varchar(128) NOT NULL CHECK(length(actor_id) BETWEEN 1 AND 128), event_type text NOT NULL,
 aggregate_id varchar(128) NOT NULL CHECK(length(aggregate_id) BETWEEN 1 AND 128), aggregate_version bigint NOT NULL CHECK(aggregate_version>0),
 mutation_receipt_id varchar(128) NOT NULL, semantic_claim_id varchar(128) NOT NULL,
 FOREIGN KEY(scope_kind,scope_id,mutation_receipt_id) REFERENCES public.dev08_fixture_mutation_receipt(scope_kind,scope_id,id) DEFERRABLE INITIALLY DEFERRED,
 FOREIGN KEY(scope_kind,scope_id,semantic_claim_id) REFERENCES public.dev08_fixture_idempotency_record(scope_kind,scope_id,id) DEFERRABLE INITIALLY DEFERRED,
 UNIQUE(scope_kind,scope_id,mutation_receipt_id)
);

CREATE TABLE public.dev08_fixture_authority (
 id varchar(128) PRIMARY KEY CHECK(length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL CHECK(isfinite(created_at)),
 updated_at timestamptz NOT NULL CHECK(isfinite(updated_at)),
 scope_kind text NOT NULL CHECK(scope_kind IN ('TENANT','GLOBAL_OWNER')),
 tenant_id varchar(128) CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 global_owner_id varchar(128) CHECK(global_owner_id IS NULL OR length(global_owner_id) BETWEEN 1 AND 128),
 scope_id text GENERATED ALWAYS AS (COALESCE(tenant_id,global_owner_id)) STORED,
 CHECK ((scope_kind='TENANT' AND tenant_id IS NOT NULL AND global_owner_id IS NULL)
 OR (scope_kind='GLOBAL_OWNER' AND tenant_id IS NULL AND global_owner_id IS NOT NULL)),
 actor_id varchar(128) NOT NULL CHECK(length(actor_id) BETWEEN 1 AND 128),
 command_id text NOT NULL CHECK(command_id<>''), contract_version bigint NOT NULL CHECK(contract_version>0),
 allowed boolean NOT NULL, revoked boolean NOT NULL, deleted boolean NOT NULL, restore_ready boolean NOT NULL,
 epoch bigint NOT NULL CHECK(epoch>0), expires_at timestamptz NOT NULL CHECK(isfinite(expires_at)),
 UNIQUE(scope_kind,scope_id,actor_id,command_id,contract_version)
);

CREATE UNIQUE INDEX dev08_semantic_once ON public.dev08_fixture_idempotency_record
(scope_kind,COALESCE(tenant_id,''),COALESCE(global_owner_id,''),actor_id,command_id,contract_version,COALESCE(target_key,''),client_key);
ALTER TABLE public.dev08_fixture_idempotency_record ADD CONSTRAINT dev08_result_receipt_fk
 FOREIGN KEY(scope_kind,scope_id,mutation_receipt_id) REFERENCES public.dev08_fixture_mutation_receipt(scope_kind,scope_id,id) DEFERRABLE INITIALLY DEFERRED;
-- Fixture-only semantic_claim_id/mutation_receipt_id provide explicit exact-TX joins.
-- No aggregate-version FK to current row: historical receipt version must survive later CAS.
-- Runtime DML grants and synthetic rows are separate operator setup, never product authority.
