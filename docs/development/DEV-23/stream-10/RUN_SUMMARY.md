# DEV-23 Isolated Functional Test CI Run Summary (Stream 10)

## 1. Authoritative References & Passing Tested Source

- **Tested Source commit:** `d16b3fee162fceb3731964632d580b24750c9682` (branch `dev/dev-23-core-runtime-operations`)
- **Tested Source tree:** `9ed93322e62df30f98ca4b79fc6e0a4ff187b33d`
- **CI control ref (`main`):** `6a2ad0d6d9f4b0bf9d10143721c575bafb03b92e` (tree `d301492afc437a58569fed40268efa3f147c8652`)
- **Base delivery (DEV-22-R1):** `97e1954dd9d0874bed5e88a66bd7d52f65621033` (tree `fa9e50896f542aba233f31a1992d6cbf8119d3aa`)
- **Passing GitHub Actions run:** `47586217994` (`run_label=dev23-functional-04`, artifact `genezis-ci-functional-dev23-functional-04-47586217994-1`)
- **Runner:** `docs/development/DEV-23/run_functional.py`
- **Toolchain & environment (from `CI_RUN_MANIFEST.json`):** `rustc 1.85.0 (4d91de4e4 2025-02-17)`, `cargo 1.85.0 (d73d2caf9 2024-12-31)`, `Python 3.12.16`, `Docker 28.0.4`, `OpenSSL 3.0.13`

---

## 2. Passing CI Result (`dev23-functional-04`)

| Field | Value |
|---|---|
| `CI_RUN_MANIFEST.json` status | `RUNNER_PASSED` (`runner_exit=0`, `preflight_ok=true`) |
| `RESULT_SUMMARY.json` status | `FUNCTIONAL_SCENARIOS_PASSED` (`build_exit=0`, `test_exit=0`) |
| Criteria passed | `10/10` (`DEV23_CRITERION_01=PASS` through `DEV23_CRITERION_10=PASS`) |
| Functional body duration | `183.84s` (`test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out`) |
| Cleanup | `cleanup_ok=true` |
| Governance flags | `production_ready=false`, `achieved_level=NONE`, `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `GUI_NOT_RUN=true` |
| Failure diagnostics | `error=null`, `failed_stage=null`, `failure_class=null` |

All 10 DEV-23 functional criteria passed inside the isolated Linux TLS PostgreSQL (`postgres:16.8-alpine`, 100% blank `postgres` DB) + non-root `debian:trixie-slim` probe container after passing `unit-core`, `unit-core-ops`, `regression-dev20-22`, `build-core`, and `build-functional` with `--locked`.

---

## 3. Honest Chronological CI Run Log

All DEV-23 CI attempts are preserved transparently below without omitting failed runs:

| Run Label | GitHub Run ID | Candidate Commit | Outcome | Failed Stage / Root Cause & Resolution |
|---|---|---|---|---|
| `dev23-functional-01` | `47584219251` | `5a65f0e25a425b7dca21dd71cb947bb701f48f43` | `FAILED` | Failed at `unit-core` with opaque `failure_class=ValueError` (wrapper withheld raw stderr on failure). Resolved by adding bounded safe diagnostic tag extraction (`classify_safe_failure`, `[A-Za-z0-9._-]{1,64}`) in `docs/development/DEV-23/run_functional.py` (`s9`). |
| `dev23-functional-02` | `47585208218` | `7f0697abd90c4ab2d00d3db1cd8b43917ea8aba4` | `FAILED` | `genezis-runtime` compiled cleanly; failed at `unit-core` with `E0716_main.rs_1330` (temporary `Vec<OsString>` dropped while borrowed in `mod dev23_cli_tests`). Resolved by binding `v_bundle_args`, `srv_args`, `sw_args`, and `rec_args` in `apps/core/src/main.rs` (`s3`). |
| `dev23-functional-03` | `47585573675` | `12f0513b4a8438068154688c968b34c72a75a2ed` | `FAILED` | Passed `unit-core`, `unit-core-ops`, `regression-dev20-22`, and `build-core`; failed at `build-functional` with `E0599` (missing `sqlx::ConnectOptions` import for `.disable_statement_logging()` at `crates/runtime/tests/dev23_functional.rs:387`). Resolved by importing `sqlx::ConnectOptions` in `dev23_functional.rs` and unpacking `--message-format=json` compiler messages in `run_functional.py` (`s9`). |
| `dev23-functional-04` | `47586217994` | `d16b3fee162fceb3731964632d580b24750c9682` | **`PASSED`** | `RUNNER_PASSED` / `FUNCTIONAL_SCENARIOS_PASSED`; `10/10` criteria `PASS` in `183.84s`; `cleanup_ok=true`; `production_ready=false`; `achieved_level=NONE`; `GUI_NOT_RUN=true`. |

*(Note: Prior to `dev23-functional-01`, Stream 10 pre-CI static preflight review `docs/development/DEV-23/stream-10/PREFLIGHT_REVIEW.md` caught and resolved `chrono::Utc::now()` without `clock` feature in `core_ops/mod.rs` and `dev23_functional.rs`, `migrations/phase0.sql` rejection in `core_ops/migrate.rs`, and missing `--lib` in `regression-dev20-22`.)*

---

## 4. Archived Verified Artifacts (`functional-04`)

Strictly the 3 staged public artifacts from run `47586217994` (`genezis-ci-functional-dev23-functional-04-47586217994-1`) are archived as clean LF-only (`0` CR, `0` tab) verbatim copies:

| Archived Path | Bytes | SHA-256 |
|---|---:|---|
| `docs/development/DEV-23/stream-10/results/functional-04/CI_RUN_MANIFEST.json` | `1369` | `4e8c513e3dd834cfeca92132f31a79678450548faf17479f1418bb1138aec974` |
| `docs/development/DEV-23/stream-10/results/functional-04/RESULT_SUMMARY.json` | `535` | `a0c3e9eb4e2c676424e7461164c9581d8e55e84108e8d073083b5e361ce6975b` |
| `docs/development/DEV-23/stream-10/results/functional-04/functional.stdout.txt` | `383` | `fd4451939131ab203bcb242d4d075db8fa35f8cc696973645f560d2a4942e574` |

---

## 5. Consistency & Protected-Path Verification

- **Exact Tested Source binding:** Both `CI_RUN_MANIFEST.json` (`verified_commit` / `verified_tree`) and `RESULT_SUMMARY.json` (`source` / `tree`) match `d16b3fee162fceb3731964632d580b24750c9682` / `9ed93322e62df30f98ca4b79fc6e0a4ff187b33d`.
- **No self-SHA or extra/sensitive files:** This archive adds strictly the 3 staged CI files plus this `RUN_SUMMARY.md` (no self-SHA embedded; zero raw secrets, DSNs, private keys, tokens, or temp directories).
- **Protected paths untouched (`97e1954d..d16b3fee`):** Verified via `git diff --stat` that `Cargo.lock`, `vendor/`, frozen `docs/d2/v2/`, `docs/development/DEV-10/migrations/*.sql`, `docs/development/DEV-11/migrations/*.sql`, DEV-20..22 product modules, and `main` (`6a2ad0d6d9f4b0bf9d10143721c575bafb03b92e`) remain completely untouched.
- **No executable changes in archival delivery:** This archival commit modifies zero Rust source files, zero tests, zero Cargo manifests, and zero runner scripts; all tested source inputs remain byte-identical to Tested Source `d16b3fee162fceb3731964632d580b24750c9682`.
