# DEV-23-CORRECTION-R1 Pre-CI Preflight Review (`s10`)

- **Verdict:** `PREFLIGHT_BLOCKERS_FOUND`
- **Candidate Reviewed (`R1-S23-0`):** `e3467d123471a51eac347ff25fe2ba06b1ac7bfc`
- **Candidate Tree SHA:** `c85bd22e5805d890313898ec94260be597d327f8`
- **R1 Base (`R1-B0`):** `1e607edee91a629f77af5156638dfc961c75abf4`
- **DEV-22-R1 Base:** `97e1954dd9d0874bed5e88a66bd7d52f65621033`
- **Reviewer Stream:** `s10` (static pre-CI code, contract, seam, and scope audit; no Cargo/Docker/CI execution)

---

## 1. Executive Summary

Across all 21 files modified in `R1-B0..R1-S23-0`, the Rust 1.85.0 / edition 2024 compilation surface, locked-crate API usage, `op_case` integration, protected-path integrity, formatting (`LF`-only, 0 tabs), and core remediations (`B23-01`, `B23-02`, `B23-03`, `B23-04`) are **structurally sound with zero compile blockers**.

However, **1 deterministic functional-test runtime blocker (`BLOCKER-01`)** was found in `crates/runtime/tests/dev23_functional.rs` (owned by `s9`). If dispatched to CI as-is, `dev23_functional` will fail deterministically at Criterion 04/05 (`line 1525`, HTTP `400` instead of `200` on `POST /internal/worker/admit`, and identically at `lines 1706` and `4049`).

---

## 2. Blocking Defect (`PREFLIGHT_BLOCKERS_FOUND`)

### `BLOCKER-01` — Non-numeric `provider_chat_id` / `provider_user_id` in `dev23_functional.rs` fails `SyntheticUpdate::validate()` (`HTTP 400` instead of `200`)

- **Owner:** `s9`
- **File & Lines:**
  - Definition: `crates/runtime/tests/dev23_functional.rs:1516-1517`
  - Failing assertions when server is READY:
    - `crates/runtime/tests/dev23_functional.rs:1525` (`serve --mode all`, Criterion 04/05)
    - `crates/runtime/tests/dev23_functional.rs:1706` (`serve --mode worker`, Criterion 04/05)
    - `crates/runtime/tests/dev23_functional.rs:4049` (`serve --mode all` post-cold reopen, Criterion 09)
- **Root Cause:**
  `crates/runtime/tests/dev23_functional.rs:1516-1517` defines:
  ```rust
  let worker_work_body =
      br#"{"update_id":101,"provider_chat_id":"chat-dev23-1","provider_user_id":"user-dev23-1"}"#;
  ```
  In `crates/runtime/src/core_ops/http_server.rs:447-474`, `WorkerIntakeState::admit_bounded_work()` constructs a real `event_inbox::model::SyntheticUpdate::MembershipSnapshot` and `effect_outbox::model::EffectIntent::SyntheticModeration` and calls `.validate()` on both:
  - `crates/runtime/src/event_inbox/model.rs:39-61` (`SyntheticUpdate::validate`): requires `provider_chat_id` to consist strictly of ASCII digits with optional leading `'-'` (length `1..=32`, not `"-"`) and `provider_user_id` to consist strictly of ASCII digits without leading `'-'` (length `1..=32`).
  - `crates/runtime/src/effect_outbox/model.rs:119-123` (`EffectIntent::validate`): requires `provider_user_id` to consist strictly of ASCII digits (`1..=32`).

  Because `"chat-dev23-1"` and `"user-dev23-1"` contain ASCII letters and internal hyphens, `update.validate()` returns `false`, `admit_bounded_work()` returns `admitted: false, codes: ["INVALID_SYNTHETIC_UPDATE"]`, and `handle_worker_admit()` (`http_server.rs:1197-1215`) returns **HTTP `400`** (`WORKER_ADMISSION_DENIED`), causing `assert_eq!(st, 200)` at line `1525` to panic immediately.
  *(Compare with the passing unit test in `http_server.rs:1823`, which uses numeric IDs `"-100777"` and `"88801"`, and defaults at `http_server.rs:444-445`: `"-100100001"` / `"420001"`.)*
- **Required Surgical Fix (`s9`):**
  Update `crates/runtime/tests/dev23_functional.rs:1517` to use valid numeric Telegram-style synthetic IDs:
  ```rust
  let worker_work_body =
      br#"{"update_id":101,"provider_chat_id":"-100230001","provider_user_id":"420101"}"#;
  ```
  No other file requires modification for this fix.

---

## 3. Comprehensive Preflight Audit Matrix

| # | Audit Category | Status | Evidence / Findings |
|---|---|---|---|
| 1 | Protected paths & scope integrity | PASS | `git diff --stat 1e607ed..e3467d1` touches strictly the 21 authorized R1 files; `97e1954..e3467d1` touches strictly 44 DEV-23 files. Zero edits to `HANDOFF.md`, `results/functional-04/*`, `RUN_SUMMARY.md`, `Cargo.lock`, `vendor/`, `docs/d2/v2/`, DEV-10/11 SQL, or `origin/main` (`6a2ad0d6d9f4b0bf9d10143721c575bafb03b92e`). |
| 2 | Formatting & encoding (`LF`-only, 0 tabs) | PASS | Verified `0` CR (`\r`) bytes and `0` tab (`\t`) bytes across all 21 R1 modified files. |
| 3 | Rust 1.85.0 / edition 2024 & locked-crate checks | PASS | Zero `chrono::Utc::now()` / `Local::now()` calls (all runtime/test timestamps use `SystemTime::now()` or DB `EXTRACT(EPOCH FROM now())`); all `extern "C"` blocks use `unsafe extern "C"`; zero `env::set_var`/`remove_var`; zero `gen` reserved keyword identifiers; zero disallowed `tokio::{net,signal,fs,io,process,sync}`, `sqlx::query!`, `sqlx::types::Json`, or `libc::` references. |
| 4 | Trait imports, pub exports & call-site arity | PASS | Zero missing trait imports (`ConnectOptions`, `Signer`, `Digest`, `Engine`, `PermissionsExt`, `OpenOptionsExt`, `FileTypeExt`, `FromRawFd`, `Connection`). Checked all 175 cross-module call sites across 12 `.rs` files (`authority_port`, `config_native`, `http_server`, `migrate`, `readiness`, `release_controller`, `restore_budget`, `core_ops/mod.rs`, `apps/core/src/main.rs`, `dev23_functional.rs`): 0 arity mismatches, 0 missing `pub` exports, 0 struct-field mismatches, 0 `E0716` temporary-borrow hazards. |
| 5 | `op_case` seam & DEV-21 regression safety (`s2`) | PASS | `op_case/{model,jit,session}.rs` changes preserve all existing `TenantCase` matches across `op_case/*.rs`, `dev21_functional.rs`, and `dev22_functional.rs`. Every `op_case::{store,identity,session,jit}` helper called by `authority_port.rs` has verified `pub(crate)` visibility and exact signature match. |
| 6 | `B23-01` Native config real DEV-21 OP authority (`s6`, `s3`, `s2`) | PASS | `config_native.rs` verifies BOTH envelope bindings and persisted DEV-21 `OpAuthorityStore` (`OpSession` -> `OpCase` -> active `JitGrant` -> independent `OpApproval` -> persisted `OpMutationReceipt` -> single-use `OpProof`) via `verify_server_op_authority`; missing store fails closed (`EXIT_UNAVAILABLE = 69`); `Apply` uses `request_receipt_id` and `Activate` uses distinct `decision_receipt_id` + fresh `OpProof`. |
| 7 | `B23-02` Authoritative recovery & live DB probe (`s8`, `s5`, `s4`, `s3`) | PASS | `RecoveryFileView` and raw `RecoverySnapshot`/`RecoveryProjection` JSON fallbacks are completely removed. `restore_budget::verify_authoritative_recovery_state` validates all 19 `RecoveryControlStore` keys, independent `--recovery-trust` Ed25519 key, unrolled `ExternalControlStore`, 5-lane current-generation quorum, and `SignedRecoveryReadyAck`. `DbProbeWorker` + `LiveReadinessState` probe PG live and fail closed (`503 NOT_READY`) if DB shows `cold_restore_ever_started = TRUE` over a Genesis file. |
| 8 | `B23-03` Migrate, Release Switch & Cold Recovery auth (`s3`, `s7`, `s2`) | PASS | `auth_fd_verified` self-attestation and hardcoded `ColdRestoreController` self-grant are completely removed. `migrate apply` verifies real DEV-21 `ConfigMigrate` OP authority on authoritative DB UTC clock after acquiring advisory lock; `release switch` verifies real DEV-21 `ReleaseSwitch` OP authority on OS `SystemTime::now()` (ignoring caller `now_utc`), re-checks live authority on `execute` before consuming proof; `cli_recovery` enforces `--recovery-trust` and signed Ed25519 `--recovery-auth-fd` (rejecting Installation/Tenant/OP tokens). |
| 9 | `B23-04` Unified 5 admission surfaces (`s4`, `s5`, `s6`, `s3`, `s9`) | **FAIL (`BLOCKER-01`)** | Server-side wiring is complete across all 5 surfaces (`ProductStartup`, `ProductIngress`, `WorkerAdmission` via `/internal/worker/admit` + periodic ticks using `event_inbox::model` / `effect_outbox::model`, `OpEntry` via `/v2/op/entry` + `0600` config socket `OpEntryGate`, `BootstrapAdmission` via `/v2/bootstrap/admit`), and all `http_server.rs` unit tests use valid numeric IDs. Only `dev23_functional.rs:1517` (`s9`) supplies invalid non-numeric `provider_chat_id`/`provider_user_id` (`BLOCKER-01`). |
| 10 | `run_functional.py` & secret-leak safety (`s9`) | PASS | `python ast.parse` passes cleanly; newly added `private_values` (`op_session_secret`, `server_mac_key_hex`) do not collide with any test name or printed stdout/stderr output; `Debug` impls redact all secrets and `config_native::assert_response_redacted` blocks leakage. |

---

## 4. Recommended Next Step

1. Assign `s9` the 1-line surgical fix in `crates/runtime/tests/dev23_functional.rs:1517` (`BLOCKER-01`).
2. Re-compose candidate and proceed to the single CI functional run (`dev23-functional-05`) once `BLOCKER-01` is landed; no other stream (`s2`–`s8`) has any preflight blocker.
