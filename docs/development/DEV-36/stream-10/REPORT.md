# DEV-36 Stream 10 — Wave 1 Preflight Runner Report

## 1. Wave 1 Scope & Status

- **Stream:** `s10` (CI Functional Runner, Visual Evidence & Delivery Integrity)
- **Branch:** `s10-dev36`
- **Base Commit (`WAVE0_SHA`):** `3bc1a1774a155d3e57d275cc0932545dfa9d8b37` (tree `edaf10e281ee08fca08828ca9c81ecffd06664bd`)
- **Wave 1 Status:** `PREFLIGHT_RUNNER_READY` (CI functional execution pending Waves 1–3B integration & official GitHub Actions `functional-test-ci.yml` run)
- **Exclusive Files Authored:**
  1. `docs/development/DEV-36/run_functional.py`
  2. `docs/development/DEV-36/stream-10/REPORT.md`
- **Governance & Boundary Preservation:**
  - `active_level`: `FUNCTIONAL_TEST`
  - `audit_2`: `NOT_REQUIRED_FOR_FUNCTIONAL_TEST`
  - `GUI_NOT_RUN`: `false` on successful real headless Chromium CDP execution (`not gui_executed`)
  - `TELEGRAM_LIVE_GUI_NOT_RUN`: `true` (enforced in stdout validation & result payload; vendored `telegram-web-app.js` + synthetic fixtures only)
  - `production_ready`: `false`
  - `achieved_level`: `NONE`
  - Protected paths (`docs/d2/v2/**`, `.github/**`, `scripts/ci/**`, `Cargo.*`, `crates/*/Cargo.toml`, `apps/*/Cargo.toml`, `apps/mini-app/package*.json`, `vendor/**`, `crates/secret_resolver/**`, `crates/runtime/src/{rules,rule_automation,support_tickets,op_case,privacy}/**`, `crates/runtime/src/core_ops/{entry/flexible.rs,entry/model.rs,moderation/**,rule_editor/**,detectors/**}`, `docs/development/DEV-01..35/**`, `docs/development/DEV-25-30-CLOSURE/**`, `docs/auditor/**`, `main`): `0` changes

---

## 2. Runner Contract (`docs/development/DEV-36/run_functional.py`)

Mirrors `docs/development/DEV-35/run_functional.py` and strictly conforms to `scripts/ci/run_functional_ci.py` (`GENEZIS_CI_FUNCTIONAL_MANIFEST_V1`, `SUMMARY_ALLOWED_KEYS`, CLI flags `--repo`, `--output`/`--output-dir`, `--schema`, `--source`, `--tree`, `--run-once`, bounded stdout, PNG hygiene, safe failure classifier):

### Toolchain & Build Gates
- **Pinned Node.js:** `v22.14.0` (`https://nodejs.org/dist/v22.14.0/node-v22.14.0-linux-x64.tar.xz`, SHA-256 `69b09dba5c8dcb05c4e4273a4340db1005abeafe3927efda2bc5b249e80437ec`)
- **Mini App Typecheck, Build & Dist Verification:** `npm ci --engine-strict`, `npx --no-install tsc --noEmit`, `npm run build`, verified vendored `dist/vendor/telegram-web-app.js` (`127770` B, SHA-256 `baa788a6f686f4238db1b82ce8e76470930af7411b18b521ebb95a2c1480a267`), hashed JS/CSS present, `0` `.map` files
- **Rust Build & Smoke Gates (Rust `1.85.0`, `--locked`):**
  1. `cargo +1.85.0 test --locked --workspace --lib`
  2. `cargo +1.85.0 build --locked --release --bin genezis-core --message-format=json`
  3. `cargo +1.85.0 test --locked --no-run -p genezis-runtime --test dev25_functional --test dev26_functional --test dev27_functional --test dev28_functional --test dev29_functional --test dev30_functional --test dev31_functional --test dev32_functional --test dev33_functional --test dev34_functional --test dev35_functional --features dev07-isolated-harness` (`smoke-compile-dev25-dev35`)
  4. `cargo +1.85.0 test --locked --no-run -p genezis-runtime --test dev36_functional --features dev07-isolated-harness --message-format=json` (`build-dev36-functional`)
- **Isolated TLS `verify-full` PostgreSQL:** disposable `postgres:16.8-alpine` bound strictly to `127.0.0.1:0` with synthetic CA (`/CN=DEV36 isolated synthetic CA`), blank `dev36_core` DB check, `DEV36_DB_DSN` (redacted in `private_values`), and unconditional `docker rm -f -v` cleanup

### Environment Variables Passed to `dev36_functional`
Emitted under both `DEV36_*` and `DEV36_TEST_*` prefixes for zero-friction compatibility:
- `CORE_BIN`, `NODE_BIN`, `CHROME_BIN`, `REPO_ROOT`, `E2E_SCRIPT` (`apps/mini-app/e2e/dev36_browser.mjs`)
- `PG_HOST` (`127.0.0.1`), `PG_PORT`, `PG_DB` (`dev36_core`), `PG_USER` (`postgres`), `PG_PASSWORD`, `PG_CA_PATH`, `DB_DSN`
- `SCHEMA_10`, `SCHEMA_11`, `WORK_DIR`, `SCREENSHOT_DIR`

### Stdout, Matrix & Screenshot Validation
- **Passing Test & Criteria Markers:** `test result: ok. [1-9]\d* passed; 0 failed; 0 ignored;`, `DEV36_CRITERION_01=PASS` .. `DEV36_CRITERION_10=PASS` (mapped to `criteria["1".."10"]="PASS"` in `RESULT_SUMMARY.json`), and `TELEGRAM_LIVE_GUI_NOT_RUN=true`
- **Single-Line `DEV36_PORTAL_MATRIX_JSON` (`validate_portal_matrix_line`):** bounded (`<= 24 KiB`), leak-free, duplicate-key/NaN-rejected JSON object validating:
  - All `24/24` `REQUIRED_DEV36_FEATURES` = `"PASS"`: `FC-SUPPORT-CREATE`, `FC-SUPPORT-LIST`, `FC-SUPPORT-ASSIGN`, `FC-SUPPORT-REPLY`, `FC-SUPPORT-ESCALATE`, `FC-SUPPORT-CLOSE`, `FC-SUPPORT-REOPEN`, `FC-SUPPORT-APPEAL`, `FC-SUPPORT-HOURS`, `FC-DIAG-CASE-LINK`, `FC-OP-JIT`, `FC-PROFILE-CREATE`, `FC-PROFILE-READ`, `FC-PROFILE-UPDATE`, `FC-PROFILE-PUBLISH`, `FC-PROFILE-WITHDRAW`, `FC-PROFILE-DELETE`, `FC-HANDLE-AVAILABILITY`, `FC-HANDLE-CLAIM`, `FC-HANDLE-RELEASE`, `FC-HANDLE-REISSUE`, `FC-PLAN-ENTITLEMENT`, `FC-PLAN-QUOTA`, `FC-PLAN-CHANGE`
  - All `8/8` boolean invariants `=== true`: `support_visibility_isolated`, `appeal_measure_isolated`, `op_jit_independent_verified`, `profile_uid_separated`, `handle_reissue_generation_verified`, `plan_downgrade_preserved`, `entitlement_no_admin_escalation`, `restart_persisted`
  - `scenarios_count === 10`
  - `matrix`: object with `>= 10` entries, all passing (`PASS` / `true`)
- **10 Distinct Clean PNG Screenshots (`0` `tEXt`/`zTXt`/`iTXt` chunks, valid magic/IHDR/IDAT/IEND/CRC-32, `<= 2 MiB`/file, `<= 20 MiB` total, unique SHA-256s):**
  1. `01_support_workspace.png` (`>= 320x320`)
  2. `02_support_lifecycle.png` (`>= 320x320`)
  3. `03_support_appeal.png` (`>= 320x320`)
  4. `04_op_case_diagnostics.png` (`>= 320x320`)
  5. `05_profile_privacy.png` (`>= 320x320`)
  6. `06_handle_registry.png` (`>= 320x320`)
  7. `07_plans_entitlements.png` (`>= 320x320`)
  8. `08_mobile_320px.png` (`width == 320`, `height >= 320`)
  9. `09_desktop_portal.png` (`>= 1200x600`)
  10. `10_english_portal.png` (`>= 320x320`)
- **Safe Failure Classifier (`classify_safe_failure`):** handles `DEV36_BROWSER_FAIL:\s*(?:ASSERTION_FAILED:\s*)?(C\d{2}(?:_[A-Z0-9_]{1,24})?)` on stage `'dev36-functional'`, Rust panics (`PANIC_36_C{last_c}_{file}_{line}`), `DEV14/26..36_TEST:` leak filter, Rust `E\d{4}`, and TypeScript `TS\d+` tags without leaking paths or secrets

---

## 3. Local Static Preflight Verification

- `python -m py_compile docs/development/DEV-36/run_functional.py`: PASS (`__pycache__` cleaned)
- `ast.parse` on `docs/development/DEV-36/run_functional.py`: PASS
- `python docs/development/DEV-36/run_functional.py --help`: PASS (all `scripts/ci/run_functional_ci.py` flags verified)
- Smoke tests on `validate_portal_matrix_line` (all 24 features, all 8 boolean invariants, `<10` matrix keys), `validate_and_strip_png_bytes` (`exact_w=320` enforcement), `classify_safe_failure` (`DEV36_BROWSER_FAIL` + `TS\d+` + `PANIC_36_...`), `DEV36_TEST:` leak filter, and LF-only (`0` CR, `0` TABs, trailing LF) on both authored files: PASS
