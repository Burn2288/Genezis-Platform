# OP-ENTRY-V1 persistence, keys and writer transactions

Documentation design DDL only. OP_INVENTORY and op-security schema fix all fields, bounds, verified sources, writers and exact state/CAS or immutable N/A disposition. No SQL was executed.

Timestamp wire bounds apply to the validated canonical UTC string before conversion. Persisted `timestamptz` columns use `isfinite(...)`, never the string function `length(...)`; nullable timestamps remain nullable. This correction preserves the wire schemas, timestamp field IDs and lifecycle semantics. Native SQL compilation/execution remains NOT_RUN.

Local op_private and schema_migrations share the primary PostgreSQL transaction domain. External_op is in the independently current custody database, never application backup authority. No cross-DB FK or transaction. Installation creates empty local tables under trusted signed migration, never OP authority. External root pin/head genesis is independently provisioned.

```sql
CREATE SCHEMA op_private; -- primary DB, signed initial migration
CREATE SCHEMA external_op; -- independent custody DB, OP root provisioner
```

## OpSchemaMeta

Writer MOD06 signed installation migration. Source signed verified initial migration only; no principal/grant.

```sql
CREATE TABLE op_private.op_schema_meta (
 deployment_id text NOT NULL CHECK(deployment_id IS NULL OR length(deployment_id)<=128),
 schema_version text NOT NULL,
 release_tree text NOT NULL,
 initialized_at timestamptz NOT NULL CHECK(initialized_at IS NULL OR isfinite(initialized_at)),
 PRIMARY KEY(deployment_id)
 );
```

## OpAuthorityHead

Writer MOD03 OP authority custodian. Source threshold-verified OpTrustRevision; CAS and monotonic bundle/auth generation; never snapshot authority.

```sql
CREATE TABLE external_op.op_authority_head (
 deployment_id text NOT NULL CHECK(deployment_id IS NULL OR length(deployment_id)<=128),
 version bigint NOT NULL CHECK(version>=1),
 bundle_version bigint NOT NULL CHECK(bundle_version>=1),
 bundle_sha256 text NOT NULL,
 auth_generation bigint NOT NULL CHECK(auth_generation>=1),
 updated_at timestamptz NOT NULL CHECK(updated_at IS NULL OR isfinite(updated_at)),
 anchors_sha256 text NOT NULL,
 PRIMARY KEY(deployment_id)
 );
```

## OpTrustRevision

Writer MOD03 OP authority custodian. Source OpTrustImportRequest bundle/recovery signatures under pinned external anchors.

```sql
CREATE TABLE external_op.op_trust_revision (
 deployment_id text NOT NULL CHECK(deployment_id IS NULL OR length(deployment_id)<=128),
 version bigint NOT NULL CHECK(version>=1),
 parent_sha256 text,
 bundle_sha256 text NOT NULL,
 bundle jsonb NOT NULL,
 imported_at timestamptz NOT NULL CHECK(imported_at IS NULL OR isfinite(imported_at)),
 recovery_evidence_sha256 text,
 PRIMARY KEY(deployment_id,version)
 );
```

## OpPrincipal

Writer MOD02. Source verified OpProviderAssertion + current roster tuple; server ID; identity/role epochs exact.

```sql
CREATE TABLE op_private.op_principal (
 id text NOT NULL CHECK(id IS NULL OR length(id)<=128),
 version bigint NOT NULL CHECK(version>=1),
 created_at timestamptz NOT NULL CHECK(created_at IS NULL OR isfinite(created_at)),
 updated_at timestamptz NOT NULL CHECK(updated_at IS NULL OR isfinite(updated_at)),
 deployment_id text NOT NULL CHECK(deployment_id IS NULL OR length(deployment_id)<=128),
 issuer_id text NOT NULL CHECK(issuer_id IS NULL OR length(issuer_id)<=128),
 roster_id text NOT NULL CHECK(roster_id IS NULL OR length(roster_id)<=128),
 subject text NOT NULL,
 identity_epoch bigint NOT NULL CHECK(identity_epoch>=1),
 role_epoch bigint NOT NULL CHECK(role_epoch>=1),
 trust_version bigint NOT NULL CHECK(trust_version>=1),
 state text NOT NULL CHECK(state IN ('ACTIVE','DISABLED')),
 PRIMARY KEY(id)
 );
```

## OpFactor

Writer MOD02. Source verified FIDO2 assertion fingerprint/credential epoch in current roster; no private credential import.

```sql
CREATE TABLE op_private.op_factor (
 id text NOT NULL CHECK(id IS NULL OR length(id)<=128),
 version bigint NOT NULL CHECK(version>=1),
 created_at timestamptz NOT NULL CHECK(created_at IS NULL OR isfinite(created_at)),
 updated_at timestamptz NOT NULL CHECK(updated_at IS NULL OR isfinite(updated_at)),
 principal_id text NOT NULL CHECK(principal_id IS NULL OR length(principal_id)<=128),
 provider_id text NOT NULL CHECK(provider_id IS NULL OR length(provider_id)<=128),
 method text NOT NULL,
 fingerprint text NOT NULL,
 credential_epoch bigint NOT NULL CHECK(credential_epoch>=1),
 source_assertion_id text NOT NULL CHECK(source_assertion_id IS NULL OR length(source_assertion_id)<=128),
 state text NOT NULL CHECK(state IN ('ACTIVE','REVOKED')),
 PRIMARY KEY(id)
 );
```

## OpChallenge

Writer MOD02. Source validated public purpose/binding plus server random nonce/initiator hash/current generation and exact deadline.

```sql
CREATE TABLE op_private.op_challenge (
 id text NOT NULL CHECK(id IS NULL OR length(id)<=128),
 version bigint NOT NULL CHECK(version>=1),
 created_at timestamptz NOT NULL CHECK(created_at IS NULL OR isfinite(created_at)),
 updated_at timestamptz NOT NULL CHECK(updated_at IS NULL OR isfinite(updated_at)),
 deployment_id text NOT NULL CHECK(deployment_id IS NULL OR length(deployment_id)<=128),
 purpose text NOT NULL CHECK(purpose IN ('LOGIN','STEP_UP')),
 provider_id text NOT NULL CHECK(provider_id IS NULL OR length(provider_id)<=128),
 principal_id text CHECK(principal_id IS NULL OR length(principal_id)<=128),
 session_id text CHECK(session_id IS NULL OR length(session_id)<=128),
 initiator_hash text NOT NULL,
 nonce text NOT NULL,
 action_binding jsonb,
 auth_generation bigint NOT NULL CHECK(auth_generation>=1),
 expires_at timestamptz NOT NULL CHECK(expires_at IS NULL OR isfinite(expires_at)),
 state text NOT NULL CHECK(state IN ('ISSUED','CONSUMED','EXPIRED','REVOKED')),
 roster_id text NOT NULL CHECK(roster_id IS NULL OR length(roster_id)<=128),
 PRIMARY KEY(id)
 );
```

## OpAuthRequest

Writer MOD02 broker. Source server signed provider request digest; fixed authenticated provider register/status result only.

```sql
CREATE TABLE op_private.op_auth_request (
 id text NOT NULL CHECK(id IS NULL OR length(id)<=128),
 version bigint NOT NULL CHECK(version>=1),
 created_at timestamptz NOT NULL CHECK(created_at IS NULL OR isfinite(created_at)),
 updated_at timestamptz NOT NULL CHECK(updated_at IS NULL OR isfinite(updated_at)),
 challenge_id text NOT NULL CHECK(challenge_id IS NULL OR length(challenge_id)<=128),
 provider_id text NOT NULL CHECK(provider_id IS NULL OR length(provider_id)<=128),
 request_sha256 text NOT NULL,
 provider_request_ref text CHECK(provider_request_ref IS NULL OR length(provider_request_ref)<=128),
 expires_at timestamptz NOT NULL CHECK(expires_at IS NULL OR isfinite(expires_at)),
 state text NOT NULL CHECK(state IN ('REGISTERING','REGISTERED','UNKNOWN','CLOSED')),
 signed_request jsonb NOT NULL,
 PRIMARY KEY(id)
 );
```

## OpAssertionUse

Writer MOD02 assertion verifier. Source verified issuer/assertion/challenge and committed session/proof outcome; unique replay identity.

```sql
CREATE TABLE op_private.op_assertion_use (
 issuer_id text NOT NULL CHECK(issuer_id IS NULL OR length(issuer_id)<=128),
 assertion_id text NOT NULL CHECK(assertion_id IS NULL OR length(assertion_id)<=128),
 challenge_id text NOT NULL CHECK(challenge_id IS NULL OR length(challenge_id)<=128),
 principal_id text NOT NULL CHECK(principal_id IS NULL OR length(principal_id)<=128),
 factor_id text NOT NULL CHECK(factor_id IS NULL OR length(factor_id)<=128),
 assertion_sha256 text NOT NULL,
 auth_time timestamptz NOT NULL CHECK(auth_time IS NULL OR isfinite(auth_time)),
 consumed_at timestamptz NOT NULL CHECK(consumed_at IS NULL OR isfinite(consumed_at)),
 outcome_ref text NOT NULL CHECK(outcome_ref IS NULL OR length(outcome_ref)<=128),
 trust_version bigint NOT NULL CHECK(trust_version>=1),
 provider_key_id text NOT NULL CHECK(provider_key_id IS NULL OR length(provider_key_id)<=128),
 issuer_epoch bigint NOT NULL CHECK(issuer_epoch>=1),
 key_version bigint NOT NULL CHECK(key_version>=1),
 PRIMARY KEY(issuer_id,assertion_id)
 );
```

## OpSession

Writer MOD02. Source verified local login UOW; server random secret hash, exact principal/factor/roster epochs, deadline8h/idle30m.

```sql
CREATE TABLE op_private.op_session (
 id text NOT NULL CHECK(id IS NULL OR length(id)<=128),
 version bigint NOT NULL CHECK(version>=1),
 created_at timestamptz NOT NULL CHECK(created_at IS NULL OR isfinite(created_at)),
 updated_at timestamptz NOT NULL CHECK(updated_at IS NULL OR isfinite(updated_at)),
 principal_id text NOT NULL CHECK(principal_id IS NULL OR length(principal_id)<=128),
 factor_id text NOT NULL CHECK(factor_id IS NULL OR length(factor_id)<=128),
 deployment_id text NOT NULL CHECK(deployment_id IS NULL OR length(deployment_id)<=128),
 audience text NOT NULL CHECK(audience IS NULL OR length(audience)<=128),
 token_hash text NOT NULL,
 hash_key_version bigint NOT NULL CHECK(hash_key_version>=1),
 identity_epoch bigint NOT NULL CHECK(identity_epoch>=1),
 role_epoch bigint NOT NULL CHECK(role_epoch>=1),
 issuer_epoch bigint NOT NULL CHECK(issuer_epoch>=1),
 auth_generation bigint NOT NULL CHECK(auth_generation>=1),
 auth_time timestamptz NOT NULL CHECK(auth_time IS NULL OR isfinite(auth_time)),
 last_seen_at timestamptz NOT NULL CHECK(last_seen_at IS NULL OR isfinite(last_seen_at)),
 expires_at timestamptz NOT NULL CHECK(expires_at IS NULL OR isfinite(expires_at)),
 state text NOT NULL CHECK(state IN ('ACTIVE','EXPIRED','REVOKED')),
 trust_version bigint NOT NULL CHECK(trust_version>=1),
 source_assertion_id text NOT NULL CHECK(source_assertion_id IS NULL OR length(source_assertion_id)<=128),
 provider_id text NOT NULL CHECK(provider_id IS NULL OR length(provider_id)<=128),
 provider_key_id text NOT NULL CHECK(provider_key_id IS NULL OR length(provider_key_id)<=128),
 PRIMARY KEY(id)
 );
```

## OpProof

Writer MOD02. Source verified STEP_UP challenge/current session/assertion; target digest frozen; LOCAL_MUTATION receipt assigned by protected UOW only.

```sql
CREATE TABLE op_private.op_proof (
 id text NOT NULL CHECK(id IS NULL OR length(id)<=128),
 version bigint NOT NULL CHECK(version>=1),
 created_at timestamptz NOT NULL CHECK(created_at IS NULL OR isfinite(created_at)),
 updated_at timestamptz NOT NULL CHECK(updated_at IS NULL OR isfinite(updated_at)),
 principal_id text NOT NULL CHECK(principal_id IS NULL OR length(principal_id)<=128),
 session_id text NOT NULL CHECK(session_id IS NULL OR length(session_id)<=128),
 factor_id text NOT NULL CHECK(factor_id IS NULL OR length(factor_id)<=128),
 challenge_id text NOT NULL CHECK(challenge_id IS NULL OR length(challenge_id)<=128),
 action_binding jsonb NOT NULL,
 identity_epoch bigint NOT NULL CHECK(identity_epoch>=1),
 role_epoch bigint NOT NULL CHECK(role_epoch>=1),
 auth_generation bigint NOT NULL CHECK(auth_generation>=1),
 expires_at timestamptz NOT NULL CHECK(expires_at IS NULL OR isfinite(expires_at)),
 state text NOT NULL CHECK(state IN ('ACTIVE','BOUND','EXPIRED','REVOKED')),
 binding_kind text NOT NULL CHECK(binding_kind IN ('UNBOUND','LOCAL_MUTATION')),
 mutation_receipt_id text CHECK(mutation_receipt_id IS NULL OR length(mutation_receipt_id)<=128),
 bound_at timestamptz CHECK(bound_at IS NULL OR isfinite(bound_at)),
 source_assertion_id text NOT NULL CHECK(source_assertion_id IS NULL OR length(source_assertion_id)<=128),
 provider_key_id text NOT NULL CHECK(provider_key_id IS NULL OR length(provider_key_id)<=128),
 issuer_epoch bigint NOT NULL CHECK(issuer_epoch>=1),
 PRIMARY KEY(id)
 );
```

## OpCase

Writer MOD02. Source current roster eligible requester; exact validated immutable release/config/plan target/actions; no execution grant.

```sql
CREATE TABLE op_private.op_case (
 id text NOT NULL CHECK(id IS NULL OR length(id)<=128),
 version bigint NOT NULL CHECK(version>=1),
 created_at timestamptz NOT NULL CHECK(created_at IS NULL OR isfinite(created_at)),
 updated_at timestamptz NOT NULL CHECK(updated_at IS NULL OR isfinite(updated_at)),
 deployment_id text NOT NULL CHECK(deployment_id IS NULL OR length(deployment_id)<=128),
 requester_id text NOT NULL CHECK(requester_id IS NULL OR length(requester_id)<=128),
 reason text NOT NULL CHECK(reason IN ('MIGRATION','CONFIGURATION','RESTORE_REVIEW')),
 actions jsonb NOT NULL,
 target jsonb NOT NULL,
 expires_at timestamptz NOT NULL CHECK(expires_at IS NULL OR isfinite(expires_at)),
 state text NOT NULL CHECK(state IN ('OPEN','CLOSED','EXPIRED')),
 PRIMARY KEY(id)
 );
```

## OpJit

Writer MOD02. Source fresh request proof then independent OpApproval decision; immutable case/action/target and current generation.

```sql
CREATE TABLE op_private.op_jit (
 id text NOT NULL CHECK(id IS NULL OR length(id)<=128),
 version bigint NOT NULL CHECK(version>=1),
 created_at timestamptz NOT NULL CHECK(created_at IS NULL OR isfinite(created_at)),
 updated_at timestamptz NOT NULL CHECK(updated_at IS NULL OR isfinite(updated_at)),
 case_id text NOT NULL CHECK(case_id IS NULL OR length(case_id)<=128),
 requester_id text NOT NULL CHECK(requester_id IS NULL OR length(requester_id)<=128),
 actions jsonb NOT NULL,
 case_version bigint NOT NULL CHECK(case_version>=1),
 target_digest text NOT NULL,
 request_receipt_id text NOT NULL CHECK(request_receipt_id IS NULL OR length(request_receipt_id)<=128),
 approval_id text CHECK(approval_id IS NULL OR length(approval_id)<=128),
 auth_generation bigint NOT NULL CHECK(auth_generation>=1),
 expires_at timestamptz NOT NULL CHECK(expires_at IS NULL OR isfinite(expires_at)),
 state text NOT NULL CHECK(state IN ('REQUESTED','ACTIVE','REJECTED','CLOSED','REVOKED','EXPIRED')),
 requester_session_id text NOT NULL CHECK(requester_session_id IS NULL OR length(requester_session_id)<=128),
 requester_identity_epoch bigint NOT NULL CHECK(requester_identity_epoch>=1),
 requester_role_epoch bigint NOT NULL CHECK(requester_role_epoch>=1),
 requested_duration_seconds bigint NOT NULL CHECK(requested_duration_seconds>=1),
 request_expires_at timestamptz NOT NULL CHECK(request_expires_at IS NULL OR isfinite(request_expires_at)),
 PRIMARY KEY(id)
 );
```

## OpApproval

Writer MOD02. Source different principal with roster approvable actions and fresh decision proof; no self decision.

```sql
CREATE TABLE op_private.op_approval (
 id text NOT NULL CHECK(id IS NULL OR length(id)<=128),
 version bigint NOT NULL CHECK(version>=1),
 created_at timestamptz NOT NULL CHECK(created_at IS NULL OR isfinite(created_at)),
 updated_at timestamptz NOT NULL CHECK(updated_at IS NULL OR isfinite(updated_at)),
 jit_id text NOT NULL CHECK(jit_id IS NULL OR length(jit_id)<=128),
 case_id text NOT NULL CHECK(case_id IS NULL OR length(case_id)<=128),
 approver_id text NOT NULL CHECK(approver_id IS NULL OR length(approver_id)<=128),
 requester_id text NOT NULL CHECK(requester_id IS NULL OR length(requester_id)<=128),
 case_version bigint NOT NULL CHECK(case_version>=1),
 target_digest text NOT NULL,
 actions jsonb NOT NULL,
 decision_receipt_id text NOT NULL CHECK(decision_receipt_id IS NULL OR length(decision_receipt_id)<=128),
 expires_at timestamptz NOT NULL CHECK(expires_at IS NULL OR isfinite(expires_at)),
 state text NOT NULL CHECK(state IN ('APPROVED','REJECTED','REVOKED','EXPIRED')),
 approver_session_id text NOT NULL CHECK(approver_session_id IS NULL OR length(approver_session_id)<=128),
 approver_identity_epoch bigint NOT NULL CHECK(approver_identity_epoch>=1),
 approver_role_epoch bigint NOT NULL CHECK(approver_role_epoch>=1),
 auth_generation bigint NOT NULL CHECK(auth_generation>=1),
 PRIMARY KEY(id)
 );
```

## OpMutationReceipt

Writer MOD02 plus same UOW MOD06. Source committed owner UOW actual command/actor/target/payload digest; not caller claims.

```sql
CREATE TABLE op_private.op_mutation_receipt (
 id text NOT NULL CHECK(id IS NULL OR length(id)<=128),
 deployment_id text NOT NULL CHECK(deployment_id IS NULL OR length(deployment_id)<=128),
 actor_id text NOT NULL CHECK(actor_id IS NULL OR length(actor_id)<=128),
 command_id text NOT NULL CHECK(command_id IS NULL OR length(command_id)<=128),
 target_id text NOT NULL CHECK(target_id IS NULL OR length(target_id)<=128),
 idempotency_key_digest text NOT NULL,
 intent_digest text NOT NULL,
 result_ref text NOT NULL CHECK(result_ref IS NULL OR length(result_ref)<=128),
 committed_at timestamptz NOT NULL CHECK(committed_at IS NULL OR isfinite(committed_at)),
 PRIMARY KEY(id)
 );
```

## OpAudit

Writer MOD07. Source redacted closed event projection from actual admitted/denied owner phase.

```sql
CREATE TABLE op_private.op_audit (
 id text NOT NULL CHECK(id IS NULL OR length(id)<=128),
 deployment_id text NOT NULL CHECK(deployment_id IS NULL OR length(deployment_id)<=128),
 actor_id text CHECK(actor_id IS NULL OR length(actor_id)<=128),
 code text NOT NULL CHECK(code IN ('OP_LOGIN','OP_LOGIN_DENIED','OP_SESSION_REVOKED','OP_PROOF_ISSUED','OP_CASE_OPENED','OP_JIT_REQUESTED','OP_JIT_DECIDED','OP_JIT_REVOKED','OP_EXECUTION','OP_TRUST_CHANGED')),
 record_ref text NOT NULL CHECK(record_ref IS NULL OR length(record_ref)<=128),
 receipt_ref text CHECK(receipt_ref IS NULL OR length(receipt_ref)<=128),
 correlation_id text NOT NULL CHECK(correlation_id IS NULL OR length(correlation_id)<=128),
 occurred_at timestamptz NOT NULL CHECK(occurred_at IS NULL OR isfinite(occurred_at)),
 PRIMARY KEY(id)
 );
```

## OpExecutionReceipt

Writer MOD06 migration UOW plus MOD02 proof owner. Source terminal same-PG execution commit or safe STOPPED refusal; actual proof/plan/prefix/current resulting schema; no SQL/token payload.

```sql
CREATE TABLE op_private.op_execution_receipt (
 id text NOT NULL CHECK(id IS NULL OR length(id)<=128),
 version bigint NOT NULL CHECK(version>=1),
 created_at timestamptz NOT NULL CHECK(created_at IS NULL OR isfinite(created_at)),
 updated_at timestamptz NOT NULL CHECK(updated_at IS NULL OR isfinite(updated_at)),
 case_id text NOT NULL CHECK(case_id IS NULL OR length(case_id)<=128),
 jit_id text NOT NULL CHECK(jit_id IS NULL OR length(jit_id)<=128),
 approval_id text NOT NULL CHECK(approval_id IS NULL OR length(approval_id)<=128),
 principal_id text NOT NULL CHECK(principal_id IS NULL OR length(principal_id)<=128),
 proof_id text NOT NULL CHECK(proof_id IS NULL OR length(proof_id)<=128),
 intent_digest text NOT NULL,
 migration_plan_sha256 text NOT NULL,
 expected_schema_version bigint NOT NULL CHECK(expected_schema_version>=0),
 step_target_version bigint NOT NULL CHECK(step_target_version>=1),
 phase text NOT NULL CHECK(phase IN ('PLAN','APPLY_STEP','STATUS')),
 auth_generation bigint NOT NULL CHECK(auth_generation>=1),
 state text NOT NULL CHECK(state IN ('COMPLETED','STOPPED')),
 resulting_schema_version bigint NOT NULL CHECK(resulting_schema_version>=0),
 mutation_receipt_id text NOT NULL CHECK(mutation_receipt_id IS NULL OR length(mutation_receipt_id)<=128),
 PRIMARY KEY(id)
 );
```

## OpAnchorPin

Writer OP_ROOT_PROVISIONER external custody installation role, never product InstallationIssuer or OP session. Source independently provisioned owner-approved OP root fingerprints; immutable genesis input.

```sql
CREATE TABLE external_op.op_anchor_pin (
 deployment_id text NOT NULL CHECK(deployment_id IS NULL OR length(deployment_id)<=128),
 anchors_sha256 text NOT NULL,
 provisioned_at timestamptz NOT NULL CHECK(provisioned_at IS NULL OR isfinite(provisioned_at)),
 provisioning_evidence_sha256 text NOT NULL,
 PRIMARY KEY(deployment_id)
 );
```

## Exact uniqueness and local reference graph

```sql
CREATE UNIQUE INDEX op_subject_once ON op_private.op_principal(deployment_id,issuer_id,subject);
CREATE UNIQUE INDEX op_factor_once ON op_private.op_factor(principal_id,fingerprint,credential_epoch);
CREATE UNIQUE INDEX op_nonce_once ON op_private.op_challenge(provider_id,nonce);
CREATE UNIQUE INDEX op_provider_request_once ON op_private.op_auth_request(challenge_id);
CREATE UNIQUE INDEX op_assertion_challenge_once ON op_private.op_assertion_use(challenge_id);
CREATE UNIQUE INDEX op_session_secret_once ON op_private.op_session(hash_key_version,token_hash);
CREATE UNIQUE INDEX op_proof_receipt_once ON op_private.op_proof(mutation_receipt_id) WHERE mutation_receipt_id IS NOT NULL;
CREATE UNIQUE INDEX op_live_jit_once ON op_private.op_jit(case_id,requester_id) WHERE state IN ('REQUESTED','ACTIVE');
CREATE UNIQUE INDEX op_approval_jit_once ON op_private.op_approval(jit_id);
CREATE UNIQUE INDEX op_receipt_semantic_once ON op_private.op_mutation_receipt(deployment_id,actor_id,command_id,target_id,idempotency_key_digest);
CREATE UNIQUE INDEX op_execution_completed_proof ON op_private.op_execution_receipt(proof_id) WHERE state='COMPLETED';
CREATE INDEX op_challenge_quota ON op_private.op_challenge(deployment_id,created_at,initiator_hash);
ALTER TABLE op_private.op_factor ADD FOREIGN KEY(principal_id) REFERENCES op_private.op_principal(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE op_private.op_session ADD FOREIGN KEY(principal_id) REFERENCES op_private.op_principal(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE op_private.op_session ADD FOREIGN KEY(factor_id) REFERENCES op_private.op_factor(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE op_private.op_proof ADD FOREIGN KEY(principal_id) REFERENCES op_private.op_principal(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE op_private.op_proof ADD FOREIGN KEY(session_id) REFERENCES op_private.op_session(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE op_private.op_proof ADD FOREIGN KEY(factor_id) REFERENCES op_private.op_factor(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE op_private.op_proof ADD FOREIGN KEY(challenge_id) REFERENCES op_private.op_challenge(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE op_private.op_proof ADD FOREIGN KEY(mutation_receipt_id) REFERENCES op_private.op_mutation_receipt(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE op_private.op_case ADD FOREIGN KEY(requester_id) REFERENCES op_private.op_principal(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE op_private.op_jit ADD FOREIGN KEY(case_id) REFERENCES op_private.op_case(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE op_private.op_jit ADD FOREIGN KEY(requester_id) REFERENCES op_private.op_principal(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE op_private.op_jit ADD FOREIGN KEY(requester_session_id) REFERENCES op_private.op_session(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE op_private.op_jit ADD FOREIGN KEY(approval_id) REFERENCES op_private.op_approval(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE op_private.op_jit ADD FOREIGN KEY(request_receipt_id) REFERENCES op_private.op_mutation_receipt(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE op_private.op_approval ADD FOREIGN KEY(jit_id) REFERENCES op_private.op_jit(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE op_private.op_approval ADD FOREIGN KEY(case_id) REFERENCES op_private.op_case(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE op_private.op_approval ADD FOREIGN KEY(approver_id) REFERENCES op_private.op_principal(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE op_private.op_approval ADD FOREIGN KEY(requester_id) REFERENCES op_private.op_principal(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE op_private.op_approval ADD FOREIGN KEY(approver_session_id) REFERENCES op_private.op_session(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE op_private.op_approval ADD FOREIGN KEY(decision_receipt_id) REFERENCES op_private.op_mutation_receipt(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE op_private.op_execution_receipt ADD FOREIGN KEY(case_id) REFERENCES op_private.op_case(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE op_private.op_execution_receipt ADD FOREIGN KEY(jit_id) REFERENCES op_private.op_jit(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE op_private.op_execution_receipt ADD FOREIGN KEY(approval_id) REFERENCES op_private.op_approval(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE op_private.op_execution_receipt ADD FOREIGN KEY(proof_id) REFERENCES op_private.op_proof(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE op_private.op_execution_receipt ADD FOREIGN KEY(mutation_receipt_id) REFERENCES op_private.op_mutation_receipt(id) DEFERRABLE INITIALLY DEFERRED;
```

Cross-record owner predicates additionally require same deployment/principal/factor/epochs and exact immutable case target/digest. A FK alone never authorizes. Mutable snapshots compare expected_version/current row lock; source tuple, issuance epochs and bound proof receipt never switch. Assertion issuer+assertion_id is a PK; same challenge import resolves one committed session/proof outcome. Query limits/cursors do not grant capabilities.

Lock order for local operational mutations: principal→session→case→JIT→approval→proof→execution/idempotency. Challenge/assertion replay locks precede first principal import; all named coordinators use the same order. External trust/head read is outside the primary transaction, current state is rechecked at admission/commit without a distributed-atomicity claim. Network/provider calls occur outside SQL locks. Monotonic revocation denies later actions; committed earlier SQL is history, never rolled back by assertion.

OpTrustRevision, OpAssertionUse, OpMutationReceipt, OpAudit, OpExecutionReceipt and OpAnchorPin are immutable append/input records: N/A subsequent lifecycle transitions. OpSchemaMeta is immutable schema1 in this release. OpAuthorityHead is monotonic CAS component, not a fake state machine. External OpTrustRevision is the authoritative trust-update audit; local OP_TRUST_CHANGED audit may be a later redacted projection and never grants trust. Terminal ExecutionReceipt is COMPLETED or STOPPED only; SQL/proof/migration row/COMPLETED receipt commit together. Rolled-back SQL has no completed proof receipt; later refusal audit cannot claim successful DDL.

OP_INTERNAL_PORTS lists every actual coordinator/adapter/scheduler caller and request/result/error schema. Record inputs are server-built typed projections revalidated from named sources; no public whole-record replacement or generic SQL handler exists. MOD02 owns auth/principal/factor/session/proof/case/JIT, MOD07 appends redacted audit, MOD06 participates only in approved migration UOW. Interactive OP never receives DB credential or service signing key. Maintenance DDL grants exclude op_private and external_op; fixed owner ports perform their own guarded writes. Root pin only OP_ROOT_PROVISIONER, current signed bundle import only its narrow authority port.

Empty local schema installation under release trust grants no OP identity. Root pin/head are outside product snapshot; every OP use resolves current bundle/revocation/auth_generation. Missing current authority closes authentication/execution. A configuration ref may resolve only current pinned root bytes; pin rotation is not exposed by this revision. Restored old local session/JIT/proof cannot match the advanced restore generation. Retention follows OP_SECURITY:90d audit/receipts plus references, secret hashes expiry+7d, immutable trust history90d+, head/pin current indefinite. No actual personal values/credentials are provided; synthetic vectors do not establish live trust.


## Independent cold recovery — OP-RECOVERY-01

Cold recovery uses COLD_RESTORE_STORAGE.md and COLD_RESTORE_INVENTORY.json in independent external_cold custody tables, no lost op_private dependency. New provider challenge/proof/case/lease/progress/receipt are separate types/realm, not aliases or restored OP grants. Normal tables/keys remain unchanged.


## D2-RESUME-01 bootstrap and OP_CASE read storage

OP_INVENTORY.bootstrap_namespace lists five private Identity-boundary records, separate from OP principal/session tables: BootstrapTelegramContext, BootstrapTelegramAdmission, BootstrapReceiptRecord, BootstrapAssertionUse and BootstrapSessionConsume. Closed schema bootstrap-telegram-identity-source defines every field, requiredness and state. Primary restricted identity_private storage shares the final session/identity/provider-binding/nomination UOW. No primary installation/tenant grant can write a verified record directly. Fixed ports in OP_INTERNAL_PORTS are the only writers; public callers never submit a record replacement or trusted context. Raw JWT/profile/client/provider keys are not stored.

PK context/admission/receipt IDs are CSPRNG; unique Admission.context_id and live(provider,audience,provider_subject) reservation; unique Receipt(context_id,kind); replay key(deployment,issuer,client,nonce_hash); unique SessionConsume.final_receipt_id/context_id/session_id. Source application ProviderBinding unique(provider,audience,provider_subject) remains global identity tuple, never tenant resource authority. CREATE_RESERVED is checked absent under that tuple lock, not an authorization to replace/revive/merge an existing identity. Simultaneous first-use verification/reservation or consume losers roll back; no second InternalIdentity or Session. Same source semantic replay returns original current safe outcome without new expiry/role.

Context/admission version CAS follows ISSUED→VERIFIED→BOUND→CONSUMED (admission begins VERIFIED); EXPIRED/REVOKED preserve original immutable tuple and consume/receipt IDs. Candidate/nomination/final receipts, replay-use and session-consume records are immutable append (no fake subsequent lifecycle). Context capacity/expiry/hash retention/privacy/restore generation are defined in12_AUTH_PRIVACY. All network/JWKS reads occur outside SQL, then current policy/key/epoch/time/normal readiness rechecked at owner TX. Fixed internal Ed25519/HMAC uses do not expose keys to the caller.

OP_CASE readers add no shadow JitGrant/Approval/OperatorCase table and no query-created grant. Exact source joins are actual OperatorCase→product JitGrant→Approval plus existing op_private OpMutationReceipt→bound OpProof→session/principal/factor/assertion/key chain. Request receipt is actual child CR-14.assurance.jit.request.v1, target actual case, result_ref actual JitGrant. Decision receipt actual child CR-14.assurance.jit.decide.v1, target/result_ref same JitGrant; Approval.intent_id equals that grant for this branch, assigned approver is a distinct scoped current OpPrincipal. Current role/epoch/fence/expiry checks remain mandatory. Duplicate/missing expected source receipt is unavailable, not a guessed link. Historical bound proof expiry preserves its receipt; it is not required to be a new unused proof for a status read.

Requester own assigned-case status needs no ACTIVE grant, including ABSENT/PENDING; diagnostics requires the current approved scope and all parent/source chains. Reads query an authorized consistent primary snapshot and append only bounded OpCaseReadAudit through existing scoped audit_event; failure denies response. Cursor MAC OP_CASE_CURSOR_V1 uses a distinct HMAC domain and current key version with actor/session/case/grant/operation/privacy/expiry binding. No root DB credential/SQL or raw diagnostic body is exposed. Ordinary owner reads remain existing source routes. Actual common product schemas/readers/writers are single-editor S3 inputs, subject to final source readback.


### Bootstrap private design DDL (documentation only, no SQL executed)

```sql
CREATE SCHEMA identity_private;
CREATE TABLE identity_private.bootstrap_telegram_context (
 id text NOT NULL,
 version bigint NOT NULL,
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 deployment_id text NOT NULL,
 state text NOT NULL,
 bootstrap_audience text NOT NULL,
 client_id text NOT NULL,
 identity_bot_id text NOT NULL,
 policy_version bigint NOT NULL,
 policy_sha256 text NOT NULL,
 trust_registry_version bigint NOT NULL,
 nonce_hash text NOT NULL,
 initiator_hash text NOT NULL,
 csrf_hash text NOT NULL,
 mac_key_version bigint NOT NULL,
 expires_at timestamptz NOT NULL,
 admission_id text,
 candidate_receipt_id text,
 final_receipt_id text,
 consume_receipt_id text,
 auth_generation bigint NOT NULL,
 PRIMARY KEY(id)
);
CREATE TABLE identity_private.bootstrap_telegram_admission (
 id text NOT NULL,
 version bigint NOT NULL,
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 deployment_id text NOT NULL,
 state text NOT NULL,
 context_id text NOT NULL,
 identity_id text NOT NULL,
 identity_admission text NOT NULL,
 identity_link_receipt_id text,
 identity_epoch bigint NOT NULL,
 existing_provider_binding_id text,
 existing_provider_binding_version bigint,
 provider text NOT NULL,
 provider_subject text NOT NULL,
 oidc_subject_sha256 text NOT NULL,
 audience text NOT NULL,
 client_id text NOT NULL,
 nonce_hash text NOT NULL,
 assertion_mac text NOT NULL,
 mac_key_version bigint NOT NULL,
 jwks_sha256 text NOT NULL,
 policy_version bigint NOT NULL,
 policy_sha256 text NOT NULL,
 trust_registry_version bigint NOT NULL,
 provider_issued_at bigint NOT NULL,
 verified_at timestamptz NOT NULL,
 expires_at timestamptz NOT NULL,
 nomination_digest text,
 prospective_project_id text,
 final_receipt_id text,
 consume_receipt_id text,
 auth_generation bigint NOT NULL,
 provider_key_id text NOT NULL,
 provider_key_sha256 text NOT NULL,
 provider_expires_at bigint NOT NULL,
 PRIMARY KEY(id)
);
CREATE TABLE identity_private.bootstrap_receipt (
 id text NOT NULL,
 deployment_id text NOT NULL,
 context_id text NOT NULL,
 kind text NOT NULL,
 body jsonb NOT NULL,
 body_sha256 text NOT NULL,
 created_at timestamptz NOT NULL,
 PRIMARY KEY(id)
);
CREATE TABLE identity_private.bootstrap_assertion_use (
 deployment_id text NOT NULL,
 provider_issuer text NOT NULL,
 client_id text NOT NULL,
 nonce_hash text NOT NULL,
 assertion_mac text NOT NULL,
 mac_key_version bigint NOT NULL,
 context_id text NOT NULL,
 admission_id text NOT NULL,
 identity_id text NOT NULL,
 consumed_at timestamptz NOT NULL,
 expires_at timestamptz NOT NULL,
 PRIMARY KEY(deployment_id,provider_issuer,client_id,nonce_hash)
);
CREATE TABLE identity_private.bootstrap_session_consume (
 deployment_id text NOT NULL,
 context_id text NOT NULL,
 admission_id text NOT NULL,
 final_receipt_id text NOT NULL,
 nomination_receipt_id text NOT NULL,
 identity_id text NOT NULL,
 provider_binding_id text NOT NULL,
 session_id text NOT NULL,
 bootstrap_nomination_id text NOT NULL,
 mutation_receipt_id text NOT NULL,
 command_id text NOT NULL,
 committed_at timestamptz NOT NULL,
 PRIMARY KEY(final_receipt_id)
);
CREATE UNIQUE INDEX bootstrap_context_once ON identity_private.bootstrap_telegram_admission(context_id);
CREATE UNIQUE INDEX bootstrap_live_tuple_once ON identity_private.bootstrap_telegram_admission(provider,audience,provider_subject) WHERE state IN ('VERIFIED','BOUND');
CREATE UNIQUE INDEX bootstrap_receipt_kind_once ON identity_private.bootstrap_receipt(context_id,kind);
CREATE UNIQUE INDEX bootstrap_session_context_once ON identity_private.bootstrap_session_consume(context_id);
CREATE UNIQUE INDEX bootstrap_session_id_once ON identity_private.bootstrap_session_consume(session_id);
```

JSON Schema enforces the closed fields/bounds/state/reference constraints before owner writes; exact field sources are inventory assignments and12_AUTH_PRIVACY. Admission.identity_id is a reservation before InternalIdentity exists: do not add an early FK that recreates the bootstrap cycle. Final consume validates/inserts actual product identity/provider/session/nomination and can then enforce same-UOW references. Private context/admission/receipt/replay references are same-primary owner checks/deferred FKs, no cross-DB atomicity claim. S3 alone emits common physical relationships and source snapshots; these five private tables are not OP principal tables or new tenant privileges.

## D2-RESUME-01 native receipt stores (design only; NOT EXECUTED)

These two private receipt stores supplement the existing four canonical Config records; they do not own config contents, activation, release authorization or OP roles. ConfigController remains the sole existing config writer. All schema fields are listed in op-config-native.schema.json and OP_INVENTORY.native_config_namespace. Before using ports, accepted signed primary migrations create these empty tables and enforce op-auth schema compatibility; no seed credential/role or startup DDL. S3 owns common migration/record-schema binding inclusion; S1 owns operational storage/build text. New private schema revision must be explicitly accepted before these ports become ready, without silently changing current op_auth_schema_version1 consumers.

```sql
CREATE TABLE op_private.config_native_receipt (
 id varchar(128) PRIMARY KEY,
 deployment_id varchar(128) NOT NULL,
 actor_id varchar(128) NOT NULL REFERENCES op_private.op_principal(id),
 request_id varchar(128) NOT NULL,
 request_sha256 char(64) NOT NULL CHECK(request_sha256 ~ '^[0-9a-f]{64}$'),
 intent_digest char(64) NOT NULL CHECK(intent_digest ~ '^[0-9a-f]{64}$'),
 request jsonb NOT NULL CHECK(jsonb_typeof(request)='object'),
 result jsonb NOT NULL CHECK(jsonb_typeof(result)='object'),
 mutation_receipt_id varchar(128) NOT NULL UNIQUE REFERENCES op_private.op_mutation_receipt(id) DEFERRABLE INITIALLY DEFERRED,
 config_audit_id varchar(128) NOT NULL,
 created_at timestamptz NOT NULL,
 UNIQUE(deployment_id,actor_id,request_id)
);
CREATE TABLE op_private.release_switch (
 deployment_id varchar(128) NOT NULL,
 request_id varchar(128) NOT NULL,
 host_id varchar(128) NOT NULL,
 actor_id varchar(128) NOT NULL REFERENCES op_private.op_principal(id),
 case_id varchar(128) NOT NULL REFERENCES op_private.op_case(id),
 case_version bigint NOT NULL CHECK(case_version>0),
 jit_id varchar(128) NOT NULL REFERENCES op_private.op_jit(id),
 auth_generation bigint NOT NULL CHECK(auth_generation>0),
 intent_digest char(64) NOT NULL CHECK(intent_digest ~ '^[0-9a-f]{64}$'),
 request_sha256 char(64) NOT NULL CHECK(request_sha256 ~ '^[0-9a-f]{64}$'),
 request jsonb NOT NULL CHECK(jsonb_typeof(request)='object'),
 mutation_receipt_id varchar(128) NOT NULL UNIQUE REFERENCES op_private.op_mutation_receipt(id) DEFERRABLE INITIALLY DEFERRED,
 created_at timestamptz NOT NULL,
 authorization_deadline timestamptz NOT NULL CHECK(authorization_deadline>created_at AND authorization_deadline<=created_at+interval '5 seconds'),
 expected_host_generation bigint NOT NULL CHECK(expected_host_generation>=0),
 result_host_generation bigint NULL CHECK(result_host_generation>0),
 state text NOT NULL CHECK(state IN ('PREPARED','CONFIRMED','NOT_SWITCHED','UNKNOWN')),
 host_journal_sha256 char(64) NULL CHECK(host_journal_sha256 ~ '^[0-9a-f]{64}$'),
 observed_manifest_sha256 char(64) NULL CHECK(observed_manifest_sha256 ~ '^[0-9a-f]{64}$'),
 confirmed_at timestamptz NULL,
 PRIMARY KEY(deployment_id,request_id),
 CHECK(state<>'CONFIRMED' OR (result_host_generation=expected_host_generation+1 AND host_journal_sha256 IS NOT NULL AND observed_manifest_sha256 IS NOT NULL AND confirmed_at IS NOT NULL))
);
CREATE UNIQUE INDEX release_switch_one_unresolved_host ON op_private.release_switch(deployment_id,host_id) WHERE state IN ('PREPARED','UNKNOWN');
```

Native request/result JSON is exact closed-schema, not arbitrary config/command payload. Writer checks stored request hash/semantic digest and all typed/result equality before committing; jsonb alone does not prove canonical source bytes. ConfigNativeReceipt insert is immutable; audit ID resolves actual same-deployment ConfigAudit and result config version/digest actual ConfigRevision, retaining its original request/outcome. OpMutationReceipt.result_ref=ConfigNativeReceipt.id. OpProof binds actual receipt only in the same primary UOW with config revision/pointer/audit; deferrable FK supports this cycle, not two commits. Source record keys/epochs/deployment/actor/case/version/JIT must agree, not merely exist. ReleaseSwitchRecord request/auth/host/expected-generation/deadline/prepare receipt are immutable after prepare. Only fixed trusted evidence reconciliation changes state/evidence: PREPARED→CONFIRMED/NOT_SWITCHED/UNKNOWN; UNKNOWN→CONFIRMED/NOT_SWITCHED only after actual conclusive journal+pointer readback. Terminal states cannot execute or return PREPARED. OpMutationReceipt for release prepare has result_ref=request_id, command_id=MOD06.release.switch.prepare.v1; canonical request includes host/deployment so an unqualified result_ref never selects a foreign record. Already committed prepare/proof is not returned to ACTIVE when no host effect occurred.

HostReleasePointer and HostSwitchJournal live in preprovisioned independently current service-owned durable host storage outside SQL/artifact bundle. Complete fixed shapes in op-config-native. Single writer/current monotonic pointer generation, atomic single-file replace/fsync, create-once/fsync intent journal, exclusive host switch lock and root/owner/no-symlink checks are required deployment inputs. Journal new_pointer.request_id equals prepare request_id; old/new deployment/host agree, new generation=old generation+1, old tuple exactly actual pointer and request old manifest/config, new tuple exactly approved target/request. recorded_at precedes replacement within authorization_deadline. No journal contains OP secret, private ref or config body. Restore cannot derive/reset host generation from SQL backup or candidate artifact. Prepared SQL rows from an old auth generation are non-executable even if retained state says PREPARED. Missing/mismatched host evidence remains UNKNOWN and stops new reservation/product startup. SQL completion evidence does not imply atomic SQL-host execution. Retain90d minimum plus unresolved-case/reference/backup holds; never remove a live unresolved reservation or current monotonic pointer.
