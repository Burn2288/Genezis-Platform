# DEV-26 — Project, Team & Bot Management Mini App: Handoff (`Targeted Core Integration Review R1`)

- **Status:** `READY_FOR_DEV_26_FINAL_DISPOSITION`
- **Branch:** `dev/dev-26-project-team-bot-management`
- **Roadmap Task:** Task #21 (`DEV-26`, `FUNCTIONAL_TEST` level)
- **Execution Model:** Swarm V3.0 (`ROOT` + read-only `S1` consistency audit; prior R1 `S1, S3, S5, S6, S9, S10`; `S2`–`S10` `IDLE`)

## 1. Final Blocker Dispositions

| Blocker | Status | Key Verification Evidence |
|---|---|---|
| **B26-01** (Core handler integration & authoritative storage inside `MfaState`) | `RESOLVED_SINGLE_WRITER_ATOMIC_CONSISTENCY` | Proven single `--release genezis-core` writer (`browser_session::handle_management_contract` -> `management_ops`) commits `mgmt.*` and `MfaState.{authority, byob, project_team, step_up}` atomically in one `mfa_store::lock_op` -> `write_op` -> `commit_mfa` PG UOW; legacy mutators compile-gated (`dev07-isolated-harness`); `worker_bridge.rs` borrows `&locked.state.byob` read-only. See [CORE_INTEGRATION_MAPPING.md](CORE_INTEGRATION_MAPPING.md). |
| **B26-02** (Intent-bound assurance across browser flow) | `RESOLVED_FOR_FUNCTIONAL_TEST_SCOPE` | Accepted in R1 via `dev26-functional-05`: server-minted `intent_id`, immutable `(scope, intent_command_id, intent_target_id, session_expires_at_secs)` across `start` -> `complete` -> `establish` -> 11 commands, server-mandated dual approval on transfer, `DEV26_B26_02_INTENT_BOUND=PASS`. |

## 2. Tested Source, Baselines & Preserved Visual Evidence

| Reference | Commit SHA | Tree SHA | Notes |
|---|---|---|---|
| **Confirming Tested Source (`dev26-functional-05`)** | `2db3deffcf97c3cfa6582c09bae89e85f3c050e0` | `833e893bbb2ffc4f45c934cf2cacde43f07bac93` | Frozen executable code & tests verified in `dev26-functional-05` |
| **Prior Reviewed Delivery (`R1 base`)** | `ffe4756768e90bd9cdb49d8680296c04bb3b4d32` | `689e742f3dc87a60e35bdf396dc8ebbb0d1b9c73` | Ancestor preserved cleanly |
| **Main Infra Control (`origin/main`)** | `c77318d9363f99cfdfb9e25bf8cab41a91197348` | `6bbc5e58a5ef4e035dc5af2d0b6c61071afaf832` | Untouched (`0` diff on `.github/` and `scripts/ci/`) |
| **DEV-25 Accepted Delivery (`origin/dev/dev-25-mini-app-shell`)** | `f85a3bd5da1c3a73063166e76056558ee930d1c0` | `68d953cbfbd644b31c941bef1aef41b7c8d338f8` | Untouched (`0` diff across all protected paths) |

- **Confirming Combined CI (`dev26-functional-05`):** https://github.com/Burn2288/Genezis-Platform/actions/runs/47692722420 (Job `146218660961`, Functional Artifact `16005992234`, `sha256:6830ecdfa182a3d50606d78f20e88db07ec9041e81fa33d0372accc516c25f6c`, Preserved 16-PNG Screenshots Artifact `16005802783`: https://github.com/Burn2288/Genezis-Platform/actions/runs/47692722420/artifacts/16005802783).
- **Archived CI Output (`functional-05`):** `docs/development/DEV-26/stream-10/results/functional-05/{CI_RUN_MANIFEST.json,RESULT_SUMMARY.json,functional.stdout.txt}` (3-way SHA-256 parity verified).
- **Preserved Visual Evidence (`functional-04`):** Artifact ID `16004053391` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/47688337708/artifacts/16004053391`) and archived PNGs under `docs/development/DEV-26/stream-10/results/functional-04/screenshots/` preserved 100% untouched per Auditor R1 §5.

## 3. Honest CI Attempt History (`01`–`05`)

| Run Label | Run ID | Job ID | Tested Source Commit | Outcome | Note |
|---|---|---|---|---|---|
| `dev26-functional-01` | `47685054714` | `146194595293` | `359f3b1e26ef3a6d61f8f41e72c329cce966400d` | `FAILED` | `BROWSER_FAIL_C05_CUSTODY` (fixed `@s4` -> `e1b8d147`) |
| `dev26-functional-02` | `47686076232` | `146197774395` | `e1b8d1473003405b9fd6faa86ef889bdaa460fa7` | `FAILED` | `BROWSER_FAIL_C07_RESOURCES` (fixed `@s9` -> `db740ad0`) |
| `dev26-functional-03` | `47687046711` | `146200825747` | `db740ad063e55f7734c9e892a1bdbdb69fca3f77` | `FAILED` | `BROWSER_FAIL_C08_DISCONNECT` (fixed `@s9` -> `40f61d65`) |
| `dev26-functional-04` | `47688337708` | `146204898353` | `40f61d656a93c495d7b8c358fd0fbc77dcb8a084` | `PASSED` | Initial `10/10` + preserved 16-PNG Artifact `16004053391` |
| `dev26-functional-05` | `47692722420` | `146218660961` | `2db3deffcf97c3cfa6582c09bae89e85f3c050e0` | `PASSED` | R1 `B26-01` + `B26-02` combined functional CI: `10/10` + `DEV26_B26_02_INTENT_BOUND=PASS` |

## 4. Truthful Boundaries

- `GUI_NOT_RUN`: `false` | `TELEGRAM_LIVE_GUI_NOT_RUN`: `true`
- `audit_2`: `NOT_REQUIRED_FOR_FUNCTIONAL_TEST` | `production_ready`: `false` | `achieved_level`: `NONE`
- **Deferred Items Preserved:** `F14-01`, `F14-02`, `F17-02` (`DEFERRED_TO_LATER_FUNCTIONAL_TEST`); `F17-01` (`DEFERRED_TO_STANDARD`)
- **Merge Policy:** `main` unmodified; no DEV-27 work started; Frozen `docs/d2/v2` unmodified.
