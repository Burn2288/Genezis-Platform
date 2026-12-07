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

---

## 4. Wave 4 Confirming CI Archival (`dev31-functional-03`, Run `47908822787`)

### 4.1 Confirming CI Run Provenance & Boundary Status

- **Confirming CI Run Label:** `dev31-functional-03`
- **Workflow:** `functional-test-ci.yml` (`conclusion=success`, `finished in 32.33s`)
- **GitHub Actions Run:** `47908822787` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/47908822787`)
- **Job ID:** `146940452914` (`isolated-ci-run`, `2026-12-07T20:13:25Z`..`2026-12-07T20:19:26Z`)
- **Verified Tested Source Commit:** `d2bf01e5f1810285651058268b4ab8568036f1f8`
- **Verified Tested Source Tree:** `ff90e272e79ca744066acc10717a374c06172464`
- **Runner:** `docs/development/DEV-31/run_functional.py` (unmodified in Wave 4; `0` code/test/runner edits)
- **Schemas:**
  - `docs/development/DEV-10/migrations/001_isolated_identity_session.sql`
  - `docs/development/DEV-11/migrations/001_isolated_mfa.sql`
- **Status:** `RUNNER_PASSED` / `FUNCTIONAL_SCENARIOS_PASSED` (`10/10` criteria `PASS`, `10/10` distinct PNGs verified, `preflight_ok=true`, `cleanup_ok=true`, `runner_exit=0`, `build_exit=0`, `test_exit=0`)
- **Truthful Governance & Boundary Flags:**
  - `GUI_NOT_RUN`: `false` (real headless Chromium CDP `Chrome/158.0.8127.88` + Node `v22.14.0` executed against `--release genezis-core` + isolated TLS `verify-full` PostgreSQL `16.8-alpine` across `SIGTERM` restart)
  - `TELEGRAM_LIVE_GUI_NOT_RUN`: `true` (vendored `telegram-web-app.js` + synthetic fixtures only; zero live Telegram Bot API calls)
  - `audit_2`: `NOT_REQUIRED_FOR_FUNCTIONAL_TEST`
  - `production_ready`: `false`
  - `achieved_level`: `NONE`

### 4.2 Official GitHub Actions Artifacts & Confirmed Toolchain

| Artifact | Artifact ID | Name | Zip Size (bytes) | Artifact Digest | URL |
|---|---|---|---|---|---|
| Functional bundle | `16100252545` | `genezis-ci-functional-dev31-functional-03-47908822787-1` | `3415` | `sha256:d138cde1ac7d9c1ae8f7bde6508845587888cdc3a14a38346e9e3435337cd685` | `https://github.com/Burn2288/Genezis-Platform/actions/runs/47908822787/artifacts/16100252545` |
| Screenshots bundle | `16099817493` | `genezis-ci-screenshots-dev31-functional-03-47908822787-1` | `725288` | `sha256:a89e9899a30f44eeec62a48b2edd363913d6da4ae9292979083aa2ec706a4008` | `https://github.com/Burn2288/Genezis-Platform/actions/runs/47908822787/artifacts/16099817493` |

| Tool | Exact Recorded Version |
|---|---|
| `rustc` | `rustc 1.85.0 (4d91de4e4 2025-02-17)` |
| `cargo` | `cargo 1.85.0 (d73d2caf9 2024-12-31)` |
| `python3` | `Python 3.12.16` |
| `node` | `v22.14.0` (SHA-256 verified pinned tarball) |
| `chrome` | `Chrome/158.0.8127.88` (real headless Chromium CDP) |
| `openssl` | `OpenSSL 3.0.13 30 Jan 2024` |
| `docker` | `Docker version 28.0.4, build b8034c0` (server `28.0.4`) |

### 4.3 Verified `DEV31_SPACES_MATRIX_JSON` Summary

```json
{"features":{"FC-SPACE-STARTER":"PASS","FC-SPACE-INTEREST":"PASS","FC-SPACE-REQUEST":"PASS","FC-SPACE-GRANT":"PASS","FC-SPACE-RESOURCE-GUARD":"PASS"},"restart_persisted":true,"scenarios_count":10,"matrix":{"c01_catalog_filters_topic_nav_tenant_isolation":"PASS","c02_starter_policy_stepup_replay_legacy_pin":"PASS","c03_member_interests_and_topic_nav_only":"PASS","c04_additional_vip_request_approval_and_topic_409":"PASS","c05_direct_grant_idempotency_rbac_honest_observation":"PASS","c06_grant_revoke_expire_cas_409_terminal_409":"PASS","c07_sanction_blocks_grant_and_onboarding_row3_pin":"PASS","c08_post_restart_pg_durability_and_mobile_320px":"PASS","c09_desktop_1280px_tab_focus_and_offline_banner":"PASS","c10_english_locale_clean_runtime_and_10_pngs":"PASS"}}
```

### 4.4 100% Parity Verification Checklist (13/13 Verbatim Files + `ARTIFACT_INDEX.json`)

- **13/13 Verbatim CI Files:** 1:1 byte-length and SHA-256 parity across GitHub Actions download, archived repo files, `CI_RUN_MANIFEST.json`, and `functional.stdout.txt` (`0` differences).
- **Text/JSON Hygiene:** LF-only (`0` CR, `0` TABs), `0` secret/PII leak matches across all archived files.
- **10/10 PNG Integrity:** Valid magic/IHDR/IDAT/IEND/CRC-32, `0` disallowed `tEXt`/`zTXt`/`iTXt` chunks, `10/10` distinct SHA-256 hashes, `743,230` B total PNG payload (`750,317` B total across all 13 verbatim CI files).
- **Code & Runner Invariance:** `0` changes outside `docs/development/DEV-31/ci/dev31-functional-03/**` and `docs/development/DEV-31/stream-10/REPORT.md`.

### 4.5 Exact Checksums (`docs/development/DEV-31/ci/dev31-functional-03/`)

#### Functional Files (`3/3`, Clean LF, Verbatim)

| File | Bytes | SHA-256 (CI Download == Archived Repo File) |
|---|---:|---|
| `CI_RUN_MANIFEST.json` | `3861` | `040b7b83328fb3cb2ab329811581c5ea51d276d8865a8b117b0c7c954e8115da` |
| `RESULT_SUMMARY.json` | `536` | `c0a35304abebdf8210dc1a08a8b16b94b6ca6080b0763310f79f041304abf575` |
| `functional.stdout.txt` | `2690` | `914165725ca963c88a0842a2b98eac1331dde3cfa7af553f170aca06a2097926` |
| `ARTIFACT_INDEX.json` (index metadata) | `4055` | `46cb3f678e4fe757fcb8e7340b6a70400f9e410ea91ad0ec9e74a41cd77b713e` |

#### Original Chromium PNG Screenshots (`screenshots/`, `10/10` Distinct Hashes, `743,230` Bytes Total)

| # | Filename | Dimensions | Bytes | SHA-256 (Manifest == Artifact == Repo == Stdout) |
|---|---|---|---:|---|
| 1 | `01_spaces_catalog.png` | `390x844` | `73880` | `07194d26d0da17428221a9ce53f548d086764adf79e4ff977b032b2ebea6ac93` |
| 2 | `02_starter_policy_publish.png` | `390x844` | `81628` | `3a2a3116e77b4b54cb498f8b8f0b08bbae4945398f9e81f7bcc183ef2e7b5956` |
| 3 | `03_interests_and_topic_nav.png` | `390x844` | `64485` | `1cc62ba134a9e963e6706d01d80b279c5602857d305e77a809769443b4faf0ec` |
| 4 | `04_additional_space_request.png` | `390x844` | `74799` | `e11ed7c3026b844ac18020e4f523a28ef99afe2be01359b9942ab1a68f9c8e57` |
| 5 | `05_grant_issued.png` | `390x844` | `74541` | `1708eb02121e75903fc20a7534c091bbdcb7a9957ef96ab5293204697e1c0ddf` |
| 6 | `06_grant_revoked_expired.png` | `390x844` | `76612` | `1dfca1d9d7c1bdd72ede2d4a2185ab127aebf84997b4aef9ab24af974adb3d19` |
| 7 | `07_onboarding_grant_status.png` | `390x844` | `80602` | `be36fb7b33a01c6cbbf2e320dc26dd7bce8d08aaad3d93a88cc385634f8f0857` |
| 8 | `08_mobile_320px.png` | `320x640` | `52683` | `672b80f35eb19600eab5e41f1d1168577722ea1606294aa26203aea0c98b1b83` |
| 9 | `09_desktop_spaces.png` | `1280x800` | `93979` | `cbdd87476c7e6bba4fdd7911e40d0dbad418e154ddb56d7b8adb4c7b756e8145` |
| 10 | `10_english_spaces.png` | `390x844` | `70021` | `4154883811daea697ae0a02dec4720b7e623bc05f7407b247e3c402a202cf1d3` |
