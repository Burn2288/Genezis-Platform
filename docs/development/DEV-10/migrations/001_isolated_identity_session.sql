-- DEV10 isolated actual-PG projection; NOT a production installer migration.
-- Canonical entity fields copied from frozen D2; additional integrity keys are explicit.
CREATE SCHEMA dev10_identity;

CREATE TABLE dev10_identity.internal_identity (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 state text NOT NULL,
 identity_epoch bigint NOT NULL
);

CREATE TABLE dev10_identity.provider_binding (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 identity_id varchar(128) NOT NULL CHECK(identity_id IS NULL OR length(identity_id) BETWEEN 1 AND 128),
 provider text NOT NULL,
 audience text NOT NULL,
 provider_subject text NOT NULL,
 verified_at timestamptz NOT NULL,
 state text NOT NULL
);

CREATE TABLE dev10_identity.session (
 id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id)<=128),
 version bigint NOT NULL CHECK (version>=1),
 created_at timestamptz NOT NULL CHECK (created_at IS NULL OR isfinite(created_at)),
 updated_at timestamptz NOT NULL CHECK (updated_at IS NULL OR isfinite(updated_at)),
 tenant_id varchar(128) CHECK (tenant_id IS NULL OR length(tenant_id)<=128),
 subject_id varchar(128) NOT NULL CHECK (subject_id IS NULL OR length(subject_id)<=128),
 audience text NOT NULL CHECK (audience IS NULL OR length(audience)<=2048),
 session_epoch bigint NOT NULL CHECK (session_epoch>=1),
 expires_at timestamptz NOT NULL CHECK (expires_at IS NULL OR isfinite(expires_at)),
 state text NOT NULL CHECK (state IN ('ACTIVE','BOOTSTRAP','REVOKED')),
 scope_kind text NOT NULL CHECK (scope_kind IN ('TENANT','GLOBAL_OWNER')),
 global_owner_id varchar(128) CHECK (global_owner_id IS NULL OR length(global_owner_id)<=128),
 purpose text NOT NULL CHECK (purpose IS NULL OR length(purpose)<=2048),
 bootstrap_nomination_id varchar(128) CHECK (bootstrap_nomination_id IS NULL OR length(bootstrap_nomination_id)<=128),
 last_activity_at timestamptz NOT NULL CHECK (last_activity_at IS NULL OR isfinite(last_activity_at)),
 hard_expires_at timestamptz NOT NULL CHECK (hard_expires_at IS NULL OR isfinite(hard_expires_at)),
 inactivity_seconds bigint NOT NULL CHECK (inactivity_seconds IN (900,86400)),
 authority_class text NOT NULL CHECK (authority_class IN ('PRIVILEGED','MEMBER','BOOTSTRAP')),
 access_token_hash text NOT NULL,
 refresh_token_hash text NOT NULL,
 credential_hash_key_version bigint NOT NULL CHECK (credential_hash_key_version>=1),
 refresh_generation bigint NOT NULL CHECK (refresh_generation>=1),
 identity_epoch bigint NOT NULL CHECK (identity_epoch>=1),
 binding_epoch bigint CHECK (binding_epoch>=1),
 privacy_epoch bigint NOT NULL CHECK (privacy_epoch>=1),
 audience_source_kind text NOT NULL CHECK (audience_source_kind IN ('BOT_BINDING','INDEPENDENT_BOOTSTRAP')),
 audience_binding_id text CHECK (audience_binding_id IS NULL OR length(audience_binding_id)<=128)
);

CREATE TABLE dev10_identity.session_refresh_use (
 id text NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id)<=128),
 version bigint NOT NULL CHECK (version>=1),
 created_at timestamptz NOT NULL CHECK (created_at IS NULL OR isfinite(created_at)),
 updated_at timestamptz NOT NULL CHECK (updated_at IS NULL OR isfinite(updated_at)),
 session_id text NOT NULL CHECK (session_id IS NULL OR length(session_id)<=128),
 scope_kind text NOT NULL CHECK (scope_kind IN ('TENANT','GLOBAL_OWNER')),
 tenant_id text CHECK (tenant_id IS NULL OR length(tenant_id)<=128),
 global_owner_id text CHECK (global_owner_id IS NULL OR length(global_owner_id)<=128),
 generation bigint NOT NULL CHECK (generation>=1),
 token_hash text NOT NULL,
 hash_key_version bigint NOT NULL CHECK (hash_key_version>=1),
 request_key_digest text NOT NULL,
 request_payload_digest text NOT NULL,
 result_generation bigint NOT NULL CHECK (result_generation>=1),
 used_at timestamptz NOT NULL CHECK (used_at IS NULL OR isfinite(used_at)),
 expires_at timestamptz NOT NULL CHECK (expires_at IS NULL OR isfinite(expires_at))
);


ALTER TABLE dev10_identity.internal_identity ADD CHECK(state IN ('ESTABLISHED','DELETION_PENDING','DELETED'));
ALTER TABLE dev10_identity.provider_binding ADD CONSTRAINT dev10_provider_once UNIQUE(provider,audience,provider_subject), ADD FOREIGN KEY(identity_id) REFERENCES dev10_identity.internal_identity(id) DEFERRABLE INITIALLY DEFERRED, ADD CHECK(state IN ('VERIFIED','REVOKED'));
ALTER TABLE dev10_identity.session ADD FOREIGN KEY(subject_id) REFERENCES dev10_identity.internal_identity(id) DEFERRABLE INITIALLY DEFERRED,
 ADD CHECK((scope_kind='TENANT' AND tenant_id IS NOT NULL AND global_owner_id IS NULL) OR (scope_kind='GLOBAL_OWNER' AND tenant_id IS NULL AND global_owner_id=subject_id)),
 ADD CHECK((purpose='STANDARD' AND state IN ('ACTIVE','REVOKED')) OR (purpose='BOOTSTRAP_RESTRICTED' AND state IN ('BOOTSTRAP','REVOKED') AND authority_class='BOOTSTRAP' AND bootstrap_nomination_id IS NOT NULL));
ALTER TABLE dev10_identity.session_refresh_use ADD CONSTRAINT dev10_refresh_generation_once UNIQUE(session_id,generation), ADD CONSTRAINT dev10_refresh_hash_once UNIQUE(hash_key_version,token_hash), ADD FOREIGN KEY(session_id) REFERENCES dev10_identity.session(id) DEFERRABLE INITIALLY DEFERRED;
-- Fixed private technical serialization/provenance records; not auth issued by a client.
CREATE TABLE dev10_identity.identity_reservation (
 provider text NOT NULL,audience text NOT NULL,provider_subject text NOT NULL,
 identity_id varchar(128) NOT NULL,source_context varchar(128) NOT NULL,
 created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 provenance text NOT NULL CHECK(provenance='DEV10_ISOLATED_NONPRODUCTION'),
 PRIMARY KEY(provider,audience,provider_subject),UNIQUE(identity_id)
);
CREATE TABLE dev10_identity.current_epochs (
 identity_id varchar(128) PRIMARY KEY REFERENCES dev10_identity.internal_identity(id) DEFERRABLE INITIALLY DEFERRED,
 privacy_epoch bigint NOT NULL CHECK(privacy_epoch>0),
 binding_id varchar(128),binding_epoch bigint CHECK(binding_epoch>0),
 auth_generation bigint NOT NULL CHECK(auth_generation>0),
 provenance text NOT NULL CHECK(provenance='DEV10_ISOLATED_NONPRODUCTION'),
 CHECK((binding_id IS NULL)=(binding_epoch IS NULL))
);
CREATE TABLE dev10_identity.bootstrap_consume (
 context_id varchar(128) PRIMARY KEY,admission_id varchar(128) UNIQUE NOT NULL,
 nomination_id varchar(128) NOT NULL,identity_id varchar(128) NOT NULL,
 identity_epoch bigint NOT NULL CHECK(identity_epoch>0),final_receipt_digest text NOT NULL CHECK(final_receipt_digest~'^[0-9a-f]{64}$'),
 session_id varchar(128) UNIQUE NOT NULL,receipt_id varchar(128) UNIQUE NOT NULL,
 consumed_at timestamptz NOT NULL,provenance text NOT NULL CHECK(provenance='DEV10_ISOLATED_NONPRODUCTION')
);
CREATE TABLE dev10_identity.session_receipt (
 id varchar(128) PRIMARY KEY,operation text NOT NULL,actor_id varchar(128) NOT NULL,
 session_id varchar(128) NOT NULL,session_version bigint NOT NULL CHECK(session_version>0),
 generation bigint NOT NULL CHECK(generation>0),identity_epoch bigint NOT NULL CHECK(identity_epoch>0),
 key_digest text NOT NULL CHECK(key_digest~'^[0-9a-f]{64}$'),payload_digest text NOT NULL CHECK(payload_digest~'^[0-9a-f]{64}$'),
 result jsonb NOT NULL CHECK(jsonb_typeof(result)='object'),created_at timestamptz NOT NULL,
 FOREIGN KEY(session_id) REFERENCES dev10_identity.session(id) DEFERRABLE INITIALLY DEFERRED,
 UNIQUE(operation,actor_id,key_digest)
);
CREATE TABLE dev10_identity.session_audit (
 id varchar(128) PRIMARY KEY,receipt_id varchar(128) UNIQUE NOT NULL REFERENCES dev10_identity.session_receipt(id) DEFERRABLE INITIALLY DEFERRED,
 operation text NOT NULL,actor_id varchar(128) NOT NULL,session_id varchar(128) NOT NULL,
 session_version bigint NOT NULL CHECK(session_version>0),generation bigint NOT NULL CHECK(generation>0),
 event_type text NOT NULL CHECK(event_type='dev10.session.mutated.v1'),created_at timestamptz NOT NULL
);
-- Runtime DML grants/sealed fixture source/key provisioning are external operator inputs.
-- This script grants nothing, creates no keys/users/verified producer and does no live IO.
