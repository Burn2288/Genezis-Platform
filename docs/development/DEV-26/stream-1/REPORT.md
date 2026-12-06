# DEV-26 Wave 1 Report — Stream 1 (`s1`)

- **Branch:** `s1-dev26-core-seams`
- **Base Commit:** `31da5d46b2b9bd08737fdc58f98d49388b51dfc6`
- **Level / Policy:** `FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`, `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`

## Summary of Implemented Seams

### 1. Rust Core Backend (`crates/runtime/src/core_ops/` & `crates/runtime/src/mfa/mod.rs`)
- **`crates/runtime/src/core_ops/management_ops.rs` (NEW):**
  - Persisted `ManagementOpsState` (`#[serde(default, deny_unknown_fields)]`) wired into `MfaState::management_ops` with backward-compatible deserialization.
  - Strict bot token guards: `validate_not_bot_token` rejects synthetic (`DEV14_TEST:`, `DEV26_TEST:`) and real Telegram tokens (`^\d+:[A-Za-z0-9_-]{20,}$`) as owner identity with `403 BOT_TOKEN_NOT_OWNER_IDENTITY`; `validate_synthetic_bot_token` rejects real Telegram tokens with `400 INVALID_REQUEST`, maps deterministic fixtures (`900001` -> `bot-syn-900001`, `900002` -> `bot-syn-900002`), and rejects unknown synthetic tokens with `403 FORBIDDEN`.
  - Volatile memory zeroization (`zeroize_string`) on custody token input buffers immediately after HMAC-SHA256 sealing to private `0700`/`0600` non-symlink custody files under `secrets_dir/custody/`; zero raw tokens persisted in `MfaState`, JSON envelopes, `Debug`, or logs.
  - Implemented all DEV-26 contract handlers:
    - Bootstrap & project lifecycle: `CR-01.project.create.v1`, `CR-01.binding.activate.v1` (`intent: "FIRST_OWNER"` and `intent: "BINDING"`). `FIRST_OWNER` promotes project `STAGED -> ACTIVE`, grants owner authority (`project.read`, `team.read`, `capability.delegate`, `binding.read`, `binding.manage`, `binding.custody.status.read`, `operation.read`, `operation.self`), deliberately omits `Action::DiagnosticsRead`, and upgrades `BOOTSTRAP_RESTRICTED` sessions in PostgreSQL.
    - Server Step-Up Proof & Dual Approval: `CR-14.assurance.{read,establish,approve}.v1` consuming persisted browser assurance handoffs, enforcing single-use `proof_id`, and requiring independent second approvers (`approver_subject_id != requester_subject_id`).
    - Team & delegation: `CR-12.team.list.v1`, `CR-12.capability.{invite,accept,revoke}.v1` enforcing strict subset delegation against live `AuthorityState` + `ManagementOpsState`, zero authority while `PENDING`, recipient verification on `accept`, CAS `expected_version`, and immediate revocation effect.
    - Secret custody & resources: `CR-01.custody.{intake,status}.v1`, `CR-01.resource.{register,control.verify,read,update}.v1` with deterministic `-100999*`/`insufficient` -> `REJECTED`, `-100888*`/`unknown` -> `UNKNOWN`, and valid `-100*` -> `VERIFIED` (`can_invite_users: true`).
    - Bot binding lifecycle: `CR-01.binding.{list,read,stage,activate,rotate,transfer,disconnect}.v1` enforcing global single-`ACTIVE` `bot_id` uniqueness, rotation epoch increment (`credential_epoch += 1`), dual-tenant + dual-approval exclusive transfer (`external_state: "UNKNOWN"`), disconnect (`DISABLED`, `external_state: "UNKNOWN"`), and DEV-25 empty-input preflight compatibility on `CR-01.binding.rotate.v1`.
    - Scoped operations & diagnostics: `CR-10.operation.{list,read}.v1` (`diagnostics.read` or `operation.read`), `lookup_scoped_operation_json` helper for `CR-10.diagnostics.read.v1` (`Action::DiagnosticsRead` strictly required).
  - Unit tests covering token validation, zero-leak custody, `FIRST_OWNER` diagnostics omission, delegation subset/pending/accept/revoke, global bot uniqueness, rotation, dual-approved transfer, and disconnect.
- **`crates/runtime/src/core_ops/browser_session.rs` (MODIFIED):**
  - Preserved all 7 DEV-25 personas and added `bootstrap_owner` (`subj-dev26-boot-owner`), `invitee` (`subj-dev26-invitee`), and `approver` (`subj-dev26-approver`).
  - Implemented `CR-02.bootstrap.session.establish.v1` persisting `dev10_identity.session` (`purpose = 'BOOTSTRAP_RESTRICTED'`, `state = 'BOOTSTRAP'`, `authority_class = 'BOOTSTRAP'`, `scope_kind = 'GLOBAL_OWNER'`, `audience_source_kind = 'INDEPENDENT_BOOTSTRAP'`) with `HttpOnly; SameSite=Strict` cookies and strict `BOOTSTRAP_RESTRICTED` contract allowlist enforcement.
  - Extended `is_dev25_contract`, `is_browser_cookie_mutation` (Origin + CSRF), `handle_session_read` (`purpose`), `handle_browser_assurance_complete` (durable handoff persistence), `handle_diagnostics_read` (DEV-26 `operation_id` support), and PG-transactional `handle_management_contract` with atomic `FIRST_OWNER` session upgrade.
  - Enabled `delegable: true` on seeded owner grants and `Action::BindingManage`/`Action::CapabilityDelegate` on `proj-gamma` owner grants while preserving all DEV-25 tests and invariants.
- **`crates/runtime/src/core_ops/home_projection.rs`, `crates/runtime/src/core_ops/mod.rs`, `crates/runtime/src/mfa/mod.rs` (MODIFIED):**
  - Exported `pub mod management_ops;`, wired `MfaState::management_ops`, expanded `command_ids_for_action` for DEV-26 contracts, allowed creator visibility of `STAGED` projects in project listing/home context without weakening role-free capability gating, and marked `project_setup` and `team_management` as `"AVAILABLE"` in `future_routes_status`.

### 2. TypeScript Frontend Seams (`apps/mini-app/src/`)
- **`apps/mini-app/src/api/types.ts` (MODIFIED):** Added `bootstrap_owner | invitee | approver` personas, optional `purpose` on `SessionReadResult`, optional `operation` on `DiagnosticsReadResult`, `SecurityReferences`, and all DEV-26 contract result/item interfaces.
- **`apps/mini-app/src/api/client.ts` (MODIFIED):** Added `newIdempotencyKey` export while preserving all existing exports and security behavior.
- **`apps/mini-app/src/api/management.ts` (NEW):** Exported `ManagementPanelContext`, `parseHandoffQueryParams`, and typed contract wrappers for all DEV-26 endpoints.
- **`apps/mini-app/src/components/StepUpPanel.tsx` (NEW):** Implemented shared `<StepUpPanel />` running the real `CR-14.assurance.browser.{start,complete}.v1` -> `CR-14.assurance.establish.v1` (+ `CR-14.assurance.read.v1` for dual approval) chain with local RU/EN copy and zero browser storage or URL secret persistence.

## Static Verification
- Verified strictly LF-only (`0` CR) and `0` tabs across all 10 S1-owned files.
- Verified zero `chrono::Utc::now()` / `chrono::Local::now()`, zero Rust 1.88 `if let ... && ...` let-chains, balanced delimiters across Rust & TypeScript files, and zero `localStorage`/`sessionStorage` writes in S1 TypeScript files.
- Verified `git diff --name-only` contains strictly ONLY the 10 files owned by S1 in `docs/development/DEV-26/OWNERSHIP.md`.
- Note: Rust `cargo test` / Linux integration build will execute on `ubuntu-24.04` CI (`cargo` is not installed on this Windows worktree host).
