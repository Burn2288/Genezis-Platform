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

---

## 4. Wave 4 Confirming CI Archival (`dev36-functional-06`, Run `48074003330`)

### 4.1 Confirming CI Run Provenance & Boundary Status

- **Confirming CI Run Label:** `dev36-functional-06`
- **Workflow:** `functional-test-ci.yml` (`conclusion=success`, `finished in 34.89s`)
- **GitHub Actions Run:** `48074003330` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/48074003330`)
- **Job ID:** `147504034346` (`isolated-ci-run`, `2026-12-08T13:47:36Z`..`2026-12-08T13:55:42Z`)
- **Verified Tested Source Commit:** `5709af8c2c622d38fa6f493067d11dcefc9d14b9`
- **Verified Tested Source Tree:** `445f51c8505c985027c4d7f8b6a7df1c822c8e0b`
- **Runner:** `docs/development/DEV-36/run_functional.py` (unmodified in Wave 4; `0` code/test/runner edits)
- **Schemas:**
  - `docs/development/DEV-10/migrations/001_isolated_identity_session.sql`
  - `docs/development/DEV-11/migrations/001_isolated_mfa.sql`
- **Status:** `RUNNER_PASSED` / `FUNCTIONAL_SCENARIOS_PASSED` (`10/10` criteria `PASS`, `24/24` features `PASS`, `10/10` distinct PNGs verified, `preflight_ok=true`, `cleanup_ok=true`, `runner_exit=0`, `build_exit=0`, `test_exit=0`)
- **Truthful Governance & Boundary Flags:**
  - `GUI_NOT_RUN`: `false` (real headless Chromium CDP `Chrome/158.0.8127.88` + Node `v22.14.0` executed against `--release genezis-core` + isolated TLS `verify-full` PostgreSQL `16.8-alpine` across `SIGTERM` restart)
  - `TELEGRAM_LIVE_GUI_NOT_RUN`: `true` (vendored `telegram-web-app.js` + synthetic fixtures only; zero live Telegram Bot API calls)
  - `audit_2`: `NOT_REQUIRED_FOR_FUNCTIONAL_TEST`
  - `production_ready`: `false`
  - `achieved_level`: `NONE`

### 4.2 Official GitHub Actions Artifacts & Confirmed Toolchain

| Artifact | Artifact ID | Name | Zip Size (bytes) | Artifact Digest | URL |
|---|---|---|---|---|---|
| Functional bundle | `16174358136` | `genezis-ci-functional-dev36-functional-06-48074003330-1` | `3754` | `sha256:fac729f8372d15a10a06650ac525548ded1e0490e6ba56568541d5a2f1145b3d` | `https://github.com/Burn2288/Genezis-Platform/actions/runs/48074003330/artifacts/16174358136` |
| Screenshots bundle | `16174296812` | `genezis-ci-screenshots-dev36-functional-06-48074003330-1` | `755096` | `sha256:487d744f97fb94fa2900c55e7ec2cb78b5914a08c5a00005c61ea052d2475d6b` | `https://github.com/Burn2288/Genezis-Platform/actions/runs/48074003330/artifacts/16174296812` |

| Tool | Exact Recorded Version |
|---|---|
| `rustc` | `rustc 1.85.0 (4d91de4e4 2025-02-17)` |
| `cargo` | `cargo 1.85.0 (d73d2caf9 2024-12-31)` |
| `python3` | `Python 3.12.16` |
| `node` | `v22.14.0` (SHA-256 verified pinned tarball) |
| `chrome` | `Chrome/158.0.8127.88` (real headless Chromium CDP) |
| `openssl` | `OpenSSL 3.0.13 30 Jan 2024` |
| `docker` | `Docker version 28.0.4, build b8034c0` (server `28.0.4`) |

### 4.3 Verified `DEV36_PORTAL_MATRIX_JSON` Summary (`24/24` Features, `8/8` Invariants)

```json
{"features":{"FC-SUPPORT-CREATE":"PASS","FC-SUPPORT-LIST":"PASS","FC-SUPPORT-ASSIGN":"PASS","FC-SUPPORT-REPLY":"PASS","FC-SUPPORT-ESCALATE":"PASS","FC-SUPPORT-CLOSE":"PASS","FC-SUPPORT-REOPEN":"PASS","FC-SUPPORT-APPEAL":"PASS","FC-SUPPORT-HOURS":"PASS","FC-DIAG-CASE-LINK":"PASS","FC-OP-JIT":"PASS","FC-PROFILE-CREATE":"PASS","FC-PROFILE-READ":"PASS","FC-PROFILE-UPDATE":"PASS","FC-PROFILE-PUBLISH":"PASS","FC-PROFILE-WITHDRAW":"PASS","FC-PROFILE-DELETE":"PASS","FC-HANDLE-AVAILABILITY":"PASS","FC-HANDLE-CLAIM":"PASS","FC-HANDLE-RELEASE":"PASS","FC-HANDLE-REISSUE":"PASS","FC-PLAN-ENTITLEMENT":"PASS","FC-PLAN-QUOTA":"PASS","FC-PLAN-CHANGE":"PASS"},"support_visibility_isolated":true,"appeal_measure_isolated":true,"op_jit_independent_verified":true,"profile_uid_separated":true,"handle_reissue_generation_verified":true,"plan_downgrade_preserved":true,"entitlement_no_admin_escalation":true,"restart_persisted":true,"scenarios_count":10,"matrix":{"c01_delivery_csp_deeplinks_support_workspace_and_rbac":"PASS","c02_support_ticket_lifecycle_internal_isolation_and_cas_reopen":"PASS","c03_appeal_submission_and_measure_isolated_review":"PASS","c04_diag_link_op_case_independent_jit_redacted_read_and_revoke":"PASS","c05_voluntary_profile_uid_separation_minimization_withdraw_delete":"PASS","c06_global_handle_availability_claim_quarantine_stepup_reissue_gen2":"PASS","c07_freemium_plans_quotas_stepup_downgrade_and_pg_restart_durability":"PASS","c08_mobile_320px_zero_overflow_touch_targets_all_portal_views":"PASS","c09_desktop_1280px_tab_focus_and_offline_banner_recovery":"PASS","c10_english_locale_clean_runtime_zero_leaks_and_10_distinct_pngs":"PASS"}}
```

### 4.4 100% Parity Verification Checklist (13/13 Verbatim Files + `ARTIFACT_INDEX.json`)

- **13/13 Verbatim CI Files:** 1:1 byte-length and SHA-256 parity across `ci-48074003330` source files, archived repo files, `CI_RUN_MANIFEST.json`, and `functional.stdout.txt` (`0` differences).
- **Text/JSON Hygiene:** LF-only (`0` CR, `0` TABs), valid UTF-8, valid JSON, `0` secret/PII leak matches across all archived files.
- **10/10 PNG Integrity:** Valid magic/IHDR/IDAT/IEND/CRC-32, `0` disallowed `tEXt`/`zTXt`/`iTXt` chunks, `10/10` distinct SHA-256 hashes, `08_mobile_320px.png` verified `320x640` (`width == 320`), `09_desktop_portal.png` verified `1280x800`, `778,569` B total PNG payload (`786,549` B total across all 13 verbatim CI files).
- **Code & Runner Invariance:** `0` changes outside `docs/development/DEV-36/ci/dev36-functional-06/**` and `docs/development/DEV-36/stream-10/REPORT.md`.

### 4.5 Exact Checksums (`docs/development/DEV-36/ci/dev36-functional-06/`)

#### Functional Files (`3/3` Verbatim + `ARTIFACT_INDEX.json`, Clean LF)

| File | Bytes | SHA-256 (Source Artifact == Archived Repo File) |
|---|---:|---|
| `CI_RUN_MANIFEST.json` | `3814` | `606aaade20a1a2ae0812e27641fdb0f34c4df869205f1f6f7e1799b4552b0adf` |
| `RESULT_SUMMARY.json` | `536` | `8607b96fdedba5b4160abc10e56d2296c1a20a3f3a500087822ffddf61459a6e` |
| `functional.stdout.txt` | `3630` | `fe2ec0aec50a0df65922180b7ab1f3fe0c54992a8db22141b4cd7b369b16ae7c` |
| `ARTIFACT_INDEX.json` (index metadata) | `3946` | `e35a9d91c74250689caae9b9d42c311976be3d0498e951f3b0bd6ffc48dae179` |

#### Original Chromium PNG Screenshots (`10/10` Distinct Hashes, `778,569` Bytes Total)

| # | Filename | Dimensions | Bytes | SHA-256 (Manifest == Artifact == Repo == Stdout) |
|---|---|---|---:|---|
| 1 | `01_support_workspace.png` | `390x844` | `71955` | `e4feef56350a431eed802fc9f583eec2abbd9cecd44ab2061f5432444546103f` |
| 2 | `02_support_lifecycle.png` | `390x844` | `70253` | `5a432b6bd1ae8c84196cac6c86d80674f5225104118aa08a871a721015234b3c` |
| 3 | `03_support_appeal.png` | `390x844` | `70006` | `c00c0281a8e43b7bf092c7edc34d128fd1bcd5223249554414e59ec980679a10` |
| 4 | `04_op_case_diagnostics.png` | `390x844` | `74115` | `90505b1ae3c7a7ed17421e51726388a42c2083b5f141a1ee63a1cae48d62f442` |
| 5 | `05_profile_privacy.png` | `390x844` | `73840` | `fe9133e19cf3d1601e4d6843beb1c3ff66fa702317fb8fade53882f9f66ff2ef` |
| 6 | `06_handle_registry.png` | `390x844` | `79786` | `0a0976dafc1bdfb2eb3d2175b9f0540c54a9daa35347918cdf95d1206b06e121` |
| 7 | `07_plans_entitlements.png` | `390x844` | `82083` | `a126980e13f2c092b1e74ad161b7be5d9782be21425c546e1187c1582f6c53b0` |
| 8 | `08_mobile_320px.png` | `320x640` | `52543` | `a31a215ab4d96757d78a0a1bd6e944e8389617de9c2047feafd0cbf6efbdf238` |
| 9 | `09_desktop_portal.png` | `1280x800` | `121261` | `b95fd5877a9a6163160e1003a1e274fdbb3a9351dafc6141d5ecb29d6f078e9c` |
| 10 | `10_english_portal.png` | `390x844` | `82727` | `1e82c5ea7db2cf7e558127804600c6ee533c88d3bb5c01bf5677da9889359362` |
