# DEV-25–30 Integration Closure — Stream 10 Wave 1 CI Runner Preflight Report

## 1. Scope & Provenance

- **Stream:** `s10` (CI Runner, Evidence & Closure Integrity)
- **Branch:** `s10-int-25-30`
- **Wave 0 Base Commit:** `ccd7cef07383b7256b1530f83469be1a989ad694`
- **Wave 0 Base Tree:** `3d567679fcc03e78e27ec286ee01c4f52278c1df`
- **Accepted DEV-30 Delivery Base:** `35e924c74496841f703d63d724e1712c4ba7e420` (`tree d825b213896fa02f77439783953fe851315d4c30`)
- **CI Control Ref (`origin/main`):** `c77318d9363f99cfdfb9e25bf8cab41a91197348` (`0` diff on `.github/workflows/functional-test-ci.yml` and `scripts/ci/run_functional_ci.py`)
- **Wave 1 Exclusive Deliverables (strictly 2 files):**
  1. `docs/development/DEV-25-30-CLOSURE/run_integration.py`
  2. `docs/development/DEV-25-30-CLOSURE/stream-10/REPORT.md`
- **Truthful Governance & Boundary Flags:**
  - `level`: `FUNCTIONAL_TEST`
  - `audit_2`: `NOT_REQUIRED_FOR_FUNCTIONAL_TEST`
  - `production_ready`: `false`
  - `achieved_level`: `NONE`
  - `TELEGRAM_LIVE_GUI_NOT_RUN`: `true`
  - Preserved deferred items: `F14-01`, `F14-02`, `F17-02` (`DEFERRED_TO_LATER_FUNCTIONAL_TEST`), `F17-01` (`DEFERRED_TO_STANDARD`)

---

## 2. Runner Architecture & CI Compatibility Notes (`scripts/ci/run_functional_ci.py`)

1. **Pinned Node `v22.14.0` & Mini App Build:**
   - Downloads & SHA-256 verifies `node-v22.14.0-linux-x64.tar.xz` (`69b09dba5c8dcb05c4e4273a4340db1005abeafe3927efda2bc5b249e80437ec`), extracts safely (`relative_to` + `tar_filter`), runs `npm ci --engine-strict` and `npm run build`, and verifies exact vendored `dist/vendor/telegram-web-app.js` (`127770` B, `SHA-256 baa788a6f686f4238db1b82ce8e76470930af7411b18b521ebb95a2c1480a267`) with `0` `*.map` files.
2. **Locked Rust Build & Regression Smoke (Critical CI Corrections Applied):**
   - `unit-workspace-lib`: `cargo +1.85.0 test --locked --workspace --lib`
   - `build-core`: `cargo +1.85.0 build --locked --release --bin genezis-core --message-format=json`
   - `smoke-compile-dev25-dev30`: `cargo +1.85.0 test --locked --no-run -p genezis-runtime --test dev25_functional --test dev26_functional --test dev27_functional --test dev28_functional --test dev29_functional --test dev30_functional --features dev07-isolated-harness`
   - `build-dev25-30-integration`: `cargo +1.85.0 test --locked --no-run -p genezis-runtime --test dev25_30_integration --features dev07-isolated-harness --message-format=json`
   - **Important CI notes:**
     - `--offline` is intentionally NOT passed because the repository has no `.cargo/config.toml` crates.io offline mirror (`vendor/` holds only `sqlx-core` and `sqlx-postgres` path overrides); fresh GitHub Actions `ubuntu-24.04` runners require `--locked` (matching `DEV-25..30`) to populate `~/.cargo/registry` while failing closed on any `Cargo.lock` drift.
     - `--bin genezis-core` is invoked without `-p runtime` because the binary package is `genezis-core` (`apps/core/Cargo.toml`) and the runtime crate is `genezis-runtime`.
3. **Isolated TLS `verify-full` PostgreSQL `16.8-alpine` (`int_dev25_30_core`):**
   - Ephemeral CA + leaf certificate (`openssl`), container `s10-int25-30-pg-<hex8>` (`--tmpfs /var/lib/postgresql/data`, `-p 127.0.0.1:0:5432`, `ssl=on`), blank `int_dev25_30_core` verified at `0` public tables, unconditionally removed via `docker rm -f -v` in `finally`.
4. **Exact 14 `INT25_30_*` Env Vars & Output Assertions:**
   - Passes `INT25_30_CORE_BIN`, `INT25_30_NODE_BIN`, `INT25_30_CHROME_BIN`, `INT25_30_REPO_ROOT`, `INT25_30_PG_HOST`, `INT25_30_PG_PORT`, `INT25_30_PG_DB=int_dev25_30_core`, `INT25_30_PG_USER=postgres`, `INT25_30_PG_PASSWORD`, `INT25_30_PG_CA_PATH`, `INT25_30_SCHEMA_10`, `INT25_30_SCHEMA_11`, `INT25_30_WORK_DIR`, `INT25_30_SCREENSHOT_DIR`.
   - Asserts `INT25_30_CRITERION_01=PASS` .. `INT25_30_CRITERION_10=PASS` -> maps to `RESULT_SUMMARY.json` `criteria: {"1":"PASS",...,"10":"PASS"}`.
   - Validates single-line `INT25_30_MATRIX_JSON={...}` (`scenarios_passed == 10`, `restart_persisted is True`, `closure_ready is True`, optional `matrix` checks passing, `0` secrets/PII -> `INVALID_INT25_30_MATRIX` / `PRIVATE_OUTPUT_WITHHELD`).
   - Enforces `TELEGRAM_LIVE_GUI_NOT_RUN=true` + all 10 `INT25_30_SCREENSHOT` lines in `functional.stdout.txt`.
   - Classifies `INT25_30_BROWSER_FAIL:\s*(?:ASSERTION_FAILED:\s*)?(C\d{2}(?:_[A-Z0-9_]{1,24})?)` -> `BROWSER_FAIL_C...`, Rust panics -> `PANIC_INT_C...`, and `TS\d+` compiler tags.
   - `RESULT_SUMMARY.json` strictly respects `scripts/ci/run_functional_ci.py`'s 12-key `SUMMARY_ALLOWED_KEYS` (`GUI_NOT_RUN: false` on pass, `production_ready: false`, `achieved_level: "NONE"`).

---

## 3. Required 10 Closure Screenshot Inventory (Distinct SHA-256 Enforced)

| # | Filename | Min W x H | Regex Valid |
|---|---|---|---|
| 1 | `01_entry_roles.png` | `320x320` | PASS |
| 2 | `02_projects_team_bots.png` | `320x320` | PASS |
| 3 | `03_forms_onboarding.png` | `320x320` | PASS |
| 4 | `04_attribution_analytics.png` | `320x320` | PASS |
| 5 | `05_entry_policies.png` | `320x320` | PASS |
| 6 | `06_guard_fallback.png` | `320x320` | PASS |
| 7 | `07_decision_queue.png` | `320x320` | PASS |
| 8 | `08_override_applicant_status.png` | `320x320` | PASS |
| 9 | `09_post_restart_persistence.png` | `320x320` | PASS |
| 10 | `10_desktop_overview.png` | `1200x600` | PASS |

---

## 4. Wave 1 Local Preflight Verification

- `python -m py_compile docs/development/DEV-25-30-CLOSURE/run_integration.py`: **PASS** (`__pycache__` cleaned afterward).
- `ast.parse` + `python docs/development/DEV-25-30-CLOSURE/run_integration.py --help`: **PASS** (exit `0`).
- Direct cross-validation suite in `tempfile.TemporaryDirectory()` (`PYTHONDONTWRITEBYTECODE=1`) against `scripts/ci/run_functional_ci.py`:
  - `10/10` distinct PNG staging + `ci.stage_safe_screenshots` + `ci.audit_stage_dir` (`13` staged files), duplicate-hash rejection (`DUPLICATE_SCREENSHOT_HASH`), `tEXt`/`zTXt`/`iTXt` stripping, dimension/CRC/size checks: **PASS**.
  - `validate_integration_matrix_line`: verified `scenarios_passed == 10`, `restart_persisted=true`, `closure_ready=true`, and fail-closed rejection (`INVALID_INT25_30_MATRIX` / `PRIVATE_OUTPUT_WITHHELD`): **PASS**.
  - `classify_safe_failure` (`BROWSER_FAIL_C08_QUEUE`, `PANIC_INT_C04_...`, `TS2304_...`) + `contains_sensitive_output` + `verify_mini_app_dist` + `ci.validate_and_sanitize_summary` + `ci._evaluate_functional_pass`: **PASS**.
- LF-only (`0` CR) and `0` tabs verified on both deliverables: **PASS**.
