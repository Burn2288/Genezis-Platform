# DEV-27 R1 Confirming CI Run Summary (`dev27-functional-05`, Run `47727663698`)

## 1. Confirming R1 Run Provenance & Boundary Status

- **Run Label:** `dev27-functional-05` (R1 closure for `B27-01` + `V27-01`)
- **GitHub Actions Run:** `47727663698` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/47727663698`)
- **Job ID:** `146329565148`
- **Workflow Ref (`--ref main`):** `c77318d9363f99cfdfb9e25bf8cab41a91197348`
- **Tested Source Commit:** `a61869219d3a9cb49ec0196721714850142c321d`
- **Tested Source Tree:** `66020030b692d0114d7a239620f47b5d03c67b96`
- **Runner:** `docs/development/DEV-27/run_functional.py`
- **Schemas:**
  - `docs/development/DEV-10/migrations/001_isolated_identity_session.sql`
  - `docs/development/DEV-11/migrations/001_isolated_mfa.sql`
- **Status:** `RUNNER_PASSED` / `FUNCTIONAL_SCENARIOS_PASSED` (`10/10` criteria `PASS`, `DEV27_B27_01_STEP_UP_CONSISTENCY=PASS`, `18/18` distinct PNGs verified, `preflight_ok=true`, `cleanup_ok=true`, `runner_exit=0`, `build_exit=0`, `test_exit=0`, `finished in 20.66s`)
- **Truthful Governance & Boundary Flags:**
  - `GUI_NOT_RUN`: `false` (real headless Chromium CDP executed against live `--release genezis-core` + isolated TLS `verify-full` PostgreSQL `16.8-alpine` across `SIGTERM` restart)
  - `TELEGRAM_LIVE_GUI_NOT_RUN`: `true` (vendored `telegram-web-app.js` + synthetic fixtures only; zero live Telegram Bot API calls)
  - `audit_2`: `NOT_REQUIRED_FOR_FUNCTIONAL_TEST`
  - `production_ready`: `false`
  - `achieved_level`: `NONE`
  - Deferred items preserved without PASS: `F14-01`, `F14-02`, `F17-02` (`DEFERRED_TO_LATER_FUNCTIONAL_TEST`); `F17-01` (`DEFERRED_TO_STANDARD`)

---

## 2. Full Honest Attempt History (`dev27-functional-01` .. `dev27-functional-05`)

| Attempt | Run ID | Job ID | Tested Source Commit | Outcome | Failure Class / Resolution |
|---|---|---|---|---|---|
| `dev27-functional-01` | `47704782088` | `146256713584` | `6f364ec098b2249fe86860836e71b43a3e868913` | `FAILED` | `BROWSER_FAIL_C03_FORM_DRAFT` — post-save reload race in `FormEditorPanel.tsx` (`S3`) + `gammaFormId` extraction in `dev27_browser.mjs` (`S9`) |
| `dev27-functional-02` | `47705973807` | `146260490751` | `94f7dc268616c8795d3ed39c2bde04048dce3814` | `FAILED` | `BROWSER_FAIL_C07_VERSION_ISOLATION` — `loginSyntheticApi` endpoint mismatch + refresh wait in `dev27_browser.mjs` (`S9`) |
| `dev27-functional-03` | `47706895028` | `146263385144` | `e23521602bc7612d51c1f71c2407f9ded70052d0` | `FAILED` | `BROWSER_FAIL_C09_FOREIGN` — missing authenticated cross-tenant isolation check in `home_projection.rs:handle_home_read_with_onboarding` (`S1`) |
| `dev27-functional-04` | `47707921523` | `146266619766` | `035e20c4e8cb9f26831c9efb90ddd4a3ee87902f` | `PASSED` | Initial Wave 5 PASS (`10/10` criteria, `18/18` PNGs; archived verbatim under `ci/dev27-functional-04/` and preserved untouched) |
| `dev27-functional-05` (R1 attempt 1) | `47726460776` | — | `3d47301cf7c32c9d5e98459a96d82463e7aeabc9` | `FAILED` | `BROWSER_FAIL_C04_PREVIEW_PUBLISH` — sticky `app-header` scroll anchor pushed `form-versions-list` below viewport; fixed by `S9` in `a6186921` |
| `dev27-functional-05` (R1 confirming) | `47727663698` | `146329565148` | `a61869219d3a9cb49ec0196721714850142c321d` | `PASSED` | **Confirming R1 PASS (`B27-01` + `V27-01`)**: `10/10` criteria, `DEV27_B27_01_STEP_UP_CONSISTENCY=PASS`, `18/18` distinct PNGs (`07` != `08`), `GUI_NOT_RUN=false`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`, `cleanup_ok=true`, `preflight_ok=true` |

---

## 3. GitHub Actions Artifacts (Run `47727663698`)

| Artifact | Artifact ID | Name | Zip Size (bytes) | Artifact Digest |
|---|---|---|---|---|
| Functional bundle | `16020083308` | `genezis-ci-functional-dev27-functional-05-47727663698-1` | `3986` | `sha256:dfb0f0cb1b31b34382cda02c7a3a15d1ca76c45831423701cfaed27f561f9a83` |
| Screenshots bundle | `16020159035` | `genezis-ci-screenshots-dev27-functional-05-47727663698-1` | `1302282` | `sha256:c42213dff924c1763327a36b25c57d7797cb71053f56c4d144ff846aef69d06d` |

---

## 4. Confirmed CI Toolchain (`dev27-functional-05`)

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

## 5. Verbatim Archived Files Inventory (All 21 Files — 3-Way SHA-256 Parity Verified)

### Functional Evidence Files (`docs/development/DEV-27/ci/dev27-functional-05/`)

| File | Bytes | SHA-256 | Integrity & Leak Check |
|---|---|---|---|
| `CI_RUN_MANIFEST.json` | `5882` | `1d38fc69c522e734e5e21c76d9aa0d2f96eccb22a7cddac616500094f29d8c68` | Byte-identical to CI download, `0` leaks |
| `RESULT_SUMMARY.json` | `536` | `7833df660e58f1e431933d32517d6c0b8de9048efc7a5f7f500bf4aab90b663d` | Byte-identical to CI download, `0` leaks |
| `functional.stdout.txt` | `3079` | `0dbb0692ddde227f34683a3eab13d94e4518b6aadfa6f06c162bb1448519b1bc` | Byte-identical to CI download, `0` leaks |

### Original Chromium PNG Screenshots (`docs/development/DEV-27/ci/dev27-functional-05/screenshots/`)

Total PNG payload: `1,337,400` bytes (`~1.28 MiB <= 20 MiB` budget, `18 <= 20` files, `18/18` distinct hashes including distinct `07_form_publish_confirmation.png` and `08_form_versions.png`). Every PNG verified via `scripts/ci/run_functional_ci.py:validate_png_bytes` (valid PNG magic, `IHDR`/`IDAT`/`IEND`, CRC-32, `0` `tEXt`/`zTXt`/`iTXt` chunks) with exact 3-way SHA-256 parity across `CI_RUN_MANIFEST.json`, downloaded CI artifact, archived repo file, and `functional.stdout.txt` (`DEV27_SCREENSHOT` lines).

| # | Filename | Dimensions | Bytes | SHA-256 |
|---|---|---|---|---|
| 1 | `01_community_home_mobile.png` | `390x844` | `74624` | `57bdad22bb5e4f037fee58109d30a3ebe0935f8822ba56a486dd530a69526460` |
| 2 | `02_community_rules_mobile.png` | `390x844` | `80254` | `efece12baf5e39673a01a5199ca0f38ea7606acaabee87cc5d71e9d6f9ef2f75` |
| 3 | `03_form_editor_ru.png` | `390x844` | `77938` | `7483cd49b04ab94cb085c7e8fa546e1e115c529b5cb67532eb03cbe1c75db097` |
| 4 | `04_form_editor_en.png` | `390x844` | `73018` | `a0503f1213547ff63f0e80e23c585307c5ceefa7ae2deff2e1e205f0d2c7f7e2` |
| 5 | `05_form_draft_saved.png` | `390x844` | `88488` | `4c21e674632c92f152b15980c3c22e92fa03dc0a598d709b0a8c623a1d642300` |
| 6 | `06_form_preview.png` | `390x844` | `76646` | `b55bc7288102603bc17927a6cae0751259272055c7bf5322f69a04c0c3c38888` |
| 7 | `07_form_publish_confirmation.png` | `390x844` | `74826` | `10616228ef05eb9858042f5eeae7b5e9d21605f95d1c4d1dc63a9511cc2c528e` |
| 8 | `08_form_versions.png` | `390x844` | `68790` | `ead0778842a05d2363678554e32f1e38e804b42d9bf8967b13eac6aa689d022d` |
| 9 | `09_onboarding_start.png` | `390x844` | `64968` | `d1d0f9282b041eafd31a7f0f871a5c75b32bb2d6565612a3b4eb3eb013d5e278` |
| 10 | `10_onboarding_source_choice.png` | `390x844` | `64234` | `5a7bbc612fd760162ca1c46d48982095a44f45cfa27637c9c5de1bf0197e9b1e` |
| 11 | `11_onboarding_other_input.png` | `390x844` | `69693` | `9137ba73dccbcfbc0382cc942e80c9eea565d6b4acc6d86fe0cb6f9ebdbbd8d6` |
| 12 | `12_onboarding_rules_acceptance.png` | `390x844` | `66351` | `e1bde66fb2d35955b72f9e62fb996ef3cc7eaa7f8637c73c21acc212d3d9bff9` |
| 13 | `13_onboarding_draft_resumed.png` | `390x844` | `65540` | `968817b66ef03d344603fadaec01262e8b00bf4d6280daf00a0c78d6d69fc7f1` |
| 14 | `14_onboarding_submitted.png` | `390x844` | `78103` | `03bde0a7c4e7352d4c77430270400cfda40752cd1292549d859609072a20c295` |
| 15 | `15_mobile_320px.png` | `320x640` | `45634` | `194ce319c1c50107501f54cf76c7eee5b0db408e6b20e7ad69fd184af8adb0be` |
| 16 | `16_desktop_responsive.png` | `1280x800` | `127107` | `7b44c997b0979a9a018e140003bf976637737d2711de07a2f1c3f88112e60df5` |
| 17 | `17_onboarding_validation_error.png` | `390x844` | `69072` | `b8022bd08cb458902591a3a7d571e74a3f0c2181687bc6d503a783a4bead5597` |
| 18 | `18_onboarding_english.png` | `390x844` | `72114` | `c569184545ca6256661ab1650c4a292ac3c8a34ac9991621f8124ef20964b147` |
