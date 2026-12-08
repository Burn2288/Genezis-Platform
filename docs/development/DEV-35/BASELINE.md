# DEV-35 Authoritative Baseline (`FUNCTIONAL_TEST`)

- **Feature Scope:** Task 30 (`FC-MOD-ANTI-SPAM`, `FC-MOD-ANTI-PROFANITY`, `FC-MOD-ANTI-FLOOD`, `FC-MOD-NEWCOMER-RAID`) — Automated Moderation Detectors & Newcomer/Raid Protection.
- **Working Branch:** `dev/dev-35-detectors-protection`
- **Base Commit (DEV-34 Accepted Delivery):** `76bed845c2284e20a94b0cfe6922955f9c5a6a5d`
- **Base Tree:** `ade142be1dc609674ed5b496f48a0b9657e39f20`
- **Untouched Main (`origin/main`):** `1d9090ed98b37630329c80ed2a1b2d8ae56e9062`
- **Protected Paths (0 diffs allowed vs base commit):**
  - `docs/d2/v2/**`, `docs/auditor/**`, `.github/**`, `scripts/ci/**`
  - `Cargo.toml`, `Cargo.lock`, `crates/*/Cargo.toml`, `apps/mini-app/package*.json`, `vendor/**`, `crates/secret_resolver/**`
  - `crates/runtime/src/rules/**`, `crates/runtime/src/rule_automation/**`, `crates/runtime/src/core_ops/entry/flexible.rs`, `crates/runtime/src/core_ops/moderation/**`, `crates/runtime/src/core_ops/rule_editor/**`
  - `docs/development/DEV-01..34/**`, `docs/development/DEV-25-30-CLOSURE/**`
- **Compiler & Runtime Constraints:** Rust `1.85.0` (edition 2024); ZERO `if let ... && ...`, ZERO `let gen`, ZERO `Utc::now()`/`Local::now()`, LF-only (`0` CR, `0` tabs in all created/modified files).
- **Non-Claims Preserved:** `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`, `GUI_NOT_RUN=false`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`, `DEFERRED={F14-01,F14-02,F17-01,F17-02}`. No claim of detecting all inflated/bought bots or general URL classification.
