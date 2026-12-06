# DEV-27 Engineering Handoff (`READY_FOR_DEV_27_INDEPENDENT_AUDIT`)

- **Assignment:** DEV-27 — Community Home & Onboarding Forms (`Roadmap Task №22`, `START_DEV_27_AUTHORIZED`)
- **Active Level:** `FUNCTIONAL_TEST`
- **Status:** `READY_FOR_DEV_27_INDEPENDENT_AUDIT`
- **Engineering Progress:** `100%` (`engineering_progress=100`)
- **Independent Acceptance:** `0/10` (`acceptance_progress=0` — awaiting Chief Auditor №9)

## 1. Exact Git Provenance & Protected Branch Invariance

| Artifact / Ref | Commit SHA | Tree SHA |
|---|---|---|
| **Baseline (DEV-26 Accepted Delivery)** | `b591ead942b71975e5ad754cad85b52cdeb822f3` | `03336ac7a05e7e4827ca893d70ef4e30d0dd6058` |
| **Infra `origin/main` (untouched)** | `c77318d9363f99cfdfb9e25bf8cab41a91197348` | `6bbc5e58a5ef4e035dc5af2d0b6c61071afaf832` |
| **DEV-25 Delivery (untouched)** | `f85a3bd5da1c3a73063166e76056558ee930d1c0` | `68d953cbfbd644b31c941bef1aef41b7c8d338f8` |
| **Tested Source (`dev27-functional-04`)** | `035e20c4e8cb9f26831c9efb90ddd4a3ee87902f` | `8d91198ddb86a8a18f2d3943f3565798d2e51d84` |
| **CI Evidence Archive (`s10-dev27` merge)** | `540e0280548f4f653f845e86c64dbee53e8a8ee3` | `60dbc8c9ad59bb48b8752271554cda5e7e67f3de` |
| **Working Branch** | `dev/dev-27-community-home-onboarding` | Delivery commit SHA recorded at HEAD push; `Tested Source -> Delivery` diff is strictly `docs/development/DEV-27/**` (zero product/infra edits after CI). |

Protected paths check (`docs/d2/v2/**`, `docs/d1/v2/**`, `.github/**`, `scripts/ci/**`, `Cargo.*`, `apps/mini-app/package*.json`, `vendor/**`, `crates/secret_resolver/**`, `docs/development/DEV-01..26/**`): **0 modifications**.

## 2. CI Execution & Verified Artifacts

- **Passing Run:** [`dev27-functional-04` (Run `47707921523`)](https://github.com/Burn2288/Genezis-Platform/actions/runs/47707921523), Job `146266619766`, triggered on `--ref main` (`c77318d9`) against exact `Tested Source` `035e20c4e8cb9f26831c9efb90ddd4a3ee87902f` (`tree 8d91198ddb86a8a18f2d3943f3565798d2e51d84`).
- **Artifacts:**
  - `genezis-ci-functional-dev27-functional-04-47707921523-1` (`id: 16012222284`, `3887` B, `sha256:d9717794add68d1d647578b90a46ae8a4e73ff9347859b823bc5de44c8092bbc`)
  - `genezis-ci-screenshots-dev27-functional-04-47707921523-1` (`id: 16011909081`, `1307569` B, `sha256:b39e1e5a8d69414d5c1111be840df14d77c8cd3a23deda30b0bd25f1647d0f3f`)
- **Summary & Manifest Flags:** `status=RUNNER_PASSED`, `summary_status=FUNCTIONAL_SCENARIOS_PASSED`, `preflight_ok=true`, `build_exit=0`, `test_exit=0`, `runner_exit=0`, `cleanup_ok=true`, `GUI_NOT_RUN=false`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`, `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`.
- **Previous CI History (`01`–`04`):** `01` hit `BROWSER_FAIL_C03_FORM_DRAFT` (fixed in `S3` `FormEditorPanel.tsx` + `S9` `dev27_browser.mjs`), `02` passed `C01`–`C06` and hit `BROWSER_FAIL_C07_VERSION_ISOLATION` (fixed in `S9` `loginSyntheticApi`), `03` passed `C01`–`C08`, `C10_320PX/EN/OFFLINE` and hit `BROWSER_FAIL_C09_FOREIGN` (fixed in `S1` `home_projection.rs`), `04` passed **10/10** with all 18 original PNGs.
- **Verbatim Archived Evidence:** `docs/development/DEV-27/ci/dev27-functional-04/{CI_RUN_MANIFEST.json, RESULT_SUMMARY.json, functional.stdout.txt, RUN_SUMMARY.md, screenshots/*.png}` (exact SHA-256 table in `COVERAGE_MATRIX.md` and `stream-10/REPORT.md`).

## 3. Contracts, State Mapping, Synthetic Adapters & Scope Boundaries

- **Canonical Contracts Wired (`POST /v2/contracts/{childID}`, `X-Contract-Manifest: 2`):** all 12 canonical DEV-27 contracts (`CR-03.home.read.v1`, `CR-01.settings.read.v1`, `CR-01.settings.update.v1`, `CR-04.form.draft.save.v1`, `CR-04.form.preview.v1`, `CR-04.form.publish.v1`, `CR-04.form.versions.list.v1`, `CR-04.form.read.v1`, `CR-04.onboarding.start.v1`, `CR-04.onboarding.resume.v1`, `CR-04.onboarding.draft.save.v1`, `CR-05.source.submit.v1`) + declared read-only projection `CR-04.onboarding.projection.v1` (details in `API_SEAMS.md` & `AUTHORITATIVE_STATE_MAPPING.md`).
- **Synthetic Adapters (Test-Only, Isolated Loopback):**
  - `POST /v2/testing/synthetic-entry` (`owner`, `owner_with_diag`, `admin`, `moderator`, `member`, `applicant`, `applicant_2`, `foreign_owner`, `bootstrap_owner`, `invitee`, `approver`).
  - Ephemeral TLS `verify-full` PostgreSQL `16.8-alpine` container (`dev27_core`), synthetic `isp-gamma` rev 1 `InitialSpacePolicy` fixture, and synthetic observed route `invite-gamma-synth-01` / `camp-gamma-synth-01` (`observed_synthetic=true` for `applicant` on `comm-gamma`; absent/`UNKNOWN` on `comm-alpha`).
- **Preserved `DEFERRED` Items:** `F14-01`, `F14-02`, `F17-01`, `F17-02` (never claimed PASS).
- **Known Limitations:**
  - `CR-04.onboarding.start.v1` `REUSED_FORM` branch requires an external confirmed admission/reentry producer (DEV-28+) and is intentionally not fabricated.
  - Real Telegram WebView GUI & real Telegram invite observation were not executed (`TELEGRAM_LIVE_GUI_NOT_RUN=true`).
  - Structured Heading/Intro/Question/Rules plain-text serialization uses `\n\n` delimiters inside Frozen `rules_text` / `rules_i18n` to satisfy Frozen D2 `additionalProperties: false`.

## 4. Swarm V3.0 Status (`ROOT + S1–S10`)

All 11 participants operated strictly without subagents or extra workers and strictly inside `OWNERSHIP.md` boundaries; `s1`–`s10` are all `waiting` (IDLE):
- `ROOT`: `100%` (10% weight) — Baseline, seams, integration, CI orchestration & final handoff.
- `S1`–`S10`: `100%` each (`S1` 13%, `S2` 9%, `S3` 9%, `S4` 10%, `S5` 10%, `S6` 9%, `S7` 10%, `S8` 7%, `S9` 8%, `S10` 5%).
