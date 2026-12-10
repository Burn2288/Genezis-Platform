# Wave2 compatibility: Stream5 read-only baseline

Status: PARTIAL_WITH_EXPLICIT_BLOCKERS. This is source inspection and a review plan, not an independent audit PASS, compilation result, or functional qualification. No peer changes were merged; no build, runtime, browser, Telegram, VDS, or deployment action was performed.

## Exact reviewed revisions

- Product Base: `edb4bde7b6efaa964cfb805bd7b179bfbc45c5a7`; tree `bcc2d7468debfb34989db7359059ec1ae1b78fe1`.
- Instruction revision: `e2a0441ce270a191475a0992f48a083e519493e5`; tree `064e4b2bb86cc523b8efadb1389eecfad77bd027`. Its STREAM5_ENGINEER_PROMPT and CODEX_MIGRATION are instructions, not a product overlay. ROOT's direct delivery supersedes historical PREPARED_NOT_DELIVERED notes.
- API_SEAMS.md is identical between these two revisions (path-scoped git diff empty). Normative sections 5–8 define the integration and ten criteria. Frozen D2 is not modified or requalified.
- Later Wave2 commits have not been reviewed. ROOT must provide exact integrated SHA/tree for delta review; unpublished work and peer reports cannot establish compatibility.

Only the two stream-5 Markdown paths are owned by this delivery. Physical Streams1–5 are the five existing executors; historical S1–S10 are responsibilities, not additional agents.

## Actual seams and material gaps

All paths below are relative to the repository at the pinned product Base. Proposed seams describe required behavior, not already implemented Rust symbols.

| Boundary and actual paths/callables | Baseline evidence and incompatibility | Required seam / sole owner routing |
|---|---|---|
| `crates/runtime/src/core_ops/mod.rs`; sibling `telegram_auth.rs`, `telegram_bot_api.rs`, `telegram_platform_bot.rs`, `telegram_live_adapter.rs` | Wave1 files exist, but mod.rs does not declare the Telegram modules. Their source alone does not establish linked runtime availability. | Stream1 wires module declarations under ROOT coordination; compile visibility must be checked by integration owner. |
| `core_ops/telegram_auth.rs::verify_telegram_webapp_init_data` → `VerifiedTelegramWebAppUser`; `core_ops/http_server.rs::build_browser_request_meta` / `browser_session.rs::BrowserRequestMeta` | HTTP builds `expected_origin` as `http://{bound_addr}` (http_server.rs:811). No Telegram auth/owner-bootstrap routes occur in this Base HTTP source. Verified DTO alone is not session authority. | Stream1: server-owned public origin, pilot cookie policy, authenticated exchange, CSRF, single-owner bootstrap and server capabilities/current session projection; Stream3 consumes sanitized response. |
| `crates/runtime/src/identity/audience.rs::{ServerVerifiedSubject,TrustedSessionIngress,require_production_subject_source}` | `require_production_subject_source()` returns `Result<Infallible, AudienceError>` with `SourceUnavailable` (302–304); no live Telegram typed producer exists. Current session/owner admission cannot be assumed from a Telegram ID or browser JSON. | ROOT must assign sole owner for typed verified-subject producer and admission bridge before accepting Stream1/3 end-to-end session/owner claims. Do not bypass provenance with fixture constructors. |
| `core_ops/http_server.rs::handle_testing_endpoint`; `BrowserSessionService` | Testing handler checks ingress mode and session_adapter presence. No explicit synthetic-environment check here. Existing synthetic behavior is not proof of pilot 404 isolation. | Stream1: synthetic AND adapter gate; pilot must reject every testing route regardless of client parameters. |
| `apps/mini-app/src/bridge/telegram.ts`; `state/sessionContext.tsx`; `screens/EntryGate.tsx`; `api/client.ts::syntheticEntry` | Bridge exposes rawInitData as transport input; session context imports/calls syntheticEntry. No Telegram exchange/bootstrap call occurs in these session/client files. Persona-driven establish is not live admission. | Stream3: server exchange and capabilities, explicit bootstrap, reload/current-session recovery, outside-WebApp fail closed; no query-based pilot authority or initDataUnsafe authority. Runtime response contract owned by Stream1. |
| `core_ops/telegram_platform_bot.rs::{handle_webhook_request,verify_webhook_secret}` → HTTP webhook | Wave1 handler source does not install its HTTP route. | Stream1: route-id dispatch, wrong route 404 / wrong secret 401 before outbound, no browser CSRF on Telegram webhook. Mock request capture required later. |
| `core_ops/telegram_live_adapter.rs::{LiveBotRights::to_byob_rights,LiveControlProbeObservation,probe_byob_resource_control}` → `byob/resources.rs::SignedControlObservation`; `byob/service.rs::apply` | pub(crate) rights conversion exists, but it does not mint a signed observation. service.apply accepts SyntheticToken/SyntheticRoster and invokes ad.resources.observe at line757. Wizard completion cannot prove a live signed control observation. | Stream2 integrates probe→validated/signable observation using existing trust boundary. ROOT must explicitly assign `byob/service.rs` if needed: it is outside Stream2's reported ownership. No unsigned or client-supplied rights admission. |
| `core_ops/telegram_live_adapter.rs::{LiveAdapterOutcome::to_executor_outcome,LiveEffectOutcome::executor_outcome,execute_and_reconcile_live_effect}` → `effect_outbox/executor.rs::AdapterOutcome`; `core_ops/worker_bridge.rs::run_effect_lifecycle` | pub(crate) outcome conversion exists. worker_bridge owns SyntheticExecutor, constructs fixture(), and lifecycle invokes synthetic execution (line1049 onward). Updating executor.rs alone cannot prove live worker dispatch. | Stream2 adapters + Stream1/ROOT coordinated worker_bridge owner assignment. Preserve commit-before-network boundary and three outcomes; ambiguous must not grant success or permanent failure. |
| Candidate future paths (names to be confirmed by Stream4): `docs/development/LIVE-ACTIVATION-01/run_live_activation_ci.py`, `.github/workflows/live-activation-ci.yml`, `tests/live_activation_security.rs`, `tests/live_activation_functional.rs`, browser harness | None of these named future artifacts exists in Base inventory. Their CLI/result schema is not an implemented interface at this revision. Existing functional-test-ci.yml remains protected. | Stream4 publishes exact runner paths/CLI, tested source/tree, artifact paths, exit/result mapping, mock endpoint injection, lifecycle/cleanup; Wave3 Stream2 security and Stream3 functional/browser bind only after published Wave2. Do not invent imports into private pub(crate) APIs from external integration tests. |
| `scripts/release/package_linux_x86_64.sh` | line187 uses current UTC time; manifest line206 includes built_at_utc. Two otherwise equal builds can differ in bytes. No reproducibility claim is established by this inspection. | Stream4/ROOT: deterministic timestamp/input policy or explicit narrower artifact claim, then actual double-build byte/checksum comparison. Packager is read-only for Stream5. |

## Integration gates and ownership blockers

1. ROOT resolves audience producer/admission ownership and service.rs/worker_bridge.rs scope before end-to-end acceptance. These are concrete integration dependencies, not permission requests to the user.
2. Streams1/3 agree HTTP status/body/session-capabilities shape, CSRF transport and reload semantics. Rust type names beyond existing code must be published by owners, not invented by this report.
3. Stream4 publishes runner contract; Stream2/3 tests use public product surfaces or explicitly owned in-crate test seams. External tests cannot import pub(crate) types directly.
4. ROOT supplies integrated Wave2 SHA/tree; Stream5 then reviews actual deltas against this baseline and the adjacent matrix. Present documents do not approve future code.

Delivery readiness is documentary only. Functional integration remains PARTIAL_WITH_EXPLICIT_BLOCKERS. `production_ready=false`, `achieved_level=NONE`, `audit2=NOT_REQUIRED`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`, `OBSERVED_ONLY`; payments PROPOSED/disabled. F14/F17 deferred, never PASS. No STANDARD/HIGH_PRODUCTION/DEV37 expansion.

## Pinned sources

- [docs/development/LIVE-ACTIVATION-01/API_SEAMS.md](https://github.com/Burn2288/Genezis-Platform/blob/edb4bde7b6efaa964cfb805bd7b179bfbc45c5a7/docs/development/LIVE-ACTIVATION-01/API_SEAMS.md)
- [crates/runtime/src/identity/audience.rs](https://github.com/Burn2288/Genezis-Platform/blob/edb4bde7b6efaa964cfb805bd7b179bfbc45c5a7/crates/runtime/src/identity/audience.rs)
- [crates/runtime/src/core_ops/http_server.rs](https://github.com/Burn2288/Genezis-Platform/blob/edb4bde7b6efaa964cfb805bd7b179bfbc45c5a7/crates/runtime/src/core_ops/http_server.rs)
- [crates/runtime/src/core_ops/telegram_live_adapter.rs](https://github.com/Burn2288/Genezis-Platform/blob/edb4bde7b6efaa964cfb805bd7b179bfbc45c5a7/crates/runtime/src/core_ops/telegram_live_adapter.rs)
- [crates/runtime/src/byob/service.rs](https://github.com/Burn2288/Genezis-Platform/blob/edb4bde7b6efaa964cfb805bd7b179bfbc45c5a7/crates/runtime/src/byob/service.rs)
- [crates/runtime/src/core_ops/worker_bridge.rs](https://github.com/Burn2288/Genezis-Platform/blob/edb4bde7b6efaa964cfb805bd7b179bfbc45c5a7/crates/runtime/src/core_ops/worker_bridge.rs)
- [scripts/release/package_linux_x86_64.sh](https://github.com/Burn2288/Genezis-Platform/blob/edb4bde7b6efaa964cfb805bd7b179bfbc45c5a7/scripts/release/package_linux_x86_64.sh)
