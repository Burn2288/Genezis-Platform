# DEV-26 Stream 10 — Confirming Functional CI Run Summary (`dev26-functional-05` R1 + Preserved `functional-04` Visuals)

## 1. Confirming R1 Run Provenance & Boundary Status (`dev26-functional-05`)

- **Confirming R1 Functional Run Label:** `dev26-functional-05` (closes Auditor blockers `B26-01` + `B26-02`)
- **GitHub Actions Run:** `47692722420` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/47692722420`)
- **Job ID:** `146218660961`
- **Workflow Ref (`--ref main`):** `c77318d9363f99cfdfb9e25bf8cab41a91197348`
- **Tested Source Commit:** `2db3deffcf97c3cfa6582c09bae89e85f3c050e0`
- **Tested Source Tree:** `833e893bbb2ffc4f45c934cf2cacde43f07bac93`
- **Runner:** `docs/development/DEV-26/run_functional.py`
- **Schemas:**
  - `docs/development/DEV-10/migrations/001_isolated_identity_session.sql`
  - `docs/development/DEV-11/migrations/001_isolated_mfa.sql`
- **Status:** `RUNNER_PASSED` / `FUNCTIONAL_SCENARIOS_PASSED` (`10/10` criteria `PASS`, `DEV26_B26_02_INTENT_BOUND=PASS`, `16/16` live PNGs verified in CI, `preflight_ok=true`, `cleanup_ok=true`, `runner_exit=0`, `build_exit=0`, `test_exit=0`, `finished in 35.61s`)
- **Preserved Visual Artifact (Auditor §5 — unchanged in repo):**
  - Run `47688337708` (`dev26-functional-04`), Artifact ID `16004053391` (`genezis-ci-screenshots-dev26-functional-04-47688337708-1`), archived verbatim under `docs/development/DEV-26/stream-10/results/functional-04/screenshots/` (zero edits or duplicate PNG copies in `functional-05/`).
- **Truthful Governance & Boundary Flags:**
  - `GUI_NOT_RUN`: `false` (real headless Chromium CDP executed against live local `genezis-core` + isolated TLS `verify-full` PostgreSQL `16.8-alpine`)
  - `TELEGRAM_LIVE_GUI_NOT_RUN`: `true` (vendored `telegram-web-app.js` + synthetic fixtures only; no live Telegram Bot API or real Telegram client)
  - `audit_2`: `NOT_REQUIRED_FOR_FUNCTIONAL_TEST`
  - `production_ready`: `false`
  - `achieved_level`: `NONE`
  - Deferred items preserved without PASS: `F14-01`, `F14-02`, `F17-02` (`DEFERRED_TO_LATER_FUNCTIONAL_TEST`); `F17-01` (`DEFERRED_TO_STANDARD`)

---

## 2. Full Honest Attempt History (`dev26-functional-01` .. `dev26-functional-05`)

| Attempt | Run ID | Job ID | Tested Source Commit | Outcome | Failure Class / Notes |
|---|---|---|---|---|---|
| `dev26-functional-01` | `47685054714` | `146194595293` | `359f3b1e26ef3a6d61f8f41e72c329cce966400d` | `FAILED` | `BROWSER_FAIL_C05_CUSTODY` — static placeholder copy in `CustodyPanel.tsx` tripped the DOM secret-leak scanner |
| `dev26-functional-02` | `47686076232` | `146197774395` | `e1b8d1473003405b9fd6faa86ef889bdaa460fa7` | `FAILED` | `BROWSER_FAIL_C07_RESOURCES` — premature `UNKNOWN` match on `guard_capability` + `StepUpPanel` race in `dev26_browser.mjs` |
| `dev26-functional-03` | `47687046711` | `146200825747` | `db740ad063e55f7734c9e892a1bdbdb69fca3f77` | `FAILED` | `BROWSER_FAIL_C08_DISCONNECT` — `capabilityVersion` refresh in `session.sessionKey` reset `activeProjectId` via `HomeProvider` in `App.tsx` |
| `dev26-functional-04` | `47688337708` | `146204898353` | `40f61d656a93c495d7b8c358fd0fbc77dcb8a084` | `PASSED` | Initial Wave 4 PASS (`10/10` criteria, `16/16` PNGs; visual Artifact `16004053391` preserved verbatim per Auditor §5) |
| `dev26-functional-05` | `47692722420` | `146218660961` | `2db3deffcf97c3cfa6582c09bae89e85f3c050e0` | `PASSED` | **Confirming R1 PASS (`B26-01` + `B26-02`)**: `10/10` criteria PASS, `DEV26_B26_02_INTENT_BOUND=PASS`, `16/16` PNGs verified, `GUI_NOT_RUN=false`, `cleanup_ok=true`, `preflight_ok=true` |

---

## 3. Verified CI Artifacts & Archived File Parity

### GitHub Actions Artifacts

| Run | Artifact | Artifact ID | Name | Zip Size (bytes) | Artifact Digest |
|---|---|---|---|---|---|
| `47692722420` (`dev26-functional-05`, R1) | Functional bundle (archived verbatim) | `16005992234` | `genezis-ci-functional-dev26-functional-05-47692722420-1` | `3709` | `sha256:6830ecdfa182a3d50606d78f20e88db07ec9041e81fa33d0372accc516c25f6c` |
| `47688337708` (`dev26-functional-04`) | Functional bundle (preserved) | `16004252504` | `genezis-ci-functional-dev26-functional-04-47688337708-1` | `3699` | `sha256:351f6765274b49daec46a72c8f9a3eecf284bafdf6b4a6e487bba48c7993963b` |
| `47688337708` (`dev26-functional-04`) | Screenshots bundle (preserved per Auditor §5) | `16004053391` | `genezis-ci-screenshots-dev26-functional-04-47688337708-1` | `1191049` | `sha256:99fe6f8ce9b317366ce5cbfd8d63aeeb54de50b88899f4e1e12ffcc9c53f39bc` |

### Archived Confirming R1 Evidence (`docs/development/DEV-26/stream-10/results/functional-05/`)

All 3 files below were copied byte-for-byte from Run `47692722420` Artifact `16005992234`, verified for exact 3-way SHA-256 parity (`expected == downloaded == archived`), and verified free of secret/token leaks (`DEV14_TEST:`, `DEV26_TEST:`, `postgresql://`, `genezis_session=`, `Set-Cookie:`, private keys):

| File | Bytes | SHA-256 | Parity |
|---|---|---|---|
| `CI_RUN_MANIFEST.json` | `5334` | `c7594904a7321f44ed4e1bf289ec48a9eb4b59a0a9a1a133c13378ef7cb85764` | 3-way byte-identical PASS |
| `RESULT_SUMMARY.json` | `536` | `7e6092ee966577c37383b992813ef0e73195ce47a3b97a2ba63abdeb30c34dc3` | 3-way byte-identical PASS |
| `functional.stdout.txt` | `2734` | `37aaa45fe9f95b8b886ce99a42023f7c7db39d5b43c565449d8f42ca448d497c` | 3-way byte-identical PASS |

### Preserved Initial Pass Functional Evidence (`docs/development/DEV-26/stream-10/results/functional-04/`)

Untouched since initial archival (`4b64e7af4a999a738fed3a8a6e002e095e0915fe`):

| File | Bytes | SHA-256 | Parity |
|---|---|---|---|
| `CI_RUN_MANIFEST.json` | `5334` | `1b40b64fea06cf693db218b17db79310fba2b7276f2ef6b40fed8f30767ceb66` | Preserved verbatim |
| `RESULT_SUMMARY.json` | `536` | `6cc53e880c1e851ae34a14d66e9babc1f02f7de8a35debd2882733dd72048f45` | Preserved verbatim |
| `functional.stdout.txt` | `2703` | `fa6fa320fc9738ccad80571be8b4b513f4b6d2182a4f1308786c8115660170b7` | Preserved verbatim |

---

## 4. Confirmed CI Toolchain (`dev26-functional-05` & `dev26-functional-04`)

| Tool | Exact Recorded Version |
|---|---|
| `rustc` | `rustc 1.85.0 (4d91de4e4 2025-02-17)` |
| `cargo` | `cargo 1.85.0 (d73d2caf9 2024-12-31)` |
| `python3` | `Python 3.12.16` |
| `node` | `v22.14.0` (SHA-256 verified pinned tarball) |
| `chrome` | `Chrome/158.0.8127.88` (real headless Chromium CDP) |
| `openssl` | `OpenSSL 3.0.13 30 Jan 2024` |
| `docker` | `Docker version 28.0.4, build b8034c0` (server `28.0.4`) |

---

## 5. Preserved 16-PNG Visual Inventory (`functional-04/screenshots/`, Artifact `16004053391`)

Per Auditor §5, all 16 PNGs archived under `docs/development/DEV-26/stream-10/results/functional-04/screenshots/` from Run `47688337708` (Artifact `16004053391`) remain untouched (total `1,217,772` bytes, `16 <= 20` files, zero `tEXt`/`zTXt`/`iTXt` chunks, 3-way SHA-256 verified). In addition, `dev26-functional-05` (Run `47692722420`) independently regenerated and validated all 16 PNGs in CI (digests recorded in `results/functional-05/CI_RUN_MANIFEST.json` and `results/functional-05/functional.stdout.txt`).

| # | Screenshot Filename | Dimensions | Archived `functional-04` Bytes | Archived `functional-04` SHA-256 (Artifact `16004053391`) |
|---|---|---|---|---|
| 1 | `01_projects_mobile.png` | `390x844` | `72449` | `7e111661d68bb640719d40c224fb30aa85bffa6d8cf98921a3ca460349aea154` |
| 2 | `02_project_setup_mobile.png` | `390x844` | `74049` | `3914b91f61391236a90bbcc0da9275a69c50650093e8d677cb5a65df835aadd1` |
| 3 | `03_team_list_mobile.png` | `390x844` | `83581` | `cfc78e3e87e646b76cee180d460a44bb88efd9c6ce1ff325472aa9fa81f0532e` |
| 4 | `04_team_invitation_mobile.png` | `390x844` | `75037` | `b1dea107de53c791d635a58c1f82565859a1ad7eb9a93dabd6af44783a04c479` |
| 5 | `05_team_grants_mobile.png` | `390x844` | `86266` | `49d2e826d886b6b2416b06d9f6accfc99647f86d9a4f1771233304c602437580` |
| 6 | `06_custody_safe_status.png` | `390x844` | `79780` | `761577c7f11a7aeffa2521d3e09cb8c8f8f82463ff677069502a4ceaec7df8e0` |
| 7 | `07_binding_staged.png` | `390x844` | `72773` | `60592ec05ac675e8bbc9238098c48ee2b278a9ecf3a47657e270e94d5eadce59` |
| 8 | `08_binding_active.png` | `390x844` | `64085` | `e8d742d8af7ed22068eca108c121b465ed0b15b74bf00c107f2c437b7f81bcd0` |
| 9 | `09_resources_rights.png` | `390x844` | `68389` | `8318498e9f57ea1f5c0005a1b355e7df2e0ef79eb6900702c698cf7408a07f4c` |
| 10 | `10_rotation_confirmation.png` | `390x844` | `77359` | `0928ff38f08e4f21f5229736943d7a4b441426b803c15f9d6e16e773b4788638` |
| 11 | `11_transfer_confirmation.png` | `390x844` | `77426` | `0ab44343c4d014949dd73cd9e5c1bf1a7ed77fe4c83a3f9f446ffafdefcee889` |
| 12 | `12_binding_disconnected.png` | `390x844` | `76287` | `27930ac87d417b908490c9c1e46670d4388a14b02b5857e02cb4ad9483c31d01` |
| 13 | `13_diagnostics_scoped.png` | `390x844` | `89567` | `aaf3855346b36b5e4ef78746750635cd492f0e3f6da9e5711c8db6bfccae9cbb` |
| 14 | `14_mobile_320px.png` | `320x640` | `49745` | `3006810e5c283445d2eb2dafb79605859c3345e74e290708579fd011ec657063` |
| 15 | `15_desktop_responsive.png` | `1280x800` | `101305` | `6d127720e1d6756c1cf4d6758bd6add46bda67b28fa591c6ae5219abca7b7284` |
| 16 | `16_english_management.png` | `390x844` | `69674` | `c34adb2ae0f219600c987be450600482fd222e6c32b802fb9bad6a2c98d6c504` |
