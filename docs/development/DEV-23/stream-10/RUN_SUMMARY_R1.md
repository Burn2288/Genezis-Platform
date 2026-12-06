# DEV-23-CORRECTION-R1 Isolated Functional Test CI Run Summary (Stream 10)

## 1. Authoritative References & Passing R1 Tested Source

- **Passing R1 Tested Source commit:** `85d71fa2b0e094cc5e417fe6bdfaf5b1d8c14300` (branch `dev/dev-23-core-runtime-operations`)
- **Passing R1 Tested Source tree:** `d5053193dc0b63bffd1cd2cce2bada304285619e`
- **CI control ref (`main`):** `6a2ad0d6d9f4b0bf9d10143721c575bafb03b92e` (tree `d301492afc437a58569fed40268efa3f147c8652`)
- **Prior DEV-23 initial delivery:** `1dc180cd8b55de03a9be84dd0532accdc573089c` (`dev23-functional-04`, run `47586217994`, Tested Source `d16b3fee162fceb3731964632d580b24750c9682`, tree `9ed93322e62df30f98ca4b79fc6e0a4ff187b33d`)
- **Base delivery (DEV-22-R1):** `97e1954dd9d0874bed5e88a66bd7d52f65621033` (tree `fa9e50896f542aba233f31a1992d6cbf8119d3aa`)
- **Passing GitHub Actions run:** `47623109556` (`run_label=dev23-functional-06`, artifact `genezis-ci-functional-dev23-functional-06-47623109556-1`)
- **Runner:** `docs/development/DEV-23/run_functional.py`
- **Toolchain & environment (from `CI_RUN_MANIFEST.json`):** `rustc 1.85.0 (4d91de4e4 2025-02-17)`, `cargo 1.85.0 (d73d2caf9 2024-12-31)`, `Python 3.12.16`, `Docker 28.0.4`, `OpenSSL 3.0.13`

---

## 2. Passing CI Result (`dev23-functional-06`)

| Field | Value |
|---|---|
| `CI_RUN_MANIFEST.json` status | `RUNNER_PASSED` (`runner_exit=0`, `preflight_ok=true`) |
| `RESULT_SUMMARY.json` status | `FUNCTIONAL_SCENARIOS_PASSED` (`build_exit=0`, `test_exit=0`) |
| Criteria passed | `10/10` (`DEV23_CRITERION_01=PASS` through `DEV23_CRITERION_10=PASS`) |
| Functional body duration | `29.18s` (`test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out`) |
| Cleanup | `cleanup_ok=true` |
| Governance flags | `production_ready=false`, `achieved_level=NONE`, `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `GUI_NOT_RUN=true` |
| Failure diagnostics | `error=null`, `failed_stage=null`, `failure_class=null` |

All 10 DEV-23-CORRECTION-R1 functional criteria (remediating `B23-01`, `B23-02`, `B23-03`, and `B23-04` with live DEV-21 `OpAuthorityStore`, authoritative post-cold recovery + live DB probe, signed Ed25519 Cold Recovery control-plane authorization, and unified 5-surface `DOC-P04` admission gating) passed inside the isolated Linux TLS PostgreSQL (`postgres:16.8-alpine`, 100% blank `postgres` DB) + non-root `debian:trixie-slim` probe container after passing `unit-core`, `unit-core-ops`, `regression-dev20-22`, `build-core` (`--release --locked`), and `build-functional` (`--locked`).

---

## 3. Honest Chronological CI Run Log (`dev23-functional-01` .. `dev23-functional-06`)

All DEV-23 and DEV-23-CORRECTION-R1 CI attempts are preserved transparently below without omitting failed runs:

| Run Label | Phase | GitHub Run ID | Candidate Commit | Outcome | Failed Stage / Root Cause & Resolution |
|---|---|---|---|---|---|
| `dev23-functional-01` | DEV-23 initial | `47584219251` | `5a65f0e25a425b7dca21dd71cb947bb701f48f43` | `FAILED` | Failed at `unit-core` with opaque `failure_class=ValueError` (wrapper withheld raw stderr on failure). Resolved by adding bounded safe diagnostic tag extraction (`classify_safe_failure`, `[A-Za-z0-9._-]{1,64}`) in `docs/development/DEV-23/run_functional.py` (`s9`). |
| `dev23-functional-02` | DEV-23 initial | `47585208218` | `7f0697abd90c4ab2d00d3db1cd8b43917ea8aba4` | `FAILED` | `genezis-runtime` compiled cleanly; failed at `unit-core` with `E0716_main.rs_1330` (temporary `Vec<OsString>` dropped while borrowed in `mod dev23_cli_tests`). Resolved by binding `v_bundle_args`, `srv_args`, `sw_args`, and `rec_args` in `apps/core/src/main.rs` (`s3`). |
| `dev23-functional-03` | DEV-23 initial | `47585573675` | `12f0513b4a8438068154688c968b34c72a75a2ed` | `FAILED` | Passed `unit-core`, `unit-core-ops`, `regression-dev20-22`, and `build-core`; failed at `build-functional` with `E0599` (missing `sqlx::ConnectOptions` import at `crates/runtime/tests/dev23_functional.rs:387`). Resolved by importing `sqlx::ConnectOptions` and unpacking `--message-format=json` compiler messages (`s9`). |
| `dev23-functional-04` | DEV-23 initial | `47586217994` | `d16b3fee162fceb3731964632d580b24750c9682` | **`PASSED`** | Initial DEV-23 delivery (`1dc180cd8b55de03a9be84dd0532accdc573089c`): `RUNNER_PASSED` / `FUNCTIONAL_SCENARIOS_PASSED`; `10/10` criteria `PASS` in `183.84s`; archived under `results/functional-04/` + `RUN_SUMMARY.md` (preserved untouched). |
| `dev23-functional-05` | DEV-23-R1 | `47621610918` | `cfd4191bbedf39fc7487e1e1250bfa44262b282e` | `FAILED` | Passed `unit-core`, `unit-core-ops`, `regression-dev20-22`, `build-core`, and `build-functional`; failed `functional` with `PANIC_dev23_functional.rs_353` (`wait_for_live` 15s timeout while unoptimized debug `genezis-core` triple SHA-256 release-bundle verification exceeded startup budget). Resolved in `85d71fa2b0e094cc5e417fe6bdfaf5b1d8c14300` by building `genezis-core` with `--release --locked` in `run_functional.py`, raising `wait_for_live` to `30s` in `dev23_functional.rs`, and adding criterion-aware panic telemetry (`s9`). |
| `dev23-functional-06` | DEV-23-R1 | `47623109556` | `85d71fa2b0e094cc5e417fe6bdfaf5b1d8c14300` | **`PASSED`** | `RUNNER_PASSED` / `FUNCTIONAL_SCENARIOS_PASSED`; `10/10` criteria `PASS` in `29.18s`; `cleanup_ok=true`; `production_ready=false`; `achieved_level=NONE`; `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`; `GUI_NOT_RUN=true`. |

*(Note: Prior to `dev23-functional-05`, Stream 10 R1 pre-CI preflight review `docs/development/DEV-23/stream-10/PREFLIGHT_R1_REVIEW.md` caught `BLOCKER-01` in `crates/runtime/tests/dev23_functional.rs:1517` — non-numeric `provider_chat_id`/`provider_user_id` failing `SyntheticUpdate::validate()` — which `s9` fixed in `cfd4191bbedf39fc7487e1e1250bfa44262b282e` before CI dispatch.)*

---

## 4. Archived Verified Artifacts (`functional-06`)

Strictly the 3 staged public artifacts from passing R1 run `47623109556` (`genezis-ci-functional-dev23-functional-06-47623109556-1`) are archived as clean LF-only (`0` CR, `0` tab) verbatim copies:

| Archived Path | Bytes | SHA-256 |
|---|---:|---|
| `docs/development/DEV-23/stream-10/results/functional-06/CI_RUN_MANIFEST.json` | `1369` | `0e3537c5075c8896e0dd1dff22ed2fa175fdb9b0a8e640fcaa384cbc6811e5cb` |
| `docs/development/DEV-23/stream-10/results/functional-06/RESULT_SUMMARY.json` | `535` | `17f57189b7268e642ceac92987d77931b235f2f1a6106eae83f119374385c6c5` |
| `docs/development/DEV-23/stream-10/results/functional-06/functional.stdout.txt` | `382` | `40bf5c812c6f2f740b466255cee3c1676e0ca4ec7a7d161c97807081d4fe0d6a` |

---

## 5. Consistency & Protected-Path Verification

- **Exact Tested Source binding:** Both `CI_RUN_MANIFEST.json` (`verified_commit` / `verified_tree`) and `RESULT_SUMMARY.json` (`source` / `tree`) match `85d71fa2b0e094cc5e417fe6bdfaf5b1d8c14300` / `d5053193dc0b63bffd1cd2cce2bada304285619e`.
- **No self-SHA or extra/sensitive files:** This archive adds strictly the 3 staged `functional-06` CI files plus this `RUN_SUMMARY_R1.md` (no self-SHA embedded; zero raw secrets, DSNs, private keys, tokens, or temp directories).
- **Historical & protected paths preserved untouched:** `docs/development/DEV-23/stream-10/results/functional-04/*`, `docs/development/DEV-23/stream-10/RUN_SUMMARY.md`, `docs/development/DEV-23/HANDOFF.md`, `Cargo.lock`, `vendor/`, frozen `docs/d2/v2/`, `docs/development/DEV-10/migrations/*.sql`, `docs/development/DEV-11/migrations/*.sql`, and `main` (`6a2ad0d6d9f4b0bf9d10143721c575bafb03b92e`) remain completely untouched.
- **No executable changes in archival delivery:** This archival commit modifies zero Rust source files, zero tests, zero Cargo manifests, and zero runner scripts; all tested source inputs remain byte-identical to Tested Source `85d71fa2b0e094cc5e417fe6bdfaf5b1d8c14300`.
