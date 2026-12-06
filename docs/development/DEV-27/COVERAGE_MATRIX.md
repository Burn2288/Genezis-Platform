# DEV-27 Coverage Matrix (`C01–C10`, Feature IDs & Visual Evidence)

- **Tested Source Commit:** `035e20c4e8cb9f26831c9efb90ddd4a3ee87902f` (`tree 8d91198ddb86a8a18f2d3943f3565798d2e51d84`)
- **Verified CI Run:** `dev27-functional-04` — Run [`47707921523`](https://github.com/Burn2288/Genezis-Platform/actions/runs/47707921523), Job `146266619766`
- **Artifacts:** Functional `16012222284` (`sha256:d9717794add68d1d647578b90a46ae8a4e73ff9347859b823bc5de44c8092bbc`), Screenshots `16011909081` (`sha256:b39e1e5a8d69414d5c1111be840df14d77c8cd3a23deda30b0bd25f1647d0f3f`)
- **Independent Audit Status:** `0/10` (`READY_FOR_DEV_27_INDEPENDENT_AUDIT` — engineering checks passed; independent PASS reserved for Chief Auditor №9).

## 1. Feature ID Mapping

| Feature ID | Streams | Contracts | Verified Modules & UI Components |
|---|---|---|---|
| `FC-ENTRY-HOME` | `S1`, `S2`, `S9` | `CR-03.home.read.v1`, `CR-01.settings.read.v1`, `CR-01.settings.update.v1` | `home_projection.rs`, `onboarding/community_settings.rs`, `CommunityHomeView.tsx`, `OnboardingWorkspaceView.tsx` |
| `FC-FORM-CONFIG` | `S1`, `S3`, `S4`, `S9` | `CR-04.form.draft.save.v1`, `CR-04.form.preview.v1`, `CR-04.form.publish.v1`, `CR-04.form.versions.list.v1` | `onboarding/{form_draft,form_publish}.rs`, `FormEditorPanel.tsx`, `FormVersionsPreviewPanel.tsx`, `FormConfigView.tsx` |
| `FC-FORM-START` | `S1`, `S5`, `S6`, `S9` | `CR-04.onboarding.start.v1`, `CR-04.form.read.v1`, `CR-04.onboarding.draft.save.v1` | `onboarding/{lifecycle,draft_save}.rs`, `OnboardingLandingView.tsx`, `OnboardingFormView.tsx` |
| `FC-FORM-RESUME` | `S1`, `S5`, `S6`, `S9` | `CR-04.onboarding.resume.v1`, `CR-04.form.read.v1`, `CR-04.onboarding.draft.save.v1` | `onboarding/{lifecycle,draft_save}.rs`, `OnboardingLandingView.tsx`, `OnboardingFormView.tsx` |
| `FC-FORM-SUBMIT` | `S1`, `S7`, `S9` | `CR-05.source.submit.v1` (`INT-ONB-SOURCE-SUBMIT-v1`) | `onboarding/submit.rs`, `OnboardingStatusView.tsx` |
| `FC-ATTR-CAPTURE` | `S1`, `S8`, `S9` | `CR-04.onboarding.start.v1`, `CR-05.source.submit.v1`, `CR-04.onboarding.projection.v1` | `onboarding/attribution.rs`, `AttributionCaptureSummary.tsx` |

## 2. Ten Acceptance Criteria (`C01–C10`)

| Criterion | Name | Verified Assertions & Evidence | Engineering Status (`dev27-functional-04`) | Independent Audit |
|---|---|---|---|---|
| `C01` | Integrated Build & Actual Mini App | `npm ci && npm run build` (`Node v22.14.0`, vendored `telegram-web-app.js` `127770` B, `0` `.map`); `--release genezis-core`; DEV-25 & DEV-26 compile smoke; `/app/entry`, `/app/owner`, `/app/setup`, `/app/community`, `/app/onboarding`, `/app/forms` served live | `ENGINEER_PASS` (`DEV27_CRITERION_01=PASS`) | `PENDING` |
| `C02` | Community Home & Rules | `comm-alpha` published home & rules, `comm-gamma` `UNCONFIGURED` empty state + persisted description update (`CR-01.settings.update.v1` `COMMUNITY_HOME` via intent-bound `StepUpPanel`), separated public vs personal projections | `ENGINEER_PASS` (`DEV27_CRITERION_02=PASS`) | `PENDING` |
| `C03` | Form Draft Configuration | Inline HTML `<script>` validation rejection, `CREATE` v1 (`expected_version=1` sentinel) + `UPDATE` CAS v2, bilingual RU/EN 4-paragraph text, ordered `KNOWN`/`UNKNOWN`/`OTHER` choices, `VERSION_CONFLICT` guard | `ENGINEER_PASS` (`DEV27_CRITERION_03=PASS`) | `PENDING` |
| `C04` | Preview & Publication | `CR-04.form.preview.v1` RU/EN modal read-only (`comm-gamma` stayed `UNCONFIGURED`), fresh intent-bound Step-Up `CR-04.form.publish.v1` -> immutable `PUBLISHED` v3, atomic current pointer & version history | `ENGINEER_PASS` (`DEV27_CRITERION_04=PASS`) | `PENDING` |
| `C05` | Onboarding Start | `applicant` on `comm-gamma` views live published rules, starts attempt (`version=1`, `IN_PROGRESS`, frozen `FormRef` v3, `RulesRef` v1, synthetic `isp-gamma` rev 1), zero artificial `AccessGrant` | `ENGINEER_PASS` (`DEV27_CRITERION_05=PASS`) | `PENDING` |
| `C06` | Durable Draft & Resume | `KNOWN` choice saved via `CR-04.onboarding.draft.save.v1` (v2), isolated browser session exit & re-auth, `CR-04.onboarding.resume.v1` restores saved answer with unchanged `version` & `expires_at` | `ENGINEER_PASS` (`DEV27_CRITERION_06=PASS`) | `PENDING` |
| `C07` | Version Isolation | New v5 published (added `ch-partner`, unchanged rules): `applicant` stays frozen on v3 without `ch-partner`, `applicant_2` gets v5; subsequent v7 materially changes rules -> `applicant_2` `IN_PROGRESS` becomes `EXPIRED / POLICY_REPLACED`, while `applicant` `SUBMITTED` stays `SUBMITTED` | `ENGINEER_PASS` (`DEV27_CRITERION_07=PASS`) | `PENDING` |
| `C08` | Submission & Source Capture | Accessible error summary focus on missing rules check; `OTHER` 1–120 text + `accepted_rules=true` -> `CR-05.source.submit.v1` (`SUBMITTED`); `AttributionTouch` records `self_report` preserving synthetic `invite-gamma-synth-01` / `camp-gamma-synth-01`; `comm-alpha` remains `observed_invite=null` (`UNKNOWN`); persisted across Core `SIGTERM` restart | `ENGINEER_PASS` (`DEV27_CRITERION_08=PASS`) | `PENDING` |
| `C09` | Authority, Privacy & Status Boundaries | `admin` denied `CR-04.form.publish.v1` (`403`), `applicant_2` denied `applicant`'s submission/projection (`403`/`404`), `foreign_owner` denied `comm-gamma` home/editor (`404`/`403`), `SUBMITTED` keeps `AccessGrant=NONE`, `Observation=UNKNOWN`, zero answers in Web Storage | `ENGINEER_PASS` (`DEV27_CRITERION_09=PASS`) | `PENDING` |
| `C10` | Integrated Browser Journey & Visual Quality | Real `Chrome/158.0.8127.88` full journey across `320×640`, `390×844`, `1280×800`, zero horizontal overflow, RU/EN switch, keyboard `Tab` focus, `prefers-reduced-motion`, CDP offline banner, 18 validated clean original PNGs | `ENGINEER_PASS` (`DEV27_CRITERION_10=PASS`) | `PENDING` |

## 3. Verified Original Chromium PNG Inventory (`dev27-functional-04`)

All 18 PNGs are archived verbatim under `docs/development/DEV-27/ci/dev27-functional-04/screenshots/` with 3-way SHA-256 parity (`CI_RUN_MANIFEST.json == functional.stdout.txt == archived PNG`):

| # | Filename | Dims | Bytes | SHA-256 |
|---|---|---|---:|---|
| 1 | `01_community_home_mobile.png` | `390x844` | `74624` | `57bdad22bb5e4f037fee58109d30a3ebe0935f8822ba56a486dd530a69526460` |
| 2 | `02_community_rules_mobile.png` | `390x844` | `80254` | `efece12baf5e39673a01a5199ca0f38ea7606acaabee87cc5d71e9d6f9ef2f75` |
| 3 | `03_form_editor_ru.png` | `390x844` | `77938` | `7483cd49b04ab94cb085c7e8fa546e1e115c529b5cb67532eb03cbe1c75db097` |
| 4 | `04_form_editor_en.png` | `390x844` | `73018` | `a0503f1213547ff63f0e80e23c585307c5ceefa7ae2deff2e1e205f0d2c7f7e2` |
| 5 | `05_form_draft_saved.png` | `390x844` | `88552` | `7b0c6707a233d39142eecfa72ffab995cb4641193290a900d4a477cd1f64b43b` |
| 6 | `06_form_preview.png` | `390x844` | `76646` | `b55bc7288102603bc17927a6cae0751259272055c7bf5322f69a04c0c3c38888` |
| 7 | `07_form_publish_confirmation.png` | `390x844` | `74863` | `4ec545a98d9dd448d3886b117eaead2157dd340297bfcadc4baad9edc51dce2f` |
| 8 | `08_form_versions.png` | `390x844` | `74863` | `4ec545a98d9dd448d3886b117eaead2157dd340297bfcadc4baad9edc51dce2f` |
| 9 | `09_onboarding_start.png` | `390x844` | `64968` | `d1d0f9282b041eafd31a7f0f871a5c75b32bb2d6565612a3b4eb3eb013d5e278` |
| 10 | `10_onboarding_source_choice.png` | `390x844` | `64234` | `5a7bbc612fd760162ca1c46d48982095a44f45cfa27637c9c5de1bf0197e9b1e` |
| 11 | `11_onboarding_other_input.png` | `390x844` | `69693` | `9137ba73dccbcfbc0382cc942e80c9eea565d6b4acc6d86fe0cb6f9ebdbbd8d6` |
| 12 | `12_onboarding_rules_acceptance.png` | `390x844` | `65926` | `114e0468ba832f07cdefe663afbf0addb0de5d5175fdc4aa628f529f057985f3` |
| 13 | `13_onboarding_draft_resumed.png` | `390x844` | `64910` | `e6fe6a48b19d2dbc71ab7aeae23ab5b6997ec76a114d05724c3f2f6dcb588333` |
| 14 | `14_onboarding_submitted.png` | `390x844` | `78103` | `03bde0a7c4e7352d4c77430270400cfda40752cd1292549d859609072a20c295` |
| 15 | `15_mobile_320px.png` | `320x640` | `45634` | `194ce319c1c50107501f54cf76c7eee5b0db408e6b20e7ad69fd184af8adb0be` |
| 16 | `16_desktop_responsive.png` | `1280x800` | `127107` | `7b44c997b0979a9a018e140003bf976637737d2711de07a2f1c3f88112e60df5` |
| 17 | `17_onboarding_validation_error.png` | `390x844` | `69072` | `b8022bd08cb458902591a3a7d571e74a3f0c2181687bc6d503a783a4bead5597` |
| 18 | `18_onboarding_english.png` | `390x844` | `72114` | `c569184545ca6256661ab1650c4a292ac3c8a34ac9991621f8124ef20964b147` |
