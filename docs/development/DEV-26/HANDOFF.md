# DEV-26 — Project, Team & Bot Management Mini App: Final Engineering Handoff

- **Status:** `READY_FOR_DEV_26_INDEPENDENT_AUDIT`
- **Branch:** `dev/dev-26-project-team-bot-management`
- **Roadmap Task:** Task #21 (`DEV-26`, `FUNCTIONAL_TEST` level)
- **Execution Model:** Swarm V3.0 (`ROOT` + `S1`–`S10`, `1` file = `1` exclusive editor per `OWNERSHIP.md`, zero extra agents)
- **Engineering Progress:** `100%` (`10/10` CI criteria `PASS`, `16/16` original headless Chromium PNGs verified)

## 1. Tested Source, Baselines & Ancestry

| Reference | Commit SHA | Tree SHA | Notes |
|---|---|---|---|
| **Confirming Tested Source** | `40f61d656a93c495d7b8c358fd0fbc77dcb8a084` | `912888bd358b9c120ef96bbca5f7a1593b08c77c` | Frozen executable code/tests input verified in `dev26-functional-04` |
| **Main Infra Control (`origin/main`)** | `c77318d9363f99cfdfb9e25bf8cab41a91197348` | `6bbc5e58a5ef4e035dc5af2d0b6c61071afaf832` | Preserved untouched (`0` diff on CI files) |
| **DEV-25 Accepted Delivery (`origin/dev/dev-25-mini-app-shell`)** | `f85a3bd5da1c3a73063166e76056558ee930d1c0` | `68d953cbfbd644b31c941bef1aef41b7c8d338f8` | Preserved untouched (`DEV-25=ACCEPTED_PENDING_MERGE`) |
| **DEV-26 Reconciled Baseline** | `8f50530ce49637d76c61713cffee00a21737b428` | `d3d9e811eb9dbf5b992d75e4affff3d8411b3b85` | Normal `--no-ff -X theirs` merge of `c77318d9` onto `f85a3bd5` |

Between **Tested Source** (`40f61d656a93c495d7b8c358fd0fbc77dcb8a084`) and this Delivery commit, ONLY documentation and archived CI evidence under `docs/development/DEV-26/` were added/updated (`0` code/test/build/CI edits).

## 2. Confirming Functional CI & Published Artifacts (`dev26-functional-04`)

- **Run URL:** https://github.com/Burn2288/Genezis-Platform/actions/runs/47688337708
- **Job ID:** `146204898353`
- **Status:** `RUNNER_PASSED` / `FUNCTIONAL_SCENARIOS_PASSED` (`build_exit=0`, `test_exit=0`, `runner_exit=0`, `preflight_ok=true`, `cleanup_ok=true`)
- **Criteria:** `10/10` (`DEV26_CRITERION_01=PASS` .. `DEV26_CRITERION_10=PASS`)
- **Functional Bundle Artifact:** ID `16004252504` (`genezis-ci-functional-dev26-functional-04-47688337708-1`, `3699` bytes, `sha256:351f6765274b49daec46a72c8f9a3eecf284bafdf6b4a6e487bba48c7993963b`)
- **Screenshots Bundle Artifact:** ID `16004053391` (`genezis-ci-screenshots-dev26-functional-04-47688337708-1`, `1191049` bytes, `sha256:99fe6f8ce9b317366ce5cbfd8d63aeeb54de50b88899f4e1e12ffcc9c53f39bc`)
- **Toolchain:** `rustc 1.85.0 (4d91de4e4 2025-02-17)`, `cargo 1.85.0 (d73d2caf9 2024-12-31)`, `Python 3.12.16`, `node v22.14.0`, `Chrome/158.0.8127.88`, `Docker 28.0.4` (`PostgreSQL 16.8-alpine` TLS `verify-full`)
- **Stage 10 Archived Evidence:** `docs/development/DEV-26/stream-10/results/functional-04/` (3-way SHA-256 parity verified across `CI_RUN_MANIFEST.json`, downloaded CI artifact, and archived files; all 16 PNGs validated with zero metadata text chunks and zero secret leaks).
- **Stage 9 Read-Only Verification:** Completed independently by `@s9` (`board #283`), confirming `10/10` markers, toolchain versions, `0` secret leaks, and `16/16` PNG integrity.

## 3. Honest CI Attempt History

| Run Label | Run ID | Job ID | Tested Source Commit | Outcome | Root Cause / Resolution |
|---|---|---|---|---|---|
| `dev26-functional-01` | `47685054714` | `146194595293` | `359f3b1e26ef3a6d61f8f41e72c329cce966400d` | `FAILED` | `BROWSER_FAIL_C05_CUSTODY`: static placeholder copy in `CustodyPanel.tsx` triggered `DOM_TEXT_SECRET`. Fixed by `@s4` (`e1b8d147`). |
| `dev26-functional-02` | `47686076232` | `146197774395` | `e1b8d1473003405b9fd6faa86ef889bdaa460fa7` | `FAILED` | `BROWSER_FAIL_C07_RESOURCES`: premature `UNKNOWN` match on `STAGED` `guard_capability` + `StepUpPanel` race in `dev26_browser.mjs`. Fixed by `@s9` (`db740ad0`). |
| `dev26-functional-03` | `47687046711` | `146200825747` | `db740ad063e55f7734c9e892a1bdbdb69fca3f77` | `FAILED` | `BROWSER_FAIL_C08_DISCONNECT`: `capabilityVersion` refresh in `session.sessionKey` reset `activeProjectId` to `proj-alpha` in `App.tsx`. Fixed by `@s9` (`40f61d65`). |
| `dev26-functional-04` | `47688337708` | `146204898353` | `40f61d656a93c495d7b8c358fd0fbc77dcb8a084` | `PASSED` | `10/10` criteria PASS, `16/16` PNGs verified, `GUI_NOT_RUN=false`, `cleanup_ok=true`. |

## 4. Boundaries & Truthful Status Markers

- `GUI_NOT_RUN`: `false`
- `TELEGRAM_LIVE_GUI_NOT_RUN`: `true`
- `audit_2`: `NOT_REQUIRED_FOR_FUNCTIONAL_TEST`
- `production_ready`: `false`
- `achieved_level`: `NONE`
- **Deferred Items Preserved:** `F14-01`, `F14-02`, `F17-02` (`DEFERRED_TO_LATER_FUNCTIONAL_TEST`); `F17-01` (`DEFERRED_TO_STANDARD`)
- **Merge Policy:** `DEV-26` remains on `dev/dev-26-project-team-bot-management`; `main` was NOT modified. Next planned merge milestone is `DEV-30`.
