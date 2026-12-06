# DEV-27 Stream 10 — Functional CI Runner & Preflight Report

## 1. Scope & Provenance

- **Stream:** `s10` (CI Functional Runner & Preflight)
- **Assignment:** DEV-27 Wave 1 (`s10-dev27`)
- **Wave 0 Commit:** `c5a16d9f99d8878fec988e40ab784d80106f4780`
- **Wave 0 Tree:** `1b2007226ba7139e4f131cb092c2d2aba8af0873`
- **DEV-27 Baseline (Accepted DEV-26 Delivery):** `b591ead942b71975e5ad754cad85b52cdeb822f3` (`tree 03336ac7a05e7e4827ca893d70ef4e30d0dd6058`)
- **CI Control Ref (`origin/main`):** `c77318d9363f99cfdfb9e25bf8cab41a91197348` (`0` diff on `.github/workflows/functional-test-ci.yml` and `scripts/ci/run_functional_ci.py`)
- **Exclusive Deliverables (strictly 2 files per `OWNERSHIP.md`):**
  1. `docs/development/DEV-27/run_functional.py`
  2. `docs/development/DEV-27/stream-10/PREFLIGHT_REPORT.md`
- **Truthful Governance & Boundary Flags:**
  - `level`: `FUNCTIONAL_TEST`
  - `audit_2`: `NOT_REQUIRED_FOR_FUNCTIONAL_TEST`
  - `production_ready`: `false`
  - `achieved_level`: `NONE`
  - `TELEGRAM_LIVE_GUI_NOT_RUN`: `true`
  - Deferred items preserved without PASS: `F14-01`, `F14-02`, `F17-02` (`DEFERRED_TO_LATER_FUNCTIONAL_TEST`); `F17-01` (`DEFERRED_TO_STANDARD`)

---

## 2. Compatibility with `scripts/ci/run_functional_ci.py` (`main c77318d9`)

### Strict `RESULT_SUMMARY.json` Schema Boundary (`SUMMARY_ALLOWED_KEYS`)

`scripts/ci/run_functional_ci.py` (`c77318d9`) fails closed (`result_summary_disallowed_keys`) if `RESULT_SUMMARY.json` contains any key outside its 12-key allowlist:
`status`, `source`, `tree`, `criteria`, `failed_stage`, `failure_class`, `cleanup_ok`, `production_ready`, `achieved_level`, `build_exit`, `test_exit`, `GUI_NOT_RUN`.

Accordingly:
- `RESULT_SUMMARY.json` emits strictly those allowed keys (`production_ready: false`, `achieved_level: "NONE"`, `GUI_NOT_RUN: false` only after real headless Chromium + all 10 criteria + all 18 PNGs pass, `true` otherwise).
- `audit_2: "NOT_REQUIRED_FOR_FUNCTIONAL_TEST"` is recorded in `CI_RUN_MANIFEST.json` by `scripts/ci/run_functional_ci.py` and in private `RESULT.json` by `docs/development/DEV-27/run_functional.py`.
- `TELEGRAM_LIVE_GUI_NOT_RUN=true` is recorded in `functional.stdout.txt` (enforced via `enrich_verified_stdout`) and in private `RESULT.json`.

### Build, Toolchain & Regression Steps

1. **Pinned Node `v22.14.0`:** downloaded and SHA-256 verified (`69b09dba5c8dcb05c4e4273a4340db1005abeafe3927efda2bc5b249e80437ec`), extracted with `relative_to` traversal guard and `tar_filter`.
2. **Mini App Build & Dist Sanity:** `npm ci --engine-strict` + `npm run build` in `apps/mini-app`, verifying `dist/index.html`, hashed `dist/assets/*.{js,css}`, exact vendored `dist/vendor/telegram-web-app.js` (`127770` bytes, SHA-256 `baa788a6f686f4238db1b82ce8e76470930af7411b18b521ebb95a2c1480a267`), and `0` `*.map` files.
3. **Locked Rust Tests & Regression Checks (`cargo +1.85.0 ... --locked`):**
   - `unit-core-ops`: `cargo +1.85.0 test --locked -p genezis-runtime --lib core_ops::` (covers DEV-25 `home_projection`/`browser_session`, DEV-26 `management_ops`, and DEV-27 `onboarding` unit suites).
   - `unit-authority`: `cargo +1.85.0 test --locked -p genezis-runtime --lib authority::`.
   - `build-core`: `cargo +1.85.0 build --locked --release --bin genezis-core --message-format=json`.
   - `smoke-compile-dev25-dev26`: `cargo +1.85.0 test --locked --no-run -p genezis-runtime --test dev25_functional --test dev26_functional --features dev07-isolated-harness` (ensures zero integration-harness compile regression on DEV-25/DEV-26).
   - `build-dev27-functional`: `cargo +1.85.0 test --locked --no-run -p genezis-runtime --test dev27_functional --features dev07-isolated-harness --message-format=json`.
   - Note: no `.cargo/config.toml` crates.io offline mirror exists in the repo (`vendor/` carries only `sqlx-core` and `sqlx-postgres` path overrides), so `--locked` (without `--offline`) matches DEV-25 and DEV-26.
4. **Isolated TLS `verify-full` PostgreSQL `16.8-alpine`:** ephemeral synthetic CA + leaf cert, container `s10-dev27-pg-<hex8>` (`--tmpfs /var/lib/postgresql/data`, `-p 127.0.0.1:0:5432`, `ssl=on`), blank `dev27_core` database verified at `0` public tables, unconditionally cleaned via `docker rm -f -v` in `finally`.

---

## 3. 18-PNG Visual Artifact Budget Compliance (`scripts/ci/run_functional_ci.py`)

| Constraint | CI Wrapper Limit (`run_functional_ci.py`) | DEV-27 Runner (`run_functional.py`) | Status |
|---|---|---|---|
| Max screenshot count | `20` | Exactly `18` required PNGs (`0` missing, `0` extra) | PASS (`18 <= 20`) |
| Filename regex | `\A[a-z0-9_-]{1,64}\.png\Z` | Enforced on all 18 filenames | PASS |
| Max per-file size | `2 MiB` (`2097152` bytes) | Enforced before and after chunk sanitization | PASS |
| Max total size | `20 MiB` (`20971520` bytes) | Enforced across all 18 staged PNGs | PASS |
| Dimensions | `100..=4096` px per axis | Enforced `100..=4096` plus minimums (`320x320` / `1200x600`) | PASS |
| PNG structure & CRC | Signature, `IHDR`, `IDAT`, `IEND`, CRC-32, zero trailing bytes | Full chunk-by-chunk parser + CRC-32 check | PASS |
| Disallowed text chunks | Rejects `tEXt`, `zTXt`, `iTXt` | Automatically stripped if present; clean PNGs preserved verbatim | PASS |
| Output hygiene | Stage only verified PNGs on pass | Raw capture into private temp dir; `output/screenshots/` created only after all 18 PNGs validate | PASS |

### Required DEV-27 Screenshot Inventory (18 Files from `COVERAGE_MATRIX.md`)

| # | Filename | Min Width x Height | Regex Valid |
|---|---|---|---|
| 1 | `01_community_home_mobile.png` | `320x320` | PASS |
| 2 | `02_community_rules_mobile.png` | `320x320` | PASS |
| 3 | `03_form_editor_ru.png` | `320x320` | PASS |
| 4 | `04_form_editor_en.png` | `320x320` | PASS |
| 5 | `05_form_draft_saved.png` | `320x320` | PASS |
| 6 | `06_form_preview.png` | `320x320` | PASS |
| 7 | `07_form_publish_confirmation.png` | `320x320` | PASS |
| 8 | `08_form_versions.png` | `320x320` | PASS |
| 9 | `09_onboarding_start.png` | `320x320` | PASS |
| 10 | `10_onboarding_source_choice.png` | `320x320` | PASS |
| 11 | `11_onboarding_other_input.png` | `320x320` | PASS |
| 12 | `12_onboarding_rules_acceptance.png` | `320x320` | PASS |
| 13 | `13_onboarding_draft_resumed.png` | `320x320` | PASS |
| 14 | `14_onboarding_submitted.png` | `320x320` | PASS |
| 15 | `15_mobile_320px.png` | `320x320` | PASS |
| 16 | `16_desktop_responsive.png` | `1200x600` | PASS |
| 17 | `17_onboarding_validation_error.png` | `320x320` | PASS |
| 18 | `18_onboarding_english.png` | `320x320` | PASS |

---

## 4. Forbidden-Leak & PII Scanner

`contains_sensitive_output` checks public stdout/stderr and `dev27_functional` outputs before writing, withholding raw output (`PRIVATE_OUTPUT_WITHHELD`) on any match:
- Synthetic BYOB test tokens: `DEV14_TEST:`, `DEV26_TEST:`, `DEV27_TEST:`.
- Real Telegram bot tokens: `\b\d{6,}:[A-Za-z0-9_-]{20,}\b`.
- Database DSNs & ephemeral DB password: `postgresql://`, `postgres://`, runtime `DEV27_PG_PASSWORD`.
- Session/CSRF/Auth headers: `genezis_session=`, `genezis_csrf=`, `Set-Cookie:`, `Cookie:`, `Authorization: Bearer`.
- Private keys, GitHub tokens, generic secret assignments, and raw email PII (`\b[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}\b`).
- `functional.stdout.txt` capped at `240 KiB` (`<= 256 KiB` CI wrapper limit).

---

## 5. Exact `DEV27_*` Environment Seam for Stream 9 (`dev27_functional.rs` & `dev27_browser.mjs`)

| Environment Variable | Value Provided by `run_functional.py` |
|---|---|
| `DEV27_CORE_BIN` | Path to release `genezis-core` binary |
| `DEV27_NODE_BIN` | Path to verified pinned `Node v22.14.0` executable |
| `DEV27_CHROME_BIN` | Path to headless Chromium/Chrome executable (`DEV27_CHROME_BIN` -> `DEV26_CHROME_BIN` -> `DEV25_CHROME_BIN` -> `PATH`) |
| `DEV27_REPO_ROOT` | Absolute repository checkout path |
| `DEV27_PG_HOST` | `127.0.0.1` |
| `DEV27_PG_PORT` | Ephemeral loopback TCP port mapped to container `5432/tcp` |
| `DEV27_PG_DB` | `dev27_core` (verified `0` public tables) |
| `DEV27_PG_USER` | `postgres` |
| `DEV27_PG_PASSWORD` | Ephemeral 24-byte URL-safe password (registered in `private_values`) |
| `DEV27_PG_CA_PATH` | Path to ephemeral synthetic CA certificate (`ca.crt`) for `sslmode=verify-full` |
| `DEV27_SCHEMA_10` | Path to `docs/development/DEV-10/migrations/001_isolated_identity_session.sql` |
| `DEV27_SCHEMA_11` | Path to `docs/development/DEV-11/migrations/001_isolated_mfa.sql` |
| `DEV27_WORK_DIR` | Pre-created isolated temp directory for S9 runtime artifacts |
| `DEV27_SCREENSHOT_DIR` | Pre-created private directory where S9 writes all 18 required PNGs |

Execution command: `<dev27_functional_bin> --include-ignored --nocapture --test-threads=1` (`timeout=600s`). Must exit `0`, emit `test result: ok. <N>=1+ passed; 0 failed; 0 ignored;`, emit `DEV27_CRITERION_01=PASS`..`DEV27_CRITERION_10=PASS`, write all 18 exact PNGs to `DEV27_SCREENSHOT_DIR`, and emit zero secret/PII leaks.

---

## 6. Local Preflight Verification Results

Executed locally on branch `s10-dev27` (non-agent tools only; full Linux Docker/Chromium/Rust functional execution runs in Wave 4 via `.github/workflows/functional-test-ci.yml`):

- `python -m py_compile docs/development/DEV-27/run_functional.py`: **PASS** (`__pycache__` cleaned afterward).
- `python docs/development/DEV-27/run_functional.py --help`: **PASS** (exit `0`, CLI flags `--repo`, `--output`/`--output-dir`, `--schema`, `--source`, `--tree`, `--run-once` match `scripts/ci/run_functional_ci.py`).
- Direct cross-validation unit test suite in `tempfile.TemporaryDirectory()` (`PYTHONDONTWRITEBYTECODE=1`) against `scripts/ci/run_functional_ci.py`:
  - `sanitize_and_stage_pngs` + `ci.stage_safe_screenshots` + `ci.audit_stage_dir` across all 18 required PNGs (verbatim clean pass, `tEXt`/`zTXt`/`iTXt` stripping, rejection of missing/extra/corrupt/undersized/oversized PNGs): **PASS**.
  - `enrich_verified_stdout` + `ci.inspect_stdout_bytes`: verified deterministic `DEV27_SCREENSHOT` lines and `TELEGRAM_LIVE_GUI_NOT_RUN=true` marker: **PASS**.
  - `contains_sensitive_output`: verified detection of `DEV14_TEST:`, `DEV26_TEST:`, `DEV27_TEST:`, real TG bot token, cookies, DSNs, keys, email PII, and ephemeral DB password: **PASS**.
  - `verify_mini_app_dist`: verified exact vendored `telegram-web-app.js` (`127770` B, SHA-256 `baa788a6...`) and rejection of `.map` files / tampered vendor JS: **PASS**.
  - `classify_safe_failure`: verified bounded `[A-Za-z0-9._-]{1,64}` tags (`BROWSER_FAIL_C08_SUBMIT`, `PANIC_27_C07_dev27_functional.rs_210`, `PRIVATE_OUTPUT_WITHHELD`, `SCREENSHOT_VERIFICATION_FAILED`, `VENDOR_TG_JS_MISMATCH`): **PASS**.
  - `ci.validate_and_sanitize_summary` + `ci._evaluate_functional_pass`: verified 100% schema parity with `scripts/ci/run_functional_ci.py` on `main` (`c77318d9`): **PASS**.
- Formatting hygiene: LF-only (`0` CR) and `0` tabs on both deliverables: **PASS**.
