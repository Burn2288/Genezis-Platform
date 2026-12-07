# DEV-28 Stream 10 — Wave 1 CI Functional Runner Preflight Report

## 1. Scope & Provenance

- **Stream:** `s10` (CI Runner, Visual Evidence & Delivery Integrity)
- **Branch:** `s10-dev28`
- **Wave 0 Commit:** `c0da29dfeb6480e536d944f3c23c6d4bc5df6d2a`
- **Wave 0 Tree:** `dc2d477d5dd9b7e3ca10e30e6795cdb34ad67fa8`
- **DEV-28 Baseline (Accepted DEV-27 Delivery):** `185f05f8203b2475bfd767fdeb16ead39491028f` (`tree 94f2fbc47d5dd702476af852b27a0d40722bd3d7`)
- **CI Control Ref (`origin/main`):** `c77318d9363f99cfdfb9e25bf8cab41a91197348` (`0` diff on `.github/workflows/functional-test-ci.yml` and `scripts/ci/run_functional_ci.py`)
- **Wave 1 Exclusive Deliverables (strictly 2 files per `OWNERSHIP.md`):**
  1. `docs/development/DEV-28/run_functional.py`
  2. `docs/development/DEV-28/stream-10/REPORT.md`
- **Truthful Governance & Boundary Flags:**
  - `level`: `FUNCTIONAL_TEST`
  - `audit_2`: `NOT_REQUIRED_FOR_FUNCTIONAL_TEST`
  - `production_ready`: `false`
  - `achieved_level`: `NONE`
  - `TELEGRAM_LIVE_GUI_NOT_RUN`: `true`
  - Preserved deferred items: `F14-01`, `F14-02`, `F17-02` (`DEFERRED_TO_LATER_FUNCTIONAL_TEST`), `F17-01` (`DEFERRED_TO_STANDARD`)

---

## 2. Runner Architecture & Compatibility with `scripts/ci/run_functional_ci.py` (`c77318d9`)

1. **Pinned Node `v22.14.0` & Mini App Build:**
   - Downloads & verifies `node-v22.14.0-linux-x64.tar.xz` (`SHA-256 69b09dba5c8dcb05c4e4273a4340db1005abeafe3927efda2bc5b249e80437ec`), extracts with `relative_to` path traversal guard + `tar_filter`.
   - Runs `npm ci --engine-strict` and `npm run build` in `apps/mini-app`.
   - Verifies `dist/index.html`, hashed `dist/assets/*.{js,css}`, exact vendored `dist/vendor/telegram-web-app.js` (`127770` bytes, `SHA-256 baa788a6f686f4238db1b82ce8e76470930af7411b18b521ebb95a2c1480a267`), and `0` `*.map` files.
2. **Locked Rust Unit Tests, Regression Smoke & Release Core (`cargo +1.85.0 --locked`):**
   - `unit-core-ops`: `cargo +1.85.0 test --locked -p genezis-runtime --lib core_ops::` (covers `core_ops::onboarding`, `core_ops::browser_session`, `core_ops::home_projection`, `core_ops::management_ops`).
   - `unit-privacy-correction`: `cargo +1.85.0 test --locked -p genezis-runtime --lib privacy::correction::`.
   - `unit-authority`: `cargo +1.85.0 test --locked -p genezis-runtime --lib authority::`.
   - `build-core`: `cargo +1.85.0 build --locked --release --bin genezis-core --message-format=json`.
   - `smoke-compile-dev25-dev26-dev27`: `cargo +1.85.0 test --locked --no-run -p genezis-runtime --test dev25_functional --test dev26_functional --test dev27_functional --features dev07-isolated-harness`.
   - `build-dev28-functional`: `cargo +1.85.0 test --locked --no-run -p genezis-runtime --test dev28_functional --features dev07-isolated-harness --message-format=json`.
3. **Isolated TLS `verify-full` PostgreSQL `16.8-alpine` (`dev28_core`):**
   - Ephemeral CA + leaf certificate (`openssl`), container `s10-dev28-pg-<hex8>` (`--tmpfs /var/lib/postgresql/data`, `-p 127.0.0.1:0:5432`, `ssl=on`), blank `dev28_core` verified at `0` public tables, unconditionally removed via `docker rm -f -v` in `finally`.
4. **Functional Execution, Metrics Vector & Strict 18-PNG Verification:**
   - Executes `<dev28_functional_bin> --include-ignored --nocapture --test-threads=1` (`timeout=600s`) with `DEV28_*` env vars (`DEV28_CORE_BIN`, `DEV28_NODE_BIN`, `DEV28_CHROME_BIN`, `DEV28_REPO_ROOT`, `DEV28_PG_HOST`, `DEV28_PG_PORT`, `DEV28_PG_DB=dev28_core`, `DEV28_PG_USER=postgres`, `DEV28_PG_PASSWORD`, `DEV28_PG_CA_PATH`, `DEV28_SCHEMA_10`, `DEV28_SCHEMA_11`, `DEV28_WORK_DIR`, `DEV28_SCREENSHOT_DIR`).
   - Asserts `test result: ok. [1-9]\d* passed; 0 failed; 0 ignored;`, `DEV28_CRITERION_01=PASS` .. `DEV28_CRITERION_10=PASS`, bounded leak-free `DEV28_METRICS_VECTOR_JSON={...}` (`<= 8 KiB`, strict JSON object without duplicate keys or `NaN`/`Infinity`), and ensures `TELEGRAM_LIVE_GUI_NOT_RUN=true` + all 18 `DEV28_SCREENSHOT` lines appear in `functional.stdout.txt`.
   - Validates all 18 exact PNGs (`18 <= 20` CI limit, `<= 2 MiB`/file, `<= 20 MiB` total, valid signature/CRC-32/IHDR/IDAT/IEND, zero `tEXt`/`zTXt`/`iTXt` chunks, **strict `18/18` distinct SHA-256 hashes** failing closed with `DUPLICATE_SCREENSHOT_HASH` on collision).
   - Viewport minimum bounds note: `16_mobile_320px.png` enforces `320x320` min (`320x640` mobile layout per `COVERAGE_MATRIX.md`), while `17_desktop_analytics.png` enforces `1200x600` min (`1280x800` desktop layout); all other 16 mobile screenshots enforce `320x320` min.
5. **Safe Artifact Schema Parity:**
   - `RESULT_SUMMARY.json` strictly respects `scripts/ci/run_functional_ci.py`'s 12-key `SUMMARY_ALLOWED_KEYS` (`GUI_NOT_RUN: false` on pass, `true` otherwise; `production_ready: false`; `achieved_level: "NONE"`).
   - `audit_2: "NOT_REQUIRED_FOR_FUNCTIONAL_TEST"` is recorded in `CI_RUN_MANIFEST.json` (by CI wrapper) and private `RESULT.json`.
   - Sensitive leak + PII scanner blocks `DEV14/26/27/28_TEST:`, real Telegram bot tokens, DSNs, cookies/auth headers, private keys, GitHub tokens, emails, and ephemeral DB password (`PRIVATE_OUTPUT_WITHHELD`).

---

## 3. Required DEV-28 Screenshot Inventory (18 Files — Distinct SHA-256 Enforced)

| # | Filename | Min W x H | Regex Valid |
|---|---|---|---|
| 1 | `01_source_capture_mobile.png` | `320x320` | PASS |
| 2 | `02_observed_campaign_self_report.png` | `320x320` | PASS |
| 3 | `03_first_last_touch.png` | `320x320` | PASS |
| 4 | `04_confirmed_reentry.png` | `320x320` | PASS |
| 5 | `05_source_answer_read.png` | `320x320` | PASS |
| 6 | `06_source_correction_form.png` | `320x320` | PASS |
| 7 | `07_source_correction_saved.png` | `320x320` | PASS |
| 8 | `08_source_delete_confirmation.png` | `320x320` | PASS |
| 9 | `09_source_deleted_status.png` | `320x320` | PASS |
| 10 | `10_analytics_overview.png` | `320x320` | PASS |
| 11 | `11_analytics_source_groups.png` | `320x320` | PASS |
| 12 | `12_analytics_coverage.png` | `320x320` | PASS |
| 13 | `13_analytics_period_filter.png` | `320x320` | PASS |
| 14 | `14_analytics_suppressed.png` | `320x320` | PASS |
| 15 | `15_analytics_empty.png` | `320x320` | PASS |
| 16 | `16_mobile_320px.png` | `320x320` | PASS |
| 17 | `17_desktop_analytics.png` | `1200x600` | PASS |
| 18 | `18_analytics_english.png` | `320x320` | PASS |

---

## 4. Wave 1 Local Preflight Verification

- `python -m py_compile docs/development/DEV-28/run_functional.py`: **PASS** (`__pycache__` cleaned afterward).
- `ast.parse` + `python docs/development/DEV-28/run_functional.py --help`: **PASS** (exit `0`).
- Cross-validation suite in `tempfile.TemporaryDirectory()` (`PYTHONDONTWRITEBYTECODE=1`) against `scripts/ci/run_functional_ci.py`:
  - `18/18` distinct PNG staging + `ci.stage_safe_screenshots` + `ci.audit_stage_dir` (`21` files), duplicate-hash rejection (`DUPLICATE_SCREENSHOT_HASH`), `tEXt`/`zTXt`/`iTXt` stripping, dimension/CRC/size checks: **PASS**.
  - `validate_metrics_vector_line` (valid `10/7/4` + `1/3` JSON object, missing/oversized/malformed/PII rejection -> `INVALID_METRICS_VECTOR`): **PASS**.
  - `contains_sensitive_output` + `verify_mini_app_dist` + `classify_safe_failure` + `ci.validate_and_sanitize_summary` + `ci._evaluate_functional_pass`: **PASS**.
- LF-only (`0` CR) and `0` tabs verified on both deliverables: **PASS**.
- Wave 4 CI archival tables will be appended to this report after confirming CI run `dev28-functional-01` passes.
