# DEV-22 Stream-8 Interface Contract (`privacy::demo::DemoApp`, `PrivacyCommand`, CLI Demo)

Authoritative handoff reference for `s9` (`crates/runtime/tests/dev22_functional.rs`), `s10` (static guards & evidence), and `ROOT` integration (`crates/runtime/src/lib.rs`).

## 1. Crate Wiring Required by ROOT on Integration

`s8` intentionally did **not** edit `crates/runtime/src/lib.rs`. On integration, `ROOT` adds:

```rust
#[cfg(target_os = "linux")]
pub mod privacy;
```

Default-feature compatibility:
- `crates/runtime/src/privacy/{register,model,store,authority,correction,export_build,export_delivery,quorum,restore}.rs` compile under default features (without `dev07-isolated-harness`).
- `crates/runtime/src/privacy/{service,isolated,demo}.rs` and `crates/runtime/src/command_dispatch/privacy.rs` are gated with:
  `#[cfg(all(feature = "dev07-isolated-harness", debug_assertions, target_os = "linux"))]`.
- `crates/runtime/src/mfa/mod.rs` adds `#[serde(default)] pub(crate) privacy: crate::privacy::model::PrivacyState,` to `MfaState`.

## 2. Registered Command & Dispatch Policy

- Command ID: `"dev22.fixture.privacy.execute.v1"` (`genezis_runtime::privacy::isolated::COMMAND`)
- Manifest / Version: `ContractManifest::V2`, version `"1"`
- Lane / Kind / Realm: `DispatchLane::Normal`, `ExecutionKind::ProtectedMutation`, `PolicyRealm::Product`
- Policy spec: `PolicySpec::privacy()`
  - `resolver`: `"dev22.fixture.session.resolve.v1"`
  - `capability`: `"dev22.fixture.privacy.demo"`
  - `assurance`: `"DEV22_SYNTHETIC_NONPRODUCTION"`
  - `ports`: `&["dev11.fixture.mfa.transaction.v1"]`
- Admission in `command_dispatch/policy.rs`:
  - `SourceKind::Session` uses `context.require_isolated_project_team()`, which admits BOTH `(SessionPurpose::BootstrapRestricted, "GLOBAL_OWNER")` (pre-tenant slots) and `(SessionPurpose::Standard, "TENANT")` (activated project owner/member slots). Strict `TENANT` vs `GLOBAL_OWNER` enforcement is performed server-side by `privacy::authority::resolve_scope`.
  - `SourceKind::OpSession` is immediately rejected at `policy::admit` with `PolicyError::WrongRealm` -> `DispatchErrorCode::Forbidden`, `CommitKnowledge::NotAttempted`, `handler_calls == 0`, `execution_entered == false`.
- Body & output limits: `65_536` bytes (both request and response wire).

## 3. Public `genezis_runtime::privacy::demo::DemoApp` API

Available under `#[cfg(all(feature = "dev07-isolated-harness", debug_assertions, target_os = "linux"))]`.

```rust
use genezis_runtime::privacy::demo::DemoApp;
use genezis_runtime::support_tickets::shared::HoursProfile;
use serde_json::Value;
use std::path::{Path, PathBuf};

type Result<T> = std::result::Result<T, &'static str>;
```

### Constructors & Helpers
- `pub async fn from_environment() -> Result<Self>`
  - Uses `HoursProfile::CurrentUtc` and resolves storage root from `DEV22_PRIVACY_STORAGE_ROOT` (if set and non-empty) or a fresh process-unique directory under `std::env::temp_dir()`.
  - Initializes `ExternalControlStore::load_or_init(&storage_root, 1)`.
- `pub async fn from_environment_with_hours(hours: HoursProfile) -> Result<Self>`
- `pub async fn from_environment_with_root(hours: HoursProfile, storage_root: PathBuf) -> Result<Self>`
- `pub fn storage_root(&self) -> &Path`
- `pub fn identities(&self) -> crate::command_dispatch::mfa::SyntheticRoster`
  - Slots: `0 = target`, `1 = reviewer_one`, `2 = reviewer_two`, `3 = invited`.

### Forwarded DEV-13..DEV-21 Routes
- `pub async fn project(&mut self, slot: usize, command: Value) -> Result<Value>`
- `pub async fn project_with_peer(&mut self, slot: usize, command: Value, peer: Option<usize>) -> Result<Value>`
- `pub async fn support_call(&self, slot: usize, command: Value) -> Result<Value>`
- `pub async fn rules(&self, slot: usize, command: Value) -> Result<Value>`
- `pub async fn automation(&self, slot: usize, command: Value) -> Result<Value>`
- `pub async fn op_seed_trust(&self, tenant_ids: Vec<String>, resource_ids: Vec<String>) -> Result<Value>`
- `pub async fn op_auth(&self, command: Value) -> Result<Value>`
- `pub async fn op_case(&self, op_slot: usize, command: Value) -> Result<Value>`
- `pub async fn op_read(&self, op_slot: usize, command: Value) -> Result<Value>`
- `pub async fn attempt_op_with_tenant_session(&self, tenant_slot: usize, command: Value) -> Result<Value>`

### DEV-22 Privacy Routes
- `pub async fn privacy_call(&self, slot: usize, command: Value) -> Result<Value>`
  - Executes any `PrivacyCommand` JSON (Section 5) under the authenticated DEV-10/DEV-13 product session for `slot` (`0..4`).
- `pub async fn privacy_download(&self, slot: usize, download_receipt_id: &str) -> Result<Value>`
  - Redeems `download_receipt_id` via `export_download_redeem` using DB UTC clock.
- `pub async fn privacy_download_at(&self, slot: usize, download_receipt_id: &str, clock_override: Option<i64>) -> Result<Value>`
  - Redeems `download_receipt_id` with optional deterministic `clock_override` (Unix seconds).
- `pub async fn privacy_op_export_attempt(&self, op_slot: usize, command: Value) -> Result<Value>`
  - Authenticates the DEV-21 OP session held in `op_slot` (`0..8`) into `OpServerContext` and dispatches `command` onto `dev22.fixture.privacy.execute.v1` through the real `Dispatcher`.
  - Always fails closed at `policy::admit`: `status == "DENIED"`, `dispatch_error == "Forbidden"`, `commit_knowledge == "NotAttempted"`, `handler_calls == 0`, `execution_entered == false`.

## 4. Standard Response Envelopes

### Success Envelope
```json
{
  "request_id": "dev22-request-...",
  "scope_id": "<tenant_id or owner_subject_id>",
  "result": {
    "receipt_id": "privacy-...",
    "version": 12,
    "counter": 0,
    "detail": { "...command-specific JSON..." }
  }
}
```

### Denial Envelope (`privacy_call`, `privacy_download`, `privacy_op_export_attempt`)
```json
{
  "status": "DENIED",
  "dispatch_error": "Forbidden | InvalidRequest | TemporarilyUnavailable",
  "commit_knowledge": "NotAttempted | Rejected",
  "handler_calls": 1,
  "execution_entered": true
}
```
Mapping from `PrivacyError` to `dispatch_error`:
- `InvalidRequest` -> `"InvalidRequest"`
- `StorageUnavailable | ControlUnavailable` -> `"TemporarilyUnavailable"`
- `Unauthenticated | Forbidden | WrongRealm | PurposeDenied | RestoreLocked | StaleGeneration | QuorumIncomplete | VersionConflict | IdempotencyConflict | Expired | NotFound | InvalidState | RetentionActive | RedactionViolation | ReceiptLimitExceeded` -> `"Forbidden"`
- OP session on privacy route (`PolicyError::WrongRealm`) -> `"Forbidden"` with `handler_calls == 0`, `execution_entered == false`.

## 5. `PrivacyCommand` JSON Reference (Closed `#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]`)

### Shared Tagged Enums
- `PrivacyScopeInput`:
  - `{"kind": "TENANT", "tenant_id": "<id>"}`
  - `{"kind": "GLOBAL_OWNER"}` (no client owner ID field; server binds `actor.subject_id`)
- `DataCategory` (`SCREAMING_SNAKE_CASE`):
  `ANSWER_SUBMISSION`, `PROFILE`, `CREDENTIAL`, `SECURITY_AUDIT`, `DRAFT`, `ATTRIBUTION`, `DIAGNOSTICS`, `TICKET_RESTRICTION`, `BACKUP`, `CLOSED_OPERATION`, `PRIVACY_LEDGER`
- `DataPurpose` (`SCREAMING_SNAKE_CASE`):
  `SUBMISSION_PROCESSING`, `OPTIONAL_PROFILE`, `AUTHENTICATION_CUSTODY`, `SECURITY_AUDITABILITY`, `FORM_DRAFT`, `ANALYTICS_ATTRIBUTION`, `SCOPED_DIAGNOSTICS`, `SUPPORT_MODERATION`, `RECOVERY_BACKUP`, `OPERATION_TRACKING`, `PRIVACY_GOVERNANCE`
- `UsageKind` (`SCREAMING_SNAKE_CASE`):
  `READ`, `EXPORT`, `CORRECT`, `DELETE`, `RESTORE`
- `ConsumerLane` (`SCREAMING_SNAKE_CASE`):
  `SOURCE`, `PROJECTION`, `JOBS`, `CACHE`, `RESTORE`
- `CorrectionActionKind` (`SCREAMING_SNAKE_CASE`):
  `CORRECT`, `DELETE`, `TENANT_PURGE`, `GLOBAL_PROFILE_DELETE`

### 5.1 Data Register & Retention (Read-Only)
1. `register_summary`: `{ "kind": "register_summary" }`
   -> `DataRegister::summary_json()` (11 categories with owner_model, purpose, retention, visibility, recipient, exportable/correctable/deletable).
2. `register_check`: `{ "kind": "register_check", "category": DataCategory, "usage": UsageKind, "scope_kind": "TENANT"|"GLOBAL_OWNER"|"OP", "purpose": DataPurpose }`
   -> `{ allowed: true, category, owner_model, purpose, default_visibility, allowed_recipient, retention_days, exportable, correctable, deletable }` (or `DENIED` with `WrongRealm`/`PurposeDenied`).
3. `register_retention_check`: `{ "kind": "register_retention_check", "category": DataCategory, "reference_ts": i64, "now_ts"?: i64, "max_restore_horizon_ts"?: i64 }`
   -> `{ category, expired, ledger_retention_valid, reference_ts, checked_at }`.

### 5.2 Synthetic Seeding & Inspection
4. `seed_submission`: `{ "kind": "seed_submission", "tenant_id": String, "owner_subject_id"?: String, "choice_id": String, "answer_text"?: String, "internal_custody_note"?: String, "retention_anchor_at"?: i64, "clock_override"?: i64 }`
   -> `{ submission_id, tenant_id, owner_subject_id, version, choice_id, state }`.
5. `seed_global_profile`: `{ "kind": "seed_global_profile", "owner_subject_id"?: String, "display_name"?: String, "bio"?: String, "clock_override"?: i64 }`
   -> `{ profile_id, owner_subject_id, version, state, privacy_epoch }`.
6. `seed_credential`: `{ "kind": "seed_credential", "subject_id"?: String, "tenant_id"?: String, "raw_secret_marker": String, "clock_override"?: i64 }`
   -> `{ credential_id, category: "CREDENTIAL", stored: true }` (never echoes `raw_secret_marker`).
7. `seed_security_audit`: `{ "kind": "seed_security_audit", "tenant_id"?: String, "subject_id"?: String, "action": String, "clock_override"?: i64 }`
   -> `{ audit_id, category: "SECURITY_AUDIT", retention_until }`.
8. `seed_unknown_effect`: `{ "kind": "seed_unknown_effect", "effect_id": String }`
   -> `{ effect_id, tracked_unknown: true }`.
9. `read_submission`: `{ "kind": "read_submission", "scope": PrivacyScopeInput, "submission_id": String, "clock_override"?: i64 }`
   -> `{ submission_id, tenant_id, version, choice_id, answer_text, state, updated_at }` (fails closed on restore lock, pending/delete watermark, tenant purge, retention expiry, or foreign scope).
10. `read_global_profile`: `{ "kind": "read_global_profile", "scope": PrivacyScopeInput, "clock_override"?: i64 }`
    -> `{ profile_id, owner_subject_id, version, display_name, bio, state, privacy_epoch }` (fails closed on `DeletionPending` / `Deleted`).
10b. `read_global_profile_deletion_status`: `{ "kind": "read_global_profile_deletion_status", "scope": PrivacyScopeInput, "correction_id"?: String }`
    -> `{ profile_id, version, state, privacy_epoch, correction_id, correction_status, watermark_id, watermark_state, remaining_consumers }` (safe owner-only status read; strictly zero `display_name`/`bio`/`context_ids`; shows `DELETION_PENDING` until exact 5-lane quorum promotes to `DELETED`).
11. `read_state_snapshot`: `{ "kind": "read_state_snapshot" }`
    -> `{ restore_barrier, store_registry, external_control_present, external_restore_generation, external_fence_token, projections_count, cache_count, pending_jobs_count, cancelled_jobs_count, unknown_effect_ids, tombstone_count, watermark_count, tenant_purged_subjects, actor_active_membership_projects }`.

### 5.3 CR-13 Correction, Deletion, Tenant Purge, Global Profile Delete
12. `correct_submission`: `{ "kind": "correct_submission", "scope": PrivacyScopeInput, "submission_id": String, "new_choice_id": String, "new_answer_text"?: String, "expected_version": u64, "reason_code"?: String, "idempotency_key": String, "clock_override"?: i64 }`
    -> `{ submission_id, version, state: "CORRECTED", correction_id }`.
13. `delete_submission`: `{ "kind": "delete_submission", "scope": PrivacyScopeInput, "submission_id": String, "expected_version": u64, "reason_code"?: String, "idempotency_key": String, "clock_override"?: i64 }`
    -> `{ submission_id, version, state: "DELETION_PENDING", correction_id }`.
14. `read_correction`: `{ "kind": "read_correction", "scope": PrivacyScopeInput, "correction_id": String, "clock_override"?: i64 }`
    -> `{ correction_id, state, version, remaining_projections }`.
15. `get_correction_watermark`: `{ "kind": "get_correction_watermark", "scope": PrivacyScopeInput, "correction_id": String }`
    -> `{ correction_id, watermark_id, status, remaining_consumers, watermark }`.
16. `purge_tenant_subject`: `{ "kind": "purge_tenant_subject", "tenant_id": String, "target_subject_id"?: String, "clock_override"?: i64 }`
    -> `{ tenant_id, subject_id, purged_submission_count, correction_id, watermark_id, global_profile_preserved }`.
17. `delete_global_profile`: `{ "kind": "delete_global_profile", "expected_version": u64, "idempotency_key": String, "clock_override"?: i64 }`
    -> `{ profile_id, version, state: "DELETION_PENDING", correction_id, watermark_id }` (wipes `display_name`/`bio`/`context_ids` immediately, persists `GlobalProfileState::DeletionPending` with sealed 5-lane `Pending` watermark; transitions atomically to `DELETED` + `Confirmed` strictly on 5-lane quorum confirmation).

### 5.4 CR-13 Export Lifecycle & Download Delivery
18. `export_request`: `{ "kind": "export_request", "scope": PrivacyScopeInput, "from_ts": i64, "to_ts": i64, "expected_version": u64, "idempotency_key": String, "clock_override"?: i64 }`
    -> `{ export_id, state: "REQUESTED", version }`.
19. `export_materialize`: `{ "kind": "export_materialize", "export_id": String, "clock_override"?: i64 }`
    -> `{ export_id, state: "READY", version, artifact_sha256, content_length, expires_at }`.
20. `export_read`: `{ "kind": "export_read", "scope": PrivacyScopeInput, "export_id": String, "clock_override"?: i64 }`
    -> `{ export_id, state, version, artifact_expires_at, failure_code, download_available }`.
21. `export_download_issue`: `{ "kind": "export_download_issue", "scope": PrivacyScopeInput, "export_id": String, "expected_version": u64, "idempotency_key": String, "clock_override"?: i64 }`
    -> `{ download_receipt_id, export_id, version: 1, state: "ISSUED", expires_at, redeem_path: "/v2/exports/download" }`.
22. `export_download_revoke`: `{ "kind": "export_download_revoke", "receipt_id": String, "clock_override"?: i64 }`
    -> `{ download_receipt_id, export_id, version, state: "REVOKED" }`.
23. `export_download_redeem`: `{ "kind": "export_download_redeem", "download_receipt_id": String, "clock_override"?: i64 }`
    -> `{ content_type: "application/zip", content_disposition, cache_control: "private, no-store", content_length, artifact_sha256, zip_magic_ok: true, manifest, data }`.
24. `export_audit_read`: `{ "kind": "export_audit_read", "scope": PrivacyScopeInput }`
    -> `{ audits: [...] }`.

### 5.5 Watermark & 5-Lane Quorum
25. `seal_watermark`: `{ "kind": "seal_watermark", "scope": PrivacyScopeInput, "target_kind": String, "target_id": String, "action": CorrectionActionKind, "target_revision": u64, "clock_override"?: i64 }`
    -> `{ watermark }`.
26. `run_consumer_lane`: `{ "kind": "run_consumer_lane", "watermark_id": String, "lane": ConsumerLane, "clock_override"?: i64 }`
    -> `{ ack }`.
27. `run_four_cleanup_consumers`: `{ "kind": "run_four_cleanup_consumers", "watermark_id": String, "clock_override"?: i64 }`
    -> `{ acks: [SOURCE, PROJECTION, JOBS, CACHE] }`.
28. `run_restore_consumer_ack`: `{ "kind": "run_restore_consumer_ack", "watermark_id": String, "clock_override"?: i64 }`
    -> `{ ack }` (5th `RESTORE` lane).
29. `record_external_ack`: `{ "kind": "record_external_ack", "ack": PrivacyStoreAck, "clock_override"?: i64 }`
    -> Quorum summary JSON (rejects forged/stale/unknown `store_id`/`store_generation`/`manifest_digest`/`applied_revision`).
30. `evaluate_quorum`: `{ "kind": "evaluate_quorum", "watermark_id": String, "require_restore_lane"?: bool /* default true */ }`
    -> `{ watermark_id, watermark_revision, target_revision, scope, manifest_digest, confirmed, present_lanes, missing_lanes, source_applied, projections_applied, jobs_applied, cache_applied, restore_applied, checkpoint_ids }`.
31. `get_watermark`: `{ "kind": "get_watermark", "watermark_id": String }`
    -> `{ watermark }`.

### 5.6 Synthetic Backup / Restore Barrier & Negative-Test Controls
32. `capture_snapshot`: `{ "kind": "capture_snapshot", "snapshot_id": String, "clock_override"?: i64 }`
    -> `{ snapshot_id, captured_at, restore_horizon_ts, snapshot_sha256, submission_count, global_profile_count }`.
33. `restore_snapshot`: `{ "kind": "restore_snapshot", "snapshot_id": String, "clock_override"?: i64 }`
    -> `{ restored: true, snapshot_id, status: "RESTORE_LOCKED", ready_acknowledged: false, restore_generation, fence_token, store_registry_revision, applied_external_watermarks, preserved_tombstones, unknown_effect_ids_preserved, required_restore_targets: [{ scope, target_kind, target_id, action, required_target_revision, required_restore_generation, required_watermark_id }] }`.
    - Fails closed (`ControlUnavailable` -> `TemporarilyUnavailable`) if external control is missing.
    - Replays unrolled external watermarks without promoting unfinished (`Pending`) deletions to terminal `Deleted`, and seals generation-bound mandatory `required_restore_targets`.
34. `attempt_restore_reopen`: `{ "kind": "attempt_restore_reopen", "watermark_id"?: String, "clock_override"?: i64 }`
    -> `{ reopened: true, status: "NORMAL", ready_acknowledged: true, restore_generation, fence_token, watermark_id, verified_target_count, verified_watermark_ids, required_restore_targets_count, quorum }`.
    - Fails closed (`StaleGeneration`, `Forbidden`, or `QuorumIncomplete` -> `Forbidden`) unless EVERY target in `required_restore_targets` has a complete 5-lane quorum matching the exact new `restore_generation` (and any optional `watermark_id` hint MUST belong to `required_restore_targets`).
35. `delete_external_control`: `{ "kind": "delete_external_control" }`
    -> `{ external_control_deleted: true }` (stashes an in-memory backup inside `PrivacyHarness` for clean test recovery).
36. `restore_external_control_backup`: `{ "kind": "restore_external_control_backup" }`
    -> `{ external_control_restored: true, current_restore_generation }`.
37. `external_revoke_grant`: `{ "kind": "external_revoke_grant", "grant_id": String }`
    -> `{ revoked_grant_id }`.
38. `external_revoke_session`: `{ "kind": "external_revoke_session", "session_id"?: String }`
    -> `{ revoked_session_id }` (defaults to caller's current `session_id`).
39. `external_revoke_subject`: `{ "kind": "external_revoke_subject", "subject_id": String }`
    -> `{ revoked_subject_id }`.
40. `external_bump_min_privacy_epoch`: `{ "kind": "external_bump_min_privacy_epoch", "scope": PrivacyScopeInput, "min_epoch": u64 }`
    -> `{ scope, min_privacy_epoch }`.

## 6. CLI Demo (`crates/runtime/examples/dev22_privacy.rs`)

- Profile-gated to `all(feature = "dev07-isolated-harness", debug_assertions, target_os = "linux")`.
- Startup stdout line: `{"status":"READY","fixture":"SYNTHETIC_NO_REAL_DATA","identities":{...}}`.
- Accepts newline-delimited JSON on stdin (max 65536 bytes/line) with `"route"`:
  - `"project"` (`slot`, `command`, optional `peer_slot`)
  - `"support"` (`slot`, `command`)
  - `"rules"` (`slot`, `command`)
  - `"automation"` (`slot`, `command`)
  - `"privacy"` (`slot`, `command`) — default route
  - `"privacy_download"` (`slot`, `download_receipt_id`, optional `clock_override`)
  - `"op_seed_trust"` (`tenant_ids`, `resource_ids`)
  - `"op_auth"` (`command`)
  - `"op_case"` (`op_slot`, `command`)
  - `"op_read"` (`op_slot`, `command`)
  - `"attempt_tenant_on_op"` (`slot`, `command`)
  - `"privacy_op_export_attempt"` (`op_slot`, `command`)
