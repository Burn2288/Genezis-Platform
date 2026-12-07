# DEV-29 Engineering Handoff (`READY_FOR_DEV_29_INDEPENDENT_AUDIT`)

- **Assignment:** DEV-29 — Strict & Flexible Entry, Guard & Fallback (`Roadmap Task №24`, `START_DEV_29_AUTHORIZED`)
- **Active Level:** `FUNCTIONAL_TEST`
- **Status:** `READY_FOR_DEV_29_INDEPENDENT_AUDIT`
- **Engineering Progress:** `100%` (`10/10` criteria `PASS`, `5/5` features `PASS`, `18/18` distinct Chromium CDP PNGs, PostgreSQL `SIGTERM` restart durability verified)
- **Independent Acceptance:** `PENDING_INDEPENDENT_AUDIT` (Chief Auditor №9)
- **Execution Model:** `РОЙ V3.0 — ROOT + S1–S10` (strict 1 file = 1 sole editor; zero subagents, zero new agents, zero nested swarms)

## 1. Exact Git Provenance & Protected Branch Invariance

| Artifact / Ref | Commit SHA | Tree SHA | Notes |
|---|---|---|---|
| **Base (DEV-28 Accepted Delivery, untouched)** | `be0b41ad0e5d97e67dee2089b2689781110cf0b8` | `29eeffe3652bc15d57a45b138f4405a2df58cbd8` | `origin/dev/dev-28-traffic-attribution-analytics` |
| **DEV-28 Audit Commit (`f7118499...`, untouched)** | `f7118499bcc424db5e9e709ae5da93fd2a2a1944` | — | `PASS_FOR_DEV_28_FUNCTIONAL_TEST_SCOPE` (`10/10`) |
| **Infra `origin/main` (untouched)** | `c77318d9363f99cfdfb9e25bf8cab41a91197348` | `6bbc5e58a5ef4e035dc5af2d0b6c61071afaf832` | Controls `functional-test-ci.yml` |
| **DEV-25 Accepted Delivery (untouched)** | `f85a3bd5da1c3a73063166e76056558ee930d1c0` | `68d953cbfbd644b31c941bef1aef41b7c8d338f8` | Preserved intact |
| **DEV-26 Accepted Delivery (untouched)** | `b591ead942b71975e5ad754cad85b52cdeb822f3` | `03336ac7a05e7e4827ca893d70ef4e30d0dd6058` | Preserved intact |
| **DEV-27 Accepted Delivery (untouched)** | `185f05f8203b2475bfd767fdeb16ead39491028f` | `94f2fbc47d5dd702476af852b27a0d40722bd3d7` | Preserved intact |
| **Confirming `Tested Source` (`dev29-functional-04`)** | `7a81686c884f85c48ed4ec8833861a3efdcb7551` | `193d26d52954fd1fb3fac0cedbc954f21321480d` | Exact commit executed in CI Run `47801451914` |
| **Confirming CI Archive Merge (`s10-dev29`)** | `8bb23db43f56af7bf825e2a09d337edc0848f8c7` | `727f255949f9c268a509c49e8f6ced5d23abbcd3` | Verbatim 21 CI artifacts + `stream-10/REPORT.md` |
| **Working Branch** | `dev/dev-29-strict-flexible-entry` | Delivery is branch `HEAD`; `Tested Source (7a81686c) -> Delivery` diff touches ONLY `docs/development/DEV-29/{ci/dev29-functional-04/**,stream-10/REPORT.md,HANDOFF.md,RESULT.json}` (`0` code/test delta). |

Protected paths check (`be0b41ad..HEAD` across `docs/d2/v2/**`, `docs/d1/v2/**`, `.github/**`, `scripts/ci/**`, `Cargo.toml`, `Cargo.lock`, `apps/mini-app/package.json`, `apps/mini-app/package-lock.json`, `vendor/**`, `crates/secret_resolver/**`, `docs/development/DEV-01..28/**`): **0 modifications**.

## 2. Confirming Functional CI & Evidence (`dev29-functional-04`)

- **Run URL:** https://github.com/Burn2288/Genezis-Platform/actions/runs/47801451914 (`Job 146568300679`)
- **Functional Bundle Artifact:** `genezis-ci-functional-dev29-functional-04-47801451914-1` (`id: 16051581720`, `4588` B, `sha256:0d0ee1fbfc5819ada9b1122f305bd50a2b46774fcd797a35dc74185172d22f6c`) — https://github.com/Burn2288/Genezis-Platform/actions/runs/47801451914/artifacts/16051581720
- **Screenshots Bundle Artifact:** `genezis-ci-screenshots-dev29-functional-04-47801451914-1` (`id: 16051491895`, `1262672` B, `sha256:40ba61816131089fbd4fc3152676e7bb1a9f8b7b9c339e739f6fab035e6ff7a4`) — https://github.com/Burn2288/Genezis-Platform/actions/runs/47801451914/artifacts/16051491895
- **Toolchain Verified in CI:** `rustc 1.85.0`, `cargo 1.85.0`, `Node v22.14.0` (verified vendored `telegram-web-app.js` `127770` B, `0` `.map`), `Chrome/158.0.8127.88` CDP, isolated TLS `verify-full` PostgreSQL `16.8-alpine`, locked workspace unit tests (`--workspace --lib`), compile smoke `DEV-25..28` (`--no-run`), release `genezis-core`, `dev29_functional` (`19.42s`, `1 passed; 0 failed`).
- **Results & Boundary Flags:** `status=RUNNER_PASSED` / `FUNCTIONAL_SCENARIOS_PASSED`, `criteria=10/10 PASS` (`DEV29_CRITERION_01..10=PASS`), `18/18` distinct PNGs, `preflight_ok=true`, `cleanup_ok=true`, `build_exit=0`, `test_exit=0`, `runner_exit=0`, `GUI_NOT_RUN=false`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`, `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`.

### Verified `DEV29_ENTRY_MATRIX_JSON`

```json
{"features":{"FC-ENTRY-STRICT":"PASS","FC-ENTRY-FLEXIBLE":"PASS","FC-ENTRY-GUARD":"PASS","FC-ENTRY-FALLBACK":"PASS","FC-ENTRY-REMINDER":"PASS"},"restart_persisted":true,"steps_count":10,"matrix":{"c01_policy_stepup_cas_basic_reject":true,"c02_strict_join_request_frozen_snapshot":true,"c03_flexible_restriction_manual_sanction_preserved":true,"c04_guard_capable_vs_assigned_expiry_rights_lost":true,"c05_fallback_recovery_channel_discussion_separated":true,"c06_reminder_rolling_24h_unknown_gate_dm_fallback":true,"c07_operations_cancel_reconcile_three_axis":true,"c08_pg_restart_durability_authority_isolation":true,"c09_responsive_320_1280_en_a11y_offline":true,"c10_all_18_distinct_clean_pngs":true}}
```

### Archived Original Chromium CDP Screenshots (`18/18` Distinct SHA-256)

1. `01_entry_policy_strict_mobile.png` (`390x844`, `72745` B, `sha256:a6fe22e2cdefda9f280b1a41872df927c9ba2cbe56225e996970e17e0d7d20ae`)
2. `02_strict_policy_unsupported_error.png` (`390x844`, `72727` B, `sha256:6c60bde87a91b30ef1a46445fe492848120d360b1e4f5133988d23392a37aeb7`)
3. `03_strict_join_request_query.png` (`390x844`, `66344` B, `sha256:d6c477a464ff59e75c062ec833d45b2608fd196afaf5310d2971073d074c2d7f`)
4. `04_flexible_policy_onboarding_restriction.png` (`390x844`, `62267` B, `sha256:ad8aefb9f6c7dcf6ab02584bd6a3181d25bc6a3017c3fdc716b3cf18f56aa985`)
5. `05_flexible_complete_preserves_manual_sanction.png` (`390x844`, `62316` B, `sha256:e60a9aba5dfc57558023c02de6f0b23e5d0c10620b2a3b99fcf62bb77bfdb893`)
6. `06_basic_group_restriction_rejected.png` (`390x844`, `65182` B, `sha256:088b0a79e3d051cdbea171ac925031dfc1953d65c175adf258e360975fde8d5b`)
7. `07_guard_capability_vs_assignment.png` (`390x844`, `61357` B, `sha256:1ca74e58feeda87eefcb56220ea2381eff0e757fcff66366b2a50148f35db9e5`)
8. `08_guard_query_expired_form_preserved.png` (`390x844`, `68990` B, `sha256:cd09210c9c961747d6b81c7612c617afe067e00e1081dcb24c7dda466c852838`)
9. `09_guard_rights_lost_degraded.png` (`390x844`, `73949` B, `sha256:9a66982056086b2d5b7038db05e3316dae29a2c784768335e65928c3b80f9f5f`)
10. `10_fallback_bypass_reenter_action.png` (`390x844`, `78573` B, `sha256:f2f28657c1f9a6310cee7b30a5541e3d477b6eed3ae5f028ba26960ecdb9dd12`)
11. `11_entry_unavailable_support_only.png` (`390x844`, `79052` B, `sha256:536731a64c54f49b494e9392a17a6d638060b39a0a3fc82aaa834d3ea7b9e5cd`)
12. `12_channel_vs_discussion_separated.png` (`390x844`, `76777` B, `sha256:35d413f3f185baad4d8f4414373a120f91a982fc8797bd540e8087547d89f53a`)
13. `13_reminder_scheduled_and_suppressed_24h.png` (`390x844`, `78575` B, `sha256:3eaf4c2d955280a07d060cbea7465c6ca763e1641cd09bb4d6fb29372519c026`)
14. `14_reminder_unknown_gate_and_dm_fallback.png` (`390x844`, `78942` B, `sha256:fa691709e2f6d607ff2de8f8d0eebfdaff69723025ae75e2c88a9bfd4d33acf8`)
15. `15_operation_unknown_and_reconcile.png` (`390x844`, `76814` B, `sha256:dac431bf29d6e586a80be1d1491a1c6eb7cf2ae0f3b03af8cf98e211e811796d`)
16. `16_entry_control_mobile_320px.png` (`320x640`, `47025` B, `sha256:57c1e912a0e278cc116768bed942b21059c31e024e169be22d5235921e9ddebe`)
17. `17_entry_control_desktop_1280px.png` (`1280x800`, `103168` B, `sha256:6dba39a3f4ece99b16739df35f7e80878029513a6f246dfda8fd1cbaa0321fa9`)
18. `18_entry_control_english.png` (`390x844`, `69774` B, `sha256:643957baa13e52eda7d9e6cb9d633966ebd89ffa2304fc9f2c8e76cfd5303d93`)

## 3. Delivered Features, Architecture Consistency & Preserved Boundaries

- **Implemented Features (`FUNCTIONAL_TEST`):** `FC-ENTRY-STRICT`, `FC-ENTRY-FLEXIBLE`, `FC-ENTRY-GUARD`, `FC-ENTRY-FALLBACK`, `FC-ENTRY-REMINDER`, plus unified `CR-10.operation.{list,read,reconcile,cancel}.v1` & `CR-08.restriction.{apply,lift}.v1`.
- **Single-Source Core Consistency (`B26-01`, `B27-01`):** `crates/runtime/src/core_ops/entry/{mod,policy}.rs` reuses `management_ops::consume_step_up_proof_shared` (zero duplicate `StepUpState` writers); `CR-01.resource.update.v1` & `CR-10.operation.{list,read}.v1` unify Core `ManagementOpsState` + `EntryControlState` atomically inside one PostgreSQL UOW while remaining backward-compatible with DEV-26..28.
- **Preserved `DEFERRED` Items:** `F14-01`, `F14-02`, `F17-02` (`DEFERRED_TO_LATER_FUNCTIONAL_TEST`), `F17-01` (`DEFERRED_TO_STANDARD`).
- **Final Checks & Swarm Status:**
  - `S9` strictly read-only final audit completed on `8bb23db43f56af7bf825e2a09d337edc0848f8c7` (`ALL CHECKS PASS`).
  - `ROOT` directly inspected representative archived PNGs (`01`, `16`, `18` after `<select>` width clamp; `02`, `05`, `07`, `08`, `10`, `12`, `13`, `14`, `15`, `17`), confirming zero `320px`/`390px` horizontal clip/overflow, crisp RU/EN localization, and explicit 3-axis separation (`System Decision` vs `Operation State` vs `Telegram Observation`).
  - All `S1–S10` are `IDLE/waiting`; product merge and DEV-30 are NOT started.
