# DEV-34 Authoritative Baseline (`FUNCTIONAL_TEST`)

- **Feature Scope:** Task 29 (`FC-UX-SIMPLE-EDIT`, `FC-UX-ADVANCED-EDIT`, `FC-MOD-RULE`, `FC-MOD-PREVIEW`, `FC-MOD-PUBLISH`, `FC-MOD-ROLLBACK`) — Rule Editors & Version Lifecycle.
- **Working Branch:** `dev/dev-34-rule-editors`
- **Base Commit (DEV-33 Accepted Delivery):** `9adb5440c3cfc7737ae46d59796b3651a84d371b`
- **Base Tree:** `23048378b1854943db3a7c0aa38f5878daf6ed75`
- **Untouched Main (`origin/main`):** `1d9090ed98b37630329c80ed2a1b2d8ae56e9062`
- **Protected Paths (0 diffs allowed vs base commit):**
  - `docs/d2/v2/**`, `docs/auditor/**`, `.github/**`, `scripts/ci/**`
  - `Cargo.toml`, `Cargo.lock`, `apps/mini-app/package*.json`, `vendor/**`, `crates/secret_resolver/**`
  - `crates/runtime/src/rules/**`, `crates/runtime/src/rule_automation/**`, `crates/runtime/src/core_ops/entry/flexible.rs`
  - `docs/development/DEV-01..33/**`, `docs/development/DEV-25-30-CLOSURE/**`
- **Compiler & Runtime Constraints:** Rust `1.85.0` (edition 2024); ZERO `if let ... && ...`, ZERO `let gen`, ZERO `Utc::now()`/`Local::now()`, LF-only (`0` CR in all created/modified files).
- **Zero-Regression Boundary:** `"CR-09.rule.publish.v1"` preserves fallback to `handle_guarded_preflight` when `input` has no `rule_id` so existing `dev25_functional` & `dev26_functional` guarded preflight checks remain untouched.
- **Non-Claims Preserved:** `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`, `GUI_NOT_RUN=false`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`, `DEFERRED={F14-01,F14-02,F17-01,F17-02}`.
