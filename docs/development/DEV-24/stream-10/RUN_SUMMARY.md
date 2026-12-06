# DEV-24 Stream 10 — Confirming CI Run Summary (`dev24-functional-08`)

- **Confirming Run Label:** `dev24-functional-08`
- **GitHub Actions Run ID:** `47636957414`
- **GitHub Actions URL:** `https://github.com/Burn2288/Genezis-Platform/actions/runs/47636957414`
- **Tested Source Commit:** `59464794fd54e29db7d9797b559d1651a4c18962`
- **Tested Source Tree:** `3dcfd53e0f32f5a21d072944964a85c5711034e8`
- **Branch:** `origin/dev/dev-24-core-functional-integration`
- **Runner:** `docs/development/DEV-24/run_functional.py` (`runner_exit=0`, `build_exit=0`, `test_exit=0`)
- **Result Status:** `RUNNER_PASSED` / `FUNCTIONAL_SCENARIOS_PASSED`
- **Test Suites Executed:**
  - `dev23_functional`: `1 passed; 0 failed; 0 ignored` (`DEV23_CRITERION_01..10=PASS`, `34.09s`)
  - `dev24_functional`: `1 passed; 0 failed; 0 ignored` (`DEV24_CRITERION_01..10=PASS`, `28.78s`)
- **Toolchain & Environment:** `rustc 1.85.0 (4d91de4e4 2025-02-17)`, `cargo 1.85.0 (d73d2caf9 2024-12-31)` (`--locked --offline`), `--release genezis-core`, `Docker 28.0.4`, `OpenSSL 3.0.13`, `Python 3.12.16`, isolated TLS `verify-full` PostgreSQL (`postgres:16.8-alpine` blank `postgres` + blank `dev24_core`)
- **Governance & Cleanup Flags:** `cleanup_ok=true` | `GUI_NOT_RUN=true` | `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST` | `production_ready=false` | `achieved_level=NONE` | `external_effects_enabled=false` | `main_unchanged=true`

---

## 1. Archived Verbatim CI Evidence (`results/functional-08/`)

All three artifacts below were archived byte-for-byte from `genezis-ci-functional-dev24-functional-08-47636957414-1` and verified for exact byte length and lowercase SHA-256 digest:

| Archived File | Bytes | SHA-256 (lowercase) |
|---|---:|---|
| `docs/development/DEV-24/stream-10/results/functional-08/CI_RUN_MANIFEST.json` | `1369` | `be110782971b930a9c20a5ae482e4a75a66622e0167966a3594c489aad3d2ed3` |
| `docs/development/DEV-24/stream-10/results/functional-08/RESULT_SUMMARY.json` | `535` | `ce685c072429bf1b627f09cb900341ea4e262a3c91f85e579bfc6955ad4a25dd` |
| `docs/development/DEV-24/stream-10/results/functional-08/functional.stdout.txt` | `765` | `dfb9e8ddb53fd81ec7c2e52f57d4d4f71da2c55bba07090eead8d3bec64fd873` |

---

## 2. Pre-CI Preflight Resolution Recap

Prior to launching `dev24-functional-01`, stream-10 preflight review (`docs/development/DEV-24/stream-10/PREFLIGHT_REVIEW.md` at base `3a13f37dc8fc492ff0bff9505c2905c25ade6b4b`) caught and resolved 4 pre-CI blockers:
- `BLOCKER-01` (`s2`): `crates/runtime/src/core_ops/bootstrap_bridge.rs` `DispatchErrorCode` exhaustive match (`3c136c15d1b35b02ed998adc68676c785727cb27`).
- `BLOCKER-02` (`s5`): `crates/runtime/src/core_ops/worker_bridge.rs` `authority.ingress()` `Result` unwrap (`8d5637eb0467e13b5b73740db9fb2c6024afdc88`).
- `BLOCKER-03` (`s6`): `crates/runtime/src/rules/demo.rs` forwarding `self.effects.run(...)` instead of nonexistent `run_effect`.
- `BLOCKER-04` (`s4`): `crates/runtime/src/core_ops/http_server.rs` `.enable_all()` on `BoundHttpServer::bind` Tokio runtime (`be134fd2baeb083549bf7986059b2dc648ef5bb8`).

---

## 3. Complete CI Attempt History (`dev24-functional-01`..`dev24-functional-08`)

Every CI attempt executed during DEV-24 is recorded honestly below without omitting any failed attempt:

| # | Run Label | Run ID & URL | Tested Commit / Tree | Outcome & Stage | Root Cause & Resolution |
|---|---|---|---|---|---|
| 1 | `dev24-functional-01` | `47630519983` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/47630519983`) | `28ac6ac7e070533cfb866f79208a770aef205caf` / `0e01c00b50daf318d9dc74749d156d131add1b10` | `FAIL` at `unit-core-ops` (`PANIC_bootstrap_bridge.rs_677`) | `dev10.fixture.bootstrap.consume.v1` remained gated behind `dev07-isolated-harness` + `debug_assertions` in `registry.rs`. Fixed by `s2` in `crates/runtime/src/command_dispatch/registry.rs` (`cc9afc698de63d22482cb52315f62eedb0ac4bb5`). |
| 2 | `dev24-functional-02` | `47631232551` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/47631232551`) | `cc9afc698de63d22482cb52315f62eedb0ac4bb5` / `fa3375fb9190c399e912fa8736c120872aeb0d7c` | `PASS` `unit-*`, `regression-domains`, `build-*`, `dev23-functional`; `FAIL` at `dev24-functional` (`PANIC_24_C00_dev24_functional.rs_1228`) | `dev24_functional.rs` `make_static_config` / `config install` permit window & JSON key mismatch (`state`, `config_version`, `candidate_state`, `infra_total_rub`). Fixed by `s9` in `crates/runtime/tests/dev24_functional.rs` (`ee5ac213f235bb91c64fa537d8e28eecd5fe299e`). |
| 3 | `dev24-functional-03` | `47632260923` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/47632260923`) | `ee5ac213f235bb91c64fa537d8e28eecd5fe299e` / `4cb520c31a18fc37e594db71ca530384348810ac` | `PASS` `DEV24_CRITERION_01..04`; `FAIL` at `DEV24_CRITERION_05` (`PANIC_24_C04_dev24_functional.rs_1957`) | BYOB `prepare_resource` ran before `prepare_rotate`, pinning stale `(binding_version=2, binding_epoch=1)` vs rotated `(3, 2)`. Fixed by `s9` ordering `prepare_resource` immediately after rotation (`8620ee6b85e10fffe96c028cb97182b0ad64a5be`). |
| 4 | `dev24-functional-04` | `47633281507` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/47633281507`) | `8620ee6b85e10fffe96c028cb97182b0ad64a5be` / `2b5d1b0f96aa259703fbd46c78d4a922987a2f49` | `PASS` `DEV24_CRITERION_01..06`; `FAIL` at `DEV24_CRITERION_07` (`PANIC_24_C06_dev24_functional.rs_979`) | `support_pages` sent `cursor` and read `d["page"]` instead of `after_version` / `d[kind]` / numeric `next`. Fixed by `s9` (`3dd34022f4c031167d9c9c8ac9cf582e9083f099`). |
| 5 | `dev24-functional-05` | `47634234417` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/47634234417`) | `3dd34022f4c031167d9c9c8ac9cf582e9083f099` / `fb2b65a71aebe6f660528774d00c677dbb68b5c7` | `PASS` `DEV24_CRITERION_01..06` + `OWN` messages; `FAIL` at `DEV24_CRITERION_07` (`PANIC_24_C06_dev24_functional.rs_571`) | `support_tickets::service::Command::Messages` enforces `page(limit, 1)` bound (`limit=5` rejected). Fixed by `s9` setting `limit=1` (`8cf3937fa67231ca5278a23f389f93a5329d75a8`). |
| 6 | `dev24-functional-06` | `47635107497` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/47635107497`) | `8cf3937fa67231ca5278a23f389f93a5329d75a8` / `4652753c3c79563f5cc685f11b1d42245ab03d39` | `PASS` `DEV24_CRITERION_01..08`; `FAIL` at `DEV24_CRITERION_09` (`PANIC_24_C08_dev24_functional.rs_587`) | `export_materialize` sent extra `scope`/`expected_version` fields under `#[serde(deny_unknown_fields)]`. Fixed by `s9` (`8540d76ce73562fb4ab7d8dcd6c051ce1b8e39c5`). |
| 7 | `dev24-functional-07` | `47635840494` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/47635840494`) | `8540d76ce73562fb4ab7d8dcd6c051ce1b8e39c5` / `0d5695a8f9da79bb23ff447f2c199beae0e40a63` | `PASS` `DEV24_CRITERION_01..08` + partial C09; `FAIL` at `DEV24_CRITERION_09` (`PANIC_24_C08_dev24_functional.rs_3313`) | `correct_submission` watermark remained unconfirmed pre-snapshot, adding a 3rd restore target vs expected 2 post-snapshot targets. Fixed by `s9` confirming 5-lane correction quorum pre-snapshot (`59464794fd54e29db7d9797b559d1651a4c18962`). |
| 8 | `dev24-functional-08` | `47636957414` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/47636957414`) | `59464794fd54e29db7d9797b559d1651a4c18962` / `3dcfd53e0f32f5a21d072944964a85c5711034e8` | **`PASS` (`RUNNER_PASSED` / `FUNCTIONAL_SCENARIOS_PASSED`)** | All `unit-*`, `regression-domains`, `--release genezis-core`, `dev23_functional` (`DEV23_CRITERION_01..10=PASS`, `34.09s`), and `dev24_functional` (`DEV24_CRITERION_01..10=PASS`, `28.78s`) passed cleanly with `cleanup_ok=true` and zero secret leaks. |

---

## 4. Applicability & Boundary Statement

- Every runtime/test fix between `dev24-functional-01` and `dev24-functional-08` is contained in Tested Source commit `59464794fd54e29db7d9797b559d1651a4c18962` (`tree 3dcfd53e0f32f5a21d072944964a85c5711034e8`).
- The confirming run verified `verified_commit == expected_commit` and `verified_tree == expected_tree` verbatim in `CI_RUN_MANIFEST.json`.
- Independent Chief Auditor review remains separate; engineering CI pass does not self-assign independent audit `PASS`, production readiness, or `main` merge authorization.
