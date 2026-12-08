# DEV-34 Stream 1 (S1) Wave 1 Delivery Report

- **Stream:** `s1` (`Genezis_Platform_Stream 1` — Rule Editor & Version Lifecycle Domain Foundation)
- **DEV / Stage:** `DEV-34` (`FUNCTIONAL_TEST`, Task 29 — `FC-UX-SIMPLE-EDIT`, `FC-UX-ADVANCED-EDIT`, `FC-MOD-RULE`, `FC-MOD-PREVIEW`, `FC-MOD-PUBLISH`, `FC-MOD-ROLLBACK`)
- **Branch:** `s1-dev34`
- **Base Commit:** `058e812ff98ef9a39b41c559f684b1db7e649445` (tree `f7210aa482f9f2333e883e6ca6e52283821f0faf`)
- **Governance:** `FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`, `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`

## 1. Scope Delivered (13 Exclusive S1 Wave 1 Files)

### New Core Rule Editor Module & Wave 2 Seam Stubs (`crates/runtime/src/core_ops/rule_editor/`)
1. `crates/runtime/src/core_ops/rule_editor/model.rs`
   - Persisted aggregate `RuleEditorState` (`MfaState::rule_editor`, `#[serde(default, deny_unknown_fields)]`) holding `rules`, `sample_events`, `durable_quota_used`, `effects_emitted_count`, `audit_log`, `capabilities`, `idempotency`, `commit_receipts`, `next_seq`.
   - Role-free `RuleEditorCapability` (`rule.read`, `rule.draft`, `rule.preview`, `rule.publish`, `rule.rollback`, `rule.disable`), `RuleLifecycleState` (`DRAFT`, `PUBLISHED`, `DISABLED`), `PreviewEvaluationState` (`NOT_EVALUATED`, `MATCH`, `NO_MATCH`, `STOPPED`), `RuleVersionRecord`, `RuleRecord`, `RuleSampleEvent`, `RuleAuditEntry`, `RuleCommitReceipt`, `RuleIdempotencyRecord`, and `RuleEditorError`.
   - Idempotent `seed_dev34_fixtures(&mut RuleEditorState, now_secs)` (strictly ASCII English):
     - Capabilities on `proj-alpha`: `owner`/`owner_diag`/`admin` -> all 6; `mod` -> `[RuleRead, RulePreview]`; `member`/`applicant`/`applicant_2` -> NONE; `proj-beta`: `foreign_owner` -> all 6 on `proj-beta` only.
     - Two valid rules on `res-alpha-1` (`v1 DRAFT` + `v2 PUBLISHED`): `rule-alpha-links-v1` (`MESSAGE`, `contains` `"http://"` on `event.text`, `warn`, `limitsVersion: 2`, `priority: 50`) and `rule-alpha-spam-disable` (`MODERATION_FACT`, `eq` `"SPAM_BURST"` on `fact.kind`, `review`, `limitsVersion: 2`, `priority: 40`).
     - Four sample events (`sample-msg-promo-link`, `sample-msg-clean-chat`, `sample-join-bot`, `sample-fact-spam`).
   - Unit test verifying idempotency, `crate::rules::syntax::parse_rule` validation on every seeded `spec_json`, role-free capability separation, and JSON serde roundtrip.
2. `crates/runtime/src/core_ops/rule_editor/mod.rs`
   - `RuleEditorContext<'a>`, `RuleEditorWireScope`, `RuleEditorSecurityReferencesInput`, `RuleEditorOutcome`, `RuleEditorError` re-export, `consume_rule_step_up` (reusing `management_ops::consume_step_up_proof_shared`), idempotency/receipt/audit/UTC helpers, `is_dev34_rule_editor_contract` (7 contracts), `is_dev34_mutation_contract` (4 mutations), `dev34_audit_operation_name`, and `dispatch_rule_editor_contract`.
3. `crates/runtime/src/core_ops/rule_editor/authz.rs` (**Wave 2 S7 seam**) — `has_rule_capability`, `ensure_tenant_visible`, `require_rule_capability`, `permitted_actions_for_subject` (working defaults ready for Wave 2 peers).
4. `crates/runtime/src/core_ops/rule_editor/draft.rs` (**Wave 2 S2 seam**) — `handle_rule_draft_save`.
5. `crates/runtime/src/core_ops/rule_editor/preview.rs` (**Wave 2 S8 seam**) — `handle_rule_preview` (takes immutable `&RuleEditorState` guaranteeing side-effect-free dry runs).
6. `crates/runtime/src/core_ops/rule_editor/lifecycle.rs` (**Wave 2 S5 seam**) — `handle_rule_publish`, `handle_rule_rollback`, `handle_rule_disable`.
7. `crates/runtime/src/core_ops/rule_editor/projection.rs` (**Wave 2 S4 seam**) — `handle_rule_list`, `handle_rule_projection`.

### Modified Core Runtime & Transport Files
8. `crates/runtime/src/core_ops/mod.rs` — registered `pub mod rule_editor;`.
9. `crates/runtime/src/mfa/mod.rs` — added `#[serde(default)] pub(crate) rule_editor: crate::core_ops::rule_editor::model::RuleEditorState,` to `MfaState`.
10. `crates/runtime/src/core_ops/management_ops.rs` — added `"CR-09.rule.publish.v1"`, `"CR-09.rule.rollback.v1"`, `"CR-09.rule.disable.v1"` to `is_supported_assurance_command`.
11. `crates/runtime/src/core_ops/browser_session.rs` — wired `seed_dev34_fixtures`, `is_dev34_rule_editor_contract`, `is_dev34_mutation_contract`, `handle_rule_editor_contract`, preserved zero-regression DEV-25/26 fallback to `handle_guarded_preflight` for `CR-09.rule.publish.v1` when `input.rule_id` is absent, updated `handle_home_read` to pass `Some(&locked.state.rule_editor)`, and added Wave 1 unit test.
12. `crates/runtime/src/core_ops/home_projection.rs` — preserved `handle_home_read_with_all_domains_and_moderation` as wrapper with `None`, added `handle_home_read_with_all_domains_and_rule_editor` projecting `rule.{read,draft,preview,publish,rollback,disable}`, plus unit tests.
13. `docs/development/DEV-34/stream-1/REPORT.md` — this report.

## 2. Verification & Toolchain Note

- **Local Host Toolchain:** This Windows host does not have `cargo` / `rustc` installed (and Linux-only `os::unix` modules in `crates/runtime` target `ubuntu-24.04`); authoritative `cargo test` compilation and execution (`Rust 1.85.0`, edition `2024`) run on Linux GitHub Actions CI.
- **Static Checks Executed Locally (Python):**
  - Exact 13 S1-owned files in `git status --porcelain -uall` (`0` extra, `0` missing; `crates/runtime/src/rules/**`, `rule_automation/**`, `entry/flexible.rs`, `Cargo.*`, and all protected paths untouched).
  - `0` CR (`\r`), `0` TAB characters across all 13 files.
  - `0` Cyrillic characters across all new backend `rule_editor/*.rs` files.
  - `0` Rust 1.88+ let-chains (`if let ... &&` / `while let ... &&`), `0` reserved Rust 2024 `gen` identifiers, `0` ambient `chrono::Utc::now()` / `Local::now()`.
  - Balanced `()`, `{}`, `[]` delimiters verified via token-aware Rust scanner across all 12 Rust files.
  - Trait-bound and `RuleSpec` audit: verified `Default` enums, zero invalid `Eq` derives on structs holding `serde_json::Value` (`RuleVersionRecord`, `RuleRecord`, `RuleIdempotencyRecord`, `RuleEditorState`), and exact camelCase `RuleSpec` schema alignment against `crates/runtime/src/rules/{model,syntax}.rs`.
