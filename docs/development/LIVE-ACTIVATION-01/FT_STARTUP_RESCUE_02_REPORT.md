# FT-STARTUP-RESCUE-02 — 2026-12-12

**BLOCKED_ROOT_CAUSE_UNDETERMINED — final UI confirmation only.** The original Core startup cause is identified and corrected; a working Core startup was observed. The last confirmation lost its result during cleanup, so its application outcome remains unknown. Neither deployment-review readiness nor owner-preview readiness is claimed.

## Actual result

| Observation | Evidence |
| --- | --- |
| CORE_STARTED=true, CORE_READY=true | Iteration 2: live process, `/health/live`=200, `/health/ready`=200, fixture PostgreSQL available |
| MINI_APP_HTTP_AVAILABLE=true | Iteration 2: actual HTML and one frontend asset returned successfully |
| Complete HTML-linked assets and `/v2/runtime`=200 | **UNVERIFIED**; iteration 2 returned runtime=503; iteration 3 produced no retained result |
| Login / main authenticated user flow / physical browser | **NOT_RUN**; no real Telegram or configured owner authority was introduced |
| Immediate owner-accessible preview | **NOT_AVAILABLE** from this delivery; no persistent server or URL was created |

## Causes and minimal corrections

1. Core emitted the exact fixed code `ACTIVE_CONFIG_BINDING_DRIFT`. `PositiveInteger(1).to_string()` produces `1e0`, while SQL BIGINT formatting produces `1`; two startup guards incorrectly compared these strings. Both now use typed numeric equality, retaining digest, deployment and ACTIVE checks. [Source correction](https://github.com/Burn2288/Genezis-Platform/commit/06493d3ccee5633c7d0ac1559263d5f29bf54ce4); [two focused regression tests passed](https://github.com/Burn2288/Genezis-Platform/commit/b01c7da2b09d19f9eb51c19e7ef3ec55a2e9bf7f). This required one Core-only rebuild; iteration 2 confirmed startup.
2. Both diagnostic filters now share a closed source-backed vocabulary, cover forwarded artifact/trust and nested startup codes, preserve stdout/stderr separately and flag unknown/truncated/incomplete evidence. Preflight and focused filter components passed before startup. No raw private trace was published.
3. The observed runtime=503 exposed another concrete input incompatibility: the fixture pinned ordinary JSON bytes, while bootstrap policy loading also requires RFC8785 canonical digests. Policy and both registries now use canonical bytes and matching pins. Generated-input Node/Rust digest and config-parser components passed. [Input correction and reuse entry](https://github.com/Burn2288/Genezis-Platform/commit/c62462a450374fdce2259043874ec329ae3a678f). This is **component-verified, not HTTP-confirmed**.
4. Iteration 3's public job log identifies an uncaught `subprocess.TimeoutExpired` in the runner's `finally` Docker cleanup (30 seconds). It prevented `STARTUP_RESCUE.json` from being written/uploaded. That explains evidence loss, **not why the preceding operation or Docker stalled**. The private result cannot be recovered from the retained artifacts. The [bounded follow-up](https://github.com/Burn2288/Genezis-Platform/commit/f7d98374c9ed3173640afbe01b3497d2c12a2cec) persists safe JSON before cleanup and catches/classifies cleanup failures. A short mocked component preserved the original safe snapshot through injected container/namespace timeouts (PASS). This runner correction has not been startup/CI-confirmed; no fourth run occurred.

## Three iterations — budget exhausted

| Run | Exact setup source / tree | Result |
| --- | --- | --- |
| [48957795544](https://github.com/Burn2288/Genezis-Platform/actions/runs/48957795544) | `05ad0eaadb68e868e052e4f21843c1365c7de8f8` / `231f2371292a49ce163da12f39b746209067dd8b` | Exact code `ACTIVE_CONFIG_BINDING_DRIFT`, exit 78; cleanup successful |
| [48958723593](https://github.com/Burn2288/Genezis-Platform/actions/runs/48958723593) | `a99afdf659a18ec1ad86c64d45ed0db7dbc11111` / `b06a8be52b26b1061ea088b29d66e1f62f8b659a` | Core/live/ready/DB/HTML/asset passed; runtime=503, unauthenticated session=403; cleanup successful. The earlier target's SMOKE_PASSED does **not** establish UI readiness. |
| [48960580285](https://github.com/Burn2288/Genezis-Platform/actions/runs/48960580285) | `e1b980991d12babf966234995cc2a1854b9040ef` / `73886f0fd3a32022da64def3902221176ad0a320` | Existing Core reused, canonical input correction and stricter runtime/all-assets target selected; job failed, result absent, cleanup not confirmed |

No fourth startup iteration, full functional CI #4, historical suite or second audit was run. No blind timeout extension or speculative permissions/authority change was made. The final infrastructure stall/application outcome remains unresolved within the authorized three runs.

## Usable build identity

Patched Linux x86_64 Core: source `a99afdf659a18ec1ad86c64d45ed0db7dbc11111`, tree `b06a8be52b26b1061ea088b29d66e1f62f8b659a`, Rust 1.85.0, SHA-256 **`523b1f465636e235a89dc064af2c902bdf1bea43b0b3c5fafc085f591cdb7124`**. [Core artifact](https://github.com/Burn2288/Genezis-Platform/actions/runs/48958723593/artifacts/16610359313) contains the actual executable, checksum and separate provenance; downloaded Windows bytes match this SHA. Artifact retention is seven days. The binary is a startup-confirmed build, not a production release or completed login qualification.

Web and migrations remain from [release 48617983071](https://github.com/Burn2288/Genezis-Platform/actions/runs/48617983071), source `638aba1dc20242ed5c0fbea901820aac131bf445`, tree `be73ffcbc23e1158fb72f42ae055f332d454b488`, archive SHA-256 `ed83511fb6ad7224f185d3ed6f46a6525843549c21ae5a89e28a3efc557fcd3a`. They were not rebuilt; the original archive was not relabelled or replaced. Only the two confirmed runtime source files changed in the product; dependencies and schemas did not change.

## Owner access and handoff

[Stream 5's narrow existing-stand assessment](ISOLATED_OWNER_PREVIEW_ASSESSMENT.md) found no confirmed running owner-accessible synthetic setup. The existing STAND-01 needs Linux/WSL, Docker/TLS PostgreSQL and compatible declared synthetic provisioning (`runtime.env` or its existing provisioner). Owner Windows currently has Node but no confirmed working Linux/Docker/Rust setup; Node-only static web cannot supply the Session/Runtime APIs. No new permanent server, public synthetic endpoints, real bot connections or fake authority were created.

Real Telegram login/owner setup remains dependent on actual provider/configured owner and reviewer provisioning. CI used disposable isolated mocks; it is not real Telegram PASS. The next controlled confirmation must use the retained Core and existing web/migrations with canonical inputs, preserve safe evidence despite cleanup failures and obtain a separately authorized startup budget. No deployment or merge is performed here.

ROOT used only existing S1/S4/S5; all five streams return IDLE. Main remains `a08f7feccaec2b3c4488d136c32d33c7265d33d4`; VDS, Cloudflare, real secrets and Frozen D2 are unchanged. Earlier [RESCUE-01 report](https://github.com/Burn2288/Genezis-Platform/blob/1c54373f14a5c09b4c26701173547d76aafdec18/docs/development/LIVE-ACTIVATION-01/FT_STARTUP_RESCUE_REPORT.md) is preserved. Overall accepted engineering progress stays 80%; `production_ready=false`, `achieved_level=NONE`. This handoff preserves the demonstrated startup improvement without inventing final UI acceptance.
