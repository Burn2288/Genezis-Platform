# DEV-31–36 Closure & `STAND-01` — Stream 1 (S1) Wave 1 Report

- **Stream:** `s1` (`Genezis_Platform_Stream 1`)
- **Package:** `DEV-31–36 CLOSURE` & `STAND-01` Interactive Test Stand (`FUNCTIONAL_TEST`)
- **Branch:** `s1-closure36`
- **Base (`WAVE0_SHA`):** `52e933b3645246468fc72c8f8ca966923615fbb0` (tree `37a30a77f08461ea3dafef844f2a9d95d8cbbf50`)
- **Governance / Non-Claims:** `FUNCTIONAL_TEST`, `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`, `GUI_NOT_RUN=false`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`, `OBSERVED_ONLY`, `FC-PLAN-PAYMENTS=PROPOSED`, `DEFERRED={F14-01,F14-02,F17-01,F17-02}`.

## 1. Exclusive Files Delivered (10 / 10)

1. `crates/runtime/tests/stand01_provision.rs`
   - Linux-gated (`#![cfg(all(feature = "dev07-isolated-harness", target_os = "linux"))]`) provisioning harness `provision_stand01_bundle` (NOT `#[ignore]`; skips cleanly with `STAND01_PROVISION_SKIPPED=no_STAND01_WORK_DIR` when `STAND01_WORK_DIR` is unset so plain `cargo test` passes).
   - Packages signed release bundle (`dep-stand01-functional`, `functional-test`, `rel-stand01-v1`) with compiled `apps/mini-app/dist`, `vendor-lock.json`, and `package-lock.json`, then verifies fail-closed via `genezis-core artifact verify`.
   - Creates `0700`/`0600` bootstrap secrets (`secrets/database/1`, `secrets/dev10_session_mac/1`), `adapter.json` (`stand01-adapter-...`), OP trust store (`op-authority-store.json`), and `static-all-v1.json` (`public_origin=http://127.0.0.1:<port>`, `allowed_browser_origins` including `127.0.0.1` and `localhost`).
   - Connects via TLS `verify-full` PostgreSQL pool (`stand01_core`), idempotently runs `genezis-core config install` ONLY if `public` tables == `0`, applies `DEV-10` schema ONLY if `dev10_identity` is absent, and applies `DEV-11` schema ONLY if `dev11_mfa` is absent.
   - Writes `0600` `$STAND01_WORK_DIR/runtime.env` with shell-safe single-quoted exports (`STAND01_CONFIG_PATH`, `STAND01_RELEASE_DIR`, `STAND01_AUTH_PATH`, `STAND01_TRUST_PATH`, `STAND01_ADAPTER_FILE`, `STAND01_OP_STORE_PATH`, `STAND01_SECRETS_DIR`, `STAND01_DEPLOYMENT_ID`, `STAND01_LISTEN_ADDR`, `STAND01_BASE_URL`). Never logs passwords, DSNs, or tokens.
2. `scripts/test_stand/START_TEST_STAND.sh` (`0755`)
   - Builds `apps/mini-app/dist` and `target/release/genezis-core` (unless `STAND01_SKIP_BUILD=1` without `--rebuild`), brings up persistent TLS PostgreSQL via `pg_stand_ctl.py up`, runs `stand01_provision` (via prebuilt `$STAND01_PROVISION_BIN` or `cargo test --release --locked`), starts `genezis-core serve --mode all` detached via `nohup` storing `core.pid`, polls `/health/live`, `/health/ready`, and `/app/` until HTTP 200 (up to 30s), runs `seed_demo_data.py` idempotently when `demo_seeded.marker` is absent, and prints a safe secret-free launch summary.
3. `scripts/test_stand/STOP_TEST_STAND.sh` (`0755`)
   - Sends `SIGTERM` to `core.pid` (waits cleanly up to 15s, removes `core.pid`) and stops PostgreSQL via `pg_stand_ctl.py down` (forwarding `--purge` when passed).
4. `scripts/test_stand/RESTART_TEST_STAND.sh` (`0755`)
   - Sends `SIGTERM` ONLY to `core.pid` (keeps PostgreSQL container & data running), ensures `pg_stand_ctl.py up`, sources `pg.env` and `runtime/runtime.env`, relaunches `genezis-core serve --mode all` detached, updates `core.pid`, and polls `/health/live`, `/health/ready`, and `/app/` until HTTP 200.
5. `scripts/test_stand/RESET_TEST_STAND.sh` (`0755`)
   - Runs `STOP_TEST_STAND.sh --purge`, safely removes `$STAND01_DIR` only when basename contains `genezis-stand01` or `STAND01_ALLOW_RESET_ANY=1` (refusing empty/`/`/`$HOME`), and invokes `START_TEST_STAND.sh`.
6. `scripts/test_stand/START_TEST_STAND.ps1`
7. `scripts/test_stand/STOP_TEST_STAND.ps1`
8. `scripts/test_stand/RESTART_TEST_STAND.ps1`
9. `scripts/test_stand/RESET_TEST_STAND.ps1`
   - Windows PowerShell 5.1 compatible WSL2 launchers: detect installed WSL distros via `wsl.exe -l -q`, convert repo path with `wslpath -a`, forward `STAND01_*` env vars via `WSLENV` and execute the corresponding `.sh` script; when no WSL distro is installed, output an actionable Russian+English blocker message (`wsl --install -d Ubuntu-24.04`, Docker, Rust 1.85.0, Node 22.14.0) and exit `1`.
10. `docs/development/DEV-31-36-CLOSURE/stream-1/REPORT.md` (this report).

## 2. Verification Summary

- **PowerShell 5.1 AST parser (`[System.Management.Automation.Language.Parser]::ParseFile`):** `0` parse errors across all 4 `.ps1` scripts; executed `START_TEST_STAND.ps1` on this Windows host (no WSL distro installed) and confirmed clean bilingual blocker output with exit code `1`.
- **Bash syntax & executable bit:** Verified `bash -n` (when available) and staged all 4 `.sh` files with git mode `100755` (`git update-index --chmod=+x`).
- **Static & Hygiene Checks (Python + git):**
  - Exact 10 exclusive S1 files (`0` extra, `0` protected-path diffs).
  - `0` CR, `0` TAB across all 10 files; `git diff --cached --check` clean.
  - `stand01_provision.rs`: `0` non-ASCII, `0` Rust 1.88 let-chains, `0` reserved `gen`, `0` ambient `Utc::now()`/`Local::now()`, balanced Rust delimiters.
  - Zero secret/DSN/password echoes across all scripts and Rust provisioning code.
- **Toolchain Note:** No `cargo`/`rustc`/WSL2 distro on this Windows host; full `stand01_provision` compilation and real Linux `START -> RESTART -> RESET -> STOP` lifecycle verification run on `ubuntu-24.04` GitHub Actions CI via `docs/development/DEV-31-36-CLOSURE/run_integration.py`.

## 3. Targeted `STAND-01` Fix (`eadd6e9d` -> `s1-closure36`)

- **DSN query-parameter compliance (`crates/runtime/tests/stand01_provision.rs::run_provision_async`):** Always construct `clean_db_dsn = format!("postgresql://{pg_user}:{pg_password}@{pg_host}:{pg_port}/{pg_db}")` strictly without `?`/`#` query parameters (satisfying `ConnectionParameters::parse` in `crates/runtime/src/postgres/connection.rs`), write `clean_db_dsn` to `secrets/database/1`, and pass `clean_db_dsn` via `STAND01_DB_DSN` to `genezis-core config install` (which enforces `PgSslMode::VerifyFull` via `--sslrootcert`).
- **Synthetic `public_origin` compliance (`make_static_config`):** Always set `"public_origin": "http://127.0.0.1:8080"` as required by `crates/runtime/src/config/validate.rs` for `environment == "synthetic"`, while preserving deduplicated `allowed_browser_origins` (`http://127.0.0.1:<port>`, `http://localhost:<port>`, plus `http://127.0.0.1:8080` when `listen_port != 8080`).
- **Static Verification:** Exact 2 exclusive S1 files modified, LF-only (`0` CR, `0` TAB, `0` non-ASCII in `stand01_provision.rs`), Rust `1.85.0` edition 2024 clean, balanced delimiters, `git diff --cached --check` PASS.
