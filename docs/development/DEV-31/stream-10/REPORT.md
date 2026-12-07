# DEV-31 Stream 10 — Wave 1 Preflight Runner Report

## 1. Wave 1 Scope & Status

- **Stream:** `s10` (CI Functional Runner, Visual Evidence & Delivery Integrity)
- **Branch:** `s10-dev31`
- **Base Commit:** `bcfeb850b994195d085aab171c382792c746826c` (tree `058935cdaa39f5d5a5095f21bb184c461e952d22`)
- **Wave 1 Status:** `PREFLIGHT_RUNNER_READY` (CI functional execution pending Waves 1–3B integration & official GitHub Actions `functional-test-ci.yml` run)
- **Exclusive Files Authored:**
  1. `docs/development/DEV-31/run_functional.py`
  2. `docs/development/DEV-31/stream-10/REPORT.md`
- **Governance & Boundary Preservation:**
  - `active_level`: `FUNCTIONAL_TEST`
  - `audit_2`: `NOT_REQUIRED_FOR_FUNCTIONAL_TEST`
  - `GUI_NOT_RUN`: `false` on successful real headless Chromium CDP execution (runner sets `not gui_executed`)
  - `TELEGRAM_LIVE_GUI_NOT_RUN`: `true` (enforced in runner stdout check & result payload; vendored `telegram-web-app.js` + synthetic fixtures only)
  - `production_ready`: `false`
  - `achieved_level`: `NONE`
  - Protected paths (`docs/d2/v2/**`, `.github/**`, `scripts/ci/**`, `Cargo.toml`, `Cargo.lock`, `apps/mini-app/package*.json`, `vendor/**`, `docs/development/DEV-01..30/**`, `docs/development/DEV-25-30-CLOSURE/**`, `docs/auditor/**`, `main`): `0` changes

---

## 2. Runner Contract (`docs/development/DEV-31/run_functional.py`)

Modeled directly on `docs/development/DEV-30/run_functional.py` and strictly conforming to `scripts/ci/run_functional_ci.py` (`SUMMARY_ALLOWED_KEYS`, bounded stdout, PNG hygiene, safe failure classifier):

### Toolchain & Build Gates
- **Pinned Node.js:** `v22.14.0` (`https://nodejs.org/dist/v22.14.0/node-v22.14.0-linux-x64.tar.xz`, SHA-256 `69b09dba5c8dcb05c4e4273a4340db1005abeafe3927efda2bc5b249e80437ec`)
- **Mini App Build & Dist Verification:** `npm ci --engine-strict`, `npm run build`, verified vendored `dist/vendor/telegram-web-app.js` (`127770` B, SHA-256 `baa788a6f686f4238db1b82ce8e76470930af7411b18b521ebb95a2c1480a267`), hashed JS/CSS present, `0` `.map` files
- **Rust Build & Smoke Gates (Rust `1.85.0`, `--locked`):**
  1. `cargo +1.85.0 test --locked --workspace --lib`
  2. `cargo +1.85.0 build --locked --release --bin genezis-core --message-format=json`
  3. `cargo +1.85.0 test --locked --no-run -p genezis-runtime --test dev25_functional --test dev26_functional --test dev27_functional --test dev28_functional --test dev29_functional --test dev30_functional --features dev07-isolated-harness`
  4. `cargo +1.85.0 test --locked --no-run -p genezis-runtime --test dev31_functional --features dev07-isolated-harness --message-format=json`
- **Isolated TLS `verify-full` PostgreSQL:** disposable `postgres:16.8-alpine` bound strictly to `127.0.0.1:0` with synthetic CA (`/CN=DEV31 isolated synthetic CA`), blank `dev31_core` DB check, and unconditional `docker rm -f -v` cleanup

### 14 `DEV31_*` Environment Variables Passed to `dev31_functional`
- `DEV31_CORE_BIN`, `DEV31_NODE_BIN`, `DEV31_CHROME_BIN`, `DEV31_REPO_ROOT`
- `DEV31_PG_HOST`, `DEV31_PG_PORT`, `DEV31_PG_DB` (`dev31_core`), `DEV31_PG_USER` (`postgres`), `DEV31_PG_PASSWORD`, `DEV31_PG_CA_PATH`
- `DEV31_SCHEMA_10`, `DEV31_SCHEMA_11`, `DEV31_WORK_DIR`, `DEV31_SCREENSHOT_DIR`

### Stdout, Matrix & Screenshot Validation
- **Passing Test & Criteria Markers:** `test result: ok. [1-9]\d* passed; 0 failed; 0 ignored;`, `DEV31_CRITERION_01=PASS` .. `DEV31_CRITERION_10=PASS` (mapped to `criteria["1".."10"]="PASS"` in `RESULT_SUMMARY.json`), and `TELEGRAM_LIVE_GUI_NOT_RUN=true`
- **Single-Line `DEV31_SPACES_MATRIX_JSON`:** bounded (`<= 16 KiB`), leak-free, duplicate-key/NaN-rejected JSON object validating:
  - All 5 required features `PASS`: `FC-SPACE-STARTER`, `FC-SPACE-INTEREST`, `FC-SPACE-REQUEST`, `FC-SPACE-GRANT`, `FC-SPACE-RESOURCE-GUARD`
  - `restart_persisted === true`
  - `scenarios_count === 10`
  - Non-empty `matrix` object with zero failing checks
- **10 Distinct Clean PNG Screenshots (`0` `tEXt`/`zTXt`/`iTXt` chunks, valid magic/IHDR/IDAT/IEND/CRC-32, `<= 2 MiB`/file, `<= 20 MiB` total, unique SHA-256s):**
  1. `01_spaces_catalog.png` (`>= 320x320`)
  2. `02_starter_policy_publish.png` (`>= 320x320`)
  3. `03_interests_and_topic_nav.png` (`>= 320x320`)
  4. `04_additional_space_request.png` (`>= 320x320`)
  5. `05_grant_issued.png` (`>= 320x320`)
  6. `06_grant_revoked_expired.png` (`>= 320x320`)
  7. `07_onboarding_grant_status.png` (`>= 320x320`)
  8. `08_mobile_320px.png` (`>= 320x320`)
  9. `09_desktop_spaces.png` (`>= 1200x600`)
  10. `10_english_spaces.png` (`>= 320x320`)
- **Safe Failure Classifier (`classify_safe_failure`):** handles `DEV31_BROWSER_FAIL:\s*(?:ASSERTION_FAILED:\s*)?(C\d{2}(?:_[A-Z0-9_]{1,24})?)`, Rust panics (`PANIC_31_C{last_c}_{file}_{line}`), Rust `E\d{4}`, and TypeScript `TS\d+` tags without leaking paths or secrets

---

## 3. Local Static Preflight Verification

- `python -m py_compile docs/development/DEV-31/run_functional.py`: PASS (`__pycache__` cleaned)
- `ast.parse` on `docs/development/DEV-31/run_functional.py`: PASS
- `python docs/development/DEV-31/run_functional.py --help`: PASS
- Unit smoke checks on `validate_spaces_matrix_line`, `classify_safe_failure` (`DEV31_BROWSER_FAIL` + `TS\d+`), `REQUIRED_SCREENSHOTS` (`10`), `REQUIRED_DEV31_FEATURES` (`5`), and LF-only (`0` CR, `0` TABs, trailing LF) on both authored files: PASS
