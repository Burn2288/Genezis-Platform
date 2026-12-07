# DEV-30 Stream 10 — Wave 1 CI Functional Runner Preflight Report

## 1. Scope & Provenance

- **Stream:** `s10` (CI Runner, Visual Evidence & Delivery Integrity)
- **Branch:** `s10-dev30`
- **Wave 0 Commit:** `72bccf0d21e82350451f042a36a8ae074de5d342`
- **Wave 0 Tree:** `729ee63791892c0fbc0848e956e297616b4438a5`
- **DEV-30 Baseline (Accepted DEV-29 Delivery):** `fa98139d94c41fc047fe1fdaf97470e10359a3a9` (`tree 28398e2807987af51eef5c342decf6e2deef03ff`)
- **CI Control Ref (`origin/main`):** `c77318d9363f99cfdfb9e25bf8cab41a91197348` (`0` diff on `.github/workflows/functional-test-ci.yml` and `scripts/ci/run_functional_ci.py`)
- **Wave 1 Exclusive Deliverables (strictly 2 files per `OWNERSHIP.md`):**
  1. `docs/development/DEV-30/run_functional.py`
  2. `docs/development/DEV-30/stream-10/REPORT.md`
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
   - Downloads & SHA-256 verifies `node-v22.14.0-linux-x64.tar.xz` (`69b09dba5c8dcb05c4e4273a4340db1005abeafe3927efda2bc5b249e80437ec`), extracts with `relative_to` traversal guard + `tar_filter`.
   - Runs `npm ci --engine-strict` and `npm run build` in `apps/mini-app`, verifying `dist/index.html`, hashed `dist/assets/*.{js,css}`, exact vendored `dist/vendor/telegram-web-app.js` (`127770` B, `SHA-256 baa788a6f686f4238db1b82ce8e76470930af7411b18b521ebb95a2c1480a267`), and `0` `*.map` files.
   - Retains bounded safe `TS\d+` TypeScript compiler error tag extraction inside `classify_safe_failure`.
2. **Locked Rust Workspace Unit Tests, Regression Smoke & Release Core (`cargo +1.85.0 --locked`):**
   - `unit-workspace-lib`: `cargo +1.85.0 test --locked --workspace --lib`
   - `build-core`: `cargo +1.85.0 build --locked --release --bin genezis-core --message-format=json`
   - `smoke-compile-dev25-dev29`: `cargo +1.85.0 test --locked --no-run -p genezis-runtime --test dev25_functional --test dev26_functional --test dev27_functional --test dev28_functional --test dev29_functional --features dev07-isolated-harness`
   - `build-dev30-functional`: `cargo +1.85.0 test --locked --no-run -p genezis-runtime --test dev30_functional --features dev07-isolated-harness --message-format=json`
3. **Isolated TLS `verify-full` PostgreSQL `16.8-alpine` (`dev30_core`):**
   - Ephemeral CA + leaf certificate (`openssl`), container `s10-dev30-pg-<hex8>` (`--tmpfs /var/lib/postgresql/data`, `-p 127.0.0.1:0:5432`, `ssl=on`), blank `dev30_core` database verified at `0` public tables, unconditionally removed via `docker rm -f -v` in `finally`.
4. **Functional Execution, Queue Matrix Contract (`DEV30_QUEUE_MATRIX_JSON`) & Strict 13-PNG Verification:**
   - Executes `<dev30_functional_bin> --include-ignored --nocapture --test-threads=1` (`timeout=600s`) with `DEV30_*` env vars (`DEV30_CORE_BIN`, `DEV30_NODE_BIN`, `DEV30_CHROME_BIN`, `DEV30_REPO_ROOT`, `DEV30_PG_HOST`, `DEV30_PG_PORT`, `DEV30_PG_DB=dev30_core`, `DEV30_PG_USER=postgres`, `DEV30_PG_PASSWORD`, `DEV30_PG_CA_PATH`, `DEV30_SCHEMA_10`, `DEV30_SCHEMA_11`, `DEV30_WORK_DIR`, `DEV30_SCREENSHOT_DIR`).
   - Asserts `test result: ok. [1-9]\d* passed; 0 failed; 0 ignored;`, `DEV30_CRITERION_01=PASS` .. `DEV30_CRITERION_10=PASS`, and validates single-line `DEV30_QUEUE_MATRIX_JSON=<json>` (`<= 16 KiB`, strict JSON object without duplicate keys or `NaN`/`Infinity`, zero secrets/PII):
     - `features`: confirms all 3 required features (`FC-ACCESS-QUEUE`, `FC-ACCESS-DECIDE`, `FC-ACCESS-OVERRIDE`) present and passing (`true` / `"PASS"` / `{"status":"PASS"}` or feature list).
     - `restart_persisted`: strictly `true`.
     - `steps_count`: positive integer (`>= 1`).
     - `matrix`: non-empty JSON object with zero failing checks (`false` / `"FAIL"` / `"FAILED"`).
   - Ensures `TELEGRAM_LIVE_GUI_NOT_RUN=true` + all 13 `DEV30_SCREENSHOT` lines appear in `functional.stdout.txt`.
   - Validates all 13 exact PNGs (`13 <= 20` CI limit, `<= 2 MiB`/file, `<= 20 MiB` total, valid signature/CRC-32/IHDR/IDAT/IEND, zero `tEXt`/`zTXt`/`iTXt` chunks, **strict `13/13` distinct SHA-256 hashes** failing closed with `DUPLICATE_SCREENSHOT_HASH` on collision).
5. **Safe Artifact Schema Parity (`scripts/ci/run_functional_ci.py`):**
   - `RESULT_SUMMARY.json` strictly conforms to `run_functional_ci.py`'s 12-key `SUMMARY_ALLOWED_KEYS` (`GUI_NOT_RUN: false` on pass, `true` otherwise; `production_ready: false`; `achieved_level: "NONE"`).
   - `CI_RUN_MANIFEST.json` is emitted by `scripts/ci/run_functional_ci.py` with `audit_2="NOT_REQUIRED_FOR_FUNCTIONAL_TEST"`, and private `RESULT.json` also records `audit_2`, `TELEGRAM_LIVE_GUI_NOT_RUN`, and `queue_matrix`.
   - Sensitive text + PII scanner blocks `DEV14/26/27/28/29/30_TEST:`, real Telegram bot tokens, DSNs, cookies/auth headers, private keys, GitHub tokens, emails, and ephemeral DB password (`PRIVATE_OUTPUT_WITHHELD`).

---

## 3. Required DEV-30 Screenshot Inventory (13 Files — Distinct SHA-256 Enforced)

| # | Filename | Min W x H | Regex Valid |
|---|---|---|---|
| 1 | `01_decision_queue.png` | `320x320` | PASS |
| 2 | `02_request_details.png` | `320x320` | PASS |
| 3 | `03_approve_confirmation.png` | `320x320` | PASS |
| 4 | `04_approved_request.png` | `320x320` | PASS |
| 5 | `05_decline_confirmation.png` | `320x320` | PASS |
| 6 | `06_declined_request.png` | `320x320` | PASS |
| 7 | `07_owner_override.png` | `320x320` | PASS |
| 8 | `08_decision_history.png` | `320x320` | PASS |
| 9 | `09_applicant_status.png` | `320x320` | PASS |
| 10 | `10_empty_queue.png` | `320x320` | PASS |
| 11 | `11_mobile_320px.png` | `320x320` | PASS |
| 12 | `12_desktop_queue.png` | `1200x600` | PASS |
| 13 | `13_english_queue.png` | `320x320` | PASS |

---

## 4. Wave 1 Local Preflight Verification

- `python -m py_compile docs/development/DEV-30/run_functional.py`: **PASS** (`__pycache__` cleaned afterward).
- `ast.parse` + `python docs/development/DEV-30/run_functional.py --help`: **PASS** (exit `0`).
- Direct cross-validation suite in `tempfile.TemporaryDirectory()` (`PYTHONDONTWRITEBYTECODE=1`) against `scripts/ci/run_functional_ci.py`:
  - `13/13` distinct PNG staging + `ci.stage_safe_screenshots` + `ci.audit_stage_dir` (`16` files), duplicate-hash rejection (`DUPLICATE_SCREENSHOT_HASH`), `tEXt`/`zTXt`/`iTXt` stripping, dimension/CRC/size checks: **PASS**.
  - `validate_queue_matrix_line`: verified acceptance of all 3 required features (`FC-ACCESS-QUEUE`, `FC-ACCESS-DECIDE`, `FC-ACCESS-OVERRIDE`), `restart_persisted=true`, positive `steps_count`, passing `matrix`, and fail-closed rejection (`INVALID_QUEUE_MATRIX` / `PRIVATE_OUTPUT_WITHHELD`) on missing feature, `restart_persisted=false`, bad JSON, duplicate keys, failed matrix check, or secret/PII leak: **PASS**.
  - `contains_sensitive_output` (including `DEV30_TEST:`) + `verify_mini_app_dist` + `classify_safe_failure` (including `TS\d+` tags) + `ci.validate_and_sanitize_summary` + `ci._evaluate_functional_pass`: **PASS**.
- LF-only (`0` CR) and `0` tabs verified on both deliverables: **PASS**.
- Wave 4 confirming CI archival tables will be appended after confirming CI run passes.
