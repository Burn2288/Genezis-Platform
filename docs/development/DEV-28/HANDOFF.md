# DEV-28 Engineering Handoff (`READY_FOR_DEV_28_FINAL_DISPOSITION`)

- **Assignment:** DEV-28 — Traffic Attribution & Analytics (`Roadmap Task №23`, `DEV-28 Targeted Final Disposition / B28-01`)
- **Active Level:** `FUNCTIONAL_TEST`
- **Status:** `READY_FOR_DEV_28_FINAL_DISPOSITION`
- **Engineering Progress:** `100%` (`10/10` functional criteria + `18/18` distinct Chromium PNGs + `B28-01` resolved & verified in `dev28-functional-08`)
- **Independent Acceptance Prior to Final Disposition:** `8/10` (`C01–C07`, `C09` accepted; `B28-01` targeted suppression consistency disposition submitted to Chief Auditor №9)
- **Execution Model:** `РОЙ V3.0 — ROOT + S1–S10` (active streams in `B28-01`: strictly `ROOT`, `S7`, `S9`, `S10`; `S1–S6`, `S8` strictly IDLE untouched; zero subagents/additional agents)

## 1. Exact Git Provenance & Protected Branch Invariance

| Artifact / Ref | Commit SHA | Tree SHA |
|---|---|---|
| **Baseline (DEV-27 Accepted Delivery, untouched)** | `185f05f8203b2475bfd767fdeb16ead39491028f` | `94f2fbc47d5dd702476af852b27a0d40722bd3d7` |
| **Infra `origin/main` (untouched)** | `c77318d9363f99cfdfb9e25bf8cab41a91197348` | `6bbc5e58a5ef4e035dc5af2d0b6c61071afaf832` |
| **DEV-25 Accepted Delivery (untouched)** | `f85a3bd5da1c3a73063166e76056558ee930d1c0` | `68d953cbfbd644b31c941bef1aef41b7c8d338f8` |
| **DEV-26 Accepted Delivery (untouched)** | `b591ead942b71975e5ad754cad85b52cdeb822f3` | `03336ac7a05e7e4827ca893d70ef4e30d0dd6058` |
| **Initial Tested Source (`dev28-functional-07`, preserved)** | `553fdb962b91bca8667f027a3c6265a7eedf0a5b` | `a954f142153d66a7f9c8d136577a3da00ec87e07` |
| **Accepted Candidate Delivery (`dev28-functional-07`, base)** | `5eb75c070a3fc8ed2d2648d28bc2870902b9f518` | `1c9c0bf10d4a929fa64b6842678a551de607897a` |
| **Confirming `B28-01` Tested Source (`dev28-functional-08`)** | `746429ca88a02441765fefe6cf7579b3b9e6fc15` | `11615df9ba59403596316bc51b66c751259fee6b` |
| **Confirming CI Archive (`s10-dev28` merge)** | `61e61ee653be6839ecb6953891038b645b44582d` | `7a964a61cb2e04615eaf08f470bea540d639273f` |
| **Working Branch** | `dev/dev-28-traffic-attribution-analytics` | Final Delivery commit is branch `HEAD`; `Tested Source (746429ca) -> Delivery` diff touches strictly `docs/development/DEV-28/**`. |

Protected paths check (`185f05f8..HEAD` against `docs/d2/v2/**`, `docs/d1/v2/**`, `.github/**`, `scripts/ci/**`, `Cargo.toml`, `Cargo.lock`, `apps/mini-app/package.json`, `apps/mini-app/package-lock.json`, `vendor/**`, `crates/secret_resolver/**`, `docs/development/DEV-01..27/**`, plus `5eb75c07..HEAD` against `docs/development/DEV-28/ci/dev28-functional-07/**`): **0 modifications**.

## 2. `B28-01` Confirming CI Run & Evidence (`dev28-functional-08`) + Preserved `dev28-functional-07`

- **Confirming Run (`B28-01`):** [`dev28-functional-08` (Run `47778298620`)](https://github.com/Burn2288/Genezis-Platform/actions/runs/47778298620), Job `146490812218`, dispatched on `--ref main` (`c77318d9`) against exact `Tested Source` `746429ca88a02441765fefe6cf7579b3b9e6fc15` (`tree 11615df9ba59403596316bc51b66c751259fee6b`).
  - Functional artifact: [`16041782704`](https://github.com/Burn2288/Genezis-Platform/actions/runs/47778298620/artifacts/16041782704) (`4328` B, `sha256:0ef059814fcd4ca50bafa72555fcec04030a5c534c17cdc4f6d5878c687a6998`)
  - Screenshots artifact: [`16041663268`](https://github.com/Burn2288/Genezis-Platform/actions/runs/47778298620/artifacts/16041663268) (`1226833` B, `sha256:572ac9339f0d34a1b8c60554455d6d6e1fb60eaf2136ebc49c815d2cff1eec5f`)
  - Result & Boundary Flags: `status = RUNNER_PASSED` / `FUNCTIONAL_SCENARIOS_PASSED`, `criteria = 10/10 PASS`, `18/18` distinct valid PNGs, `preflight_ok = true`, `cleanup_ok = true`, `build_exit = 0`, `test_exit = 0`, `runner_exit = 0`, `GUI_NOT_RUN = false`, `TELEGRAM_LIVE_GUI_NOT_RUN = true`, `audit_2 = NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `production_ready = false`, `achieved_level = NONE`.
  - Complete disposition details & 10-field audit: [`docs/development/DEV-28/B28_01_DISPOSITION.md`](B28_01_DISPOSITION.md).
- **Preserved Original `dev28-functional-07` Evidence (untouched):**
  - Run [`47743551241`](https://github.com/Burn2288/Genezis-Platform/actions/runs/47743551241), Job `146380068565`, Screenshots Artifact [`16026617841`](https://github.com/Burn2288/Genezis-Platform/actions/runs/47743551241/artifacts/16026617841) archived at `docs/development/DEV-28/ci/dev28-functional-07/` (zero byte modification).

### Initial `dev28-functional-07` Context (Preserved)

- **Confirming Run:** [`dev28-functional-07` (Run `47743551241`)](https://github.com/Burn2288/Genezis-Platform/actions/runs/47743551241), Job `146380068565`, dispatched on `--ref main` (`c77318d9`) against exact `Tested Source` `553fdb962b91bca8667f027a3c6265a7eedf0a5b` (`tree a954f142153d66a7f9c8d136577a3da00ec87e07`).
- **Artifacts:**
  - `genezis-ci-functional-dev28-functional-07-47743551241-1` (`id: 16027555292`, `4330` B, `sha256:bdd81b644198bb1c019d0b3a07a4c5de782a46b44506dc81a2b51e7244029403`)
  - `genezis-ci-screenshots-dev28-functional-07-47743551241-1` (`id: 16026617841`, `1226956` B, `sha256:0639b485744f5f2c27a1273d97bedde0b0b6b09ac2ada9bb0d54e0eca97add95`)
- **Result & Boundary Flags:** `status = RUNNER_PASSED` / `FUNCTIONAL_SCENARIOS_PASSED`, `criteria = 10/10 PASS` (`C01..C10`), `18/18` distinct valid PNGs, `preflight_ok = true`, `cleanup_ok = true`, `build_exit = 0`, `test_exit = 0`, `runner_exit = 0`, `GUI_NOT_RUN = false`, `TELEGRAM_LIVE_GUI_NOT_RUN = true`, `audit_2 = NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `production_ready = false`, `achieved_level = NONE`.
- **Verbatim Archived Files:** `docs/development/DEV-28/ci/dev28-functional-07/{CI_RUN_MANIFEST.json, RESULT_SUMMARY.json, functional.stdout.txt, screenshots/*.png}` and `docs/development/DEV-28/stream-10/REPORT.md`.

### Verified `DEV28_METRICS_VECTOR_JSON`

```json
{"population":"FIRST_ADMISSION_ATTEMPT_COHORT","control_cohort":{"community_id":"comm-analytics","eligible_count":12,"answered_count":10,"observed_coverage":{"numerator":7,"denominator":10},"campaign_coverage":{"numerator":4,"denominator":10},"discrepancy_rate":{"numerator":1,"denominator":3,"excluded_non_comparable_count":7},"confirmed_reentry_rate":{"numerator":3,"denominator":15},"unmerged_form_versions":[1,2]},"dedup_5x_inserted_count":1,"post_correction_discrepancy":"2/3","post_delete_answered_count":9,"cursor_stale_http_status":409,"comm_small_suppressed":true,"comm_empty_eligible_count":0}
```

### Archived Original Chromium CDP Screenshots (`18/18` Distinct SHA-256)

1. `01_source_capture_mobile.png` (`390x844`, `67178` B, `sha256:6341920aa05b91429d3d98c7116b3343df7700329b25dcb37b8275471cd88acc`)
2. `02_observed_campaign_self_report.png` (`390x844`, `72400` B, `sha256:fc62b4c076b1f4931562f992487b9d0b4ed6ae9f4c8329c11dc256f864575793`)
3. `03_first_last_touch.png` (`390x844`, `64032` B, `sha256:4057b53a984110004c1227c0c94e11af3b894a507aa7ee6c411a8aca822ec489`)
4. `04_confirmed_reentry.png` (`390x844`, `76149` B, `sha256:0c18911ac2fd9f01060e4fc7f2d899554c2dc814505ba4651de2e7c39c8fe40d`)
5. `05_source_answer_read.png` (`390x844`, `68445` B, `sha256:184fd249741c8a3f2b8f7b6da4f257347e8f10716d58cf6f1d55632eadfc9e20`)
6. `06_source_correction_form.png` (`390x844`, `70430` B, `sha256:1afa4256bddeddb41479fb4c14c63f83c23991d7100ab095c9a5cf5a1d0d0c38`)
7. `07_source_correction_saved.png` (`390x844`, `75432` B, `sha256:a6121a65065e4d9f2c8f83d85b13af6c8015b9768897e17abfff164a2d670957`)
8. `08_source_delete_confirmation.png` (`390x844`, `72566` B, `sha256:096bd5e9bc5b93d6d0beb4b34058cee33a6a6e22a960d6d869d0f22b4f31b915`)
9. `09_source_deleted_status.png` (`390x844`, `63828` B, `sha256:ace617f07a2235bef4b5a9f463c149e4b21ef8d7d9eefa2ec149a42e93b487ae`)
10. `10_analytics_overview.png` (`390x844`, `63773` B, `sha256:fc08ff164db4975a000f9bd7b1fc683045683026d6f5f4bb74ae734acc6e438c`)
11. `11_analytics_source_groups.png` (`390x844`, `75551` B, `sha256:1797a277128896966e4ea9116ca76ca0857306da42a3066a1df99754a8cb4fdb`)
12. `12_analytics_coverage.png` (`390x844`, `56771` B, `sha256:e89f43c7f615c2bbdf51fe4b0eee3755aaf477bcc46bf4e740ec02b208c1356f`)
13. `13_analytics_period_filter.png` (`390x844`, `73336` B, `sha256:56fce736a0e8458dcef1438a0f5b7fb5d3fd7d59fee9e76c6f138a8d909fc82b`)
14. `14_analytics_suppressed.png` (`390x844`, `78025` B, `sha256:b460dd833ea48b9be3306a41aac296cd383e85024202733009e32bb49a40ea82`)
15. `15_analytics_empty.png` (`390x844`, `70312` B, `sha256:d02278e50aabe4760475747812d48781867806df74413101f450daca19f13f61`)
16. `16_mobile_320px.png` (`320x640`, `47784` B, `sha256:5bfad71713b417a9f9d13fcee570fed260c609fcf165ffb5f8d115c493cce6fd`)
17. `17_desktop_analytics.png` (`1280x800`, `109792` B, `sha256:d15f04d62f8690a02be45d11f11da1430d8b405e2839df1d65481babc60c68ab`)
18. `18_analytics_english.png` (`390x844`, `59633` B, `sha256:047042d9e6ecdf355e4182ecef4adbeee3f9bc59a7a355af0d25c44fe1bdfb2f`)

## 3. Scope Boundaries, Preserved `DEFERRED` Items & Final Swarm Audit

- **Implemented Features (`FUNCTIONAL_TEST`):** `FC-ATTR-CAPTURE`, `FC-ATTR-REENTRY`, `FC-ATTR-CORRECT`, `FC-ATTR-METRIC`.
- **Preserved `DEFERRED` Items (never claimed PASS):** `F14-01`, `F14-02`, `F17-02` (`DEFERRED_TO_LATER_FUNCTIONAL_TEST`), `F17-01` (`DEFERRED_TO_STANDARD`).
- **Known Scope Boundaries:** synthetic entry/attribution adapter endpoints (`/v2/testing/synthetic-entry`, `/v2/testing/attribution-event`), `TELEGRAM_LIVE_GUI_NOT_RUN=true`, `decision_state="NOT_ISSUED"` referencing `Roadmap Task №25`, `analytics_only_admin` vs `privacy_agent` synthetic personas separated by live `OnboardingCapability`.
- **Final Audits Completed:**
  - `S9` strictly read-only final audit returned `S9_FINAL_AUDIT_PASS` on `241ba3186ed00e8f8e75c2c3ff376c80982230d3`.
  - Visual inspection of representative archived PNGs (`01`, `03`, `06`, `07`, `09`, `10`, `11`, `12`, `13`, `14`, `15`, `16`, `17`, `18`) confirmed clean mobile/desktop layout, readable RU/EN labels, zero clipping, and zero `0%` leakage on suppressed or empty slices.
  - All 10 worker streams (`S1`–`S10`) executed at `100%` within sole-editor ownership and are IDLE (`waiting`), zero subagents/additional agents spawned.
