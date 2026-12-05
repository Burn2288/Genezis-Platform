# DEV-22 Functional Run Summary (`dev22-functional-01`)

## 1. Tested Source Provenance
- **Tested Source commit (`S22`):** `2092fe5e115897a6901372952ae21ecb7b5f66b9`
- **Tested Source tree (`S22_TREE`):** `1db8940b9984f354ac0168ba1e5d5effec3a5cd9`
- **CI control workflow:** `.github/workflows/functional-test-ci.yml` on `main` (`6a2ad0d6d9f4b0bf9d10143721c575bafb03b92e`)
- **GitHub Actions run:** [`47571958298`](https://github.com/Burn2288/Genezis-Platform/actions/runs/47571958298) (`job 145836599761`, `run_label: dev22-functional-01`)
- **Verified CI artifact:** `genezis-ci-functional-dev22-functional-01-47571958298-1` (`id 15954900489`)

## 2. Archived Safe Evidence (`docs/development/DEV-22/stream-10/results/functional-01/`)
- `CI_RUN_MANIFEST.json` — `status: RUNNER_PASSED`, `preflight_ok: true`, `runner_exit: 0`, `cleanup_ok: true`, `verified_commit == 2092fe5e115897a6901372952ae21ecb7b5f66b9`, `verified_tree == 1db8940b9984f354ac0168ba1e5d5effec3a5cd9`
- `RESULT_SUMMARY.json` — `status: FUNCTIONAL_SCENARIOS_PASSED`, `criteria: {"1".."10": "PASS"}`, `build_exit: 0`, `test_exit: 0`, `cleanup_ok: true`, `failed_stage: null`, `failure_class: null`
- `functional.stdout.txt` — `DEV22_CRITERION_02=PASS` through `DEV22_CRITERION_10=PASS`, `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 7.11s` (zero private secrets or traces)

## 3. Execution Environment & Result Summary
- **Toolchain & runner:** Linux GitHub-hosted runner, `rustc 1.85.0 (4d91de4e4 2025-02-17)`, `cargo 1.85.0 (d73d2caf9 2024-12-31)` (`--locked`), `Python 3.12.16`, `OpenSSL 3.0.13`, `Docker 28.0.4` (isolated TLS PostgreSQL + UID `10001` probe with private `/private/dev22` tmpfs)
- **Runner:** `docs/development/DEV-22/run_functional.py`
- **Schemas applied:**
  - `docs/development/DEV-10/migrations/001_isolated_identity_session.sql`
  - `docs/development/DEV-11/migrations/001_isolated_mfa.sql`
- **Criteria outcome:** All 10 criteria (`1`–`10`) `PASS` on the single connected functional run (`1 passed; 0 failed` in `7.11s`).
- **Pre-CI preflight:** Pre-CI static review (`docs/development/DEV-22/stream-10/PREFLIGHT_REVIEW.md`, commit `2092fe5e115897a6901372952ae21ecb7b5f66b9`) returned `PREFLIGHT_OK` with 0 blocking defects, resulting in a single-shot 10/10 Linux CI pass.

## 4. Policy Boundaries & Deferred Items
- `GUI_NOT_RUN: true`
- `achieved_level: NONE`
- `production_ready: false`
- `audit_2: NOT_REQUIRED_FOR_FUNCTIONAL_TEST` (independent Chief Auditor review remains separate; this engineering run summary does not grant independent `PASS`)
- Deferred items preserved unchanged without `PASS`:
  - `F14-01`, `F14-02`, `F17-02`: `DEFERRED_TO_LATER_FUNCTIONAL_TEST`
  - `F17-01`: `DEFERRED_TO_STANDARD`
