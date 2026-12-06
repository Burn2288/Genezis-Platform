# DEV-25 Stream 10 — Confirming CI Run Summary (`dev25-functional-07`)

- **Confirming Run Label:** `dev25-functional-07`
- **GitHub Actions Run ID:** `47663896851`
- **GitHub Actions URL:** `https://github.com/Burn2288/Genezis-Platform/actions/runs/47663896851`
- **CI Control Ref:** `main` (`a49fa63274b8dc1f443a1866dadb355177b71dba`, untouched)
- **Tested Source Commit:** `8a9d4a1c6755fe43cd0e87a3bb7f7973ed28c607`
- **Tested Source Tree:** `f1153bb6eadcd00118ded9d755233c7824acacd8`
- **Working Branch:** `origin/dev/dev-25-mini-app-shell`
- **Runner:** `docs/development/DEV-25/run_functional.py` (`runner_exit=0`, `build_exit=0`, `test_exit=0`)
- **Result Status:** `RUNNER_PASSED` / `FUNCTIONAL_SCENARIOS_PASSED`
- **Test Suite Executed:** `dev25_mini_app_shell_functional_test` (`1 passed; 0 failed; 0 ignored`, `DEV25_CRITERION_01..10=PASS`, `24.91s`) + `unit-core-ops` + `unit-authority` + `npm ci --engine-strict` + `npm run build` + `--release genezis-core` + TLS `verify-full` `postgres:16.8-alpine`
- **Verified Toolchain & Browser Versions:**
  - `Node.js`: `v22.14.0` (`npm 10.9.2`)
  - `Chromium`: `Chrome/158.0.8127.88` (real headless Chromium via CDP)
  - `Rust/Cargo`: `rustc 1.85.0 (4d91de4e4 2025-02-17)`, `cargo 1.85.0 (d73d2caf9 2024-12-31)` (`--locked`)
  - `Docker`: `Docker version 28.0.4, build b8034c0` (`docker_server: 28.0.4`)
  - `PostgreSQL`: `postgres:16.8-alpine` (isolated blank `dev25_core`, TLS `verify-full`)
  - `OpenSSL`: `OpenSSL 3.0.13 30 Jan 2024`
  - `Python`: `Python 3.12.16`
- **Governance & Cleanup Flags:** `cleanup_ok=true` | `GUI_NOT_RUN=false` | `TELEGRAM_LIVE_GUI_NOT_RUN=true` | `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST` | `production_ready=false` | `achieved_level=NONE` | `external_effects_enabled=false` | `main_unchanged=true`

---

## 1. Archived Verbatim CI Evidence (`results/functional-07/`)

All three artifacts below were downloaded directly from GitHub Actions run `47663896851` (`gh run download 47663896851`) and archived byte-for-byte with exact length and lowercase SHA-256 verification:

| Archived File | Bytes | SHA-256 (lowercase) |
|---|---:|---|
| `docs/development/DEV-25/stream-10/results/functional-07/CI_RUN_MANIFEST.json` | `1369` | `0c8e10673ffcf8eb1d256665b08e8b2c1c32ec22b548d1e7d3415ef5ce3fec24` |
| `docs/development/DEV-25/stream-10/results/functional-07/RESULT_SUMMARY.json` | `536` | `db28bf83cb81b9ad1abe5d508ff6c37bf9e6e8f55d0d9878825f7115087e16ae` |
| `docs/development/DEV-25/stream-10/results/functional-07/functional.stdout.txt` | `1857` | `cec87b4133d394ac5dd176cb3f37b51814d2161ddd6ad92715ea5e48d9194fec` |

---

## 2. Verified Real Chromium PNG Screenshots (10/10)

All 10 real headless Chromium (`Chrome/158.0.8127.88`) screenshots were captured during `dev25-functional-07` (`47663896851`) against the live `--release genezis-core` server and validated inside the runner (PNG magic, IHDR dimensions, non-empty regular bytes, SHA-256 logged verbatim in `functional.stdout.txt`):

| # | Screenshot Filename | Bytes | Dimensions | SHA-256 (lowercase, verbatim from `functional.stdout.txt`) |
|---|---|---:|---|---|
| 1 | `01_owner_mobile.png` | `69057` | `390x844` | `a179afe49ce951082597449dbe518f6b886dc2ae7f82136554749673d1d2d12c` |
| 2 | `02_admin_mobile.png` | `66897` | `390x844` | `742850ee7ddcb44aabb8bc0c8130528627eff06df85ce41542b517de24afc8a6` |
| 3 | `03_moderator_mobile.png` | `75338` | `390x844` | `de9598903bc79a5a43de8138c06aaba477007adca1b6c1ddd79307360c54022c` |
| 4 | `04_member_mobile.png` | `77736` | `390x844` | `6d468306e369ae42cf59fdbf9c288844fe3fd1871bcf51e9b2cbd5b2737b0ba1` |
| 5 | `05_applicant_visitor_mobile.png` | `65744` | `390x844` | `f647d5fa41f47bec6ea0fa92b53878cbcad9d97f84fe5d11fff79dc52d610e5f` |
| 6 | `06_ru_en_comparison.png` | `67051` | `390x844` | `80370fc080a5b711766802f52a6ab77602846531c05e23a7f9fa3f080b56ffe1` |
| 7 | `07_mobile_320px.png` | `51907` | `320x640` | `774a8821b383bbc329b41403574512bba530d1659c2f1dcaa8f0370c106a19e8` |
| 8 | `08_desktop_responsive.png` | `84207` | `1280x800` | `89bdef96062e764225d7beee85e490280f6acfba6df012dbe8d8a31cd84a1d3f` |
| 9 | `09_ui_states_error_offline.png` | `75753` | `390x844` | `e2efd2c8746c7d07b123bb18e0bc7d682ac05dae7bbdbab17e1cf197117dbb1c` |
| 10 | `10_settings_reduced_motion.png` | `72701` | `390x844` | `9310869ad121ae4bd141525ea13b507f97b6f5d66bd5c10854982627c9fabd5b` |

> **Safe Artifact Policy Boundary (`--ref main`):** Because `dev25-functional-07` ran strictly on the untouched `--ref main` workflow (`a49fa63274b8dc1f443a1866dadb355177b71dba`), `scripts/ci/run_functional_ci.py` on `main` publishes only `CI_RUN_MANIFEST.json`, `RESULT_SUMMARY.json`, and `functional.stdout.txt` and cleans up `private_output/screenshots/` at run end without bypassing safe artifact policy. The fail-closed safe-PNG artifact upload extension is prepared as a branch proposal in `docs/development/DEV-25/stream-10/CI_BROWSER_ARTIFACT_PROPOSAL.md` (with proposed changes in `.github/workflows/functional-test-ci.yml` and `scripts/ci/run_functional_ci.py` on `dev/dev-25-mini-app-shell`) pending Chief Auditor / owner approval for `main`.

---

## 3. Complete Honest CI Attempt History (`dev25-functional-01`..`dev25-functional-07`)

Every CI attempt executed during DEV-25 is recorded below without omitting any failed attempt:

| # | Run Label | Run ID & URL | Tested Commit / Tree | Outcome & Stage | Root Cause & Resolution |
|---|---|---|---|---|---|
| 1 | `dev25-functional-01` | `47658158642` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/47658158642`) | `69a5b333075782af3e4f162c756a4564b0897a3e` / `14d0e2a4c653a72f819fd6ce9ee32a31c9cf72dd` | `FAIL` at `unit-core-ops` (`E0282_browser_session.rs_1603`) | Type inference ambiguity in `browser_session.rs:1603`. Fixed by `s2` at `30179c4f9523f2c7baf6fdaa7290cf1455cf1896`. |
| 2 | `dev25-functional-02` | `47658650117` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/47658650117`) | `30179c4f9523f2c7baf6fdaa7290cf1455cf1896` / `b19c3d1cd734e6d952c251b23ef344b5c3d47600` | `FAIL` at `unit-core-ops` (`E0282_http_server.rs_632`) | Type inference ambiguity in `http_server.rs:632`. Fixed by `s2` at `f20679bfb7e49d653a26abf32bde8fd7c99dad9f`. |
| 3 | `dev25-functional-03` | `47659452044` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/47659452044`) | `f20679bfb7e49d653a26abf32bde8fd7c99dad9f` / `63aa35a8e893f593072238ea9983f46671fd5b6a` | `FAIL` at `dev25-functional` (`PANIC_25_C00_dev25_functional.rs_659`) | Synthetic `public_origin` config value mismatch in `dev25_functional.rs`. Fixed by `s9` at `4ff62560c47094e944fa2f875e28b5d18a34ac79`. |
| 4 | `dev25-functional-04` | `47660514919` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/47660514919`) | `4ff62560c47094e944fa2f875e28b5d18a34ac79` / `2bdf95ff86fc444e2969dc00c268386cf2ef9b53` | `FAIL` at `dev25-functional` (`BROWSER_FAIL_C01`) | `MINI_APP_CSP` alignment + C10 unavailable route & C02 reentry URL handling. Fixed by `s2` + `s9` at `474bc2de07a876a1a6cbf297148779ee679bceda`. |
| 5 | `dev25-functional-05` | `47661705769` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/47661705769`) | `474bc2de07a876a1a6cbf297148779ee679bceda` / `db8888e71a887d4958abaa8a47c1a06d05da4e0b` | `FAIL` at `dev25-functional` (`BROWSER_FAIL_C02_COOKIE`) | `SecretResolver` strictly enforces UID `10001` while GitHub Actions `ubuntu-24.04` host executes as UID `1001`. Fixed by `s2` with strict synthetic-only host-secret custody fallback (`0700`/`0600`, no symlinks, matching owner UID, `environment == "synthetic"` + session adapter) while keeping `secret_resolver/` untouched (`28396f117fcd9b290dd09996184c038989a6b711`). |
| 6 | `dev25-functional-06` | `47662972976` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/47662972976`) | `28396f117fcd9b290dd09996184c038989a6b711` / `abcc062cb95f5a2be128b513d43d322eb7877bad` | `FAIL` at `dev25-functional` (`BROWSER_FAIL_C03_ADMIN_MUTATE`) | Refresh `LOADING` race on `admin-refresh-btn` plus real CorePDP delegation subset invariant (`node.actions.is_subset(&parent.actions)` requiring parent `owner` grant before child `admin` grant). Fixed by `s9` in `apps/mini-app/e2e/dev25_browser.mjs` at `8a9d4a1c6755fe43cd0e87a3bb7f7973ed28c607`. |
| 7 | `dev25-functional-07` | `47663896851` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/47663896851`) | `8a9d4a1c6755fe43cd0e87a3bb7f7973ed28c607` / `f1153bb6eadcd00118ded9d755233c7824acacd8` | **`PASS` (`RUNNER_PASSED` / `FUNCTIONAL_SCENARIOS_PASSED`)** | All `10/10` criteria PASS (`24.91s`), real `Node v22.14.0` + `Chrome/158.0.8127.88`, `GUI_NOT_RUN=false`, `cleanup_ok=true`, all 10 PNGs validated, zero secret leaks. |

---

## 4. Applicability & Boundary Statement

- `CI_RUN_MANIFEST.json` confirms exact provenance: `verified_commit == expected_commit == 8a9d4a1c6755fe43cd0e87a3bb7f7973ed28c607` and `verified_tree == expected_tree == f1153bb6eadcd00118ded9d755233c7824acacd8`.
- `RESULT_SUMMARY.json` confirms `GUI_NOT_RUN: false`, `cleanup_ok: true`, `build_exit: 0`, `test_exit: 0`, `production_ready: false`, `achieved_level: "NONE"`, and `criteria["1".."10"] == "PASS"`.
- Real Android/iOS Telegram WebView execution remains `TELEGRAM_LIVE_GUI_NOT_RUN=true`.
- Independent Chief Auditor review remains separate; engineering CI pass does not self-assign independent audit `PASS`, production readiness, or `main` merge authorization.
