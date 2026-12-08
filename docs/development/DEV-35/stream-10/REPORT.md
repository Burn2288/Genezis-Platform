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

---

## 4. Wave 4 Confirming CI Archival (`dev35-functional-04`, Run `48047751705`)

### 4.1 Confirming CI Run Provenance & Boundary Status

- **Confirming CI Run Label:** `dev35-functional-04`
- **Workflow:** `functional-test-ci.yml` (`conclusion=success`, `finished in 38.08s`)
- **GitHub Actions Run:** `48047751705` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/48047751705`)
- **Job ID:** `147413225004` (`isolated-ci-run`, `2026-12-08T11:14:22Z`..`2026-12-08T11:20:59Z`)
- **Verified Tested Source Commit:** `375d51c9d7665adb6d1081a687cf5a80b161329b`
- **Verified Tested Source Tree:** `9befb90a049f5e79bd69a852ac7318bbc37aaf21`
- **Runner:** `docs/development/DEV-35/run_functional.py` (unmodified in Wave 4; `0` code/test/runner edits)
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
| Functional bundle | `16161972227` | `genezis-ci-functional-dev35-functional-04-48047751705-1` | `3474` | `sha256:875085c77e93c6d1ca3813dfb57c255c61711a48d65ddaf0a1e280dec7216855` | `https://github.com/Burn2288/Genezis-Platform/actions/runs/48047751705/artifacts/16161972227` |
| Screenshots bundle | `16161564889` | `genezis-ci-screenshots-dev35-functional-04-48047751705-1` | `793947` | `sha256:c894c5c29aea12dfff92b2f819849a51e9fa2e03faf52dcfa61a1f9a2f9b75d5` | `https://github.com/Burn2288/Genezis-Platform/actions/runs/48047751705/artifacts/16161564889` |

| Tool | Exact Recorded Version |
|---|---|
| `rustc` | `rustc 1.85.0 (4d91de4e4 2025-02-17)` |
| `cargo` | `cargo 1.85.0 (d73d2caf9 2024-12-31)` |
| `python3` | `Python 3.12.16` |
| `node` | `v22.14.0` (SHA-256 verified pinned tarball) |
| `chrome` | `Chrome/158.0.8127.88` (real headless Chromium CDP) |
| `openssl` | `OpenSSL 3.0.13 30 Jan 2024` |
| `docker` | `Docker version 28.0.4, build b8034c0` (server `28.0.4`) |

### 4.3 Verified `DEV35_DETECTORS_MATRIX_JSON` Summary

```json
{"features":{"FC-MOD-ANTI-SPAM":"PASS","FC-MOD-ANTI-PROFANITY":"PASS","FC-MOD-ANTI-FLOOD":"PASS","FC-MOD-NEWCOMER-RAID":"PASS"},"anti_spam_exception_verified":true,"anti_profanity_locale_isolated":true,"anti_flood_sliding_verified":true,"rolling_24h_suppression_verified":true,"newcomer_raid_expiry_verified":true,"restart_persisted":true,"scenarios_count":10,"matrix":{"c01_protection_workspace_nonclaim_and_rbac":"PASS","c02_anti_spam_match_exceptions_false_positive_cas_409":"PASS","c03_anti_profanity_ru_en_locale_isolation_and_quoted_exempt":"PASS","c04_anti_flood_sliding_window_dedup_edit_clock_unsafe_privacy":"PASS","c05_rolling_24h_suppression_midnight_crossing":"PASS","c06_newcomer_raid_stepup_expiry_dedup_unknown_replay_409":"PASS","c07_post_restart_pg_durability_and_audit_log":"PASS","c08_mobile_320px_zero_overflow_touch_targets":"PASS","c09_desktop_1280px_tab_focus_and_offline_banner":"PASS","c10_english_locale_clean_runtime_and_10_pngs":"PASS"}}
```

### 4.4 100% Parity Verification Checklist (13/13 Verbatim Files + `ARTIFACT_INDEX.json`)

- **13/13 Verbatim CI Files:** 1:1 byte-length and SHA-256 parity across GitHub Actions download, archived repo files, `CI_RUN_MANIFEST.json`, and `functional.stdout.txt` (`0` differences).
- **Text/JSON Hygiene:** LF-only (`0` CR, `0` TABs), `0` secret/PII leak matches across all archived files.
- **10/10 PNG Integrity:** Valid magic/IHDR/IDAT/IEND/CRC-32, `0` disallowed `tEXt`/`zTXt`/`iTXt` chunks, `10/10` distinct SHA-256 hashes, `08_mobile_320px.png` verified `320x640` (`width == 320`), `09_desktop_protection.png` verified `1280x800`, `817,484` B total PNG payload (`824,834` B total across all 13 verbatim CI files).
- **Code & Runner Invariance:** `0` changes outside `docs/development/DEV-35/ci/dev35-functional-04/**` and `docs/development/DEV-35/stream-10/REPORT.md`.

### 4.5 Exact Checksums (`docs/development/DEV-35/ci/dev35-functional-04/`)

#### Functional Files (`3/3` Verbatim + `ARTIFACT_INDEX.json`, Clean LF)

| File | Bytes | SHA-256 (CI Download == Archived Repo File) |
|---|---:|---|
| `CI_RUN_MANIFEST.json` | `3904` | `bc56050839951747f2c7d819300de496de77871f656027b21dd605a7852905f1` |
| `RESULT_SUMMARY.json` | `536` | `5c734615c4079f6341b329988f3c9415568ce36c4734753423766938663a19fb` |
| `functional.stdout.txt` | `2910` | `23dbae83a277029aa3edcd63b329d00c98257c85808c501a89926e9752cb6b59` |
| `ARTIFACT_INDEX.json` (index metadata) | `4077` | `0dac61dcbfd7bdbf292337d8f9091f3b88b2c5afac408db9515a52cb3a9b88d6` |

#### Original Chromium PNG Screenshots (`screenshots/`, `10/10` Distinct Hashes, `817,484` Bytes Total)

| # | Filename | Dimensions | Bytes | SHA-256 (Manifest == Artifact == Repo == Stdout) |
|---|---|---|---:|---|
| 1 | `01_protection_workspace.png` | `390x844` | `81139` | `813c3bfa318b3c1a1a24ae7225860a1896ebd304284062444657aadd05f5b92a` |
| 2 | `02_anti_spam_review.png` | `390x844` | `81870` | `75abe51cc18f6005a84366c7ec8c1f68de5cb936149171dcc5c20645d4242863` |
| 3 | `03_anti_profanity_review.png` | `390x844` | `75415` | `65098196904fa33292b2dd54a73b29836e7e4f1a9ab62a02aeb40e00d77d9cc9` |
| 4 | `04_anti_flood_sliding_window.png` | `390x844` | `78161` | `d699db83b52cdb859b798f1d3afa552f2a18bdafed9401b7e5f00c525702165b` |
| 5 | `05_rolling_24h_suppression.png` | `390x844` | `74049` | `ddd4120ea53f68a2bb0bdb77dd59f6b88f099fc6a621e3a431380728affdc328` |
| 6 | `06_newcomer_raid_protection.png` | `390x844` | `79589` | `fe25d5f1bf554753c513d846e870aef67200bf35f509f65c6c15677b8b8aa27e` |
| 7 | `07_post_restart_protection.png` | `390x844` | `86187` | `bdfbe8d51f36aaa9be05f6596ca5a2cc4bfc3fe7afc25caac71e10e86a241843` |
| 8 | `08_mobile_320px.png` | `320x640` | `57309` | `0d09dd9523932ff97bd9d1ebdee691f9b226dde7e644ea4e7a9c32fe5d598998` |
| 9 | `09_desktop_protection.png` | `1280x800` | `118965` | `940101b7639a1cc3594917ed42a0c2ba62cbe4452c49df737ce5e8ebb9d75849` |
| 10 | `10_english_protection.png` | `390x844` | `84800` | `3dadbb283b3217e4fa632c897bbb05b372b013c8f1865b0e9df048a82e17b186` |
