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

