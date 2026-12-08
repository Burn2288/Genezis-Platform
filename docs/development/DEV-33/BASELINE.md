# DEV-33 Authoritative Baseline (`FUNCTIONAL_TEST`)

- **Feature Scope:** Task 28 (`FC-MOD-MANUAL`, `FC-MOD-EFFECTIVE`, `FC-MOD-SIGNALS`) — Manual Moderation, Effective Combined Measures & Observable Signals.
- **Working Branch:** `dev/dev-33-manual-moderation`
- **Base Commit (DEV-32 Accepted Delivery):** `150dd02c90753445087271f5826d81b169d23b79`
- **Base Tree:** `af3e13162ec0f75f6b8d50bb0873126528f70f7b`
- **Untouched Main (`origin/main`):** `1d9090ed98b37630329c80ed2a1b2d8ae56e9062`
- **Protected Paths (0 diffs allowed vs base commit):**
  - `docs/d2/v2/**`, `docs/auditor/**`, `.github/**`, `scripts/ci/**`
  - `Cargo.toml`, `Cargo.lock`, `apps/mini-app/package*.json`, `vendor/**`, `crates/secret_resolver/**`
  - `docs/development/DEV-01..32/**`, `docs/development/DEV-25-30-CLOSURE/**`
- **Compiler & Runtime Constraints:** Rust `1.85.0` (edition 2024); ZERO `if let ... && ...`, ZERO `let gen`, ZERO `Utc::now()`/`Local::now()`, LF-only (`0` CR in all created/modified files).
- **Zero-Regression Boundary:** `crates/runtime/src/core_ops/entry/flexible.rs` MUST NOT be altered; `CR-08.restriction.{apply,lift}.v1` remain preserved in `entry/flexible.rs` with post-commit audit hook & unified `moderation` projection/evaluation in `crates/runtime/src/core_ops/moderation/`.
- **Non-Claims Preserved:** `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`, `GUI_NOT_RUN=false`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`, `DEFERRED={F14-01,F14-02,F17-01,F17-02}`.
