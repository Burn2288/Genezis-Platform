# DEV-31–36 Closure & `STAND-01` — Stream 10 Wave 1 Preflight Runner Report

## 1. Wave 1 Scope & Status

- **Stream:** `s10` (CI Integration & `STAND-01` Lifecycle Runner, Visual Evidence & Delivery Integrity)
- **Branch:** `s10-closure36`
- **Base Commit (`WAVE0_SHA`):** `52e933b3645246468fc72c8f8ca966923615fbb0` (tree `37a30a77f08461ea3dafef844f2a9d95d8cbbf50`)
- **Wave 1 Status:** `PREFLIGHT_RUNNER_READY` (Linux CI execution pending Wave 1–2 merge & official GitHub Actions `functional-test-ci.yml` run)
- **Exclusive Files Authored:**
  1. `docs/development/DEV-31-36-CLOSURE/run_integration.py`
  2. `docs/development/DEV-31-36-CLOSURE/stream-10/REPORT.md`
- **Governance & Boundary Preservation:**
  - `active_level`: `FUNCTIONAL_TEST`
  - `audit_2`: `NOT_REQUIRED_FOR_FUNCTIONAL_TEST`
  - `GUI_NOT_RUN`: `false` on successful real headless Chromium CDP execution (`not gui_executed`)
  - `TELEGRAM_LIVE_GUI_NOT_RUN`: `true` (enforced in stdout validation & result payload; vendored `telegram-web-app.js` + synthetic fixtures only)
  - `production_ready`: `false`
  - `achieved_level`: `NONE`
  - Protected paths (`docs/d2/v2/**`, `.github/**`, `scripts/ci/**`, `Cargo.*`, `apps/mini-app/package*.json`, `vendor/**`, `crates/secret_resolver/**`, `docs/development/DEV-01..35/**`, `docs/development/DEV-25-30-CLOSURE/**`, `docs/auditor/**`, `main`): `0` changes

---

## 2. Runner Contract (`docs/development/DEV-31-36-CLOSURE/run_integration.py`)

Modeled cleanly on `DEV-25-30-CLOSURE/run_integration.py` and `DEV-36/run_functional.py`, strictly conforming to `scripts/ci/run_functional_ci.py` (`SUMMARY_ALLOWED_KEYS`, CLI flags `--repo`, `--output`/`--output-dir`, `--schema`, `--source`, `--tree`, `--run-once`, PNG hygiene, secret redaction):

### Build Steps (`build_steps`)
1. `npm-ci`: pinned Node `v22.14.0` (`69b09dba5c8dcb05c4e4273a4340db1005abeafe3927efda2bc5b249e80437ec`), `npm ci --engine-strict`
2. `tsc-check`: `npx --no-install tsc --noEmit`
3. `npm-build`: `npm run build` + `verify_mini_app_dist` (vendored `telegram-web-app.js` `127770` B SHA-256 `baa788a6f686f4238db1b82ce8e76470930af7411b18b521ebb95a2c1480a267`, `0` `.map`)
4. `unit-workspace-lib`: `cargo +1.85.0 test --locked --workspace --lib`
5. `build-core`: `cargo +1.85.0 build --locked --release --bin genezis-core --message-format=json`
6. `smoke-compile-all`: `--locked --no-run -p genezis-runtime --test dev25_functional .. --test dev36_functional --features dev07-isolated-harness` (all 12 suites)
7. `build-dev31-36-integration`: `--locked --no-run -p genezis-runtime --test dev31_36_integration --features dev07-isolated-harness --message-format=json`
8. `build-stand01-provision`: `--locked --no-run -p genezis-runtime --test stand01_provision --features dev07-isolated-harness --message-format=json`

### Stage `dev31-36-integration`
- Disposable TLS `verify-full` PostgreSQL `16.8-alpine` (`int_dev31_36_core`), dual `INT31_36_*` + `INT31_36_TEST_*` env vars (`E2E_SCRIPT=apps/mini-app/e2e/dev31_36_integration_browser.mjs`).
- Asserts `INT31_36_CRITERION_01=PASS` .. `INT31_36_CRITERION_10=PASS`, single-line `INT31_36_MATRIX_JSON` (`scenarios_passed/scenarios_count == 10`, `restart_persisted == true`, `closure_ready == true`, `>= 10` passing matrix entries), `TELEGRAM_LIVE_GUI_NOT_RUN=true`.
- Validates & stages exact 10 distinct clean PNG screenshots (`0` `tEXt`/`zTXt`/`iTXt` chunks):
  1. `01_roles_projects_team.png` (`>= 320x320`)
  2. `02_forms_analytics_queue.png` (`>= 320x320`)
  3. `03_spaces_grants.png` (`>= 320x320`)
  4. `04_migration_workflow.png` (`>= 320x320`)
  5. `05_moderation_signals.png` (`>= 320x320`)
  6. `06_rules_editor.png` (`>= 320x320`)
  7. `07_protection_detectors.png` (`>= 320x320`)
  8. `08_support_appeals_op_jit.png` (`>= 320x320`)
  9. `09_profile_handle_plans.png` (`>= 320x320`)
  10. `10_post_restart_desktop.png` (`>= 1200x600`)
- Removes `int_dev31_36_core` PG container cleanly prior to `stand01-lifecycle`.

### Stage `stand01-lifecycle` (Live Linux Execution)
- Isolated `STAND01_DIR = private / f'genezis-stand01-ci-{suffix}'`, `STAND01_PG_CONTAINER = f'genezis-stand01-pg-{suffix}'`, `STAND01_PORT=8080`, `STAND01_PG_PORT=55432`, `STAND01_SKIP_BUILD=1`, `STAND01_CORE_BIN`, `STAND01_PROVISION_BIN`, `STAND01_NODE_BIN`, `STAND01_ALLOW_RESET_ANY=1`.
- Executes full lifecycle:
  1. `bash scripts/test_stand/START_TEST_STAND.sh`: verifies `core.pid` alive after script returns, `GET /health/live == 200`, `/health/ready == 200`, `/app/ == 200`, synthetic auth (`POST /v2/testing/synthetic-entry` + `CR-02.session.establish.v1`) across `owner`, `moderator`, `member`, `privacy_agent`, seeded demo ticket presence, and marker ticket creation via `CR-11.ticket.create.v1`.
  2. `bash scripts/test_stand/RESTART_TEST_STAND.sh`: verifies new `core.pid` alive, `/health/ready == 200`, and marker ticket persisted across restart.
  3. `bash scripts/test_stand/RESET_TEST_STAND.sh`: verifies new `core.pid` alive, `/health/ready == 200`, marker ticket cleared, and clean seeded demo ticket restored.
  4. `bash scripts/test_stand/STOP_TEST_STAND.sh`: verifies `core.pid` absent / process stopped and PG container absent.
- `finally` unconditionally invokes `STOP_TEST_STAND.sh --purge` + `docker rm -f -v <pg_name>` for guaranteed `cleanup_ok=true`.
- Scans all `STAND-01` script outputs against `contains_sensitive_output` (including harvested `pg_pass.txt` and `adapter.json` token) and enriches `functional.stdout.txt` with `INT31_36_SCREENSHOT` lines, `STAND01_LIFECYCLE_VERIFIED=PASS`, and `TELEGRAM_LIVE_GUI_NOT_RUN=true`.

---

## 3. Local Static Preflight Verification

- `python -m py_compile docs/development/DEV-31-36-CLOSURE/run_integration.py`: PASS (`__pycache__` cleaned)
- `ast.parse` on `docs/development/DEV-31-36-CLOSURE/run_integration.py`: PASS
- `python docs/development/DEV-31-36-CLOSURE/run_integration.py --help`: PASS (all `scripts/ci/run_functional_ci.py` CLI flags verified)
- Smoke tests on `validate_integration_matrix_line`, `enrich_verified_stdout` (`STAND01_LIFECYCLE_VERIFIED=PASS`), `classify_safe_failure` (`INT31_36_BROWSER_FAIL`, `STAND01_*`, `TS\d+`), `contains_sensitive_output`, and LF-only (`0` CR, `0` TABs, trailing LF) on both authored files: PASS

---

## 4. Targeted Diagnostic Hardening (`#671`)

- Updated `run_stand01_lifecycle::run_stand_script` in `docs/development/DEV-31-36-CLOSURE/run_integration.py` to execute scripts with `check=False`, harvest secrets and enforce `contains_sensitive_output`, and classify non-zero exits into bounded safe tags `STAND01_{STEP_TAG}_{SUBTAG}_RC_{RC}` (`PG`, `SEED`, `PROVISION`, `CORE_START`, `FAIL`).
- Updated the `finally:` cleanup block in `run_stand01_lifecycle` to call `subprocess.run(...)` directly (instead of `command(...)`) so `stage`, `last_cmd_stdout`, and `last_cmd_stderr` from any failing `STAND-01` step are preserved intact for `RESULT_SUMMARY.json` diagnostics.
