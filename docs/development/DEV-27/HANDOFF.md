# DEV-27 Engineering Handoff (`READY_FOR_DEV_27_FINAL_DISPOSITION`)

- **Assignment:** DEV-27 — Community Home & Onboarding Forms (`Roadmap Task №22`, `DEV-27 Targeted Final Disposition R1`)
- **Active Level:** `FUNCTIONAL_TEST`
- **Status:** `READY_FOR_DEV_27_FINAL_DISPOSITION`
- **Engineering Progress (R1):** `100%` (`engineering_progress=100`, all R1 findings `B27-01` & `V27-01` resolved and confirmed)
- **Independent Acceptance (Base Scope Prior to R1):** `7/10` (`B27-01` & `V27-01` submitted for Chief Auditor №9 final disposition)

## 1. Exact Git Provenance & Protected Branch Invariance

| Artifact / Ref | Commit SHA | Tree SHA |
|---|---|---|
| **Baseline (DEV-26 Accepted Delivery, untouched)** | `b591ead942b71975e5ad754cad85b52cdeb822f3` | `03336ac7a05e7e4827ca893d70ef4e30d0dd6058` |
| **Infra `origin/main` (untouched)** | `c77318d9363f99cfdfb9e25bf8cab41a91197348` | `6bbc5e58a5ef4e035dc5af2d0b6c61071afaf832` |
| **DEV-25 Delivery (untouched)** | `f85a3bd5da1c3a73063166e76056558ee930d1c0` | `68d953cbfbd644b31c941bef1aef41b7c8d338f8` |
| **Initial Wave 5 Tested Source (`dev27-functional-04`)** | `035e20c4e8cb9f26831c9efb90ddd4a3ee87902f` | `8d91198ddb86a8a18f2d3943f3565798d2e51d84` |
| **Initial Wave 5 Delivery (R1 base)** | `c8aef2ed11f8504427e96e3c9a4b90faa0f3e68e` | `a7dfbe35ef224d3af926682d242d6ead224b94d2` |
| **Confirming R1 Tested Source (`dev27-functional-05`)** | `a61869219d3a9cb49ec0196721714850142c321d` | `66020030b692d0114d7a239620f47b5d03c67b96` |
| **R1 CI Evidence Archive (`s10-dev27` merge)** | `9b0ace6443f85a0f8078f4dad75af14c6fc04d6a` | `5aaf888a68e2fe4450dac283b1da4dbef6740426` |
| **Working Branch** | `dev/dev-27-community-home-onboarding` | Final R1 Delivery commit SHA recorded at HEAD push; `Tested Source -> Delivery` diff touches strictly `docs/development/DEV-27/**` (zero product/test/infra edits after CI). |

Protected paths check (`docs/d2/v2/**`, `docs/d1/v2/**`, `.github/**`, `scripts/ci/**`, `Cargo.*`, `apps/mini-app/package*.json`, `vendor/**`, `crates/secret_resolver/**`, `docs/development/DEV-01..26/**`, and `docs/development/DEV-27/ci/dev27-functional-04/**`): **0 modifications**.

## 2. R1 Remediation Details (`B27-01` & `V27-01`)

### 2.1 `B27-01` — StepUpProof Atomic State Synchronization (`RESOLVED_FOR_R1_VERIFICATION`)

- **Shared Bridge (`S1`):**
  - Added narrow `pub(crate) fn consume_step_up_proof_shared(...)` (`crates/runtime/src/core_ops/management_ops.rs:1135-1175`) delegating directly to accepted DEV-26 `management_ops::consume_step_up_proof` (`crates/runtime/src/core_ops/management_ops.rs:1071-1128`).
  - Updated `onboarding::verify_and_consume_step_up_proof` (`crates/runtime/src/core_ops/onboarding/mod.rs:344-418`) to accept `step_up: &mut StepUpState` instead of `&StepUpState`, check `StepUpState` expiry/non-active invariants consistently, and invoke `consume_step_up_proof_shared`.
  - Updated call chain end-to-end inside a single `uow` transaction (`mfa_store::lock_op` -> `write_op` -> `commit_mfa` on `dev11_mfa.state`):
    `browser_session::handle_onboarding_contract` (`browser_session.rs:3885,3962`) -> `onboarding::dispatch_onboarding_contract` (`mod.rs:474,486,499`) -> `community_settings::handle_settings_update` (`community_settings.rs:429,529,656`) / `form_publish::handle_form_publish` (`form_publish.rs:91,328`) -> `onboarding::verify_and_consume_step_up_proof` (`mod.rs:344-418`) -> `management_ops::consume_step_up_proof_shared` (`management_ops.rs:1135`) -> `management_ops::consume_step_up_proof` (`management_ops.rs:1071`).
  - Result: every consumed proof for `CR-01.settings.update.v1` and `CR-04.form.publish.v1` atomically sets `management_ops.proofs[id].state = "CONSUMED"` (`version += 1`) AND `step_up.proofs[id].state = "BOUND"` (`ProofStatus::Bound`) with non-empty `bound_at` and `mutation_receipt_id`, plus synchronized `"EXPIRED"` / `ProofStatus::Expired` on expiry.
- **Unit, Replay & Live PostgreSQL Proof (`S1` & `S9`):**
  - Locked Rust unit tests updated and executed cleanly in CI (`step_up_verification_synchronizes_mgmt_and_step_up_on_consume_replay_and_expiry`).
  - Live PostgreSQL `dev11_mfa.state` verification added in `crates/runtime/tests/dev27_functional.rs:754-823`: queries `SELECT payload::text FROM dev11_mfa.state WHERE id = 'isolated-functional'` after Core #1 `SIGTERM` shutdown, asserts `>= 1` consumed `CR-01.settings.update.v1` proof and `>= 1` consumed `CR-04.form.publish.v1` proof in `management_ops.proofs`, verifies every consumed DEV-27 proof is `state == "BOUND"` with non-empty `bound_at` and `mutation_receipt_id` in `step_up.proofs`, and emits `DEV27_B27_01_STEP_UP_CONSISTENCY=PASS`.
  - Browser single-use replay denial checks added in `apps/mini-app/e2e/dev27_browser.mjs` (`C02_DESC_REPLAY` on `CR-01.settings.update.v1` & `C07_PUB5_REPLAY` on `CR-04.form.publish.v1`, both asserting HTTP `409 INVALID_STATE`).

### 2.2 `V27-01` — Visual Evidence (`07_form_publish_confirmation.png` vs `08_form_versions.png`)

- **Truthful Explanation of Identical Hashes in `dev27-functional-04`:** In `dev27-functional-04` (`4ec545a98d9dd448d3886b117eaead2157dd340297bfcadc4baad9edc51dce2f`, `74863` B, `390x844`), `07` called `form-publish-success.scrollIntoView({ block: 'center' })` near the bottom of the page, clamping `window.scrollY` to `maxScrollY` beneath the sticky `~390px` mobile header; `08` then called `form-versions-list.scrollIntoView({ block: 'start' })`, which also clamped to the exact same `maxScrollY`, capturing identical pixel buffers.
- **Confirming Fix in `dev27-functional-05` (`S9`):** `apps/mini-app/e2e/dev27_browser.mjs` now explicitly positions `08_form_versions.png` relative to `form-versions-list` & `form-version-item-v3` cleanly below `app-header.getBoundingClientRect().bottom` and asserts `shot08.sha256 !== shot07.sha256`:
  - `07_form_publish_confirmation.png` (`74826` B, `390x844`, `sha256:10616228ef05eb9858042f5eeae7b5e9d21605f95d1c4d1dc63a9511cc2c528e`) — Step-Up publish confirmation banner `"Версия формы опубликована: v3"`.
  - `08_form_versions.png` (`68790` B, `390x844`, `sha256:ead0778842a05d2363678554e32f1e38e804b42d9bf8967b13eac6aa689d022d`) — immutable version history (`v1` / `v2` `АРХИВНАЯ`, `v3` `ОПУБЛИКОВАНА ★ ТЕКУЩАЯ ОПУБЛИКОВАНА`, `r1`).

## 3. Confirming R1 CI Execution & Verified Artifacts

- **Confirming Run:** [`dev27-functional-05` (Run `47727663698`)](https://github.com/Burn2288/Genezis-Platform/actions/runs/47727663698), Job `146329565148`, triggered on `--ref main` (`c77318d9`) against exact `Tested Source` `a61869219d3a9cb49ec0196721714850142c321d` (`tree 66020030b692d0114d7a239620f47b5d03c67b96`).
- **Artifacts:**
  - `genezis-ci-functional-dev27-functional-05-47727663698-1` (`id: 16020083308`, `3986` B, `sha256:dfb0f0cb1b31b34382cda02c7a3a15d1ca76c45831423701cfaed27f561f9a83`)
  - `genezis-ci-screenshots-dev27-functional-05-47727663698-1` (`id: 16020159035`, `1302282` B, `sha256:c42213dff924c1763327a36b25c57d7797cb71053f56c4d144ff846aef69d06d`)
- **Summary & Manifest Flags:** `status=RUNNER_PASSED`, `summary_status=FUNCTIONAL_SCENARIOS_PASSED`, `10/10` criteria (`C01..C10`) + `DEV27_B27_01_STEP_UP_CONSISTENCY=PASS`, `18/18` distinct valid PNGs, `preflight_ok=true`, `build_exit=0`, `test_exit=0`, `runner_exit=0`, `cleanup_ok=true`, `GUI_NOT_RUN=false`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`, `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`.
- **Verbatim Archived Evidence:** `docs/development/DEV-27/ci/dev27-functional-05/{CI_RUN_MANIFEST.json, RESULT_SUMMARY.json, functional.stdout.txt, RUN_SUMMARY.md, screenshots/*.png}` (plus preserved `ci/dev27-functional-04/`).

## 4. Scope Boundaries, Preserved DEFERRED Items & Swarm Discipline

- **Preserved `DEFERRED` Items:** `F14-01`, `F14-02`, `F17-01`, `F17-02` (never claimed PASS).
- **Known Limitations:** synthetic loop adapters (`POST /v2/testing/synthetic-entry`, `isp-gamma` rev 1, `invite-gamma-synth-01` / `camp-gamma-synth-01`), `TELEGRAM_LIVE_GUI_NOT_RUN=true`, `REUSED_FORM` awaits DEV-28+ confirmed reentry producer, `\n\n` serialization inside Frozen `rules_text` / `rules_i18n`.
- **R1 Active Swarm Participants (`ROOT + S1 + S9 + S10` ONLY):** `S2`–`S8` remained strictly `waiting` (IDLE) with zero commits/edits during R1; zero subagents/extra agents created; all `s1`–`s10` returned to `waiting` (IDLE).
