# DEV-32 Stream 10 — Wave 1 Preflight Runner Report

## 1. Wave 1 Scope & Status

- **Stream:** `s10` (CI Functional Runner, Visual Evidence & Delivery Integrity)
- **Branch:** `s10-dev32`
- **Base Commit (`WAVE0_HEAD`):** `17340df3e58e992d0dc54f4a9eceb27ecf2d3951` (tree `7601d61fd1ac5a5730de6d6e8e94c691cd4a4449`)
- **Wave 1 Status:** `PREFLIGHT_RUNNER_READY` (CI functional execution pending Waves 1–3B integration & official GitHub Actions `functional-test-ci.yml` run)
- **Exclusive Files Authored:**
  1. `docs/development/DEV-32/run_functional.py`
  2. `docs/development/DEV-32/stream-10/REPORT.md`
- **Governance & Boundary Preservation:**
  - `active_level`: `FUNCTIONAL_TEST`
  - `audit_2`: `NOT_REQUIRED_FOR_FUNCTIONAL_TEST`
  - `GUI_NOT_RUN`: `false` on successful real headless Chromium CDP execution (`not gui_executed`)
  - `TELEGRAM_LIVE_GUI_NOT_RUN`: `true` (enforced in stdout validation & result payload; vendored `telegram-web-app.js` + synthetic fixtures only)
  - `production_ready`: `false`
  - `achieved_level`: `NONE`
  - Protected paths (`docs/d2/v2/**`, `.github/**`, `scripts/ci/**`, `Cargo.*`, `apps/mini-app/package*.json`, `vendor/**`, `crates/secret_resolver/**`, `docs/development/DEV-01..31/**`, `docs/development/DEV-25-30-CLOSURE/**`, `docs/auditor/**`, `main`): `0` changes

---

## 2. Runner Contract (`docs/development/DEV-32/run_functional.py`)

Modeled directly on `docs/development/DEV-31/run_functional.py` and strictly conforming to `scripts/ci/run_functional_ci.py` (`SUMMARY_ALLOWED_KEYS`, bounded stdout, PNG hygiene, safe failure classifier):

### Toolchain & Build Gates
- **Pinned Node.js:** `v22.14.0` (`https://nodejs.org/dist/v22.14.0/node-v22.14.0-linux-x64.tar.xz`, SHA-256 `69b09dba5c8dcb05c4e4273a4340db1005abeafe3927efda2bc5b249e80437ec`)
- **Mini App Build & Dist Verification:** `npm ci --engine-strict`, `npm run build`, verified vendored `dist/vendor/telegram-web-app.js` (`127770` B, SHA-256 `baa788a6f686f4238db1b82ce8e76470930af7411b18b521ebb95a2c1480a267`), hashed JS/CSS present, `0` `.map` files
- **Rust Build & Smoke Gates (Rust `1.85.0`, `--locked`):**
  1. `cargo +1.85.0 test --locked --workspace --lib`
  2. `cargo +1.85.0 build --locked --release --bin genezis-core --message-format=json`
  3. `cargo +1.85.0 test --locked --no-run -p genezis-runtime --test dev25_functional --test dev26_functional --test dev27_functional --test dev28_functional --test dev29_functional --test dev30_functional --test dev31_functional --features dev07-isolated-harness`
  4. `cargo +1.85.0 test --locked --no-run -p genezis-runtime --test dev32_functional --features dev07-isolated-harness --message-format=json`
- **Isolated TLS `verify-full` PostgreSQL:** disposable `postgres:16.8-alpine` bound strictly to `127.0.0.1:0` with synthetic CA (`/CN=DEV32 isolated synthetic CA`), blank `dev32_core` DB check, and unconditional `docker rm -f -v` cleanup

### Environment Variables Passed to `dev32_functional`
Emitted under both `DEV32_*` and `DEV32_TEST_*` prefixes for zero-friction compatibility:
- `CORE_BIN`, `NODE_BIN`, `CHROME_BIN`, `REPO_ROOT`, `E2E_SCRIPT` (`apps/mini-app/e2e/dev32_browser.mjs`)
- `PG_HOST` (`127.0.0.1`), `PG_PORT`, `PG_DB` (`dev32_core`), `PG_USER` (`postgres`), `PG_PASSWORD`, `PG_CA_PATH`
- `SCHEMA_10`, `SCHEMA_11`, `WORK_DIR`, `SCREENSHOT_DIR`

### Stdout, Matrix & Screenshot Validation
- **Passing Test & Criteria Markers:** `test result: ok. [1-9]\d* passed; 0 failed; 0 ignored;`, `DEV32_CRITERION_01=PASS` .. `DEV32_CRITERION_10=PASS` (mapped to `criteria["1".."10"]="PASS"` in `RESULT_SUMMARY.json`), and `TELEGRAM_LIVE_GUI_NOT_RUN=true`
- **Single-Line `DEV32_MIGRATION_MATRIX_JSON`:** bounded (`<= 16 KiB`), leak-free, duplicate-key/NaN-rejected JSON object validating:
  - `features`: `{"FC-ENTRY-MIGRATION": "PASS"}`
  - `restart_persisted === true`
  - `unknown_ops_preserved === true`
  - `scenarios_count === 10`
  - `matrix`: object with `>= 10` entries, all passing (`PASS` / `true`)
- **10 Distinct Clean PNG Screenshots (`0` `tEXt`/`zTXt`/`iTXt` chunks, valid magic/IHDR/IDAT/IEND/CRC-32, `<= 2 MiB`/file, `<= 20 MiB` total, unique SHA-256s):**
  1. `01_migration_workspace.png` (`>= 320x320`)
  2. `02_migration_plan_commit.png` (`>= 320x320`)
  3. `03_migration_running_notice.png` (`>= 320x320`)
  4. `04_migration_pause_resume.png` (`>= 320x320`)
  5. `05_enforcement_authorized.png` (`>= 320x320`)
  6. `06_migration_finished_unknown_ops.png` (`>= 320x320`)
  7. `07_post_restart_resume.png` (`>= 320x320`)
  8. `08_mobile_320px.png` (`width == 320`, `height >= 320`)
  9. `09_desktop_migration.png` (`>= 1200x600`)
  10. `10_english_migration.png` (`>= 320x320`)
- **Safe Failure Classifier (`classify_safe_failure`):** handles `DEV32_BROWSER_FAIL:\s*(?:ASSERTION_FAILED:\s*)?(C\d{2}(?:_[A-Z0-9_]{1,24})?)`, Rust panics (`PANIC_32_C{last_c}_{file}_{line}`), Rust `E\d{4}`, and TypeScript `TS\d+` tags without leaking paths or secrets

---

## 3. Local Static Preflight Verification

- `python -m py_compile docs/development/DEV-32/run_functional.py`: PASS (`__pycache__` cleaned)
- `ast.parse` on `docs/development/DEV-32/run_functional.py`: PASS
- `python docs/development/DEV-32/run_functional.py --help`: PASS
- Smoke tests on `validate_migration_matrix_line` (passing & failing `unknown_ops_preserved` / `<10` matrix keys), `validate_and_strip_png_bytes` (`exact_w=320` enforcement), `classify_safe_failure` (`DEV32_BROWSER_FAIL` + `TS\d+`), and LF-only (`0` CR, `0` TABs, trailing LF) on both authored files: PASS

---

## 4. Wave 4 Confirming CI Archival (`dev32-functional-04`, Run `47928347329`)

### 4.1 Confirming CI Run Provenance & Boundary Status

- **Confirming CI Run Label:** `dev32-functional-04`
- **Workflow:** `functional-test-ci.yml` (`conclusion=success`, `finished in 32.34s`)
- **GitHub Actions Run:** `47928347329` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/47928347329`)
- **Job ID:** `147009682694` (`isolated-ci-run`, `2026-12-07T21:55:39Z`..`2026-12-07T22:01:26Z`)
- **Verified Tested Source Commit:** `931d263e42ead51ffba5bf82c903cb2f44cfa01c`
- **Verified Tested Source Tree:** `76c37b706ff538b36e6bbd9ce0b8eee7ae9387f0`
- **Runner:** `docs/development/DEV-32/run_functional.py` (unmodified in Wave 4; `0` code/test/runner edits)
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
| Functional bundle | `16107613494` | `genezis-ci-functional-dev32-functional-04-47928347329-1` | `3392` | `sha256:4dbcaeaadf312d97ba2ac3603b14053a638253ec0bec3ffede6dc5b87b2356d8` | `https://github.com/Burn2288/Genezis-Platform/actions/runs/47928347329/artifacts/16107613494` |
| Screenshots bundle | `16106809496` | `genezis-ci-screenshots-dev32-functional-04-47928347329-1` | `748851` | `sha256:a43a3e5c72f6a135619ace976b841de187e23be33ac2599b64f96024293b1a56` | `https://github.com/Burn2288/Genezis-Platform/actions/runs/47928347329/artifacts/16106809496` |

| Tool | Exact Recorded Version |
|---|---|
| `rustc` | `rustc 1.85.0 (4d91de4e4 2025-02-17)` |
| `cargo` | `cargo 1.85.0 (d73d2caf9 2024-12-31)` |
| `python3` | `Python 3.12.16` |
| `node` | `v22.14.0` (SHA-256 verified pinned tarball) |
| `chrome` | `Chrome/158.0.8127.88` (real headless Chromium CDP) |
| `openssl` | `OpenSSL 3.0.13 30 Jan 2024` |
| `docker` | `Docker version 28.0.4, build b8034c0` (server `28.0.4`) |

### 4.3 Verified `DEV32_MIGRATION_MATRIX_JSON` Summary

```json
{"features":{"FC-ENTRY-MIGRATION":"PASS"},"restart_persisted":true,"unknown_ops_preserved":true,"scenarios_count":10,"matrix":{"c01_workspace_rbac_tenant_isolation_unverified_excluded":"PASS","c02_plan_preview_commit_stepup_and_replay_409":"PASS","c03_activate_grace_guard_409_and_notice_step":"PASS","c04_pause_cas_409_resume_preserves_cursor_and_ops":"PASS","c05_post_grace_authorize_enforcement_and_op_read":"PASS","c06_finish_preserves_unknown_ops_and_cancel_terminal_409":"PASS","c07_post_restart_pg_resume_zero_dupes_zero_unverified":"PASS","c08_mobile_320px_zero_overflow_touch_targets":"PASS","c09_desktop_1280px_tab_focus_and_offline_banner":"PASS","c10_english_locale_clean_runtime_and_10_pngs":"PASS"}}
```

### 4.4 100% Parity Verification Checklist (13/13 Verbatim Files + `ARTIFACT_INDEX.json`)

- **13/13 Verbatim CI Files:** 1:1 byte-length and SHA-256 parity across GitHub Actions download, archived repo files, `CI_RUN_MANIFEST.json`, and `functional.stdout.txt` (`0` differences).
- **Text/JSON Hygiene:** LF-only (`0` CR, `0` TABs), `0` secret/PII leak matches across all archived files.
- **10/10 PNG Integrity:** Valid magic/IHDR/IDAT/IEND/CRC-32, `0` disallowed `tEXt`/`zTXt`/`iTXt` chunks, `10/10` distinct SHA-256 hashes, `08_mobile_320px.png` verified `320x640` (`width == 320`), `09_desktop_migration.png` verified `1280x800`, `769,545` B total PNG payload (`776,657` B total across all 13 verbatim CI files).
- **Code & Runner Invariance:** `0` changes outside `docs/development/DEV-32/ci/dev32-functional-04/**` and `docs/development/DEV-32/stream-10/REPORT.md`.

### 4.5 Exact Checksums (`docs/development/DEV-32/ci/dev32-functional-04/`)

#### Functional Files (`3/3` Verbatim + `ARTIFACT_INDEX.json`, Clean LF)

| File | Bytes | SHA-256 (CI Download == Archived Repo File) |
|---|---:|---|
| `CI_RUN_MANIFEST.json` | `3910` | `a68529c6ab7e855dc64e1f157bd16d9cb320dc476668e22c30bd5679546cf0e9` |
| `RESULT_SUMMARY.json` | `536` | `c823780e2b75a2fcd7bddc0721729d72243d7b1c818c23f37aae563bfb1730d5` |
| `functional.stdout.txt` | `2666` | `4f382297c9e2cfd7283a9a166dfa6af74c9e0bdae93a0e592c870db1d030b1e9` |
| `ARTIFACT_INDEX.json` (index metadata) | `4080` | `32b7dec39abb1ec46c9c78f82a2f70189524a3803c4e6fb8ec8bc7d9d2930b6b` |

#### Original Chromium PNG Screenshots (`screenshots/`, `10/10` Distinct Hashes, `769,545` Bytes Total)

| # | Filename | Dimensions | Bytes | SHA-256 (Manifest == Artifact == Repo == Stdout) |
|---|---|---|---:|---|
| 1 | `01_migration_workspace.png` | `390x844` | `76184` | `19cffd2c93cfa0fbe83d647e4776d86785fd20cf503b5b199828d2e467780c4a` |
| 2 | `02_migration_plan_commit.png` | `390x844` | `78099` | `8a4d3631301dc97243d1cf59f12d958fad8079686d82ab46a06c613201c510bd` |
| 3 | `03_migration_running_notice.png` | `390x844` | `71441` | `21d916b6108c7806233f3029bd8f643c43d5ee400a5bd0f24eb67848ef4e3cb1` |
| 4 | `04_migration_pause_resume.png` | `390x844` | `72192` | `4d44a6af5407a010131cef8b4a4ce947606d6a98cdf229842a5b1d2226cf444c` |
| 5 | `05_enforcement_authorized.png` | `390x844` | `72174` | `bb8968c7f42f00641c58bdfff4032b87d511e8306f74bc87027946a1c3cd7812` |
| 6 | `06_migration_finished_unknown_ops.png` | `390x844` | `78294` | `3a6aedc0ca6493b783033dc8134fa0459430dd343bc92d6638e486ab92fa3945` |
| 7 | `07_post_restart_resume.png` | `390x844` | `71496` | `66a75fcb84873759c842a49ce372e90b5170b80588adf8e90e81749d04a9ae63` |
| 8 | `08_mobile_320px.png` | `320x640` | `52364` | `54edcb10234c61b9b5d62dadc0f2fcd835f4fdaf652ea0f4c312a6f2a252679a` |
| 9 | `09_desktop_migration.png` | `1280x800` | `114672` | `ea3ea848e603cdbb4c0bb89321e883378e0856ff3aee8a1246b9114b334006b0` |
| 10 | `10_english_migration.png` | `390x844` | `82629` | `240991df0ae5f9c7d21f4aa77ebf8157ebb1235c413beea9f44d62fb88c8bd01` |
