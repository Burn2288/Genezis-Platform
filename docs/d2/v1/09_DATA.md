# D2 data and transactions

PROPOSED PostgreSQL candidate. DDL below is documentation. IDs are opaque strings of 1–128 characters; version is positive integer; timestamps are server UTC instants. SQL NULL is absent, UNKNOWN is an explicit state. [Field dictionary](DATA_DICTIONARY.csv) defines every physical field and owner. JSONB payloads require canonical schemas from the matching CR family before storage.

## Target DDL

```sql
CREATE TABLE tenant (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  name text NOT NULL,
  state text NOT NULL,
  policy_epoch bigint NOT NULL
);

CREATE TABLE community (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  tenant_id varchar(128) NOT NULL CHECK (tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
  name text NOT NULL,
  state text NOT NULL,
  primary_resource_id varchar(128) NOT NULL CHECK (primary_resource_id IS NULL OR length(primary_resource_id) BETWEEN 1 AND 128),
  entry_policy_id varchar(128) NOT NULL CHECK (entry_policy_id IS NULL OR length(entry_policy_id) BETWEEN 1 AND 128),
  entry_policy_revision bigint NOT NULL
);

CREATE TABLE resource (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  tenant_id varchar(128) NOT NULL CHECK (tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
  community_id varchar(128) NOT NULL CHECK (community_id IS NULL OR length(community_id) BETWEEN 1 AND 128),
  kind text NOT NULL,
  provider_chat_id text,
  state text NOT NULL
);

CREATE TABLE bot_binding (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  tenant_id varchar(128) NOT NULL CHECK (tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
  provider_bot_id text NOT NULL,
  secret_ref text NOT NULL,
  binding_epoch bigint NOT NULL,
  credential_epoch bigint NOT NULL,
  state text NOT NULL
);

CREATE TABLE binding_resource (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  tenant_id varchar(128) NOT NULL CHECK (tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
  binding_id varchar(128) NOT NULL CHECK (binding_id IS NULL OR length(binding_id) BETWEEN 1 AND 128),
  resource_id varchar(128) NOT NULL CHECK (resource_id IS NULL OR length(resource_id) BETWEEN 1 AND 128),
  rights_snapshot jsonb NOT NULL,
  observed_at timestamptz
);

CREATE TABLE internal_identity (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  state text NOT NULL,
  identity_epoch bigint NOT NULL
);

CREATE TABLE provider_binding (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  identity_id varchar(128) NOT NULL CHECK (identity_id IS NULL OR length(identity_id) BETWEEN 1 AND 128),
  provider text NOT NULL,
  audience text NOT NULL,
  provider_subject text NOT NULL,
  verified_at timestamptz NOT NULL,
  state text NOT NULL
);

CREATE TABLE tenant_subject (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  tenant_id varchar(128) NOT NULL CHECK (tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
  identity_id varchar(128) NOT NULL CHECK (identity_id IS NULL OR length(identity_id) BETWEEN 1 AND 128),
  subject_epoch bigint NOT NULL,
  state text NOT NULL
);

CREATE TABLE session (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  tenant_id varchar(128) CHECK (tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
  subject_id varchar(128) NOT NULL CHECK (subject_id IS NULL OR length(subject_id) BETWEEN 1 AND 128),
  audience text NOT NULL,
  session_epoch bigint NOT NULL,
  expires_at timestamptz NOT NULL,
  state text NOT NULL
);

CREATE TABLE capability_grant (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  tenant_id varchar(128) NOT NULL CHECK (tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
  subject_id varchar(128) NOT NULL CHECK (subject_id IS NULL OR length(subject_id) BETWEEN 1 AND 128),
  resource_id varchar(128) CHECK (resource_id IS NULL OR length(resource_id) BETWEEN 1 AND 128),
  action text NOT NULL,
  parent_grant_id varchar(128) CHECK (parent_grant_id IS NULL OR length(parent_grant_id) BETWEEN 1 AND 128),
  expires_at timestamptz,
  state text NOT NULL
);

CREATE TABLE team_invitation (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  tenant_id varchar(128) NOT NULL CHECK (tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
  target_subject_id varchar(128) NOT NULL CHECK (target_subject_id IS NULL OR length(target_subject_id) BETWEEN 1 AND 128),
  issuer_grant_id varchar(128) NOT NULL CHECK (issuer_grant_id IS NULL OR length(issuer_grant_id) BETWEEN 1 AND 128),
  capabilities jsonb NOT NULL,
  token_digest text NOT NULL,
  expires_at timestamptz NOT NULL,
  state text NOT NULL
);

CREATE TABLE auth_challenge (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  subject_id varchar(128) NOT NULL CHECK (subject_id IS NULL OR length(subject_id) BETWEEN 1 AND 128),
  session_id varchar(128) NOT NULL CHECK (session_id IS NULL OR length(session_id) BETWEEN 1 AND 128),
  intent_id varchar(128) NOT NULL CHECK (intent_id IS NULL OR length(intent_id) BETWEEN 1 AND 128),
  audience text NOT NULL,
  action text NOT NULL,
  scope jsonb NOT NULL,
  expires_at timestamptz NOT NULL,
  state text NOT NULL
);

CREATE TABLE step_up_proof (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  subject_id varchar(128) NOT NULL CHECK (subject_id IS NULL OR length(subject_id) BETWEEN 1 AND 128),
  session_id varchar(128) NOT NULL CHECK (session_id IS NULL OR length(session_id) BETWEEN 1 AND 128),
  challenge_id varchar(128) NOT NULL CHECK (challenge_id IS NULL OR length(challenge_id) BETWEEN 1 AND 128),
  intent_id varchar(128) NOT NULL CHECK (intent_id IS NULL OR length(intent_id) BETWEEN 1 AND 128),
  audience text NOT NULL,
  scope jsonb NOT NULL,
  assurance text NOT NULL,
  epoch bigint NOT NULL,
  expires_at timestamptz NOT NULL,
  state text NOT NULL
);

CREATE TABLE approval (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  tenant_id varchar(128) NOT NULL CHECK (tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
  intent_id varchar(128) NOT NULL CHECK (intent_id IS NULL OR length(intent_id) BETWEEN 1 AND 128),
  approver_subject_id varchar(128) NOT NULL CHECK (approver_subject_id IS NULL OR length(approver_subject_id) BETWEEN 1 AND 128),
  expires_at timestamptz NOT NULL,
  state text NOT NULL
);

CREATE TABLE operator_case (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  operator_identity_id varchar(128) NOT NULL CHECK (operator_identity_id IS NULL OR length(operator_identity_id) BETWEEN 1 AND 128),
  tenant_id varchar(128) NOT NULL CHECK (tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
  purpose text NOT NULL,
  scope jsonb NOT NULL,
  expires_at timestamptz NOT NULL,
  state text NOT NULL
);

CREATE TABLE jit_grant (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  operator_case_id varchar(128) NOT NULL CHECK (operator_case_id IS NULL OR length(operator_case_id) BETWEEN 1 AND 128),
  operator_identity_id varchar(128) NOT NULL CHECK (operator_identity_id IS NULL OR length(operator_identity_id) BETWEEN 1 AND 128),
  approval_id varchar(128) NOT NULL CHECK (approval_id IS NULL OR length(approval_id) BETWEEN 1 AND 128),
  scope jsonb NOT NULL,
  expires_at timestamptz NOT NULL,
  state text NOT NULL
);

CREATE TABLE community_membership (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  tenant_id varchar(128) NOT NULL CHECK (tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
  community_id varchar(128) NOT NULL CHECK (community_id IS NULL OR length(community_id) BETWEEN 1 AND 128),
  subject_id varchar(128) NOT NULL CHECK (subject_id IS NULL OR length(subject_id) BETWEEN 1 AND 128),
  entry_generation bigint NOT NULL,
  state text NOT NULL
);

CREATE TABLE form_version (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  tenant_id varchar(128) NOT NULL CHECK (tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
  community_id varchar(128) NOT NULL CHECK (community_id IS NULL OR length(community_id) BETWEEN 1 AND 128),
  schema jsonb NOT NULL,
  notice_version text NOT NULL,
  state text NOT NULL
);

CREATE TABLE onboarding_submission (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  tenant_id varchar(128) NOT NULL CHECK (tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
  membership_id varchar(128) NOT NULL CHECK (membership_id IS NULL OR length(membership_id) BETWEEN 1 AND 128),
  form_version_id varchar(128) NOT NULL CHECK (form_version_id IS NULL OR length(form_version_id) BETWEEN 1 AND 128),
  rules_version bigint NOT NULL CHECK(rules_version>0),
  answers jsonb,
  submitted_at timestamptz,
  state text NOT NULL
);

CREATE TABLE attribution_touch (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  tenant_id varchar(128) NOT NULL CHECK (tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
  submission_id varchar(128) NOT NULL CHECK (submission_id IS NULL OR length(submission_id) BETWEEN 1 AND 128),
  observed_invite text,
  campaign_id varchar(128) CHECK (campaign_id IS NULL OR length(campaign_id) BETWEEN 1 AND 128),
  self_report jsonb,
  evidence_quality text NOT NULL,
  observed_at timestamptz NOT NULL
);

CREATE TABLE access_request (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  tenant_id varchar(128) NOT NULL CHECK (tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
  subject_id varchar(128) NOT NULL CHECK (subject_id IS NULL OR length(subject_id) BETWEEN 1 AND 128),
  resource_id varchar(128) NOT NULL CHECK (resource_id IS NULL OR length(resource_id) BETWEEN 1 AND 128),
  kind text NOT NULL,
  decision_reason text,
  state text NOT NULL
);

CREATE TABLE access_grant (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  tenant_id varchar(128) NOT NULL CHECK (tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
  subject_id varchar(128) NOT NULL CHECK (subject_id IS NULL OR length(subject_id) BETWEEN 1 AND 128),
  resource_id varchar(128) NOT NULL CHECK (resource_id IS NULL OR length(resource_id) BETWEEN 1 AND 128),
  request_id varchar(128) CHECK (request_id IS NULL OR length(request_id) BETWEEN 1 AND 128),
  expires_at timestamptz,
  state text NOT NULL
);

CREATE TABLE membership_observation (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  tenant_id varchar(128) NOT NULL CHECK (tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
  resource_id varchar(128) NOT NULL CHECK (resource_id IS NULL OR length(resource_id) BETWEEN 1 AND 128),
  subject_id varchar(128) NOT NULL CHECK (subject_id IS NULL OR length(subject_id) BETWEEN 1 AND 128),
  binding_epoch bigint NOT NULL,
  provider_event_id text,
  observed_at timestamptz NOT NULL,
  coverage text NOT NULL,
  state text NOT NULL
);

CREATE TABLE rule_version (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  tenant_id varchar(128) NOT NULL CHECK (tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
  resource_id varchar(128) NOT NULL CHECK (resource_id IS NULL OR length(resource_id) BETWEEN 1 AND 128),
  rule_id varchar(128) NOT NULL CHECK (rule_id IS NULL OR length(rule_id) BETWEEN 1 AND 128),
  spec jsonb NOT NULL,
  compiled_digest text NOT NULL,
  state text NOT NULL
);

CREATE TABLE moderation_restriction (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  tenant_id varchar(128) NOT NULL CHECK (tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
  subject_id varchar(128) NOT NULL CHECK (subject_id IS NULL OR length(subject_id) BETWEEN 1 AND 128),
  resource_id varchar(128) NOT NULL CHECK (resource_id IS NULL OR length(resource_id) BETWEEN 1 AND 128),
  rule_version_id varchar(128) CHECK (rule_version_id IS NULL OR length(rule_version_id) BETWEEN 1 AND 128),
  reason_class text NOT NULL,
  dimensions jsonb NOT NULL,
  expires_at timestamptz,
  state text NOT NULL
);

CREATE TABLE ticket (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  tenant_id varchar(128) NOT NULL CHECK (tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
  subject_id varchar(128) NOT NULL CHECK (subject_id IS NULL OR length(subject_id) BETWEEN 1 AND 128),
  resource_id varchar(128) NOT NULL CHECK (resource_id IS NULL OR length(resource_id) BETWEEN 1 AND 128),
  assignee_id varchar(128) CHECK (assignee_id IS NULL OR length(assignee_id) BETWEEN 1 AND 128),
  related_restriction_id varchar(128) CHECK (related_restriction_id IS NULL OR length(related_restriction_id) BETWEEN 1 AND 128),
  state text NOT NULL
);

CREATE TABLE ticket_message (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  tenant_id varchar(128) NOT NULL CHECK (tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
  ticket_id varchar(128) NOT NULL CHECK (ticket_id IS NULL OR length(ticket_id) BETWEEN 1 AND 128),
  author_id varchar(128) NOT NULL CHECK (author_id IS NULL OR length(author_id) BETWEEN 1 AND 128),
  body text,
  visibility text NOT NULL
);

CREATE TABLE profile (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  owner_identity_id varchar(128) NOT NULL CHECK (owner_identity_id IS NULL OR length(owner_identity_id) BETWEEN 1 AND 128),
  fields jsonb,
  visibility jsonb NOT NULL,
  notice_version text NOT NULL,
  state text NOT NULL
);

CREATE TABLE handle_reservation (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  normalized_handle text NOT NULL,
  namespace_version bigint NOT NULL,
  owner_identity_id varchar(128) CHECK (owner_identity_id IS NULL OR length(owner_identity_id) BETWEEN 1 AND 128),
  profile_id varchar(128) CHECK (profile_id IS NULL OR length(profile_id) BETWEEN 1 AND 128),
  generation bigint NOT NULL,
  cooldown_until timestamptz,
  review_state text NOT NULL,
  state text NOT NULL
);

CREATE TABLE inbox (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  tenant_id varchar(128) CHECK (tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
  binding_id varchar(128) NOT NULL CHECK (binding_id IS NULL OR length(binding_id) BETWEEN 1 AND 128),
  provider_event_id text NOT NULL,
  binding_epoch bigint NOT NULL,
  payload jsonb,
  state text NOT NULL
);

CREATE TABLE idempotency_record (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  tenant_id varchar(128) CHECK (tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
  actor_id varchar(128) NOT NULL CHECK (actor_id IS NULL OR length(actor_id) BETWEEN 1 AND 128),
  command_id text NOT NULL,
  target_key text NOT NULL,
  client_key text NOT NULL,
  payload_digest text NOT NULL,
  result jsonb,
  expires_at timestamptz NOT NULL,
  state text NOT NULL
);

CREATE TABLE operation (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  tenant_id varchar(128) NOT NULL CHECK (tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
  resource_id varchar(128) NOT NULL CHECK (resource_id IS NULL OR length(resource_id) BETWEEN 1 AND 128),
  actor_id varchar(128) NOT NULL CHECK (actor_id IS NULL OR length(actor_id) BETWEEN 1 AND 128),
  intent_id varchar(128) NOT NULL CHECK (intent_id IS NULL OR length(intent_id) BETWEEN 1 AND 128),
  command_id text NOT NULL,
  decision_version bigint NOT NULL,
  binding_epoch bigint NOT NULL,
  proof_id varchar(128) CHECK (proof_id IS NULL OR length(proof_id) BETWEEN 1 AND 128),
  cause_root_id varchar(128) CHECK (cause_root_id IS NULL OR length(cause_root_id) BETWEEN 1 AND 128),
  deadline timestamptz,
  reason_code text,
  state text NOT NULL
);

CREATE TABLE outbox (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  tenant_id varchar(128) NOT NULL CHECK (tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
  operation_id varchar(128) NOT NULL CHECK (operation_id IS NULL OR length(operation_id) BETWEEN 1 AND 128),
  effect_kind text NOT NULL,
  effect_payload jsonb NOT NULL,
  effect_key text NOT NULL,
  lease_owner text,
  lease_until timestamptz,
  fencing_token bigint NOT NULL,
  state text NOT NULL
);

CREATE TABLE operation_attempt (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  tenant_id varchar(128) NOT NULL CHECK (tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
  operation_id varchar(128) NOT NULL CHECK (operation_id IS NULL OR length(operation_id) BETWEEN 1 AND 128),
  attempt_number bigint NOT NULL,
  fencing_token bigint NOT NULL,
  started_at timestamptz NOT NULL,
  finished_at timestamptz,
  provider_result_class text,
  state text NOT NULL
);

CREATE TABLE causal_root (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  tenant_id varchar(128) NOT NULL CHECK (tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
  provenance text NOT NULL,
  depth_limit bigint NOT NULL,
  intent_limit bigint NOT NULL,
  intents_reserved bigint NOT NULL,
  state text NOT NULL
);

CREATE TABLE rule_evaluation (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  tenant_id varchar(128) NOT NULL CHECK (tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
  root_id varchar(128) NOT NULL CHECK (root_id IS NULL OR length(root_id) BETWEEN 1 AND 128),
  rule_version_id varchar(128) NOT NULL CHECK (rule_version_id IS NULL OR length(rule_version_id) BETWEEN 1 AND 128),
  parent_evaluation_id varchar(128) CHECK (parent_evaluation_id IS NULL OR length(parent_evaluation_id) BETWEEN 1 AND 128),
  depth bigint NOT NULL,
  cost_units bigint NOT NULL,
  plan jsonb,
  state text NOT NULL
);

CREATE TABLE audit_event (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  tenant_id varchar(128) CHECK (tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
  actor_id varchar(128) CHECK (actor_id IS NULL OR length(actor_id) BETWEEN 1 AND 128),
  event_type text NOT NULL,
  aggregate_id varchar(128) NOT NULL CHECK (aggregate_id IS NULL OR length(aggregate_id) BETWEEN 1 AND 128),
  aggregate_version bigint NOT NULL,
  correlation_id varchar(128) NOT NULL CHECK (correlation_id IS NULL OR length(correlation_id) BETWEEN 1 AND 128),
  safe_metadata jsonb NOT NULL
);

CREATE TABLE privacy_watermark (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  tenant_id varchar(128) CHECK (tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
  target_kind text NOT NULL,
  target_id varchar(128) NOT NULL CHECK (target_id IS NULL OR length(target_id) BETWEEN 1 AND 128),
  action text NOT NULL,
  target_version bigint NOT NULL,
  effective_at timestamptz NOT NULL,
  state text NOT NULL
);

CREATE TABLE retention_policy (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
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
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  tenant_id varchar(128) NOT NULL CHECK (tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
  subject_id varchar(128) NOT NULL CHECK (subject_id IS NULL OR length(subject_id) BETWEEN 1 AND 128),
  requested_scope jsonb NOT NULL,
  artifact_ref text,
  expires_at timestamptz,
  state text NOT NULL
);

CREATE TABLE plan (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  tenant_id varchar(128) NOT NULL CHECK (tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
  plan_code text NOT NULL,
  policy_revision bigint NOT NULL,
  effective_at timestamptz NOT NULL,
  state text NOT NULL
);

CREATE TABLE entitlement_grant (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  tenant_id varchar(128) NOT NULL CHECK (tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
  plan_id varchar(128) NOT NULL CHECK (plan_id IS NULL OR length(plan_id) BETWEEN 1 AND 128),
  feature text NOT NULL,
  resource_id varchar(128) CHECK (resource_id IS NULL OR length(resource_id) BETWEEN 1 AND 128),
  limit_value bigint,
  issuer_subject_id varchar(128) NOT NULL CHECK (issuer_subject_id IS NULL OR length(issuer_subject_id) BETWEEN 1 AND 128),
  source_kind text NOT NULL,
  expires_at timestamptz,
  state text NOT NULL
);

CREATE TABLE entitlement (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  tenant_id varchar(128) NOT NULL CHECK (tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
  plan_id varchar(128) NOT NULL CHECK (plan_id IS NULL OR length(plan_id) BETWEEN 1 AND 128),
  grant_id varchar(128) CHECK (grant_id IS NULL OR length(grant_id) BETWEEN 1 AND 128),
  feature text NOT NULL,
  limit_value bigint,
  effective_at timestamptz NOT NULL,
  state text NOT NULL
);

CREATE TABLE quota_counter (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  tenant_id varchar(128) NOT NULL CHECK (tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
  feature text NOT NULL,
  window_start timestamptz NOT NULL,
  window_end timestamptz NOT NULL,
  used bigint NOT NULL,
  reserved bigint NOT NULL
);

CREATE TABLE command_registration (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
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
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  tenant_id varchar(128) CHECK (tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
  event_type text NOT NULL,
  contract_version bigint NOT NULL,
  aggregate_id varchar(128) NOT NULL CHECK (aggregate_id IS NULL OR length(aggregate_id) BETWEEN 1 AND 128),
  aggregate_version bigint NOT NULL,
  cause_id varchar(128) CHECK (cause_id IS NULL OR length(cause_id) BETWEEN 1 AND 128),
  root_id varchar(128) CHECK (root_id IS NULL OR length(root_id) BETWEEN 1 AND 128),
  payload jsonb NOT NULL
);

CREATE TABLE read_projection (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version > 0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  tenant_id varchar(128) NOT NULL CHECK (tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
  projection_kind text NOT NULL,
  source_id varchar(128) NOT NULL CHECK (source_id IS NULL OR length(source_id) BETWEEN 1 AND 128),
  source_version bigint NOT NULL,
  privacy_epoch bigint NOT NULL,
  data jsonb NOT NULL,
  state text NOT NULL
);
```

## Integrity and ownership boundaries

The field dictionary is the authoritative physical field inventory. IDs supplied by clients are selectors. Storage derives tenant, actor and audience from verified context, checks visibility before returning NOT_FOUND or VERSION_CONFLICT, and scopes every query, queue scan, export and projection. Global identity/handle tables are accessible only through Identity ports. Ownership never follows from a supplied owner UID. A separate OP identity/JIT case grants only its approved purpose and scope.

Candidate state columns are constrained by STATE_TRANSITIONS.csv in the aggregate storage port. All updates use expected version and trusted tenant in a compare-and-swap predicate. All columns intentionally lack implicit defaults so initialization specifies validated values. Positive version/epoch/generation and nonnegative budget/counter checks are mandatory. Quota window_end must exceed window_start. Proof/challenge/JIT expiry must exceed creation. JSONB is not an unconstrained extension point: unknown fields and unsupported versions fail the canonical family schema. Secret material stays in custody; secret_ref is an opaque protected locator.

Each tenant-owned table has UNIQUE(tenant_id,id). Child references require composite FOREIGN KEY(tenant_id,parent_id) to the corresponding parent. This applies to resources/community, binding resources, membership/forms/submissions, requests/grants, restrictions/rules, tickets/messages, operation/outbox/attempt and evaluation/root. ON DELETE RESTRICT is default. Polymorphic audit/source references are checked in the typed owner port. Global identity references use explicit foreign keys and never bypass tenant authorization. These FK additions are part of the candidate migration, not inferred cross-tenant joins.

```sql
CREATE UNIQUE INDEX active_bot_unique ON bot_binding(provider_bot_id) WHERE state='ACTIVE';
CREATE UNIQUE INDEX subject_unique ON tenant_subject(tenant_id,identity_id);
CREATE UNIQUE INDEX provider_unique ON provider_binding(provider,audience,provider_subject) WHERE state='ACTIVE';
CREATE UNIQUE INDEX member_unique ON community_membership(tenant_id,community_id,subject_id);
CREATE UNIQUE INDEX binding_resource_unique ON binding_resource(tenant_id,binding_id,resource_id);
CREATE UNIQUE INDEX profile_owner_unique ON profile(owner_identity_id) WHERE state<>'DELETED';
CREATE UNIQUE INDEX handle_key_unique ON handle_reservation(normalized_handle);
CREATE UNIQUE INDEX registry_unique ON command_registration(command_name,contract_version);
CREATE UNIQUE INDEX inbox_unique ON inbox(binding_id,provider_event_id);
CREATE UNIQUE INDEX dedup_unique ON idempotency_record(actor_id,command_id,target_key,client_key,COALESCE(tenant_id,''));
CREATE UNIQUE INDEX effect_unique ON outbox(tenant_id,effect_key);
CREATE UNIQUE INDEX attempt_unique ON operation_attempt(operation_id,attempt_number);
CREATE UNIQUE INDEX quota_unique ON quota_counter(tenant_id,feature,window_start);
CREATE INDEX pending_operations ON operation(tenant_id,state,deadline,id);
CREATE INDEX lease_candidates ON outbox(state,lease_until,id);
CREATE INDEX observation_latest ON membership_observation(tenant_id,resource_id,subject_id,observed_at DESC,id);
CREATE INDEX ticket_queue ON ticket(tenant_id,state,assignee_id,updated_at,id);
CREATE INDEX audit_scope ON audit_event(tenant_id,created_at,id);
CREATE INDEX privacy_replay ON privacy_watermark(effective_at,id);
CREATE INDEX projection_scope ON read_projection(tenant_id,projection_kind,source_id);
```

Handle uniqueness is global in one primary-region authoritative registry. namespace_version describes normalization semantics, never an alternative namespace admitting duplicate handles. During normalization migration claims pause, all keys are recomputed and collision-reviewed, then the version switches atomically. Cooldown entries retain the normalized key and cannot be claimed until expiry plus review eligibility. Availability never returns owner/profile/UID or reason for unavailability. Reissue increments generation and invalidates old references.

## Transaction sets and concurrent behavior

| Set | Atomic write set and conflict outcome |
| --- | --- |
| TX-01 Binding | tenant/resource/binding revision, exclusivity, epoch, event/audit and dedup result. Custody verification is staged before activation. Transfer pauses source before target activation. |
| TX-02 Assurance | Consume challenge, issue session/proof with epochs, event and redacted audit. Replayed challenge cannot issue a second proof. Approval/JIT have independent ownership and expiry. |
| TX-03 Onboarding | Submission CAS, immutable form/rules reference, distinct attribution touch, event and dedup result. Form completion cannot update Telegram observation. |
| TX-04 Access | Request CAS, grant change, Operation/outbox intent, event/audit and dedup result. Concurrent approve/decline on one version permit one commit; loser receives VERSION_CONFLICT. |
| TX-05 Moderation | Rule publication or restriction revision, desired effective-restriction intent, event/audit and outbox. Removing onboarding touches only its own reason. |
| TX-06 Ticket | Ticket CAS, message/assignment and event/audit/dedup. Restriction review requires a separately authorized restriction command. |
| TX-07 Profile | Profile CAS, privacy watermark, handle visibility transition, projection invalidation and event/dedup. Delete clears fields; unpublish preserves reservation. |
| TX-08 Handle | Lock normalized key, check eligibility/owner/cooldown/review, change reservation generation and profile pointer, event/audit and dedup. Two concurrent claims have one winner. |
| TX-09 Evaluation | Root quota reservation CAS, complete successful evaluation plan and allowed outbox intents. STOPPED writes diagnostics without a partial plan. Parallel branches share one root quota. |
| TX-10 Delivery | Inbox unique admission; reducer/event/outbox/applied marker commit; attempt start/fencing record before possible send. Final result commit records evidence and known outcome only. |
| TX-11 Privacy | Monotonic watermark and source correction/purge, invalidate projections/jobs/cache/export access. Restore applies watermark before reading or effects. |
| TX-12 Entitlements | Entitlement revision and read-model event; usage reserve/consume are atomic. Downgrade preserves existing data and blocks newly disallowed admissions. |

Idempotency fingerprint includes canonical payload, contract version and target. Reusing a key with another payload gives IDEMPOTENCY_CONFLICT. A replay rechecks current visibility before returning stored result. Expired dedup retention cannot authorize recreation of an old grant or effect. Telegram/custody operations cannot share the local SQL transaction; staged intent and reconciliation bridge those boundaries. UNKNOWN persists after possible send until adequate evidence. Compensation creates a new authorized Operation with its own audit.

## Projections, retention and restore

read_projection is rebuildable and never authority. Before serving, verify current tenant scope, source revision and privacy_epoch. Lists use keyset (updated_at,id), or immutable (created_at,id) for event history, bounded page size and opaque cursor binding scope/filters/snapshot. Foreign-scope cursor is rejected. Aggregates require a separate permission and small-cohort suppression under Q-13. Exports use scoped artifact references with expiry and access revocation, never public object URLs.

Every retention_class in the dictionary requires a retention_policy entry specifying purpose, trigger, approved duration and authority. Numeric durations and legal basis remain OPEN Q-13. Before real-data pilot each active class must have an approved value; lack of value is a pilot gate. Expiry clears primary content, search/projections, caches, exports and affected jobs. Backup expiry has a separate approved maximum. A legal hold, if approved, is purpose/scoped/audited and preserves restricted access while suspending physical purge.

Correction retains version provenance and original form meaning. Delete writes a minimal monotonic privacy_watermark outside the old snapshot recovery boundary, closes visibility, purges or deidentifies source content according to policy, invalidates dependent jobs/projections, then confirms completion. A tombstone contains no deleted answer, profile fields or credentials and cannot reidentify a deleted identity. Profile deletion does not remove necessary operational identity by implication. Release and unpublish have separate transitions.

Restore starts closed for reads and effects. Load current authoritative identity/session/grant/binding/privacy watermarks, apply later deletions/corrections to all source rows and derived stores, invalidate stale proof/jobs/exports, reconcile authoritative handle generations, then reopen verified scopes. Missing/unverifiable ledger keeps affected reads and processing closed. Previously possibly sent operations remain UNKNOWN until reconciliation. Replay cannot resurrect revoked membership, deleted answers or publication.

## Migration and conformance gates

Migration artifacts carry schema version, checksum, preconditions, backfill, validation, cutover and rollback boundary. Expand and validate before changing writers. Immutable form options and old normalizers retain provenance. Namespace conversion is reviewed atomically. Irreversible purge uses an approved recovery boundary. No stale backup may silently downgrade policy/credential/privacy epochs.

Future checks cover composite tenant FK violation, stale version, concurrent handle claim, normalization migration collision, shared quota race, inbox/idempotency payload conflict, stale fencing token, restore after deletion/unpublish/revoke and missing privacy ledger. These are future data tests, NOT_RUN. This D2 candidate documents storage and its checks. Engine/topology, numerical retention, cooldown and operational budgets are PROPOSED/OPEN for owner decision and Stream 4 cross-review.

## W3 candidate alignment, snapshot 9dc96cc

The physical names are explicit aliases of the glossary: tenant_subject = TenantSubjectBinding; membership_observation = TelegramMembershipObservation; attribution_touch = one AcquisitionEvidence touch; ticket = SupportTicket; resource = Resource, with kind distinguishing TelegramResource, app section and forum navigation. These aliases do not create additional domain entities. created_at is local durable admission time, updated_at is last committed revision time, observed_at is external observation time. An event's provider occurrence time remains in its typed payload when supplied and is never substituted for local admission.

The primary-resource choice Q-01 is PROPOSED. community.primary_resource_id references its primary resource and entry_policy_id/revision pins the exact entry-policy interpretation. resource.community_id must point back to the same Community. Creation uses deferred composite foreign keys so Community and its initial resource commit together. The typed storage transaction checks both directions before commit. Additional resources require separate grants and never inherit membership/form automatically. Entry policy revision is positive and a policy change increments Community version.

Candidate Q-13 values map to retention_policy entries as follows: onboarding draft 604800 seconds from last activity; attribution response 7776000 seconds after exit or replacement; redacted diagnostics 1209600 seconds after creation; closed ticket/restriction 7776000 seconds after appeal expiry; backup 2592000 seconds rolling. These are PROPOSED values, not legal clearance. Policy state stays PROPOSED until approved. Missing trigger evidence does not silently start a different clock.

P-R1-01 proposes challenge 300 seconds, proof 120 seconds, approval 900 seconds and JIT maximum 1800 seconds. The issuing transaction writes expires_at explicitly and preserves actor/scope/audience/action/intent binding. P-R1-02 proposes lowercase ASCII handle with pattern ^[a-z][a-z0-9_]{2,23}$ and cooldown 2592000 seconds. Identity normalizes before registry lookup and still applies reserved-name and review rules. P-R1-04 values populate the versioned evaluator profile; causal_root depth_limit=4 and intent_limit=8 are proposed root limits. intents_reserved counts reserved action intents across all parallel branches. A successful plan reserves its whole action count atomically against intent_limit; event delivery does not increment this counter.

D2-D02 uses plan as a versioned tenant aggregate. plan_code FREE and policy_revision identify the candidate profile; switching plan records a new plan revision and event. entitlement_grant records feature, optional resource scope, issuing subject, source_kind MANUAL or PLAN and optional expiry. The effective entitlement row carries plan_id and optional grant_id as provenance. Grant creation checks issuer capability, tenant and current plan revision. Revocation/expiry rebuild effective rows without deleting retained user data. The PROPOSED FREE profile limits one primary resource and ten simultaneously published rules; quota_counter reserves admissions atomically. A downgrade blocks growth beyond the new limit while retaining read/support/export and safe correction. Reopening requires fresh authorization and does not replay old actions.

```sql
CREATE UNIQUE INDEX active_plan_per_tenant ON plan(tenant_id) WHERE state='ACTIVE';
CREATE UNIQUE INDEX effective_entitlement ON entitlement(tenant_id,feature);
CREATE INDEX grant_scope ON entitlement_grant(tenant_id,feature,resource_id,state,expires_at);
ALTER TABLE community ADD CONSTRAINT entry_revision_positive CHECK (entry_policy_revision > 0);
ALTER TABLE causal_root ADD CONSTRAINT intent_quota_valid CHECK (intent_limit >= 0 AND intents_reserved >= 0 AND intents_reserved <= intent_limit);
```

Plan and EntitlementGrant ownership is MOD-01. Foreign keys for plan_id/grant_id follow the same composite tenant rule. Community-primary and Resource-community references are DEFERRABLE INITIALLY DEFERRED; reference migrations create the supporting UNIQUE(tenant_id,id) keys before installing them.


## Supplement integration, c82c630

```sql
CREATE TABLE interest_definition (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version>0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  tenant_id varchar(128) NOT NULL CHECK (tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
  community_id varchar(128) NOT NULL CHECK (community_id IS NULL OR length(community_id) BETWEEN 1 AND 128),
  label text NOT NULL,
  state text NOT NULL
);

CREATE TABLE community_preferences (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version>0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  tenant_id varchar(128) NOT NULL CHECK (tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
  community_id varchar(128) NOT NULL CHECK (community_id IS NULL OR length(community_id) BETWEEN 1 AND 128),
  subject_id varchar(128) NOT NULL CHECK (subject_id IS NULL OR length(subject_id) BETWEEN 1 AND 128),
  interest_ids jsonb NOT NULL
);

CREATE TABLE owner_transfer (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version>0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  tenant_id varchar(128) NOT NULL CHECK (tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
  source_owner_id varchar(128) NOT NULL CHECK (source_owner_id IS NULL OR length(source_owner_id) BETWEEN 1 AND 128),
  target_subject_id varchar(128) NOT NULL CHECK (target_subject_id IS NULL OR length(target_subject_id) BETWEEN 1 AND 128),
  source_ownership_epoch bigint NOT NULL,
  intent_id varchar(128) NOT NULL CHECK (intent_id IS NULL OR length(intent_id) BETWEEN 1 AND 128),
  approval_id varchar(128) NOT NULL CHECK (approval_id IS NULL OR length(approval_id) BETWEEN 1 AND 128),
  expires_at timestamptz NOT NULL,
  accepted_at timestamptz,
  state text NOT NULL
);

CREATE TABLE correction_job (
  id varchar(128) NOT NULL PRIMARY KEY CHECK (id IS NULL OR length(id) BETWEEN 1 AND 128),
  version bigint NOT NULL CHECK (version>0),
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  tenant_id varchar(128) NOT NULL CHECK (tenant_id IS NULL OR length(tenant_id) BETWEEN 1 AND 128),
  subject_id varchar(128) NOT NULL CHECK (subject_id IS NULL OR length(subject_id) BETWEEN 1 AND 128),
  target_kind text NOT NULL,
  target_id varchar(128) NOT NULL CHECK (target_id IS NULL OR length(target_id) BETWEEN 1 AND 128),
  watermark_id varchar(128) NOT NULL CHECK (watermark_id IS NULL OR length(watermark_id) BETWEEN 1 AND 128),
  source_applied bigint NOT NULL,
  projections_applied bigint NOT NULL,
  jobs_applied bigint NOT NULL,
  cache_applied bigint NOT NULL,
  state text NOT NULL
);
ALTER TABLE tenant ADD COLUMN owner_subject_id varchar(128) NOT NULL CHECK (length(owner_subject_id) BETWEEN 1 AND 128);
ALTER TABLE tenant ADD COLUMN ownership_epoch bigint NOT NULL CHECK (ownership_epoch>0);
CREATE UNIQUE INDEX preferences_unique ON community_preferences(tenant_id,community_id,subject_id);
CREATE UNIQUE INDEX pending_owner_transfer ON owner_transfer(tenant_id) WHERE state='PENDING_ACCEPTANCE';
CREATE INDEX correction_owner ON correction_job(tenant_id,subject_id,state,id);
```

All supplement tables inherit expected-version CAS, common UTC fields and composite tenant foreign keys. interest_ids is a unique array of opaque IDs, at most 100 PROPOSED, each resolving an ACTIVE interest_definition in the same Community. Empty preferences read is a derived version-1 empty result. First update with expected_version=1 atomically inserts version 2 under the unique preferences key, so two first writes conflict deterministically. Interests change presentation only and never grant access.

TX-13 Preferences atomically validates active definitions, CAS updates the preference row, writes event/audit and idempotency result. A removed definition remains historically interpretable; subsequent display hides inactive recommendations without reinterpreting the saved ID. Retention follows local membership purpose and privacy watermarks.

TX-14 Owner transfer stages an immutable target and source owner epoch after fresh assurance and independent approval. Acceptance checks addressed recipient, fresh acceptance-intent proof, approval expiry, source ownership epoch and tenant. One transaction CASes PENDING_ACCEPTANCE to COMPLETED, sets tenant.owner_subject_id, increments ownership_epoch, invalidates grants derived from former ownership and pending dependent invitations, and writes audit/event/idempotency. Independent grants retain their own authority. Expired/cancelled transfer cannot be accepted; repeat returns the permitted same result. Binding transfer and external Telegram state remain independent. tenant owner reference is nullable only during legacy migration before validation, never in active validated schema.

TX-15 Correction completion updates correction_job and privacy_watermark after each required store reports its applied version. CONFIRMED requires source_applied, projections_applied, jobs_applied and cache_applied all at least the required watermark revision, verified from durable exact-scope acknowledgments. A correction read exposes these flags and safe target metadata, never removed answer content. Failed or unavailable components preserve pending state and closed affected reads. Restore applies marker before delivery. These booleans are progress observations, not permission grants.

Ticket resolve/review adds a versioned safe resolution record to its owned audit/event stream and changes ticket state in TX-06. Notification intent enters outbox only after durable resolution. An appeal review does not silently change restrictions. Lists of grants/operations and form versions are scoped snapshot reads over existing records; they require no additional authority tables.


## Normative closure, S4 cebb159 / S1 937782b

```sql
ALTER TABLE step_up_proof ADD COLUMN actor_id varchar(128) NOT NULL;
ALTER TABLE step_up_proof ADD COLUMN membership_epoch bigint NOT NULL;
ALTER TABLE step_up_proof ADD COLUMN session_epoch bigint NOT NULL;
ALTER TABLE step_up_proof ADD COLUMN binding_epoch bigint NOT NULL;
ALTER TABLE step_up_proof ADD COLUMN target_command text NOT NULL;
ALTER TABLE step_up_proof ADD COLUMN target_scope jsonb NOT NULL;
ALTER TABLE step_up_proof ADD COLUMN target_version bigint NOT NULL;
ALTER TABLE step_up_proof ADD COLUMN intent_digest text NOT NULL;
ALTER TABLE step_up_proof ADD COLUMN operation_id varchar(128);
ALTER TABLE step_up_proof ADD COLUMN issued_at timestamptz NOT NULL;
ALTER TABLE step_up_proof ADD COLUMN revoked_at timestamptz;
ALTER TABLE profile ADD COLUMN privacy_epoch bigint NOT NULL;
ALTER TABLE profile ADD COLUMN deletion_requested_at timestamptz;
ALTER TABLE profile ADD COLUMN deletion_completed_at timestamptz;
ALTER TABLE profile ADD COLUMN published_fields jsonb NOT NULL;
CREATE TABLE factor_registration (
  id varchar(128) NOT NULL PRIMARY KEY,
  version bigint NOT NULL,
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  subject_id varchar(128) NOT NULL,
  provider_ref text NOT NULL,
  credential_ref text NOT NULL,
  assurance text NOT NULL,
  enrolled_at timestamptz NOT NULL,
  revoked_at timestamptz,
  state text NOT NULL
);
CREATE TABLE recovery_case (
  id varchar(128) NOT NULL PRIMARY KEY,
  version bigint NOT NULL,
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  subject_id varchar(128) NOT NULL,
  case_reference varchar(128) NOT NULL,
  provider_proof_ref text NOT NULL,
  reviewer_ids jsonb NOT NULL,
  decision_reason text,
  state text NOT NULL
);
CREATE TABLE browser_flow (
  id varchar(128) NOT NULL PRIMARY KEY,
  version bigint NOT NULL,
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  subject_id varchar(128) NOT NULL,
  session_id varchar(128) NOT NULL,
  challenge_id varchar(128) NOT NULL,
  audience text NOT NULL,
  intent_id varchar(128) NOT NULL,
  state_digest text NOT NULL,
  completion_ref text,
  expires_at timestamptz NOT NULL,
  state text NOT NULL
);
CREATE TABLE profile_deletion_job (
  id varchar(128) NOT NULL PRIMARY KEY,
  version bigint NOT NULL,
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL,
  subject_id varchar(128) NOT NULL,
  profile_id varchar(128) NOT NULL,
  watermark_id varchar(128) NOT NULL,
  source_applied bigint NOT NULL,
  projections_applied bigint NOT NULL,
  jobs_applied bigint NOT NULL,
  cache_applied bigint NOT NULL,
  deadline timestamptz NOT NULL,
  state text NOT NULL
);
CREATE UNIQUE INDEX proof_one_operation ON step_up_proof(operation_id) WHERE operation_id IS NOT NULL;
CREATE UNIQUE INDEX challenge_one_proof ON step_up_proof(challenge_id);
```

StepUpProof stores explicit session_epoch, membership_epoch and binding_epoch. Its former generic epoch is a legacy compatibility field and cannot replace those checks. actor_id, audience, target_command, target_scope, target_version and intent_digest are authoritative server bindings. Admission atomically binds an ACTIVE proof to exactly one operation_id under row lock/CAS. Another operation cannot consume it; replay of the same intent rechecks visibility. Worker verifies all bindings, current epochs, expiry/revoke, approval/JIT and operation identity. A new proof never permits resend of an UNKNOWN operation.

Profile visibility is exactly {audience: PRIVATE or EXPLICIT_CONTEXT, context_ids: unique opaque IDs, maximum 32}. PRIVATE requires empty contexts; publishing requires EXPLICIT_CONTEXT and 1–32 authorized contexts. PUBLIC/TENANT values are rejected. published_fields is a unique subset of display_name,bio,handle. privacy_epoch increments for withdrawal, delete, audience narrowing or release. Its authoritative value gates every lookup and projection.

Delete admission CASes profile to DELETION_PENDING, sets deletion_requested_at and privacy_epoch, creates profile_deletion_job plus watermark and handle release intent atomically. DELETION_PENDING immediately denies all field/lookup delivery, including queued publication. DISABLED remains the separate administrative deny state. The worker writes applied source/projection/job/cache watermark revisions; only after each reaches the deletion watermark does it set DELETED and deletion_completed_at. Failure retains DELETION_PENDING and closed visibility. Job deadline is PROPOSED 24h. Lifecycle reads expose safe progress, not deleted content.

factor_registration, recovery_case and browser_flow preserve lifecycle evidence without MFA secrets. Factor revoke updates epoch and invalidates dependent proofs/sessions. Recovery approval only permits reenrollment after independent reviewer policy; no restored privileged action. Browser state is stored as digest, single-use and bound to subject/session/challenge/audience/intent. Completion records trusted adapter reference, leaves challenge ISSUED, and only establish consumes it to issue proof.

Unified retention candidate is S1 937782b: draft 7d from activity; attribution 90d after exit or replacement; diagnostics 14d from creation; closed tickets/restrictions 90d after appeal expiry; backup rolling 30d; Operation/attempt 30d after closure; security audit 90d after completion; profile cleanup <=24h after request; deletion/revocation ledger at least backup horizon plus 7d (37d in this candidate), minimal content only. All remain PROPOSED under Q-13 and require purpose/legal review. Earlier generic OPEN language describes approval status; these concrete limits are the unified candidate. S4 cebb159 and S1 P-R1-01 now agree on challenge/proof 300s/120s. Schema expiry remains explicit server UTC. Idempotency retention candidate is 7d. Neither TTL nor retention is represented as owner-approved.

### Final deletion state projection

Stored Profile.state DELETION_PENDING is the ST-033 cleanup phase and denies all publication immediately; cleanup completion alone sets DELETED. S4 DISABLED at admission is mapped to the visibility projection profile_state=DISABLED while the cleanup result state remains DELETION_PENDING. This projection does not replace the stored lifecycle or assert completed deletion. All cache/lookup paths enforce the pending state's authoritative deny before consulting published fields. No automatic transition can restore publication.

## Internal field writers and link derivation

[INTERNAL_PROTOCOLS.json](INTERNAL_PROTOCOLS.json) is the canonical internal procedure catalog for the 91 server writers and 43 server-link derivations from S5 FIELD_SEMANTIC_JOINS. Each of 134 field rows resolves an exact assignment and entity-schema property through a stable IP identifier. These are trusted internal storage procedures behind Registry handlers or ingress/reconciliation workers. They are not new public mutation endpoints. No procedure accepts an authoritative field from an unverified client selector.

| Procedure group | Additional exact ordering and invariant |
| --- | --- |
| IP-community/resource/binding-resource.write.v1 | Resolve Community and policy in one tenant; validate Resource type from provider; establish deferred reciprocal Community/primary Resource references; lock both before commit. Rights snapshot is replaced only by a successful fresh trusted bot-rights query. Failed query preserves dated old evidence and marks current readiness unknown. |
| IP-provider-binding/tenant-subject.write.v1 | Verify cryptographic Telegram assertion with selected bot audience before Identity resolution. Q-12 linking requires separately established proof; absent linking permission creates a local permitted identity, never a heuristic merge. Verified provider key uniqueness is checked before insert. |
| IP-team-invitation/approval/operator-case.write.v1 | Issuer cannot delegate beyond active parent scope. Invitation acceptance must match addressed verified subject and token digest under lock; consume once. Approval author is session actor and must differ from initiator where independence is required. OP actor must come from separate OP auth context with current case/JIT. |
| IP-community-membership/form-version/attribution-touch.write.v1 | New membership episode increments generation under one unique tenant/community/subject key. Form schema and notice freeze at attempt creation. Each attribution component retains its own provenance; missing observed invite remains NULL, self-report cannot overwrite provider evidence. |
| IP-membership-observation/inbox.write.v1 | Dedup exact binding/update identity first. Resolve chat and provider subject through the active binding, then record provider event time separately from receive/commit. Unsupported update version is quarantined. A stale epoch cannot become a new current observation. No event or query response means UNKNOWN, never inferred ABSENT. |
| IP-operation/idempotency-record.write.v1 | Canonicalize immutable semantic input, then atomically store fingerprint, decision version, intent and outbox with authorized response. Bind required proof to this Operation in the same commit. Deadline is checked before enqueue and effect; NULL deadline is allowed only by explicit contract. |
| IP-outbox/operation-attempt.write.v1 | Lease acquisition CAS checks due state and expiry, increments fence and writes lease owner/time. Persist attempt_number and started_at before possible provider send. A lost lease worker cannot commit results with old fence. finished_at/class are written only after response evidence; ambiguous send remains UNKNOWN. |
| IP-causal-root.write.v1 | A trusted independent ingress allocates root limits from fixed evaluator profile. Descendant inherits root. Reserve complete plan action count with conditional update intents_reserved+N<=intent_limit. Parallel conflict retries reservation under same root without resetting quotas. Failed reservation emits no plan. |
| IP-audit-event/event-record.write.v1 | Producer supplies registered event class from actual committed transition. Aggregate version equals resulting source version. Audit projection allowlists fields and strips secret/body content before append. Consumer replay uses event ID uniqueness and monotonic source revision. |
| IP-privacy-watermark/correction-job/profile-deletion-job.write.v1 | Admission records monotonic target revision and closes visibility. Store acknowledgment fields advance only from trusted subsystem confirmation and never decrease. CONFIRMED/DELETED requires all required acknowledgments at least target watermark; mere job execution or timeout is insufficient. |
| IP-export-job/read-projection.write.v1 | Recheck current visibility and privacy epoch after reading source and before publishing artifact/projection. Object locator comes only from protected writer. A watermark race discards the staged artifact or keeps projection stale. Expiry revokes locator access and cleanup never reopens it. |
| IP-plan/entitlement-grant/quota-counter.write.v1 | Lock current Plan and issuing authority before calculating entitlement. Resource grant must match tenant. Reserve usage before admission; consume reservation on commit, release on proven abort. Downgrade preserves records and rejects new excess admissions; replay never increments usage twice. |
| IP-command-registration.write.v1 | Parse trusted static descriptor, validate closed schema and digest, reject duplicate (name,version) before activation. Registry construction is all-or-nothing, unknown handler or incompatible version prevents active publication. Runtime client input cannot register a descriptor. |
| IP-browser-flow.write.v1 | Audience comes from initiating session. Generate random one-use state, store only digest, verify callback session/audience/challenge/intent and trusted adapter reference before consuming state. Completion remains adapter confirmation; establish alone changes challenge and emits proof. |
| IP-retention-policy/interest-definition/tenant/ticket-message.write.v1 | Retention values require explicit purpose/approval state. Interest labels require owner catalog-config capability. Tenant owner changes only through accepted addressed transfer/bootstrap authority, increasing ownership epoch and invalidating derived rights atomically. Message author is authenticated actor; STAFF_ONLY visibility requires staff capability and cannot be selected by requester. |

Each procedure's field dictionary join carries protocol_id, schema_pointer, transition and acceptance. A field's typed storage representation is defined by the linked entity property. Procedure-specific semantic checks above and in assignments supplement type validation. Conformance cases are documentary; runtime results remain NOT_RUN.

### Entry-policy storage closure

```sql
CREATE TABLE entry_policy (
 id varchar(128) PRIMARY KEY,
 version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL,
 community_id varchar(128) NOT NULL,
 mode text NOT NULL CHECK(mode IN ('STRICT','FLEXIBLE')),
 rules_version bigint NOT NULL CHECK(rules_version>0),
 state text NOT NULL CHECK(state IN ('DRAFT','PUBLISHED','RETIRED')),
 UNIQUE(tenant_id,id)
);
```

Entry-policy initialization is part of the protected owner Community/resource configuration transaction, with no new unguarded public operation. A changed entry policy creates a new revision after assurance/capability checks, keeps submissions pinned to their recorded revision, and CAS-updates Community.entry_policy_revision. STRICT publication requires verified route prerequisites. Existing attempts retain frozen form and rules versions according to active compatibility policy; migration cannot silently relabel old answers.

### FP-01 durable privacy acknowledgment

```sql
CREATE TABLE privacy_store_ack (
 id varchar(128) PRIMARY KEY, version bigint NOT NULL CHECK(version>0),
 created_at timestamptz NOT NULL, updated_at timestamptz NOT NULL,
 tenant_id varchar(128) NOT NULL, watermark_id varchar(128) NOT NULL,
 target_kind text NOT NULL, target_id varchar(128) NOT NULL,
 subsystem text NOT NULL CHECK(subsystem IN ('SOURCE','PROJECTION','JOBS','CACHE','RESTORE')),
 store_id varchar(128) NOT NULL, store_generation bigint NOT NULL CHECK(store_generation>0),
 applied_revision bigint NOT NULL CHECK(applied_revision>0), acknowledged_at timestamptz NOT NULL
);
```

internal.privacy.store.ack.v1 accepts only an authenticated subsystem writer and a checkpoint read back from its durable commit. Resolve watermark tenant/target; verify exact subsystem/store identity and current registered store generation. CAS upsert maximum applied_revision under the unique key; identical/lower acknowledgment is an idempotent no-op. A generation change requires new replay/checkpoint and cannot inherit old completion. Aggregate job *_applied fields are minima across the required registered stores of that category; missing store/unknown membership/generation mismatch yields incomplete, never zero-store success. RESTORE checkpoints are required before reopened backup-derived stores serve reads or jobs. Completion requires every required checkpoint >= target_version. Store ACK admission and its event/audit are atomic. Replayed ACK cannot change target/scope. A forged ACK, hidden watermark or wrong store returns NOT_FOUND/INVALID_STATE without advancing progress. No secret/deleted content is included.

### FP-02 watermark producer closure

Correction, delete, unpublish, publication audience narrowing, field update narrowing, handle release, capability revoke, owner acceptance and binding disconnect each use the explicit caller-to-owner-transaction map in IP-privacy-watermark.write.v1. In each case source revision/epoch, watermark target revision and dependent read/job invalidation commit together; no caller can request arbitrary watermark action through its payload. Narrowing never waits for asynchronous purge to deny delivery. Unknown authority or incomplete durable ACK keeps all affected read/cache/job/restore consumers closed.

```sql
ALTER TABLE privacy_watermark ADD COLUMN required_consumers jsonb NOT NULL;
ALTER TABLE privacy_watermark ADD COLUMN manifest_digest text NOT NULL;
ALTER TABLE privacy_store_ack ADD COLUMN required_revision bigint NOT NULL CHECK(required_revision>0);
ALTER TABLE privacy_store_ack ADD COLUMN manifest_digest text NOT NULL;
```

required_consumers is a closed nonempty array of {subsystem,store_id,store_generation,projection_kind nullable}, sealed with target kind/id/revision at admission. manifest_digest is SHA256 of its canonical representation. Completion retains exact privacy_store_ack IDs for every manifest member in the typed completion event, with matched watermark, digest, required_revision and store generation. Integer minima are derived progress only and cannot authorize CONFIRMED. Newly rebuilt consumer generation invalidates old quorum and requires a new manifest revision/checkpoint. Consumer registration cannot silently shrink an active manifest.

```sql
ALTER TABLE privacy_store_ack ADD COLUMN projection_kind text;
ALTER TABLE privacy_store_ack ADD COLUMN watermark_revision bigint NOT NULL CHECK(watermark_revision>0);
ALTER TABLE privacy_store_ack ADD COLUMN target_revision bigint NOT NULL CHECK(target_revision>0);
CREATE UNIQUE INDEX privacy_ack_exact_consumer ON privacy_store_ack
(tenant_id,watermark_id,watermark_revision,target_kind,target_id,target_revision,subsystem,store_id,store_generation,COALESCE(projection_kind,''));
```

The earlier candidate UNIQUE identity is replaced by privacy_ack_exact_consumer. Empty projection_kind is forbidden; NULL means no projection, so the null-safe index preserves exact member identity. Two projection kinds sharing a store/generation require separate checkpoint records. manifest_digest is SHA256 of canonical {watermark_id,watermark_revision,tenant_id,target_kind,target_id,target_revision,required_consumers} with deterministic ordered consumer entries. Each ACK repeats exact watermark_revision and target_revision; required_revision equals target_revision. Quorum rejects any mismatch before comparing applied_revision.
