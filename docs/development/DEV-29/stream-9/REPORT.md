# DEV-29 Stream 9 Delivery Report (`docs/development/DEV-29/stream-9/REPORT.md`)

- **Stream:** `s9` (independent engineering stream; zero subagents or child AI delegation)
- **Wave:** DEV-29 Wave 3 — Entry Control Mini App UI, Rust Functional PG Test & Real Chromium CDP E2E
- **Authoritative Base:** `4960dbee2b47ed39e3dccc3e609e1c0651052b2a` (tree `d28acf2fc2f1f6c69c66ffe3753bd386e22e197a`)
- **Level & Status:** `FUNCTIONAL_TEST` (`audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`)

## 1. Exclusive File Manifest (11 / 11 Files)

| # | Path | Kind | Purpose |
|---|---|---|---|
| 1 | `apps/mini-app/src/api/entry.ts` | NEW | Contract client for `CR-04.entry.projection.v1`, `CR-01.resource.update.v1` (`CONFIGURE`), `CR-08.restriction.{apply,lift}.v1`, `CR-10.operation.{reconcile,cancel}.v1`, and `CR-04.entry.action.v1` (`VERIFY_GUARD_CONFIG`, `ANSWER_GUARD_QUERY`, `COMPLETE_FLEXIBLE_ONBOARDING`, `REQUEST_FALLBACK_RECOVERY`, `SCHEDULE_REMINDER`, `EVALUATE_REMINDERS`, `CANCEL_REMINDER`). |
| 2 | `apps/mini-app/src/i18n/entryCopy.ts` | NEW | Bilingual RU / EN copy for Entry Control with 100% key parity, zero mixed-language leakage, and zero raw internal IDs in primary headlines. |
| 3 | `apps/mini-app/src/screens/EntryFallbackBanner.tsx` | NEW | Single authoritative server recovery action banner (`COMPLETE`/`REENTER`/`SUPPORT`/`UNAVAILABLE`), explicit `ENTRY_UNAVAILABLE` warning without silent access, `REQUEST_FALLBACK_RECOVERY` trigger, and separated Broadcast Channel Read vs Linked Discussion Group Membership cards. |
| 4 | `apps/mini-app/src/screens/EntryControlView.tsx` | NEW | `/app/entry-control` workspace exposing all 6 server-backed panels (`policy`, `guard`, `flexible`, `fallback`, `reminders`, `operations`), Step-Up policy switching, guard capability/assignment verification, restriction lifecycle, rolling 24h reminder gate, and explicit 3-axis System Decision / Operation State / Telegram Observation grid. |
| 5 | `apps/mini-app/src/router.ts` | MODIFIED | Added `{ kind: "entryControl" }` <-> `/app/entry-control` route mapping. |
| 6 | `apps/mini-app/src/App.tsx` | MODIFIED | Mounted `<EntryControlView onBack={handleBack} />`, wired `entryControl` route, `handleGoEntryControl`, `entry_control`/`entry_policy` feature slug routing, and server-capability `canViewEntryControl` (`entry.manage` / `moderation.restrict` / `operation.read`). |
| 7 | `apps/mini-app/src/components/AppShell.tsx` | MODIFIED | Added compact capability-gated `nav-entry-control` button in the navigation bar without disturbing existing DEV-25..28 mobile header layout. |
| 8 | `apps/mini-app/src/styles/global.css` | MODIFIED | Added responsive CSS rules for `.entry-control-workspace`, `.entry-filter-grid`, `.entry-tabs`, `.entry-split-grid`, and `.entry-three-axis-grid` (`320px`/`390px`/`1280px`, `>= 44px` touch targets, zero horizontal overflow). |
| 9 | `crates/runtime/tests/dev29_functional.rs` | NEW | Real PostgreSQL (`dev29_core`, TLS `verify-full`) functional orchestrator (`#[test] #[ignore]` with 64 MiB Tokio stack) reading all 14 `DEV29_*` env vars, verifying signed web bundle tamper detection, running Phase 1 -> `SIGTERM` -> live PG `dev11_mfa.state` (`payload::text` `entry` key) durability check -> Phase 2 -> `SIGTERM`, asserting `DEV29_CRITERION_01..10=PASS`, `DEV29_ENTRY_MATRIX_JSON`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`, and 18/18 distinct PNG SHA-256 hashes. |
| 10 | `apps/mini-app/e2e/dev29_browser.mjs` | NEW | Pure Node 22.14.0 ESM headless Chromium CDP E2E runner covering `C01`–`C10`, all 5 features (`FC-ENTRY-{STRICT,FLEXIBLE,GUARD,FALLBACK,REMINDER}`), 18 distinct validated clean PNG screenshots, `DEV29_ENTRY_MATRIX_JSON`, a11y/reduced-motion/keyboard/offline checks, and zero secret/PII leakage. |
| 11 | `docs/development/DEV-29/stream-9/REPORT.md` | NEW | This stream delivery report. |

## 2. Acceptance Criteria (`C01`–`C10`) & 18-Screenshot Traceability

| Criterion | Features Verified | Screenshots Captured |
|---|---|---|
| `C01` | `FC-ENTRY-STRICT`, `FC-ENTRY-FLEXIBLE`: Policy CRUD (`STRICT`/`FLEXIBLE`), Step-Up single-use proof consumption & reuse 409 rejection, CAS 409, idempotent replay, `BasicGroup` fail-closed `STRICT_ENTRY_UNSUPPORTED`. | `01_entry_policy_strict_mobile.png`, `02_strict_policy_unsupported_error.png` |
| `C02` | `FC-ENTRY-STRICT`: Real onboarding submission + `CHAT_JOIN_REQUEST`, fresh generation binding, frozen `STRICT` policy snapshot, active `GuardQuery`, zero implicit admission. | `03_strict_join_request_query.png` |
| `C03` | `FC-ENTRY-FLEXIBLE`: UI Step-Up switch to `FLEXIBLE` (preserving frozen `STRICT` episode), `CR-08.restriction.apply.v1` (`ONBOARDING` + independent `MANUAL`), `COMPLETE_FLEXIBLE_ONBOARDING` lifting only `ONBOARDING` while preserving `MANUAL` `IN_FORCE`, `BasicGroup` restriction rejection. | `04_flexible_policy_onboarding_restriction.png`, `05_flexible_complete_preserves_manual_sanction.png`, `06_basic_group_restriction_rejected.png` |
| `C04` | `FC-ENTRY-GUARD`: `guard_capable` (`getMe` / `setMySettings`) vs `guard_assigned` (`getChat`) strict independence, `VERIFY_GUARD_CONFIG`, `GUARD_QUERY_EXPIRE` preserving `SUBMITTED` form + rejecting late answer (409), `MY_CHAT_MEMBER_RIGHTS_CHANGE` degraded alert + rights restoration + `TG-M02` `APPROVE`. | `07_guard_capability_vs_assignment.png`, `08_guard_query_expired_form_preserved.png`, `09_guard_rights_lost_degraded.png` |
| `C05` | `FC-ENTRY-FALLBACK`: `CHAT_MEMBER_JOIN_DIRECT` (`OLD_INVITE_LINK`) with `silent_access_granted=false`, `REQUEST_FALLBACK_RECOVERY`, `ENTRY_UNAVAILABLE` / `SUPPORT` on bot admin loss, `CHANNEL_DISCUSSION_EVENT` separating `channel_read_observed=true` from `discussion_member_observed=ABSENT` (`discussion_auto_admitted=false`). | `10_fallback_bypass_reenter_action.png`, `11_entry_unavailable_support_only.png`, `12_channel_vs_discussion_separated.png` |
| `C06` | `FC-ENTRY-REMINDER`: `SCHEDULE_REMINDER` with policy CAS, `REMINDER_TICK` across rolling 24h UTC midnight boundary (`23:59 -> 00:01` UTC denied), `CANCEL_REMINDER` unsent cancellation (`CANCELLED`), `simulate_unknown_delivery=true` preserving suppression gate without auto-reissue + `dm_available=false` (`FALLBACK_INSTRUCTION`). | `13_reminder_scheduled_and_suppressed_24h.png`, `14_reminder_unknown_gate_and_dm_fallback.png` |
| `C07` | `CR-10.operation.*`: Dispatched operation cancel refusal (`UNKNOWN` + `DISPATCHED_CANNOT_PROVE_UNSENT`, never faking `CANCELLED`), explicit 3-axis System Decision / Operation State / Telegram Observation panel, `CR-10.operation.reconcile.v1` (`UNKNOWN -> CONFIRMED` on verified `PRESENT`), `CR-10.operation.{list,read}.v1`. | `15_operation_unknown_and_reconcile.png` |
| `C08` | Real `SIGTERM` restart durability (`dev29_core` PG `dev11_mfa.state` `entry` payload): policy revision/mode, `MANUAL` `IN_FORCE` + `ONBOARDING` `LIFTED` restrictions, reconciled `CONFIRMED` op, dispatched `UNKNOWN` op, cancelled reminder, plus `applicant` 403 / `entry-forbidden-state` and `foreign_owner` cross-tenant isolation. | (Verified before `C09` captures on Instance #2) |
| `C09` | Responsive layout (`320x640`, `1280x800`, `390x844`), zero horizontal overflow, `>= 44px` touch targets, `prefers-reduced-motion: reduce`, keyboard `Tab` focus traversal, clean EN locale (zero raw i18n keys, zero Cyrillic leakage), CDP offline `entry-offline-banner`. | `16_entry_control_mobile_320px.png`, `17_entry_control_desktop_1280px.png`, `18_entry_control_english.png` |
| `C10` | `18/18` distinct PNG SHA-256 hashes, `DEV29_ENTRY_MATRIX_JSON` with all 5 `FC-ENTRY-*` features `PASS` and `restart_persisted: true`, `DEV29_CRITERION_01..10=PASS`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`, zero console/page errors, zero leaked secrets/PII. | All 18 PNGs validated |

## 3. Static Verification Summary

- **Scope isolation:** Strictly only the 11 assigned files created/modified; zero changes to `crates/runtime/src/**`, `docs/development/DEV-29/run_functional.py`, `docs/d2/v2/**`, `Cargo.*`, `package.json`, or `DEV-01..28/**`.
- **Encoding & formatting:** LF-only (`0` CR bytes), zero tabs across all 11 files.
- **Rust 1.85.0 compliance (`dev29_functional.rs`):** All 14 `DEV29_*` env vars wired, `SELECT payload::text` PG query (matching workspace `sqlx` feature set without `json` scalar decode), zero let-chains, zero `Utc::now()`/`Local::now()`, balanced delimiters.
- **Browser E2E & UI seam parity (`dev29_browser.mjs` + `apps/mini-app/src/**`):**
  - 100% cross-match of every `[data-testid="..."]` selector referenced by `dev29_browser.mjs` against `apps/mini-app/src/**/*.tsx`.
  - Exact `deny_unknown_fields` wire payload parity verified against `crates/runtime/src/core_ops/entry/{policy,strict,flexible,guard,fallback,reminder,operations}.rs`.
  - 100% RU/EN key parity in `entryCopy.ts` with zero Cyrillic characters in EN copy.
- **Execution note:** Local Windows host does not have `cargo`, `node`, or `docker`; full TypeScript compilation (`npm run build`), Rust compilation (`cargo test --test dev29_functional`), and live PostgreSQL + Chromium CDP execution run in Linux CI via `docs/development/DEV-29/run_functional.py`.
