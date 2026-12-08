# FUNCTIONAL-LIVE-ACTIVATION-01 — Strict Physical File Ownership (1 File = 1 Sole Editor)

## ROOT
- `docs/development/LIVE-ACTIVATION-01/PLAN.md`
- `docs/development/LIVE-ACTIVATION-01/OWNERSHIP.md`
- `docs/development/LIVE-ACTIVATION-01/API_SEAMS.md`
- `docs/development/LIVE-ACTIVATION-01/HANDOFF.md`
- `docs/development/LIVE-ACTIVATION-01/RESULT.json`

## S1
- `crates/runtime/src/core_ops/mod.rs`
- `crates/runtime/src/core_ops/http_server.rs`
- `crates/runtime/src/core_ops/browser_session.rs`

## S2
- `crates/runtime/src/core_ops/telegram_platform_bot.rs`

## S3
- `crates/runtime/src/core_ops/telegram_live_adapter.rs`

## S4
- `crates/runtime/src/byob/resources.rs`
- `crates/runtime/src/effect_outbox/executor.rs`
- `apps/core/src/main.rs`

## S5
- `crates/runtime/src/core_ops/telegram_bot_api.rs`
- `crates/runtime/src/core_ops/telegram_auth.rs`

## S6
- `apps/mini-app/src/bridge/telegram.ts`
- `apps/mini-app/src/state/sessionContext.tsx`
- `apps/mini-app/src/screens/EntryGate.tsx`

## S7
- `deploy/vds/README.md`
- `deploy/vds/genezis-core.service`
- `deploy/vds/genezis-cloudflared.service`
- `deploy/vds/docker-compose.pg.yml`
- `deploy/vds/config.pilot.json`
- `deploy/vds/bootstrap_vds_env.sh`
- `deploy/vds/deploy_release.sh`
- `deploy/vds/install_tokens_prompt.sh`
- `deploy/vds/verify_protected_services.sh`
- `deploy/vds/verify_live_vds.sh`
- `scripts/release/package_linux_x86_64.sh`

## S8
- `crates/runtime/tests/live_activation_security.rs`
- `docs/development/LIVE-ACTIVATION-01/stream-8/SECURITY_VERIFICATION.md`

## S9
- `crates/runtime/tests/live_activation_functional.rs`
- `docs/development/LIVE-ACTIVATION-01/live_activation_browser.mjs`
- `docs/development/LIVE-ACTIVATION-01/stream-9/FINAL_AUDIT.md` (read-only audit written post-CI; no code edits)

## S10
- `.github/workflows/release-build-linux-x86_64.yml`
- `docs/development/LIVE-ACTIVATION-01/run_live_activation_ci.py`
- `docs/development/LIVE-ACTIVATION-01/ci/**` (post-CI archival only)
