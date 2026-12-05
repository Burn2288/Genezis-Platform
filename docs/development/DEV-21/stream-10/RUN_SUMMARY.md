# DEV-21 Functional Run Summary (`dev21-functional-01`)

## 1. Tested Source Provenance
- **Tested Source commit (`S21`):** `354c38844b12a4ef7a6c03f612a510677e3a673e`
- **Tested Source tree (`S21_TREE`):** `fcf5473a74998be7ee5b1e909307f04bd6c167b6`
- **CI control workflow:** `.github/workflows/functional-test-ci.yml` on `main` (`6a2ad0d6d9f4b0bf9d10143721c575bafb03b92e`)
- **GitHub Actions run:** [`47563513954`](https://github.com/Burn2288/Genezis-Platform/actions/runs/47563513954) (`run_label: dev21-functional-01`)
- **Verified CI artifact:** `genezis-ci-functional-dev21-functional-01-47563513954-1`

## 2. Archived Safe Evidence (`docs/development/DEV-21/stream-10/results/functional-01/`)
- `CI_RUN_MANIFEST.json` — `status: RUNNER_PASSED`, `preflight_ok: true`, `runner_exit: 0`, `cleanup_ok: true`, `verified_commit == 354c38844b12a4ef7a6c03f612a510677e3a673e`, `verified_tree == fcf5473a74998be7ee5b1e909307f04bd6c167b6`
- `RESULT_SUMMARY.json` — `status: FUNCTIONAL_SCENARIOS_PASSED`, `criteria: {"1".."10": "PASS"}`, `build_exit: 0`, `test_exit: 0`, `cleanup_ok: true`, `failed_stage: null`, `failure_class: null`
- `functional.stdout.txt` — `DEV21_CRITERION_02=PASS` through `DEV21_CRITERION_10=PASS`, `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 5.85s` (zero private values or secrets)

## 3. Execution Environment & Result Summary
- **Toolchain & runner:** Linux GitHub-hosted runner, `rustc 1.85.0 (4d91de4e4 2025-02-17)`, `cargo 1.85.0 (d73d2caf9 2024-12-31)`, `Python 3.12.16`, `OpenSSL 3.0.13`, `Docker 28.0.4` (isolated TLS PostgreSQL + UID `10001` probe)
- **Runner:** `docs/development/DEV-21/run_functional.py`
- **Schemas applied:**
  - `docs/development/DEV-10/migrations/001_isolated_identity_session.sql`
  - `docs/development/DEV-11/migrations/001_isolated_mfa.sql`
- **Criteria outcome:** All 10 criteria (`1`–`10`) `PASS` on the single connected functional run (`1 passed; 0 failed` in `5.85s`).
- **Pre-CI preflight impact:** Pre-CI static review (`docs/development/DEV-21/stream-10/PREFLIGHT_REVIEW.md`, commit `fb60175f`) identified 2 Criterion 10 support pagination bound mismatches (`messages` `limit: 10` vs `page(limit, 1)` and `history` `limit: 10` vs `page(limit, 5)`), which `s9` fixed in commit `f387f46b` prior to composing tested Source `354c38844b12a4ef7a6c03f612a510677e3a673e`, resulting in zero failed CI runs.

## 4. Policy Boundaries & Deferred Items
- `GUI_NOT_RUN: true`
- `achieved_level: NONE`
- `production_ready: false`
- `audit_2: NOT_REQUIRED_FOR_FUNCTIONAL_TEST` (independent Chief Auditor review remains separate; this engineering run summary does not grant independent `PASS`)
- Deferred items preserved unchanged without `PASS`:
  - `F14-01`, `F14-02`, `F17-02`: `DEFERRED_TO_LATER_FUNCTIONAL_TEST`
  - `F17-01`: `DEFERRED_TO_STANDARD`
