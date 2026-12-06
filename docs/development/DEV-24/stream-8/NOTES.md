# DEV-24 Stream 8 Notes — Unified `privacy::demo::DemoApp` Forwarding & Journey I (Privacy / Export / Restore Integration)

Owner: `s8`  
Exclusive files:
- `crates/runtime/src/privacy/demo.rs`
- `docs/development/DEV-24/stream-8/NOTES.md`

## 1. Unified Core Journey Forwarding on `privacy::demo::DemoApp`

Forwarded the 7 remaining DEV-10..DEV-19 helpers from `op_case::demo::DemoApp` onto `privacy::demo::DemoApp` so ONE connected `privacy::demo::DemoApp` instance drives the entire DEV-24 Core journey B..I against the shared `dev24_core` TLS PostgreSQL instance:

- `pub fn local_http_access_cookie(&self, slot: usize) -> Option<String>` — passes the authenticated `dev10_identity` access cookie privately in memory to the live `--release genezis-core serve` `POST /internal/worker/admit` (`X-Worker-Session-Cookie`) without logging/echoing secrets.
- `pub async fn byob(&self, slot: usize, command: Value) -> Result<Value>` — DEV-14/15 BYOB binding & resource custody lifecycle.
- `pub async fn intake(&self, slot: usize, command: Value, bot: crate::byob::custody::FixtureBot) -> Result<Value>` — private BYOB secret intake channel.
- `pub async fn events(&self, slot: usize, command: Value) -> Result<Value>` — DEV-16 durable Event Inbox operations.
- `pub async fn effects(&self, slot: usize, command: Value) -> Result<Value>` — DEV-17 durable Effect Outbox creation/inspection.
- `pub async fn run_effect(&self, slot: usize, operation_id: &str) -> Result<Value>` — bounded outside-SQL `SyntheticExecutor` effect run.
- `pub async fn execute_automation(&self, slot: usize, reserve: Value) -> Result<Value>` — DEV-19 E1/E2 causal budget & automation execution.

All existing DEV-13..DEV-22 methods (`project`, `project_with_peer`, `support_call`, `rules`, `automation`, `op_seed_trust`, `op_auth`, `op_case`, `op_read`, `attempt_op_with_tenant_session`, `privacy_call`, `privacy_download`, `privacy_download_at`, `privacy_op_export_attempt`) remain unchanged.

## 2. Journey I — DEV-22-R1 Privacy, Export & Live `genezis-core serve` Restore Integration

The connected DEV-24 Core acceptance test (`dev24_functional.rs`) verifies Journey I end-to-end on the shared `dev24_core` database + live `--release genezis-core serve` without regressing `B22-01`, `B22-02`, `B23-02`, or `B23-03`:

1. **Data Register & Scope Separation (`TENANT` vs `GLOBAL_OWNER`):**
   - `register_summary`, `register_check`, and `register_retention_check` enforce all 11 categories, normative retention windows (`7d`/`14d`/`30d`/`>=37d`/`90d`), `max_restore_horizon_ts` ledger floor, and `CREDENTIAL`/`SECURITY_AUDIT` export denials.
   - `GLOBAL_OWNER` scope derives `owner_subject_id` strictly from server-verified identity (`{"kind":"GLOBAL_OWNER"}`; client-supplied owner IDs fail closed). `TENANT` scope enforces exact active tenant session & explicit capability grants (`Action::DataExport`, `Action::SubmissionPrivacy`).
   - `privacy_op_export_attempt` confirms OP sessions fail closed at `PolicySource::admit` (`WrongRealm` -> `Forbidden`, `handler_calls == 0`, `execution_entered == false`).
2. **CR-13 Export & Single-Use Download Receipt Delivery:**
   - `export_request` -> `export_materialize` -> `export_read` (creates zero receipts) -> explicit `export_download_issue` (`/v2/exports/download`, preserves `ExportJob.version`) -> `privacy_download` / `privacy_download_at` verifying `application/zip`, `private, no-store`, `PK\x03\x04` magic, SHA-256, and strict redaction (zero credentials, security audit rows, or `internal_custody_note`).
   - Single-use replay, expired `clock_override`, and revoked receipt attempts all fail closed; `export_audit_read` exposes safe metadata only.
3. **CR-13 Correction, Deletion & `B22-01` (`DELETION_PENDING` Until 5-Lane Quorum):**
   - `correct_submission` and `delete_submission` enforce optimistic concurrency (`expected_version`) and immediate read/export suppression while pending.
   - `delete_global_profile` wipes `display_name`/`bio`/`context_ids` immediately while persisting `GlobalProfileState::DeletionPending` (`"DELETION_PENDING"`), staying `DELETION_PENDING` across 4 cleanup lanes (`SOURCE`, `PROJECTION`, `JOBS`, `CACHE`), and transitioning atomically to `DELETED` + `CONFIRMED` strictly upon the 5th `RESTORE` lane ACK while preserving operational tenant membership.
   - `read_global_profile_deletion_status` exposes safe deletion status with zero erased personal fields.
4. **`B22-02` Mandatory Multi-Target Restore & Live `genezis-core serve` `RESTORE_LOCKED` `503` -> Valid `reopen` -> Zero Resurrection:**
   - `capture_snapshot` records pre-deletion state; post-snapshot mutations delete multiple mandatory targets (e.g. tenant submission + unfinished `DELETION_PENDING` global profile) and record external revocations (`external_revoke_grant` / `external_revoke_session`) in the unrolled external control journal.
   - `restore_snapshot` / `RecoveryControlStore::execute_postcold_restore` transitions into `RESTORE_LOCKED` (`ready_acknowledged: false`, incremented `generation` & `fence`, non-resettable `cold_restore_ever_started: true`), replays unrolled watermarks without promoting pending deletions to `Deleted`, and seals all mandatory `required_restore_targets`.
   - Live `--release genezis-core serve` evaluates `verify_authoritative_recovery_state` against the independent `ColdRecoveryTrustRegistry` (`B23-02`) and returns HTTP `503 NOT_READY` across `/health/ready`, `/v2/contracts/*`, `/v2/bootstrap/admit`, `/internal/worker/admit`, and `OpEntry` while in `RESTORE_LOCKED` or `REOPEN_PENDING` (including when only a subset of mandatory targets or an arbitrary substituted watermark is confirmed).
   - After all mandatory targets achieve exact current-generation 5-lane quorum AND a valid Ed25519 `SignedRecoveryReadyAck` (pinned to the independent `ColdRecoveryTrustRegistry` + verified `ColdRestoreController` auth, `B23-03`) completes `reopen`, live `genezis-core serve` returns HTTP `200 READY` while proving zero resurrection of deleted submissions/profiles or revoked grants/sessions and preserving tracked `UNKNOWN` effects without retry.
