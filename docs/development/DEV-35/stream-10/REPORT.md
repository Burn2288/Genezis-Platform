# DEV-35 Stream 10 — Wave 1 Preflight Runner Report

## 1. Wave 1 Scope & Status

- **Stream:** `s10` (CI Functional Runner, Visual Evidence & Delivery Integrity)
- **Branch:** `s10-dev35`
- **Base Commit (`WAVE0_SHA`):** `e45af08b3018888e22289c718eb9478ff28987b6` (tree `61e3f96912ff7793bf730f0d77a232a4851b1d88`)
- **Wave 1 Status:** `PREFLIGHT_RUNNER_READY` (CI functional execution pending Waves 1–3B integration & official GitHub Actions `functional-test-ci.yml` run)
- **Exclusive Files Authored:**
  1. `docs/development/DEV-35/run_functional.py`
  2. `docs/development/DEV-35/stream-10/REPORT.md`
- **Governance & Boundary Preservation:**
  - `active_level`: `FUNCTIONAL_TEST`
  - `audit_2`: `NOT_REQUIRED_FOR_FUNCTIONAL_TEST`
  - `GUI_NOT_RUN`: `false` on successful real headless Chromium CDP execution (`not gui_executed`)
  - `TELEGRAM_LIVE_GUI_NOT_RUN`: `true` (enforced in stdout validation & result payload; vendored `telegram-web-app.js` + synthetic fixtures only)
  - `production_ready`: `false`
  - `achieved_level`: `NONE`
  - Protected paths (`docs/d2/v2/**`, `.github/**`, `scripts/ci/**`, `Cargo.*`, `apps/mini-app/package*.json`, `vendor/**`, `crates/secret_resolver/**`, `crates/runtime/src/rules/**`, `crates/runtime/src/rule_automation/**`, `crates/runtime/src/core_ops/entry/flexible.rs`, `crates/runtime/src/core_ops/moderation/**`, `crates/runtime/src/core_ops/rule_editor/**`, `docs/development/DEV-01..34/**`, `docs/development/DEV-25-30-CLOSURE/**`, `docs/auditor/**`, `main`): `0` changes

---

## 2. Runner Contract (`docs/development/DEV-35/run_functional.py`)

Mirrors `docs/development/DEV-34/run_functional.py` and strictly conforms to `scripts/ci/run_functional_ci.py` (`GENEZIS_CI_FUNCTIONAL_MANIFEST_V1`, `SUMMARY_ALLOWED_KEYS`, bounded stdout, PNG hygiene, safe failure classifier):

### Toolchain & Build Gates
- **Pinned Node.js:** `v22.14.0` (`https://nodejs.org/dist/v22.14.0/node-v22.14.0-linux-x64.tar.xz`, SHA-256 `69b09dba5c8dcb05c4e4273a4340db1005abeafe3927efda2bc5b249e80437ec`)
- **Mini App Typecheck, Build & Dist Verification:** `npm ci --engine-strict`, `npx --no-install tsc --noEmit`, `npm run build`, verified vendored `dist/vendor/telegram-web-app.js` (`127770` B, SHA-256 `baa788a6f686f4238db1b82ce8e76470930af7411b18b521ebb95a2c1480a267`), hashed JS/CSS present, `0` `.map` files
- **Rust Build & Smoke Gates (Rust `1.85.0`, `--locked`):**
  1. `cargo +1.85.0 test --locked --workspace --lib`
  2. `cargo +1.85.0 build --locked --release --bin genezis-core --message-format=json`
  3. `cargo +1.85.0 test --locked --no-run -p genezis-runtime --test dev25_functional --test dev26_functional --test dev27_functional --test dev28_functional --test dev29_functional --test dev30_functional --test dev31_functional --test dev32_functional --test dev33_functional --test dev34_functional --features dev07-isolated-harness`
  4. `cargo +1.85.0 test --locked --no-run -p genezis-runtime --test dev35_functional --features dev07-isolated-harness --message-format=json`
- **Isolated TLS `verify-full` PostgreSQL:** disposable `postgres:16.8-alpine` bound strictly to `127.0.0.1:0` with synthetic CA (`/CN=DEV35 isolated synthetic CA`), blank `dev35_core` DB check, and unconditional `docker rm -f -v` cleanup

### Environment Variables Passed to `dev35_functional`
Emitted under both `DEV35_*` and `DEV35_TEST_*` prefixes for zero-friction compatibility:
- `CORE_BIN`, `NODE_BIN`, `CHROME_BIN`, `REPO_ROOT`, `E2E_SCRIPT` (`apps/mini-app/e2e/dev35_browser.mjs`)
- `PG_HOST` (`127.0.0.1`), `PG_PORT`, `PG_DB` (`dev35_core`), `PG_USER` (`postgres`), `PG_PASSWORD`, `PG_CA_PATH`
- `SCHEMA_10`, `SCHEMA_11`, `WORK_DIR`, `SCREENSHOT_DIR`

### Stdout, Matrix & Screenshot Validation
- **Passing Test & Criteria Markers:** `test result: ok. [1-9]\d* passed; 0 failed; 0 ignored;`, `DEV35_CRITERION_01=PASS` .. `DEV35_CRITERION_10=PASS` (mapped to `criteria["1".."10"]="PASS"` in `RESULT_SUMMARY.json`), and `TELEGRAM_LIVE_GUI_NOT_RUN=true`
- **Single-Line `DEV35_DETECTORS_MATRIX_JSON` (`validate_detectors_matrix_line`):** bounded (`<= 16 KiB`), leak-free, duplicate-key/NaN-rejected JSON object validating:
  - `features`: `FC-MOD-ANTI-SPAM`, `FC-MOD-ANTI-PROFANITY`, `FC-MOD-ANTI-FLOOD`, `FC-MOD-NEWCOMER-RAID` all `"PASS"`
  - `anti_spam_exception_verified === true`
  - `anti_profanity_locale_isolated === true`
  - `anti_flood_sliding_verified === true`
  - `rolling_24h_suppression_verified === true`
  - `newcomer_raid_expiry_verified === true`
  - `restart_persisted === true`
  - `scenarios_count === 10`
  - `matrix`: object with `>= 10` entries, all passing (`PASS` / `true`)
- **10 Distinct Clean PNG Screenshots (`0` `tEXt`/`zTXt`/`iTXt` chunks, valid magic/IHDR/IDAT/IEND/CRC-32, `<= 2 MiB`/file, `<= 20 MiB` total, unique SHA-256s):**
  1. `01_protection_workspace.png` (`>= 320x320`)
  2. `02_anti_spam_review.png` (`>= 320x320`)
  3. `03_anti_profanity_review.png` (`>= 320x320`)
  4. `04_anti_flood_sliding_window.png` (`>= 320x320`)
  5. `05_rolling_24h_suppression.png` (`>= 320x320`)
  6. `06_newcomer_raid_protection.png` (`>= 320x320`)
  7. `07_post_restart_protection.png` (`>= 320x320`)
  8. `08_mobile_320px.png` (`width == 320`, `height >= 320`)
  9. `09_desktop_protection.png` (`>= 1200x600`)
  10. `10_english_protection.png` (`>= 320x320`)
- **Safe Failure Classifier (`classify_safe_failure`):** handles `DEV35_BROWSER_FAIL:\s*(?:ASSERTION_FAILED:\s*)?(C\d{2}(?:_[A-Z0-9_]{1,24})?)` on stage `'dev35-functional'`, Rust panics (`PANIC_35_C{last_c}_{file}_{line}`), `DEV35_TEST:` leak filter, Rust `E\d{4}`, and TypeScript `TS\d+` tags without leaking paths or secrets

---

## 3. Local Static Preflight Verification

- `python -m py_compile docs/development/DEV-35/run_functional.py`: PASS (`__pycache__` cleaned)
- `ast.parse` on `docs/development/DEV-35/run_functional.py`: PASS
- `python docs/development/DEV-35/run_functional.py --help`: PASS
- Smoke tests on `validate_detectors_matrix_line` (passing & failing boolean invariants / missing feature / `<10` matrix keys), `validate_and_strip_png_bytes` (`exact_w=320` enforcement), `classify_safe_failure` (`DEV35_BROWSER_FAIL` + `TS\d+` + `PANIC_35_...`), `DEV35_TEST:` leak filter, and LF-only (`0` CR, `0` TABs, trailing LF) on both authored files: PASS
