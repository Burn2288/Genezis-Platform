# DEV-30 Stream 9 Delivery Report (`docs/development/DEV-30/stream-9/REPORT.md`)

- **Stream:** `s9` (independent engineering stream; zero subagents or child AI delegation)
- **Wave:** DEV-30 Wave 3B — Rust PG Functional Harness (`SIGTERM` Restart onto Fresh Port) & Real Headless Chromium CDP E2E (`C01`–`C10` + 13 PNGs)
- **Authoritative Base:** `dba47d110ff1880c1c2e6b3741c846f1ccc24ea8` (tree `e5d9c21212b80c95c97f682369ac9f401cd858a4`)
- **Level & Status:** `FUNCTIONAL_TEST` (`audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`)

## 1. Exclusive File Manifest (3 / 3 Files)

| # | Path | Kind | Purpose |
|---|---|---|---|
| 1 | `crates/runtime/tests/dev30_functional.rs` | NEW | Isolated TLS `verify-full` PostgreSQL (`dev30_core`) functional harness (`#[test] #[ignore]`, 64 MiB Tokio stack) wiring all 14 `DEV30_*` env vars, signed Mini App bundle tamper check, `config install` (0 -> 9 tables) + DEV-10/11 schemas, Core Instance #1 -> `dev30_browser.mjs --phase 1` -> `SIGTERM` -> live PG `dev11_mfa.state` (`payload::text` `access_queue` durability check) -> Core Instance #2 on a distinct fresh loopback port -> `dev30_browser.mjs --phase 2` -> `SIGTERM`, asserting `DEV30_CRITERION_01..10=PASS`, `DEV30_QUEUE_MATRIX_JSON`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`, and `13/13` distinct PNG SHA-256 hashes. |
| 2 | `apps/mini-app/e2e/dev30_browser.mjs` | NEW | Pure Node 22.14.0 ESM headless Chromium CDP runner exercising real UI + live contract flows (`C01`–`C10`), `FC-ACCESS-{QUEUE,DECIDE,OVERRIDE}`, `CR-06.access.{projection,list,request,cancel}.v1`, `CR-07.request.{decide,override}.v1`, `CR-10.operation.read.v1`, `CR-04.onboarding.projection.v1` (`SELF`), responsive `320px`/`390px`/`1280px` select/card bounds & touch targets, RU/EN locale, offline banner, `DEV30_QUEUE_MATRIX_JSON`, and `13/13` distinct validated PNGs. |
| 3 | `docs/development/DEV-30/stream-9/REPORT.md` | NEW | This stream delivery report. |

## 2. Acceptance Criteria (`C01`–`C10`) & 13-Screenshot Traceability

| Criterion | Verified Behavior | Screenshots Captured |
|---|---|---|
| `C01` | Signed Mini App serve, strict CSP (`default-src 'self'`, no `unsafe-eval`), `/app/queue` SPA fallback, immutable vendored `telegram-web-app.js`, Applicant onboarding submit flow. | — |
| `C02` | Applicant `CR-04.onboarding.start.v1` + `CR-05.source.submit.v1` atomically enqueues real `PENDING` `AccessRequestRecord` alongside seeded `areq-dev30-alpha-1` in Moderator `/app/queue`. | `01_decision_queue.png` |
| `C03` | Live queue filter tabs (`PENDING` / `PROCESSED` / `ALL`) and `AccessRequestDetailCard` opening from DB projection. | `02_request_details.png` |
| `C04` | Moderator Approve confirmation dialog -> `CR-07.request.decide.v1` (`APPROVE`), live `CR-10.operation.read.v1` read-back, and honest non-`PRESENT` Telegram observation (`queue-approved-not-present-note`). | `03_approve_confirmation.png`, `04_approved_request.png` |
| `C05` | Stale `expected_version` (`99`) rejected with `409 VERSION_CONFLICT`; Moderator Decline confirmation with mandatory reason committed & rendered on detail card. | `05_decline_confirmation.png`, `06_declined_request.png` |
| `C06` | Owner opens previously declined request, sees Owner Override panel, submits `CR-07.request.override.v1` (`APPROVE` + reason), and verifies immutable decision history retains both prior `INITIAL_DECIDE` (`DECLINED`) and `OWNER_OVERRIDE` (`APPROVED`) (`version >= 3`). | `07_owner_override.png`, `08_decision_history.png` |
| `C07` | Applicant verifies personal decision status on `CommunityHomeView` (`community-personal-decision-*`) and `OnboardingStatusView` (`onb-status-decision-badge` Approved + Owner override, reason, next step) while Row 4 `onb-status-observation-badge` remains independent (not `PRESENT`). | `09_applicant_status.png` |
| `C08` | Moderator override UI hidden & `CR-07.request.override.v1` -> `403 FORBIDDEN`; Member exercises `CR-06.access.{request,cancel}.v1` (`ADDITIONAL` -> `CANCELLED`) and both Member & Applicant get `403` on `CR-06.access.list.v1` and `queue-forbidden-state` on `/app/queue`; Foreign owner isolated (`403`/`404`). | — |
| `C09` | Real `SIGTERM` restart onto a fresh loopback port against the same `dev30_core` PostgreSQL DB: Owner & Applicant re-authenticate and verify approved/overridden decisions, linked operations, immutable history, and independent Telegram observation persist intact. | — |
| `C10` | Empty queue on `res-alpha-basic`, `320x640` mobile viewport (`scrollWidth <= innerWidth + 1` + visible `select`/`.card` right-edge bounds + `>= 44px` touch targets), `1280x800` desktop + `prefers-reduced-motion` + `Tab` focus traversal, EN locale (zero raw i18n keys, zero Cyrillic chrome leakage), CDP offline `queue-offline-banner`, `DEV30_QUEUE_MATRIX_JSON`, and `13/13` distinct validated PNGs. | `10_empty_queue.png`, `11_mobile_320px.png`, `12_desktop_queue.png`, `13_english_queue.png` |

## 3. Static Verification Summary

- **Scope isolation:** Strictly only the 3 assigned files created; zero modifications to `crates/runtime/src/**`, `apps/mini-app/src/**`, `docs/development/DEV-30/run_functional.py`, `docs/d2/v2/**`, `Cargo.*`, `package.json`, or `DEV-01..29/**`.
- **Encoding & formatting:** LF-only (`0` CR bytes), zero tabs across all 3 files.
- **Rust 1.85.0 compliance (`dev30_functional.rs`):** All 14 `DEV30_*` env vars & 13 `REQUIRED_SCREENSHOTS` matched 1:1 against `docs/development/DEV-30/run_functional.py`, `SELECT payload::text` PG query (matching workspace `sqlx` features), distinct fresh loopback ports for Instance #1 and #2, zero let-chains, zero `let gen`, zero `Utc::now()`/`Local::now()`, balanced delimiters.
- **Browser E2E parity (`dev30_browser.mjs`):** 100% concrete `[data-testid="..."]` cross-match against `apps/mini-app/src/**/*.tsx`, exact `DEV30_QUEUE_MATRIX_JSON` validated against `run_functional.py::validate_queue_matrix_line`, `13/13` PNG captures with `1200x600` desktop dims, balanced delimiters, zero secret/PII leakage patterns.
- **Execution note:** Local Windows host does not have `cargo`, `node`, or `docker`; live compilation and end-to-end PostgreSQL + Chromium CDP execution run in Linux CI via `docs/development/DEV-30/run_functional.py`.
- **Surgical CI Fix (`C07_APPLICANT_STATUS`):** Explicitly select `comm-alpha` in `[data-testid="onb-ws-community-select"]` after opening `nav-community` (since `OnboardingWorkspaceView` defaults to `comm-gamma` when `workspaceCommunityId` is unset) and wait for both `onb-status-decision-badge` and `onb-status-decision-reason` in `OnboardingStatusView`.
