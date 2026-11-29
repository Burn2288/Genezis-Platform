# Resource control design DDL

Documentation only; canonical complete product CREATE/constraints are09_DATA.md; exact protocol is RESOURCE_ADMISSION.md.

```sql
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
```
