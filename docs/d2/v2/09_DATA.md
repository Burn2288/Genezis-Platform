# 09. Authoritative storage and transactions · D2 correction R1

This v2 specification supersedes v1 storage definitions. The dictionary and entity schemas define one current field set. SQL below is the complete document-only PostgreSQL design selected by the chief engineer under owner delegation; it is not an executed migration. Numeric design values are selected delegated design choices, not claims of owner personal selection or legal approval. Deployment identities/credentials and legal determinations remain typed future operational inputs.

All IDs are opaque strings1–128, versions/revisions positive integers, times UTC instants. SQL NULL denotes absent; UNKNOWN is an explicit external outcome. Client selectors never supply authority. Every owner port derives actor/tenant/global identity from verified context. JSONB is validated by closed referenced schemas; unknown/unversioned payloads fail admission. Secret material remains in custody and never appears in exported rows or common logs.

[DATA_DICTIONARY](DATA_DICTIONARY.csv) is the field inventory. [INTERNAL_PROTOCOLS](INTERNAL_PROTOCOLS.json) defines trusted writers; public Registry contracts remain their own authority gates. This document's current DDL replaces all ancestor CREATE/ALTER candidates. A future migration compares source schema version, validates/backfills before cutover and explicitly fences old writers. No ad-hoc appended ALTER is part of the current model.

## Complete current DDL

```sql
CREATE TABLE tenant (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 name text NOT NULL,
 state text NOT NULL,
 policy_epoch bigint NOT NULL CHECK(policy_epoch>0),
 owner_subject_id varchar(128) NOT NULL CHECK(owner_subject_id IS NULL OR length(owner_subject_id) BETWEEN 1 AND 128),
 ownership_epoch bigint NOT NULL CHECK(ownership_epoch>0)
);

CREATE TABLE community (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 name text NOT NULL,
 state text NOT NULL,
 primary_resource_id varchar(128) NOT NULL CHECK(primary_resource_id IS NULL OR length(primary_resource_id) BETWEEN 1 AND 128),
 entry_policy_id varchar(128) NOT NULL CHECK(entry_policy_id IS NULL OR length(entry_policy_id) BETWEEN 1 AND 128),
 entry_policy_revision bigint NOT NULL CHECK(entry_policy_revision>0),
 initial_space_policy_id varchar(128) NOT NULL CHECK(initial_space_policy_id IS NULL OR length(initial_space_policy_id) BETWEEN 1 AND 128),
 initial_space_policy_revision bigint NOT NULL CHECK(initial_space_policy_revision>0)
);

CREATE TABLE resource (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 community_id varchar(128) NOT NULL CHECK(community_id IS NULL OR length(community_id) BETWEEN 1 AND 128),
 kind text NOT NULL,
 provider_chat_id text,
 state text NOT NULL,
 name text NOT NULL
);

CREATE TABLE bot_binding (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 provider_bot_id text NOT NULL,
 secret_ref text NOT NULL,
 binding_epoch bigint NOT NULL CHECK(binding_epoch>0),
 credential_epoch bigint NOT NULL CHECK(credential_epoch>0),
 state text NOT NULL
);

CREATE TABLE binding_resource (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 binding_id varchar(128) NOT NULL CHECK(binding_id IS NULL OR length(binding_id) BETWEEN 1 AND 128),
 resource_id varchar(128) NOT NULL CHECK(resource_id IS NULL OR length(resource_id) BETWEEN 1 AND 128),
 rights_snapshot jsonb NOT NULL,
 observed_at timestamptz
);

CREATE TABLE internal_identity (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 state text NOT NULL,
 identity_epoch bigint NOT NULL CHECK(identity_epoch>0)
);

CREATE TABLE provider_binding (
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

CREATE TABLE tenant_subject (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 identity_id varchar(128) NOT NULL CHECK(identity_id IS NULL OR length(identity_id) BETWEEN 1 AND 128),
 subject_epoch bigint NOT NULL CHECK(subject_epoch>0),
 state text NOT NULL
);

CREATE TABLE session (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 subject_id varchar(128) NOT NULL CHECK(subject_id IS NULL OR length(subject_id) BETWEEN 1 AND 128),
 audience text NOT NULL,
 session_epoch bigint NOT NULL CHECK(session_epoch>0),
 expires_at timestamptz NOT NULL,
 state text NOT NULL,
 scope_kind text NOT NULL,
 global_owner_id varchar(128) CHECK(global_owner_id IS NULL OR length(global_owner_id) BETWEEN 1 AND 128)
);

CREATE TABLE capability_grant (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 subject_id varchar(128) NOT NULL CHECK(subject_id IS NULL OR length(subject_id) BETWEEN 1 AND 128),
 resource_id varchar(128) CHECK(resource_id IS NULL OR length(resource_id) BETWEEN 1 AND 128),
 action text NOT NULL,
 parent_grant_id varchar(128) CHECK(parent_grant_id IS NULL OR length(parent_grant_id) BETWEEN 1 AND 128),
 expires_at timestamptz,
 state text NOT NULL
);

CREATE TABLE team_invitation (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 target_subject_id varchar(128) NOT NULL CHECK(target_subject_id IS NULL OR length(target_subject_id) BETWEEN 1 AND 128),
 issuer_grant_id varchar(128) NOT NULL CHECK(issuer_grant_id IS NULL OR length(issuer_grant_id) BETWEEN 1 AND 128),
 capabilities jsonb NOT NULL,
 token_digest text NOT NULL,
 expires_at timestamptz NOT NULL,
 state text NOT NULL
);

CREATE TABLE auth_challenge (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 subject_id varchar(128) NOT NULL CHECK(subject_id IS NULL OR length(subject_id) BETWEEN 1 AND 128),
 session_id varchar(128) NOT NULL CHECK(session_id IS NULL OR length(session_id) BETWEEN 1 AND 128),
 intent_id varchar(128) NOT NULL CHECK(intent_id IS NULL OR length(intent_id) BETWEEN 1 AND 128),
 audience text NOT NULL,
 action text NOT NULL,
 scope jsonb NOT NULL,
 expires_at timestamptz NOT NULL,
 state text NOT NULL
);

CREATE TABLE step_up_proof (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 subject_id varchar(128) NOT NULL CHECK(subject_id IS NULL OR length(subject_id) BETWEEN 1 AND 128),
 session_id varchar(128) NOT NULL CHECK(session_id IS NULL OR length(session_id) BETWEEN 1 AND 128),
 challenge_id varchar(128) NOT NULL CHECK(challenge_id IS NULL OR length(challenge_id) BETWEEN 1 AND 128),
 intent_id varchar(128) NOT NULL CHECK(intent_id IS NULL OR length(intent_id) BETWEEN 1 AND 128),
 audience text NOT NULL,
 scope jsonb NOT NULL,
 assurance text NOT NULL,
 epoch bigint NOT NULL,
 expires_at timestamptz NOT NULL,
 state text NOT NULL,
 actor_id varchar(128) NOT NULL CHECK(actor_id IS NULL OR length(actor_id) BETWEEN 1 AND 128),
 membership_epoch bigint NOT NULL CHECK(membership_epoch>0),
 session_epoch bigint NOT NULL CHECK(session_epoch>0),
 binding_epoch bigint NOT NULL CHECK(binding_epoch>0),
 target_command text NOT NULL,
 target_scope jsonb NOT NULL,
 target_version bigint NOT NULL,
 intent_digest text NOT NULL,
 operation_id varchar(128) CHECK(operation_id IS NULL OR length(operation_id) BETWEEN 1 AND 128),
 issued_at timestamptz NOT NULL,
 revoked_at timestamptz,
 binding_kind text NOT NULL,
 mutation_receipt_id varchar(128) CHECK(mutation_receipt_id IS NULL OR length(mutation_receipt_id) BETWEEN 1 AND 128),
 bound_at timestamptz
);

CREATE TABLE approval (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 intent_id varchar(128) NOT NULL CHECK(intent_id IS NULL OR length(intent_id) BETWEEN 1 AND 128),
 approver_subject_id varchar(128) NOT NULL CHECK(approver_subject_id IS NULL OR length(approver_subject_id) BETWEEN 1 AND 128),
 expires_at timestamptz NOT NULL,
 state text NOT NULL
);

CREATE TABLE operator_case (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 operator_identity_id varchar(128) NOT NULL CHECK(operator_identity_id IS NULL OR length(operator_identity_id) BETWEEN 1 AND 128),
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 purpose text NOT NULL,
 scope jsonb NOT NULL,
 expires_at timestamptz NOT NULL,
 state text NOT NULL
);

CREATE TABLE jit_grant (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 operator_case_id varchar(128) NOT NULL CHECK(operator_case_id IS NULL OR length(operator_case_id) BETWEEN 1 AND 128),
 operator_identity_id varchar(128) NOT NULL CHECK(operator_identity_id IS NULL OR length(operator_identity_id) BETWEEN 1 AND 128),
 approval_id varchar(128) NOT NULL CHECK(approval_id IS NULL OR length(approval_id) BETWEEN 1 AND 128),
 scope jsonb NOT NULL,
 expires_at timestamptz NOT NULL,
 state text NOT NULL
);

CREATE TABLE community_membership (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 community_id varchar(128) NOT NULL CHECK(community_id IS NULL OR length(community_id) BETWEEN 1 AND 128),
 subject_id varchar(128) NOT NULL CHECK(subject_id IS NULL OR length(subject_id) BETWEEN 1 AND 128),
 entry_generation bigint NOT NULL,
 state text NOT NULL
);

CREATE TABLE form_version (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 community_id varchar(128) NOT NULL CHECK(community_id IS NULL OR length(community_id) BETWEEN 1 AND 128),
 schema jsonb NOT NULL,
 notice_version text NOT NULL,
 state text NOT NULL
);

CREATE TABLE onboarding_submission (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 membership_id varchar(128) NOT NULL CHECK(membership_id IS NULL OR length(membership_id) BETWEEN 1 AND 128),
 form_version_id varchar(128) NOT NULL CHECK(form_version_id IS NULL OR length(form_version_id) BETWEEN 1 AND 128),
 rules_version bigint NOT NULL,
 answers jsonb,
 submitted_at timestamptz,
 state text NOT NULL,
 initial_space_policy_id varchar(128) NOT NULL CHECK(initial_space_policy_id IS NULL OR length(initial_space_policy_id) BETWEEN 1 AND 128),
 initial_space_policy_revision bigint NOT NULL CHECK(initial_space_policy_revision>0)
);

CREATE TABLE attribution_touch (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 submission_id varchar(128) NOT NULL CHECK(submission_id IS NULL OR length(submission_id) BETWEEN 1 AND 128),
 observed_invite text,
 campaign_id varchar(128) CHECK(campaign_id IS NULL OR length(campaign_id) BETWEEN 1 AND 128),
 self_report jsonb,
 evidence_quality text NOT NULL,
 observed_at timestamptz NOT NULL
);

CREATE TABLE access_request (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 subject_id varchar(128) NOT NULL CHECK(subject_id IS NULL OR length(subject_id) BETWEEN 1 AND 128),
 resource_id varchar(128) NOT NULL CHECK(resource_id IS NULL OR length(resource_id) BETWEEN 1 AND 128),
 kind text NOT NULL,
 decision_reason text,
 state text NOT NULL
);

CREATE TABLE access_grant (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 subject_id varchar(128) NOT NULL CHECK(subject_id IS NULL OR length(subject_id) BETWEEN 1 AND 128),
 resource_id varchar(128) NOT NULL CHECK(resource_id IS NULL OR length(resource_id) BETWEEN 1 AND 128),
 request_id varchar(128) CHECK(request_id IS NULL OR length(request_id) BETWEEN 1 AND 128),
 expires_at timestamptz,
 state text NOT NULL
);

CREATE TABLE membership_observation (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 resource_id varchar(128) NOT NULL CHECK(resource_id IS NULL OR length(resource_id) BETWEEN 1 AND 128),
 subject_id varchar(128) NOT NULL CHECK(subject_id IS NULL OR length(subject_id) BETWEEN 1 AND 128),
 binding_epoch bigint NOT NULL CHECK(binding_epoch>0),
 provider_event_id text,
 observed_at timestamptz NOT NULL,
 coverage text NOT NULL,
 state text NOT NULL
);

CREATE TABLE rule_version (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 resource_id varchar(128) NOT NULL CHECK(resource_id IS NULL OR length(resource_id) BETWEEN 1 AND 128),
 rule_id varchar(128) NOT NULL CHECK(rule_id IS NULL OR length(rule_id) BETWEEN 1 AND 128),
 spec jsonb NOT NULL,
 compiled_digest text NOT NULL,
 state text NOT NULL
);

CREATE TABLE moderation_restriction (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 subject_id varchar(128) NOT NULL CHECK(subject_id IS NULL OR length(subject_id) BETWEEN 1 AND 128),
 resource_id varchar(128) NOT NULL CHECK(resource_id IS NULL OR length(resource_id) BETWEEN 1 AND 128),
 rule_version_id varchar(128) CHECK(rule_version_id IS NULL OR length(rule_version_id) BETWEEN 1 AND 128),
 reason_class text NOT NULL,
 dimensions jsonb NOT NULL,
 expires_at timestamptz,
 state text NOT NULL
);

CREATE TABLE ticket (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 subject_id varchar(128) NOT NULL CHECK(subject_id IS NULL OR length(subject_id) BETWEEN 1 AND 128),
 resource_id varchar(128) NOT NULL CHECK(resource_id IS NULL OR length(resource_id) BETWEEN 1 AND 128),
 assignee_id varchar(128) CHECK(assignee_id IS NULL OR length(assignee_id) BETWEEN 1 AND 128),
 related_restriction_id varchar(128) CHECK(related_restriction_id IS NULL OR length(related_restriction_id) BETWEEN 1 AND 128),
 state text NOT NULL
);

CREATE TABLE ticket_message (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 ticket_id varchar(128) NOT NULL CHECK(ticket_id IS NULL OR length(ticket_id) BETWEEN 1 AND 128),
 author_id varchar(128) NOT NULL CHECK(author_id IS NULL OR length(author_id) BETWEEN 1 AND 128),
 body text,
 visibility text NOT NULL
);

CREATE TABLE profile (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 owner_identity_id varchar(128) NOT NULL CHECK(owner_identity_id IS NULL OR length(owner_identity_id) BETWEEN 1 AND 128),
 fields jsonb,
 visibility jsonb NOT NULL,
 notice_version text NOT NULL,
 state text NOT NULL,
 privacy_epoch bigint NOT NULL CHECK(privacy_epoch>0),
 deletion_requested_at timestamptz,
 deletion_completed_at timestamptz,
 published_fields jsonb NOT NULL
);

CREATE TABLE handle_reservation (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 normalized_handle text NOT NULL,
 namespace_version bigint NOT NULL,
 owner_identity_id varchar(128) CHECK(owner_identity_id IS NULL OR length(owner_identity_id) BETWEEN 1 AND 128),
 profile_id varchar(128) CHECK(profile_id IS NULL OR length(profile_id) BETWEEN 1 AND 128),
 generation bigint NOT NULL,
 cooldown_until timestamptz,
 review_state text NOT NULL,
 state text NOT NULL
);

CREATE TABLE inbox (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 binding_id varchar(128) NOT NULL CHECK(binding_id IS NULL OR length(binding_id) BETWEEN 1 AND 128),
 provider_event_id text NOT NULL,
 binding_epoch bigint NOT NULL CHECK(binding_epoch>0),
 payload jsonb,
 state text NOT NULL
);

CREATE TABLE idempotency_record (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 actor_id varchar(128) NOT NULL CHECK(actor_id IS NULL OR length(actor_id) BETWEEN 1 AND 128),
 command_id text NOT NULL,
 target_key text NOT NULL,
 client_key text NOT NULL,
 payload_digest text NOT NULL,
 result jsonb,
 expires_at timestamptz NOT NULL,
 state text NOT NULL
);

CREATE TABLE operation (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 resource_id varchar(128) NOT NULL CHECK(resource_id IS NULL OR length(resource_id) BETWEEN 1 AND 128),
 actor_id varchar(128) NOT NULL CHECK(actor_id IS NULL OR length(actor_id) BETWEEN 1 AND 128),
 intent_id varchar(128) NOT NULL CHECK(intent_id IS NULL OR length(intent_id) BETWEEN 1 AND 128),
 command_id text NOT NULL,
 decision_version bigint NOT NULL,
 binding_epoch bigint NOT NULL CHECK(binding_epoch>0),
 proof_id varchar(128) CHECK(proof_id IS NULL OR length(proof_id) BETWEEN 1 AND 128),
 cause_root_id varchar(128) CHECK(cause_root_id IS NULL OR length(cause_root_id) BETWEEN 1 AND 128),
 deadline timestamptz,
 reason_code text,
 state text NOT NULL
);

CREATE TABLE outbox (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 operation_id varchar(128) NOT NULL CHECK(operation_id IS NULL OR length(operation_id) BETWEEN 1 AND 128),
 effect_kind text NOT NULL,
 effect_payload jsonb NOT NULL,
 effect_key text NOT NULL,
 lease_owner text,
 lease_until timestamptz,
 fencing_token bigint NOT NULL,
 state text NOT NULL
);

CREATE TABLE operation_attempt (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 operation_id varchar(128) NOT NULL CHECK(operation_id IS NULL OR length(operation_id) BETWEEN 1 AND 128),
 attempt_number bigint NOT NULL,
 fencing_token bigint NOT NULL,
 started_at timestamptz NOT NULL,
 finished_at timestamptz,
 provider_result_class text,
 state text NOT NULL
);

CREATE TABLE causal_root (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 provenance text NOT NULL,
 depth_limit bigint NOT NULL,
 intent_limit bigint NOT NULL,
 intents_reserved bigint NOT NULL,
 state text NOT NULL,
 max_compute_units bigint NOT NULL,
 reserved_compute_units bigint NOT NULL,
 expires_at timestamptz NOT NULL,
 max_events bigint NOT NULL,
 reserved_events bigint NOT NULL
);

CREATE TABLE rule_evaluation (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 root_id varchar(128) NOT NULL CHECK(root_id IS NULL OR length(root_id) BETWEEN 1 AND 128),
 rule_version_id varchar(128) NOT NULL CHECK(rule_version_id IS NULL OR length(rule_version_id) BETWEEN 1 AND 128),
 parent_evaluation_id varchar(128) CHECK(parent_evaluation_id IS NULL OR length(parent_evaluation_id) BETWEEN 1 AND 128),
 depth bigint NOT NULL,
 cost_units bigint NOT NULL,
 plan jsonb,
 state text NOT NULL,
 event_id varchar(128) NOT NULL CHECK(event_id IS NULL OR length(event_id) BETWEEN 1 AND 128),
 mode text NOT NULL,
 reservation_id varchar(128) CHECK(reservation_id IS NULL OR length(reservation_id) BETWEEN 1 AND 128),
 plan_id varchar(128) CHECK(plan_id IS NULL OR length(plan_id) BETWEEN 1 AND 128),
 lease_owner varchar(128) CHECK(lease_owner IS NULL OR length(lease_owner) BETWEEN 1 AND 128),
 lease_until timestamptz,
 fencing_token bigint NOT NULL,
 commit_id varchar(128) CHECK(commit_id IS NULL OR length(commit_id) BETWEEN 1 AND 128)
);

CREATE TABLE audit_event (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 actor_id varchar(128) CHECK(actor_id IS NULL OR length(actor_id) BETWEEN 1 AND 128),
 event_type text NOT NULL,
 aggregate_id varchar(128) NOT NULL CHECK(aggregate_id IS NULL OR length(aggregate_id) BETWEEN 1 AND 128),
 aggregate_version bigint NOT NULL,
 correlation_id varchar(128) NOT NULL CHECK(correlation_id IS NULL OR length(correlation_id) BETWEEN 1 AND 128),
 safe_metadata jsonb NOT NULL
);

CREATE TABLE privacy_watermark (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 target_kind text NOT NULL,
 target_id varchar(128) NOT NULL CHECK(target_id IS NULL OR length(target_id) BETWEEN 1 AND 128),
 action text NOT NULL,
 target_version bigint NOT NULL,
 effective_at timestamptz NOT NULL,
 state text NOT NULL,
 required_consumers jsonb NOT NULL,
 manifest_digest text NOT NULL,
 scope_kind text NOT NULL,
 global_owner_id varchar(128) CHECK(global_owner_id IS NULL OR length(global_owner_id) BETWEEN 1 AND 128)
);

CREATE TABLE retention_policy (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 data_class text NOT NULL,
 purpose text NOT NULL,
 trigger text NOT NULL,
 retention_seconds bigint,
 approval_ref text,
 state text NOT NULL
);

CREATE TABLE export_job (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 subject_id varchar(128) NOT NULL CHECK(subject_id IS NULL OR length(subject_id) BETWEEN 1 AND 128),
 requested_scope jsonb NOT NULL,
 artifact_ref text,
 expires_at timestamptz,
 state text NOT NULL
);

CREATE TABLE plan (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 plan_code text NOT NULL,
 policy_revision bigint NOT NULL CHECK(policy_revision>0),
 effective_at timestamptz NOT NULL,
 state text NOT NULL
);

CREATE TABLE entitlement_grant (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 plan_id varchar(128) NOT NULL CHECK(plan_id IS NULL OR length(plan_id) BETWEEN 1 AND 128),
 feature text NOT NULL,
 resource_id varchar(128) CHECK(resource_id IS NULL OR length(resource_id) BETWEEN 1 AND 128),
 limit_value bigint,
 issuer_subject_id varchar(128) NOT NULL CHECK(issuer_subject_id IS NULL OR length(issuer_subject_id) BETWEEN 1 AND 128),
 source_kind text NOT NULL,
 expires_at timestamptz,
 state text NOT NULL
);

CREATE TABLE entitlement (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 plan_id varchar(128) NOT NULL CHECK(plan_id IS NULL OR length(plan_id) BETWEEN 1 AND 128),
 grant_id varchar(128) CHECK(grant_id IS NULL OR length(grant_id) BETWEEN 1 AND 128),
 feature text NOT NULL,
 limit_value bigint,
 effective_at timestamptz NOT NULL,
 state text NOT NULL
);

CREATE TABLE quota_counter (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 feature text NOT NULL,
 window_start timestamptz NOT NULL,
 window_end timestamptz NOT NULL,
 used bigint NOT NULL,
 reserved bigint NOT NULL
);

CREATE TABLE command_registration (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 command_name text NOT NULL,
 contract_version bigint NOT NULL,
 module_id text NOT NULL,
 descriptor jsonb NOT NULL,
 descriptor_digest text NOT NULL,
 state text NOT NULL
);

CREATE TABLE event_record (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 event_type text NOT NULL,
 contract_version bigint NOT NULL,
 aggregate_id varchar(128) NOT NULL CHECK(aggregate_id IS NULL OR length(aggregate_id) BETWEEN 1 AND 128),
 aggregate_version bigint NOT NULL,
 cause_id varchar(128) CHECK(cause_id IS NULL OR length(cause_id) BETWEEN 1 AND 128),
 root_id varchar(128) CHECK(root_id IS NULL OR length(root_id) BETWEEN 1 AND 128),
 payload jsonb NOT NULL
);

CREATE TABLE read_projection (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 projection_kind text NOT NULL,
 source_id varchar(128) NOT NULL CHECK(source_id IS NULL OR length(source_id) BETWEEN 1 AND 128),
 source_version bigint NOT NULL,
 privacy_epoch bigint NOT NULL CHECK(privacy_epoch>0),
 data jsonb NOT NULL,
 state text NOT NULL
);

CREATE TABLE interest_definition (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 community_id varchar(128) NOT NULL CHECK(community_id IS NULL OR length(community_id) BETWEEN 1 AND 128),
 label text NOT NULL,
 state text NOT NULL
);

CREATE TABLE community_preferences (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 community_id varchar(128) NOT NULL CHECK(community_id IS NULL OR length(community_id) BETWEEN 1 AND 128),
 subject_id varchar(128) NOT NULL CHECK(subject_id IS NULL OR length(subject_id) BETWEEN 1 AND 128),
 interest_ids jsonb NOT NULL
);

CREATE TABLE owner_transfer (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 source_owner_id varchar(128) NOT NULL CHECK(source_owner_id IS NULL OR length(source_owner_id) BETWEEN 1 AND 128),
 target_subject_id varchar(128) NOT NULL CHECK(target_subject_id IS NULL OR length(target_subject_id) BETWEEN 1 AND 128),
 source_ownership_epoch bigint NOT NULL CHECK(source_ownership_epoch>0),
 intent_id varchar(128) NOT NULL CHECK(intent_id IS NULL OR length(intent_id) BETWEEN 1 AND 128),
 approval_id varchar(128) NOT NULL CHECK(approval_id IS NULL OR length(approval_id) BETWEEN 1 AND 128),
 expires_at timestamptz NOT NULL,
 accepted_at timestamptz,
 state text NOT NULL
);

CREATE TABLE correction_job (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 subject_id varchar(128) NOT NULL CHECK(subject_id IS NULL OR length(subject_id) BETWEEN 1 AND 128),
 target_kind text NOT NULL,
 target_id varchar(128) NOT NULL CHECK(target_id IS NULL OR length(target_id) BETWEEN 1 AND 128),
 watermark_id varchar(128) NOT NULL CHECK(watermark_id IS NULL OR length(watermark_id) BETWEEN 1 AND 128),
 source_applied bigint NOT NULL,
 projections_applied bigint NOT NULL,
 jobs_applied bigint NOT NULL,
 cache_applied bigint NOT NULL,
 state text NOT NULL
);

CREATE TABLE factor_registration (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 subject_id varchar(128) NOT NULL CHECK(subject_id IS NULL OR length(subject_id) BETWEEN 1 AND 128),
 provider_ref text NOT NULL,
 credential_ref text NOT NULL,
 assurance text NOT NULL,
 enrolled_at timestamptz NOT NULL,
 revoked_at timestamptz,
 state text NOT NULL
);

CREATE TABLE recovery_case (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 subject_id varchar(128) NOT NULL CHECK(subject_id IS NULL OR length(subject_id) BETWEEN 1 AND 128),
 case_reference varchar(128) NOT NULL CHECK(case_reference IS NULL OR length(case_reference) BETWEEN 1 AND 128),
 provider_proof_ref text NOT NULL,
 reviewer_ids jsonb NOT NULL,
 decision_reason text,
 state text NOT NULL
);

CREATE TABLE browser_flow (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 subject_id varchar(128) NOT NULL CHECK(subject_id IS NULL OR length(subject_id) BETWEEN 1 AND 128),
 session_id varchar(128) NOT NULL CHECK(session_id IS NULL OR length(session_id) BETWEEN 1 AND 128),
 challenge_id varchar(128) NOT NULL CHECK(challenge_id IS NULL OR length(challenge_id) BETWEEN 1 AND 128),
 audience text NOT NULL,
 intent_id varchar(128) NOT NULL CHECK(intent_id IS NULL OR length(intent_id) BETWEEN 1 AND 128),
 state_digest text NOT NULL,
 completion_ref text,
 expires_at timestamptz NOT NULL,
 state text NOT NULL
);

CREATE TABLE profile_deletion_job (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 subject_id varchar(128) NOT NULL CHECK(subject_id IS NULL OR length(subject_id) BETWEEN 1 AND 128),
 profile_id varchar(128) NOT NULL CHECK(profile_id IS NULL OR length(profile_id) BETWEEN 1 AND 128),
 watermark_id varchar(128) NOT NULL CHECK(watermark_id IS NULL OR length(watermark_id) BETWEEN 1 AND 128),
 source_applied bigint NOT NULL,
 projections_applied bigint NOT NULL,
 jobs_applied bigint NOT NULL,
 cache_applied bigint NOT NULL,
 deadline timestamptz NOT NULL,
 state text NOT NULL
);

CREATE TABLE entry_policy (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 community_id varchar(128) NOT NULL CHECK(community_id IS NULL OR length(community_id) BETWEEN 1 AND 128),
 mode text NOT NULL,
 rules_version bigint NOT NULL,
 state text NOT NULL
);

CREATE TABLE privacy_store_ack (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 watermark_id varchar(128) NOT NULL CHECK(watermark_id IS NULL OR length(watermark_id) BETWEEN 1 AND 128),
 target_kind text NOT NULL,
 target_id varchar(128) NOT NULL CHECK(target_id IS NULL OR length(target_id) BETWEEN 1 AND 128),
 subsystem text NOT NULL,
 store_id varchar(128) NOT NULL CHECK(store_id IS NULL OR length(store_id) BETWEEN 1 AND 128),
 store_generation bigint NOT NULL,
 applied_revision bigint NOT NULL CHECK(applied_revision>0),
 acknowledged_at timestamptz NOT NULL,
 required_revision bigint NOT NULL CHECK(required_revision>0),
 manifest_digest text NOT NULL,
 projection_kind text,
 watermark_revision bigint NOT NULL CHECK(watermark_revision>0),
 target_revision bigint NOT NULL CHECK(target_revision>0),
 scope_kind text NOT NULL,
 global_owner_id varchar(128) CHECK(global_owner_id IS NULL OR length(global_owner_id) BETWEEN 1 AND 128)
);

CREATE TABLE bootstrap_permit (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 subject_id varchar(128) NOT NULL CHECK(subject_id IS NULL OR length(subject_id) BETWEEN 1 AND 128),
 audience text NOT NULL,
 project_id varchar(128) NOT NULL CHECK(project_id IS NULL OR length(project_id) BETWEEN 1 AND 128),
 nomination_id varchar(128) NOT NULL CHECK(nomination_id IS NULL OR length(nomination_id) BETWEEN 1 AND 128),
 reviewer_id varchar(128) NOT NULL CHECK(reviewer_id IS NULL OR length(reviewer_id) BETWEEN 1 AND 128),
 control_evidence_ref varchar(128) NOT NULL CHECK(control_evidence_ref IS NULL OR length(control_evidence_ref) BETWEEN 1 AND 128),
 enrollment_id varchar(128) CHECK(enrollment_id IS NULL OR length(enrollment_id) BETWEEN 1 AND 128),
 expires_at timestamptz NOT NULL,
 consumed_at timestamptz,
 revoked_at timestamptz,
 state text NOT NULL,
 nomination_digest text NOT NULL,
 control_review_digest text NOT NULL,
 trust_anchor_version bigint NOT NULL
);

CREATE TABLE factor_enrollment (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 subject_id varchar(128) NOT NULL CHECK(subject_id IS NULL OR length(subject_id) BETWEEN 1 AND 128),
 session_id varchar(128) NOT NULL CHECK(session_id IS NULL OR length(session_id) BETWEEN 1 AND 128),
 audience text NOT NULL,
 challenge_id varchar(128) NOT NULL CHECK(challenge_id IS NULL OR length(challenge_id) BETWEEN 1 AND 128),
 permit_id varchar(128) CHECK(permit_id IS NULL OR length(permit_id) BETWEEN 1 AND 128),
 recovery_authorization_id varchar(128) CHECK(recovery_authorization_id IS NULL OR length(recovery_authorization_id) BETWEEN 1 AND 128),
 authorizing_proof_id varchar(128) CHECK(authorizing_proof_id IS NULL OR length(authorizing_proof_id) BETWEEN 1 AND 128),
 factor_id varchar(128) CHECK(factor_id IS NULL OR length(factor_id) BETWEEN 1 AND 128),
 expires_at timestamptz NOT NULL,
 state text NOT NULL
);

CREATE TABLE recovery_authorization (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 subject_id varchar(128) NOT NULL CHECK(subject_id IS NULL OR length(subject_id) BETWEEN 1 AND 128),
 recovery_case_id varchar(128) NOT NULL CHECK(recovery_case_id IS NULL OR length(recovery_case_id) BETWEEN 1 AND 128),
 reviewer_one_id varchar(128) NOT NULL CHECK(reviewer_one_id IS NULL OR length(reviewer_one_id) BETWEEN 1 AND 128),
 reviewer_two_id varchar(128) NOT NULL CHECK(reviewer_two_id IS NULL OR length(reviewer_two_id) BETWEEN 1 AND 128),
 enrollment_id varchar(128) CHECK(enrollment_id IS NULL OR length(enrollment_id) BETWEEN 1 AND 128),
 expires_at timestamptz NOT NULL,
 consumed_at timestamptz,
 state text NOT NULL
);

CREATE TABLE mutation_receipt (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 actor_id varchar(128) NOT NULL CHECK(actor_id IS NULL OR length(actor_id) BETWEEN 1 AND 128),
 command_id text NOT NULL,
 intent_id varchar(128) NOT NULL CHECK(intent_id IS NULL OR length(intent_id) BETWEEN 1 AND 128),
 payload_digest text NOT NULL,
 aggregate_id varchar(128) NOT NULL CHECK(aggregate_id IS NULL OR length(aggregate_id) BETWEEN 1 AND 128),
 aggregate_version bigint NOT NULL,
 committed_at timestamptz NOT NULL,
 scope_kind text NOT NULL,
 global_owner_id varchar(128) CHECK(global_owner_id IS NULL OR length(global_owner_id) BETWEEN 1 AND 128)
);

CREATE TABLE consumer_application (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 consumer_id text NOT NULL,
 event_id varchar(128) NOT NULL CHECK(event_id IS NULL OR length(event_id) BETWEEN 1 AND 128),
 event_digest text NOT NULL,
 state text NOT NULL,
 applied_at timestamptz,
 domain_commit_id varchar(128) CHECK(domain_commit_id IS NULL OR length(domain_commit_id) BETWEEN 1 AND 128),
 lease_owner varchar(128) CHECK(lease_owner IS NULL OR length(lease_owner) BETWEEN 1 AND 128),
 lease_until timestamptz,
 fencing_token bigint NOT NULL,
 scope_kind text NOT NULL,
 global_owner_id varchar(128) CHECK(global_owner_id IS NULL OR length(global_owner_id) BETWEEN 1 AND 128)
);

CREATE TABLE evaluation_reservation (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 root_id varchar(128) NOT NULL CHECK(root_id IS NULL OR length(root_id) BETWEEN 1 AND 128),
 evaluation_id varchar(128) NOT NULL CHECK(evaluation_id IS NULL OR length(evaluation_id) BETWEEN 1 AND 128),
 compute_units bigint NOT NULL,
 action_units bigint NOT NULL,
 state text NOT NULL,
 lease_owner varchar(128) CHECK(lease_owner IS NULL OR length(lease_owner) BETWEEN 1 AND 128),
 lease_until timestamptz,
 fencing_token bigint NOT NULL,
 committed_plan_id varchar(128) CHECK(committed_plan_id IS NULL OR length(committed_plan_id) BETWEEN 1 AND 128),
 expires_at timestamptz NOT NULL,
 event_units bigint NOT NULL,
 compute_debited bigint NOT NULL
);

CREATE TABLE evaluation_plan (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 evaluation_id varchar(128) NOT NULL CHECK(evaluation_id IS NULL OR length(evaluation_id) BETWEEN 1 AND 128),
 reservation_id varchar(128) NOT NULL CHECK(reservation_id IS NULL OR length(reservation_id) BETWEEN 1 AND 128),
 state text NOT NULL,
 intent_count bigint NOT NULL,
 digest text NOT NULL,
 committed_at timestamptz
);

CREATE TABLE effect_plan_item (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 plan_id varchar(128) NOT NULL CHECK(plan_id IS NULL OR length(plan_id) BETWEEN 1 AND 128),
 item_ordinal bigint NOT NULL,
 effect_digest text NOT NULL,
 operation_id varchar(128) NOT NULL CHECK(operation_id IS NULL OR length(operation_id) BETWEEN 1 AND 128),
 outbox_id varchar(128) NOT NULL CHECK(outbox_id IS NULL OR length(outbox_id) BETWEEN 1 AND 128)
);

CREATE TABLE initial_space_policy (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 community_id varchar(128) NOT NULL CHECK(community_id IS NULL OR length(community_id) BETWEEN 1 AND 128),
 state text NOT NULL
);

CREATE TABLE initial_space_item (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 policy_id varchar(128) NOT NULL CHECK(policy_id IS NULL OR length(policy_id) BETWEEN 1 AND 128),
 policy_revision bigint NOT NULL CHECK(policy_revision>0),
 resource_id varchar(128) NOT NULL CHECK(resource_id IS NULL OR length(resource_id) BETWEEN 1 AND 128),
 ordinal bigint NOT NULL
);

CREATE TABLE admission_space_grant (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 submission_id varchar(128) NOT NULL CHECK(submission_id IS NULL OR length(submission_id) BETWEEN 1 AND 128),
 policy_id varchar(128) NOT NULL CHECK(policy_id IS NULL OR length(policy_id) BETWEEN 1 AND 128),
 policy_revision bigint NOT NULL CHECK(policy_revision>0),
 resource_id varchar(128) NOT NULL CHECK(resource_id IS NULL OR length(resource_id) BETWEEN 1 AND 128),
 access_grant_id varchar(128) CHECK(access_grant_id IS NULL OR length(access_grant_id) BETWEEN 1 AND 128),
 state text NOT NULL
,
 outcome_code text NOT NULL,
 denial_reason text);

CREATE TABLE migration_plan (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 community_id varchar(128) NOT NULL CHECK(community_id IS NULL OR length(community_id) BETWEEN 1 AND 128),
 entry_policy_id varchar(128) NOT NULL CHECK(entry_policy_id IS NULL OR length(entry_policy_id) BETWEEN 1 AND 128),
 entry_policy_revision bigint NOT NULL CHECK(entry_policy_revision>0),
 cohort_snapshot_id varchar(128) NOT NULL CHECK(cohort_snapshot_id IS NULL OR length(cohort_snapshot_id) BETWEEN 1 AND 128),
 coverage_kind text NOT NULL,
 known_count bigint NOT NULL,
 unknown_count bigint,
 notice_at timestamptz NOT NULL,
 grace_until timestamptz NOT NULL,
 state text NOT NULL,
 lease_owner varchar(128) CHECK(lease_owner IS NULL OR length(lease_owner) BETWEEN 1 AND 128),
 lease_until timestamptz,
 fencing_token bigint NOT NULL,
 expires_at timestamptz NOT NULL,
 migration_epoch bigint NOT NULL CHECK(migration_epoch>0)
);

CREATE TABLE migration_cohort (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 plan_id varchar(128) NOT NULL CHECK(plan_id IS NULL OR length(plan_id) BETWEEN 1 AND 128),
 subject_id varchar(128) NOT NULL CHECK(subject_id IS NULL OR length(subject_id) BETWEEN 1 AND 128),
 source_observation_id varchar(128) CHECK(source_observation_id IS NULL OR length(source_observation_id) BETWEEN 1 AND 128),
 snapshot_ordinal bigint NOT NULL,
 state text NOT NULL,
 entry_generation bigint NOT NULL CHECK(entry_generation>0)
);

CREATE TABLE migration_progress (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 plan_id varchar(128) NOT NULL CHECK(plan_id IS NULL OR length(plan_id) BETWEEN 1 AND 128),
 cohort_id varchar(128) NOT NULL CHECK(cohort_id IS NULL OR length(cohort_id) BETWEEN 1 AND 128),
 operation_id varchar(128) CHECK(operation_id IS NULL OR length(operation_id) BETWEEN 1 AND 128),
 result_code text,
 completed_at timestamptz,
 state text NOT NULL
);

CREATE TABLE migration_checkpoint (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 plan_id varchar(128) NOT NULL CHECK(plan_id IS NULL OR length(plan_id) BETWEEN 1 AND 128),
 last_committed_ordinal bigint NOT NULL,
 completed_count bigint NOT NULL,
 pending_count bigint NOT NULL,
 failed_count bigint NOT NULL,
 commit_id varchar(128) NOT NULL CHECK(commit_id IS NULL OR length(commit_id) BETWEEN 1 AND 128)
);

CREATE TABLE flood_observation (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 resource_id varchar(128) NOT NULL CHECK(resource_id IS NULL OR length(resource_id) BETWEEN 1 AND 128),
 subject_id varchar(128) NOT NULL CHECK(subject_id IS NULL OR length(subject_id) BETWEEN 1 AND 128),
 event_id varchar(128) NOT NULL CHECK(event_id IS NULL OR length(event_id) BETWEEN 1 AND 128),
 observed_at timestamptz NOT NULL,
 window_start timestamptz NOT NULL,
 window_end timestamptz NOT NULL,
 expires_at timestamptz NOT NULL
);

CREATE TABLE flood_window (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 resource_id varchar(128) NOT NULL CHECK(resource_id IS NULL OR length(resource_id) BETWEEN 1 AND 128),
 subject_id varchar(128) NOT NULL CHECK(subject_id IS NULL OR length(subject_id) BETWEEN 1 AND 128),
 window_start timestamptz NOT NULL,
 window_end timestamptz NOT NULL,
 observed_count bigint NOT NULL,
 threshold bigint NOT NULL,
 threshold_event_id varchar(128) CHECK(threshold_event_id IS NULL OR length(threshold_event_id) BETWEEN 1 AND 128),
 expires_at timestamptz NOT NULL
);

CREATE TABLE notification_suppression (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 community_id varchar(128) NOT NULL CHECK(community_id IS NULL OR length(community_id) BETWEEN 1 AND 128),
 subject_id varchar(128) NOT NULL CHECK(subject_id IS NULL OR length(subject_id) BETWEEN 1 AND 128),
 notification_kind text NOT NULL,
 last_admitted_at timestamptz NOT NULL,
 next_eligible_at timestamptz NOT NULL,
 operation_id varchar(128) NOT NULL CHECK(operation_id IS NULL OR length(operation_id) BETWEEN 1 AND 128)
);
```

### Keys, scope and canonical lifecycle



Canonical FactorEnrollment is ISSUED/VERIFIED/EXPIRED/REVOKED. Permit and RecoveryAuthorization are ISSUED/CONSUMED/EXPIRED/REVOKED. StepUpProof is ACTIVE/BOUND/EXPIRED/REVOKED, never INVALID. BotBinding is STAGED/ACTIVE/DEGRADED/DISABLED. MigrationPlan is DRAFT/RUNNING/PAUSED/COMPLETED/CANCELLED/EXPIRED. Persisted states and public status share these values; no implicit alias conversion. Expiry/revocation of BOUND retains its historical binding fields and cannot reissue authority.

Privacy scope is the tagged pair scope_kind and references: TENANT requires nonnull tenant_id and null global_owner_id; GLOBAL_OWNER requires null tenant_id and nonnull global_owner_id. global_owner_id is a protected Identity owner reference, serialized through shared Scope.owner_subject_id only after Identity authorization. The tagged-scope CHECK below applies to watermark and ACK. ACK uniqueness includes scope_kind, COALESCE(tenant_id,''), COALESCE(global_owner_id,''), watermark ID/revision, target kind/id/revision, subsystem/store/generation/projection. Foreign comparison uses exact tagged scope, never a fabricated tenant sentinel. Manifest and ACK subsystem share SOURCE/PROJECTION/JOBS/CACHE/RESTORE. A global profile deletion has GLOBAL_OWNER scope throughout seal/ACK/event/read gate. RESTORE is a required manifest member for each reopened backup-derived store generation, not an informal barrier.

### TX-R1-01 enrollment and bootstrap

A verified session with no factor requests bootstrap admission. The independent reviewer and nomination/control evidence are verified before bootstrap_permit ISSUED is persisted with exact subject/audience/project and expiry. Reviewer must differ from claimant. Admission creates no admin grant and activates no bot. Enrollment begin locks the applicable ISSUED permit (FIRST_FACTOR), BOUND fresh proof (ADDITIONAL), or ISSUED recovery_authorization (RECOVERY). It validates scope/expiry/subject/audience and inserts FactorEnrollment ISSUED plus its distinct challenge, then CAS-consumes the permit/authorization with enrollment_id in the same transaction. A duplicate begin returns the same visible enrollment, not another permit use.

Trusted factor adapter completion validates challenge and enrollment, CASes ISSUED→VERIFIED, creates ACTIVE factor_registration and audit/idempotency receipt atomically. No factor credential material enters these rows; credential_ref is custody-only. A verified first factor can establish a normal proof, which can satisfy subsequent protected owner activation alongside independent approval. Expired/revoked permit cannot start enrollment. Two-reviewer recovery checks distinct reviewer IDs and current case decision before authorization issue; consumption only permits reenrollment. Losing all factors never grants action authority. Completion crash before commit leaves ISSUED and no factor; after commit retry returns VERIFIED plus the same factor. GC retains permit/enrollment/recovery evidence through security audit retention and all dependent proof lifetimes, then purges opaque custody refs according to approved retention.

### TX-R1-02 local mutation and proof binding

Rule publication without external effect creates mutation_receipt and commits policy CAS, audit/event, idempotency receipt and proof ACTIVE→BOUND with binding_kind LOCAL_MUTATION and mutation_receipt_id atomically. It creates no Operation. The receipt freezes command/actor/intent/payload digest/aggregate revision. An external command instead binds EXTERNAL_OPERATION and operation_id; exactly one binding wins CAS. Same semantic retry reads its authorized receipt, while another intent cannot consume the proof. Failed local transaction rolls back both receipt and binding. Restore applies current revocation/session epochs before replay; historical receipt never restores live proof or publication.

### TX-R1-03 consumer and evaluator durability

consumer_application is the exact domain application marker. Admission dedups (tenant,consumer,event); mismatched event_digest is quarantined. A worker leases PENDING, increments fencing token and writes APPLYING. In the same SQL transaction as all domain mutations, emitted events and outbox, it changes application to APPLIED with domain_commit_id and applied_at. A crash before commit leaves no domain effect and recoverable lease; after commit the marker proves the full transaction. Each consumer has its own row, so partial fan-out retries only unapplied consumers. Retention extends until replay horizon and all effects close; deleting the marker earlier is forbidden.

Evaluation identity is unique (tenant,rule_version,event,mode), with PREVIEW distinct from EXECUTE. Chosen protocol is bounded compute first, then atomic whole-plan reservation. A lease on rule_evaluation owns computation; cost_units is metered against a fixed bounded profile before publication of any plan. Each evaluation obtains one evaluation_reservation whose compute_units records consumed bounded computation and action_units records complete plan count. Root reserved_compute_units plus requested units must not exceed max_compute_units; intents_reserved plus action_units must not exceed intent_limit. Both counters and reservation COMMITTED, evaluation_plan COMMITTED, effect_plan_item records and Operation/outbox references commit atomically with rule_evaluation commit_id. PREVIEW records no runtime reservation, root charge, plan or outbox; its local meter enforces identical per-attempt bounds. A duplicate reservation keyed evaluation_id reuses its prior allocation and never charges twice.

No network or external effect occurs during compute. Expired lease before commit discards volatile plan; recovery re-leases and recomputes with the same dedup identity. Committed reservation is never released merely because its worker crashed. A plan item ordinal maps one-to-one to its Operation/outbox, so partial dispatch resumes individual items without re-planning. Root counters include all committed descendants under the same root. Closed roots forbid new allocations; reconciliation can record outcomes. Before root GC, every evaluation/reservation/plan/application and external outcome must be terminal beyond the replay horizon. Restore preserves root counters/reservations/plan items together and fences old worker generations; incomplete restore keeps dispatch closed.

### TX-R1-04 initial spaces

Owner configuration publishes immutable initial_space_policy revision plus ordered initial_space_item rows after checking all resources belong to the same tenant/Community and supported access kinds. Community configuration points to the chosen version. Onboarding start freezes that policy ID/revision into its submission alongside form/rules. Admission reads only frozen initial_space_item rows. For each resource, it creates admission_space_grant and AccessGrant under unique (tenant,submission,resource), then optional external Operation/outbox with independent membership confirmation. Restart reuses the frozen revision and existing grant links. Later configuration changes do not silently grant/withdraw previous cohort access. A request for another resource follows the separate access lifecycle.

### TX-R1-05 migration lifecycle

Plan creation writes MigrationPlan DRAFT and a bounded snapshot of migration_cohort rows from known observations, with explicit coverage_kind KNOWN_SUBSET and known_count. unknown_count may be NULL, never interpreted as zero. Snapshot ordinal is immutable and notice/grace dates are persisted. Start checks notification/grace/rights and CASes DRAFT→RUNNING with checkpoint ordinal0. Worker leases plan, checks RUNNING/current epoch, processes one cohort member transaction at a time, inserts unique migration_progress and any independent Operation, and advances checkpoint counts/ordinal atomically. Existing progress is reused after crash. An uncertain external effect is represented by that Operation UNKNOWN; member progress remains WAITING_EXTERNAL until adequate observation.

Pause CASes RUNNING→PAUSED and fences lease; no new unsent admission is dispatched from old lease. Already possible external sends remain separately reconciled. Resume rechecks rights and dates, CASes PAUSED→RUNNING and continues the committed checkpoint. Cancel/expiry stops new work and retains all completed/UNKNOWN records. Finish requires every snapshotted member terminal, totals match immutable cohort count and no pending member; it records COMPLETED with KNOWN_SUBSET coverage, never claims all Telegram users migrated. Failed members retain safe reason and reviewed retry; no false completion from unknown coverage. GC occurs only after plan terminal, dependent Operations resolved or explicitly retained, appeal/privacy/replay periods satisfied. Restore applies current migration state/lease fencing and all deletion/revocation watermarks before resume.



Community initial-space references point to same-tenant immutable policy revision and change only in TX-R1-04. Initial creation may publish an empty policy version1, so absence of defaults is explicit and restart-safe.



Pre-tenant bootstrap session is GLOBAL_OWNER, tenant_id NULL, protected global_owner_id set to the verified Identity; ordinary tenant sessions require tenant_id and no global_owner_id. It is accepted only from configured trusted provider assertion verification and is not a substitute BYOB audience. Permit admission stores canonical signed nomination/control-review claim digests and issuer trust-anchor version after independent verification, retaining restart-safe provenance without credential material. Unique nomination_id prevents a second permit from the same evidence. Revocation or trust-anchor invalidation blocks unconsumed permit/enrollment and requires new verified admission.


### TX-R1-06 stateful flood detector



Concrete selected storage interface, under chief delegated design authority: window is a fixed half-open UTC bucket [floor(observed_at/10s)*10s, start+10s). Trusted server receive time is observed_at for detector ordering; provider timestamps remain independent evidence and cannot rewrite closed windows. Threshold is more than5 distinct admitted observations in a10s bucket for one subject/resource. Detector inserts flood_observation once then locks/upserts flood_window and increments observed_count in the same transaction. Distinct identical texts count independently; duplicate event_id does not increment. At first crossing count6, insert one registered threshold fact tied to threshold_event_id and the detector consumer application; subsequent events update count without re-emitting the same bucket threshold. Root/evaluator authorization produces review intent, never a direct hidden sanction. Window boundaries at exact end belong to next bucket. Restart uses persisted bucket/count/event keys; no memory-only reset. Retain observations until their bucket expires plus inbox replay horizon so old duplicates cannot re-increment. Closed/expired-window replay is quarantined or ignored with safe reason; no backdated sanction.

Notification admission locks notification_suppression and checks server now>=next_eligible_at. On success write last_admitted_at, next_eligible_at=now+86400s and the single Operation/outbox in one transaction. Failure/UNKNOWN delivery retains suppression because sending may have occurred; a proven-unsent cancellation can be reconsidered only by explicit policy. Scope subject/Community/kind prevents other communities sharing a quota. Restore applies deletion/revocation before rebuilding counters or sending; cap per-window observations and reject overflow to review/quarantine instead of unbounded allocation. State retention for these bounded records is selected as replay horizon plus window/cooldown; no raw message content is stored. Full S4 cross-review must verify the same bucket clock and predicate input before final integration.

FloodWindow.threshold_event_id is NULL before count5→6. Crossing atomically allocates the fact ID, inserts its registered event and stores the pointer. Missing fact pointer before crossing is normal; the detector transaction inserts it atomically with the crossing. Each producer fact carries bucket start/end/count/threshold and references detector subject/resource without raw text.

For local-vs-external proof binding the selected branch is determined by the actual command effect plan, never a client discriminator. UNBOUND is permitted only before first consumption. A local mutation receipt uses subject/tenant scope and retains current visibility checks; EXTERNAL_OPERATION bindings remain retained when effect outcome is UNKNOWN.


## Current constraints and reference installation

```sql
ALTER TABLE community ADD CONSTRAINT community_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE resource ADD CONSTRAINT resource_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE bot_binding ADD CONSTRAINT bot_binding_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE binding_resource ADD CONSTRAINT binding_resource_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE tenant_subject ADD CONSTRAINT tenant_subject_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE session ADD CONSTRAINT session_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE capability_grant ADD CONSTRAINT capability_grant_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE team_invitation ADD CONSTRAINT team_invitation_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE approval ADD CONSTRAINT approval_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE operator_case ADD CONSTRAINT operator_case_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE community_membership ADD CONSTRAINT community_membership_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE form_version ADD CONSTRAINT form_version_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE onboarding_submission ADD CONSTRAINT onboarding_submission_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE attribution_touch ADD CONSTRAINT attribution_touch_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE access_request ADD CONSTRAINT access_request_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE access_grant ADD CONSTRAINT access_grant_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE membership_observation ADD CONSTRAINT membership_observation_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE rule_version ADD CONSTRAINT rule_version_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE moderation_restriction ADD CONSTRAINT moderation_restriction_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE ticket ADD CONSTRAINT ticket_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE ticket_message ADD CONSTRAINT ticket_message_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE inbox ADD CONSTRAINT inbox_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE idempotency_record ADD CONSTRAINT idempotency_record_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE operation ADD CONSTRAINT operation_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE outbox ADD CONSTRAINT outbox_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE operation_attempt ADD CONSTRAINT operation_attempt_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE causal_root ADD CONSTRAINT causal_root_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE rule_evaluation ADD CONSTRAINT rule_evaluation_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE audit_event ADD CONSTRAINT audit_event_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE privacy_watermark ADD CONSTRAINT privacy_watermark_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE export_job ADD CONSTRAINT export_job_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE plan ADD CONSTRAINT plan_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE entitlement_grant ADD CONSTRAINT entitlement_grant_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE entitlement ADD CONSTRAINT entitlement_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE quota_counter ADD CONSTRAINT quota_counter_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE event_record ADD CONSTRAINT event_record_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE read_projection ADD CONSTRAINT read_projection_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE interest_definition ADD CONSTRAINT interest_definition_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE community_preferences ADD CONSTRAINT community_preferences_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE owner_transfer ADD CONSTRAINT owner_transfer_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE correction_job ADD CONSTRAINT correction_job_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE entry_policy ADD CONSTRAINT entry_policy_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE privacy_store_ack ADD CONSTRAINT privacy_store_ack_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE mutation_receipt ADD CONSTRAINT mutation_receipt_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE consumer_application ADD CONSTRAINT consumer_application_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE evaluation_reservation ADD CONSTRAINT evaluation_reservation_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE evaluation_plan ADD CONSTRAINT evaluation_plan_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE effect_plan_item ADD CONSTRAINT effect_plan_item_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE initial_space_policy ADD CONSTRAINT initial_space_policy_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE initial_space_item ADD CONSTRAINT initial_space_item_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE admission_space_grant ADD CONSTRAINT admission_space_grant_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE migration_plan ADD CONSTRAINT migration_plan_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE migration_cohort ADD CONSTRAINT migration_cohort_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE migration_progress ADD CONSTRAINT migration_progress_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE migration_checkpoint ADD CONSTRAINT migration_checkpoint_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE flood_observation ADD CONSTRAINT flood_observation_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE flood_window ADD CONSTRAINT flood_window_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE notification_suppression ADD CONSTRAINT notification_suppression_tenant_key UNIQUE(tenant_id,id);
ALTER TABLE resource ADD CONSTRAINT resource_community_id_fk FOREIGN KEY (tenant_id,community_id) REFERENCES community(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE binding_resource ADD CONSTRAINT binding_resource_resource_id_fk FOREIGN KEY (tenant_id,resource_id) REFERENCES resource(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE binding_resource ADD CONSTRAINT binding_resource_binding_id_fk FOREIGN KEY (tenant_id,binding_id) REFERENCES bot_binding(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE capability_grant ADD CONSTRAINT capability_grant_resource_id_fk FOREIGN KEY (tenant_id,resource_id) REFERENCES resource(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE auth_challenge ADD CONSTRAINT auth_challenge_session_id_fk FOREIGN KEY (session_id) REFERENCES session(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE step_up_proof ADD CONSTRAINT step_up_proof_session_id_fk FOREIGN KEY (session_id) REFERENCES session(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE step_up_proof ADD CONSTRAINT step_up_proof_challenge_id_fk FOREIGN KEY (challenge_id) REFERENCES auth_challenge(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE step_up_proof ADD CONSTRAINT step_up_proof_operation_id_fk FOREIGN KEY (operation_id) REFERENCES operation(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE step_up_proof ADD CONSTRAINT step_up_proof_mutation_receipt_id_fk FOREIGN KEY (mutation_receipt_id) REFERENCES mutation_receipt(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE community_membership ADD CONSTRAINT community_membership_community_id_fk FOREIGN KEY (tenant_id,community_id) REFERENCES community(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE form_version ADD CONSTRAINT form_version_community_id_fk FOREIGN KEY (tenant_id,community_id) REFERENCES community(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE onboarding_submission ADD CONSTRAINT onboarding_submission_membership_id_fk FOREIGN KEY (tenant_id,membership_id) REFERENCES community_membership(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE onboarding_submission ADD CONSTRAINT onboarding_submission_form_version_id_fk FOREIGN KEY (tenant_id,form_version_id) REFERENCES form_version(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE access_request ADD CONSTRAINT access_request_resource_id_fk FOREIGN KEY (tenant_id,resource_id) REFERENCES resource(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE access_grant ADD CONSTRAINT access_grant_resource_id_fk FOREIGN KEY (tenant_id,resource_id) REFERENCES resource(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE access_grant ADD CONSTRAINT access_grant_request_id_fk FOREIGN KEY (tenant_id,request_id) REFERENCES access_request(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE membership_observation ADD CONSTRAINT membership_observation_resource_id_fk FOREIGN KEY (tenant_id,resource_id) REFERENCES resource(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE rule_version ADD CONSTRAINT rule_version_resource_id_fk FOREIGN KEY (tenant_id,resource_id) REFERENCES resource(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE moderation_restriction ADD CONSTRAINT moderation_restriction_resource_id_fk FOREIGN KEY (tenant_id,resource_id) REFERENCES resource(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE moderation_restriction ADD CONSTRAINT moderation_restriction_rule_version_id_fk FOREIGN KEY (tenant_id,rule_version_id) REFERENCES rule_version(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE ticket ADD CONSTRAINT ticket_resource_id_fk FOREIGN KEY (tenant_id,resource_id) REFERENCES resource(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE ticket_message ADD CONSTRAINT ticket_message_ticket_id_fk FOREIGN KEY (tenant_id,ticket_id) REFERENCES ticket(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE handle_reservation ADD CONSTRAINT handle_reservation_profile_id_fk FOREIGN KEY (profile_id) REFERENCES profile(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE inbox ADD CONSTRAINT inbox_binding_id_fk FOREIGN KEY (tenant_id,binding_id) REFERENCES bot_binding(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE operation ADD CONSTRAINT operation_resource_id_fk FOREIGN KEY (tenant_id,resource_id) REFERENCES resource(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE operation ADD CONSTRAINT operation_proof_id_fk FOREIGN KEY (proof_id) REFERENCES step_up_proof(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE outbox ADD CONSTRAINT outbox_operation_id_fk FOREIGN KEY (tenant_id,operation_id) REFERENCES operation(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE operation_attempt ADD CONSTRAINT operation_attempt_operation_id_fk FOREIGN KEY (tenant_id,operation_id) REFERENCES operation(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE rule_evaluation ADD CONSTRAINT rule_evaluation_rule_version_id_fk FOREIGN KEY (tenant_id,rule_version_id) REFERENCES rule_version(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE rule_evaluation ADD CONSTRAINT rule_evaluation_root_id_fk FOREIGN KEY (tenant_id,root_id) REFERENCES causal_root(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE rule_evaluation ADD CONSTRAINT rule_evaluation_plan_id_fk FOREIGN KEY (tenant_id,plan_id) REFERENCES plan(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE rule_evaluation ADD CONSTRAINT rule_evaluation_reservation_id_fk FOREIGN KEY (tenant_id,reservation_id) REFERENCES evaluation_reservation(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE entitlement_grant ADD CONSTRAINT entitlement_grant_resource_id_fk FOREIGN KEY (tenant_id,resource_id) REFERENCES resource(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE entitlement_grant ADD CONSTRAINT entitlement_grant_plan_id_fk FOREIGN KEY (tenant_id,plan_id) REFERENCES plan(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE entitlement ADD CONSTRAINT entitlement_plan_id_fk FOREIGN KEY (tenant_id,plan_id) REFERENCES plan(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE entitlement ADD CONSTRAINT entitlement_grant_id_fk FOREIGN KEY (tenant_id,grant_id) REFERENCES entitlement_grant(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE event_record ADD CONSTRAINT event_record_root_id_fk FOREIGN KEY (tenant_id,root_id) REFERENCES causal_root(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE interest_definition ADD CONSTRAINT interest_definition_community_id_fk FOREIGN KEY (tenant_id,community_id) REFERENCES community(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE community_preferences ADD CONSTRAINT community_preferences_community_id_fk FOREIGN KEY (tenant_id,community_id) REFERENCES community(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE correction_job ADD CONSTRAINT correction_job_watermark_id_fk FOREIGN KEY (tenant_id,watermark_id) REFERENCES privacy_watermark(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE browser_flow ADD CONSTRAINT browser_flow_session_id_fk FOREIGN KEY (session_id) REFERENCES session(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE browser_flow ADD CONSTRAINT browser_flow_challenge_id_fk FOREIGN KEY (challenge_id) REFERENCES auth_challenge(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE profile_deletion_job ADD CONSTRAINT profile_deletion_job_profile_id_fk FOREIGN KEY (profile_id) REFERENCES profile(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE profile_deletion_job ADD CONSTRAINT profile_deletion_job_watermark_id_fk FOREIGN KEY (watermark_id) REFERENCES privacy_watermark(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE entry_policy ADD CONSTRAINT entry_policy_community_id_fk FOREIGN KEY (tenant_id,community_id) REFERENCES community(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE privacy_store_ack ADD CONSTRAINT privacy_store_ack_watermark_id_fk FOREIGN KEY (tenant_id,watermark_id) REFERENCES privacy_watermark(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE bootstrap_permit ADD CONSTRAINT bootstrap_permit_enrollment_id_fk FOREIGN KEY (enrollment_id) REFERENCES factor_enrollment(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE factor_enrollment ADD CONSTRAINT factor_enrollment_session_id_fk FOREIGN KEY (session_id) REFERENCES session(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE factor_enrollment ADD CONSTRAINT factor_enrollment_challenge_id_fk FOREIGN KEY (challenge_id) REFERENCES auth_challenge(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE factor_enrollment ADD CONSTRAINT factor_enrollment_permit_id_fk FOREIGN KEY (permit_id) REFERENCES bootstrap_permit(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE factor_enrollment ADD CONSTRAINT factor_enrollment_recovery_authorization_id_fk FOREIGN KEY (recovery_authorization_id) REFERENCES recovery_authorization(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE recovery_authorization ADD CONSTRAINT recovery_authorization_enrollment_id_fk FOREIGN KEY (enrollment_id) REFERENCES factor_enrollment(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE evaluation_reservation ADD CONSTRAINT evaluation_reservation_root_id_fk FOREIGN KEY (tenant_id,root_id) REFERENCES causal_root(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE evaluation_reservation ADD CONSTRAINT evaluation_reservation_evaluation_id_fk FOREIGN KEY (tenant_id,evaluation_id) REFERENCES rule_evaluation(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE evaluation_plan ADD CONSTRAINT evaluation_plan_evaluation_id_fk FOREIGN KEY (tenant_id,evaluation_id) REFERENCES rule_evaluation(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE evaluation_plan ADD CONSTRAINT evaluation_plan_reservation_id_fk FOREIGN KEY (tenant_id,reservation_id) REFERENCES evaluation_reservation(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE effect_plan_item ADD CONSTRAINT effect_plan_item_operation_id_fk FOREIGN KEY (tenant_id,operation_id) REFERENCES operation(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE effect_plan_item ADD CONSTRAINT effect_plan_item_plan_id_fk FOREIGN KEY (tenant_id,plan_id) REFERENCES evaluation_plan(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE initial_space_policy ADD CONSTRAINT initial_space_policy_community_id_fk FOREIGN KEY (tenant_id,community_id) REFERENCES community(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE initial_space_item ADD CONSTRAINT initial_space_item_resource_id_fk FOREIGN KEY (tenant_id,resource_id) REFERENCES resource(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE admission_space_grant ADD CONSTRAINT admission_space_grant_resource_id_fk FOREIGN KEY (tenant_id,resource_id) REFERENCES resource(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE migration_plan ADD CONSTRAINT migration_plan_community_id_fk FOREIGN KEY (tenant_id,community_id) REFERENCES community(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE migration_cohort ADD CONSTRAINT migration_cohort_plan_id_fk FOREIGN KEY (tenant_id,plan_id) REFERENCES migration_plan(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE migration_progress ADD CONSTRAINT migration_progress_operation_id_fk FOREIGN KEY (tenant_id,operation_id) REFERENCES operation(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE migration_progress ADD CONSTRAINT migration_progress_plan_id_fk FOREIGN KEY (tenant_id,plan_id) REFERENCES migration_plan(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE migration_progress ADD CONSTRAINT migration_progress_cohort_id_fk FOREIGN KEY (tenant_id,cohort_id) REFERENCES migration_cohort(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE migration_checkpoint ADD CONSTRAINT migration_checkpoint_plan_id_fk FOREIGN KEY (tenant_id,plan_id) REFERENCES migration_plan(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE flood_observation ADD CONSTRAINT flood_observation_resource_id_fk FOREIGN KEY (tenant_id,resource_id) REFERENCES resource(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE flood_window ADD CONSTRAINT flood_window_resource_id_fk FOREIGN KEY (tenant_id,resource_id) REFERENCES resource(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE notification_suppression ADD CONSTRAINT notification_suppression_community_id_fk FOREIGN KEY (tenant_id,community_id) REFERENCES community(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE notification_suppression ADD CONSTRAINT notification_suppression_operation_id_fk FOREIGN KEY (tenant_id,operation_id) REFERENCES operation(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
CREATE UNIQUE INDEX consumer_once ON consumer_application(tenant_id,consumer_id,event_id);
CREATE UNIQUE INDEX evaluation_once ON rule_evaluation(tenant_id,rule_version_id,event_id,mode);
CREATE UNIQUE INDEX reservation_once ON evaluation_reservation(tenant_id,evaluation_id);
CREATE UNIQUE INDEX evaluation_plan_once ON evaluation_plan(tenant_id,evaluation_id);
CREATE UNIQUE INDEX plan_item_once ON effect_plan_item(tenant_id,plan_id,item_ordinal);
CREATE UNIQUE INDEX inbox_once ON inbox(binding_id,provider_event_id);
CREATE UNIQUE INDEX handle_global ON handle_reservation(normalized_handle);
CREATE UNIQUE INDEX registry_once ON command_registration(command_name,contract_version);
CREATE UNIQUE INDEX preferences_once ON community_preferences(tenant_id,community_id,subject_id);
CREATE UNIQUE INDEX member_once ON community_membership(tenant_id,community_id,subject_id);
CREATE UNIQUE INDEX migration_member_once ON migration_cohort(tenant_id,plan_id,subject_id,entry_generation);
CREATE UNIQUE INDEX migration_progress_once ON migration_progress(tenant_id,plan_id,cohort_id);
CREATE UNIQUE INDEX migration_checkpoint_once ON migration_checkpoint(tenant_id,plan_id);
CREATE UNIQUE INDEX initial_item_once ON initial_space_item(tenant_id,policy_id,policy_revision,resource_id);
CREATE UNIQUE INDEX admission_grant_once ON admission_space_grant(tenant_id,submission_id,resource_id);
CREATE UNIQUE INDEX flood_event_once ON flood_observation(tenant_id,resource_id,event_id);
CREATE UNIQUE INDEX flood_bucket_once ON flood_window(tenant_id,resource_id,subject_id,window_start);
CREATE UNIQUE INDEX notification_once ON notification_suppression(tenant_id,community_id,subject_id,notification_kind);
CREATE UNIQUE INDEX bootstrap_nomination_once ON bootstrap_permit(nomination_id);
CREATE UNIQUE INDEX proof_operation_once ON step_up_proof(operation_id) WHERE operation_id IS NOT NULL;
CREATE UNIQUE INDEX proof_receipt_once ON step_up_proof(mutation_receipt_id) WHERE mutation_receipt_id IS NOT NULL;
CREATE UNIQUE INDEX proof_challenge_once ON step_up_proof(challenge_id);
CREATE UNIQUE INDEX active_bot_once ON bot_binding(provider_bot_id) WHERE state='ACTIVE';
CREATE UNIQUE INDEX effect_once ON outbox(tenant_id,effect_key);
CREATE UNIQUE INDEX privacy_ack_exact ON privacy_store_ack(scope_kind,COALESCE(tenant_id,''),COALESCE(global_owner_id,''),watermark_id,watermark_revision,target_kind,target_id,target_revision,subsystem,store_id,store_generation,COALESCE(projection_kind,''));
ALTER TABLE privacy_watermark ADD CONSTRAINT privacy_watermark_scope_xor CHECK ((scope_kind='TENANT' AND tenant_id IS NOT NULL AND global_owner_id IS NULL) OR (scope_kind='GLOBAL_OWNER' AND tenant_id IS NULL AND global_owner_id IS NOT NULL));
ALTER TABLE privacy_store_ack ADD CONSTRAINT privacy_store_ack_scope_xor CHECK ((scope_kind='TENANT' AND tenant_id IS NOT NULL AND global_owner_id IS NULL) OR (scope_kind='GLOBAL_OWNER' AND tenant_id IS NULL AND global_owner_id IS NOT NULL));
ALTER TABLE session ADD CONSTRAINT session_scope_xor CHECK ((scope_kind='TENANT' AND tenant_id IS NOT NULL AND global_owner_id IS NULL) OR (scope_kind='GLOBAL_OWNER' AND tenant_id IS NULL AND global_owner_id IS NOT NULL));
ALTER TABLE step_up_proof ADD CONSTRAINT proof_binding_xor CHECK ((state='ACTIVE' AND binding_kind='UNBOUND' AND operation_id IS NULL AND mutation_receipt_id IS NULL) OR (state='BOUND' AND ((binding_kind='LOCAL_MUTATION' AND mutation_receipt_id IS NOT NULL AND operation_id IS NULL) OR (binding_kind='EXTERNAL_OPERATION' AND operation_id IS NOT NULL AND mutation_receipt_id IS NULL))) OR state IN ('EXPIRED','REVOKED'));
```

All deferred references validate before commit. Polymorphic target_kind/target_id and generic audit aggregate references resolve through the registered typed owner port inside the same transaction, never arbitrary table names. Same-tenant composite FKs apply where both records have tenant scope; global references additionally verify tagged global owner through Identity authority. Supporting positive epoch/revision and bounded ID checks are in current CREATE definitions. Lease fencing starts at1; unused counters may be0.

```sql
ALTER TABLE community ADD CONSTRAINT community_primary_resource_fk FOREIGN KEY(tenant_id,primary_resource_id) REFERENCES resource(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE community ADD CONSTRAINT community_entry_policy_fk FOREIGN KEY(tenant_id,entry_policy_id) REFERENCES entry_policy(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE community ADD CONSTRAINT community_initial_policy_fk FOREIGN KEY(tenant_id,initial_space_policy_id) REFERENCES initial_space_policy(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE initial_space_item ADD CONSTRAINT initial_item_policy_fk FOREIGN KEY(tenant_id,policy_id) REFERENCES initial_space_policy(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE onboarding_submission ADD CONSTRAINT frozen_initial_policy_fk FOREIGN KEY(tenant_id,initial_space_policy_id) REFERENCES initial_space_policy(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE admission_space_grant ADD CONSTRAINT frozen_admission_policy_fk FOREIGN KEY(tenant_id,policy_id) REFERENCES initial_space_policy(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE admission_space_grant ADD CONSTRAINT admission_access_grant_fk FOREIGN KEY(tenant_id,access_grant_id) REFERENCES access_grant(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE effect_plan_item ADD CONSTRAINT effect_item_outbox_fk FOREIGN KEY(tenant_id,outbox_id) REFERENCES outbox(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
CREATE UNIQUE INDEX permit_enrollment_once ON bootstrap_permit(enrollment_id) WHERE enrollment_id IS NOT NULL;
CREATE UNIQUE INDEX recovery_enrollment_once ON recovery_authorization(enrollment_id) WHERE enrollment_id IS NOT NULL;
CREATE UNIQUE INDEX local_receipt_once ON mutation_receipt(actor_id,command_id,intent_id);
CREATE INDEX delivery_due ON outbox(state,lease_until,id);
CREATE INDEX pending_operations ON operation(tenant_id,state,deadline,id);
CREATE INDEX migration_worker_due ON migration_plan(tenant_id,state,lease_until,id);
CREATE INDEX privacy_pending ON privacy_watermark(scope_kind,effective_at,id);
```

Versioned configuration references include the selected revision check in the owner port; plain FK establishes identity while revision equality and immutable publication establish interpretation. Same policy ID/revision cannot mutate its ordered item list. Every nonnullable foreign identity is checked against its matching typed record before commit, including protected global identity references not represented by tenant composite FKs.

General mutation transaction writes exactly its aggregate CAS, typed immutable event, redacted audit and idempotency receipt; required dependent rows are listed in TX-R1-01…06. Append-only ingress/evidence uses unique source identity and payload digest rather than fabricated mutable state. Read-only queries use scoped consistent snapshots and current visibility; cached projection never authorizes. Retention is selected shared Q-13 schedule: draft7d, attribution90d after exit/replacement, diagnostics14d, tickets/restrictions90d after appeal expiry, backup30d, operation/attempt30d after closure, security audit90d, privacy ledger at least37d and all still-referenced restore horizons. Cleanup24h is an objective, failure preserves denial and progress. Legal/personnel proofs remain operational inputs and cannot be fabricated by this design selection.

Root event budget is a third independent counter: causal_root.max_events/reserved_events plus evaluation_reservation.event_units. Compute-before-reserve calculates full descendant event count; the same root-lock transaction checks reserved_compute_units+compute_units<=max_compute_units, intents_reserved+action_units<=intent_limit and reserved_events+event_units<=max_events before committing all three charges with plan. An action/event budget failure commits no action/event allocation or plan, but measured compute is debited by the terminal receipt protocol below. Replay evaluation identity reuses one reservation and never charges twice.

Admission grant uniqueness is canonical (tenant_id, submission_id, resource_id). A submission freezes exactly one membership episode (membership_id plus entry_generation from the immutable admission attempt) and one initial policy ID/revision. The internal semantic key (membership episode, frozen policy revision, resource) resolves to that unique submission before grant admission. Resuming/retrying an episode reuses its submission; creation of a second submission for the same admission episode/policy is rejected by the owner-port lock and unique episode admission receipt. Form correction creates revisions of the same submission, not another initial-space grant generation. A genuine reentry increments entry_generation and creates a new admission episode; it never revives an old revoked grant. This equivalence is required in the initial-admission transaction and its walkthrough.

Admission outcome_code is GRANTED or DENIED. GRANTED requires nonnull access_grant_id and NULL denial_reason; DENIED requires NULL grant and safe denial_reason RESOURCE_REMOVED, INELIGIBLE or UNSUPPORTED_ROUTE. Both persist under the same unique admission key and are returned on replay. Denial creates no AccessGrant or external Operation. The matching CHECK is enforced before commit. Global ACK admission must always compare watermark.scope_kind/global_owner_id/target/revision exactly through the Identity-owned storage port because NULL tenant composite FK alone does not enforce global ownership.

```sql
ALTER TABLE admission_space_grant ADD CONSTRAINT admission_result_xor CHECK
 ((outcome_code='GRANTED' AND access_grant_id IS NOT NULL AND denial_reason IS NULL)
 OR (outcome_code='DENIED' AND access_grant_id IS NULL AND denial_reason IN ('RESOURCE_REMOVED','INELIGIBLE','UNSUPPORTED_ROUTE')));
```


### Terminal compute debit for NO_MATCH and STOPPED

Every EXECUTE evaluation identity (tenant,rule_version,event,mode) has one evaluation_reservation, including NO_MATCH and STOPPED. compute_units stores actual bounded metered work, action_units/event_units are0 when no committed plan, committed_plan_id is NULL. Under root row lock compute_debited=min(compute_units,max(0,max_compute_units-reserved_compute_units)). Increment reserved_compute_units by compute_debited and atomically write evaluation terminal outcome, reservation state NO_MATCH or STOPPED, compute_debited and commit receipt. This debit commits even when action/event quota, recursion, kill switch or compute budget stops planning. Counters never exceed maximum; measured compute may exceed remaining quota only within bounded evaluator stop granularity. No action/event reservation or outbox is produced on these branches.

Successful planning writes reservation COMMITTED with actual compute_debited and full action/event allocations in one transaction. Duplicate same evaluation identity returns its terminal receipt without recomputing/debiting or emitting a plan. Concurrent root CAS loser reloads remaining compute and derives its capped debit once under the unique evaluation reservation; it cannot charge the same identity again. A worker that crashed before any durable terminal receipt may recompute under a fenced lease, but its unique final receipt charges once; hard per-attempt evaluator budget bounds this unavoidable repeated work. Restore retains terminal evaluation/reservation/root debit atomically. GC retains these identities for the replay horizon. PREVIEW applies the same per-attempt input/complexity/compute limits with a local meter only. It creates no durable runtime reservation, root debit, plan, Operation or outbox. Its safe diagnostic result may be recorded independently without charging runtime root counters.

MigrationPlan.expires_at freezes the owner-selected plan expiry at creation; migration_epoch starts1 and increments on pause/resume/cancel/expiry, fenced workers must match it in addition to lease fence. MigrationCohort.entry_generation freezes membership.entry_generation at snapshot. Unique member identity is tenant/plan/subject/entry_generation; a later reentry generation is not silently included. Existing cohort_id progress links identify that frozen episode. Member processing rechecks current generation and records SKIPPED_CHANGED_EPISODE without grant if it differs.

InitialSpacePolicy publication always creates a new opaque policy ID at version1 with immutable ordered item rows. Community pointer CAS selects the new ID/revision1. Previously published policy headers and items remain unchanged and available to frozen submissions. SUPERSEDED is a current-pointer read projection, not an update that destroys the referenced version. Explicit safety revocation, if required by current authority, denies admission with a recorded per-resource reason; it never substitutes new defaults silently. All policy_id/policy_revision references therefore resolve a stable immutable row snapshot without a composite mutable revision history.
