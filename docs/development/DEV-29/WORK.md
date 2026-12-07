# DEV-29 Work Plan (`WORK.md`) — РОЙ V3.0 (`ROOT + S1–S10`)

- **Authorization:** `START_DEV_29_AUTHORIZED`, `FUNCTIONAL_TEST`, `Roadmap Task №24`
- **Stream Weights (Total 100%):**
  `ROOT` 10% | `S1` 12% | `S2` 8% | `S3` 9% | `S4` 9% | `S5` 9% | `S6` 9% | `S7` 9% | `S8` 9% | `S9` 10% | `S10` 6%
- **Checkpoints:**
  `10%` Wave 0 Baseline & Seams -> `28%` Wave 1 Core State/Contracts + CI Runner -> `91%` Wave 2 (`S2–S8` Domain Logic) + Wave 3 (`S9` Mini App UX & E2E) -> `100%` Wave 4 Confirming CI, Verbatim Archive, Visual Review & Handoff.

## Wave Breakdown

- **Wave 0 (`ROOT`, 10%):** Branch `dev/dev-29-strict-flexible-entry` from `be0b41ad`, preflight verification, `ENGINEER_PROMPT.txt`, `BASELINE.md`, `WORK.md`, `API_SEAMS.md`, `OWNERSHIP.md`, `COVERAGE_MATRIX.md`, `STATE_MACHINE.md`, sync worker branches `s1-dev29`..`s10-dev29`.
- **Wave 1 (`S1` 12% + parallel `S10` 6%):**
  - `S1`: `core_ops/entry/{model,mod}.rs`, initial compile-clean stubs for `{policy,strict,flexible,guard,fallback,reminder,operations}.rs`, `mfa/mod.rs`, `core_ops/mod.rs`, `browser_session.rs`, `http_server.rs` (`/v2/testing/entry-event`), `home_projection.rs`, StepUpProof reuse via `management_ops::consume_step_up_proof_shared`, DEV-29 synthetic fixtures.
  - `S10`: `docs/development/DEV-29/run_functional.py` implementing isolated Linux CI checks, pinned Node 22.14.0, verified vendored `telegram-web-app.js`, DEV-25..28 smoke `--no-run`, release `genezis-core`, `dev29_core` TLS PG, `dev29_functional`, `DEV29_ENTRY_MATRIX_JSON`, `18/18` distinct PNG checks.
- **Wave 2 (`S2`, `S3`, `S4`, `S5`, `S6`, `S7`, `S8` in parallel — 7 disjoint files under `crates/runtime/src/core_ops/entry/`):**
  - `S2`: `entry/policy.rs` (`CR-01.resource.update.v1` + `IP-entry-policy.write.v1`, frozen snapshot, fail-closed `STRICT` validation).
  - `S3`: `entry/strict.rs` (`FC-ENTRY-STRICT` managed route, `GuardQuery` generation binding, independent form TTL vs query window).
  - `S4`: `entry/flexible.rs` (`FC-ENTRY-FLEXIBLE` + `CR-08.restriction.{apply,lift}.v1`, supergroup capability check, independent sanction isolation).
  - `S5`: `entry/guard.rs` (`FC-ENTRY-GUARD`, `guard_capable` vs `guard_assigned`, `TG-M01`/`TG-M02`, expiry, non-repurpose, `my_chat_member` degradation).
  - `S6`: `entry/fallback.rs` (`FC-ENTRY-FALLBACK`, bypass classification, single recovery action `COMPLETE`/`REENTER`/`SUPPORT`/`UNAVAILABLE`, channel vs discussion separation, no silent admission).
  - `S7`: `entry/reminder.rs` (`FC-ENTRY-REMINDER`, `OnboardingReminder` + `ReminderSuppression` rolling 24h UTC gate `23:59->00:01`, `UNKNOWN` gate preservation, completion/withdrawal cancellation, DM fallback, 100/resource/min cap).
  - `S8`: `entry/operations.rs` (`CR-10.operation.{list,read,reconcile,cancel}.v1`, `OPERATION_OUTCOME_REPORT`, `UNKNOWN` non-auto-retry & cancel-unsent-only, `CR-04.entry.projection.v1` builder).
- **Wave 3 (`S9`, 10%):**
  - Mini App UI (`apps/mini-app/src/{api/entry.ts, i18n/entryCopy.ts, screens/EntryFallbackBanner.tsx, screens/EntryControlView.tsx, router.ts, App.tsx, components/AppShell.tsx, styles/app.css}`), Rust `crates/runtime/tests/dev29_functional.rs` (`SIGTERM` restart persistence), and Chromium CDP E2E `apps/mini-app/e2e/dev29_browser.mjs` (`C01–C10` + 18 distinct PNGs).
- **Wave 4 (`ROOT`, `S10`, `S9`):** Confirming CI (`dev29-functional-01+`), verbatim CI archival in `docs/development/DEV-29/ci/<run_label>/`, visual PNG inspection by `ROOT`, read-only audit by `S9`, `HANDOFF.md` & `RESULT.json` (`READY_FOR_DEV_29_INDEPENDENT_AUDIT`).
