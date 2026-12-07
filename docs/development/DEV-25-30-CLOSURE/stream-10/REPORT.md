# DEV-25–30 Integration Closure — Stream 10 Final CI Archival & Verification Report

## 1. Confirming Closure CI Run Provenance

- **Stream:** `s10` (CI Runner, Evidence & Final Handoff)
- **Branch:** `s10-int-25-30` (target integration branch `integration/dev-25-30-functional-closure`)
- **Status:** `READY_FOR_DEV_25_30_MAIN_MERGE` (awaiting independent audit & explicit owner directive; `main` NOT merged)
- **Confirming CI Run:** `dev25-30-integration-03` — Run `47832542760`, Job `146674900698` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/47832542760`, `conclusion=success`, `finished in 32.74s`)
- **Tested Source Commit:** `f5062a1286477a57665bd4cb7dbeb7356deaa786`
- **Tested Source Tree:** `ed68116443f8bba3b1714a5b56d9a0db4cfd45cf`
- **Workflow Control Ref (`--ref main`):** `c77318d9363f99cfdfb9e25bf8cab41a91197348`
- **Artifacts:**
  - Functional: ID `16066755265` (`genezis-ci-functional-dev25-30-integration-03-47832542760-1`, `3346` B, `sha256:76ecb9505dea6427604f97ac94c6f5095770574f29207cb8bfdc172f64d4c9d4`)
  - Screenshots: ID `16066292953` (`genezis-ci-screenshots-dev25-30-integration-03-47832542760-1`, `726469` B, `sha256:6f41eda0e9a3f8a6a31ef868bcede609dccc8967b6624014921a8122d23bea55`)
- **Governance & Boundary Flags:** `active_level=FUNCTIONAL_TEST`, `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`, `GUI_NOT_RUN=false`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`, `deferred=["F14-01","F14-02","F17-01","F17-02"]`.

---

## 2. Final Verification Summary

| Verification Gate | Result | Evidence |
|---|---|---|
| `CI_RUN_MANIFEST.json` & `RESULT_SUMMARY.json` | PASS | `RUNNER_PASSED` / `FUNCTIONAL_SCENARIOS_PASSED`, `10/10` PASS, `build_exit=0`, `test_exit=0`, `runner_exit=0`, `preflight_ok=true`, `cleanup_ok=true`, `GUI_NOT_RUN=false` |
| `functional.stdout.txt` & `INT25_30_MATRIX_JSON` | PASS | `INT25_30_CRITERION_01..10=PASS`, `scenarios_passed=10`, `restart_persisted=true`, `closure_ready=true`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`, `0` leaks |
| 1:1 SHA-256 & byte-length parity (all 13 archived CI files) | PASS | `CI_RUN_MANIFEST.json` == CI artifact download == archived repo file == `functional.stdout.txt` (all 10 PNGs), `0` CR in text/JSON |
| 10 Chromium PNG structure & distinctness | PASS | `10/10` unique SHA-256 hashes, `747,025` B total, `0` disallowed `tEXt`/`zTXt`/`iTXt` chunks |
| Fast-forward ancestry (`origin/main` + `DEV-25..30`) | PASS | All 7 commits verified direct ancestors (`merge-base --is-ancestor` = `0`) |
| Frozen `docs/d2/v2` & protected paths vs `origin/main` | PASS | `docs/d2/v2` tree `edc8f929ceea476e7a3a269e6417b69d10247f5f` identical; `0` diffs on protected paths |
| 6 verbatim `AUDIT_REPORT.md` files | PASS | All 6 `git hash-object` blob SHA-1s & SHA-256s verified identical to `CLOSURE_PLAN.md` |
| Zero code/runner delta in archival commit | PASS | `run_integration.py`, Rust/TS/config, `docs/d2/v2/**`, `docs/auditor/**`, `DEV-01..30/**` untouched |

---

## 3. Verbatim Archived Files Inventory (`docs/development/DEV-25-30-CLOSURE/ci/dev25-30-integration-03/`)

| File | Dims | Bytes | SHA-256 |
|---|---|---:|---|
| `CI_RUN_MANIFEST.json` | — | `3866` | `d4556e7b2903eb388e26879b5025aab9c812923fe3b3422f6f29920bed498c61` |
| `RESULT_SUMMARY.json` | — | `536` | `6dede8331a43bb5f934653c6043c8ba27659118e036c2d0e749d368efff217ee` |
| `functional.stdout.txt` | — | `2567` | `427c5a560291f9428dd44240f33e12da3ff174e64b77513aacc96b769b8033f4` |
| `screenshots/01_entry_roles.png` | `390x844` | `66599` | `791f009549a90d869ba85cd26f75d84c6241f9f6a35d02597d96113653652fde` |
| `screenshots/02_projects_team_bots.png` | `390x844` | `66874` | `3161d305ce17a4502f6ed46c91f222509c189ee60f446cbebd8fe1f600222e02` |
| `screenshots/03_forms_onboarding.png` | `390x844` | `74188` | `73a877ce77d5c3cabaf6eb79a9965f8d0b0e6fb2392e8a225a120a4bea606782` |
| `screenshots/04_attribution_analytics.png` | `390x844` | `68434` | `8ac0f0b45752e0919ee5235dea3a7133e3adcb66b46f0e8d013872b059ddfd43` |
| `screenshots/05_entry_policies.png` | `390x844` | `72287` | `b9ba1376f0a07462dff75c69e84ef91a45bd6afb2876dddd14726e285c619310` |
| `screenshots/06_guard_fallback.png` | `390x844` | `67627` | `b3ad1efd3d325619788aee487f074248c4dc8a678737d645e26e4f3daa8374c0` |
| `screenshots/07_decision_queue.png` | `390x844` | `67344` | `46c2972da2439867660dfb75dbc6dc67afc230032e8e1254a685064e3850cfe7` |
| `screenshots/08_override_applicant_status.png` | `390x844` | `72772` | `b40686623d2fdd525ea97a7c927c829bc8743d036eb6cd13a45cd1676dbb65d0` |
| `screenshots/09_post_restart_persistence.png` | `390x844` | `72737` | `90a372f06e1f75e0c23d51e1c863c74cf4bc5a30482f2602fe290b006f8500fe` |
| `screenshots/10_desktop_overview.png` | `1280x800` | `118163` | `48abda9de959973741a08ca3c7fc5718c35b26ae401f3c7a283745b3f7b0abb4` |

---

## 4. Published Handoff Deliverables

- `docs/development/DEV-25-30-CLOSURE/HANDOFF.md`
- `docs/development/DEV-25-30-CLOSURE/RESULT.json`
- `docs/development/DEV-25-30-CLOSURE/ci/dev25-30-integration-03/**` (`13` verbatim CI files)
- `docs/development/DEV-25-30-CLOSURE/stream-10/REPORT.md`
