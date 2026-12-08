# DEV-35 Engineering Handoff (`FUNCTIONAL_TEST`)

- **Status:** `READY_FOR_DEV_35_INDEPENDENT_AUDIT`
- **Feature Package:** Automated Moderation Detectors & Newcomer/Raid Protection (`Task No. 30`: `FC-MOD-ANTI-SPAM`, `FC-MOD-ANTI-PROFANITY`, `FC-MOD-ANTI-FLOOD`, `FC-MOD-NEWCOMER-RAID`)
- **Level:** `FUNCTIONAL_TEST` (demonstration testbed; NOT production-hardened)
- **Swarm:** `РОЙ V3.0 — ROOT + S1–S10`
- **Working Branch:** `dev/dev-35-detectors-protection`
- **Base (DEV-34 Accepted Delivery):** `76bed845c2284e20a94b0cfe6922955f9c5a6a5d` (tree `ade142be1dc609674ed5b496f48a0b9657e39f20`)
- **Untouched Main (`origin/main`):** `1d9090ed98b37630329c80ed2a1b2d8ae56e9062`
- **Tested Source:** `375d51c9d7665adb6d1081a687cf5a80b161329b` (tree `9befb90a049f5e79bd69a852ac7318bbc37aaf21`)
- **Linux CI (`dev35-functional-04`):** https://github.com/Burn2288/Genezis-Platform/actions/runs/48047751705 (`status=RUNNER_PASSED`, `build_exit=0`, `test_exit=0`, `10/10` criteria `PASS`, `4/4` features `PASS`)
- **Archived CI Bundle:** `docs/development/DEV-35/ci/dev35-functional-04/` (`Artifact IDs`: `16161972227`, `16161564889`; `10` distinct PNG screenshots verified visually)
- **Read-Only Final Audit:** `docs/development/DEV-35/stream-9/FINAL_AUDIT.md`

## Delivered Capabilities
1. **Anti-Spam Detector & Exception Enforcement (`FC-MOD-ANTI-SPAM`):** Configurator and synthetic event evaluator in `crates/runtime/src/core_ops/detectors/{spam_profanity,authz,projection}.rs` supporting invite/link/forward detectors with explicit whitelist/exception matching (`anti_spam_exception_verified=true`), optimistic CAS, RBAC checks, and empty-input preflight validation.
2. **Anti-Profanity Locale-Isolated Matching (`FC-MOD-ANTI-PROFANITY`):** Per-locale RU/EN profanity dictionary evaluation (`anti_profanity_locale_isolated=true`) with action configuration and `ProtectionView` / `AntiSpamProfanityPanel.tsx` UI controls.
3. **Anti-Flood Sliding Window & 24h Suppression (`FC-MOD-ANTI-FLOOD`):** Sliding-window flood rate detector (`flood.rs`, `AntiFloodPanel.tsx`, `anti_flood_sliding_verified=true`), rolling 24h warning/mute suppression counter (`rolling_24h_suppression_verified=true`), and privacy-preserving counter state with `0` raw flood message text persisted in PostgreSQL or archived evidence.
4. **Newcomer/Raid Protection & Assurance Step-Up (`FC-MOD-NEWCOMER-RAID`):** Protection activation/deactivation (`protection.rs`, `NewcomerRaidPanel.tsx`, `management_ops.rs` `CR-18.protection.{start,stop}.v1`) gated by assurance/Step-Up with single-use proof replay protection, explicit expiry semantics (`newcomer_raid_expiry_verified=true`), PostgreSQL persistence across Core restart (`restart_persisted=true`), and `OBSERVED_ONLY` non-claim enforcement (`protection-nonclaim-banner`).
5. **Mini App Workspace (`/app/protection`):** Bilingual RU/EN copy (`detectorsCopy.ts`), typed detector client (`detectors.ts`), responsive `320x640` mobile (`0` overflow) and `1280x800` desktop layouts verified across headless Chromium CDP E2E (`dev35_browser.mjs`) and 10 CI screenshots.

## Non-Claims & Governance Flags
- `engineering_progress=100`
- `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`
- `production_ready=false`
- `achieved_level=NONE`
- `GUI_NOT_RUN=false`
- `TELEGRAM_LIVE_GUI_NOT_RUN=true`
- `DEFERRED={F14-01,F14-02,F17-01,F17-02}`
- Explicit `OBSERVED_ONLY` non-claim: no claim of detecting all inflated/bought bots, classifying unknown history as newcomer/bot, or general URL classification/reputation filtering.
- `0` protected path modifications; `0` code/test/runner diff after `375d51c9d7665adb6d1081a687cf5a80b161329b`; `DEV-36` not started; `origin/main` untouched.
