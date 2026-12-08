# DEV-33 Stream 1 (S1) Wave 1 Delivery Report

- **Stream:** `s1` (`Genezis_Platform_Stream 1` — Moderation Domain Foundation & Transport Integration)
- **DEV / Stage:** `DEV-33` (`FUNCTIONAL_TEST`, Task 28 — `FC-MOD-MANUAL`, `FC-MOD-EFFECTIVE`, `FC-MOD-SIGNALS`)
- **Branch:** `s1-dev33`
- **Base Commit:** `4a56a20dc15edc27dccf5faf45b3687864026cc3` (tree `3c05370d43207956adf7c688cdc50e910d6fac22`)
- **Governance:** `FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`, `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`

## 1. Scope Delivered (12 Exclusive S1 Wave 1 Files)

### New Core Moderation Module & Wave 2 Seam Stubs (`crates/runtime/src/core_ops/moderation/`)
1. `crates/runtime/src/core_ops/moderation/model.rs`
   - Persisted aggregate `ModerationState` (`MfaState::moderation`, `#[serde(default, deny_unknown_fields)]`, `version = 1` after seed) with `signals`, `external_facts`, `audit_log`, `capabilities`, `idempotency`, `commit_receipts`, `next_seq`.
   - Role-free `ModerationCapability` (`moderation.read`, `moderation.signals.read`, `moderation.restrict`), `ModerationSignalKind` (`TELEGRAM_BOT_FLAG`, `CONFIRMED_VIOLATION`, `SUSPICION`, `UNKNOWN_OBSERVATION`), `SignalEvidenceBasis` (all 9 variants + `is_prohibited_proof_basis`), `ModerationSignalRecord`, `ExternalReadbackState` (`NONE`, `CONFIRMED`, `ABSENT`, `UNKNOWN`), `ExternalRestrictionFact`, `EffectiveState` (`UNRESTRICTED`, `RESTRICTED`, `UNKNOWN_EXTERNAL`), `EffectiveSubjectEvaluation`, `ModerationAuditEntry`, `ModerationCommitReceipt`, `ModerationIdempotencyRecord`, and `ModerationError`.
   - Idempotent `seed_dev33_fixtures(&mut ModerationState, now_secs)` seeding exact 4 ASCII English signals on `res-alpha-1` (`sig-dev33-bot-1`, `sig-dev33-viol-1`, `sig-dev33-susp-1`, `sig-dev33-unk-1`) + 1 external deny fact (`ext-dev33-deny-1`) + role-free capabilities (`owner`/`owner_diag`/`admin`/`mod` -> all 3 on `proj-alpha`; `foreign_owner` -> all 3 on `proj-beta`; `member`/`applicant`/`applicant_2` -> empty).
   - Unit test verifying idempotency, strict ASCII English (`0` Cyrillic), signal separation flags, capability isolation, and JSON serde roundtrip.
2. `crates/runtime/src/core_ops/moderation/mod.rs`
   - `ModerationContext<'a>`, `ModerationWireScope`, `ModerationSecurityReferencesInput`, `ModerationOutcome`, `ModerationError` re-export, shared idempotency/receipt/UTC helpers (`sha256_payload_hex`, `format_utc_rfc3339`, `parse_rfc3339_utc_z`), `is_dev33_moderation_contract`, `is_dev33_mutation_contract`, `dev33_audit_operation_name`, and `dispatch_moderation_contract`.
3. `crates/runtime/src/core_ops/moderation/authz.rs` (**Wave 2 S7 seam**) — `has_moderation_capability`, `ensure_tenant_visible`, `require_moderation_capability`, `permitted_actions_for_subject` (working defaults ready for Wave 2 peers).
4. `crates/runtime/src/core_ops/moderation/signals.rs` (**Wave 2 S2 seam**) — `handle_signals_read`, `handle_signal_record`.
5. `crates/runtime/src/core_ops/moderation/effective.rs` (**Wave 2 S8 seam**) — `evaluate_effective_subject`, `handle_effective_read`.
6. `crates/runtime/src/core_ops/moderation/measures.rs` (**Wave 2 S5 seam**) — `handle_external_fact_set`, plus working `record_entry_restriction_audit` hook for unmodified `entry/flexible.rs` restrictions.
7. `crates/runtime/src/core_ops/moderation/projection.rs` (**Wave 2 S4 seam**) — `handle_moderation_projection`.

### Modified Core Runtime & Transport Files
8. `crates/runtime/src/core_ops/mod.rs` — registered `pub mod moderation;`.
9. `crates/runtime/src/mfa/mod.rs` — added `#[serde(default)] pub(crate) moderation: crate::core_ops::moderation::model::ModerationState,` to `MfaState`.
10. `crates/runtime/src/core_ops/browser_session.rs` — wired `seed_dev33_fixtures`, `is_dev33_moderation_contract`, `is_dev33_mutation_contract`, `handle_moderation_contract`, atomic post-mutation `record_entry_restriction_audit` hook inside `handle_entry_contract` for `CR-08.restriction.{apply,lift}.v1` (zero edits to `entry/flexible.rs`), updated `handle_home_read` to pass `Some(&locked.state.moderation)`, and added Wave 1 unit test.
11. `crates/runtime/src/core_ops/home_projection.rs` — preserved `handle_home_read_with_all_domains_and_migration` as wrapper passing `None`, added `handle_home_read_with_all_domains_and_moderation` projecting `moderation.read`, `moderation.signals.read`, `moderation.restrict` into `permitted_actions`, plus unit tests.
12. `docs/development/DEV-33/stream-1/REPORT.md` — this report.

## 2. Verification & Toolchain Note

- **Local Host Toolchain:** This Windows host does not have `cargo` / `rustc` installed (and Linux-only `os::unix` modules in `crates/runtime` target `ubuntu-24.04`); authoritative `cargo test` compilation and execution (`Rust 1.85.0`, edition `2024`) run on Linux GitHub Actions CI.
- **Static Checks Executed Locally (Python):**
  - Exact 12 S1-owned files in `git status --porcelain -uall` (`0` extra, `0` missing; `entry/flexible.rs`, `entry/model.rs`, `Cargo.*`, and all protected paths untouched).
  - `0` CR (`\r`), `0` TAB characters across all 12 files.
  - `0` Rust 1.88+ let-chains (`if let ... &&` / `while let ... &&`), `0` reserved Rust 2024 `gen` identifiers, `0` ambient `chrono::Utc::now()` / `Local::now()`.
  - Balanced `()`, `{}`, `[]` delimiters verified via token-aware Rust scanner across all 11 Rust files.
  - Trait-bound and signature audit: verified `Default` enums, zero invalid `Eq` derives on structs holding `serde_json::Value` (`ModerationIdempotencyRecord`, `ModerationState`), and exact signature alignment across `moderation/mod.rs`, `browser_session.rs`, and all 5 Wave 2 stubs.
