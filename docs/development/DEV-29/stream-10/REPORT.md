# DEV-29 Stream 10 — Wave 1 CI Functional Runner Preflight Report

## 1. Scope & Provenance

- **Stream:** `s10` (CI Runner, Visual Evidence & Delivery Integrity)
- **Branch:** `s10-dev29`
- **Wave 0 Commit:** `a4be9fa46e2fdd9db88bbaa323a0748aeac1ea43`
- **Wave 0 Tree:** `3fa1fe7de7d169931874a4f894ef524d819445bb`
- **DEV-29 Baseline (Accepted DEV-28 Delivery):** `be0b41ad0e5d97e67dee2089b2689781110cf0b8` (`tree 29eeffe3652bc15d57a45b138f4405a2df58cbd8`)
- **CI Control Ref (`origin/main`):** `c77318d9363f99cfdfb9e25bf8cab41a91197348` (`0` diff on `.github/workflows/functional-test-ci.yml` and `scripts/ci/run_functional_ci.py`)
- **Wave 1 Exclusive Deliverables (strictly 2 files per `OWNERSHIP.md`):**
  1. `docs/development/DEV-29/run_functional.py`
  2. `docs/development/DEV-29/stream-10/REPORT.md`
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
2. **Locked Rust Workspace Unit Tests, Regression Smoke & Release Core (`cargo +1.85.0 --locked`):**
   - `unit-workspace-lib`: `cargo +1.85.0 test --locked --workspace --lib`
   - `build-core`: `cargo +1.85.0 build --locked --release --bin genezis-core --message-format=json`
   - `smoke-compile-dev25-dev28`: `cargo +1.85.0 test --locked --no-run -p genezis-runtime --test dev25_functional --test dev26_functional --test dev27_functional --test dev28_functional --features dev07-isolated-harness`
   - `build-dev29-functional`: `cargo +1.85.0 test --locked --no-run -p genezis-runtime --test dev29_functional --features dev07-isolated-harness --message-format=json`
3. **Isolated TLS `verify-full` PostgreSQL `16.8-alpine` (`dev29_core`):**
   - Ephemeral CA + leaf certificate (`openssl`), container `s10-dev29-pg-<hex8>` (`--tmpfs /var/lib/postgresql/data`, `-p 127.0.0.1:0:5432`, `ssl=on`), blank `dev29_core` database verified at `0` public tables, unconditionally removed via `docker rm -f -v` in `finally`.
4. **Functional Execution, Entry Matrix Contract (`DEV29_ENTRY_MATRIX_JSON`) & Strict 18-PNG Verification:**
   - Executes `<dev29_functional_bin> --include-ignored --nocapture --test-threads=1` (`timeout=600s`) with `DEV29_*` env vars (`DEV29_CORE_BIN`, `DEV29_NODE_BIN`, `DEV29_CHROME_BIN`, `DEV29_REPO_ROOT`, `DEV29_PG_HOST`, `DEV29_PG_PORT`, `DEV29_PG_DB=dev29_core`, `DEV29_PG_USER=postgres`, `DEV29_PG_PASSWORD`, `DEV29_PG_CA_PATH`, `DEV29_SCHEMA_10`, `DEV29_SCHEMA_11`, `DEV29_WORK_DIR`, `DEV29_SCREENSHOT_DIR`).
   - Asserts `test result: ok. [1-9]\d* passed; 0 failed; 0 ignored;`, `DEV29_CRITERION_01=PASS` .. `DEV29_CRITERION_10=PASS`, and validates `DEV29_ENTRY_MATRIX_JSON=<json>` (`<= 16 KiB`, strict JSON object without duplicate keys or `NaN`/`Infinity`, zero secrets/PII):
     - `features`: confirms all 5 required features (`FC-ENTRY-STRICT`, `FC-ENTRY-FLEXIBLE`, `FC-ENTRY-GUARD`, `FC-ENTRY-FALLBACK`, `FC-ENTRY-REMINDER`) present and passing (`true` / `"PASS"` / `{"status":"PASS"}` or feature list).
     - `restart_persisted`: strictly `true`.
     - `steps_count`: positive integer (`>= 1`).
     - `matrix`: non-empty JSON object with zero failing checks (`false` / `"FAIL"` / `"FAILED"`).
   - Ensures `TELEGRAM_LIVE_GUI_NOT_RUN=true` + all 18 `DEV29_SCREENSHOT` lines appear in `functional.stdout.txt`.
   - Validates all 18 exact PNGs (`18 <= 20` CI limit, `<= 2 MiB`/file, `<= 20 MiB` total, valid signature/CRC-32/IHDR/IDAT/IEND, zero `tEXt`/`zTXt`/`iTXt` chunks, **strict `18/18` distinct SHA-256 hashes** failing closed with `DUPLICATE_SCREENSHOT_HASH` on collision).
5. **Safe Artifact Schema Parity (`scripts/ci/run_functional_ci.py`):**
   - `RESULT_SUMMARY.json` strictly conforms to `run_functional_ci.py`'s 12-key `SUMMARY_ALLOWED_KEYS` (`GUI_NOT_RUN: false` on pass, `true` otherwise; `production_ready: false`; `achieved_level: "NONE"`).
   - `CI_RUN_MANIFEST.json` is emitted and signed into `stage_dir` by `scripts/ci/run_functional_ci.py` with `audit_2="NOT_REQUIRED_FOR_FUNCTIONAL_TEST"`, and private `RESULT.json` also records `audit_2`, `TELEGRAM_LIVE_GUI_NOT_RUN`, and `entry_matrix`.
   - Sensitive text + PII scanner blocks `DEV14/26/27/28/29_TEST:`, real Telegram bot tokens, DSNs, cookies/auth headers, private keys, GitHub tokens, emails, and ephemeral DB password (`PRIVATE_OUTPUT_WITHHELD`).

---

## 3. Required DEV-29 Screenshot Inventory (18 Files — Distinct SHA-256 Enforced)

| # | Filename | Min W x H | Regex Valid |
|---|---|---|---|
| 1 | `01_entry_policy_strict_mobile.png` | `320x320` | PASS |
| 2 | `02_strict_policy_unsupported_error.png` | `320x320` | PASS |
| 3 | `03_strict_join_request_query.png` | `320x320` | PASS |
| 4 | `04_flexible_policy_onboarding_restriction.png` | `320x320` | PASS |
| 5 | `05_flexible_complete_preserves_manual_sanction.png` | `320x320` | PASS |
| 6 | `06_basic_group_restriction_rejected.png` | `320x320` | PASS |
| 7 | `07_guard_capability_vs_assignment.png` | `320x320` | PASS |
| 8 | `08_guard_query_expired_form_preserved.png` | `320x320` | PASS |
| 9 | `09_guard_rights_lost_degraded.png` | `320x320` | PASS |
| 10 | `10_fallback_bypass_reenter_action.png` | `320x320` | PASS |
| 11 | `11_entry_unavailable_support_only.png` | `320x320` | PASS |
| 12 | `12_channel_vs_discussion_separated.png` | `320x320` | PASS |
| 13 | `13_reminder_scheduled_and_suppressed_24h.png` | `320x320` | PASS |
| 14 | `14_reminder_unknown_gate_and_dm_fallback.png` | `320x320` | PASS |
| 15 | `15_operation_unknown_and_reconcile.png` | `320x320` | PASS |
| 16 | `16_entry_control_mobile_320px.png` | `320x320` | PASS |
| 17 | `17_entry_control_desktop_1280px.png` | `1200x600` | PASS |
| 18 | `18_entry_control_english.png` | `320x320` | PASS |

---

## 4. Wave 1 Local Preflight Verification

- `python -m py_compile docs/development/DEV-29/run_functional.py`: **PASS** (`__pycache__` cleaned afterward).
- `ast.parse` + `python docs/development/DEV-29/run_functional.py --help`: **PASS** (exit `0`).
- Direct cross-validation suite in `tempfile.TemporaryDirectory()` (`PYTHONDONTWRITEBYTECODE=1`) against `scripts/ci/run_functional_ci.py`:
  - `18/18` distinct PNG staging + `ci.stage_safe_screenshots` + `ci.audit_stage_dir` (`21` files), duplicate-hash rejection (`DUPLICATE_SCREENSHOT_HASH`), `tEXt`/`zTXt`/`iTXt` stripping, dimension/CRC/size checks: **PASS**.
  - `validate_entry_matrix_line`: verified acceptance of all 5 required features (`FC-ENTRY-STRICT`, `FC-ENTRY-FLEXIBLE`, `FC-ENTRY-GUARD`, `FC-ENTRY-FALLBACK`, `FC-ENTRY-REMINDER`), `restart_persisted=true`, positive `steps_count`, passing `matrix`, and fail-closed rejection (`INVALID_ENTRY_MATRIX` / `PRIVATE_OUTPUT_WITHHELD`) on missing feature, `restart_persisted=false`, bad JSON, duplicate keys, failed matrix check, or secret/PII leak: **PASS**.
  - `contains_sensitive_output` (including `DEV29_TEST:`) + `verify_mini_app_dist` + `classify_safe_failure` + `ci.validate_and_sanitize_summary` + `ci._evaluate_functional_pass`: **PASS**.
- LF-only (`0` CR) and `0` tabs verified on both deliverables: **PASS**.
- Wave 4 confirming CI archival tables will be appended after confirming CI run passes.
