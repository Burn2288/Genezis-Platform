# DEV-27 Work Breakdown Structure (`РОЙ V3.0 — ROOT + S1–S10`)

- **Assignment:** DEV-27 — Community Home & Onboarding Forms (`Roadmap Task №22`, `FUNCTIONAL_TEST`)
- **Features:** `FC-ENTRY-HOME`, `FC-FORM-START`, `FC-FORM-RESUME`, `FC-FORM-SUBMIT`, `FC-FORM-CONFIG`, `FC-ATTR-CAPTURE`

## 1. Authoritative Stream Weights (Sum = 100%)

| Stream | Role / Responsibility | Weight |
|---|---|---:|
| `ROOT` | Baseline, ownership, normative mapping, integration, final CI/handoff | 10% |
| `S1` | Core contracts (`MfaState::onboarding`), transport seams, authority, FE API client | 13% |
| `S2` | Community Home, description & rules (`FC-ENTRY-HOME`, `CR-01.settings.*`) | 9% |
| `S3` | Form Editor & Draft Configuration (`FC-FORM-CONFIG` CREATE/UPDATE, validation) | 9% |
| `S4` | Form Versions, Preview & Step-Up Publication (`FC-FORM-CONFIG`) | 10% |
| `S5` | Onboarding Start, Resume & Frozen References (`FC-FORM-START`, `FC-FORM-RESUME`) | 10% |
| `S6` | Applicant Form & Durable Draft Save (`FC-FORM-START`, `FC-FORM-RESUME`) | 9% |
| `S7` | Submission (`INT-ONB-SOURCE-SUBMIT-v1`) & Onboarding Status (`FC-FORM-SUBMIT`) | 10% |
| `S8` | Initial Attribution Capture (`FC-ATTR-CAPTURE`, observed vs self-report) | 7% |
| `S9` | UX, Integration, RU/EN i18n, Rust `dev27_functional` & Chromium E2E | 8% |
| `S10` | CI Runner (`run_functional.py`), Visual Evidence & Delivery Integrity | 5% |
| **Total** | | **100%** |

## 2. Execution Waves & Milestones

- **Wave 0 (`ROOT`, target 10%):** Branch creation from `b591ead9`, preflight verification, publish `ENGINEER_PROMPT.txt`, `BASELINE.md`, `WORK.md`, `API_SEAMS.md`, `OWNERSHIP.md`, `COVERAGE_MATRIX.md`, `AUTHORITATIVE_STATE_MAPPING.md`.
- **Wave 1 (`S1` + `S10` preflight, target 25%):**
  - `S1` implements `crates/runtime/src/core_ops/onboarding/{mod,model}.rs`, clean compileable submodule skeletons for `S2`–`S8`, `MfaState::onboarding` field, `management_ops::is_supported_assurance_command` allowlist additions, `home_projection.rs` authoritative link + `onboarding_forms="AVAILABLE"`, `browser_session.rs` routing + `applicant_2` synthetic persona, and `apps/mini-app/src/api/{types,onboarding}.ts`.
  - `S10` prepares `docs/development/DEV-27/run_functional.py` and `stream-10/PREFLIGHT_REPORT.md`.
- **Wave 2 (`S2`–`S8` parallel domain & screen implementation, target 75%):**
  - Each of `S2`–`S8` implements exclusively its own backend submodule under `crates/runtime/src/core_ops/onboarding/<domain>.rs` (with unit tests) and its own frontend view/component under `apps/mini-app/src/` on disjoint files.
- **Wave 3 (`S9` full UX integration, Rust PG suite & Chromium E2E, target 90%):**
  - `S9` composes `FormConfigView.tsx` & `OnboardingWorkspaceView.tsx`, wires `/app/community`, `/app/forms`, `/app/onboarding` into `router.ts` / `App.tsx` / `AppShell.tsx` and minimal CTAs on `OwnerHome`/`AdminHome`/`MemberApplicantHome`, adds RU/EN translations (`ru.ts`/`en.ts`) & `global.css` styles, and writes `crates/runtime/tests/dev27_functional.rs` + `apps/mini-app/e2e/dev27_browser.mjs`.
  - `ROOT` integrates `S9`, runs local builds/tests, verifies protected paths untouched, pushes `Tested Source`.
- **Wave 4 (CI Execution `dev27-functional-01`, target 95%):**
  - Run `.github/workflows/functional-test-ci.yml` on `--ref main` (`c77318d9`) against exact `Tested Source`. Fix any surfaced defect exclusively via the owning stream until `10/10 PASS` + all 18 clean PNGs.
- **Wave 5 (`S10` archive + `S9` read-only review + `ROOT` final handoff, target 100%):**
  - Archive verbatim CI manifest, summary, stdout, and all 18 original PNGs with 3-way SHA-256 verification; update `COVERAGE_MATRIX.md` & `AUTHORITATIVE_STATE_MAPPING.md`; write `HANDOFF.md` & `RESULT.json`; return all `s1`–`s10` to `waiting` (IDLE).
