# DEV-26 Stream 10 — Functional CI Runner & Preflight Report

## 1. Scope & Provenance

- **Stream:** `s10` (CI Runner & Preflight)
- **Assignment:** DEV-26 Wave 1 (`s10-dev26-ci-runner`)
- **Base Commit:** `31da5d46b2b9bd08737fdc58f98d49388b51dfc6`
- **Base Tree:** `43a73baafe6fbc6400f06baef069e273f4920422`
- **Exclusive Deliverables (strictly 2 files):**
  1. `docs/development/DEV-26/run_functional.py`
  2. `docs/development/DEV-26/stream-10/PREFLIGHT_REPORT.md`
- **Level & Governance Boundaries:**
  - `level`: `FUNCTIONAL_TEST`
  - `production_ready`: `false`
  - `achieved_level`: `NONE`
  - `audit_2`: `NOT_REQUIRED_FOR_FUNCTIONAL_TEST`
  - `TELEGRAM_LIVE_GUI_NOT_RUN`: `true` (all browser assertions execute against real local `genezis-core` + real headless Chromium CDP with vendored `telegram-web-app.js` and synthetic fixtures; no live Telegram API or external network calls during tests)
- **Deferred Items Preserved Without PASS:**
  - `F14-01` (`DEFERRED_TO_LATER_FUNCTIONAL_TEST`)
  - `F14-02` (`DEFERRED_TO_LATER_FUNCTIONAL_TEST`)
  - `F17-02` (`DEFERRED_TO_LATER_FUNCTIONAL_TEST`)
  - `F17-01` (`DEFERRED_TO_STANDARD`)

---

## 2. Baseline Reconciliation (`docs/development/DEV-26/BASELINE.md`)

| Reference | Commit SHA | Tree SHA | Status |
|---|---|---|---|
| Historical CORE-FIRST `main` | `a49fa63274b8dc1f443a1866dadb355177b71dba` | `d6849473ba2b269d09859f368edf7c5a3e745874` | Immutable historical reference |
| Current Infra `origin/main` | `c77318d9363f99cfdfb9e25bf8cab41a91197348` | `6bbc5e58a5ef4e035dc5af2d0b6c61071afaf832` | Parity verified (`0` diff on CI workflow & wrapper) |
| Accepted DEV-25 Delivery (`origin/dev/dev-25-mini-app-shell`) | `f85a3bd5da1c3a73063166e76056558ee930d1c0` | `68d953cbfbd644b31c941bef1aef41b7c8d338f8` | Intact ancestor |
| DEV-26 Reconciled Baseline | `8f50530ce49637d76c61713cffee00a21737b428` | `d3d9e811eb9dbf5b992d75e4affff3d8411b3b85` | Reconciled base |
| DEV-26 Wave 0 Base | `31da5d46b2b9bd08737fdc58f98d49388b51dfc6` | `43a73baafe6fbc6400f06baef069e273f4920422` | Checked out cleanly |

### Preflight Checks Completed

1. **CI Infrastructure Parity:** `git diff origin/main..HEAD -- .github/workflows/functional-test-ci.yml scripts/ci/run_functional_ci.py` returned `0` lines; the hardened CI wrapper and workflow from `c77318d9363f99cfdfb9e25bf8cab41a91197348` are preserved verbatim.
2. **Vendored Telegram SDK Integrity:** `apps/mini-app/public/vendor/telegram-web-app.js` verified at exact size `127770` bytes and SHA-256 `baa788a6f686f4238db1b82ce8e76470930af7411b18b521ebb95a2c1480a267`. `run_functional.py` enforces this exact byte size and SHA-256 on `apps/mini-app/dist/vendor/telegram-web-app.js` after `npm run build` alongside `0` `.map` files.
3. **Node Pinning:** `run_functional.py` downloads, verifies SHA-256 (`69b09dba5c8dcb05c4e4273a4340db1005abeafe3927efda2bc5b249e80437ec`), extracts with path-traversal checks, and runs pinned `Node v22.14.0` (`npm ci --engine-strict`, `npm run build`).
4. **Rust Cargo `--locked` Policy Note:** The repository has no `.cargo/config.toml` vendoring crates.io (only local path overrides in `vendor/sqlx-core` and `vendor/sqlx-postgres`). Consistent with `docs/development/DEV-25/run_functional.py`, `docs/development/DEV-26/run_functional.py` invokes `cargo +1.85.0 ... --locked` (without `--offline`) so GitHub Actions `ubuntu-24.04` resolves locked crates cleanly while failing closed on any `Cargo.lock` drift.
5. **Protected Paths:** Zero modifications to `Cargo.toml`, `Cargo.lock`, `vendor/*`, `package.json`, `package-lock.json`, `vendor-lock.json`, `.github/workflows/functional-test-ci.yml`, `scripts/ci/run_functional_ci.py`, `secret_resolver/*`, `docs/d2/v2/*`, `docs/auditor/*`, or `docs/development/DEV-01`..`DEV-25`.

---

## 3. PNG Artifact Budget Compliance (`scripts/ci/run_functional_ci.py`)

| Constraint | CI Wrapper Limit (`run_functional_ci.py`) | DEV-26 Runner (`run_functional.py`) | Status |
|---|---|---|---|
| Max screenshot count | `20` | Exactly `16` required PNGs (`0` missing, `0` extra) | PASS (`16 <= 20`) |
| Filename regex | `\A[a-z0-9_-]{1,64}\.png\Z` | Enforced on all 16 filenames | PASS |
| Max per-file size | `2 MiB` (`2097152` bytes) | Enforced before and after chunk sanitization | PASS |
| Max total size | `20 MiB` (`20971520` bytes) | Enforced across all 16 staged PNGs | PASS |
| Dimensions | `100..=4096` px per axis | Enforced `100..=4096` plus per-shot minimums (`320x320` or `1200x600`) | PASS |
| PNG structure & integrity | Signature, `IHDR`, `IDAT`, `IEND`, CRC-32, zero trailing bytes | Full chunk-by-chunk parser + CRC-32 verification | PASS |
| Text chunks (`tEXt`, `zTXt`, `iTXt`) | Strictly rejected (`screenshot_disallowed_png_text_chunk`) | Automatically stripped if present; clean PNGs preserved byte-for-byte | PASS |
| GUI publication gate | Requires `GUI_NOT_RUN: false` in `RESULT_SUMMARY.json` | Emits `GUI_NOT_RUN: false` only after all 10 criteria and 16 PNGs pass; `true` otherwise | PASS |
| Output directory hygiene | No unverified PNGs on failed runs | Raw capture goes to private temp dir; `output/screenshots/` is created only after all 16 PNGs validate | PASS |

### Required DEV-26 Screenshot Inventory (16 Files)

| # | Filename | Min Width x Height | Regex Valid |
|---|---|---|---|
| 1 | `01_projects_mobile.png` | `320x320` | PASS |
| 2 | `02_project_setup_mobile.png` | `320x320` | PASS |
| 3 | `03_team_list_mobile.png` | `320x320` | PASS |
| 4 | `04_team_invitation_mobile.png` | `320x320` | PASS |
| 5 | `05_team_grants_mobile.png` | `320x320` | PASS |
| 6 | `06_custody_safe_status.png` | `320x320` | PASS |
| 7 | `07_binding_staged.png` | `320x320` | PASS |
| 8 | `08_binding_active.png` | `320x320` | PASS |
| 9 | `09_resources_rights.png` | `320x320` | PASS |
| 10 | `10_rotation_confirmation.png` | `320x320` | PASS |
| 11 | `11_transfer_confirmation.png` | `320x320` | PASS |
| 12 | `12_binding_disconnected.png` | `320x320` | PASS |
| 13 | `13_diagnostics_scoped.png` | `320x320` | PASS |
| 14 | `14_mobile_320px.png` | `320x320` | PASS |
| 15 | `15_desktop_responsive.png` | `1200x600` | PASS |
| 16 | `16_english_management.png` | `320x320` | PASS |

---

## 4. Forbidden-Leak & Secret Hygiene Scanner

`docs/development/DEV-26/run_functional.py` scans both `stdout` and `stderr` of public steps and `dev26_functional` before writing `functional.stdout.txt` / `functional.stderr.txt`. Any match withholds raw output and fails closed with `failure_class: PRIVATE_OUTPUT_WITHHELD`.

### Blocked Literal & Pattern Classes

- **Synthetic BYOB tokens (must never appear in logs/DOM/API/stdout):** `DEV14_TEST:`, `DEV26_TEST:` (both literal byte match and regex `\bDEV14_TEST:...`, `\bDEV26_TEST:...`).
- **Real Telegram bot token shape:** `\b\d{6,}:[A-Za-z0-9_-]{20,}\b`.
- **Session, CSRF & auth headers/cookies:** `genezis_session=`, `genezis_csrf=`, `Set-Cookie:`, `Cookie:`, `Authorization: Bearer`.
- **Database DSNs & ephemeral credentials:** `postgresql://`, `postgres://`, plus the runtime-generated `DEV26_PG_PASSWORD` secret.
- **Private keys & VCS tokens:** `-----BEGIN ... PRIVATE KEY-----`, `gh[pousr]_...`, `github_pat_...`, and generic `session_mac`/`bot_token`/`access_token`/`refresh_token`/`secret_key`/`private_key` assignments (`>= 16` chars).
- **Stdout cap:** `functional.stdout.txt` capped at `240 KiB` (`245760` bytes), safely under `scripts/ci/run_functional_ci.py`'s `256 KiB` ceiling.
- **Safe failure classifier:** Emits strictly bounded `[A-Za-z0-9._-]{1,64}` tags (`BROWSER_FAIL_C...`, `PANIC_26_C...`, `SCREENSHOT_VERIFICATION_FAILED`, `VENDOR_TG_JS_MISMATCH`, `PRIVATE_OUTPUT_WITHHELD`, etc.) without leaking raw paths or payloads.

---

## 5. Exact `DEV26_*` Environment Contract for Stream 9

`docs/development/DEV-26/run_functional.py` compiles `genezis-core` (`--locked --release`) and the test binary (`cargo +1.85.0 test --locked --no-run -p genezis-runtime --test dev26_functional --features dev07-isolated-harness`), starts an isolated TLS `verify-full` `postgres:16.8-alpine` container (`s10-dev26-pg-<hex8>`, `--tmpfs /var/lib/postgresql/data`, bound strictly to `127.0.0.1:0`, blank `dev26_core` database verified at `0` public tables), and runs the test binary with:

```text
<dev26_functional_bin> --include-ignored --nocapture --test-threads=1
```

| Environment Variable | Value Provided by `run_functional.py` |
|---|---|
| `DEV26_CORE_BIN` | Absolute path to freshly built release `genezis-core` binary |
| `DEV26_NODE_BIN` | Absolute path to verified pinned `Node v22.14.0` executable |
| `DEV26_CHROME_BIN` | Absolute path to headless Chromium/Chrome binary (`DEV26_CHROME_BIN` -> `DEV25_CHROME_BIN` -> `PATH`) |
| `DEV26_REPO_ROOT` | Absolute path to repository checkout root |
| `DEV26_PG_HOST` | `127.0.0.1` |
| `DEV26_PG_PORT` | Ephemeral loopback TCP port mapped to container `5432/tcp` |
| `DEV26_PG_DB` | `dev26_core` (verified `0` public tables before launch) |
| `DEV26_PG_USER` | `postgres` |
| `DEV26_PG_PASSWORD` | Ephemeral per-run 24-byte URL-safe token (tracked in `private_values`) |
| `DEV26_PG_CA_PATH` | Path to ephemeral per-run synthetic CA certificate (`ca.crt`) for `sslmode=verify-full` |
| `DEV26_SCHEMA_10` | Path to `docs/development/DEV-10/migrations/001_isolated_identity_session.sql` |
| `DEV26_SCHEMA_11` | Path to `docs/development/DEV-11/migrations/001_isolated_mfa.sql` |
| `DEV26_WORK_DIR` | Pre-created isolated temp directory for S9 runtime scratch/configs |
| `DEV26_SCREENSHOT_DIR` | Pre-created private raw screenshot directory where S9 writes all 16 exact PNG files |

### Required Outputs from `dev26_functional` (Stream 9)

1. Exit code `0` within `600s` timeout.
2. Standard Rust test summary matching `test result: ok. <N>=1+ passed; 0 failed; 0 ignored;`.
3. All 10 criterion markers printed to stdout: `DEV26_CRITERION_01=PASS` through `DEV26_CRITERION_10=PASS`.
4. All 16 required PNG files (exact filenames in Section 3) written into `DEV26_SCREENSHOT_DIR` with dimensions `>= 320x320` (`>= 1200x600` for `15_desktop_responsive.png`) and `<= 4096x4096`.
5. Optional structured browser failure line `DEV26_BROWSER_FAIL: C<NN>_<UPPER_TAG>` for safe classification into `BROWSER_FAIL_C<NN>_<UPPER_TAG>`.
6. Zero forbidden secret/token/cookie/DSN strings printed to stdout or stderr.

---

## 6. Local Preflight Verification Results

Executed on Windows worktree (`s10-dev26-ci-runner`) using non-agent tools only (full Linux Docker/Chromium/Rust functional execution is scheduled for Wave 3 via `.github/workflows/functional-test-ci.yml`):

- `python -m py_compile docs/development/DEV-26/run_functional.py`: **PASS** (`__pycache__` cleaned after verification).
- Isolated unit tests (`tempfile.TemporaryDirectory()`, `PYTHONDONTWRITEBYTECODE=1`):
  - `validate_and_strip_png_bytes` & `sanitize_and_stage_pngs`: verified exact byte-for-byte preservation for clean 16-PNG sets, automatic stripping of `tEXt`/`zTXt`/`iTXt` chunks into valid CRC-verified PNGs accepted by `scripts/ci/run_functional_ci.py:validate_png_bytes`, and fail-closed rejection of missing PNGs, unexpected extra files, bad CRC, undersized dims, and >2 MiB files.
  - `contains_sensitive_output`: verified detection of `DEV14_TEST:`, `DEV26_TEST:`, real Telegram bot token pattern, `genezis_session=`, `Set-Cookie:`, `postgresql://`, `PRIVATE KEY-----`, and ephemeral `pg_password`, with zero false positives on safe `DEV26_CRITERION_01=PASS` logs.
  - `verify_mini_app_dist`: verified acceptance of exact vendored `telegram-web-app.js` (`127770` bytes, matching SHA-256) + hashed assets, and rejection of tampered vendor JS or `.map` files.
  - `classify_safe_failure`: verified bounded `[A-Za-z0-9._-]{1,64}` tags for `BROWSER_FAIL_C06_CUSTODY`, `PANIC_26_C05_dev26_functional.rs_142`, `PRIVATE_OUTPUT_WITHHELD`, `SCREENSHOT_VERIFICATION_FAILED`, and `VENDOR_TG_JS_MISMATCH`.
- Formatting hygiene: both deliverables verified LF-only (`0` CR bytes) and `0` tab characters.
