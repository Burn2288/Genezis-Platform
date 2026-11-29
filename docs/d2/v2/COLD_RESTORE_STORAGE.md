# Cold restore persistence boundary

All tables below are in independently current custody PostgreSQL, never primary/product backups. Fixed ports only; schema provisioning is independent trusted custody administration. No SQL was executed. JSON schema, current trusted producer and cross-record predicates remain mandatory, not replaced by SQL type checks.

## RecoveryPolicy

Writer: TRUSTED_RECOVERY_CONTROLLER via fixed custody ports; policy/profile only threshold authority import. current independently pinned trust/profile/provider/verified target, never restored primary/client roles.

```sql
CREATE TABLE external_cold.recovery_policy (
 version bigint NOT NULL,
 deployment_id text NOT NULL,
 trust_bundle_sha256 text NOT NULL,
 anchors_sha256 text NOT NULL,
 issued_at timestamptz NOT NULL,
 expires_at timestamptz NOT NULL,
 action text NOT NULL,
 requester_roster_ids jsonb NOT NULL,
 authorizer_roster_ids jsonb NOT NULL,
 lease_seconds text NOT NULL,
 case_seconds text NOT NULL,
 signatures jsonb NOT NULL,
 PRIMARY KEY(deployment_id,version)
);
```

## RecoveryProfile

Writer: TRUSTED_RECOVERY_CONTROLLER via fixed custody ports; policy/profile only threshold authority import. current independently pinned trust/profile/provider/verified target, never restored primary/client roles.

```sql
CREATE TABLE external_cold.recovery_profile (
 version bigint NOT NULL,
 deployment_id text NOT NULL,
 anchors_sha256 text NOT NULL,
 issued_at timestamptz NOT NULL,
 expires_at timestamptz NOT NULL,
 recovery_origin text NOT NULL,
 recovery_bind text NOT NULL,
 host_id text NOT NULL,
 host_tls_pin_sha256 text NOT NULL,
 custody_database_ref text NOT NULL,
 backup_index_ref text NOT NULL,
 backup_key_service_ref text NOT NULL,
 controller_signing_key_ref text NOT NULL,
 controller_public_key text NOT NULL,
 client_mtls_ref text NOT NULL,
 server_tls_ref text NOT NULL,
 privacy_ledger_ref text NOT NULL,
 key_nonce_ledger_ref text NOT NULL,
 target_slot_ids jsonb NOT NULL,
 permission_profile_sha256 text NOT NULL,
 support_profile text NOT NULL,
 recovery_schema_version text NOT NULL,
 signatures jsonb NOT NULL,
 session_hash_key_ref text NOT NULL,
 host_public_key text NOT NULL,
 provider_client_id text NOT NULL,
 provider_client_ref text NOT NULL,
 PRIMARY KEY(deployment_id,version)
);
```

## RecoveryControl

Writer: TRUSTED_RECOVERY_CONTROLLER via fixed custody ports; policy/profile only threshold authority import. current independently pinned trust/profile/provider/verified target, never restored primary/client roles.

```sql
CREATE TABLE external_cold.recovery_control (
 id text NOT NULL,
 version bigint NOT NULL,
 deployment_id text NOT NULL,
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 policy_sha256 text NOT NULL,
 profile_sha256 text NOT NULL,
 policy_version bigint NOT NULL,
 profile_version bigint NOT NULL,
 anchors_sha256 text NOT NULL,
 op_head_version bigint NOT NULL,
 auth_generation bigint NOT NULL,
 fence bigint NOT NULL,
 state text NOT NULL,
 case_id text,
 lease_id text,
 PRIMARY KEY(id)
);
```

## RecoveryChallenge

Writer: TRUSTED_RECOVERY_CONTROLLER via fixed custody ports; policy/profile only threshold authority import. current independently pinned trust/profile/provider/verified target, never restored primary/client roles.

```sql
CREATE TABLE external_cold.recovery_challenge (
 id text NOT NULL,
 version bigint NOT NULL,
 deployment_id text NOT NULL,
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 state text NOT NULL,
 device_id text NOT NULL,
 initiator_hash text NOT NULL,
 hash_key_version bigint NOT NULL,
 roster_id text NOT NULL,
 binding jsonb NOT NULL,
 binding_sha256 text NOT NULL,
 nonce text NOT NULL,
 signed_request jsonb NOT NULL,
 request_sha256 text NOT NULL,
 provider_request_ref text,
 registration_state text NOT NULL,
 expires_at timestamptz NOT NULL,
 outcome_proof_id text,
 PRIMARY KEY(id)
);
```

## RecoveryProof

Writer: TRUSTED_RECOVERY_CONTROLLER via fixed custody ports; policy/profile only threshold authority import. current independently pinned trust/profile/provider/verified target, never restored primary/client roles.

```sql
CREATE TABLE external_cold.recovery_proof (
 id text NOT NULL,
 version bigint NOT NULL,
 deployment_id text NOT NULL,
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 state text NOT NULL,
 challenge_id text NOT NULL,
 issuer_id text NOT NULL,
 assertion_id text NOT NULL,
 assertion_sha256 text NOT NULL,
 roster_id text NOT NULL,
 subject text NOT NULL,
 fingerprint text NOT NULL,
 credential_epoch bigint NOT NULL,
 identity_epoch bigint NOT NULL,
 role_epoch bigint NOT NULL,
 provider_key_id text NOT NULL,
 issuer_epoch bigint NOT NULL,
 key_version bigint NOT NULL,
 binding jsonb NOT NULL,
 binding_sha256 text NOT NULL,
 op_head_version bigint NOT NULL,
 auth_generation bigint NOT NULL,
 proof_hash text NOT NULL,
 hash_key_version bigint NOT NULL,
 expires_at timestamptz NOT NULL,
 consume_receipt_id text,
 bound_at timestamptz,
 PRIMARY KEY(id)
);
```

## RecoveryCase

Writer: TRUSTED_RECOVERY_CONTROLLER via fixed custody ports; policy/profile only threshold authority import. current independently pinned trust/profile/provider/verified target, never restored primary/client roles.

```sql
CREATE TABLE external_cold.recovery_case (
 id text NOT NULL,
 version bigint NOT NULL,
 deployment_id text NOT NULL,
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 state text NOT NULL,
 target jsonb NOT NULL,
 target_sha256 text NOT NULL,
 requester_roster_id text NOT NULL,
 requester_subject text NOT NULL,
 incident_at timestamptz NOT NULL,
 expires_at timestamptz NOT NULL,
 open_receipt_id text NOT NULL,
 progress_sequence bigint NOT NULL,
 progress_sha256 text NOT NULL,
 unresolved_step_id text,
 switch_evidence_sha256 text,
 barrier_evidence_sha256 text,
 rpo_breached boolean NOT NULL,
 rto_work_seconds bigint NOT NULL,
 rto_breached boolean NOT NULL,
 PRIMARY KEY(id)
);
```

## RecoveryLease

Writer: TRUSTED_RECOVERY_CONTROLLER via fixed custody ports; policy/profile only threshold authority import. current independently pinned trust/profile/provider/verified target, never restored primary/client roles.

```sql
CREATE TABLE external_cold.recovery_lease (
 id text NOT NULL,
 version bigint NOT NULL,
 deployment_id text NOT NULL,
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 state text NOT NULL,
 case_id text NOT NULL,
 case_version bigint NOT NULL,
 target_sha256 text NOT NULL,
 host_id text NOT NULL,
 requester_proof_id text NOT NULL,
 authorizer_proof_id text NOT NULL,
 requester_roster_id text NOT NULL,
 authorizer_roster_id text NOT NULL,
 policy_sha256 text NOT NULL,
 profile_sha256 text NOT NULL,
 op_head_version bigint NOT NULL,
 auth_generation bigint NOT NULL,
 fence bigint NOT NULL,
 expires_at timestamptz NOT NULL,
 issue_receipt_id text NOT NULL,
 parent_auth_generation bigint NOT NULL,
 PRIMARY KEY(id)
);
```

## RecoveryStep

Writer: TRUSTED_RECOVERY_CONTROLLER via fixed custody ports; policy/profile only threshold authority import. current independently pinned trust/profile/provider/verified target, never restored primary/client roles.

```sql
CREATE TABLE external_cold.recovery_step (
 id text NOT NULL,
 version bigint NOT NULL,
 deployment_id text NOT NULL,
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 state text NOT NULL,
 case_id text NOT NULL,
 lease_id text NOT NULL,
 target_sha256 text NOT NULL,
 fence bigint NOT NULL,
 sequence bigint NOT NULL,
 attempt bigint NOT NULL,
 action text NOT NULL,
 offset_bytes bigint NOT NULL,
 length_bytes bigint NOT NULL,
 expected_progress_sha256 text NOT NULL,
 expected_unit_sha256 text NOT NULL,
 ticket_expires_at timestamptz NOT NULL,
 ticket_sha256 text NOT NULL,
 target_marker_sha256 text,
 result_sha256 text,
 receipt_id text,
 PRIMARY KEY(id)
);
```

## RecoveryReceipt

Writer: TRUSTED_RECOVERY_CONTROLLER via fixed custody ports; policy/profile only threshold authority import. current independently pinned trust/profile/provider/verified target, never restored primary/client roles.

```sql
CREATE TABLE external_cold.recovery_receipt (
 id text NOT NULL,
 deployment_id text NOT NULL,
 case_id text,
 lease_id text,
 step_id text,
 command_id text NOT NULL,
 actor_roster_ids jsonb NOT NULL,
 intent_sha256 text NOT NULL,
 idempotency_sha256 text NOT NULL,
 result text NOT NULL,
 result_ref text,
 fence bigint NOT NULL,
 auth_generation bigint NOT NULL,
 committed_at timestamptz NOT NULL,
 signature jsonb NOT NULL,
 PRIMARY KEY(id)
);
```

## RecoveryBarrierEvidence

Writer: TRUSTED_RECOVERY_CONTROLLER via fixed custody ports; policy/profile only threshold authority import. current independently pinned trust/profile/provider/verified target, never restored primary/client roles.

```sql
CREATE TABLE external_cold.recovery_barrier_evidence (
 id text NOT NULL,
 deployment_id text NOT NULL,
 case_id text NOT NULL,
 target_sha256 text NOT NULL,
 fence bigint NOT NULL,
 auth_generation bigint NOT NULL,
 op_head_version bigint NOT NULL,
 key_nonce_head_sha256 text NOT NULL,
 privacy_manifest_sha256 text NOT NULL,
 consumer_checkpoints_sha256 text NOT NULL,
 op_invalidation_sha256 text NOT NULL,
 unknown_quarantine_sha256 text NOT NULL,
 target_verification_sha256 text NOT NULL,
 old_host_fence_sha256 text NOT NULL,
 observed_at timestamptz NOT NULL,
 signature jsonb NOT NULL,
 PRIMARY KEY(id)
);
```

## RecoverySwitchEvidence

Writer: TRUSTED_RECOVERY_CONTROLLER via fixed custody ports; policy/profile only threshold authority import. current independently pinned trust/profile/provider/verified target, never restored primary/client roles.

```sql
CREATE TABLE external_cold.recovery_switch_evidence (
 id text NOT NULL,
 deployment_id text NOT NULL,
 case_id text NOT NULL,
 step_id text NOT NULL,
 host_id text NOT NULL,
 target_slot_id text NOT NULL,
 target_sha256 text NOT NULL,
 fence bigint NOT NULL,
 barrier_evidence_sha256 text NOT NULL,
 routing_marker_sha256 text NOT NULL,
 completed_at timestamptz NOT NULL,
 signature jsonb NOT NULL,
 PRIMARY KEY(id)
);
```

## RecoveryBackupManifest

Writer: BACKUP_VERIFIER/independent BackupSigner. fixed verified signed provider/host/backup/profile source, not native client body.

```sql
CREATE TABLE external_cold.recovery_backup_manifest (
 backup_id text NOT NULL,
 deployment_id text NOT NULL,
 status text NOT NULL,
 scheduled_at timestamptz NOT NULL,
 consistency_cut_at timestamptz NOT NULL,
 completed_at timestamptz NOT NULL,
 verified_at timestamptz NOT NULL,
 ciphertext_sha256 text NOT NULL,
 ciphertext_bytes bigint NOT NULL,
 chunk_bytes bigint NOT NULL,
 chunk_index_sha256 text NOT NULL,
 schema_version bigint NOT NULL,
 config_sha256 text NOT NULL,
 key_id text NOT NULL,
 key_version bigint NOT NULL,
 nonce_head_sha256 text NOT NULL,
 encryption text NOT NULL,
 aad_sha256 text NOT NULL,
 object_locator_id text NOT NULL,
 signature jsonb NOT NULL,
 PRIMARY KEY(backup_id)
);
```

## RecoveryTargetSlot

Writer: OP_TRUST_AUTHORITY_PROFILE_PROVISIONER. fixed verified signed provider/host/backup/profile source, not native client body.

```sql
CREATE TABLE external_cold.recovery_target_slot (
 slot_id text NOT NULL,
 deployment_id text NOT NULL,
 host_id text NOT NULL,
 database_instance_id text NOT NULL,
 connection_ref text NOT NULL,
 permission_profile_sha256 text NOT NULL,
 permission_profile_id text NOT NULL,
 fence_actuator_ref text NOT NULL,
 routing_actuator_ref text NOT NULL,
 isolated text NOT NULL,
 signature jsonb NOT NULL,
 PRIMARY KEY(slot_id)
);
```

## RecoveryHostResult

Writer: TRUSTED_RECOVERY_HOST_ACTUATOR. fixed verified signed provider/host/backup/profile source, not native client body.

```sql
CREATE TABLE external_cold.recovery_host_result (
 step_id text NOT NULL,
 case_id text NOT NULL,
 host_id text NOT NULL,
 target_sha256 text NOT NULL,
 fence bigint NOT NULL,
 sequence bigint NOT NULL,
 attempt bigint NOT NULL,
 action text NOT NULL,
 state text NOT NULL,
 target_marker_sha256 text NOT NULL,
 result_sha256 text NOT NULL,
 observed_at timestamptz NOT NULL,
 signature jsonb NOT NULL,
 PRIMARY KEY(step_id)
);
```

## RecoveryReadyAck

Writer: TRUSTED_TARGET_BARRIER_ADAPTER. fixed verified signed provider/host/backup/profile source, not native client body.

```sql
CREATE TABLE external_cold.recovery_ready_ack (
 id text NOT NULL,
 deployment_id text NOT NULL,
 case_id text NOT NULL,
 host_id text NOT NULL,
 target_sha256 text NOT NULL,
 final_receipt_id text NOT NULL,
 auth_generation bigint NOT NULL,
 fence bigint NOT NULL,
 op_invalidation_sha256 text NOT NULL,
 privacy_checkpoint_sha256 text NOT NULL,
 unknown_quarantine_sha256 text NOT NULL,
 effects_enabled text NOT NULL,
 observed_at timestamptz NOT NULL,
 signature jsonb NOT NULL,
 PRIMARY KEY(id)
);
```

## Required unique identities and locked predicates

RecoveryControl has UNIQUE(deployment_id). RecoveryProof has UNIQUE(issuer_id,assertion_id) and UNIQUE(challenge_id). One OPEN/FINALIZING case per deployment. One ACTIVE lease per deployment, replacing lease only after prior lease terminal/reconciled with explicit new authorization. RecoveryStep UNIQUE(case_id,fence,sequence,attempt); one PREPARED/UNKNOWN step for a case; RecoveryReceipt UNIQUE(deployment_id,case_id,command_id,idempotency_sha256) with null-safe CASE_OPEN identity. Unique deployment challenge nonce/provider and registered request ID/digest. No raw secret or provider assertion column.

All referenced IDs must resolve same deployment/case/lease/target/fence, controller assigns IDs from CSPRNG, client cannot choose SQL role/table/target address. Lock control→case→lease→sorted proofs→step→receipt. Mutable writes require exact version CAS; immutable fields never change. Provider registration runs outside SQL, exact signed request is committed before call. Lease creation consumes two proofs and advances OpAuthorityHead/RecoveryControl in one custody DB transaction. Target-local SQL/host actuator is a different domain with durable intent/marker and UNKNOWN reconciliation; no distributed atomicity claim. Final control NORMAL requires signed current-generation ready acknowledgment.

State/CAS/retention/source fields are exact COLD_RESTORE_INVENTORY projections; no unlisted generic public record replacement. External host marker and signed adapter evidence must be read back from fixed ports before commit. Backup/profile inputs and host-result/ready evidence are immutable records whose persistence does not itself grant authority. Product restore cannot reset these tables/fences.

RecoveryBootstrapTrust is a protected host-provisioned immutable input, not an external_cold SQL table. Its digest pin is outside product/config/profile storage; inventory explicitly marks HOST_PINNED_INPUT_NOT_PRODUCT_TABLE.
