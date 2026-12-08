# FUNCTIONAL-LIVE-ACTIVATION-01 — Engineering Plan

## 1. Objective & Scope

Execute the authorized `FUNCTIONAL-LIVE-ACTIVATION-01` implementation on isolated working branch `feat/functional-live-activation-01` from accepted `main` commit `a08f7feccaec2b3c4488d136c32d33c7265d33d4` (`tree` `53595c11feee037567dda54af051e0b06cb794e6`), producing:

1. Minimal production-grade Telegram live integration (`TelegramBotApiClient` over `rustls`, Telegram WebApp `initData` HMAC-SHA256 verification, `@GenezisPlatformBot` webhook handler with secret verification and `/start` `web_app` button, initial single-owner bootstrap, BYOB live probe/execution reconciliation).
2. Mini App (`apps/mini-app`) real `Telegram.WebApp.initData` auth exchange and owner bootstrap flow, strictly hiding synthetic personas/adapter controls outside `synthetic` loopback mode.
3. Reproducible `linux-x86_64` release bundle workflow (`.github/workflows/release-build-linux-x86_64.yml` + `scripts/release/package_linux_x86_64.sh`) and isolated VDS deployment units/scripts (`deploy/vds/`) targeting core `127.0.0.1:18080`, PostgreSQL `127.0.0.1:55433` (`172.30.0.0/24`), and separate `genezis-cloudflared.service` for tunnel `genezis-platform` (`017acd47-d807-4ca6-88a1-07856c75bb0b`, domain `https://genezis.jcmir.ru/app/`).
4. Negative fail-closed security tests and live-parity functional E2E tests (release `genezis-core` in `pilot` mode + mock TLS/HTTPS or local mock Telegram Bot API + Chromium CDP) verifying all 10 criteria (`LIVE_ACT_CRITERION_01..10=PASS`).

## 2. Hard Guardrails & Invariants

- **Fixed Swarm:** `РОЙ V3.0 — ROOT + S1–S10` ONLY. No additional AI agents or subagents.
- **No VDS / Main / Token Touches:** ZERO edits on VDS, Cloudflare, or `main`; NO plaintext secrets/tokens in repo, logs, CI, or chat.
- **Rust / Toolchain Discipline:** Rust `1.85.0` edition `2024`; NO let-chains (`if let ... &&`); NO `let gen`; NO ambient `Utc::now()`/`Local::now()`; LF-only (`0` CR, `0` TAB).
- **Protected Paths (0 Diff Allowed):** `docs/d2/v2/**`, `Cargo.toml`, `Cargo.lock`, `crates/*/Cargo.toml`, `apps/*/Cargo.toml`, `apps/mini-app/package*.json`, `vendor/**`, `crates/runtime/src/secret_resolver/**`, `scripts/ci/**`, `.github/workflows/functional-test-ci.yml`, `docs/development/DEV-01..36/**`, `docs/development/DEV-25-30-CLOSURE/**`, `docs/development/DEV-31-36-CLOSURE/**`.
- **Preserved Non-Claims:** Keep `FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`, `FC-PLAN-PAYMENTS=PROPOSED`, `billing_payments_enabled=false`, `F17-01=DEFERRED_TO_STANDARD`; `F14-01`, `F14-02`, `F17-02` stay deferred/non-PASS until post-authorization live VDS proof.

## 3. Execution Waves

- **Wave 0 (ROOT):** Branch `feat/functional-live-activation-01`, `PLAN.md`, `OWNERSHIP.md`, `API_SEAMS.md`.
- **Wave 1 (S5, S2, S3, S7):** Core Telegram modules (`telegram_bot_api`, `telegram_auth`, `telegram_platform_bot`, `telegram_live_adapter`) and VDS/release packaging assets (`deploy/vds/**`, `scripts/release/package_linux_x86_64.sh`).
- **Wave 2 (S1, S4, S6, S10):** Core HTTP/session/pilot routing wiring, BYOB/outbox adapter wiring, Mini App WebApp auth & owner-bootstrap UI, CI release workflow & `run_live_activation_ci.py`.
- **Wave 3 (S8, S9):** Negative fail-closed security test suite (`live_activation_security.rs`) + Live-parity functional E2E test suite (`live_activation_functional.rs` + `live_activation_browser.mjs`).
- **Wave 4 (ROOT + CI):** Verify `release-build-linux-x86_64.yml` + run `functional-test-ci.yml` with `run_live_activation_ci.py`, inspect all screenshots and release tarball, fix any failure through sole file owners.
- **Final (S10 -> S9 -> ROOT):** Archive CI evidence (`ci/`), read-only final audit (`stream-9/FINAL_AUDIT.md`), `HANDOFF.md` + `RESULT.json` -> `READY_FOR_LIVE_ACTIVATION_IMPLEMENTATION_AUDIT`.
