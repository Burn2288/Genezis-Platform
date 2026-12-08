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

---

## 5. Wave 4 Confirming CI Archival (`dev31-36-integration-03`, Run `48093455181`)

### 5.1 Confirming CI Run Provenance & Boundary Status

- **Confirming CI Run Label:** `dev31-36-integration-03`
- **Workflow:** `functional-test-ci.yml` (`conclusion=success`, `finished in 35.01s`)
- **GitHub Actions Run:** `48093455181` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/48093455181`)
- **Job ID:** `147573072580` (`isolated-ci-run`, `2026-12-08T15:25:57Z`..`2026-12-08T15:35:13Z`)
- **Verified Tested Source Commit:** `1f373a9b084640cc1b4ed06ac48ce25681f545b8`
- **Verified Tested Source Tree:** `4c1e37fe296cfc904599fb1addb5c758a7971bc8`
- **Runner:** `docs/development/DEV-31-36-CLOSURE/run_integration.py` (unmodified in Wave 4; `0` code/test/runner edits)
- **Schemas:**
  - `docs/development/DEV-10/migrations/001_isolated_identity_session.sql`
  - `docs/development/DEV-11/migrations/001_isolated_mfa.sql`
- **Status:** `RUNNER_PASSED` / `FUNCTIONAL_SCENARIOS_PASSED` (`10/10` criteria `PASS`, `10/10` distinct PNGs verified, `STAND01_LIFECYCLE_VERIFIED=PASS`, `preflight_ok=true`, `cleanup_ok=true`, `runner_exit=0`, `build_exit=0`, `test_exit=0`)
- **Truthful Governance & Boundary Flags:**
  - `GUI_NOT_RUN`: `false` (real headless Chromium CDP `Chrome/158.0.8127.88` + Node `v22.14.0` executed against `--release genezis-core` + isolated TLS `verify-full` PostgreSQL `16.8-alpine` across `SIGTERM` restart, plus live Linux `STAND-01` `START -> RESTART -> RESET -> STOP`)
  - `TELEGRAM_LIVE_GUI_NOT_RUN`: `true` (vendored `telegram-web-app.js` + synthetic fixtures only; zero live Telegram Bot API calls)
  - `audit_2`: `NOT_REQUIRED_FOR_FUNCTIONAL_TEST`
  - `production_ready`: `false`
  - `achieved_level`: `NONE`

### 5.2 Official GitHub Actions Artifacts & Confirmed Toolchain

| Artifact | Artifact ID | Name | Zip Size (bytes) | Artifact Digest | URL |
|---|---|---|---|---|---|
| Functional bundle | `16183481265` | `genezis-ci-functional-dev31-36-integration-03-48093455181-1` | `3333` | `sha256:2930c0865e116de9dcfd0155bd8c647ca30c5b131427e0455f55fe26c2382ad1` | `https://github.com/Burn2288/Genezis-Platform/actions/runs/48093455181/artifacts/16183481265` |
| Screenshots bundle | `16182867314` | `genezis-ci-screenshots-dev31-36-integration-03-48093455181-1` | `742410` | `sha256:455f18cc52d7ee038c95265676815878c72a88311785f3aa384d71b8b9e71389` | `https://github.com/Burn2288/Genezis-Platform/actions/runs/48093455181/artifacts/16182867314` |

| Tool | Exact Recorded Version |
|---|---|
| `rustc` | `rustc 1.85.0 (4d91de4e4 2025-02-17)` |
| `cargo` | `cargo 1.85.0 (d73d2caf9 2024-12-31)` |
| `python3` | `Python 3.12.16` |
| `node` | `v22.14.0` (SHA-256 verified pinned tarball) |
| `chrome` | `Chrome/158.0.8127.88` (real headless Chromium CDP) |
| `openssl` | `OpenSSL 3.0.13 30 Jan 2024` |
| `docker` | `Docker version 28.0.4, build b8034c0` (server `28.0.4`) |

### 5.3 Verified `INT31_36_MATRIX_JSON` & `STAND-01` Proof

```json
{"scenarios_passed":10,"restart_persisted":true,"closure_ready":true,"dev_range":"DEV-31..DEV-36","matrix":{"c01_core_miniapp_roles_projects_team":"PASS","c02_communities_forms_analytics_queue":"PASS","c03_starter_spaces_grants":"PASS","c04_member_migration":"PASS","c05_manual_moderation_signals":"PASS","c06_simple_advanced_rule_editors":"PASS","c07_antispam_profanity_flood_raid":"PASS","c08_support_appeals_op_jit":"PASS","c09_profile_handle_plans_quotas":"PASS","c10_post_restart_desktop_en_clean":"PASS"}}
```

- `STAND01_LIFECYCLE_VERIFIED=PASS`: live Linux CI verified `START_TEST_STAND.sh` (detached `core.pid` alive, `/health/live`, `/health/ready`, `/app/` == 200, synthetic auth across `owner`/`moderator`/`member`/`privacy_agent`, demo seed present + persistence marker created) -> `RESTART_TEST_STAND.sh` (marker persisted across restart) -> `RESET_TEST_STAND.sh` (marker cleared & clean demo seed restored) -> `STOP_TEST_STAND.sh` (core & PG stopped cleanly).

### 5.4 100% Parity Verification Checklist (13/13 Verbatim Files + `ARTIFACT_INDEX.json`)

- **13/13 Verbatim CI Files:** 1:1 byte-length and SHA-256 parity across `ci-48093455181` scratch source, archived repo files, `CI_RUN_MANIFEST.json`, and `functional.stdout.txt` (`0` differences; verbatim files never rewritten).
- **Text/JSON Hygiene:** `ARTIFACT_INDEX.json` validated with `python -m json.tool`, LF-only (`0` CR, `0` TABs) on `ARTIFACT_INDEX.json` and `stream-10/REPORT.md`, `0` secret/PII leak matches across all archived files.
- **10/10 PNG Integrity:** Valid magic/IHDR/IDAT/IEND/CRC-32, `0` disallowed `tEXt`/`zTXt`/`iTXt` chunks, `10/10` distinct SHA-256 hashes, `10_post_restart_desktop.png` verified `1280x800`, `768,300` B total PNG payload (`775,322` B total across all 13 verbatim CI files).
- **Code & Runner Invariance:** `0` changes outside `docs/development/DEV-31-36-CLOSURE/ci/dev31-36-integration-03/**` and `docs/development/DEV-31-36-CLOSURE/stream-10/REPORT.md`.

### 5.5 Exact Checksums (`docs/development/DEV-31-36-CLOSURE/ci/dev31-36-integration-03/`)

#### Functional Files (`3/3` Verbatim + `ARTIFACT_INDEX.json`, Clean LF)

| File | Bytes | SHA-256 (Source Artifact == Archived Repo File) |
|---|---:|---|
| `CI_RUN_MANIFEST.json` | `3886` | `1a284494c50791fd6647f7969167a86732a10ee8704a4fe23a806609779e0deb` |
| `RESULT_SUMMARY.json` | `536` | `6340e1395cbbd14b1d53469bb123fa9813cf4c2c3d87f6556951e37deef9676e` |
| `functional.stdout.txt` | `2600` | `77640dac763a2a1452380deb6974f6cc48bde89da3c3b4428b40a830976695a4` |
| `ARTIFACT_INDEX.json` (index metadata) | `4088` | `fa991429750d8201cbfecc29250168c5787f1fd124e87336fcdeb1b81cb1ffe3` |

#### Original Chromium PNG Screenshots (`screenshots/`, `10/10` Distinct Hashes, `768,300` Bytes Total)

| # | Filename | Dimensions | Bytes | SHA-256 (Manifest == Artifact == Repo == Stdout) |
|---|---|---|---:|---|
| 1 | `01_roles_projects_team.png` | `390x844` | `71215` | `92e66c0942865cf92a6741d3502f61ff034a1671164fcfed280d053265c0dcdb` |
| 2 | `02_forms_analytics_queue.png` | `390x844` | `66531` | `6afc313eeabe88a7089b708ee44f8b7d03ae12508d3aa5c8559457049e07cf27` |
| 3 | `03_spaces_grants.png` | `390x844` | `67374` | `406d3cac4ac1f40c097fcd5506870fa0c0921d3e19de3c941ac0def5e1eeca9f` |
| 4 | `04_migration_workflow.png` | `390x844` | `69114` | `e4ede7db35dc5bac5f45251e923d819a29fcdf65933db9bcab3c86e8cc71f286` |
| 5 | `05_moderation_signals.png` | `390x844` | `74052` | `068114a4cba43e6f7f4383739cdcbe5214eae776d98f1ae2c5a55a6010e47e5d` |
| 6 | `06_rules_editor.png` | `390x844` | `76575` | `ccce038d93fcd598de34b9339d8d362b98c0e6a5f3dd2e77b595ab2d1d6c31dc` |
| 7 | `07_protection_detectors.png` | `390x844` | `73558` | `fe10af2b19d3d596b1f89f18b29a37571f0e0bb8fbba9419684964f5f2ffe676` |
| 8 | `08_support_appeals_op_jit.png` | `390x844` | `70725` | `958b7c567f99da995716e8a2bc66d35d7afa8bc50a8086139fc5488658bb99f0` |
| 9 | `09_profile_handle_plans.png` | `390x844` | `82083` | `a126980e13f2c092b1e74ad161b7be5d9782be21425c546e1187c1582f6c53b0` |
| 10 | `10_post_restart_desktop.png` | `1280x800` | `117073` | `c2224e2f0549c23929a56f967c9c25ae5d5c110656bdeea084cdbdce7be9b132` |
