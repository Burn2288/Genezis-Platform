# DEV-27 Coverage Matrix (`C01–C10`, Feature IDs & Visual Evidence)

## 1. Feature ID Mapping

| Feature ID | Responsible Streams | Contracts | Primary Screens & Modules |
|---|---|---|---|
| `FC-ENTRY-HOME` | `S1`, `S2`, `S9` | `CR-03.home.read.v1`, `CR-01.settings.read.v1`, `CR-01.settings.update.v1` | `home_projection.rs`, `onboarding/community_settings.rs`, `CommunityHomeView.tsx` |
| `FC-FORM-CONFIG` | `S1`, `S3`, `S4`, `S9` | `CR-04.form.draft.save.v1`, `CR-04.form.preview.v1`, `CR-04.form.publish.v1`, `CR-04.form.versions.list.v1` | `onboarding/{form_draft,form_publish}.rs`, `FormEditorPanel.tsx`, `FormVersionsPreviewPanel.tsx`, `FormConfigView.tsx` |
| `FC-FORM-START` | `S1`, `S5`, `S6`, `S9` | `CR-04.onboarding.start.v1`, `CR-04.form.read.v1`, `CR-04.onboarding.draft.save.v1` | `onboarding/{lifecycle,draft_save}.rs`, `OnboardingLandingView.tsx`, `OnboardingFormView.tsx` |
| `FC-FORM-RESUME` | `S1`, `S5`, `S6`, `S9` | `CR-04.onboarding.resume.v1`, `CR-04.form.read.v1`, `CR-04.onboarding.draft.save.v1` | `onboarding/{lifecycle,draft_save}.rs`, `OnboardingLandingView.tsx`, `OnboardingFormView.tsx` |
| `FC-FORM-SUBMIT` | `S1`, `S7`, `S9` | `CR-05.source.submit.v1` (`INT-ONB-SOURCE-SUBMIT-v1`) | `onboarding/submit.rs`, `OnboardingStatusView.tsx` |
| `FC-ATTR-CAPTURE` | `S1`, `S8`, `S9` | `CR-04.onboarding.start.v1`, `CR-05.source.submit.v1` | `onboarding/attribution.rs`, `AttributionCaptureSummary.tsx` |

## 2. Ten Independent Acceptance Criteria (`C01–C10`)

Keep exact numbering `DEV27_CRITERION_01` .. `DEV27_CRITERION_10`. All criteria start `PENDING` at Wave 0.

| Criterion | Name | Scenarios & Evidence Plan | Current Status |
|---|---|---|---|
| `C01` (`DEV27_CRITERION_01`) | Integrated Build & Actual Mini App | `apps/mini-app` dist built with pinned Node 22.14.0 & vendored TG SDK, served by `--release genezis-core`, DEV-25 & DEV-26 smoke green, all DEV-27 routes backed by Rust handlers | `PENDING` |
| `C02` (`DEV27_CRITERION_02`) | Community Home & Rules | Target community, persisted description (`CR-01.settings.update.v1` Step-Up), published rules text (`CR-03.home.read.v1`), separated public/personal projections, safe unavailable state | `PENDING` |
| `C03` (`DEV27_CRITERION_03`) | Form Draft Configuration | Scenario A: `CREATE` (expected_version=1 sentinel) + `UPDATE` CAS, RU/EN, NFC/trim/HTML/duplicate-label validation, stable `ChoiceId`, `KNOWN`/`UNKNOWN`/`OTHER` | `PENDING` |
| `C04` (`DEV27_CRITERION_04`) | Preview & Publication | Scenario A: `CR-04.form.preview.v1` read-only (zero pointer/submission/outbox change), Step-Up intent-bound `CR-04.form.publish.v1`, immutable version & atomic current pointer | `PENDING` |
| `C05` (`DEV27_CRITERION_05`) | Onboarding Start | Scenario B: `CR-04.onboarding.start.v1` in `comm-gamma`, frozen `FormRef`, `RulesRef`, synthetic `InitialSpacePolicy` ref, `version=1`, zero grant created | `PENDING` |
| `C06` (`DEV27_CRITERION_06`) | Durable Draft & Resume | Scenario B: `CR-04.onboarding.draft.save.v1`, exit/re-auth, `CR-04.onboarding.resume.v1`, saved choice + rules state preserved, version unchanged on resume, expiry not extended by read/resume | `PENDING` |
| `C07` (`DEV27_CRITERION_07`) | Version Isolation | Scenario C: publishing new version leaves prior `IN_PROGRESS` attempt on frozen v1, `applicant_2` gets v2, historical `ChoiceId` preserved, mandatory rules replacement sets `EXPIRED / POLICY_REPLACED` | `PENDING` |
| `C08` (`DEV27_CRITERION_08`) | Submission & Source Capture | Scenario D: `CR-05.source.submit.v1` (`INT-ONB-SOURCE-SUBMIT-v1`), frozen choice + `accepted_rules=true`, `SUBMITTED` state persisted across `--release` SIGTERM restart, `AttributionTouch.self_report` written atomically without overwriting `observed_invite`/`campaign_id`, idempotent replay | `PENDING` |
| `C09` (`DEV27_CRITERION_09`) | Authority, Privacy & Status Boundaries | Scenario E: `admin`/`member`/`applicant_2` cannot publish, `applicant_2` cannot read `applicant`'s submission, `foreign_owner` isolated from `comm-gamma`, `SUBMITTED` != `APPROVED`/`GRANTED`/`ACTIVE`, zero answers in `localStorage`/`sessionStorage`/URL/logs | `PENDING` |
| `C10` (`DEV27_CRITERION_10`) | Integrated Browser Journey & Visual Quality | Headless Chromium CDP journey across `comm-gamma`/`comm-alpha`/`comm-beta`, RU/EN, 320×640, 390×844, 1280×800, Back, focus, reduced motion, loading/empty/error/offline UI, 18 clean original PNGs | `PENDING` |

## 3. Planned Original Chromium PNG Inventory (18 Files)

1. `01_community_home_mobile.png`
2. `02_community_rules_mobile.png`
3. `03_form_editor_ru.png`
4. `04_form_editor_en.png`
5. `05_form_draft_saved.png`
6. `06_form_preview.png`
7. `07_form_publish_confirmation.png`
8. `08_form_versions.png`
9. `09_onboarding_start.png`
10. `10_onboarding_source_choice.png`
11. `11_onboarding_other_input.png`
12. `12_onboarding_rules_acceptance.png`
13. `13_onboarding_draft_resumed.png`
14. `14_onboarding_submitted.png`
15. `15_mobile_320px.png`
16. `16_desktop_responsive.png`
17. `17_onboarding_validation_error.png`
18. `18_onboarding_english.png`
