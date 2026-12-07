# DEV-30 Work Plan (`WORK.md`) — РОЙ V3.0 (`ROOT + S1–S10`)

- **Authorization:** `START_DEV_30_AUTHORIZED`, `FUNCTIONAL_TEST`, `Roadmap Task №25`
- **Weights:** `ROOT 10%` | `S1 12%` | `S2 10%` | `S3 10%` | `S4 12%` | `S5 10%` | `S6 8%` | `S7 8%` | `S8 8%` | `S9 7%` | `S10 5%`

## Waves

- **Wave 0 (`ROOT` 10%):** Preflight, branch `dev/dev-30-decision-queue`, planning package, sync `s1`–`s10`.
- **Wave 1 (`S1` 12% + `S10` 5% in parallel):**
  - `S1`: `MfaState::access_queue` (`AccessQueueState`), `core_ops/access_queue/{model,mod}.rs`, stubs `{queue,decide,override_flow,status_projection,authz,entry_bridge}.rs`, `browser_session.rs` & `home_projection.rs` wiring, `CR-05.source.submit.v1` auto-enqueue hook, `CR-04.onboarding.projection.v1` `SELF` enrichment hook.
  - `S10`: `docs/development/DEV-30/run_functional.py` & `stream-10/REPORT.md`.
- **Wave 2 (`S2`, `S4`, `S5`, `S6`, `S7`, `S8` in parallel — 6 disjoint files under `access_queue/`):**
  - `S2`: `queue.rs` (`enqueue_from_onboarding_submission`, `CR-06.access.{request,cancel,list}.v1`)
  - `S4`: `decide.rs` (`CR-07.request.decide.v1` Approve/Decline + CAS)
  - `S5`: `override_flow.rs` (`CR-07.request.override.v1` Owner-only override + immutable history)
  - `S6`: `status_projection.rs` (`CR-06.access.projection.v1` + `attach_decision_status_to_self_projection`)
  - `S7`: `authz.rs` (role-free capabilities, tenant/resource scope, `BOOTSTRAP_RESTRICTED` block)
  - `S8`: `entry_bridge.rs` (integration with DEV-29 `EntryControlState`, `STRICT`/`FLEXIBLE`, `Operation` ledger, non-faked Telegram observation)
- **Wave 3A (`S3`, `S6`, `S7` in parallel — disjoint UI files) -> Wave 3B (`S9` E2E & Rust test):**
  - `S3`: `api/accessQueue.ts`, `i18n/queueCopy.ts`, `screens/AccessRequestDetailCard.tsx`, `screens/DecisionQueueView.tsx`
  - `S6`: `screens/OnboardingStatusView.tsx`, `screens/CommunityHomeView.tsx`
  - `S7`: `router.ts`, `App.tsx`, `components/AppShell.tsx`, `styles/global.css`
  - `S9`: `crates/runtime/tests/dev30_functional.rs`, `apps/mini-app/e2e/dev30_browser.mjs` (`C01–C10`, 13 PNGs, `SIGTERM` durability)
- **Wave 4 (`ROOT`, `S10`, `S9`):** Confirming CI `dev30-functional-01+`, verbatim CI archive `docs/development/DEV-30/ci/<run_label>/`, visual PNG inspection, read-only audit, `HANDOFF.md` & `RESULT.json` (`READY_FOR_DEV_30_INDEPENDENT_AUDIT`).
