-- B08-R2 signed EMPTY private bootstrap storage. Apply only through the
-- installed signed migration plan/current schema gate, never at startup.
-- Owner is the authenticated migration CURRENT_USER; runtime role grants are
-- explicit deployment provisioning. No PUBLIC grants/new login/authority seed.
CREATE SCHEMA identity_private AUTHORIZATION CURRENT_USER;
REVOKE ALL ON SCHEMA identity_private FROM PUBLIC;
ALTER DEFAULT PRIVILEGES IN SCHEMA identity_private REVOKE ALL ON TABLES FROM PUBLIC;
ALTER DEFAULT PRIVILEGES IN SCHEMA identity_private REVOKE EXECUTE ON FUNCTIONS FROM PUBLIC;

CREATE TABLE identity_private.bootstrap_telegram_context (
 id text NOT NULL CHECK (length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK (version BETWEEN 1 AND 9007199254740991),
 created_at timestamptz NOT NULL CHECK (isfinite(created_at)),
 updated_at timestamptz NOT NULL CHECK (isfinite(updated_at)),
 deployment_id text NOT NULL CHECK (length(deployment_id) BETWEEN 1 AND 128),
 state text NOT NULL CHECK (state IN ('ISSUED','VERIFIED','BOUND','CONSUMED','EXPIRED','REVOKED')),
 bootstrap_audience text NOT NULL CHECK (length(bootstrap_audience) BETWEEN 1 AND 128),
 client_id text NOT NULL CHECK (client_id ~ '^[1-9][0-9]{0,19}$'),
 identity_bot_id text NOT NULL CHECK (identity_bot_id ~ '^[1-9][0-9]{0,19}$'),
 policy_version bigint NOT NULL CHECK (policy_version BETWEEN 1 AND 9007199254740991),
 policy_sha256 text NOT NULL CHECK (policy_sha256 ~ '^[0-9a-f]{64}$'),
 trust_registry_version bigint NOT NULL CHECK (trust_registry_version BETWEEN 1 AND 9007199254740991),
 nonce_hash text NOT NULL CHECK (nonce_hash ~ '^[0-9a-f]{64}$'),
 initiator_hash text NOT NULL CHECK (initiator_hash ~ '^[0-9a-f]{64}$'),
 csrf_hash text NOT NULL CHECK (csrf_hash ~ '^[0-9a-f]{64}$'),
 mac_key_version bigint NOT NULL CHECK (mac_key_version BETWEEN 1 AND 9007199254740991),
 expires_at timestamptz NOT NULL CHECK (isfinite(expires_at)),
 admission_id text CHECK (length(admission_id) BETWEEN 1 AND 128),
 candidate_receipt_id text CHECK (length(candidate_receipt_id) BETWEEN 1 AND 128),
 final_receipt_id text CHECK (length(final_receipt_id) BETWEEN 1 AND 128),
 consume_receipt_id text CHECK (length(consume_receipt_id) BETWEEN 1 AND 128),
 auth_generation bigint NOT NULL CHECK (auth_generation BETWEEN 1 AND 9007199254740991),
 PRIMARY KEY(id)
);

CREATE TABLE identity_private.bootstrap_telegram_admission (
 id text NOT NULL CHECK (length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK (version BETWEEN 1 AND 9007199254740991),
 created_at timestamptz NOT NULL CHECK (isfinite(created_at)),
 updated_at timestamptz NOT NULL CHECK (isfinite(updated_at)),
 deployment_id text NOT NULL CHECK (length(deployment_id) BETWEEN 1 AND 128),
 state text NOT NULL CHECK (state IN ('VERIFIED','BOUND','CONSUMED','EXPIRED','REVOKED')),
 context_id text NOT NULL CHECK (length(context_id) BETWEEN 1 AND 128),
 identity_id text NOT NULL CHECK (length(identity_id) BETWEEN 1 AND 128),
 identity_admission text NOT NULL CHECK (identity_admission IN ('CREATE_RESERVED','EXISTING_EXACT_BINDING')),
 identity_link_receipt_id text CHECK (identity_link_receipt_id IS NULL),
 identity_epoch bigint NOT NULL CHECK (identity_epoch BETWEEN 1 AND 9007199254740991),
 existing_provider_binding_id text CHECK (length(existing_provider_binding_id) BETWEEN 1 AND 128),
 existing_provider_binding_version bigint CHECK (existing_provider_binding_version BETWEEN 1 AND 9007199254740991),
 provider text NOT NULL CHECK (provider='TELEGRAM'),
 provider_subject text NOT NULL CHECK (provider_subject ~ '^[1-9][0-9]{0,19}$'),
 oidc_subject_sha256 text NOT NULL CHECK (oidc_subject_sha256 ~ '^[0-9a-f]{64}$'),
 audience text NOT NULL CHECK (length(audience) BETWEEN 1 AND 128),
 client_id text NOT NULL CHECK (client_id ~ '^[1-9][0-9]{0,19}$'),
 nonce_hash text NOT NULL CHECK (nonce_hash ~ '^[0-9a-f]{64}$'),
 assertion_mac text NOT NULL CHECK (assertion_mac ~ '^[0-9a-f]{64}$'),
 mac_key_version bigint NOT NULL CHECK (mac_key_version BETWEEN 1 AND 9007199254740991),
 jwks_sha256 text NOT NULL CHECK (jwks_sha256 ~ '^[0-9a-f]{64}$'),
 policy_version bigint NOT NULL CHECK (policy_version BETWEEN 1 AND 9007199254740991),
 policy_sha256 text NOT NULL CHECK (policy_sha256 ~ '^[0-9a-f]{64}$'),
 trust_registry_version bigint NOT NULL CHECK (trust_registry_version BETWEEN 1 AND 9007199254740991),
 provider_issued_at bigint NOT NULL CHECK (provider_issued_at BETWEEN 0 AND 9007199254740991),
 verified_at timestamptz NOT NULL CHECK (isfinite(verified_at)),
 expires_at timestamptz NOT NULL CHECK (isfinite(expires_at)),
 nomination_digest text CHECK (nomination_digest ~ '^[0-9a-f]{64}$'),
 prospective_project_id text CHECK (length(prospective_project_id) BETWEEN 1 AND 128),
 final_receipt_id text CHECK (length(final_receipt_id) BETWEEN 1 AND 128),
 consume_receipt_id text CHECK (length(consume_receipt_id) BETWEEN 1 AND 128),
 auth_generation bigint NOT NULL CHECK (auth_generation BETWEEN 1 AND 9007199254740991),
 provider_key_id text NOT NULL CHECK (length(provider_key_id) BETWEEN 1 AND 128),
 provider_key_sha256 text NOT NULL CHECK (provider_key_sha256 ~ '^[0-9a-f]{64}$'),
 provider_expires_at bigint NOT NULL CHECK (provider_expires_at BETWEEN 1 AND 9007199254740991),
 PRIMARY KEY(id)
);

CREATE TABLE identity_private.bootstrap_receipt (
 id text NOT NULL CHECK (length(id) BETWEEN 1 AND 128),
 deployment_id text NOT NULL CHECK (length(deployment_id) BETWEEN 1 AND 128),
 context_id text NOT NULL CHECK (length(context_id) BETWEEN 1 AND 128),
 kind text NOT NULL CHECK (kind IN ('CANDIDATE','NOMINATION','FINAL')),
 body jsonb NOT NULL CHECK (jsonb_typeof(body)='object'),
 body_sha256 text NOT NULL CHECK (body_sha256 ~ '^[0-9a-f]{64}$'),
 created_at timestamptz NOT NULL CHECK (isfinite(created_at)),
 PRIMARY KEY(id)
);

CREATE TABLE identity_private.bootstrap_assertion_use (
 deployment_id text NOT NULL CHECK (length(deployment_id) BETWEEN 1 AND 128),
 provider_issuer text NOT NULL CHECK (provider_issuer='https://oauth.telegram.org'),
 client_id text NOT NULL CHECK (client_id ~ '^[1-9][0-9]{0,19}$'),
 nonce_hash text NOT NULL CHECK (nonce_hash ~ '^[0-9a-f]{64}$'),
 assertion_mac text NOT NULL CHECK (assertion_mac ~ '^[0-9a-f]{64}$'),
 mac_key_version bigint NOT NULL CHECK (mac_key_version BETWEEN 1 AND 9007199254740991),
 context_id text NOT NULL CHECK (length(context_id) BETWEEN 1 AND 128),
 admission_id text NOT NULL CHECK (length(admission_id) BETWEEN 1 AND 128),
 identity_id text NOT NULL CHECK (length(identity_id) BETWEEN 1 AND 128),
 consumed_at timestamptz NOT NULL CHECK (isfinite(consumed_at)),
 expires_at timestamptz NOT NULL CHECK (isfinite(expires_at)),
 PRIMARY KEY(deployment_id,provider_issuer,client_id,nonce_hash)
);

CREATE TABLE identity_private.bootstrap_session_consume (
 deployment_id text NOT NULL CHECK (length(deployment_id) BETWEEN 1 AND 128),
 context_id text NOT NULL CHECK (length(context_id) BETWEEN 1 AND 128),
 admission_id text NOT NULL CHECK (length(admission_id) BETWEEN 1 AND 128),
 final_receipt_id text NOT NULL CHECK (length(final_receipt_id) BETWEEN 1 AND 128),
 nomination_receipt_id text NOT NULL CHECK (length(nomination_receipt_id) BETWEEN 1 AND 128),
 identity_id text NOT NULL CHECK (length(identity_id) BETWEEN 1 AND 128),
 provider_binding_id text NOT NULL CHECK (length(provider_binding_id) BETWEEN 1 AND 128),
 session_id text NOT NULL CHECK (length(session_id) BETWEEN 1 AND 128),
 bootstrap_nomination_id text NOT NULL CHECK (length(bootstrap_nomination_id) BETWEEN 1 AND 128),
 mutation_receipt_id text NOT NULL CHECK (length(mutation_receipt_id) BETWEEN 1 AND 128),
 command_id text NOT NULL CHECK (command_id='CR-02.bootstrap.session.establish.v1'),
 committed_at timestamptz NOT NULL CHECK (isfinite(committed_at)),
 PRIMARY KEY(final_receipt_id)
);

ALTER TABLE identity_private.bootstrap_telegram_context ADD UNIQUE(id,deployment_id);
ALTER TABLE identity_private.bootstrap_telegram_admission ADD UNIQUE(context_id), ADD UNIQUE(id,context_id),
 ADD FOREIGN KEY(context_id,deployment_id) REFERENCES identity_private.bootstrap_telegram_context(id,deployment_id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE identity_private.bootstrap_telegram_context ADD FOREIGN KEY(admission_id,id) REFERENCES identity_private.bootstrap_telegram_admission(id,context_id) DEFERRABLE INITIALLY DEFERRED;
CREATE UNIQUE INDEX bootstrap_live_provider_tuple ON identity_private.bootstrap_telegram_admission(provider,audience,provider_subject) WHERE state IN ('VERIFIED','BOUND');
ALTER TABLE identity_private.bootstrap_receipt ADD UNIQUE(context_id,kind), ADD UNIQUE(id,context_id),
 ADD FOREIGN KEY(context_id,deployment_id) REFERENCES identity_private.bootstrap_telegram_context(id,deployment_id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE identity_private.bootstrap_assertion_use ADD FOREIGN KEY(admission_id,context_id) REFERENCES identity_private.bootstrap_telegram_admission(id,context_id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE identity_private.bootstrap_session_consume ADD UNIQUE(context_id), ADD UNIQUE(session_id), ADD UNIQUE(admission_id), ADD UNIQUE(mutation_receipt_id),
 ADD FOREIGN KEY(admission_id,context_id) REFERENCES identity_private.bootstrap_telegram_admission(id,context_id) DEFERRABLE INITIALLY DEFERRED,
 ADD FOREIGN KEY(final_receipt_id,context_id) REFERENCES identity_private.bootstrap_receipt(id,context_id) DEFERRABLE INITIALLY DEFERRED,
 ADD FOREIGN KEY(nomination_receipt_id,context_id) REFERENCES identity_private.bootstrap_receipt(id,context_id) DEFERRABLE INITIALLY DEFERRED;
CREATE INDEX bootstrap_context_quota ON identity_private.bootstrap_telegram_context(deployment_id,initiator_hash,created_at);
CREATE INDEX bootstrap_context_expiry ON identity_private.bootstrap_telegram_context(expires_at) WHERE state IN ('ISSUED','VERIFIED','BOUND');
REVOKE ALL ON ALL TABLES IN SCHEMA identity_private FROM PUBLIC;

-- Fixed-port redacted mutation/audit witness. This is technical commit evidence,
-- not a signer, provider grant, nomination or new authentication engine.
CREATE TABLE identity_private.bootstrap_source_mutation (
 id text NOT NULL PRIMARY KEY CHECK(length(id) BETWEEN 1 AND 128),
 context_id text NOT NULL REFERENCES identity_private.bootstrap_telegram_context(id) DEFERRABLE INITIALLY DEFERRED,
 context_version bigint NOT NULL CHECK(context_version BETWEEN 1 AND 9007199254740991),
 admission_version bigint CHECK(admission_version BETWEEN 1 AND 9007199254740991),
 port text NOT NULL CHECK(port IN ('identity.bootstrap.telegram.begin.v1','identity.bootstrap.telegram.verify.v1','identity.bootstrap.nomination.issue.v1','identity.bootstrap.telegram.bind.v1','identity.bootstrap.telegram.consume.v1','identity.bootstrap.telegram.revoke.v1')),
 payload_sha256 text NOT NULL CHECK(payload_sha256 ~ '^[0-9a-f]{64}$'),
 created_at timestamptz NOT NULL CHECK(isfinite(created_at))
);
ALTER TABLE identity_private.bootstrap_telegram_context ADD CHECK(
 (state='ISSUED' AND admission_id IS NULL AND candidate_receipt_id IS NULL AND final_receipt_id IS NULL AND consume_receipt_id IS NULL) OR
 (state='VERIFIED' AND admission_id IS NOT NULL AND candidate_receipt_id IS NOT NULL AND final_receipt_id IS NULL AND consume_receipt_id IS NULL) OR
 (state='BOUND' AND admission_id IS NOT NULL AND candidate_receipt_id IS NOT NULL AND final_receipt_id IS NOT NULL AND consume_receipt_id IS NULL) OR
 (state='CONSUMED' AND admission_id IS NOT NULL AND candidate_receipt_id IS NOT NULL AND final_receipt_id IS NOT NULL AND consume_receipt_id IS NOT NULL) OR
 (state IN ('EXPIRED','REVOKED') AND consume_receipt_id IS NULL)),
 ADD CHECK(created_at<=updated_at AND created_at<expires_at AND expires_at<=created_at+interval '300 seconds'),
 ADD UNIQUE(deployment_id,client_id,nonce_hash);
ALTER TABLE identity_private.bootstrap_telegram_admission ADD CHECK(
 (identity_admission='CREATE_RESERVED' AND existing_provider_binding_id IS NULL AND existing_provider_binding_version IS NULL AND identity_epoch=1) OR
 (identity_admission='EXISTING_EXACT_BINDING' AND existing_provider_binding_id IS NOT NULL AND existing_provider_binding_version IS NOT NULL)),
 ADD CHECK((nomination_digest IS NULL)=(prospective_project_id IS NULL)),
 ADD CHECK(created_at<=updated_at AND verified_at<=updated_at AND verified_at<expires_at AND extract(epoch FROM expires_at)<=provider_expires_at AND provider_issued_at<provider_expires_at),
 ADD CHECK((state='VERIFIED' AND final_receipt_id IS NULL AND consume_receipt_id IS NULL) OR
 (state='BOUND' AND nomination_digest IS NOT NULL AND final_receipt_id IS NOT NULL AND consume_receipt_id IS NULL) OR
 (state='CONSUMED' AND nomination_digest IS NOT NULL AND final_receipt_id IS NOT NULL AND consume_receipt_id IS NOT NULL) OR
 (state IN ('EXPIRED','REVOKED') AND consume_receipt_id IS NULL));
ALTER TABLE identity_private.bootstrap_session_consume ADD UNIQUE(mutation_receipt_id,context_id);
ALTER TABLE identity_private.bootstrap_telegram_context
 ADD FOREIGN KEY(candidate_receipt_id,id) REFERENCES identity_private.bootstrap_receipt(id,context_id) DEFERRABLE INITIALLY DEFERRED,
 ADD FOREIGN KEY(final_receipt_id,id) REFERENCES identity_private.bootstrap_receipt(id,context_id) DEFERRABLE INITIALLY DEFERRED,
 ADD FOREIGN KEY(consume_receipt_id,id) REFERENCES identity_private.bootstrap_session_consume(mutation_receipt_id,context_id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE identity_private.bootstrap_telegram_admission
 ADD FOREIGN KEY(final_receipt_id,context_id) REFERENCES identity_private.bootstrap_receipt(id,context_id) DEFERRABLE INITIALLY DEFERRED,
 ADD FOREIGN KEY(consume_receipt_id,context_id) REFERENCES identity_private.bootstrap_session_consume(mutation_receipt_id,context_id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE identity_private.bootstrap_receipt ADD CHECK(
 body->>'receipt_id'=id AND body->>'context_id'=context_id AND
 ((kind='CANDIDATE' AND body->>'kind'='VERIFIED_TELEGRAM_CANDIDATE') OR
 (kind='NOMINATION' AND body->>'kind'='BOOTSTRAP_NOMINATION') OR
 (kind='FINAL' AND body->>'kind'='INDEPENDENT_TELEGRAM_BOOTSTRAP')));

CREATE FUNCTION identity_private.reject_record_update() RETURNS trigger
 LANGUAGE plpgsql SET search_path=pg_catalog AS $$
BEGIN
 RAISE EXCEPTION 'immutable bootstrap record';
END;
$$;
REVOKE ALL ON FUNCTION identity_private.reject_record_update() FROM PUBLIC;
CREATE TRIGGER bootstrap_receipt_immutable BEFORE UPDATE ON identity_private.bootstrap_receipt
 FOR EACH ROW EXECUTE FUNCTION identity_private.reject_record_update();
CREATE TRIGGER bootstrap_assertion_immutable BEFORE UPDATE ON identity_private.bootstrap_assertion_use
 FOR EACH ROW EXECUTE FUNCTION identity_private.reject_record_update();
CREATE TRIGGER bootstrap_consume_immutable BEFORE UPDATE ON identity_private.bootstrap_session_consume
 FOR EACH ROW EXECUTE FUNCTION identity_private.reject_record_update();
REVOKE ALL ON ALL TABLES IN SCHEMA identity_private FROM PUBLIC;

ALTER TABLE identity_private.bootstrap_receipt ADD CHECK ((kind='CANDIDATE' AND body ?& ARRAY['receipt_id','kind','deployment_id','context_id','admission_id','identity_id','identity_admission','identity_link_receipt_id','identity_epoch','provider','provider_subject','audience','identity_bot_id','client_id','nonce_hash','proof_mac','mac_key_version','policy_version','policy_sha256','trust_registry_version','verified_at','expires_at','signature','auth_generation']::text[] AND body - ARRAY['receipt_id','kind','deployment_id','context_id','admission_id','identity_id','identity_admission','identity_link_receipt_id','identity_epoch','provider','provider_subject','audience','identity_bot_id','client_id','nonce_hash','proof_mac','mac_key_version','policy_version','policy_sha256','trust_registry_version','verified_at','expires_at','signature','auth_generation']::text[] = '{}'::jsonb) OR (kind='NOMINATION' AND body ?& ARRAY['receipt_id','kind','candidate_receipt_id','context_id','subject_id','bootstrap_audience','prospective_project_id','nomination_digest','issued_at','expires_at','signature','reviewer_id','reviewer_identity_ref','reviewer_registry_version']::text[] AND body - ARRAY['receipt_id','kind','candidate_receipt_id','context_id','subject_id','bootstrap_audience','prospective_project_id','nomination_digest','issued_at','expires_at','signature','reviewer_id','reviewer_identity_ref','reviewer_registry_version']::text[] = '{}'::jsonb) OR (kind='FINAL' AND body ?& ARRAY['receipt_id','kind','nomination_receipt_id','nomination_digest','prospective_project_id','deployment_id','context_id','admission_id','identity_id','identity_admission','identity_link_receipt_id','identity_epoch','provider','provider_subject','audience','identity_bot_id','client_id','nonce_hash','proof_mac','mac_key_version','policy_version','policy_sha256','trust_registry_version','verified_at','expires_at','signature','auth_generation','reviewer_id','reviewer_identity_ref','reviewer_registry_version']::text[] AND body - ARRAY['receipt_id','kind','nomination_receipt_id','nomination_digest','prospective_project_id','deployment_id','context_id','admission_id','identity_id','identity_admission','identity_link_receipt_id','identity_epoch','provider','provider_subject','audience','identity_bot_id','client_id','nonce_hash','proof_mac','mac_key_version','policy_version','policy_sha256','trust_registry_version','verified_at','expires_at','signature','auth_generation','reviewer_id','reviewer_identity_ref','reviewer_registry_version']::text[] = '{}'::jsonb));
