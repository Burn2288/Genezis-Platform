# 09. Authoritative storage and transactions · D2 correction R1

This v2 specification supersedes v1 storage definitions. The dictionary and entity schemas define one current field set. SQL below is the complete document-only PostgreSQL design selected by the chief engineer under owner delegation; it is not an executed migration. Numeric design values are selected delegated design choices, not claims of owner personal selection or legal approval. Deployment identities/credentials and legal determinations remain typed future operational inputs.

All IDs are opaque strings1–128, versions/revisions positive integers, times UTC instants. SQL NULL denotes absent; UNKNOWN is an explicit external outcome. Client selectors never supply authority. Every owner port derives actor/tenant/global identity from verified context. JSONB is validated by closed referenced schemas; unknown/unversioned payloads fail admission. Secret material remains in custody and never appears in exported rows or common logs.

[DATA_DICTIONARY](DATA_DICTIONARY.csv) is the field inventory. [INTERNAL_PROTOCOLS](INTERNAL_PROTOCOLS.json) defines trusted writers; public Registry contracts remain their own authority gates. This document's current DDL replaces all ancestor CREATE/ALTER candidates. A future migration compares source schema version, validates/backfills before cutover and explicitly fences old writers. Current named CREATE/ALTER/index blocks below form one design; ancestor ad-hoc candidates are not competing migration scripts. SQL execution/compilation remains NOT_RUN.

## Complete current DDL

```sql
CREATE TABLE tenant (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 name text NOT NULL,
 state text NOT NULL,
 policy_epoch bigint NOT NULL,
 owner_subject_id varchar(128) NOT NULL CHECK(owner_subject_id IS NULL OR length(owner_subject_id) BETWEEN 1 AND 128),
 ownership_epoch bigint NOT NULL,
 default_locale text NOT NULL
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
 entry_policy_revision bigint NOT NULL,
 initial_space_policy_id varchar(128) NOT NULL CHECK(initial_space_policy_id IS NULL OR length(initial_space_policy_id) BETWEEN 1 AND 128),
 initial_space_policy_revision bigint NOT NULL,
 description text NOT NULL
);

CREATE TABLE resource (
 id varchar(128) NOT NULL PRIMARY KEY CHECK (length(id)<=128),
 version bigint NOT NULL CHECK (version>=1),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK (length(tenant_id)<=128),
 community_id varchar(128) NOT NULL CHECK (length(community_id)<=128),
 kind text NOT NULL CHECK (kind IN ('APP_SECTION','BASIC_GROUP','SUPERGROUP','FORUM_TOPIC','PRIVATE_CHAT','CHANNEL','DISCUSSION','UNVERIFIED_TELEGRAM')),
 provider_chat_id text CHECK (length(provider_chat_id)<=2048),
 state text NOT NULL CHECK (state IN ('ACTIVE','DISABLED','STAGED')),
 name text NOT NULL CHECK (length(name)<=2048),
 control_evidence_id text CHECK (length(control_evidence_id)<=128)
);

CREATE TABLE resource_control_attempt (
 id text NOT NULL PRIMARY KEY CHECK (length(id)<=128),
 version bigint NOT NULL CHECK (version>=1),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id text NOT NULL CHECK (length(tenant_id)<=128),
 resource_id text NOT NULL CHECK (length(resource_id)<=128),
 actor_id text NOT NULL CHECK (length(actor_id)<=128),
 provider_binding_id text NOT NULL CHECK (length(provider_binding_id)<=128),
 original_request_id text NOT NULL CHECK (length(original_request_id)<=128),
 source_kind text NOT NULL CHECK (source_kind IN ('CANDIDATE_TOKEN','EXISTING_BINDING')),
 binding_id text CHECK (length(binding_id)<=128),
 binding_version bigint CHECK (binding_version>=1),
 binding_epoch bigint CHECK (binding_epoch>=1),
 credential_epoch bigint CHECK (credential_epoch>=1),
 expected_resource_version bigint NOT NULL CHECK (expected_resource_version>=1),
 policy_epoch bigint NOT NULL CHECK (policy_epoch>=1),
 session_id text NOT NULL CHECK (length(session_id)<=128),
 session_epoch bigint NOT NULL CHECK (session_epoch>=1),
 identity_epoch bigint NOT NULL CHECK (identity_epoch>=1),
 privacy_epoch bigint NOT NULL CHECK (privacy_epoch>=1),
 proof_id text NOT NULL CHECK (length(proof_id)<=128),
 mutation_receipt_id text NOT NULL CHECK (length(mutation_receipt_id)<=128),
 semantic_mac text NOT NULL,
 mac_key_version bigint NOT NULL CHECK (mac_key_version>=1),
 selected_chat_id text NOT NULL CHECK (length(selected_chat_id)<=21),
 deadline timestamptz NOT NULL,
 fencing_token bigint NOT NULL CHECK (fencing_token>=1),
 state text NOT NULL CHECK (state IN ('PENDING','VERIFIED','REJECTED','UNKNOWN','EXPIRED','REVOKED')),
 reason_code text NOT NULL CHECK (length(reason_code)<=128),
 evidence_id text CHECK (length(evidence_id)<=128),
 provider_binding_version bigint NOT NULL CHECK (provider_binding_version>=1),
 actor_provider_id text NOT NULL CHECK (length(actor_provider_id)<=21)
);

CREATE TABLE resource_control_evidence (
 id text NOT NULL PRIMARY KEY CHECK (length(id)<=128),
 version bigint NOT NULL CHECK (version>=1),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id text NOT NULL CHECK (length(tenant_id)<=128),
 resource_id text NOT NULL CHECK (length(resource_id)<=128),
 attempt_id text NOT NULL CHECK (length(attempt_id)<=128),
 provider_binding_id text NOT NULL CHECK (length(provider_binding_id)<=128),
 actor_provider_id text NOT NULL CHECK (length(actor_provider_id)<=21),
 provider_bot_id text NOT NULL CHECK (length(provider_bot_id)<=21),
 provider_chat_id text NOT NULL CHECK (length(provider_chat_id)<=21),
 kind text NOT NULL CHECK (kind IN ('BASIC_GROUP','SUPERGROUP','CHANNEL')),
 binding_id text CHECK (length(binding_id)<=128),
 binding_epoch bigint CHECK (binding_epoch>=1),
 credential_epoch bigint CHECK (credential_epoch>=1),
 policy_epoch bigint NOT NULL CHECK (policy_epoch>=1),
 identity_epoch bigint NOT NULL CHECK (identity_epoch>=1),
 privacy_epoch bigint NOT NULL CHECK (privacy_epoch>=1),
 observed_at timestamptz NOT NULL,
 expires_at timestamptz NOT NULL,
 state text NOT NULL CHECK (state IN ('VERIFIED','EXPIRED','REVOKED')),
 actor_control text NOT NULL CHECK (actor_control IN ('CREATOR','ADMIN_MANAGE_AND_INVITE')),
 bot_rights jsonb NOT NULL,
 adapter_receipt_digest text NOT NULL,
 provider_binding_version bigint NOT NULL CHECK (provider_binding_version>=1)
);

CREATE TABLE bot_binding (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 provider_bot_id text NOT NULL,
 secret_ref text NOT NULL,
 binding_epoch bigint NOT NULL,
 credential_epoch bigint NOT NULL,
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
 identity_epoch bigint NOT NULL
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
 subject_epoch bigint NOT NULL,
 state text NOT NULL
);

CREATE TABLE session (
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
 membership_epoch bigint,
 session_epoch bigint NOT NULL,
 binding_epoch bigint,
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
 id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id)<=128),
 version bigint NOT NULL CHECK (version>=1),
 created_at timestamptz NOT NULL CHECK (created_at IS NULL OR isfinite(created_at)),
 updated_at timestamptz NOT NULL CHECK (updated_at IS NULL OR isfinite(updated_at)),
 tenant_id varchar(128) NOT NULL CHECK (tenant_id IS NULL OR length(tenant_id)<=128),
 membership_id varchar(128) NOT NULL CHECK (membership_id IS NULL OR length(membership_id)<=128),
 form_version_id varchar(128) NOT NULL CHECK (form_version_id IS NULL OR length(form_version_id)<=128),
 rules_version bigint NOT NULL CHECK (rules_version>=1),
 answers jsonb,
 submitted_at timestamptz CHECK (submitted_at IS NULL OR isfinite(submitted_at)),
 state text NOT NULL CHECK (state IN ('DELETED','DELETION_PENDING','EXPIRED','IN_PROGRESS','SUBMITTED')),
 initial_space_policy_id varchar(128) NOT NULL CHECK (initial_space_policy_id IS NULL OR length(initial_space_policy_id)<=128),
 initial_space_policy_revision bigint NOT NULL CHECK (initial_space_policy_revision>=0),
 last_written_at timestamptz NOT NULL CHECK (last_written_at IS NULL OR isfinite(last_written_at)),
 draft_expires_at timestamptz NOT NULL CHECK (draft_expires_at IS NULL OR isfinite(draft_expires_at)),
 entry_generation bigint NOT NULL CHECK (entry_generation>=1),
 reused_from_submission_id text CHECK (reused_from_submission_id IS NULL OR length(reused_from_submission_id)<=128)
);

CREATE TABLE attribution_touch (
 id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id)<=128),
 version bigint NOT NULL CHECK (version>=1),
 created_at timestamptz NOT NULL CHECK (created_at IS NULL OR isfinite(created_at)),
 updated_at timestamptz NOT NULL CHECK (updated_at IS NULL OR isfinite(updated_at)),
 tenant_id varchar(128) NOT NULL CHECK (tenant_id IS NULL OR length(tenant_id)<=128),
 submission_id varchar(128) NOT NULL CHECK (submission_id IS NULL OR length(submission_id)<=128),
 observed_invite text CHECK (observed_invite IS NULL OR length(observed_invite)<=2048),
 campaign_id varchar(128) CHECK (campaign_id IS NULL OR length(campaign_id)<=128),
 self_report jsonb,
 evidence_quality text NOT NULL CHECK (evidence_quality IS NULL OR length(evidence_quality)<=2048),
 observed_at timestamptz NOT NULL CHECK (observed_at IS NULL OR isfinite(observed_at)),
 membership_id text NOT NULL CHECK (membership_id IS NULL OR length(membership_id)<=128),
 entry_generation bigint NOT NULL CHECK (entry_generation>=1),
 campaign_revision bigint CHECK (campaign_revision>=1)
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
 binding_epoch bigint NOT NULL,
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
 id varchar(128) NOT NULL PRIMARY KEY CHECK (length(id)<=128),
 version bigint NOT NULL CHECK (version>=1),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK (length(tenant_id)<=128),
 subject_id varchar(128) NOT NULL CHECK (length(subject_id)<=128),
 resource_id varchar(128) NOT NULL CHECK (length(resource_id)<=128),
 assignee_id varchar(128) CHECK (length(assignee_id)<=128),
 related_restriction_id varchar(128) CHECK (length(related_restriction_id)<=128),
 state text NOT NULL CHECK (state IN ('ASSIGNED','CLOSED','IN_REVIEW','OPEN','RESOLVED')),
 kind text NOT NULL CHECK (kind IN ('HELP','COMPLAINT','APPEAL')),
 target_queue_id text CHECK (length(target_queue_id)<=128),
 review_decision text CHECK (review_decision IN ('UPHOLD','CHANGE','LIFT')),
 review_reason text CHECK (length(review_reason)<=128),
 participant_outcome text CHECK (length(participant_outcome)<=500),
 resolution_outcome text CHECK (resolution_outcome IN ('ANSWERED','UPHELD','MODIFY','REVOKE')),
 resolved_at timestamptz,
 closed_at timestamptz,
 operation_id text CHECK (length(operation_id)<=128),
 diagnostic_links jsonb NOT NULL
);

CREATE TABLE ticket_message (
 id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id)<=128),
 version bigint NOT NULL CHECK (version>=1),
 created_at timestamptz NOT NULL CHECK (created_at IS NULL OR isfinite(created_at)),
 updated_at timestamptz NOT NULL CHECK (updated_at IS NULL OR isfinite(updated_at)),
 tenant_id varchar(128) NOT NULL CHECK (tenant_id IS NULL OR length(tenant_id)<=128),
 ticket_id varchar(128) NOT NULL CHECK (ticket_id IS NULL OR length(ticket_id)<=128),
 author_id varchar(128) NOT NULL CHECK (author_id IS NULL OR length(author_id)<=128),
 body text CHECK (body IS NULL OR length(body)<=2048),
 visibility text NOT NULL CHECK (visibility IN ('PUBLIC','STAFF_ONLY'))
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
 privacy_epoch bigint NOT NULL,
 deletion_requested_at timestamptz,
 deletion_completed_at timestamptz,
 published_fields jsonb NOT NULL
);

CREATE TABLE handle_reservation (
 id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id)<=128),
 version bigint NOT NULL CHECK (version>=1),
 created_at timestamptz NOT NULL CHECK (created_at IS NULL OR isfinite(created_at)),
 updated_at timestamptz NOT NULL CHECK (updated_at IS NULL OR isfinite(updated_at)),
 normalized_handle text NOT NULL CHECK (normalized_handle IS NULL OR length(normalized_handle)<=2048),
 namespace_version bigint NOT NULL CHECK (namespace_version>=0),
 owner_identity_id varchar(128) CHECK (owner_identity_id IS NULL OR length(owner_identity_id)<=128),
 profile_id varchar(128) CHECK (profile_id IS NULL OR length(profile_id)<=128),
 generation bigint NOT NULL CHECK (generation>=1),
 cooldown_until timestamptz CHECK (cooldown_until IS NULL OR isfinite(cooldown_until)),
 review_state text NOT NULL CHECK (review_state IS NULL OR length(review_state)<=2048),
 state text NOT NULL CHECK (state IN ('AVAILABLE','COOLDOWN','REISSUE_ELIGIBLE','RESERVED')),
 reviewed_by_identity_id text CHECK (reviewed_by_identity_id IS NULL OR length(reviewed_by_identity_id)<=128),
 reviewed_at timestamptz CHECK (reviewed_at IS NULL OR isfinite(reviewed_at))
);

CREATE TABLE inbox (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 binding_id varchar(128) NOT NULL CHECK(binding_id IS NULL OR length(binding_id) BETWEEN 1 AND 128),
 provider_event_id text NOT NULL,
 binding_epoch bigint NOT NULL,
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
 target_key text,
 client_key text NOT NULL,
 payload_digest text NOT NULL,
 result jsonb,
 expires_at timestamptz NOT NULL,
 state text NOT NULL,
 scope_kind text NOT NULL,
 global_owner_id varchar(128),
 contract_version bigint NOT NULL CHECK(contract_version>0)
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
 binding_epoch bigint NOT NULL,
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
 id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id)<=128),
 version bigint NOT NULL CHECK (version>=1),
 created_at timestamptz NOT NULL CHECK (created_at IS NULL OR isfinite(created_at)),
 updated_at timestamptz NOT NULL CHECK (updated_at IS NULL OR isfinite(updated_at)),
 tenant_id varchar(128) NOT NULL CHECK (tenant_id IS NULL OR length(tenant_id)<=128),
 subject_id varchar(128) NOT NULL CHECK (subject_id IS NULL OR length(subject_id)<=128),
 requested_scope jsonb NOT NULL,
 artifact_ref text CHECK (artifact_ref IS NULL OR length(artifact_ref)<=2048),
 expires_at timestamptz CHECK (expires_at IS NULL OR isfinite(expires_at)),
 state text NOT NULL CHECK (state IN ('EXPIRED','QUEUED','READY','FAILED')),
 artifact_sha256 text,
 failure_code text CHECK (failure_code IN ('BUILD_FAILED','EXPORT_TOO_LARGE','SOURCE_UNAVAILABLE'))
);

CREATE TABLE plan (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 plan_code text NOT NULL,
 policy_revision bigint NOT NULL,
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
 privacy_epoch bigint NOT NULL,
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
 source_ownership_epoch bigint NOT NULL,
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
 applied_revision bigint NOT NULL,
 acknowledged_at timestamptz NOT NULL,
 required_revision bigint NOT NULL,
 manifest_digest text NOT NULL,
 projection_kind text,
 watermark_revision bigint NOT NULL,
 target_revision bigint NOT NULL,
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
 state text NOT NULL,
 admission_kind text NOT NULL,
 invited_permit_id varchar(128)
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
 id varchar(128) NOT NULL PRIMARY KEY CHECK (length(id)<=128),
 version bigint NOT NULL CHECK (version>=1),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK (length(tenant_id)<=128),
 root_id varchar(128) NOT NULL CHECK (length(root_id)<=128),
 evaluation_id varchar(128) NOT NULL CHECK (length(evaluation_id)<=128),
 compute_units bigint NOT NULL CHECK (compute_units=10000),
 action_units bigint NOT NULL CHECK (action_units>=0),
 state text NOT NULL CHECK (state IN ('CLOSED','COMMITTED','RESERVED')),
 lease_owner varchar(128) CHECK (length(lease_owner)<=128),
 lease_until timestamptz,
 fencing_token bigint NOT NULL CHECK (fencing_token>=0),
 committed_plan_id varchar(128) CHECK (length(committed_plan_id)<=128),
 expires_at timestamptz NOT NULL,
 event_units bigint NOT NULL CHECK (event_units>=0),
 compute_debited bigint NOT NULL CHECK (compute_debited>=0),
 compute_upper_bound bigint NOT NULL CHECK (compute_upper_bound=10000),
 actual_compute_units bigint CHECK (actual_compute_units>=0),
 compute_refunded bigint NOT NULL CHECK (compute_refunded>=0),
 completion_proven boolean NOT NULL,
 tenant_window_id varchar(128) NOT NULL CHECK (length(tenant_window_id)<=128),
 resource_window_id varchar(128) NOT NULL CHECK (length(resource_window_id)<=128)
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
 policy_revision bigint NOT NULL,
 resource_id varchar(128) NOT NULL CHECK(resource_id IS NULL OR length(resource_id) BETWEEN 1 AND 128),
 ordinal bigint NOT NULL
);

CREATE TABLE admission_space_grant (
 id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id)<=128),
 version bigint NOT NULL CHECK (version>=1),
 created_at timestamptz NOT NULL CHECK (created_at IS NULL OR isfinite(created_at)),
 updated_at timestamptz NOT NULL CHECK (updated_at IS NULL OR isfinite(updated_at)),
 tenant_id varchar(128) NOT NULL CHECK (tenant_id IS NULL OR length(tenant_id)<=128),
 submission_id varchar(128) NOT NULL CHECK (submission_id IS NULL OR length(submission_id)<=128),
 policy_id varchar(128) NOT NULL CHECK (policy_id IS NULL OR length(policy_id)<=128),
 policy_revision bigint NOT NULL CHECK (policy_revision>=1),
 resource_id varchar(128) NOT NULL CHECK (resource_id IS NULL OR length(resource_id)<=128),
 access_grant_id varchar(128) CHECK (access_grant_id IS NULL OR length(access_grant_id)<=128),
 state text NOT NULL CHECK (state IN ('RECORDED')),
 outcome_code text NOT NULL CHECK (outcome_code IN ('GRANTED','DENIED')),
 denial_reason text CHECK (denial_reason IN ('RESOURCE_REMOVED','INELIGIBLE','UNSUPPORTED_ROUTE'))
);

CREATE TABLE migration_plan (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 community_id varchar(128) NOT NULL CHECK(community_id IS NULL OR length(community_id) BETWEEN 1 AND 128),
 entry_policy_id varchar(128) NOT NULL CHECK(entry_policy_id IS NULL OR length(entry_policy_id) BETWEEN 1 AND 128),
 entry_policy_revision bigint NOT NULL,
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
 migration_epoch bigint NOT NULL,
 resource_id varchar(128) NOT NULL CHECK(resource_id IS NULL OR length(resource_id) BETWEEN 1 AND 128),
 preview_digest text NOT NULL,
 binding_epoch bigint NOT NULL,
 eligibility_watermark bigint NOT NULL,
 observed_as_of timestamptz NOT NULL,
 instruction jsonb NOT NULL,
 enforcement_authorized boolean NOT NULL,
 enforcement_receipt_id varchar(128) CHECK(enforcement_receipt_id IS NULL OR length(enforcement_receipt_id) BETWEEN 1 AND 128),
 enforcement_authorized_at timestamptz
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
 entry_generation bigint NOT NULL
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
 state text NOT NULL,
 job_kind text NOT NULL,
 due_at timestamptz NOT NULL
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
 commit_id varchar(128) NOT NULL CHECK(commit_id IS NULL OR length(commit_id) BETWEEN 1 AND 128),
 job_kind text NOT NULL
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

CREATE TABLE presentation_preferences (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 global_owner_id varchar(128) CHECK(global_owner_id IS NULL OR length(global_owner_id) BETWEEN 1 AND 128),
 scope_kind text NOT NULL,
 subject_id varchar(128) NOT NULL CHECK(subject_id IS NULL OR length(subject_id) BETWEEN 1 AND 128),
 locale text NOT NULL,
 reduced_motion boolean NOT NULL
);

CREATE TABLE onboarding_reminder (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 resource_id varchar(128) NOT NULL CHECK(resource_id IS NULL OR length(resource_id) BETWEEN 1 AND 128),
 subject_id varchar(128) NOT NULL CHECK(subject_id IS NULL OR length(subject_id) BETWEEN 1 AND 128),
 membership_id varchar(128) NOT NULL CHECK(membership_id IS NULL OR length(membership_id) BETWEEN 1 AND 128),
 entry_generation bigint NOT NULL,
 policy_revision bigint NOT NULL,
 next_due_at timestamptz NOT NULL,
 deadline timestamptz NOT NULL,
 last_admitted_at timestamptz,
 operation_id varchar(128) CHECK(operation_id IS NULL OR length(operation_id) BETWEEN 1 AND 128),
 state text NOT NULL
);

CREATE TABLE protection_mode (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 resource_id varchar(128) NOT NULL CHECK(resource_id IS NULL OR length(resource_id) BETWEEN 1 AND 128),
 policy_revision bigint NOT NULL,
 activated_by varchar(128) NOT NULL CHECK(activated_by IS NULL OR length(activated_by) BETWEEN 1 AND 128),
 starts_at timestamptz NOT NULL,
 expires_at timestamptz NOT NULL,
 state text NOT NULL,
 generation bigint NOT NULL CHECK (generation>=1),
 activation_mutation_receipt_id varchar(128) NOT NULL,
 reason_code text NOT NULL CHECK (reason_code IN ('MANUAL_RAID','NEWCOMER_REVIEW')),
 coverage text NOT NULL CHECK (coverage IN ('OBSERVED_ONLY','LIMITED')),
 stopped_at timestamptz,
 fact_count bigint NOT NULL CHECK (fact_count>=0),
 current_minute_start timestamptz NOT NULL,
 current_minute_fact_count bigint NOT NULL CHECK (current_minute_fact_count>=0),
 last_diagnostic_minute timestamptz
);

CREATE TABLE bootstrap_nomination (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 subject_id varchar(128) NOT NULL CHECK(subject_id IS NULL OR length(subject_id) BETWEEN 1 AND 128),
 audience text NOT NULL,
 prospective_project_id varchar(128) NOT NULL CHECK(prospective_project_id IS NULL OR length(prospective_project_id) BETWEEN 1 AND 128),
 issuer_id varchar(128) NOT NULL CHECK(issuer_id IS NULL OR length(issuer_id) BETWEEN 1 AND 128),
 issuer_key_version bigint NOT NULL,
 nomination_digest text NOT NULL,
 reviewer_id varchar(128) NOT NULL CHECK(reviewer_id IS NULL OR length(reviewer_id) BETWEEN 1 AND 128),
 issued_at timestamptz NOT NULL,
 expires_at timestamptz NOT NULL,
 revoked_at timestamptz,
 state text NOT NULL
);

CREATE TABLE detector_policy (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 resource_id varchar(128) NOT NULL CHECK(resource_id IS NULL OR length(resource_id) BETWEEN 1 AND 128),
 window_ms bigint NOT NULL,
 threshold bigint NOT NULL,
 clock text NOT NULL,
 max_items bigint NOT NULL,
 active_key_limit bigint NOT NULL,
 notice_type text NOT NULL,
 exceptions jsonb NOT NULL,
 limits_version bigint NOT NULL,
 state text NOT NULL
);

CREATE TABLE moderation_window (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 resource_id varchar(128) NOT NULL CHECK(resource_id IS NULL OR length(resource_id) BETWEEN 1 AND 128),
 subject_id varchar(128) NOT NULL CHECK(subject_id IS NULL OR length(subject_id) BETWEEN 1 AND 128),
 detector_policy_version bigint NOT NULL,
 watermark_at timestamptz NOT NULL,
 last_ingress_sequence bigint NOT NULL,
 state text NOT NULL,
 paused_until timestamptz,
 count bigint NOT NULL,
 threshold_active boolean NOT NULL,
 episode_version bigint NOT NULL,
 episode_id varchar(128) CHECK(episode_id IS NULL OR length(episode_id) BETWEEN 1 AND 128)
);

CREATE TABLE window_item (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 window_id varchar(128) NOT NULL CHECK(window_id IS NULL OR length(window_id) BETWEEN 1 AND 128),
 provider_message_key text NOT NULL,
 first_received_at timestamptz NOT NULL,
 ingress_sequence bigint NOT NULL,
 source_event_id varchar(128) NOT NULL CHECK(source_event_id IS NULL OR length(source_event_id) BETWEEN 1 AND 128),
 expires_at timestamptz NOT NULL
);

CREATE TABLE message_dedup (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 resource_id varchar(128) NOT NULL CHECK(resource_id IS NULL OR length(resource_id) BETWEEN 1 AND 128),
 binding_epoch bigint NOT NULL,
 chat_id text NOT NULL,
 message_id text NOT NULL,
 provider_message_key text NOT NULL,
 fingerprint text NOT NULL,
 source_event_id varchar(128) NOT NULL CHECK(source_event_id IS NULL OR length(source_event_id) BETWEEN 1 AND 128),
 fact_id varchar(128) CHECK(fact_id IS NULL OR length(fact_id) BETWEEN 1 AND 128),
 first_received_at timestamptz NOT NULL,
 ingress_sequence bigint NOT NULL,
 expires_at timestamptz NOT NULL
);

CREATE TABLE notice_suppression (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 community_id varchar(128) NOT NULL CHECK(community_id IS NULL OR length(community_id) BETWEEN 1 AND 128),
 subject_id varchar(128) NOT NULL CHECK(subject_id IS NULL OR length(subject_id) BETWEEN 1 AND 128),
 notice_type text NOT NULL,
 utc_date text NOT NULL,
 claimed_fact_id varchar(128) NOT NULL CHECK(claimed_fact_id IS NULL OR length(claimed_fact_id) BETWEEN 1 AND 128),
 expires_at timestamptz NOT NULL,
 last_accepted_at timestamptz NOT NULL,
 next_eligible_at timestamptz NOT NULL
);

CREATE TABLE moderation_fact (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 resource_id varchar(128) NOT NULL CHECK(resource_id IS NULL OR length(resource_id) BETWEEN 1 AND 128),
 community_id varchar(128) NOT NULL CHECK(community_id IS NULL OR length(community_id) BETWEEN 1 AND 128),
 subject_id varchar(128) NOT NULL CHECK(subject_id IS NULL OR length(subject_id) BETWEEN 1 AND 128),
 detector_policy_version bigint NOT NULL,
 source_event_id varchar(128) NOT NULL CHECK(source_event_id IS NULL OR length(source_event_id) BETWEEN 1 AND 128),
 schema_version bigint NOT NULL,
 observed_at timestamptz NOT NULL,
 watermark_at timestamptz NOT NULL,
 window_start_exclusive timestamptz NOT NULL,
 count bigint NOT NULL,
 threshold bigint NOT NULL,
 window_ms bigint NOT NULL,
 kind text NOT NULL,
 notification_eligible boolean NOT NULL,
 episode_id varchar(128) CHECK(episode_id IS NULL OR length(episode_id) BETWEEN 1 AND 128),
 causal_root_id varchar(128) NOT NULL CHECK(causal_root_id IS NULL OR length(causal_root_id) BETWEEN 1 AND 128),
 telegram_is_bot boolean
);

CREATE TABLE detector_cursor (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 resource_id varchar(128) NOT NULL CHECK(resource_id IS NULL OR length(resource_id) BETWEEN 1 AND 128),
 next_ingress_sequence bigint NOT NULL,
 last_processed_sequence bigint NOT NULL,
 watermark_at timestamptz NOT NULL
);

CREATE TABLE evaluation_commit (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 evaluation_id varchar(128) NOT NULL CHECK(evaluation_id IS NULL OR length(evaluation_id) BETWEEN 1 AND 128),
 reservation_id varchar(128) CHECK(reservation_id IS NULL OR length(reservation_id) BETWEEN 1 AND 128),
 status text NOT NULL,
 actual_units bigint NOT NULL,
 committed_intents bigint NOT NULL,
 plan_id varchar(128) CHECK(plan_id IS NULL OR length(plan_id) BETWEEN 1 AND 128),
 completed_event_id varchar(128) NOT NULL CHECK(completed_event_id IS NULL OR length(completed_event_id) BETWEEN 1 AND 128),
 audit_event_id varchar(128) NOT NULL CHECK(audit_event_id IS NULL OR length(audit_event_id) BETWEEN 1 AND 128),
 committed_at timestamptz NOT NULL
);

CREATE TABLE automation_window (
 id varchar(128) NOT NULL PRIMARY KEY CHECK(id IS NULL OR length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL CHECK(tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
 scope_kind text NOT NULL,
 scope_id varchar(128) NOT NULL CHECK(scope_id IS NULL OR length(scope_id) BETWEEN 1 AND 128),
 minute_start timestamptz NOT NULL,
 units_reserved bigint NOT NULL,
 units_charged bigint NOT NULL,
 intents_reserved bigint NOT NULL,
 intents_committed bigint NOT NULL,
 expires_at timestamptz NOT NULL
);
```

```sql
CREATE TABLE reminder_suppression (
 id varchar(128) NOT NULL PRIMARY KEY,
 version bigint NOT NULL,
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL,
 community_id varchar(128) NOT NULL,
 subject_id varchar(128) NOT NULL,
 last_accepted_at timestamptz,
 next_eligible_at timestamptz NOT NULL,
 operation_id varchar(128)
);
CREATE UNIQUE INDEX reminder_shared_subject ON reminder_suppression(tenant_id,community_id,subject_id);
```

```sql
CREATE TABLE invited_factor_permit (
 id varchar(128) NOT NULL PRIMARY KEY,
 version bigint NOT NULL,
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL,
 subject_id varchar(128) NOT NULL,
 audience text NOT NULL,
 source_kind text NOT NULL,
 team_invitation_id varchar(128),
 owner_transfer_id varchar(128),
 source_version bigint NOT NULL,
 issuer_subject_id varchar(128) NOT NULL,
 issuer_epoch bigint NOT NULL,
 expires_at timestamptz NOT NULL,
 enrollment_id varchar(128),
 consumed_at timestamptz,
 revoked_at timestamptz,
 state text NOT NULL
);
```

### Keys, scope and canonical lifecycle



Canonical FactorEnrollment is PENDING/VERIFIED/EXPIRED/REVOKED. Permit and RecoveryAuthorization are ISSUED/CONSUMED/EXPIRED/REVOKED. StepUpProof is ACTIVE/BOUND/EXPIRED/REVOKED, never INVALID. BotBinding is STAGED/ACTIVE/DEGRADED/DISABLED. MigrationPlan is DRAFT/RUNNING/PAUSED/COMPLETED/CANCELLED/EXPIRED. Persisted states and public status share these values; no implicit alias conversion. Expiry/revocation of BOUND retains its historical binding fields and cannot reissue authority.

Privacy scope is the tagged pair scope_kind and references: TENANT requires nonnull tenant_id and null global_owner_id; GLOBAL_OWNER requires null tenant_id and nonnull global_owner_id. global_owner_id is a protected Identity owner reference, serialized through shared Scope.owner_subject_id only after Identity authorization. The tagged-scope CHECK below applies to watermark and ACK. ACK uniqueness includes scope_kind, COALESCE(tenant_id,''), COALESCE(global_owner_id,''), watermark ID/revision, target kind/id/revision, subsystem/store/generation/projection. Foreign comparison uses exact tagged scope, never a fabricated tenant sentinel. Manifest and ACK subsystem share SOURCE/PROJECTION/JOBS/CACHE/RESTORE. A global profile deletion has GLOBAL_OWNER scope throughout seal/ACK/event/read gate. RESTORE is a required manifest member for each reopened backup-derived store generation, not an informal barrier.

### TX-R1-01 enrollment and bootstrap

A verified session with no factor requests bootstrap admission. The independent reviewer and nomination/control evidence are verified before bootstrap_permit ISSUED is persisted with exact subject/audience/project and expiry. Reviewer must differ from claimant. Admission creates no admin grant and activates no bot. Enrollment begin locks the applicable ISSUED permit (FIRST_FACTOR), BOUND fresh proof (ADDITIONAL), or ISSUED recovery_authorization (RECOVERY). It validates scope/expiry/subject/audience and inserts FactorEnrollment PENDING plus its distinct challenge, then CAS-consumes the permit/authorization with enrollment_id in the same transaction. A duplicate begin returns the same visible enrollment, not another permit use.

Trusted factor adapter completion validates challenge and enrollment, CASes PENDING→VERIFIED, creates ACTIVE factor_registration and audit/idempotency receipt atomically. No factor credential material enters these rows; credential_ref is custody-only. A verified first factor can establish a normal proof, which can satisfy subsequent protected owner activation alongside independent approval. Expired/revoked permit cannot start enrollment. Two-reviewer recovery checks distinct reviewer IDs and current case decision before authorization issue; consumption only permits reenrollment. Losing all factors never grants action authority. Completion crash before commit leaves PENDING and no factor; after commit retry returns VERIFIED plus the same factor. GC retains permit/enrollment/recovery evidence through security audit retention and all dependent proof lifetimes, then purges opaque custody refs according to approved retention.

### TX-R1-02 local mutation and proof binding

Rule publication without external effect creates mutation_receipt and commits policy CAS, audit/event, idempotency receipt and proof ACTIVE→BOUND with binding_kind LOCAL_MUTATION and mutation_receipt_id atomically. It creates no Operation. The receipt freezes command/actor/intent/payload digest/aggregate revision. An external command instead binds EXTERNAL_OPERATION and operation_id; exactly one binding wins CAS. Same semantic retry reads its authorized receipt, while another intent cannot consume the proof. Failed local transaction rolls back both receipt and binding. Restore applies current revocation/session epochs before replay; historical receipt never restores live proof or publication.

### TX-R1-03 consumer and evaluator durability

consumer_application is the exact domain application marker. Admission dedups (tenant,consumer,event); mismatched event_digest is quarantined. A worker creates or CAS-renews CLAIMED with the exact lease/fencing token; CLAIMED is the only stored pre-application state. In the same SQL transaction as all domain mutations, emitted events and outbox, it changes application to APPLIED with domain_commit_id and applied_at. A crash before commit leaves no domain effect and recoverable lease; after commit the marker proves the full transaction. Each consumer has its own row, so partial fan-out retries only unapplied consumers. Retention extends until replay horizon and all effects close; deleting the marker earlier is forbidden.

Evaluation identity is unique (tenant,rule_version,event,mode), with PREVIEW separate. The selected executable protocol is CE-R1-EVAL-01 durable upper-bound compute reservation before work, defined below. Consumer application, reservation, plan/item and outbox records retain atomic identities. GC waits terminal records and replay horizon; restore preserves their counters/fences before reopening.

### TX-R1-04 initial spaces

Owner configuration publishes immutable initial_space_policy revision plus ordered initial_space_item rows after checking all resources belong to the same tenant/Community and supported access kinds. Community configuration points to the chosen version. Onboarding start freezes that policy ID/revision into its submission alongside form/rules. Admission reads only frozen initial_space_item rows. For each resource, it creates admission_space_grant and AccessGrant under unique (tenant,submission,resource), then optional external Operation/outbox with independent membership confirmation. Restart reuses the frozen revision and existing grant links. Later configuration changes do not silently grant/withdraw previous cohort access. A request for another resource follows the separate access lifecycle.

### TX-R1-05 migration lifecycle

Plan creation writes MigrationPlan DRAFT and a bounded snapshot of migration_cohort rows from known observations, with explicit coverage_kind KNOWN_SUBSET and known_count. unknown_count may be NULL, never interpreted as zero. Snapshot ordinal is immutable and notice/grace dates are persisted. Start checks notification/grace/rights and CASes DRAFT→RUNNING with checkpoint ordinal0. Worker leases plan, checks RUNNING/current epoch, processes one cohort member transaction at a time, inserts unique migration_progress and any independent Operation, and advances checkpoint counts/ordinal atomically. Existing progress is reused after crash. An uncertain external effect is represented by that Operation UNKNOWN; member progress remains ADMITTED while the linked Operation awaits adequate external observation; WAITING_EXTERNAL is not a stored MigrationProgress state.

Pause CASes RUNNING→PAUSED and fences lease; no new unsent admission is dispatched from old lease. Already possible external sends remain separately reconciled. Resume rechecks rights and dates, CASes PAUSED→RUNNING and continues the committed checkpoint. Cancel/expiry stops new work and retains all completed/UNKNOWN records. Finish requires every snapshotted member terminal, totals match immutable cohort count and no pending member; it records COMPLETED with KNOWN_SUBSET coverage, never claims all Telegram users migrated. Failed members retain safe reason and reviewed retry; no false completion from unknown coverage. GC occurs only after plan terminal, dependent Operations resolved or explicitly retained, appeal/privacy/replay periods satisfied. Restore applies current migration state/lease fencing and all deletion/revocation watermarks before resume.



Community initial-space references point to same-tenant immutable policy revision and change only in TX-R1-04. Initial creation may publish an empty policy version1, so absence of defaults is explicit and restart-safe.



Pre-tenant bootstrap session is GLOBAL_OWNER, tenant_id NULL, protected global_owner_id set to the verified Identity; ordinary tenant sessions require tenant_id and no global_owner_id. It is accepted only from configured trusted provider assertion verification and is not a substitute BYOB audience. Permit admission stores canonical signed nomination/control-review claim digests and issuer trust-anchor version after independent verification, retaining restart-safe provenance without credential material. Unique nomination_id prevents a second permit from the same evidence. Revocation or trust-anchor invalidation blocks unconsumed permit/enrollment and requires new verified admission.


### TX-R1-06 AF-RECEIVE-SLIDING-2

Fixed-bucket flood_observation/flood_window/notification_suppression rows are historical compatibility records only and receive no current detector writes. Current canonical records are detector_policy,moderation_window,window_item,message_dedup,moderation_fact,notice_suppression and detector_cursor, defined below. No alias maps an old fixed-bucket count into sliding counts.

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
CREATE UNIQUE INDEX consumer_once ON consumer_application(scope_kind,COALESCE(tenant_id,''),COALESCE(global_owner_id,''),consumer_id,event_id);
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
CREATE UNIQUE INDEX migration_progress_once ON migration_progress(tenant_id,plan_id,cohort_id,job_kind);
CREATE UNIQUE INDEX migration_checkpoint_once ON migration_checkpoint(tenant_id,plan_id,job_kind);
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
ALTER TABLE step_up_proof ADD CONSTRAINT proof_binding_xor CHECK
 ((binding_kind='UNBOUND' AND operation_id IS NULL AND mutation_receipt_id IS NULL)
 OR (binding_kind='LOCAL_MUTATION' AND mutation_receipt_id IS NOT NULL AND operation_id IS NULL)
 OR (binding_kind='EXTERNAL_OPERATION' AND operation_id IS NOT NULL AND mutation_receipt_id IS NULL));
ALTER TABLE step_up_proof ADD CONSTRAINT proof_state_binding CHECK
 ((state='ACTIVE' AND binding_kind='UNBOUND') OR (state='BOUND' AND binding_kind IN ('LOCAL_MUTATION','EXTERNAL_OPERATION')) OR state IN ('EXPIRED','REVOKED'));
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


Admission grant uniqueness is canonical (tenant_id, submission_id, resource_id). A submission freezes exactly one membership episode (membership_id plus entry_generation from the immutable admission attempt) and one initial policy ID/revision. The internal semantic key (membership episode, frozen policy revision, resource) resolves to that unique submission before grant admission. Resuming/retrying an episode reuses its submission; creation of a second submission for the same admission episode/policy is rejected by the owner-port lock and unique episode admission receipt. Form correction creates revisions of the same submission, not another initial-space grant generation. A genuine reentry increments entry_generation and creates a new admission episode; it never revives an old revoked grant. This equivalence is required in the initial-admission transaction and its walkthrough.

Admission outcome_code is GRANTED or DENIED. GRANTED requires nonnull access_grant_id and NULL denial_reason; DENIED requires NULL grant and safe denial_reason RESOURCE_REMOVED, INELIGIBLE or UNSUPPORTED_ROUTE. Both persist under the same unique admission key and are returned on replay. Denial creates no AccessGrant or external Operation. The matching CHECK is enforced before commit. Global ACK admission must always compare watermark.scope_kind/global_owner_id/target/revision exactly through the Identity-owned storage port because NULL tenant composite FK alone does not enforce global ownership.

```sql
ALTER TABLE admission_space_grant ADD CONSTRAINT admission_result_xor CHECK
 ((outcome_code='GRANTED' AND access_grant_id IS NOT NULL AND denial_reason IS NULL)
 OR (outcome_code='DENIED' AND access_grant_id IS NULL AND denial_reason IN ('RESOURCE_REMOVED','INELIGIBLE','UNSUPPORTED_ROUTE')));
```


MigrationPlan.expires_at freezes the owner-selected plan expiry at creation; migration_epoch starts1 and increments on pause/resume/cancel/expiry, fenced workers must match it in addition to lease fence. MigrationCohort.entry_generation freezes membership.entry_generation at snapshot. Unique member identity is tenant/plan/subject/entry_generation; a later reentry generation is not silently included. Existing cohort_id progress links identify that frozen episode. Member processing rechecks current generation and records SKIPPED_CHANGED_EPISODE without grant if it differs.

InitialSpacePolicy publication always creates a new opaque policy ID at version1 with immutable ordered item rows. Community pointer CAS selects the new ID/revision1. Previously published policy headers and items remain unchanged and available to frozen submissions. SUPERSEDED is a current-pointer read projection, not an update that destroys the referenced version. Explicit safety revocation, if required by current authority, denies admission with a recorded per-resource reason; it never substitutes new defaults silently. All policy_id/policy_revision references therefore resolve a stable immutable row snapshot without a composite mutable revision history.


## Chief mandatory integration closure64422c0 / S5ee2fb37



### CE-R1-EVAL-01 selected durable upper-bound protocol

This protocol replaces every earlier compute-then-reserve/capped-post-compute clause. EXECUTE admission creates the unique evaluation identity, leases/fences it, and atomically inserts evaluation_reservation state RESERVED with compute_upper_bound from the validated fixed profile. Root reserved_compute_units is charged that upper bound before any evaluator work starts; insufficient remaining budget records STOPPED without running. action_units/event_units remain0 and no plan exists. compute_units is the reserved charge, compute_debited is the final retained charge, compute_refunded starts0, actual_compute_units NULL and completion_proven false.

Worker computes only after durable reservation commit and within its reserved bound. On proven complete computation, under same evaluation fence and root row lock, write actual_compute_units, completion_proven=true and refund exactly compute_upper_bound-actual_compute_units. NO_MATCH retains actual charge and terminal receipt without actions/events. For a complete matched plan, check and reserve whole action/event quotas and commit plan/items/outbox atomically; quota failure records STOPPED but retains proven actual compute charge and releases no unproven amount. compute_debited=compute_upper_bound-compute_refunded. Duplicate evaluation reuses the reservation and terminal receipt, never starts another computation.

If computation may have started and completion cannot be proven after crash/lease loss, set STOPPED with completion_proven=false, actual_compute_units NULL, compute_refunded0 and retain the entire upper-bound charge. Lease expiry never refunds and never reruns that identity. A crash proved before reservation commit leaves no charge; crash after reservation commit conservatively retains charge even if actual CPU use is unknown. Restore preserves root charges/reservations/fences atomically and marks ambiguous work STOPPED before dispatch. PREVIEW has only a local bounded meter, with no runtime root reservation/debit/plan/outbox. Root event counts and intent counts remain separate charged counters, not aliases.

### S5-R1-01 presentation preferences

presentation_preferences is unique by tagged scope and subject. TENANT requires tenant_id and no global_owner_id; GLOBAL_OWNER requires the inverse. locale is selected RU or EN, reduced_motion boolean; missing row read derives RU/false/version1. First CAS expected_version1 inserts version2; subsequent mutations CAS and increment. Requester can change only their verified subject's preferences; reads recheck same subject/scope. Save commits event/audit/receipt, restart reads the authoritative row. A UI device hint cannot overwrite persisted preference without an explicit update. Deletion follows subject-purpose privacy watermark; retention lasts the authorized active preference purpose.

### S5-R1-02 Community description

community.description is bounded localized display text selected by protected owner configuration, written by CR-01.settings.update.v1 configuration coordinator after community capability, expected version and required assurance. Empty text is explicit, maximum2000 Unicode scalars per selected locale. Home description derives only this approved display field in the target Community and its publication visibility; no private form answers or profile content is a fallback. The same CAS updates Community version and scoped projection invalidation, event and receipt.

### S5-R1-03 reminder producer

onboarding_reminder unique key is tenant/resource/subject/membership/entry_generation/policy_revision. Admission freezes current episode and policy after trusted membership observation and route eligibility. next_due_at starts admission time+3600seconds; deadline is frozen onboarding_reminder.created_at+86400seconds; the worker separately checks current draft expiry and current membership/policy validity. Due worker leases through owned scheduler, rereads current unfinished episode/rights/policy and deadline. It atomically admits one reminder Operation/outbox under effect_key reminder:{membership}:{generation}:{resource}:{policy_revision}:{UTC_day}, advances last_admitted_at and next_due_at by24h, and commits receipt. No DM permission means no send; use reachable Home instruction and preserve safe reason. UNKNOWN delivery retains suppression. Completion/leave/revoke/expired deadline cancels unsent reminders; no historical replay sends expired reminders. No blocked-message-attempt event is invented.

### S5-R1-05 bounded manual newcomer/raid protection

Selected accepted implementation path is explicit manual resource protection, not an unimplemented automatic burst claim. protection_mode is activated by scoped staff with strong assurance/current policy; starts_at=commit time, expires_at=starts_at+validated_duration_seconds (default900, allowed60..3600), state ACTIVE. Duration is validated60..3600s, default900s; at most one activation/resource/minute. Unique active resource mode prevents overlapping conflicting activations. Trusted newcomer fact comes from current membership episode age under24h and verified join observation; absent join evidence is UNKNOWN and enters review, not automatic sanction. Mode selects manual review/temporary protection policy through normal authorized RuleSpec/effect gates. Worker checks state ACTIVE and server now<expires_at before every intent. Expiry CAS→EXPIRED invalidates unsent mode effects; independent restrictions remain. Repeated activation uses CAS and same intent receipt; restart reads persisted expiry. No automatic raid detection is claimed by this path. Later automatic burst detection requires a separate explicit change.

FactorEnrollment canonical state is PENDING→VERIFIED/EXPIRED/REVOKED. ISSUED remains for bootstrap/recovery permits and Challenge. Draft expiry is last_written_at+604800 seconds; successful draft write updates both timestamps, reads never extend. Other source note is maximum120 Unicode scalars.

Restricted bootstrap session purpose BOOTSTRAP_RESTRICTED stores bootstrap_nomination_id after provider and signed nomination verification. Nomination freezes subject/audience/prospective_project_id/issuerkey/digest/reviewer and expiry. Trusted nomination issue persists ISSUED, independent control review persists REVIEWED, and CR-14.bootstrap.admit.v1 consumes REVIEWED→CONSUMED while issuing its restricted permit. project.create may allocate only that nominated project ID in STAGED through that permit; it does not write a second nomination state and creates no active owner grant, tenant-content read or external effect. STANDARD session and active owner rights require subsequent independent review, verified first factor/proof and activation. Wrong subject/audience, reused or expired nomination fails closed.

```sql
CREATE UNIQUE INDEX presentation_pref_scope ON presentation_preferences(scope_kind,COALESCE(tenant_id,''),COALESCE(global_owner_id,''),subject_id);
CREATE UNIQUE INDEX reminder_episode_once ON onboarding_reminder(tenant_id,resource_id,subject_id,membership_id,entry_generation,policy_revision);
CREATE UNIQUE INDEX active_protection_once ON protection_mode(tenant_id,resource_id) WHERE state='ACTIVE';
CREATE UNIQUE INDEX bootstrap_nomination_digest ON bootstrap_nomination(nomination_digest);
```

```sql
CREATE UNIQUE INDEX nominated_project_once ON bootstrap_nomination(prospective_project_id);
ALTER TABLE evaluation_reservation ADD CONSTRAINT compute_charge_bounds CHECK
 (compute_upper_bound>=0 AND compute_refunded>=0 AND compute_refunded<=compute_upper_bound
 AND compute_debited=compute_upper_bound-compute_refunded
 AND ((completion_proven=false AND actual_compute_units IS NULL AND compute_refunded=0)
 OR (completion_proven=true AND actual_compute_units IS NOT NULL AND actual_compute_units>=0 AND actual_compute_units<=compute_upper_bound AND compute_debited=actual_compute_units)));
ALTER TABLE presentation_preferences ADD CONSTRAINT preferences_scope_xor CHECK
 ((scope_kind='TENANT' AND tenant_id IS NOT NULL AND global_owner_id IS NULL)
 OR (scope_kind='GLOBAL_OWNER' AND tenant_id IS NULL AND global_owner_id IS NOT NULL));
ALTER TABLE presentation_preferences ADD CONSTRAINT supported_locale CHECK(locale IN ('RU','EN'));
```

Refund is a same-transaction comparison against RESERVED state/current evaluation fence; a terminal or already-completed reservation cannot refund again. Bootstrap restricted sessions cannot invoke general tenant data ports even if their nomination target project exists; only nominated staged-create and first-factor chain are available before activation.

### Final precompute admission ordering

Both admission and completion acquire TENANT automation minute window, RESOURCE automation minute window, causal_root, then evaluation/reservation and plan rows in stable ID order. Admission atomically verifies current root state/epochs and remaining compute budget, inserts the unique evaluation identity and RESERVED reservation, debits the upper-bound counter and commits BEFORE any computation. A competing admission reloads the locked counter and cannot oversubscribe. If remaining capacity is insufficient, commit only terminal rule_evaluation STOPPED with reservation_id NULL, plan_id NULL, cost_units0 and a deduplicated zero-charge receipt. No reservation row exists and no compute starts. Replay of this same identity returns STOPPED without retrying computation. Completion uses the same lock order and current fence. This distinction is required by compute charge constraints; zero-budget rejection is not represented as a charged RESERVED row.

### Exact migration authorization persistence

PREVIEW is stateless, signs a bounded digest of resource, selector, schedule, binding_epoch, eligibility_watermark and observed_as_of; it creates no migration/cohort row. COMMIT verifies freshness and exact digest, persists unique preview_digest plus resource_id, instruction{ru,en}, observed_as_of/binding_epoch/eligibility_watermark and immutable cohort snapshot in DRAFT. Reusing the preview token returns the same authorized plan or conflicts if payload differs. ACTIVATE starts NOTICE work only. AUTHORIZE_ENFORCEMENT is a separate protected intent, storing enforcement_authorized true, mutation receipt ID and authorized UTC after fresh proof/independent approval where required. Expired binding/eligibility evidence requires fresh preview/authorization, never silent widening.

migration_progress.job_kind and migration_checkpoint.job_kind are NOTICE or ENFORCEMENT, with separate unique cursor/count records. due_at is notice delivery schedule or grace expiry. Plan lease and row CAS govern job creation; external Operation has its own delivery lease, no second untracked job lease. ENFORCEMENT admission checks explicit authorized receipt, current policy/binding epoch, grace and member episode before committing any Operation. Pause fences both job kinds; possible previous sends retain their own UNKNOWN. Read derives phase/grace/progress from these persisted rows, never only local UI flags.

tenant.default_locale is RU by default and changes only through settings.update TENANT_PRESENTATION CAS; it is distinct from authenticated subject presentation_preferences. Community description settings use COMMUNITY_HOME target branch. Resource manual protection uses PROTECTION branch ACTIVATE/DEACTIVATE and never modifies another resource's mode.

```sql
CREATE UNIQUE INDEX migration_preview_once ON migration_plan(preview_digest);
ALTER TABLE migration_progress ADD CONSTRAINT migration_job_kind CHECK(job_kind IN ('NOTICE','ENFORCEMENT'));
ALTER TABLE migration_checkpoint ADD CONSTRAINT migration_checkpoint_kind CHECK(job_kind IN ('NOTICE','ENFORCEMENT'));
ALTER TABLE tenant ADD CONSTRAINT tenant_locale CHECK(default_locale IN ('RU','EN'));
```

## S4 4a3f42e normative AF-RECEIVE-SLIDING-2 integration

Current detector F owns exact records detector_policy, moderation_window, window_item, message_dedup, moderation_fact, notice_suppression and detector_cursor. DetectorPolicy fixes10000ms, threshold5, receive clock,128items/key,10000active keys/resource, exceptions and limits_version2. New message identity is binding_epoch/chat_id/message_id. message_dedup persists first_received_at and a per-resource monotonic ingress_sequence at trusted ingress; edits/service updates never create a counting admission. Conflicting fingerprint quarantines. Original provider timestamp never repositions receive time.

Cursor serializes processing in ingress_sequence order per resource. Lock cursor then subject window. Delayed head blocks later processing; expired head commits LATE_IGNORED and cursor advancement without effect. For T=first_received_at, delete items<=T−10000ms, insert exact new identity once, count remaining (T−10s,T]. Equal times order by ingress sequence. Crossing5→6 increments episode_version, sets threshold_active and emits one FLOOD_THRESHOLD_EXCEEDED fact/review key for(window,episode,REVIEW). Continued counts above5 share episode; falling to<=5 resets threshold_active. Thus3at9.9s+3at10.1s counts6. One transaction commits dedup,window/items CAS,cursor,fact,suppression claim,audit and fact outbox. Restart reuses cursor and fact, not a new event.

Window overflow128 pauses the key10s, writes OVERFLOW and one review fact/pause generation, never unbounded items or automatic restriction. Dedup still records paused arrivals. Pause expiry clears old items and starts a fresh bounded episode while preserving message dedup. Resource key limit10000 rejects new admission before ACK without evicting existing keys. Idle GC after12s only with no pending application and same lock. Message/fact dedup retained7d; control fences/consumer applications/reservations/root/commit/plan admissions retain at least37d after root closure and longer for unresolved descendants/restores. Clock reversal relative to cursor/window watermark yields CLOCK_UNSAFE and no admission.

NoticeSuppression has one rolling key(tenant,Community,subject,notice_type), with separate FLOOD and PROTECTION rows, last_accepted_at and next_eligible_at. Under the row lock only now>=next_eligible_at may admit a notice; acceptance records now and now+86400s atomically with fact eligibility and the admitted intent. UTC_date is secondary duplicate metadata only and never midnight eligibility. UNKNOWN/failure does not refund it. Reminder retains its distinct first delay3600s and deadline, with its own shared rolling24h barrier.

```sql
CREATE UNIQUE INDEX detector_policy_revision ON detector_policy(tenant_id,resource_id,version);
CREATE UNIQUE INDEX moderation_window_key ON moderation_window(tenant_id,resource_id,subject_id,detector_policy_version);
CREATE UNIQUE INDEX window_message_once ON window_item(tenant_id,window_id,provider_message_key);
CREATE UNIQUE INDEX message_identity_once ON message_dedup(tenant_id,resource_id,binding_epoch,chat_id,message_id);
CREATE UNIQUE INDEX resource_ingress_sequence ON message_dedup(tenant_id,resource_id,ingress_sequence);
CREATE UNIQUE INDEX detector_cursor_resource ON detector_cursor(tenant_id,resource_id);
CREATE UNIQUE INDEX moderation_fact_once ON moderation_fact(tenant_id,detector_policy_version,source_event_id,kind);
CREATE UNIQUE INDEX flood_protection_rolling ON notice_suppression(tenant_id,community_id,subject_id,notice_type);
CREATE UNIQUE INDEX evaluation_commit_once ON evaluation_commit(tenant_id,evaluation_id);
CREATE UNIQUE INDEX evaluation_reservation_commit_once ON evaluation_commit(tenant_id,reservation_id);
CREATE UNIQUE INDEX automation_minute_once ON automation_window(tenant_id,scope_kind,scope_id,minute_start);
```

### One current evaluator ledger lock order

The selected current order is: lock TENANT AutomationWindow→RESOURCE AutomationWindow→CausalRoot→RuleEvaluation/Reservation, then plan/item rows in stable IDs. E1 records each reservation's original minute through its creation timestamp UTC floor and the exact persisted automation window rows; a later-minute completion settles those original rows, never new-minute capacity. Resource ceiling100intents/1000000units per UTCminute; tenant1000intents/10000000units. Root compute100000, per-evaluation upper10000, root8intents/32events. E1 checks all compute capacities then commits upper holds before interpreter. Insufficient capacity writes STOPPED evaluation with no reservation/no charge/no computation. E2 verifies same fence/authority, settles actual/refund only on proven completion and reserves complete action/event plan against both windows/root atomically. No-match or whole-plan quota failure settles compute and records zero actions/events/no plan. Ambiguous crash retains all upper holds as charged and commits STOPPED without rerun. Window rollover never refunds old holds.

EvaluationCommit is the durable terminal receipt: unique evaluation/reservation, status MATCH/NO_MATCH/STOPPED, actual_units (full held upper on ambiguous crash), committed_intents, plan_id nullable, completed event/audit IDs and commit time. rule_evaluation.commit_id and reservation commit correlation resolve EvaluationCommit.id, not an unnamed marker. reservation COMMITTED means finalized accounting; evaluation_commit.status carries semantic MATCH/NO_MATCH/STOPPED. Storage compatibility reservation NO_MATCH/STOPPED maps exactly to finalized accounting with matching EvaluationCommit, never a second charge. New writes use COMMITTED final reservation plus semantic status on commit. RuleEvaluation states are READY for dedup before compute hold, EVALUATING while a durable hold exists, PLANNED for matched whole plan and STOPPED for terminal zero-plan; EvaluationCommit.status separately carries MATCH/NO_MATCH/STOPPED. GC waits all RESERVED holds resolved and plan items terminal or retained external Operation; no missing ledger can authorize automation after restore.

EvaluationReservation persists tenant_window_id/resource_window_id from locked E1 minute rows; E2 and recovery settle those exact references even after minute rollover. Canonical reservation state is RESERVED→COMMITTED→CLOSED. MATCH/NO_MATCH/STOPPED are evaluation/commit outcomes, not reservation states. S4 table terms ABORTED/EXPIRED describe stopped evaluation with finalized charged reservation COMMITTED when hold exists; pre-admission budget rejection creates no reservation. No state name implies refund without proven unused compute.

Reminder exact selected schedule: initial first_received_at+3600seconds; at most one attempt per UTCdate, next repeat eligibility24h after prior admission. deadline=onboarding_reminder.created_at+86400seconds, immutable. Initial delay is not hourly repeated delivery.


### CE-R1-11 shared configuration CAS

Both initial_spaces.publish and resource.update CONFIGURE require expected_policy_revision in addition to their normal expected_version. Under one Community row lock perform exactly one shared configuration comparison: expected_policy_revision must equal Community.version. The field name is a wire alias for expected_configuration_version. Read and replace the current policy pointer only under that lock. Never compare this token to immutable policy header version or community.initial_space_policy_revision. The shared configuration CAS token is Community.version returned with the settings/resource read; expected_policy_revision denotes this monotonic configuration revision, not the immutable policy header constant1. A resource screen v6/P3 cannot overwrite P4: B's publication increments Community.version and stale A receives VERSION_CONFLICT even if Resource.version stays6. Both writers create immutable new policy/items, swap Community pointer and bump Community.version in the same transaction. Other resource-only branches cannot write initial-space fields.

### CE-R1-13 rolling reminder suppression

Reminder scheduler locks reminder_suppression(tenant,Community,subject) BEFORE any episode/resource reminder admission. This shared row spans resource changes, reentry episodes and policy versions. Eligibility is server now>=next_eligible_at. Successful Operation/outbox admission atomically records last_accepted_at=now,next_eligible_at=now+86400seconds,operation_id plus episode row progress. A daily effect key is secondary only. At23:59 admission,00:01 nextday is denied until24h elapsed. UNKNOWN external outcome preserves the accepted suppression and cannot create a new reminder through another resource/episode/policy. Missing row initializes nexteligible at first due time under unique create/CAS; conflicting parallel admission has one winner. Completion/leave invalidates episode work but does not erase the shared rolling barrier. GC waits24h plus replay/restore horizon and all dependent UNKNOWN closure; restore applies current suppression before scheduling.

Terminal StepUpProof EXPIRED/REVOKED retains exactly its previous binding arm: UNBOUND with neither reference, LOCAL_MUTATION with receipt only, or EXTERNAL_OPERATION with Operation only. Terminal expiry/revocation never erases or switches the historical binding and never permits two references.

CE-R1-12 reachability: each INTERNAL_PROTOCOLS entry now defines a typed COORD-* owner port with request/result schema, exact public root commands when applicable, trusted adapter/scheduler source otherwise, calls_writer link and allowed actions from real ST rows. Immutable facts have explicit append/unique-source N/A; parent-transaction value CAS records have explicit no-independent-machine rationale. A coordinator ID is an internal typed port declaration, not an invented public command.

scheduler.reminder.due.v1 is a trusted internal port, invoked when persisted next_due_at is due. Its typed input is due_episode_id plus expected_version; now/actor/scope are server-derived. One UnitOfWork locks episode then shared subject/Community suppression, checks deadline/current membership-generation/policy/route/rolling24h, then writes both reminder and suppression plus deduplicated Operation/outbox/event/audit/receipt. NOT_DUE/SUPPRESSED creates no new Operation. On UNKNOWN prior send, rolling barrier persists. Public onboarding start/source submit can initialize the due episode but cannot replace the scheduler's due-admission checks. The full port input/output/error/retry contract is embedded in both coordinator entries in INTERNAL_PROTOCOLS.

### FIRST_OWNER activation coordinator

CR-01.binding.activate.v1 with intent FIRST_OWNER routes to COORD-first-owner.activate.v1. This branch takes exact typed project_id/bootstrap_permit_id/verified_enrollment_id and server-resolved fresh proof/independent approval. It requires the GLOBAL_OWNER restricted session, nomination, consumed permit, VERIFIED enrollment and ACTIVE factor to identify the same claimant/audience/project, with current revocation epochs. Lock staged tenant, session, proof/approval and identity references in stable order; compare expected tenant version.

One UnitOfWork changes tenant STAGED→ACTIVE and sets verified owner_subject_id, creates exactly one first-owner CapabilityGrant ACTIVE/version1 tied to the current ownership epoch, promotes the same session from restricted bootstrap to ACTIVE/STANDARD with tenant scope/current epoch, and commits local mutation receipt, proof LOCAL_MUTATION binding, event/audit and idempotency response. A unique existing owner assignment check rejects another activation; no invitation or grant is inferred from client subject IDs. Failure rolls back every local write; replay reauthorizes the same receipt without duplicate grant/proof consumption. This branch does not activate a BotBinding or create an external Operation. The ordinary BINDING branch remains a separate TENANT-authorized operation after owner activation.


## CE-R1-AUTH02 invited first factor

INVITED_FIRST_FACTOR uses invited_factor_permit, a separate permit, never a bootstrap nomination, staged project or recovery authorization. source_kind TEAM_INVITATION requires team_invitation_id and NULL owner_transfer_id; OWNER_TRANSFER requires the inverse. Source version, issuer subject/authority epoch, addressed verified subject, audience and expiry are frozen. Active tenant and independently approved current source are required. Permit expiry is min(now+300s,parent expiry). Public admission resolves only the authenticated addressed subject; it creates no tenant capability and does not accept the invitation.

Issue, enrollment begin and factor completion each lock/recheck the exact current parent state/version, revocation/expiry, issuer effective authority/epoch and actor/audience. At begin CAS ISSUED→CONSUMED and link one PENDING FactorEnrollment.invited_permit_id; bootstrap permit/recovery/proof source references are NULL. Completion rechecks parent again before creating factor and VERIFIED enrollment. A parent revoked before completion prevents completion. A factor already created before later invitation revocation remains an identity credential; subsequent invitation/transfer acceptance is independently denied by revoked parent and grants no role. No enrollment step manufactures a fresh parent or silently switches source branch.

```sql
CREATE UNIQUE INDEX invited_parent_active ON invited_factor_permit(source_kind,COALESCE(team_invitation_id,''),COALESCE(owner_transfer_id,''),source_version,subject_id,audience) WHERE state IN ('ISSUED','CONSUMED');
CREATE UNIQUE INDEX invited_permit_enrollment ON invited_factor_permit(enrollment_id) WHERE enrollment_id IS NOT NULL;
ALTER TABLE invited_factor_permit ADD CONSTRAINT invited_source_xor CHECK
 ((source_kind='TEAM_INVITATION' AND team_invitation_id IS NOT NULL AND owner_transfer_id IS NULL)
 OR (source_kind='OWNER_TRANSFER' AND owner_transfer_id IS NOT NULL AND team_invitation_id IS NULL));
```

AutomationWindow.scope_kind is accounting scope RESOURCE/TENANT only, scope_id is the corresponding trusted resource/tenant ID. It is never the authority Scope kind TENANT/GLOBAL_OWNER. Privacy/session/preferences/consumer/application scope fields use authority Scope; typed entity schemas enforce their separate enums. The scope-name audit must use domain-specific fixtures so GLOBAL_OWNER accounting windows and RESOURCE privacy scopes are invalid.

Delivery retry policy selects max_attempts5 including the initial attempt, configured hard ceiling10. Retry delays1/5/30/120/600seconds are a bounded schedule consulted only before an authorized proven-unsent retry; with5attempts only four retry delays are used. Attempt5 failure is terminal or manual review; UNKNOWN never follows this retry schedule. For retry ordinal r>=1 use schedule[min(r,5)] in one-based indexing, so configured attempts beyond the fifth retry retain the600-second ceiling; default5attempts uses only four retries. Provider retry_after may defer a permitted retry within deadline but cannot add attempts. Operational config/inventory lifecycle is owned by S4 OPERATIONAL_INVENTORY/OPERATIONAL_STORAGE; these references are not duplicated as fake product tables here.

### Operational inventory ownership boundary

The exhaustive domain inventory in this chapter covers product-domain authoritative records and their module transactions. Deployment/control-plane records are separately owned by Operations controller in [S4 OPERATIONAL_INVENTORY](https://github.com/Burn2288/Genezis-Platform/blob/4d1c1d2983cceeeb9e81a2f368ed8357e4b8e534/docs/d2/v2/OPERATIONAL_INVENTORY.json) and its operational-records/config schemas. They use deployment scope, not tenant/global identity scope, and are not implicitly writable by product IP ports. Build/boot/release/backup metadata does not become user data or tenant authority through the domain inventory. Operations owns their persistence, access, CAS and retention described in BUILD_RUN_CONFIG/14_OPERATIONS; domain restore consumes only verified typed checkpoint/receipt interfaces. This explicit split supersedes any earlier unqualified assertion that the domain tables alone enumerate every physical record of every deployed role.


```sql
ALTER TABLE factor_enrollment ADD CONSTRAINT enrollment_admission_xor CHECK
 ((admission_kind='FIRST_FACTOR' AND permit_id IS NOT NULL AND invited_permit_id IS NULL AND recovery_authorization_id IS NULL AND authorizing_proof_id IS NULL)
 OR (admission_kind='INVITED_FIRST_FACTOR' AND permit_id IS NULL AND invited_permit_id IS NOT NULL AND recovery_authorization_id IS NULL AND authorizing_proof_id IS NULL)
 OR (admission_kind='ADDITIONAL' AND permit_id IS NULL AND invited_permit_id IS NULL AND recovery_authorization_id IS NULL AND authorizing_proof_id IS NOT NULL)
 OR (admission_kind='RECOVERY' AND permit_id IS NULL AND invited_permit_id IS NULL AND recovery_authorization_id IS NOT NULL AND authorizing_proof_id IS NULL));
```

admission_kind is persisted from the verified begin admission tag and remains immutable with its exact source reference throughout completion/revoke/expiry. Changing a client selector cannot switch the stored branch or fabricate a parent source.

Retry ordinal is1-based over retries only: delay_seconds=delay[min(retry_ordinal,5)] with delay=[1,5,30,120,600]. The600second tail saturates for later authorized retries when max_attempts>6. Default max_attempts5 uses exactly four retry delays. Hard ceiling10 includes initial attempt. Applicable provider retry_after extends the selected delay using max(schedule_delay,retry_after), bounded by deadline; it never resets attempt count or creates extra attempts. UNKNOWN is reconciled rather than scheduled through this rule.


## CE-R1-16 isolated dynamic custody storage

```sql
CREATE TABLE custody_intake (
 id varchar(128) NOT NULL PRIMARY KEY,
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL,
 actor_id varchar(128) NOT NULL,
 audience text NOT NULL,
 resource_id varchar(128) NOT NULL,
 binding_id varchar(128),
 purpose text NOT NULL,
 intent_id varchar(128) NOT NULL,
 expected_binding_version bigint NOT NULL,
 expected_credential_epoch bigint NOT NULL,
 idempotency_key text NOT NULL,
 payload_mac text NOT NULL,
 mac_key_version bigint NOT NULL,
 credential_id varchar(128),
 receipt_id varchar(128),
 verified_bot_id text,
 lease_owner varchar(128),
 lease_until timestamptz,
 fencing_token bigint NOT NULL,
 expires_at timestamptz NOT NULL,
 state text NOT NULL,
 reason_code text,
 proof_id varchar(128) NOT NULL,
 proof_reservation_state text NOT NULL,
 mutation_receipt_id varchar(128),
 control_evidence_id varchar(128) NOT NULL,
 control_evidence_revision bigint NOT NULL,
 input_identity_version bigint NOT NULL CHECK(input_identity_version=1),
 validation_attempts bigint NOT NULL CHECK(validation_attempts BETWEEN 0 AND 5),
 original_request_id varchar(128) NOT NULL,
 prepare_ref varchar(128) NOT NULL,
 verification_attestation jsonb,
 verified_phase_ref varchar(128)
);
CREATE TABLE sealed_credential (
 id varchar(128) NOT NULL PRIMARY KEY,
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL,
 intake_id varchar(128) NOT NULL,
 binding_id varchar(128),
 purpose text NOT NULL,
 bot_id text,
 encrypted_blob text,
 aead_nonce text NOT NULL,
 wrapping_key_version bigint NOT NULL,
 credential_version bigint NOT NULL,
 aad_digest text NOT NULL,
 issued_at timestamptz NOT NULL,
 expires_at timestamptz,
 revoked_at timestamptz,
 state text NOT NULL,
 external_reservation_id varchar(128) NOT NULL,
 product_key_id varchar(128) NOT NULL,
 key_generation bigint NOT NULL,
 store_generation bigint NOT NULL,
 material_version bigint NOT NULL,
 allocation_sequence bigint NOT NULL,
 payload_id varchar(128) NOT NULL
);
CREATE TABLE custody_receipt (
 id varchar(128) NOT NULL PRIMARY KEY,
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL,
 intake_id varchar(128) NOT NULL,
 credential_id varchar(128) NOT NULL,
 actor_id varchar(128) NOT NULL,
 audience text NOT NULL,
 resource_id varchar(128) NOT NULL,
 binding_id varchar(128),
 bot_id text NOT NULL,
 purpose text NOT NULL,
 intent_id varchar(128) NOT NULL,
 expected_binding_version bigint NOT NULL,
 expected_credential_epoch bigint NOT NULL,
 issuer_revision bigint NOT NULL,
 expires_at timestamptz NOT NULL,
 consumed_at timestamptz,
 revoked_at timestamptz,
 state text NOT NULL
);
CREATE TABLE custody_nonce_counter (
 id varchar(128) NOT NULL PRIMARY KEY,
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 wrapping_key_version bigint NOT NULL,
 nonce_prefix text NOT NULL,
 next_counter bigint NOT NULL
);
CREATE UNIQUE INDEX custody_intent_once ON custody_intake(tenant_id,actor_id,purpose,intent_id,idempotency_key);
CREATE UNIQUE INDEX credential_intake_once ON sealed_credential(intake_id);
CREATE UNIQUE INDEX custody_receipt_intake_once ON custody_receipt(intake_id);
CREATE UNIQUE INDEX credential_nonce_once ON sealed_credential(product_key_id,key_generation,aead_nonce);
CREATE UNIQUE INDEX custody_key_counter_once ON custody_nonce_counter(wrapping_key_version);
```

Dynamic records are stored through a dedicated MOD-03 custody storage role. Deployment KEK files are read-only trust inputs and are never modified for owner intake. encrypted_blob is base64 AEAD ciphertext including authentication tag, never a token or plaintext digest. Nonce is96bit allocated exclusively by external CUSTODY-LEDGER-1. custody_nonce_counter is a local projection of that journal head, not an independent allocator. Typed journal allocation occurs outside SQL before encryption; its durable allocation is burned if subsequent SQL fails, and is never reused. External journal selects random96 candidates under active key/store generation; local SQL cannot construct or independently rotate a nonce. AAD canonical context binds tenant,resource_id resolved from custody_intake.resource_id,intake,purpose,credential_version and claimed bot identity when known; preverification encryption uses bot_idNULL and verification reseals with fresh nonce and verified bot ID. aad_digest records SHA256 of nonsecret canonical AAD only. Product key/material version resolves through the trusted custodian; it is never client-selected.

### Pre-I/O admission and safe status

CR-01.custody.intake.v1 first validates bounded write-only body and admission gates in memory without request-body logging. Compute HMAC-SHA256 over canonical secret semantic payload using a versioned dedicated MAC key; raw token and unkeyed token hash are never persisted. After initial authorization, obtain the externally SEALED candidate outside SQL. Then under current actor/tenant/resource/binding/proof/control locks, recheck authority and publish that ciphertext and its exact external reservation as sealed_credential PENDING_VALIDATION. Commit custody_intake state PENDING_VALIDATION, ciphertext row, payload_mac/keyversion, expected epochs, safe audit and idempotency identity BEFORE any getMe network call. This pre-I/O commit lets status resolve the persisted original_request_id even if the intake response is lost. Status accepts authorized original_request_id or custody_receipt_id selectors and returns only safe intake state, reason, bot identity, receipt/version/expiry if present; it never decrypts for the caller or requires token resubmission.

Same-key same-MAC replay returns authorized safe current status. Different MAC under same key yields IDEMPOTENCY_CONFLICT without disclosing credential. MAC-key rotation retains verification capability through this bounded intake replay horizon. If admission or local seal/commit fails, no provider validation is attempted. Pre-I/O admission atomically binds proof LOCAL_MUTATION to its durable intake admission mutation receipt. Final verified publication rechecks the same bound proof and never consumes it a second time. No Telegram mutation is fabricated. An intake status pending validation is not a stage-consumable credential receipt.

### Validation worker and atomic verification

Trusted custody worker leases PENDING_VALIDATION intake with fencing token. It rechecks scope/control/proof admission provenance and current binding/credential epochs, then decrypts transiently and calls getMe outside SQL. Adapter prevents token-bearing URL/error logging. getMe verifies bot identity only; it does not prove resource ownership or grant rights. A provider timeout records RETRYABLE_VALIDATION or CREDENTIAL_UNVERIFIED with no usable receipt. This is credential validation uncertainty, not membership UNKNOWN. The plaintext buffer is cleared after adapter use and never enters outbox/event/audit.

On proven bot identity, worker requests external custodian reserve/encrypt/seal with fresh nonce and verified bot-bound AAD outside SQL, then locks intake and credential under current fence/epochs and publishes the sealed result, sets credential STAGED, and atomically creates one custody_receipt ISSUED plus intake VERIFIED, safe event/audit and idempotency-safe status. Receipt expiry=min(now+300s,intake expiry). Wrong bot for ROTATE fails verification and preserves the old active credential. Stale worker cannot create a receipt after lease/fence loss. Crash before verified commit leaves pending/retryable intake and sealed row; restart validates the same ciphertext. getMe is a read, so safe revalidation creates no external membership effect. Crash after commit returns the same receipt through status and never creates a second credential.

### Stage/rotate consume and orphan recovery

Binding stage/rotate takes custody_receipt_id only. Server resolves receipt/credential and checks ISSUED, exact tenant/actor/audience/resource/purpose/intent, current issuer revision, expiry, binding version/credential epoch, control evidence and bot exclusivity. One transaction CAS-consumes receipt, links the sealed credential to binding, advances credential epoch for rotation, revokes the prior local credential, fences queued old epochs and records safe receipt/audit/event. No client credential_ref becomes authority. Remote Telegram token invalidation is a separate provider operation and never inferred from local revoke.

An intake with a durable pending ciphertext but no receipt is a recoverable validation job, not an invisible orphan. Expired/revoked intake or unused receipt atomically sets credential REVOKED/EXPIRED and creates bounded purge work. A credential lacking its unique intake row is quarantined from resolution and reconciled by custody inventory using intake_id, never guessed ownership. Unused/failed ciphertext becomes unusable at candidate/authority expiry<=300s; purge follows earlier terminal invalidation/expiry within60s, with hard live-cipher deadline intake.created_at+360s inclusive of collector delay and batch<=256; current active credential stays until rotate/disconnect/revoke. Minimal nonsecret intake/receipt/epoch tombstones remain37d and longer through unresolved effects/allowed restores. Purge cannot delete needed current credential or recreate a removed secret from backup.

Restore closes custody resolution until current revocation/credential epochs, key-version availability and nonce counter high-water are verified. Restored ciphertext never resets nonce allocation. Missing key/nonce/revocation authority yields TEMPORARILY_UNAVAILABLE and no secret use. Lost response recovery is safe status read, not automatic second rotation or token re-entry. All custody schema fixtures/full regression are stage-B work; stage A defines storage/writers only.


```sql
CREATE UNIQUE INDEX custody_proof_binding_once ON custody_intake(proof_id);
```

Pre-I/O transaction locks proof and creates custody_intake.proof_id with proof_reservation_state COMMITTED and the real admission mutation_receipt_id, atomically binding proof LOCAL_MUTATION. Other intents are denied by the proof binding itself. Same intake may resume validation only while current proof/session/control/epoch remain valid. The pre-I/O transaction creates mutation_receipt and binds proof LOCAL_MUTATION before provider I/O. Final verified seal+ISSUED receipt rechecks the existing bound proof/receipt and current authority, leaving the admission binding COMMITTED without creating or consuming another proof binding. Failure/expiry/revoke sets TERMINATED with no usable receipt; retry requires a new authorized intent/proof if old authority expired. The committed proof binding survives process crash. Intake expiry/revoke may mark its workflow TERMINATED but cannot free or rebind the proof; lease loss never erases the admission receipt. Status read uses original_request_id or custody_receipt_id and requires same actor/audience/current visibility, not fresh proof; it does not consume one.

Current stage/rotate accepts custody_receipt_id only. The prior secret_receipt_id name is historical and is not a supported current selector; bot identity is resolved from the verified receipt.


```sql
CREATE UNIQUE INDEX custody_intent_semantic_once ON custody_intake(tenant_id,actor_id,purpose,intent_id);
CREATE UNIQUE INDEX custody_idempotency_once ON custody_intake(tenant_id,actor_id,idempotency_key);
ALTER TABLE custody_intake ADD CONSTRAINT custody_purpose CHECK(purpose IN ('STAGE','ROTATE'));
ALTER TABLE custody_intake ADD CONSTRAINT custody_state CHECK(state IN ('PENDING_VALIDATION','VERIFYING','VERIFIED','REJECTED','RETRYABLE_VALIDATION','EXPIRED','REVOKED'));
ALTER TABLE custody_receipt ADD CONSTRAINT custody_receipt_state CHECK(state IN ('ISSUED','CONSUMED','EXPIRED','REVOKED'));
ALTER TABLE sealed_credential ADD CONSTRAINT sealed_credential_state CHECK(state IN ('PENDING_VALIDATION','STAGED','ACTIVE','REVOKED','EXPIRED'));
ALTER TABLE custody_intake ADD CONSTRAINT custody_control_revision CHECK(control_evidence_revision>0);
ALTER TABLE sealed_credential ADD CONSTRAINT credential_version_positive CHECK(credential_version>0 AND wrapping_key_version>0);
ALTER TABLE custody_receipt ADD CONSTRAINT custody_receipt_intake_fk FOREIGN KEY(intake_id) REFERENCES custody_intake(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE custody_receipt ADD CONSTRAINT custody_receipt_credential_fk FOREIGN KEY(credential_id) REFERENCES sealed_credential(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE sealed_credential ADD CONSTRAINT sealed_intake_fk FOREIGN KEY(intake_id) REFERENCES custody_intake(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE custody_intake ADD CONSTRAINT intake_credential_fk FOREIGN KEY(credential_id) REFERENCES sealed_credential(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE custody_intake ADD CONSTRAINT intake_receipt_fk FOREIGN KEY(receipt_id) REFERENCES custody_receipt(id) DEFERRABLE INITIALLY DEFERRED;
```

Worker and receipt-consume authority resolves intake.proof_id→StepUpProof.session_id and stored session/membership/binding epochs, then compares current authoritative epochs and control_evidence_id/revision. A changed/revoked control receipt or expired bound proof blocks validation publication/consume; receipt actor/audience alone never proves current authority. Intake admission mutation_receipt_id is persisted before I/O and is the sole LOCAL_MUTATION proof binding. Final validation is continuation of that admitted intent and rechecks its proof; it cannot rebind proof or create a second admission receipt.

sealed_credential.expires_at is candidate expiry while PENDING_VALIDATION/STAGED. On authorized activation it becomes NULL, meaning lifetime controlled by current binding/credential epoch and explicit local revoke/rotation, never the300s receipt TTL. An ACTIVE row with explicit expiry still denies resolution at that deadline. Credential bytes remain encrypted in all states. MOD-03 role writes sealed store, worker calls custodian decrypt through the scoped material version only. Unused ciphertext expires by intake.created_at+300s or earlier terminal invalidation; collector<=60s/batch<=256 must purge by the hard intake.created_at+360s deadline, inclusive of scan delay. Tombstones>=37d; current revoke/restore barriers always take precedence over purge schedule.

proof_reservation_state is retained as a legacy field name for admission-binding workflow, not an unbound proof reservation. Current writes set COMMITTED in the pre-I/O transaction; TERMINATED records later failed/expired continuation. RESERVED is not emitted by this selected protocol. Final provider validation changes intake state only and does not consume proof twice.

HMAC input_identity_version1 is canonical UTF-8 JSON with sorted keys and exact fields {input_identity_version:1,tenant_id,actor_id,audience,resource_id,binding_id,purpose,intent_id,expected_binding_version,expected_credential_epoch,token}. IDs/secret token bytes are preserved exactly after validated ASCII bounds; absent binding_id is explicitNULL. Exclude request_id,CSRF/proof references, lease and transport fields. HMAC-SHA256 uses dedicated configured mac_key_version, never AEAD key. Only HMAC and version persist, not preimage. Validation getMe worker has at most5attempts inside intake expiry and current bound proof validity. Timeout may enter RETRYABLE_VALIDATION; maxattempt/expiry/proofrevoke terminates without receipt. No indefinite retry or membershipUNKNOWN is produced.

Status original_request_id maps to the persisted tenant/actor/audience request locator from T0; custody_receipt_id maps through its intake. Unknown/foreign locator returns neutral NOT_FOUND. Increment validation_attempts atomically with each leased validation start before network I/O; restart cannot reset the count. Initial public response may be PENDING_VALIDATION with intake_request_id/version and NULL receipt fields.

```sql
CREATE UNIQUE INDEX custody_request_locator ON custody_intake(tenant_id,actor_id,audience,original_request_id);
```


### CE-R1-16 selected topology and external journal fence

The chief-adopted stage-A topology is ONE PostgreSQL database with a restricted custody schema/role in that same transaction domain. custody_intake, sealed_credential, custody_receipt, mutation_receipt and proof metadata therefore participate in real local T0/T1 atomic publication. Ciphertext tables are unavailable to ordinary domain/tenant read roles; MOD-03 is their only storage port. Read-only mounted KEKs remain deployment inputs. S4 6d2d6ad separate-custody-DB proposal remains a topology reconciliation input. The two canonical Registry children are the chief-selected surface in place of proposed AD-BYOB-CUSTODY-1. This selection makes no distributed atomicity claim and does not copy the competing cross-store attach protocol into current S3 semantics.

CUSTODY-LEDGER-1 is the independently current normative allocation/revocation authority outside snapshot SQL. The exact operational ReserveNonce port from operational-records CustodyReserveRequest accepts deployment_id,key_id,key_generation,store_generation,payload_id,expected_head_version,random96bit nonce candidate and server-derived SERVICE_POLICY authority for this admitted intake. Custodian atomically enforces unique(key_id,nonce) and unique(key_id,payload_id), appends NONCE_RESERVED and returns reservation_id/allocation_sequence/head/store generation plus signed receipt. Candidate collision retries only by obtaining a fresh custodian reservation, never by local SQL allocation.

Custodian alone owns PRODUCT_DEK and performs Encrypt/Seal after current reservation/generation/fence recheck; no KEK/DEK bytes leave it. Mounted KEK is WRAP_ONLY and never encrypts a token. sealed_credential.product_key_id/key_generation/material_version identify the active PRODUCT_DEK material through trusted resolver; legacy wrapping_key_version maps that immutable product material version, not mounted KEK. payload_id is credential.id plus credential_version encoded as canonical bounded opaque encryption identity; every reseal uses a new credential_version/payload_id and external reservation. external_reservation_id/allocation_sequence/store_generation persist the returned exact allocation. aead_nonce is the external random96 candidate accepted for that reservation.

custody_nonce_counter is only the local signed-head projection: id is the stable external deployment-head record reference (not its changing revision), next_counter means allocation_highwatermark, nonce_prefix is non-authoritative display metadata and cannot construct a nonce. External ReserveNonce/Encrypt/Seal occur outside local SQL. AEAD AAD binds tenant_id,resource_id,intake_id,purpose,bot_id nullable,credential_version,payload_id,product_key_id,key_generation,store_generation and external_reservation_id. SQL T0/T1 publishes only ciphertext already SEALED under that exact external reservation and stores its references atomically with local metadata/receipt. A seal followed by SQL failure is an inaccessible orphan whose reservation remains burned. No SQL rollback can undo journal allocation.

Every publication/consume/resolution verifies current external head, allocation sequence, seal status and exact key/payload/generation/ciphertext digest. A retired/fenced/unsealed reservation denies use even if local ciphertext exists. Restore compares independently current head allocation_highwatermark and all retained reservation segments before reopening; local projection may advance to verified external state but never authorize missing or above-head allocations. New store generation cannot encrypt using an old product key. Missing descriptor/key/material/journal closes readiness. External journal retains through key/ciphertext/backup/unresolved horizons. The selected same-PG restricted application ciphertext schema does not merge the independently current operational custodian ledger into its SQL transaction or claim distributed atomicity.

No application SQL lock is held across ReserveNonce/Encrypt/Seal or getMe I/O. T0 first validates authority in a short read transaction, obtains external sealed candidate, then rechecks authority in the atomic local admission transaction. If concurrent revoke wins, local admission fails and the already-sealed external allocation is burned/orphaned with no receipt. T1 uses the same prepare-outside/recheck-and-publish pattern.


## Stage-B literal writer and protection closure

```sql
CREATE TABLE newcomer_observation (
 id varchar(128) NOT NULL PRIMARY KEY,
 version bigint NOT NULL,
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL,
 resource_id varchar(128) NOT NULL,
 subject_id varchar(128) NOT NULL,
 membership_episode_id varchar(128) NOT NULL,
 binding_epoch bigint NOT NULL,
 verified_join_event_id varchar(128) NOT NULL,
 provider_join_event_key text NOT NULL,
 observed_join_at timestamptz NOT NULL,
 first_received_at timestamptz NOT NULL,
 newcomer_until timestamptz NOT NULL,
 source_revision bigint NOT NULL
);
CREATE TABLE protection_fact (
 id varchar(128) NOT NULL PRIMARY KEY,
 version bigint NOT NULL,
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL,
 resource_id varchar(128) NOT NULL,
 community_id varchar(128) NOT NULL,
 subject_id varchar(128) NOT NULL,
 mode_id varchar(128) NOT NULL,
 generation bigint NOT NULL,
 membership_episode_id varchar(128) NOT NULL,
 mode_revision bigint NOT NULL,
 observed_at timestamptz NOT NULL,
 expires_at timestamptz NOT NULL,
 kind text NOT NULL,
 coverage text NOT NULL,
 source_join_event_id varchar(128) NOT NULL,
 causal_root_id varchar(128) NOT NULL,
 notification_eligible boolean NOT NULL
);
CREATE TABLE protection_mode_item (
 id varchar(128) NOT NULL PRIMARY KEY,
 version bigint NOT NULL,
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL,
 mode_id varchar(128) NOT NULL,
 generation bigint NOT NULL,
 membership_episode_id varchar(128) NOT NULL,
 fact_id varchar(128) NOT NULL,
 review_kind text NOT NULL
);
```

### Stage-B phase-specific writer assignments

E1 reservation.compute_units is the original fixed upper-bound liability, not measured compute. E1 compute_debited=compute_upper_bound,actual_compute_units=NULL,compute_refunded0,completion_proven=false. E2 proven completion retains compute_units unchanged, sets actual,compute_debited=actual and compute_refunded=upper−actual atomically under original windows/root fence. R ambiguous completion retains full debit and zero refund with NULL actual and false completion. No phase uses min(measured,remaining). Pre-E1 budget refusal has EvaluationCommit reservation_id=NULL,statusSTOPPED,actual_units0,committed_intents0,planNULL and no interpreter/reservation. A commit with reservation has exact referenced accounting; NULL cannot mean missing known reservation.

Current literal stored state assignments are FactorEnrollment PENDING/VERIFIED/EXPIRED/REVOKED; ConsumerApplication CLAIMED/APPLIED; EvaluationPlan READY/DISPATCHED/DISABLED; MigrationProgress PENDING/ADMITTED/COMPLETED/FAILED/SKIPPED; BootstrapNomination ISSUED/REVIEWED/CONSUMED/EXPIRED/REVOKED. The writer strings and entity schemas use those exact values; user-facing descriptions are separate projections.

### Complete MOD-PROTECT-2 physical transaction

Protection START comes from CR-01.resource.update.v1 intent PROTECTION_START, with protected local mutation proof. Lock Resource and current mode generation; reject active mode or second start in the same minute. Commit ACTIVE mode,new generation,activation_mutation_receipt_id,starts_at/expires_at (default900s,60..3600),reason MANUAL_RAID/NEWCOMER_REVIEW,coverage OBSERVED_ONLY,fact_count0,current minute and count0,receipt/audit/event. STOP CASes ACTIVE→STOPPED,stopped_at=DBnow and retains generation fence; expiry sets EXPIRED at exclusive deadline. CR-01.settings.read.v1 view PROTECTION returns exact mode/counters/coverage, not an inferred detector claim.

Verified join producer creates newcomer_observation once by(tenant,resource,subject,membership_episode),with binding_epoch/provider_join_event_key unique. observed_join_at comes from verified provider/admission evidence,first_received_at DBUTC,newcomer_until=observed_join_at+86400s. Future provider join beyond receive+2s quarantines; missing history is UNKNOWN and creates no episode/fact. Duplicate delivery cannot reset newcomer expiry; leave/rejoin creates another observed episode.

IP-moderation.protection.observe.v1 locks exact ACTIVE mode/generation and newcomer episode, checks now<mode expiry AND newcomer_until,current binding/privacy authority,then dedups protection_mode_item(mode,generation,episode,NEWCOMER_REVIEW). If total1000 or minute100 exhausted, set coverage LIMITED and admit only one aggregate diagnostic/minute with last_diagnostic_minute; no individual fact/intent beyond quota. Otherwise increment fact_count/current_minute_fact_count,write immutable protection_fact and mode_item,claim rolling NoticeSuppression PROTECTION if eligible,and commit typed fact outbox/consumer marker/audit atomically. Fact expires=min(mode expiry,newcomer_until),captures current mode revision/generation and coverage. It has no fabricated flood count/window fields. Review intent traverses the bounded evaluator/runner and never directly bans/mutes. Runner compares mode generation/state/expiry again before effect; possible prior send remains UNKNOWN. Restart preserves counters/facts/generation and suppression. GC retains minimal noncontent control/dedup at least37d and all unresolved/restore horizons.

```sql
CREATE UNIQUE INDEX newcomer_episode_once ON newcomer_observation(tenant_id,resource_id,subject_id,membership_episode_id);
CREATE UNIQUE INDEX newcomer_join_once ON newcomer_observation(tenant_id,binding_epoch,resource_id,provider_join_event_key);
CREATE UNIQUE INDEX protection_episode_once ON protection_mode_item(tenant_id,mode_id,generation,membership_episode_id,review_kind);
CREATE UNIQUE INDEX protection_fact_once ON protection_fact(tenant_id,mode_id,generation,membership_episode_id,kind);
ALTER TABLE protection_mode ADD CONSTRAINT protection_generation_positive CHECK(generation>0);
ALTER TABLE protection_mode ADD CONSTRAINT protection_counters CHECK(fact_count BETWEEN 0 AND 1000 AND current_minute_fact_count BETWEEN 0 AND 100);
```

### Rolling FLOOD and PROTECTION notice eligibility

notice_suppression is unique(tenant,Community,subject,notice_type),where notice_type FLOOD or PROTECTION selects separate rolling barriers. Lock this row before notice admission. now must be>=next_eligible_at; acceptance sets last_accepted_at=now,next_eligible_at=now+86400s and claimed_fact_id atomically with the admitted intent. utc_date records last admission date as secondary metadata and never authorizes a new midnight claim. UNKNOWN or failed send does not refund eligibility. Two resources/episodes in the same Community share the same type barrier. Restore reads current suppression/revocation before any pending send. Bound record GC to next eligibility plus7d replay and all unresolved effects/restores.

```sql
-- Rolling notice index is defined in current constraint block above.
```

Custody current retention follows root5ab1c8a: expiry<=T0+300s, purge<=60s after earlier terminal invalidation/expiry, hard live candidate boundT0+360s inclusive of scan. ACTIVE material is excluded; backups30d/tombstones>=37d are separate.

SealedCredential ciphertext purge retains the metadata row and FKidentity as a tombstone: encrypted_blob may beNULL only in REVOKED/EXPIRED within60s after terminal invalidation/expiry and no later than intake.created_at+360s, including collector interval. PENDING_VALIDATION/STAGED/ACTIVE require nonnull ciphertext. No resolver may decrypt a null/revoked/expired row. Nonsecret journal reservation/nonce/key/generation and receipt linkage remain through37d or longer references, preserving restore fences without retaining unused ciphertext.

### Bounded external preparation before local T0

The external custodian SERVICE_POLICY gate owns PrepareCase keyed exactly(tenant_id,actor_id,audience,purpose,intent_id), with associated proof_id,semantic payload_mac,key version,resource_id and expiry=min(proof expiry,now+300s). The trusted MOD-03 adapter calls typed custody.prepare.admit.v1 before ReserveNonce. Custodian atomically creates at most one current prepare per proof and intent, rejects changed MAC with IDEMPOTENCY_CONFLICT, limits10 prepares/subject per rolling60s and2 live prepares/resource, and returns signed prepare_ref/status. This operational admitted-case identity is source_operation_ref in SERVICE_POLICY; it creates no tenant capability. The same proof cannot authorize another concurrent prepare or payload. No application SQL lock spans custodian calls.

Opaque candidate credential/intake identity is allocated once within PrepareCase and returned on replay; payload_id is deterministically that credential ID+credential_version. Same-key prepare retries reuse signed status and existing reservation/seal references, not fresh object IDs. ReserveNonce retains unique(key_id,payload_id). An uncertain reserve/seal is burned/quarantined under that prepare; the adapter cannot increment version or allocate another payload as an automatic retry. A new explicit owner intent/proof is needed after terminal preparation failure. The external prepare gate rechecks proof/authority/current policy before each use and expiry. Missing signed current prepare denies allocation/encryption.

Local T0 rechecks exact prepare_ref proof/intent/MAC/resource/epochs and atomically publishes candidate ciphertext,intake,real mutation receipt and LOCAL_MUTATION proof binding before getMe. Concurrent loser sees already published intent or proof conflict and cannot activate another prepared candidate. The signed PrepareCase remains bounded even if local T0 crashes; expiry revokes its allocation authority and orphan seal remains inaccessible without local receipt. No raw token or preimage is stored in PrepareCase, only keyed MAC and safe identity. These fixed ports/records are external operational-custodian integration obligations, not hidden local product-table writes; S4 operational inventory owns their durable implementation.

Newcomer observation persistence is independent of any active protection mode: verified join history plus unique join key,immutable expiry and consumer-application marker commit first. Only a later optional protection observer reads the committed episode and atomically applies mode counters/fact/item/suppression. Missing history yields UNKNOWN and no fact. Protection start/stop/expiry map ST-203/204/205; accepted fact ST-222; quota-limited coverage update ST-248 creates no101st/1001st individual fact or intent and never extends expiry.

```sql
ALTER TABLE evaluation_commit ADD CONSTRAINT zero_reservation_refusal CHECK
 (reservation_id IS NOT NULL OR (status='STOPPED' AND actual_units=0 AND committed_intents=0 AND plan_id IS NULL));
ALTER TABLE sealed_credential ADD CONSTRAINT sealed_payload_lifecycle CHECK
 (encrypted_blob IS NOT NULL OR state IN ('REVOKED','EXPIRED'));
```

Historical S4 2bf8cbb24h retention choice is superseded by root5ab1c8a CE-R1-CUSTODY-01. Current collection locks the same intake/credential/receipt rows as validation/consume and excludes ACTIVE credentials. Missed live purge deadline remains a reportable failure; it never reauthorizes expired material.


## Post-B CE-R1-18/19 exact semantic admission

ConsumerApplication uniqueness is tagged scope_kind plus null-safe tenant/global_owner identity,consumer_id,event_id. TENANT requires tenant only; GLOBAL_OWNER requires protected owner only. Two global events with the same consumer/event serialize under this key despite tenantNULL. Different protected owners are distinct authorized scopes; a client cannot select scope authority.

```sql
CREATE UNIQUE INDEX idempotency_semantic_once ON idempotency_record
(scope_kind,COALESCE(tenant_id,''),COALESCE(global_owner_id,''),actor_id,command_id,contract_version,COALESCE(target_key,''),client_key);
ALTER TABLE idempotency_record ADD CONSTRAINT replay_scope_xor CHECK
 ((scope_kind='TENANT' AND tenant_id IS NOT NULL AND global_owner_id IS NULL)
 OR (scope_kind='GLOBAL_OWNER' AND tenant_id IS NULL AND global_owner_id IS NOT NULL));
```

Registry admission derives command_id and contract_version from the trusted selected descriptor for EVERY direct child; CR-17.dispatch payload cannot assign another command's identity or authority. target_key is a canonical typed resolved target identity; absent-create uses NULL under the null-safe unique key, while an actual target key cannot be empty. Claim the semantic replay row before creating an aggregate. Concurrent same-key absent creates contend on that UNIQUE key, then lock/re-read the winner: same canonical payload returns committed authorized result, changed digest yields IDEMPOTENCY_CONFLICT, in-flight winner returns bounded pending/retry without another aggregate. Aggregate writes,event/audit,outbox and serialized safe result commit with idempotency state COMMITTED in the same transaction. If transaction rolls back, no successful receipt or aggregate survives; retry may claim anew. A saved result is reauthorized/redacted for current visibility before delivery and cannot resurrect deleted content. Restore retains replay keys and current privacy/epoch fences through replay horizon before accepting create requests.

Root5ab1c8a custody retention is authoritative: candidate validity<=300s fromT0; receipt expiry=min(publicationnow+300s,intakeexpiry); terminal/unused candidate ciphertext purges on earlier invalidation/expiry with scan<=60s,hard live-cipher deadlineT0+360s. ACTIVE credentials excluded until rotate/disconnect/revoke. Tombstones>=37d/unresolved references and encrypted backups30d are distinct horizons; missed live purge is a reportable breach, never extended usage authority.

Reminder deadline source is exactly persisted reminder.created_at+86400s. No nonexistent episode_expiry/policy_cutoff field is consulted. Before any due admission lock membership and require matching subject/resource/entry_generation, unfinished current submission, unexpired submission.draft_expires_at when DRAFT, and nonrevoked policy/current scope. A read/retry or next_due advance never extends the frozen deadline. Wire preferences ru/en map to storageRU/EN and inverse at read.

```sql
ALTER TABLE consumer_application ADD CONSTRAINT consumer_scope_xor CHECK
 ((scope_kind='TENANT' AND tenant_id IS NOT NULL AND global_owner_id IS NULL)
 OR (scope_kind='GLOBAL_OWNER' AND tenant_id IS NULL AND global_owner_id IS NOT NULL));
ALTER TABLE idempotency_record ADD CONSTRAINT replay_target_nonempty CHECK(target_key IS NULL OR length(target_key)>0);
```

The semantic replay unique index claims the entire direct-child/version/target key before absent-create. Its serialized result belongs to the committed receipt, not a separately reconstructed response from newly created rows. Global-owner and tenant replay partitions are exact tagged identities; NULL does not bypass their unique conflict. Read-only child queries do not create mutation replay rows unless their explicit contract requires a durable snapshot cursor.

ChallengeIntentScope is a closed persisted snapshot in auth_challenge.scope: verified AuthorityScope action/resource fields plus target_id,target_version,target_command,intent_digest. evaluate constructs it from the resolved target/current descriptor and accepted intent hash; establish copies it to proof scope and explicit target columns after factor verification. The opaque intent_id is a correlation identity, not an undeclared separate authority table. Target change requires a fresh challenge/intent.

TeamInvitation.capabilities is a closed array of {action,resource_id nullable,expires_at nullable}. Issuance preserves the exact validated resource/expiry scope under current issuer_grant_id. Acceptance rechecks issuer grant ancestry/epoch and each entry's bounds, then creates only those CapabilityGrant action/resource/expiry values. Strings alone cannot encode the delegated resource scope and are not the current persisted representation.

Retention distinguishes pre-state under the locked credential row: never-activated candidate retains intake expiry<=T0+300s and hard purgeT0+360s. ACTIVE is excluded from that old candidate clock. On ACTIVE→REVOKED (rotation/disconnect/security revoke), set revoked_at=DBcommitUTC and expires_at=revoked_at; purge live ciphertext by revoked_at+60s while preserving nonsecret tombstone. A credential activated long ago is never assigned an impossible past created_at+360s purge deadline. Receipt/initial candidate expiry remains unchanged.
Compiled rule digest is selected under chief delegated design authority as SHA256 of UTF-8 domain separator D2-RULESPEC-2 followed by RFC8785 canonical validated RuleSpec bytes. Compiler/schema version is part of validated spec; replay never reinterprets an old digest under a different compiler.

Selected delegated finite-source formulas: TeamInvitation expiry=min(issuecommit+900s,finite issuer grant expiry); AuthChallenge expiry=min(issuecommit+300s,Session.expires_at). AccessGrant is nonexpiringNULL by default because current approval API supplies no expiry. No finite grant timer is inferred from entitlement or an undeclared AccessPolicy. Current grants remain tied to membership episode/current policy and explicit revoke. No unnamed access-policy deadline is assumed. Revoke/current eligibility is checked independently, and replay never extends deadlines.

ChallengeIntentScope.intent_digest is the server digest, distinct from untrusted input.intent_hash payload_commitment. Snapshot session_epoch copies Session.session_epoch; membership_epoch is the semantic alias of CommunityMembership.entry_generation; binding_epoch copies BotBinding.binding_epoch. No separate membership_epoch column is invented on Membership. Nullable epoch applies only when that authority branch is inapplicable; loss of a required binding cannot be encodedNULL to bypass validation.

Proof epochs are immutable issuance snapshots copied from persisted ChallengeIntentScope; identity epoch copies InternalIdentity.identity_epoch. Subsequent authority change invalidates use instead of updating proof epochs. membership_epoch/binding_epoch areNULL only genuinely inapplicable global-owner/nonresource branches; required branch missing authority denies issuance/use. Binding/expiry/revoke preserves the original epoch values.

Restriction expiry exact sources: explicit staff apply.input.until must be UTC later than admissionDBnow; automated restrict uses firstadmissionDBnow plus the frozen RuleVersion.spec.actions[i].durationSeconds1..2592000. ONBOARDING without timed action usesNULL until completion lifts its own cause. Retries preserve first deadline and cannot extend it.

Current restriction dimension production is exact: staff apply causeONBOARDING/SPAM/ABUSE/MANUAL and RuleSpec restrict dimension sendMessages create {send_messages:false}. RuleSpec warn/review creates no restriction. RestrictionDimensions has only send_messages/send_media/join; no current input supplies BAN/MUTE or polls/other_messages dimensions. Unknown dimension keys fail the closed schema, and cause labels remain separate independent reason identities. No hidden type mapping expands current API authority.

## PREPARE-T1-INTEGRATION external continuation binding

Current external port/schema authority is [S4 7a8c8d4 OPERATIONAL_STORAGE](https://github.com/Burn2288/Genezis-Platform/blob/7a8c8d4daec600afb48b1dab4c146dda4eba5fb6/docs/d2/v2/OPERATIONAL_STORAGE.md). PrepareCase, PreparePhase and GetMeVerificationAttestation are external operational records, not new local product tables. The application stores existing credential/intake/receipt/external-reservation references; the application resumes only from persisted exact prepare_ref, signed attestation and verified_phase_ref; no unspecified by-tuple lookup port is assumed. No new public child is needed; durable continuation metadata is stored in the existing custody_intake row.

1. T0 commits the actual local intake MutationReceipt and proof LOCAL_MUTATION binding together with encrypted pending credential. After commit, MOD-03 calls custody.prepare.publish.confirm.v1 with kind T0_PARENT, exact parent prepare_ref/current version and publication_ref=the committed intake.mutation_receipt_id. External writer rereads the authoritative application receipt/intake/proof tuple through trusted MOD-03 read port, then CASes SEALED→PUBLISHED. No application SQL lock spans confirmation. getMe cannot begin until the confirmed current PUBLISHED parent is resolved; lost confirmation response is recovered by exact status/receipt reread, never another T0 or nonce allocation.
2. Trusted MOD03_GETME_VERIFIER decrypts only the admitted version1 payload under current parent/binding/key authority and performs read-only getMe outside SQL. After safe bot identity is proven, it calls custody.verification.record.v1 to append immutable signed GetMeVerificationAttestation. The body binds parent prepare_ref,credential_id,credential_version1,payload_id,external_reservation_ref,T0 mutation receipt,current context and bot ID; no token/provider URL. Signer scope CustodyGetMeVerification, current installed issuer registry/revocation, body<=16KiB and expiry<=min(parent proof expiry,issued+60s) are mandatory. Changed same-ref body conflicts. Missing/expired attestation creates no verified local receipt.
3. Worker calls custody.prepare.verified.admit.v1 using the PUBLISHED parent/current version,T0 mutation receipt,verified bot ID,attestation_ref and current signed SERVICE_POLICY context. Custodian resolves the immutable verifier fact and creates at most one VERIFIED_RESEAL phase per parent. Credential ID is unchanged, credential_version is exactly2 and payload_id is canonical(credential_id,2). Existing phase replay returns its current signed state; changed tuple conflicts. Expiry/revoke/quarantine ends this phase and cannot allocate version3 or substitute another attestation.
4. For T1, SERVICE_POLICY.source_operation_ref resolves the exact PreparePhase.phase_ref. External ReserveNonce/Encrypt/Seal validates that phase/current parent/attestation/context and seals only version2 verified-bot AAD. All external I/O is outside application SQL. Application T1 then locks/rechecks intake version, SAMEBOUND T0 proof/current epochs/control plus current signed phase SEALED and exact reservation/payload/generation. It atomically publishes resealed credential_version2, intake VERIFIED and one ISSUED custody_receipt with safe event/audit/status. It neither consumes nor rebinds proof again.
5. After application T1 commit, MOD-03 calls custody.prepare.publish.confirm.v1 kind T1_VERIFIED_PHASE, publication_ref=custody_receipt.id. External writer rereads the actual committed receipt+VERIFIED intake+version2 tuple, then CASes phase SEALED→PUBLISHED. Resolution/consume remains fail-closed until current external seal/publication match is confirmed. If acknowledgment is lost, status/reconciliation reuses that exact committed receipt and phase; it never reruns publication or emits another receipt. SQL failure after external seal leaves an inaccessible burned orphan under the same phase, cleaned by current300/60/360 policy. Ambiguous phase never advances to version3.

Typed requests/results/errors are S4 operational-records CustodyPrepareConfirmRequest/Result, GetMeVerificationAttestation and CustodyVerifiedPrepareRequest/Result/Error. Fixed caller capabilities are MOD03_PUBLICATION_CONFIRM, MOD03_GETME_VERIFIER and MOD03_VERIFIED_CONTINUATION; tenant/client payloads cannot invoke these ports directly or supply unsigned success. All signature/current-authority checks apply at append/replay/admission/confirm; a historical PUBLISHED parent is not renewed authority. ACTIVE credential decryption later uses current binding/credential epoch and key/SEALED journal state, not expired intake signatures. Root retention300/scan60/hard360 for never-active candidates remains unchanged; previously ACTIVE revoke uses revoked_at+60s.


### Durable continuation references and exact replay

T0 persists required custody_intake.prepare_ref from the verified signed parent response. All T0 confirm/status recovery uses this exact reference. After trusted getMe, the verifier creates and signs one exact GetMeVerificationAttestation body, then CAS-persists that full closed body in custody_intake.verification_attestation under current validation lease/fence BEFORE calling custody.verification.record.v1. The stored body is immutable for that intake; changed verification tuple conflicts. Lost append response replays the identical signed body and attestation_ref, never regenerates a new fact or relies on lost process memory. Signature expiry/current authority still gate future use.

verified.admit uses persisted prepare_ref and stored verification_attestation.attestation_ref plus the actual T0 mutation receipt. After its signed reply, CAS-persist verified_phase_ref under the same current lease/fence BEFORE any phase ReserveNonce/Encrypt/Seal. Crash between external phase creation and local ref persistence replays the exact verified.admit request from stored parent/body/receipt; its unique(parent,VERIFIED_RESEAL) returns that same phase. No new attestation, version or payload is allocated. T1 publication/confirmation recovery reads persisted phase_ref and actual custody_receipt.id. Missing required persisted reference closes continuation/status rather than inventing a lookup by tuple.

Unbound STAGE uses the explicitly tagged CREATE/absent-binding target branch: expected absent version1 and a server-reserved prospective initial BotBinding.binding_epoch1 normalize the external prepare context's required binding_epoch. This is a prospective value, not a claim that an existing binding row was read. Existing-binding STAGE/ROTATE uses the actual locked BotBinding.binding_epoch. The proof's own binding_epoch snapshot stays NULL in a genuinely inapplicable CREATE branch; it is not rewritten to fabricate an existing authority row. Parent/phase source request records CREATE mode and current target/control evidence so a value1 cannot cross into an existing-binding branch.


## Current personal resource, OP and semantic reconciliation

The preserved d8 source cut had99 product entities/1333 fields and143 public IDs. Current product inventory is102 entities/1397 fields and146 public IDs; operational OP26 and cold16 records remain separately enumerated, not product-field inflation. Current source graph is RESOURCE_ADMISSION.md, OP_INTEGRATION.md and SEMANTIC_SOURCE_CORRECTIONS.md; these selected definitions supersede ancestor prose/counts. The complete CREATE blocks above include all current product columns. RESOURCE_STORAGE.sql.md/SEMANTIC_STORAGE.sql.md explain provenance and future migration choices, not competing execution scripts. Existing support rows need proven authoritative backfill/quarantine, never guessed kinds. OP_STORAGE/COLD_RESTORE_STORAGE define their own separate operational SQL domains and exact current inventory/ports.

```sql
CREATE UNIQUE INDEX resource_confirmed_chat ON resource(provider_chat_id) WHERE provider_chat_id IS NOT NULL AND kind IN ('BASIC_GROUP','SUPERGROUP','CHANNEL');
CREATE UNIQUE INDEX binding_resource_once ON binding_resource(binding_id,resource_id);
CREATE UNIQUE INDEX resource_control_one_pending ON resource_control_attempt(resource_id) WHERE state='PENDING';
CREATE UNIQUE INDEX resource_control_request ON resource_control_attempt(tenant_id,actor_id,original_request_id);
CREATE UNIQUE INDEX resource_control_evidence_attempt ON resource_control_evidence(attempt_id);
ALTER TABLE resource_control_attempt ADD FOREIGN KEY(tenant_id,resource_id) REFERENCES resource(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE resource_control_evidence ADD FOREIGN KEY(tenant_id,resource_id) REFERENCES resource(tenant_id,id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE resource_control_evidence ADD FOREIGN KEY(attempt_id) REFERENCES resource_control_attempt(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE resource ADD FOREIGN KEY(control_evidence_id) REFERENCES resource_control_evidence(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE resource_control_attempt ADD FOREIGN KEY(provider_binding_id) REFERENCES provider_binding(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE resource_control_evidence ADD FOREIGN KEY(provider_binding_id) REFERENCES provider_binding(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE resource ADD CONSTRAINT resource_logical_setup CHECK ((state='STAGED' AND kind='UNVERIFIED_TELEGRAM' AND provider_chat_id IS NULL AND control_evidence_id IS NULL) OR (state<>'STAGED' AND kind<>'UNVERIFIED_TELEGRAM'));
```

Same-tenant Resource/Community keys already defined above support all new composite FKs. Owner checks additionally match evidence/attempt/resource/actor/provider/binding tuple and immutable confirmed coordinate; FK alone never authorizes. Resource count stock is serialized under Tenant/policy/Community lock, including STAGED/DISABLED, no fake quota window. Independent current RecoveryControl NORMAL/current-generation ready acknowledgment gates ordinary OP/product/worker admission before any restored authority or possible effect.

Current CREATE consolidation also moves already-declared invited_permit_id, protection mode counters/generation and notice rolling timestamps from their former ADD COLUMN fragments into the exact table blocks. This clarifies the existing schema, adds no new dictionary fields or behavior. No migration was executed.


## Current cold-genesis predicate (S4 34f4a806)

Ordinary readiness requires current external RecoveryControl NORMAL and matching head/control generation. Exact initial genesis NORMAL/fence0/case=NULL/lease=NULL has no restored target and requires no nonexistent RecoveryReadyAck; verified installation/config/schema/current authority gates still apply. After any fence>=1, NORMAL additionally requires retained completed case and exact current-generation target RecoveryReadyAck. RESTORE_LOCKED/REOPEN_PENDING, missing authority or stale ACK denies. No import/reset may return a used control to genesis. This explicit branch supersedes earlier unconditional ACK wording in this document.


## All105 source corrections, block1

```sql
CREATE UNIQUE INDEX profile_live_owner_once ON profile(owner_identity_id) WHERE state<>'DELETED';
CREATE UNIQUE INDEX community_preferences_own_once ON community_preferences(tenant_id,community_id,subject_id);
```

NO_MATCH/STOPPED EvaluationCommit.completed_event_id is an explicitly named LOCAL_AUDIT_COMPLETION alias to the exact local AuditEvent.id, equal audit_event_id; no EventRecord/outbox/event-budget allocation. MATCH uses actual budgeted domain event. Interests absent virtual1 saves stored2 under exact owner lock, preserving current wire min2. See ALL105_SOURCE_RECONCILIATION.md for current guards and finite document witnesses.


```sql
CREATE TABLE session_refresh_use (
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
```


```sql
CREATE TABLE export_download_receipt (
 id text NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id)<=128),
 version bigint NOT NULL CHECK (version>=1),
 created_at timestamptz NOT NULL CHECK (created_at IS NULL OR isfinite(created_at)),
 updated_at timestamptz NOT NULL CHECK (updated_at IS NULL OR isfinite(updated_at)),
 tenant_id text NOT NULL CHECK (tenant_id IS NULL OR length(tenant_id)<=128),
 subject_id text NOT NULL CHECK (subject_id IS NULL OR length(subject_id)<=128),
 session_id text NOT NULL CHECK (session_id IS NULL OR length(session_id)<=128),
 session_epoch bigint NOT NULL CHECK (session_epoch>=1),
 identity_epoch bigint NOT NULL CHECK (identity_epoch>=1),
 privacy_epoch bigint NOT NULL CHECK (privacy_epoch>=1),
 export_job_id text NOT NULL CHECK (export_job_id IS NULL OR length(export_job_id)<=128),
 export_job_version bigint NOT NULL CHECK (export_job_version>=1),
 artifact_sha256 text NOT NULL,
 expires_at timestamptz NOT NULL CHECK (expires_at IS NULL OR isfinite(expires_at)),
 state text NOT NULL CHECK (state IN ('ISSUED','REDEEMED','EXPIRED','REVOKED')),
 redeemed_at timestamptz CHECK (redeemed_at IS NULL OR isfinite(redeemed_at))
);
```


## Current all105 exact source keys and private data

ALL105_SOURCE_RECONCILIATION.md and exact owner protocols define the new source/transform/read/phase guards. Current product counts derive bytes; operational source inputs remain SOURCE_INPUT_INVENTORY/STORAGE, OP/COLD realms separate. No SQL executed. Closed nested JSONB is validated by named owner schema, not arbitrary client replacement. Auth hashes and session-refresh ledger are SECURITY_PRIVATE and excluded from exports/logs/public read DTOs. Receipt consumption never proves delivered export bytes.

```sql
CREATE UNIQUE INDEX session_refresh_generation_once ON session_refresh_use(session_id,generation);
CREATE UNIQUE INDEX session_refresh_hash_once ON session_refresh_use(hash_key_version,token_hash);
ALTER TABLE session_refresh_use ADD FOREIGN KEY(session_id) REFERENCES session(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE session_refresh_use ADD CONSTRAINT refresh_use_scope_xor CHECK ((scope_kind='TENANT' AND tenant_id IS NOT NULL AND global_owner_id IS NULL) OR (scope_kind='GLOBAL_OWNER' AND tenant_id IS NULL AND global_owner_id IS NOT NULL));
CREATE UNIQUE INDEX admission_episode_once ON onboarding_submission(membership_id,entry_generation);
CREATE UNIQUE INDEX attribution_episode_once ON attribution_touch(membership_id,entry_generation);
ALTER TABLE onboarding_submission ADD FOREIGN KEY(reused_from_submission_id) REFERENCES onboarding_submission(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE attribution_touch ADD FOREIGN KEY(membership_id) REFERENCES community_membership(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE export_download_receipt ADD FOREIGN KEY(export_job_id) REFERENCES export_job(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE export_download_receipt ADD FOREIGN KEY(session_id) REFERENCES session(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE export_download_receipt ADD CONSTRAINT download_redeemed_time CHECK ((state='REDEEMED' AND redeemed_at IS NOT NULL) OR (state<>'REDEEMED' AND redeemed_at IS NULL));
```

Same-tenant/subject/Community/episode, current target owner, exact immutable predecessor and current privacy/fence predicates additionally checked by named owner in same transaction; FK alone does not authorize cross-owner action. Existing source rows require explicit verified backfill/quarantine before any future migration; no guessed epoch, ancestry, active owner or grant is seeded. Session authentication uses actual private source/epochs and credential generation; initial bootstrap authority remains separate300s despite8h bounded restricted authentication. Reentry is LEFT->PENDING and receipt completion, never inferred external membership or automatic grant.


## D2-RESUME-01 product source consistency

The following design DDL completes the preserved analytics source revision index. This is a specification, not an executed migration. Head creation is part of project.create's Community transaction, even for an empty cohort; existing data requires a proved schema-activation capture boundary, never an inferred historic answer count. Each actual input correction/deletion/retention change updates the head in its own source transaction. Reads and replay without source changes do not write the head.

```sql
CREATE TABLE analytics_projection_head (
 id text NOT NULL PRIMARY KEY CHECK (length(id) BETWEEN 1 AND 128),
 version bigint NOT NULL CHECK (version>=1),
 created_at timestamptz NOT NULL CHECK (isfinite(created_at)),
 updated_at timestamptz NOT NULL CHECK (isfinite(updated_at)),
 tenant_id text NOT NULL CHECK (length(tenant_id) BETWEEN 1 AND 128),
 community_id text NOT NULL CHECK (length(community_id) BETWEEN 1 AND 128),
 capture_start timestamptz NOT NULL CHECK (isfinite(capture_start)),
 purge_before timestamptz NOT NULL CHECK (isfinite(purge_before)),
 last_source_audit_id text NOT NULL CHECK (length(last_source_audit_id) BETWEEN 1 AND 128),
 CHECK (capture_start<=purge_before),
 CHECK (created_at<=updated_at),
 UNIQUE (tenant_id,community_id),
 FOREIGN KEY (community_id) REFERENCES community(id) DEFERRABLE INITIALLY DEFERRED,
 FOREIGN KEY (last_source_audit_id) REFERENCES audit_event(id) DEFERRABLE INITIALLY DEFERRED
);
ALTER TABLE session ADD CONSTRAINT session_clock_order CHECK (created_at<=last_activity_at AND last_activity_at<=hard_expires_at AND expires_at<=hard_expires_at);
ALTER TABLE session ADD CONSTRAINT session_hashes_shape CHECK (access_token_hash ~ '^[0-9a-f]{64}$' AND refresh_token_hash ~ '^[0-9a-f]{64}$');
ALTER TABLE session_refresh_use ADD CONSTRAINT refresh_hash_shape CHECK (token_hash ~ '^[0-9a-f]{64}$');
ALTER TABLE export_download_receipt ADD CONSTRAINT export_receipt_digest CHECK (artifact_sha256 ~ '^[0-9a-f]{64}$');
ALTER TABLE export_download_receipt ADD CONSTRAINT export_receipt_clock CHECK (created_at<expires_at AND (redeemed_at IS NULL OR (created_at<=redeemed_at AND redeemed_at<expires_at)));
ALTER TABLE export_job ADD CONSTRAINT export_ready_artifact CHECK (state<>'READY' OR (artifact_ref IS NOT NULL AND artifact_sha256 IS NOT NULL AND expires_at IS NOT NULL));
ALTER TABLE export_job ADD CONSTRAINT export_failed_reason CHECK (state<>'FAILED' OR failure_code IS NOT NULL);
ALTER TABLE attribution_touch ADD CONSTRAINT attribution_campaign_pair CHECK ((campaign_id IS NULL)=(campaign_revision IS NULL));
```

The immutable attribution observation (route, campaign revision, acceptance time, membership episode) remains distinct from the mutable self-report projection. source.submit / correction changes self_report only from the validated stored source answer under the same Submission/Touch/Head transaction and CAS; source deletion erases that self-report under the privacy barrier and invalidates the head. These are audited value-component updates, not fabricated lifecycle transitions. Captured route evidence cannot be rewritten by an answer. A privacy cleanup may erase authorized sensitive values; it does not fabricate a new observed route or preserve an erased answer for analytics. Empty, unauthorized or suppression-limited reads do not disclose private head revisions.


### Exact673a987 source audit/storage joins

OP_CASE readers store the complete closed OpCaseReadAudit under audit_event.safe_metadata.op_case_read (same existing JSONB column). The ordinary closed safe_metadata branch is unchanged; no arbitrary user details are accepted. Outer actor is actual separate OpPrincipal (NULL before authentication), outer tenant is actual authorized scope or NULL; outer aggregate_id/version use actual authorized case or the allocated AuditEvent.id/allowed version0 self-audit before target resolution. The closed nested projection keeps unresolved case/version NULL; no field constraint is relaxed. Required MOD07 audit commit precedes response; audit failure returns no body. This is no new table or product domain Event/Operation. Bootstrap GLOBAL_OWNER MutationReceipt/audit/idempotency uses tenant_id=NULL and actual reserved/existing identity, Session/version1 and final-receipt namespace; no fake Tenant/Intent/previous Session. Existing normal/BYOB Identity source remains separate.


### Actual OP_CASE product linkage

```sql
CREATE UNIQUE INDEX jit_grant_approval_once ON jit_grant(approval_id);
ALTER TABLE jit_grant ADD CONSTRAINT jit_product_approval_fk FOREIGN KEY(approval_id) REFERENCES approval(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE jit_grant ADD CONSTRAINT jit_product_case_fk FOREIGN KEY(operator_case_id) REFERENCES operator_case(id) DEFERRABLE INITIALLY DEFERRED;
```

ST-277 creates the actual PENDING Approval as an internal child of the request UOW; ST-278 is its independent decision child. No new public command. Actual Approval.intent_id=Grant.id and the inverse Grant.approval_id relation plus private request source identify the TENANT_CASE namespace; UUID equality alone does not. Ordinary approve/revoke/auth reads cannot mutate or disclose that private row. Request/decision OpMutationReceipt and bound OpProof/current source chains are resolved through the actual OP namespace and same-primary owner UOW, with no duplicated shadow grant table. Cross-authority/current trust references remain checked logical owner links, not fabricated tenant Identity FKs. Canonical live InternalIdentity state is ESTABLISHED; canonical rejected Approval is DECLINED (JitGrant REJECTED); S4 narrative ACTIVE/REJECTED is translated without new enum values.

The two new scoped control facts OpCaseApprovalRequested/Decided feed only private case read models and security audit. No normal tenant rule/effect/export/log fanout or new execution authority follows a pending/approved fact; readers always recheck current source state. Own close keeps historical Approval and source proof, needs no new factor/proof, writes only exact own Grant CLOSED+receipt/audit under current private session.
