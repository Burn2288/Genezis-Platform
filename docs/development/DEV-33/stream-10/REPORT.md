# DEV-33 Stream 10 — Wave 1 Preflight Runner Report

## 1. Wave 1 Scope & Status

- **Stream:** `s10` (CI Functional Runner, Visual Evidence & Delivery Integrity)
- **Branch:** `s10-dev33`
- **Base Commit (`WAVE0_HEAD`):** `4a56a20dc15edc27dccf5faf45b3687864026cc3` (tree `3c05370d43207956adf7c688cdc50e910d6fac22`)
- **Wave 1 Status:** `PREFLIGHT_RUNNER_READY` (CI functional execution pending Waves 1–3B integration & official GitHub Actions `functional-test-ci.yml` run)
- **Exclusive Files Authored:**
  1. `docs/development/DEV-33/run_functional.py`
  2. `docs/development/DEV-33/stream-10/REPORT.md`
- **Governance & Boundary Preservation:**
  - `active_level`: `FUNCTIONAL_TEST`
  - `audit_2`: `NOT_REQUIRED_FOR_FUNCTIONAL_TEST`
  - `GUI_NOT_RUN`: `false` on successful real headless Chromium CDP execution (`not gui_executed`)
  - `TELEGRAM_LIVE_GUI_NOT_RUN`: `true` (enforced in stdout validation & result payload; vendored `telegram-web-app.js` + synthetic fixtures only)
  - `production_ready`: `false`
  - `achieved_level`: `NONE`
  - Protected paths (`docs/d2/v2/**`, `.github/**`, `scripts/ci/**`, `Cargo.*`, `apps/mini-app/package*.json`, `vendor/**`, `crates/secret_resolver/**`, `docs/development/DEV-01..32/**`, `docs/development/DEV-25-30-CLOSURE/**`, `docs/auditor/**`, `main`): `0` changes

---

## 2. Runner Contract (`docs/development/DEV-33/run_functional.py`)

Modeled directly on `docs/development/DEV-32/run_functional.py` and strictly conforming to `scripts/ci/run_functional_ci.py` (`SUMMARY_ALLOWED_KEYS`, bounded stdout, PNG hygiene, safe failure classifier):

### Toolchain & Build Gates
- **Pinned Node.js:** `v22.14.0` (`https://nodejs.org/dist/v22.14.0/node-v22.14.0-linux-x64.tar.xz`, SHA-256 `69b09dba5c8dcb05c4e4273a4340db1005abeafe3927efda2bc5b249e80437ec`)
- **Mini App Typecheck, Build & Dist Verification:** `npm ci --engine-strict`, `npx --no-install tsc --noEmit`, `npm run build`, verified vendored `dist/vendor/telegram-web-app.js` (`127770` B, SHA-256 `baa788a6f686f4238db1b82ce8e76470930af7411b18b521ebb95a2c1480a267`), hashed JS/CSS present, `0` `.map` files
- **Rust Build & Smoke Gates (Rust `1.85.0`, `--locked`):**
  1. `cargo +1.85.0 test --locked --workspace --lib`
  2. `cargo +1.85.0 build --locked --release --bin genezis-core --message-format=json`
  3. `cargo +1.85.0 test --locked --no-run -p genezis-runtime --test dev25_functional --test dev26_functional --test dev27_functional --test dev28_functional --test dev29_functional --test dev30_functional --test dev31_functional --test dev32_functional --features dev07-isolated-harness` (includes `dev29_functional` no-regression smoke for reused `CR-08.restriction.*` & `dev32_functional`)
  4. `cargo +1.85.0 test --locked --no-run -p genezis-runtime --test dev33_functional --features dev07-isolated-harness --message-format=json`
- **Isolated TLS `verify-full` PostgreSQL:** disposable `postgres:16.8-alpine` bound strictly to `127.0.0.1:0` with synthetic CA (`/CN=DEV33 isolated synthetic CA`), blank `dev33_core` DB check, and unconditional `docker rm -f -v` cleanup

### Environment Variables Passed to `dev33_functional`
Emitted under both `DEV33_*` and `DEV33_TEST_*` prefixes for zero-friction compatibility:
- `CORE_BIN`, `NODE_BIN`, `CHROME_BIN`, `REPO_ROOT`, `E2E_SCRIPT` (`apps/mini-app/e2e/dev33_browser.mjs`)
- `PG_HOST` (`127.0.0.1`), `PG_PORT`, `PG_DB` (`dev33_core`), `PG_USER` (`postgres`), `PG_PASSWORD`, `PG_CA_PATH`
- `SCHEMA_10`, `SCHEMA_11`, `WORK_DIR`, `SCREENSHOT_DIR`

### Stdout, Matrix & Screenshot Validation
- **Passing Test & Criteria Markers:** `test result: ok. [1-9]\d* passed; 0 failed; 0 ignored;`, `DEV33_CRITERION_01=PASS` .. `DEV33_CRITERION_10=PASS` (mapped to `criteria["1".."10"]="PASS"` in `RESULT_SUMMARY.json`), and `TELEGRAM_LIVE_GUI_NOT_RUN=true`
- **Single-Line `DEV33_MODERATION_MATRIX_JSON`:** bounded (`<= 16 KiB`), leak-free, duplicate-key/NaN-rejected JSON object validating:
  - `features`: `FC-MOD-MANUAL`, `FC-MOD-EFFECTIVE`, `FC-MOD-SIGNALS` all `"PASS"`
  - `restart_persisted === true`
  - `cause_isolation_verified === true`
  - `signal_separation_verified === true`
  - `scenarios_count === 10`
  - `matrix`: object with `>= 10` entries, all passing (`PASS` / `true`)
- **10 Distinct Clean PNG Screenshots (`0` `tEXt`/`zTXt`/`iTXt` chunks, valid magic/IHDR/IDAT/IEND/CRC-32, `<= 2 MiB`/file, `<= 20 MiB` total, unique SHA-256s):**
  1. `01_moderation_workspace.png` (`>= 320x320`)
  2. `02_observable_signals.png` (`>= 320x320`)
  3. `03_signal_guardrails.png` (`>= 320x320`)
  4. `04_manual_measure_applied.png` (`>= 320x320`)
  5. `05_combined_measures.png` (`>= 320x320`)
  6. `06_cause_isolation_lift.png` (`>= 320x320`)
  7. `07_post_restart_effective.png` (`>= 320x320`)
  8. `08_mobile_320px.png` (`width == 320`, `height >= 320`)
  9. `09_desktop_moderation.png` (`>= 1200x600`)
  10. `10_english_moderation.png` (`>= 320x320`)
- **Safe Failure Classifier (`classify_safe_failure`):** handles `DEV33_BROWSER_FAIL:\s*(?:ASSERTION_FAILED:\s*)?(C\d{2}(?:_[A-Z0-9_]{1,24})?)` on stage `'dev33-functional'`, Rust panics (`PANIC_33_C{last_c}_{file}_{line}`), Rust `E\d{4}`, and TypeScript `TS\d+` tags without leaking paths or secrets

---

## 3. Local Static Preflight Verification

- `python -m py_compile docs/development/DEV-33/run_functional.py`: PASS (`__pycache__` cleaned)
- `ast.parse` on `docs/development/DEV-33/run_functional.py`: PASS
- `python docs/development/DEV-33/run_functional.py --help`: PASS
- Smoke tests on `validate_moderation_matrix_line` (passing & failing `cause_isolation_verified` / `signal_separation_verified` / missing feature / `<10` matrix keys), `validate_and_strip_png_bytes` (`exact_w=320` enforcement), `classify_safe_failure` (`DEV33_BROWSER_FAIL` + `TS\d+` + `PANIC_33_...`), and LF-only (`0` CR, `0` TABs, trailing LF) on both authored files: PASS

---

## 4. Wave 4 Confirming CI Archival (`dev33-functional-02`, Run `48013130023`)

### 4.1 Confirming CI Run Provenance & Boundary Status

- **Confirming CI Run Label:** `dev33-functional-02`
- **Workflow:** `functional-test-ci.yml` (`conclusion=success`, `finished in 31.70s`)
- **GitHub Actions Run:** `48013130023` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/48013130023`)
- **Job ID:** `147295644481` (`isolated-ci-run`, `2026-12-08T07:43:49Z`..`2026-12-08T07:49:49Z`)
- **Verified Tested Source Commit:** `b86d10116ac8f26909840e8b225e68ecb2fa81d4`
- **Verified Tested Source Tree:** `ecb3f49daa6692f4c7c2208e9a87959bc5e51b44`
- **Runner:** `docs/development/DEV-33/run_functional.py` (unmodified in Wave 4; `0` code/test/runner edits)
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
| Functional bundle | `16146337987` | `genezis-ci-functional-dev33-functional-02-48013130023-1` | `3397` | `sha256:5085ed3a0c992473af4c8166f05e530731fa6063b00f4974a4f64ad31c4c6a21` | `https://github.com/Burn2288/Genezis-Platform/actions/runs/48013130023/artifacts/16146337987` |
| Screenshots bundle | `16147105841` | `genezis-ci-screenshots-dev33-functional-02-48013130023-1` | `758515` | `sha256:8beac9c3976dfc13ae7d1013571d32f6094996458e8e346ac7a5db26bce529e8` | `https://github.com/Burn2288/Genezis-Platform/actions/runs/48013130023/artifacts/16147105841` |

| Tool | Exact Recorded Version |
|---|---|
| `rustc` | `rustc 1.85.0 (4d91de4e4 2025-02-17)` |
| `cargo` | `cargo 1.85.0 (d73d2caf9 2024-12-31)` |
| `python3` | `Python 3.12.16` |
| `node` | `v22.14.0` (SHA-256 verified pinned tarball) |
| `chrome` | `Chrome/158.0.8127.88` (real headless Chromium CDP) |
| `openssl` | `OpenSSL 3.0.13 30 Jan 2024` |
| `docker` | `Docker version 28.0.4, build b8034c0` (server `28.0.4`) |

### 4.3 Verified `DEV33_MODERATION_MATRIX_JSON` Summary

```json
{"features":{"FC-MOD-MANUAL":"PASS","FC-MOD-EFFECTIVE":"PASS","FC-MOD-SIGNALS":"PASS"},"restart_persisted":true,"cause_isolation_verified":true,"signal_separation_verified":true,"scenarios_count":10,"matrix":{"c01_moderation_workspace_rbac_and_foreign_404":"PASS","c02_observable_signals_separation_and_filter":"PASS","c03_signal_guardrails_400_and_suspicion_record":"PASS","c04_manual_measure_applied_basic_409_member_403":"PASS","c05_combined_onboarding_manual_spam_effective":"PASS","c06_cause_isolation_lift_preserves_spam_and_unknown_ext":"PASS","c07_post_restart_pg_durability_and_deferred_raise":"PASS","c08_mobile_320px_zero_overflow_touch_targets":"PASS","c09_desktop_1280px_tab_focus_and_offline_banner":"PASS","c10_english_locale_clean_runtime_and_10_pngs":"PASS"}}
```

### 4.4 100% Parity Verification Checklist (13/13 Verbatim Files + `ARTIFACT_INDEX.json`)

- **13/13 Verbatim CI Files:** 1:1 byte-length and SHA-256 parity across GitHub Actions download, archived repo files, `CI_RUN_MANIFEST.json`, and `functional.stdout.txt` (`0` differences).
- **Text/JSON Hygiene:** LF-only (`0` CR, `0` TABs), `0` secret/PII leak matches across all archived files.
- **10/10 PNG Integrity:** Valid magic/IHDR/IDAT/IEND/CRC-32, `0` disallowed `tEXt`/`zTXt`/`iTXt` chunks, `10/10` distinct SHA-256 hashes, `08_mobile_320px.png` verified `320x640` (`width == 320`), `09_desktop_moderation.png` verified `1280x800`, `778,497` B total PNG payload (`785,611` B total across all 13 verbatim CI files).
- **Code & Runner Invariance:** `0` changes outside `docs/development/DEV-33/ci/dev33-functional-02/**` and `docs/development/DEV-33/stream-10/REPORT.md`.

### 4.5 Exact Checksums (`docs/development/DEV-33/ci/dev33-functional-02/`)

#### Functional Files (`3/3` Verbatim + `ARTIFACT_INDEX.json`, Clean LF)

| File | Bytes | SHA-256 (CI Download == Archived Repo File) |
|---|---:|---|
| `CI_RUN_MANIFEST.json` | `3872` | `eafc996551e748216fdbb51bc311f18f0f5aff475dd5e4b3716d830dca832ad0` |
| `RESULT_SUMMARY.json` | `536` | `77b47cd433c19442da5fdcde576aa3e19f68de77ad359ebcf74604c538fa7125` |
| `functional.stdout.txt` | `2706` | `c967baca1fc3c5b4e3eddd310734ed9a184b7e001b0d6753b4171189caa88edf` |
| `ARTIFACT_INDEX.json` (index metadata) | `4061` | `54698d166f1180020f8e14273d6b913bda8c5f72d99ea4d47123c9a6534779cf` |

#### Original Chromium PNG Screenshots (`screenshots/`, `10/10` Distinct Hashes, `778,497` Bytes Total)

| # | Filename | Dimensions | Bytes | SHA-256 (Manifest == Artifact == Repo == Stdout) |
|---|---|---|---:|---|
| 1 | `01_moderation_workspace.png` | `390x844` | `79971` | `185078c38f4da5033f7f9e6845139ddf8694c329b5ff746965dcd433cd5e83ba` |
| 2 | `02_observable_signals.png` | `390x844` | `79052` | `51055d4bbc6ba0b9b769d82d986f450a0b612183736773ad8cdf2f39db9def1f` |
| 3 | `03_signal_guardrails.png` | `390x844` | `75381` | `ea31c0f2d92f8a2c0df7fb2aea56c9266ad3b4956620a00144a627b1b00a6a33` |
| 4 | `04_manual_measure_applied.png` | `390x844` | `76185` | `36ce171f9450859f6bb2adf45dfeadb2b154ecfc89e5c7dad28ebdcf70894dec` |
| 5 | `05_combined_measures.png` | `390x844` | `78558` | `82ab9fb576f350e1ee4939b1b215f1205ef6cc886db2dba914b03688dc39de6a` |
| 6 | `06_cause_isolation_lift.png` | `390x844` | `78021` | `4baf68a4a1c267c13606ab8095d2362aa35bc714ac6042e05f514102028f22fc` |
| 7 | `07_post_restart_effective.png` | `390x844` | `74906` | `25c469ad2fe5e23972f51b3092532ac839835f0b9c35ea15742fdcac618a5e27` |
| 8 | `08_mobile_320px.png` | `320x640` | `49082` | `9bf672a504471912ef6bce316ce3c08f7aacd9e3e5d933c6259b01e592862caf` |
| 9 | `09_desktop_moderation.png` | `1280x800` | `109116` | `bbee06204e49263dcaaf339359b4e316d207f66815f0d81f35e620dd1db0cb16` |
| 10 | `10_english_moderation.png` | `390x844` | `78225` | `8f3e2088072a9e7ccb08fca6d6b1e223d2a5283d0b03b70f77a66aa590a4fc74` |
