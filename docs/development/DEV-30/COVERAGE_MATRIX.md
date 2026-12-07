# DEV-30 Coverage Matrix (`COVERAGE_MATRIX.md`)

## 1. End-to-End Feature Traceability (`FC-ACCESS-*`)

| Feature ID | Contract(s) & Capability | Backend Module | UI & Browser Evidence (`dev30_browser.mjs`) |
|---|---|---|---|
| `FC-ACCESS-QUEUE` | `CR-06.access.{list,request,cancel}.v1`, `CR-06.access.projection.v1` (`access.read`, `access.self`) | `queue.rs`, `status_projection.rs`, `authz.rs` | `01_decision_queue.png`, `02_request_details.png`, `10_empty_queue.png` |
| `FC-ACCESS-DECIDE` | `CR-07.request.decide.v1` (`request.decide`), `CR-10.operation.read.v1` | `decide.rs`, `entry_bridge.rs` | `03_approve_confirmation.png`, `04_approved_request.png`, `05_decline_confirmation.png`, `06_declined_request.png` |
| `FC-ACCESS-OVERRIDE` | `CR-07.request.override.v1` (`request.override`, Owner-only) | `override_flow.rs`, `authz.rs`, `entry_bridge.rs` | `07_owner_override.png`, `08_decision_history.png` |
| Applicant Status + Responsive UX | `CR-04.onboarding.projection.v1` (`SELF`), `CR-06.access.projection.v1` (`SELF`) | `status_projection.rs`, `OnboardingStatusView.tsx`, `CommunityHomeView.tsx` | `09_applicant_status.png`, `11_mobile_320px.png`, `12_desktop_queue.png`, `13_english_queue.png` |

## 2. Ten Acceptance Criteria (`C01–C10`) & 13 PNGs

- `C01`: Product builds & starts cleanly (`npm run build`, `--workspace --lib`, `genezis-core`).
- `C02`: Submitting onboarding form enqueues real `PENDING` request in PostgreSQL Decision Queue.
- `C03`: Queue filtering (`PENDING`/`PROCESSED`/`APPROVED`/`DECLINED`) & detail card work from live DB (`01_decision_queue.png`, `02_request_details.png`).
- `C04`: Approve commits real decision & operation without faking Telegram membership (`03_approve_confirmation.png`, `04_approved_request.png`).
- `C05`: Decline commits decision + reason & stale version triggers conflict refresh (`05_decline_confirmation.png`, `06_declined_request.png`).
- `C06`: Owner Override updates decision while preserving full immutable prior decision history (`07_owner_override.png`, `08_decision_history.png`).
- `C07`: Applicant sees actual decision, reason & next step on `OnboardingStatusView` / `CommunityHomeView` (`09_applicant_status.png`).
- `C08`: Role/capability isolation: Owner/Admin/Moderator allowed actions work; Admin/Mod override -> `403`; Member/Applicant queue -> `403`.
- `C09`: Decisions & history survive re-login and real `SIGTERM` Core restart; Local Decision, Operation State, and Telegram Observation remain separate.
- `C10`: Real Chromium CDP verifies empty queue (`10_empty_queue.png`), `320px` mobile (`11_mobile_320px.png`), `1280px` desktop (`12_desktop_queue.png`), RU/EN (`13_english_queue.png`), and 13/13 distinct clean PNGs.
