# DEV-34 Stream 10 — Wave 1 Preflight Runner Report

## 1. Wave 1 Scope & Status

- **Stream:** `s10` (CI Functional Runner, Visual Evidence & Delivery Integrity)
- **Branch:** `s10-dev34`
- **Base Commit (`WAVE0_HEAD`):** `058e812ff98ef9a39b41c559f684b1db7e649445` (tree `f7210aa482f9f2333e883e6ca6e52283821f0faf`)
- **Wave 1 Status:** `PREFLIGHT_RUNNER_READY` (CI functional execution pending Waves 1–3B integration & official GitHub Actions `functional-test-ci.yml` run)
- **Exclusive Files Authored:**
  1. `docs/development/DEV-34/run_functional.py`
  2. `docs/development/DEV-34/stream-10/REPORT.md`
- **Governance & Boundary Preservation:**
  - `active_level`: `FUNCTIONAL_TEST`
  - `audit_2`: `NOT_REQUIRED_FOR_FUNCTIONAL_TEST`
  - `GUI_NOT_RUN`: `false` on successful real headless Chromium CDP execution (`not gui_executed`)
  - `TELEGRAM_LIVE_GUI_NOT_RUN`: `true` (enforced in stdout validation & result payload; vendored `telegram-web-app.js` + synthetic fixtures only)
  - `production_ready`: `false`
  - `achieved_level`: `NONE`
  - Protected paths (`docs/d2/v2/**`, `.github/**`, `scripts/ci/**`, `Cargo.*`, `apps/mini-app/package*.json`, `vendor/**`, `crates/secret_resolver/**`, `crates/runtime/src/rules/**`, `crates/runtime/src/rule_automation/**`, `crates/runtime/src/core_ops/entry/flexible.rs`, `docs/development/DEV-01..33/**`, `docs/development/DEV-25-30-CLOSURE/**`, `docs/auditor/**`, `main`): `0` changes

---

## 2. Runner Contract (`docs/development/DEV-34/run_functional.py`)

Modeled 1:1 on `docs/development/DEV-33/run_functional.py` and strictly conforming to `scripts/ci/run_functional_ci.py` (`SUMMARY_ALLOWED_KEYS`, bounded stdout, PNG hygiene, safe failure classifier):

### Toolchain & Build Gates
- **Pinned Node.js:** `v22.14.0` (`https://nodejs.org/dist/v22.14.0/node-v22.14.0-linux-x64.tar.xz`, SHA-256 `69b09dba5c8dcb05c4e4273a4340db1005abeafe3927efda2bc5b249e80437ec`)
- **Mini App Typecheck, Build & Dist Verification:** `npm ci --engine-strict`, `npx --no-install tsc --noEmit`, `npm run build`, verified vendored `dist/vendor/telegram-web-app.js` (`127770` B, SHA-256 `baa788a6f686f4238db1b82ce8e76470930af7411b18b521ebb95a2c1480a267`), hashed JS/CSS present, `0` `.map` files
- **Rust Build & Smoke Gates (Rust `1.85.0`, `--locked`):**
  1. `cargo +1.85.0 test --locked --workspace --lib`
  2. `cargo +1.85.0 build --locked --release --bin genezis-core --message-format=json`
  3. `cargo +1.85.0 test --locked --no-run -p genezis-runtime --test dev25_functional --test dev26_functional --test dev27_functional --test dev28_functional --test dev29_functional --test dev30_functional --test dev31_functional --test dev32_functional --test dev33_functional --features dev07-isolated-harness`
  4. `cargo +1.85.0 test --locked --no-run -p genezis-runtime --test dev34_functional --features dev07-isolated-harness --message-format=json`
- **Isolated TLS `verify-full` PostgreSQL:** disposable `postgres:16.8-alpine` bound strictly to `127.0.0.1:0` with synthetic CA (`/CN=DEV34 isolated synthetic CA`), blank `dev34_core` DB check, and unconditional `docker rm -f -v` cleanup

### Environment Variables Passed to `dev34_functional`
Emitted under both `DEV34_*` and `DEV34_TEST_*` prefixes for zero-friction compatibility:
- `CORE_BIN`, `NODE_BIN`, `CHROME_BIN`, `REPO_ROOT`, `E2E_SCRIPT` (`apps/mini-app/e2e/dev34_browser.mjs`)
- `PG_HOST` (`127.0.0.1`), `PG_PORT`, `PG_DB` (`dev34_core`), `PG_USER` (`postgres`), `PG_PASSWORD`, `PG_CA_PATH`
- `SCHEMA_10`, `SCHEMA_11`, `WORK_DIR`, `SCREENSHOT_DIR`

### Stdout, Matrix & Screenshot Validation
- **Passing Test & Criteria Markers:** `test result: ok. [1-9]\d* passed; 0 failed; 0 ignored;`, `DEV34_CRITERION_01=PASS` .. `DEV34_CRITERION_10=PASS` (mapped to `criteria["1".."10"]="PASS"` in `RESULT_SUMMARY.json`), and `TELEGRAM_LIVE_GUI_NOT_RUN=true`
- **Single-Line `DEV34_RULES_MATRIX_JSON`:** bounded (`<= 16 KiB`), leak-free, duplicate-key/NaN-rejected JSON object validating:
  - `features`: `FC-UX-SIMPLE-EDIT`, `FC-UX-ADVANCED-EDIT`, `FC-MOD-RULE`, `FC-MOD-PREVIEW`, `FC-MOD-PUBLISH`, `FC-MOD-ROLLBACK` all `"PASS"`
  - `lossless_roundtrip_verified === true`
  - `preview_side_effect_free === true`
  - `rollback_history_verified === true`
  - `restart_persisted === true`
  - `scenarios_count === 10`
  - `matrix`: object with `>= 10` entries, all passing (`PASS` / `true`)
- **10 Distinct Clean PNG Screenshots (`0` `tEXt`/`zTXt`/`iTXt` chunks, valid magic/IHDR/IDAT/IEND/CRC-32, `<= 2 MiB`/file, `<= 20 MiB` total, unique SHA-256s):**
  1. `01_rules_workspace.png` (`>= 320x320`)
  2. `02_simple_rule_editor.png` (`>= 320x320`)
  3. `03_advanced_lossless_roundtrip.png` (`>= 320x320`)
  4. `04_preview_dry_run.png` (`>= 320x320`)
  5. `05_published_stepup.png` (`>= 320x320`)
  6. `06_rollback_and_disable.png` (`>= 320x320`)
  7. `07_post_restart_history.png` (`>= 320x320`)
  8. `08_mobile_320px.png` (`width == 320`, `height >= 320`)
  9. `09_desktop_rules.png` (`>= 1200x600`)
  10. `10_english_rules.png` (`>= 320x320`)
- **Safe Failure Classifier (`classify_safe_failure`):** handles `DEV34_BROWSER_FAIL:\s*(?:ASSERTION_FAILED:\s*)?(C\d{2}(?:_[A-Z0-9_]{1,24})?)` on stage `'dev34-functional'`, Rust panics (`PANIC_34_C{last_c}_{file}_{line}`), `DEV34_TEST:` leak filter, Rust `E\d{4}`, and TypeScript `TS\d+` tags without leaking paths or secrets

---

## 3. Local Static Preflight Verification

- `python -m py_compile docs/development/DEV-34/run_functional.py`: PASS (`__pycache__` cleaned)
- `ast.parse` on `docs/development/DEV-34/run_functional.py`: PASS
- `python docs/development/DEV-34/run_functional.py --help`: PASS
- Smoke tests on `validate_rules_matrix_line` (passing & failing `lossless_roundtrip_verified` / `preview_side_effect_free` / `rollback_history_verified` / missing feature / `<10` matrix keys), `validate_and_strip_png_bytes` (`exact_w=320` enforcement), `classify_safe_failure` (`DEV34_BROWSER_FAIL` + `TS\d+` + `PANIC_34_...`), and LF-only (`0` CR, `0` TABs, trailing LF) on both authored files: PASS

---

## 4. Wave 4 Confirming CI Archival (`dev34-functional-01`, Run `48022131150`)

### 4.1 Confirming CI Run Provenance & Boundary Status

- **Confirming CI Run Label:** `dev34-functional-01`
- **Workflow:** `functional-test-ci.yml` (`conclusion=success`, `finished in 33.57s`)
- **GitHub Actions Run:** `48022131150` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/48022131150`)
- **Job ID:** `147325574097` (`isolated-ci-run`, `2026-12-08T08:42:27Z`..`2026-12-08T08:48:52Z`)
- **Verified Tested Source Commit:** `7688b9cd78bb371c0c5ea95276ad7e6b2bf61f03`
- **Verified Tested Source Tree:** `c2808bd6a65f54253e3f5fb45c2a3669ed2fd001`
- **Runner:** `docs/development/DEV-34/run_functional.py` (unmodified in Wave 4; `0` code/test/runner edits)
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
| Functional bundle | `16151505783` | `genezis-ci-functional-dev34-functional-01-48022131150-1` | `3467` | `sha256:aab9910b67ffbeaae2989fdc8dd32d4734180ab32fac56ba10dc9e85d4f74bcf` | `https://github.com/Burn2288/Genezis-Platform/actions/runs/48022131150/artifacts/16151505783` |
| Screenshots bundle | `16150966322` | `genezis-ci-screenshots-dev34-functional-01-48022131150-1` | `740805` | `sha256:d5b493e52ba108b364f2e0db0bd253deae058b1b6a6cbb7c570293c7d9810e6b` | `https://github.com/Burn2288/Genezis-Platform/actions/runs/48022131150/artifacts/16150966322` |

| Tool | Exact Recorded Version |
|---|---|
| `rustc` | `rustc 1.85.0 (4d91de4e4 2025-02-17)` |
| `cargo` | `cargo 1.85.0 (d73d2caf9 2024-12-31)` |
| `python3` | `Python 3.12.16` |
| `node` | `v22.14.0` (SHA-256 verified pinned tarball) |
| `chrome` | `Chrome/158.0.8127.88` (real headless Chromium CDP) |
| `openssl` | `OpenSSL 3.0.13 30 Jan 2024` |
| `docker` | `Docker version 28.0.4, build b8034c0` (server `28.0.4`) |

### 4.3 Verified `DEV34_RULES_MATRIX_JSON` Summary

```json
{"features":{"FC-UX-SIMPLE-EDIT":"PASS","FC-UX-ADVANCED-EDIT":"PASS","FC-MOD-RULE":"PASS","FC-MOD-PREVIEW":"PASS","FC-MOD-PUBLISH":"PASS","FC-MOD-ROLLBACK":"PASS"},"lossless_roundtrip_verified":true,"preview_side_effect_free":true,"rollback_history_verified":true,"restart_persisted":true,"scenarios_count":10,"matrix":{"c01_rules_workspace_rbac_and_dev25_preflight":"PASS","c02_simple_editor_draft_save_cas_409_bad_regex_400":"PASS","c03_advanced_json_lossless_roundtrip_and_v2_draft":"PASS","c04_dry_run_preview_zero_side_effects":"PASS","c05_stepup_publish_replay_409_and_multi_version":"PASS","c06_monotonic_rollback_v6_and_disable_rule":"PASS","c07_post_restart_pg_durability_and_history":"PASS","c08_mobile_320px_zero_overflow_touch_targets":"PASS","c09_desktop_1280px_tab_focus_and_offline_banner":"PASS","c10_english_locale_clean_runtime_and_10_pngs":"PASS"}}
```

### 4.4 100% Parity Verification Checklist (13/13 Verbatim Files + `ARTIFACT_INDEX.json`)

- **13/13 Verbatim CI Files:** 1:1 byte-length and SHA-256 parity across GitHub Actions download, archived repo files, `CI_RUN_MANIFEST.json`, and `functional.stdout.txt` (`0` differences).
- **Text/JSON Hygiene:** LF-only (`0` CR, `0` TABs), `0` secret/PII leak matches across all archived files.
- **10/10 PNG Integrity:** Valid magic/IHDR/IDAT/IEND/CRC-32, `0` disallowed `tEXt`/`zTXt`/`iTXt` chunks, `10/10` distinct SHA-256 hashes, `08_mobile_320px.png` verified `320x640` (`width == 320`), `09_desktop_rules.png` verified `1280x800`, `764,426` B total PNG payload (`771,583` B total across all 13 verbatim CI files).
- **Code & Runner Invariance:** `0` changes outside `docs/development/DEV-34/ci/dev34-functional-01/**` and `docs/development/DEV-34/stream-10/REPORT.md`.

### 4.5 Exact Checksums (`docs/development/DEV-34/ci/dev34-functional-01/`)

#### Functional Files (`3/3` Verbatim + `ARTIFACT_INDEX.json`, Clean LF)

| File | Bytes | SHA-256 (CI Download == Archived Repo File) |
|---|---:|---|
| `CI_RUN_MANIFEST.json` | `3842` | `866d3384e2654f72851cafa942cca152980008c9910e1c84207bd590f93b28a1` |
| `RESULT_SUMMARY.json` | `536` | `a5f5b733d980247b701a89bc35743ae7668df1d2bcf0a2d604b5323895ed5553` |
| `functional.stdout.txt` | `2779` | `ee083349bb047160ae9f27ff0bba44b2a5c9a278777e5431154b5fa69297efb3` |
| `ARTIFACT_INDEX.json` (index metadata) | `4046` | `98812800d4966997f944685398cf8ca5ab6198eb218ce7cf8eb42543d534a398` |

#### Original Chromium PNG Screenshots (`screenshots/`, `10/10` Distinct Hashes, `764,426` Bytes Total)

| # | Filename | Dimensions | Bytes | SHA-256 (Manifest == Artifact == Repo == Stdout) |
|---|---|---|---:|---|
| 1 | `01_rules_workspace.png` | `390x844` | `74381` | `69c1866a9e2b0d04d70494e9a6156db35cd1a4318d6fa0884fe8a8a2283fe5cd` |
| 2 | `02_simple_rule_editor.png` | `390x844` | `67129` | `158b0527ef335d7728dda49d59f999bd4467b6197c2f48adee96bf1159041c94` |
| 3 | `03_advanced_lossless_roundtrip.png` | `390x844` | `70866` | `7d852e0251d05fec48099eba92715a9642e7eab6561d871eaea68555a4bf6874` |
| 4 | `04_preview_dry_run.png` | `390x844` | `75419` | `eb72e908537ea29fbd8b19146c55cb1af491ec0936852263893f6f57c3099b57` |
| 5 | `05_published_stepup.png` | `390x844` | `75254` | `b17f2fc580d891c9a971898e5f8e3daef1fe343a83144c77bb59a1320f80fcb8` |
| 6 | `06_rollback_and_disable.png` | `390x844` | `74950` | `c70b2dea0d26dcfb6c4597bbb8b26f3d9e70eccac9180b402661b28df7b1ffea` |
| 7 | `07_post_restart_history.png` | `390x844` | `71362` | `98e599fa90d28d5c218a923e65a8d9c58f5be273de16e7569d5e80371b303c81` |
| 8 | `08_mobile_320px.png` | `320x640` | `56207` | `4bae23573f245aba203309c420c305ca19c8e0ef30f4164a9a0208ded6bee84f` |
| 9 | `09_desktop_rules.png` | `1280x800` | `125453` | `6a6f2ba25d8706d1f26606ac9a32e625ea487624bc000cf757e11fc1092f67a5` |
| 10 | `10_english_rules.png` | `390x844` | `73405` | `29811043b3a1ec8ffd3ef97ebd8b375eb1ade9f0c6bd510c5fa4b1ce89b9a13f` |
