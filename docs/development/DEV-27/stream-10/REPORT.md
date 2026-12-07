# DEV-27 Stream 10 — Final CI Archival & Integrity Verification Report (`dev27-functional-05` R1)

## 1. Delivery & Verification Scope

- **Stream:** `s10` (CI Runner, Visual Evidence & Delivery Integrity)
- **Branch:** `s10-dev27`
- **Confirming R1 Tested Source Commit:** `a61869219d3a9cb49ec0196721714850142c321d`
- **Confirming R1 Tested Source Tree:** `66020030b692d0114d7a239620f47b5d03c67b96`
- **Confirming R1 CI Run:** `dev27-functional-05` — Run `47727663698`, Job `146329565148` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/47727663698`)
- **Workflow Control Ref:** `origin/main` `c77318d9363f99cfdfb9e25bf8cab41a91197348`
- **Archived Confirming R1 Evidence (`docs/development/DEV-27/ci/dev27-functional-05/`):**
  - `CI_RUN_MANIFEST.json`, `RESULT_SUMMARY.json`, `functional.stdout.txt` (verbatim)
  - `screenshots/01_community_home_mobile.png` .. `18_onboarding_english.png` (all 18 verbatim, `18/18` distinct hashes)
  - `RUN_SUMMARY.md`
- **Preserved Historical Wave 5 Evidence (`docs/development/DEV-27/ci/dev27-functional-04/`):**
  - Run `47707921523` (Job `146266619766`, Tested Source `035e20c4e8cb9f26831c9efb90ddd4a3ee87902f`, Tree `8d91198ddb86a8a18f2d3943f3565798d2e51d84`) preserved 100% untouched.

---

## 2. Integrity Verification Checklist (`dev27-functional-05`, Run `47727663698`)

| Check | Expected | Observed | Status |
|---|---|---|---|
| `CI_RUN_MANIFEST.json:status` | `RUNNER_PASSED` | `RUNNER_PASSED` | PASS |
| `CI_RUN_MANIFEST.json:verified_commit` | `a61869219d3a9cb49ec0196721714850142c321d` | `a61869219d3a9cb49ec0196721714850142c321d` | PASS |
| `CI_RUN_MANIFEST.json:verified_tree` | `66020030b692d0114d7a239620f47b5d03c67b96` | `66020030b692d0114d7a239620f47b5d03c67b96` | PASS |
| `CI_RUN_MANIFEST.json:preflight_ok` | `true` | `true` | PASS |
| `CI_RUN_MANIFEST.json:cleanup_ok` | `true` | `true` | PASS |
| `CI_RUN_MANIFEST.json:runner_exit` | `0` | `0` | PASS |
| `CI_RUN_MANIFEST.json:audit_2` | `NOT_REQUIRED_FOR_FUNCTIONAL_TEST` | `NOT_REQUIRED_FOR_FUNCTIONAL_TEST` | PASS |
| `CI_RUN_MANIFEST.json:production_ready` | `false` | `false` | PASS |
| `CI_RUN_MANIFEST.json:achieved_level` | `NONE` | `NONE` | PASS |
| `RESULT_SUMMARY.json:status` | `FUNCTIONAL_SCENARIOS_PASSED` | `FUNCTIONAL_SCENARIOS_PASSED` | PASS |
| `RESULT_SUMMARY.json:build_exit` / `test_exit` | `0` / `0` | `0` / `0` | PASS |
| `RESULT_SUMMARY.json:GUI_NOT_RUN` | `false` | `false` | PASS |
| `RESULT_SUMMARY.json:criteria["1".."10"]` | All `PASS` | `10/10 PASS` | PASS |
| `B27-01` live PG consistency & replay check | `DEV27_B27_01_STEP_UP_CONSISTENCY=PASS` | Present in `functional.stdout.txt` | PASS |
| `functional.stdout.txt` markers | `DEV27_CRITERION_01..10=PASS`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`, `18` `DEV27_SCREENSHOT` lines | All present (`node=v22.14.0`, `chrome=Chrome/158.0.8127.88`, `1 passed; 0 failed`, `20.66s`) | PASS |
| 3-way SHA-256 parity (all 21 files) | `CI_RUN_MANIFEST` == downloaded CI artifact == archived repo file | `21/21` exact byte-for-byte match | PASS |
| `V27-01` distinct PNGs & structure (`18` files) | Valid magic, `IHDR`/`IDAT`/`IEND`, CRC-32, `0` `tEXt`/`zTXt`/`iTXt`, `<= 2 MiB`/file, `<= 20 MiB` total, `07` != `08` | `18/18` PASS (`1,337,400` B total, `18/18` unique SHA-256s, `0` text chunks) | PASS |
| Secret & PII leak scan | `0` tokens, DSNs, cookies, keys, emails | `0` matches across `CI_RUN_MANIFEST.json`, `RESULT_SUMMARY.json`, `functional.stdout.txt` | PASS |
| Governance & deferred preservation | `F14-01`, `F14-02`, `F17-01`, `F17-02` `DEFERRED`; `TELEGRAM_LIVE_GUI_NOT_RUN=true` | Preserved truthfully | PASS |

---

## 3. Exact Checksums of All 21 Archived Files (`dev27-functional-05`, Run `47727663698`)

### Functional Bundle (`Artifact ID 16020083308`, zip `3986` B, `sha256:dfb0f0cb1b31b34382cda02c7a3a15d1ca76c45831423701cfaed27f561f9a83`)

| Path (relative to `docs/development/DEV-27/ci/dev27-functional-05/`) | Bytes | SHA-256 |
|---|---:|---|
| `CI_RUN_MANIFEST.json` | `5882` | `1d38fc69c522e734e5e21c76d9aa0d2f96eccb22a7cddac616500094f29d8c68` |
| `RESULT_SUMMARY.json` | `536` | `7833df660e58f1e431933d32517d6c0b8de9048efc7a5f7f500bf4aab90b663d` |
| `functional.stdout.txt` | `3079` | `0dbb0692ddde227f34683a3eab13d94e4518b6aadfa6f06c162bb1448519b1bc` |

### Screenshots Bundle (`Artifact ID 16020159035`, zip `1302282` B, `sha256:c42213dff924c1763327a36b25c57d7797cb71053f56c4d144ff846aef69d06d`)

| # | Path (relative to `screenshots/`) | Dims | Bytes | SHA-256 (Manifest == Artifact == Repo == Stdout) |
|---|---|---|---:|---|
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

---

## 4. Attempt History Summary (`dev27-functional-01` .. `dev27-functional-05`)

1. `dev27-functional-01` (Run `47704782088`, Job `146256713584`, `6f364ec098b2249fe86860836e71b43a3e868913`): `FAILED` at `BROWSER_FAIL_C03_FORM_DRAFT` (`S3` fixed `FormEditorPanel.tsx` reload race + `S9` fixed `gammaFormId` extraction).
2. `dev27-functional-02` (Run `47705973807`, Job `146260490751`, `94f7dc268616c8795d3ed39c2bde04048dce3814`): `FAILED` at `BROWSER_FAIL_C07_VERSION_ISOLATION` (`S9` fixed `loginSyntheticApi` endpoint + refresh wait).
3. `dev27-functional-03` (Run `47706895028`, Job `146263385144`, `e23521602bc7612d51c1f71c2407f9ded70052d0`): `FAILED` at `BROWSER_FAIL_C09_FOREIGN` (`S1` enforced cross-tenant check in `home_projection.rs:handle_home_read_with_onboarding`).
4. `dev27-functional-04` (Run `47707921523`, Job `146266619766`, `035e20c4e8cb9f26831c9efb90ddd4a3ee87902f`): `PASSED` (`10/10` criteria, `18/18` PNGs; archived verbatim under `docs/development/DEV-27/ci/dev27-functional-04/` and kept untouched).
5. `dev27-functional-05` R1 attempt 1 (Run `47726460776`, `3d47301cf7c32c9d5e98459a96d82463e7aeabc9`): `FAILED` at `BROWSER_FAIL_C04_PREVIEW_PUBLISH` (sticky `app-header` scroll anchor; fixed by `S9` in `a6186921`).
6. `dev27-functional-05` R1 confirming (Run `47727663698`, Job `146329565148`, `a61869219d3a9cb49ec0196721714850142c321d`): **PASSED** (`10/10` criteria, `DEV27_B27_01_STEP_UP_CONSISTENCY=PASS`, `18/18` distinct PNGs, `GUI_NOT_RUN=false`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`, `cleanup_ok=true`, `preflight_ok=true`).
