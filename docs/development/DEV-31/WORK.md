# DEV-31 Execution Plan (`РОЙ V3.0 — ROOT + S1–S10`)

- **Wave 0 (`ROOT`):** Branch `dev/dev-31-starter-spaces-grants` from `1d9090ed98b37630329c80ed2a1b2d8ae56e9062`, prompt, seams, ownership, coverage matrix, sync `s1`–`s10`.
- **Wave 1 (`S1` + `S10`):** Core `SpacesState` / router / bridges in `crates/runtime/src/core_ops/spaces/` + `mfa/mod.rs` + `browser_session.rs` + `home_projection.rs` + CI runner `docs/development/DEV-31/run_functional.py`.
- **Wave 2 (`S2`, `S4`, `S5`, `S7`, `S8`):** Backend implementation of `policy.rs`, `catalog.rs`, `grants.rs`, `authz.rs`, `admission_bridge.rs`.
- **Wave 3A (`S3`, `S6`, `S7`):** Mini App `SpacesView`, `InitialSpacesPolicyPanel`, `GrantsLifecyclePanel`, `OnboardingStatusView` Row 3 enrichment, routing, nav, CSS.
- **Wave 3B (`S9`) + Linux CI:** `crates/runtime/tests/dev31_functional.rs` + `apps/mini-app/e2e/dev31_browser.mjs`, CI `dev31-functional-01` (`10/10 PASS` + `10/10` PNGs).
- **Wave 4 (`S10` archival + `S9` read-only audit + `ROOT` handoff):** Verbatim CI evidence in `docs/development/DEV-31/ci/<run_label>/`, `HANDOFF.md`, `RESULT.json` (`READY_FOR_DEV_31_INDEPENDENT_AUDIT`), all `S1–S10` IDLE/waiting.
