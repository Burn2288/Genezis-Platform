# DEV-22-CORRECTION-R1 Functional Run Summary (`dev22-functional-02`)

## 1. Tested Source Provenance
- **Tested Source commit (`S22_R1`):** `2d66ef44794de05791602b5688d5cf05a70d9a7c`
- **Tested Source tree (`S22_R1_TREE`):** `8654fddb270d16cdeb2b2da2e53857c31c91df3d`
- **CI control workflow:** `.github/workflows/functional-test-ci.yml` on `main` (`6a2ad0d6d9f4b0bf9d10143721c575bafb03b92e`)
- **Confirming GitHub Actions run:** [`47574930287`](https://github.com/Burn2288/Genezis-Platform/actions/runs/47574930287) (`job 145845972528`, `run_label: dev22-functional-02`)
- **Verified CI artifact:** `genezis-ci-functional-dev22-functional-02-47574930287-1` (`id 15956260890`)
- **Preserved prior run (`functional-01`):** [`47571958298`](https://github.com/Burn2288/Genezis-Platform/actions/runs/47571958298) on original Tested Source `2092fe5e115897a6901372952ae21ecb7b5f66b9` (archived unchanged under `docs/development/DEV-22/stream-10/results/functional-01/` and `RUN_SUMMARY.md`).

## 2. Archived Safe Evidence (`docs/development/DEV-22/stream-10/results/functional-02/`)
- `CI_RUN_MANIFEST.json` — `status: RUNNER_PASSED`, `preflight_ok: true`, `runner_exit: 0`, `cleanup_ok: true`, `verified_commit == 2d66ef44794de05791602b5688d5cf05a70d9a7c`, `verified_tree == 8654fddb270d16cdeb2b2da2e53857c31c91df3d`
- `RESULT_SUMMARY.json` — `status: FUNCTIONAL_SCENARIOS_PASSED`, `criteria: {"1".."10": "PASS"}`, `build_exit: 0`, `test_exit: 0`, `cleanup_ok: true`, `failed_stage: null`, `failure_class: null`
- `functional.stdout.txt` — `DEV22_CRITERION_02=PASS` through `DEV22_CRITERION_10=PASS`, `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 6.44s` (zero private secrets or traces)

## 3. Correction Scope & Execution Summary
- **Resolved blockers:**
  - `B22-01` — `delete_global_profile`, `quorum::execute_source_lane`, and `restore_from_snapshot` replay keep unfinished deletions in `DELETION_PENDING` (`Applying`) with immediate field wipe, promoting to terminal `DELETED` + `CONFIRMED` atomically strictly upon exact 5-lane quorum confirmation (`ReadGlobalProfileDeletionStatus` verified with zero leaked personal fields).
  - `B22-02` — `restore_from_snapshot` computes and seals authoritative generation-bound `required_restore_targets`; `attempt_restore_reopen` verifies full 5-lane quorum + current-generation `RESTORE` ACK across EVERY mandatory target and rejects stale, partial, or arbitrary substitute watermarks.
- **Toolchain & runner:** Linux GitHub-hosted runner, `rustc 1.85.0 (4d91de4e4 2025-02-17)`, `cargo 1.85.0 (d73d2caf9 2024-12-31)` (`--locked`), `Python 3.12.16`, `OpenSSL 3.0.13`, `Docker 28.0.4` (isolated TLS PostgreSQL + UID `10001` probe with private `/private/dev22` tmpfs)
- **Runner:** `docs/development/DEV-22/run_functional.py`
- **Schemas applied:**
  - `docs/development/DEV-10/migrations/001_isolated_identity_session.sql`
  - `docs/development/DEV-11/migrations/001_isolated_mfa.sql`
- **Criteria outcome:** All 10 criteria (`1`–`10`) `PASS` on the single connected functional run (`1 passed; 0 failed` in `6.44s`) after `PREFLIGHT_REVIEW_R1.md` (`PREFLIGHT_OK`).

## 4. Policy Boundaries & Deferred Items
- `GUI_NOT_RUN: true`
- `achieved_level: NONE`
- `production_ready: false`
- `audit_2: NOT_REQUIRED_FOR_FUNCTIONAL_TEST` (independent Chief Auditor review remains separate; this engineering run summary does not grant independent `PASS`)
- Deferred items preserved unchanged without `PASS`:
  - `F14-01`, `F14-02`, `F17-02`: `DEFERRED_TO_LATER_FUNCTIONAL_TEST`
  - `F17-01`: `DEFERRED_TO_STANDARD`
