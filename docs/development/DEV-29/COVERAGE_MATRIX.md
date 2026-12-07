# DEV-29 Coverage Matrix (`COVERAGE_MATRIX.md`)

## 1. End-to-End Feature Traceability

| Feature | Criterion | Backend Module & Handler | Browser Verification (`dev29_browser.mjs`) & Planned PNGs |
|---|---|---|---|
| `FC-ENTRY-STRICT` | `C01`, `C02` | `entry/policy.rs` (`CR-01.resource.update.v1` + `IP-entry-policy.write.v1`), `entry/strict.rs` (`CHAT_JOIN_REQUEST`, generation binding, TTL separation) | `01_entry_policy_strict_mobile.png`, `02_strict_policy_unsupported_error.png`, `03_strict_join_request_query.png` |
| `FC-ENTRY-FLEXIBLE` | `C01`, `C03` | `entry/policy.rs` (`FLEXIBLE` switch + frozen snapshot), `entry/flexible.rs` (`CR-08.restriction.{apply,lift}.v1`, `COMPLETE_FLEXIBLE_ONBOARDING`, BasicGroup reject, independent sanction coexistence) | `04_flexible_policy_onboarding_restriction.png`, `05_flexible_complete_preserves_manual_sanction.png`, `06_basic_group_restriction_rejected.png` |
| `FC-ENTRY-GUARD` | `C04` | `entry/guard.rs` (`GUARD_CAPABILITY_UPDATE`, `GUARD_ASSIGNMENT_UPDATE`, `ANSWER_GUARD_QUERY`, `GUARD_QUERY_EXPIRE`, `MY_CHAT_MEMBER_RIGHTS_CHANGE`) | `07_guard_capability_vs_assignment.png`, `08_guard_query_expired_form_preserved.png`, `09_guard_rights_lost_degraded.png` |
| `FC-ENTRY-FALLBACK` | `C05` | `entry/fallback.rs` (`CHAT_MEMBER_JOIN_DIRECT`, `CHANNEL_DISCUSSION_EVENT`, `REQUEST_FALLBACK_RECOVERY`, single-action resolver `COMPLETE`/`REENTER`/`SUPPORT`/`UNAVAILABLE`) | `10_fallback_bypass_reenter_action.png`, `11_entry_unavailable_support_only.png`, `12_channel_vs_discussion_separated.png` |
| `FC-ENTRY-REMINDER` | `C06` | `entry/reminder.rs` (`SCHEDULE_REMINDER`, `EVALUATE_REMINDERS`, `CANCEL_REMINDER`, `REMINDER_TICK`, rolling 24h UTC gate `23:59->00:01`, `UNKNOWN` gate preservation, DM fallback) | `13_reminder_scheduled_and_suppressed_24h.png`, `14_reminder_unknown_gate_and_dm_fallback.png` |
| `CR-10.operation.*` + Durability + Responsive UX | `C07`, `C08`, `C09`, `C10` | `entry/operations.rs` (`CR-10.operation.{list,read,reconcile,cancel}.v1`, `OPERATION_OUTCOME_REPORT`, `CR-04.entry.projection.v1`), `dev29_functional.rs` (`SIGTERM` restart), `EntryControlView.tsx` | `15_operation_unknown_and_reconcile.png`, `16_entry_control_mobile_320px.png`, `17_entry_control_desktop_1280px.png`, `18_entry_control_english.png` |

## 2. Mandatory Acceptance Criteria Checklist (`C01–C10`)

- `C01`: `EntryPolicy` CRUD (`STRICT`/`FLEXIBLE`), `StepUpProof` consumption, CAS, idempotency, unsupported `BasicGroup` fail-closed rejection, frozen snapshot on `CR-04.onboarding.start.v1`.
- `C02`: `STRICT` entry route lifecycle, `GuardQuery` creation, form `SUBMITTED`/TTL independence from query expiry, zero implicit admission.
- `C03`: `FLEXIBLE` onboarding + `CR-08.restriction.{apply,lift}.v1`, BasicGroup `setChatPermissions` rejection, lifting onboarding restriction never removes independent `MANUAL` mute/ban.
- `C04`: `guard_capable` vs `guard_assigned` separation (`setMySettings` non-appointment, missing = `UNKNOWN`), `TG-M02` approve/decline/queue, query expiry non-repurpose, `my_chat_member` rights loss pause.
- `C05`: Fallback/bypass classification (`DIRECT_ADD`, `OLD_INVITE_LINK`, `ANOTHER_ADMIN`, `MISSING_GUARD`, `RIGHTS_LOST`, `GUARD_QUERY_EXPIRED`), single recovery action (`COMPLETE`|`REENTER`|`SUPPORT`|`UNAVAILABLE`), channel vs discussion separation, `ENTRY_UNAVAILABLE` without silent access.
- `C06`: `OnboardingReminder` schedule (`first_received_at+3600s`, `min(episode,policy,due+24h)`), rolling 24h gate (`23:59->00:01` UTC denied), `UNKNOWN` preserves gate without auto-reissue, cancel unsent on completion/withdrawal, DM fallback, 100/resource/min cap.
- `C07`: `Operation` lifecycle (`QUEUED`/`RUNNING`/`CONFIRMED`/`FAILED`/`UNKNOWN`/`CANCELLED`), `CR-10.operation.{list,read,reconcile,cancel}.v1`, proven-unsent cancel only, System Decision vs Operation State vs Telegram Observation separation.
- `C08`: Full PostgreSQL persistence across real `genezis-core` `SIGTERM` restart (`Instance #1` -> Phase 1 -> `SIGTERM` -> `Instance #2` -> Phase 2).
- `C09`: Responsive UI (`320px`/`390px`/`1280px`), zero horizontal overflow, `>=44px` touch targets, complete RU & EN labels, zero raw i18n keys, zero console/page errors, compact mobile header.
- `C10`: `DEV29_CRITERION_01..10=PASS`, `DEV29_ENTRY_MATRIX_JSON` verified, `18/18` distinct valid PNGs, zero leaked secrets, DEV-25..28 smoke checks preserved.
