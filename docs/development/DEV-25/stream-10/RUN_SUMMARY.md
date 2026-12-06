# DEV-25 Stream 10 — Confirming CI Run Summary (`dev25-functional-08`)

- **Confirming Run Label:** `dev25-functional-08`
- **GitHub Actions Run ID:** `47674839658` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/47674839658`)
- **GitHub Actions Job ID:** `146162128953` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/47674839658/job/146162128953`)
- **CI Control Ref (`main`):** `c77318d9363f99cfdfb9e25bf8cab41a91197348` (`tree 6bbc5e58a5ef4e035dc5af2d0b6c61071afaf832`)
- **Tested Source Commit:** `a5fd383d92999fc2fe4cd7f95e6e0885e3442719`
- **Tested Source Tree:** `f93b1aa5aef1dcd899cefb0a440cba17e7b40531`
- **Working Branch:** `origin/dev/dev-25-mini-app-shell`
- **Functional Artifact:** `15998342557` (`genezis-ci-functional-dev25-functional-08-47674839658-1`, `https://github.com/Burn2288/Genezis-Platform/actions/runs/47674839658/artifacts/15998342557`)
- **Screenshots Artifact:** `15998762068` (`genezis-ci-screenshots-dev25-functional-08-47674839658-1`, `https://github.com/Burn2288/Genezis-Platform/actions/runs/47674839658/artifacts/15998762068`)
- **Runner:** `docs/development/DEV-25/run_functional.py` (`runner_exit=0`, `build_exit=0`, `test_exit=0`)
- **Result Status:** `RUNNER_PASSED` / `FUNCTIONAL_SCENARIOS_PASSED`
- **Test Suite Executed:** `dev25_mini_app_shell_functional_test` (`1 passed; 0 failed; 0 ignored`, `DEV25_CRITERION_01..10=PASS`, `28.42s`, including `C03_BACK_NAV`, `C09_EMPTY`, `C08_KEYBOARD_TAB`, and `C08_OS_REDUCED_MOTION` probes) + `unit-core-ops` + `unit-authority` + `npm ci --engine-strict` + `npm run build` + `--release genezis-core` + TLS `verify-full` `postgres:16.8-alpine`
- **Verified Toolchain & Browser Versions:**
  - `Node.js`: `v22.14.0` (`npm 10.9.2`)
  - `Chromium`: `Chrome/158.0.8127.88` (real headless Chromium via CDP)
  - `Rust/Cargo`: `rustc 1.85.0 (4d91de4e4 2025-02-17)`, `cargo 1.85.0 (d73d2caf9 2024-12-31)` (`--locked`)
  - `Docker`: `Docker version 28.0.4, build b8034c0` (`docker_server: 28.0.4`)
  - `PostgreSQL`: `postgres:16.8-alpine` (isolated blank `dev25_core`, TLS `verify-full`)
  - `OpenSSL`: `OpenSSL 3.0.13 30 Jan 2024 (Library: OpenSSL 3.0.13 30 Jan 2024)`
  - `Python`: `Python 3.12.16`
- **Governance & Cleanup Flags:** `visual_evidence_available=true` | `cleanup_ok=true` | `GUI_NOT_RUN=false` | `TELEGRAM_LIVE_GUI_NOT_RUN=true` | `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST` | `production_ready=false` | `achieved_level=NONE` | `external_effects_enabled=false` | `READY_FOR_DEV_25_FINAL_INDEPENDENT_AUDIT`

---

## 1. Archived Verbatim CI Evidence (`results/functional-08/`)

All three core artifacts below were downloaded verbatim from GitHub Actions run `47674839658` (Artifact `15998342557`) and archived byte-for-byte under `docs/development/DEV-25/stream-10/results/functional-08/`:

| Archived File | Bytes | SHA-256 (lowercase) | Source Artifact ID |
|---|---:|---|---|
| `docs/development/DEV-25/stream-10/results/functional-08/CI_RUN_MANIFEST.json` | `3841` | `64a84ab43568d4562891f469bb9bd7d4abcff04da48eaf372ba23cc56283e9b2` | `15998342557` |
| `docs/development/DEV-25/stream-10/results/functional-08/RESULT_SUMMARY.json` | `536` | `167d6541a3362034863f6f657bd0412d8f07cbf8e43e0a5ef9da5dc7272ee544` | `15998342557` |
| `docs/development/DEV-25/stream-10/results/functional-08/functional.stdout.txt` | `1857` | `ed4687949360ac774f713a04eb49af457441abe4a7370320b4c35e30f1294d01` | `15998342557` |

---

## 2. Archived Original Chromium PNG Screenshots (`results/functional-08/screenshots/`, 10/10)

All 10 original PNG files below were published by `main` (`c77318d9363f99cfdfb9e25bf8cab41a91197348`) via GitHub Actions Screenshots Artifact `15998762068` (`genezis-ci-screenshots-dev25-functional-08-47674839658-1`), downloaded verbatim, archived under `docs/development/DEV-25/stream-10/results/functional-08/screenshots/`, and verified byte-for-byte (PNG signature, IHDR actual dimensions, exact byte length, and lowercase SHA-256 matching BOTH `CI_RUN_MANIFEST.json["screenshots"]` AND `functional.stdout.txt` — `10/10` exact match):

| # | Filename | Actual Dimensions | Bytes | SHA-256 (lowercase) | Tested Source | CI Run ID | Screenshot Artifact ID |
|---|---|---|---:|---|---|---|---|
| 1 | `01_owner_mobile.png` | `390x844` | `69057` | `a179afe49ce951082597449dbe518f6b886dc2ae7f82136554749673d1d2d12c` | `a5fd383d92999fc2fe4cd7f95e6e0885e3442719` | `47674839658` | `15998762068` |
| 2 | `02_admin_mobile.png` | `390x844` | `66897` | `742850ee7ddcb44aabb8bc0c8130528627eff06df85ce41542b517de24afc8a6` | `a5fd383d92999fc2fe4cd7f95e6e0885e3442719` | `47674839658` | `15998762068` |
| 3 | `03_moderator_mobile.png` | `390x844` | `75472` | `201726d614b693c0fd66eababbded8848f2b9abf0589eae90a17419e39911959` | `a5fd383d92999fc2fe4cd7f95e6e0885e3442719` | `47674839658` | `15998762068` |
| 4 | `04_member_mobile.png` | `390x844` | `77736` | `6d468306e369ae42cf59fdbf9c288844fe3fd1871bcf51e9b2cbd5b2737b0ba1` | `a5fd383d92999fc2fe4cd7f95e6e0885e3442719` | `47674839658` | `15998762068` |
| 5 | `05_applicant_visitor_mobile.png` | `390x844` | `65723` | `518ed2dc16bfe8fe9fe4a277c73dfca70574cf7016e2c53313008f2015488c3c` | `a5fd383d92999fc2fe4cd7f95e6e0885e3442719` | `47674839658` | `15998762068` |
| 6 | `06_ru_en_comparison.png` | `390x844` | `67067` | `17bf7268292e76504b1e259551702435be6a270bd37e86215e4a265c40faca20` | `a5fd383d92999fc2fe4cd7f95e6e0885e3442719` | `47674839658` | `15998762068` |
| 7 | `07_mobile_320px.png` | `320x640` | `51202` | `183e46e90f67efac0713c83e7424322fa6b20fff91cb74dfe855238a431a0e4d` | `a5fd383d92999fc2fe4cd7f95e6e0885e3442719` | `47674839658` | `15998762068` |
| 8 | `08_desktop_responsive.png` | `1280x800` | `94612` | `44ccc06576615f46ce2874bfecc4cc58d7320e25bd306da2fc7ee5f7ada08337` | `a5fd383d92999fc2fe4cd7f95e6e0885e3442719` | `47674839658` | `15998762068` |
| 9 | `09_ui_states_error_offline.png` | `390x844` | `75627` | `59444be2fa7aadc0743b08246058b434c2358ed0e6a483fda4ae7185693a4ae2` | `a5fd383d92999fc2fe4cd7f95e6e0885e3442719` | `47674839658` | `15998762068` |
| 10 | `10_settings_reduced_motion.png` | `390x844` | `72618` | `293127da1418ae7e00a487c4143a048e98fcf6c77f23d600bf2fd8e7a0a58d4e` | `a5fd383d92999fc2fe4cd7f95e6e0885e3442719` | `47674839658` | `15998762068` |

---

## 3. Complete Honest CI Attempt History (`dev25-functional-01`..`dev25-functional-08`)

Every CI attempt executed during DEV-25 is recorded below without omitting any failed or prior attempt (historical `results/functional-07/` remains preserved untouched):

| # | Run Label | Run ID & URL | Tested Commit / Tree | Outcome & Stage | Root Cause & Resolution |
|---|---|---|---|---|---|
| 1 | `dev25-functional-01` | `47658158642` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/47658158642`) | `69a5b333075782af3e4f162c756a4564b0897a3e` / `14d0e2a4c653a72f819fd6ce9ee32a31c9cf72dd` | `FAIL` at `unit-core-ops` (`E0282_browser_session.rs_1603`) | Type inference ambiguity in `browser_session.rs:1603`. Fixed by `s2` at `30179c4f9523f2c7baf6fdaa7290cf1455cf1896`. |
| 2 | `dev25-functional-02` | `47658650117` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/47658650117`) | `30179c4f9523f2c7baf6fdaa7290cf1455cf1896` / `b19c3d1cd734e6d952c251b23ef344b5c3d47600` | `FAIL` at `unit-core-ops` (`E0282_http_server.rs_632`) | Type inference ambiguity in `http_server.rs:632`. Fixed by `s2` at `f20679bfb7e49d653a26abf32bde8fd7c99dad9f`. |
| 3 | `dev25-functional-03` | `47659452044` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/47659452044`) | `f20679bfb7e49d653a26abf32bde8fd7c99dad9f` / `63aa35a8e893f593072238ea9983f46671fd5b6a` | `FAIL` at `dev25-functional` (`PANIC_25_C00_dev25_functional.rs_659`) | Synthetic `public_origin` config value mismatch in `dev25_functional.rs`. Fixed by `s9` at `4ff62560c47094e944fa2f875e28b5d18a34ac79`. |
| 4 | `dev25-functional-04` | `47660514919` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/47660514919`) | `4ff62560c47094e944fa2f875e28b5d18a34ac79` / `2bdf95ff86fc444e2969dc00c268386cf2ef9b53` | `FAIL` at `dev25-functional` (`BROWSER_FAIL_C01`) | `MINI_APP_CSP` alignment + C10 unavailable route & C02 reentry URL handling. Fixed by `s2` + `s9` at `474bc2de07a876a1a6cbf297148779ee679bceda`. |
| 5 | `dev25-functional-05` | `47661705769` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/47661705769`) | `474bc2de07a876a1a6cbf297148779ee679bceda` / `db8888e71a887d4958abaa8a47c1a06d05da4e0b` | `FAIL` at `dev25-functional` (`BROWSER_FAIL_C02_COOKIE`) | `SecretResolver` strictly enforces UID `10001` while GitHub Actions `ubuntu-24.04` host executes as UID `1001`. Fixed by `s2` with strict synthetic-only host-secret custody fallback (`0700`/`0600`, no symlinks, matching owner UID, `environment == "synthetic"` + session adapter) while keeping `secret_resolver/` untouched (`28396f117fcd9b290dd09996184c038989a6b711`). |
| 6 | `dev25-functional-06` | `47662972976` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/47662972976`) | `28396f117fcd9b290dd09996184c038989a6b711` / `abcc062cb95f5a2be128b513d43d322eb7877bad` | `FAIL` at `dev25-functional` (`BROWSER_FAIL_C03_ADMIN_MUTATE`) | Refresh `LOADING` race on `admin-refresh-btn` plus real CorePDP delegation subset invariant (`node.actions.is_subset(&parent.actions)` requiring parent `owner` grant before child `admin` grant). Fixed by `s9` in `apps/mini-app/e2e/dev25_browser.mjs` at `8a9d4a1c6755fe43cd0e87a3bb7f7973ed28c607`. |
| 7 | `dev25-functional-07` | `47663896851` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/47663896851`) | `8a9d4a1c6755fe43cd0e87a3bb7f7973ed28c607` / `f1153bb6eadcd00118ded9d755233c7824acacd8` | `PASS` (pre-PNG-upload `main` `a49fa63274b8`) | First `10/10` PASS (`24.91s`, `GUI_NOT_RUN=false`, `cleanup_ok=true`) prior to Stage A safe-PNG CI publication and Stage B browser gap probes; archived intact in `results/functional-07/`. |
| 8 | `dev25-functional-08` | `47674839658` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/47674839658`) | `a5fd383d92999fc2fe4cd7f95e6e0885e3442719` / `f93b1aa5aef1dcd899cefb0a440cba17e7b40531` | **`PASS` (`RUNNER_PASSED` / `FUNCTIONAL_SCENARIOS_PASSED` + 10/10 PNGs PUBLISHED)** | Final confirming run on `main` `c77318d9363f99cfdfb9e25bf8cab41a91197348`: all `10/10` criteria PASS (`28.42s`) including `C03_BACK_NAV`, `C09_EMPTY`, `C08_KEYBOARD_TAB`, and `C08_OS_REDUCED_MOTION`, `Node v22.14.0`, `Chrome/158.0.8127.88`, `GUI_NOT_RUN=false`, `cleanup_ok=true`, BOTH functional (`15998342557`) and 10-PNG screenshot (`15998762068`) artifacts published and archived verbatim. |

---

## 4. Applicability & Boundary Statement

- `results/functional-08/CI_RUN_MANIFEST.json` confirms exact provenance: `verified_commit == expected_commit == a5fd383d92999fc2fe4cd7f95e6e0885e3442719` and `verified_tree == expected_tree == f93b1aa5aef1dcd899cefb0a440cba17e7b40531`, with all 10 screenshots validated fail-closed by `scripts/ci/run_functional_ci.py` on `main` (`c77318d9363f99cfdfb9e25bf8cab41a91197348`).
- `results/functional-08/RESULT_SUMMARY.json` confirms `GUI_NOT_RUN: false`, `cleanup_ok: true`, `build_exit: 0`, `test_exit: 0`, `production_ready: false`, `achieved_level: "NONE"`, and `criteria["1".."10"] == "PASS"`.
- Historical `results/functional-07/` evidence is preserved untouched for audit traceability.
- Real Android/iOS Telegram WebView execution remains `TELEGRAM_LIVE_GUI_NOT_RUN=true`.
- Independent Chief Auditor review remains separate; engineering CI pass and visual evidence archival do not self-assign independent audit `PASS`, production readiness, or product `main` merge authorization.
