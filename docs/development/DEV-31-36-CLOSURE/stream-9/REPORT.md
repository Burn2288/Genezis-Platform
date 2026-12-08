# DEV-31–36 Closure & STAND-01 — Stream 9 Report (`dev31_36_integration`)

- **Stream:** `s9` (QA / Functional Integration & Chromium CDP E2E)
- **Wave:** Wave 2 (`DEV-31–36` Final Functional Integration Closure)
- **Base Commit:** `26b1c12033df66b348e9cb42a6e1c52d8006cf47` (tree `35edea59895e6d34d164f27e433eaf7491aad1e6`, branch `s9-closure36`)
- **Level:** `FUNCTIONAL_TEST` (`audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`)

## Exclusive Files Delivered (3 / 3)

1. `crates/runtime/tests/dev31_36_integration.rs`
2. `apps/mini-app/e2e/dev31_36_integration_browser.mjs`
3. `docs/development/DEV-31-36-CLOSURE/stream-9/REPORT.md`

Zero files outside exclusive S9 ownership were touched.

## Harness & E2E Architecture

- **`crates/runtime/tests/dev31_36_integration.rs`:**
  - `#![cfg(all(feature = "dev07-isolated-harness", target_os = "linux"))]`, single `#[test] #[ignore] fn dev31_36_integration_test()` running on a 64 MiB stack worker thread.
  - Reads `INT31_36_*` (with `INT31_36_TEST_*` fallback) env vars passed by `docs/development/DEV-31-36-CLOSURE/run_integration.py`.
  - Packages signed `rel-int31-36-v1` release bundle with compiled `apps/mini-app/dist`, verifies `artifact verify` + fail-closed exit `78` (`EXIT_CONFIG`) on `web/index.html` tampering, installs onto blank TLS `verify-full` PostgreSQL (`int_dev31_36_core`), applies DEV-10/DEV-11 schemas, uses `INT31_36_TEST` synthetic redaction discipline on `0600` adapter secret.
  - Runs Phase 1 (`Core #1`) -> `SIGTERM` exit `0` -> direct PG `dev11_mfa.state` (`payload::text`) durability check verifying `"INT31-36 Integration Ticket"` and voluntary profile persisted -> Phase 2 (`Core #2` on distinct loopback port) -> `SIGTERM` exit `0`.
  - Validates `INT31_36_CRITERION_01=PASS`..`INT31_36_CRITERION_10=PASS`, `INT31_36_MATRIX_JSON`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`, and 10 distinct PNG SHA-256 hashes.
- **`apps/mini-app/e2e/dev31_36_integration_browser.mjs`:**
  - Pure Node `22.14.0` ESM CDP client (zero npm dependencies), error prefix `INT31_36_BROWSER_FAIL: C<NN>_<TAG>: ...` matching `run_integration.py` regex.
  - Covers all 11 product contours (`DEV-25`..`DEV-36`) end-to-end across 10 exact scenarios & PNGs:
    - `C01` (`01_roles_projects_team.png`): CSP, vendored `telegram-web-app.js` (`127770` B, `immutable`), all 12 `EntryGate` personas incl. `privacy_agent` & `analytics_only_admin`, `owner` `/app/setup` & `/app/team`, `foreign_owner` `404` isolation.
    - `C02` (`02_forms_analytics_queue.png`): `/app/community`, `/app/forms`, `/app/onboarding`, `/app/analytics`, `/app/entry-control`, `/app/queue`.
    - `C03` (`03_spaces_grants.png`): DEV-31 `/app/spaces` filter interaction.
    - `C04` (`04_migration_workflow.png`): DEV-32 `/app/migration` preview workflow.
    - `C05` (`05_moderation_signals.png`): DEV-33 `/app/moderation` signals workspace.
    - `C06` (`06_rules_editor.png`): DEV-34 `/app/rules` draft save, SIMPLE/ADVANCED toggle & preview.
    - `C07` (`07_protection_detectors.png`): DEV-35 `/app/protection` all 3 detector panels + `OBSERVED_ONLY` banner.
    - `C08` (`08_support_appeals_op_jit.png`): DEV-36 `/app/support` UI ticket creation (`"INT31-36 Integration Ticket"`), regular `owner` `403` OP isolation, `privacy_agent` `op_eligible === true`.
    - `C09` (`09_profile_handle_plans.png`): DEV-36 `/app/profile` UID active + UI voluntary profile creation + `@int36_handle` availability check, `/app/plans` `FREE` tier + `billing_payments_enabled=false` + UI quota check.
    - `C10` (`10_post_restart_desktop.png`, `1280x800`): Phase 2 post-`SIGTERM` restart durability verification, desktop zero overflow, `Tab` keyboard focus, pure English toggle (`0` Cyrillic in view & header across `/app/{plans,profile,support}`), clean runtime, `0` secret leaks, 10 distinct PNGs, `INT31_36_MATRIX_JSON`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`.

## Local Static Verification & Non-Claims

- Verified programmatically via `python -B` on Windows PowerShell 5.1:
  - Exact 3-file scope, LF-only (`0` CR), `0` tabs, `0` sensitive output patterns.
  - Rust `1.85.0` edition 2024 clean (`0` let-chains, `0` `let gen`, `0` ambient `Utc::now()`/`Local::now()`, `payload::text` PG query, balanced delimiters).
  - JS balanced delimiters, all `C<NN>_<TAG>` step tags match `^C\d{2}_[A-Z0-9_]{1,24}$`, all static `data-testid`s verified in `apps/mini-app/src/**`, all contract IDs verified in `crates/runtime/src/**`, all 10 PNG filenames match `run_integration.py::REQUIRED_SCREENSHOTS`, and `INT31_36_MATRIX_JSON` validated directly via `run_integration.py::validate_integration_matrix_line`.
- Live Linux CI execution (`run_integration.py`) is required for runtime PASS; `production_ready=false`, `achieved_level=NONE`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`.

## Targeted CI Fix #1 (`#669` — `dev31-36-integration-01` `C01_SESS_READ`)

- **Base SHA:** `f6564176eba291bb06c827a3049753485dd29317` (`s9-closure36`)
- **Files Modified (exclusive S9 scope):**
  1. `apps/mini-app/e2e/dev31_36_integration_browser.mjs`: added `setStep('C01_SESS_READ')` before `CR-02.session.read.v1`, switched its scope to `{ kind: 'GLOBAL_OWNER' }`, and asserted `Boolean(sessRead.json?.result?.subject_id)`.
  2. `docs/development/DEV-31-36-CLOSURE/stream-9/REPORT.md`: appended this Targeted CI Fix #1 note.
- **Verification:** LF-only (`0` CR, `0` TAB), `C01_SESS_READ` matches `^C\d{2}_[A-Z0-9_]{1,24}$`, `0` sensitive output patterns, `0` changes outside exclusive S9 files.
