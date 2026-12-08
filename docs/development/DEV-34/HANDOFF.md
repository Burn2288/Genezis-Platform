# DEV-34 Engineering Handoff (`FUNCTIONAL_TEST`)

- **Status:** `READY_FOR_DEV_34_INDEPENDENT_AUDIT`
- **Feature Package:** Rule Editors & Version Lifecycle (`Task No. 29`: `FC-UX-SIMPLE-EDIT`, `FC-UX-ADVANCED-EDIT`, `FC-MOD-RULE`, `FC-MOD-PREVIEW`, `FC-MOD-PUBLISH`, `FC-MOD-ROLLBACK`)
- **Level:** `FUNCTIONAL_TEST` (demonstration testbed; NOT production-hardened)
- **Swarm:** `РОЙ V3.0 — ROOT + S1–S10`
- **Working Branch:** `dev/dev-34-rule-editors`
- **Base (DEV-33 Accepted Delivery):** `9adb5440c3cfc7737ae46d59796b3651a84d371b` (tree `23048378b1854943db3a7c0aa38f5878daf6ed75`)
- **Untouched Main (`origin/main`):** `1d9090ed98b37630329c80ed2a1b2d8ae56e9062`
- **Tested Source:** `7688b9cd78bb371c0c5ea95276ad7e6b2bf61f03` (tree `c2808bd6a65f54253e3f5fb45c2a3669ed2fd001`)
- **Linux CI (`dev34-functional-01`):** https://github.com/Burn2288/Genezis-Platform/actions/runs/48022131150 (`status=RUNNER_PASSED`, `build_exit=0`, `test_exit=0`, `10/10` criteria `PASS`, `6/6` features `PASS`)
- **Archived CI Bundle:** `docs/development/DEV-34/ci/dev34-functional-01/` (`Artifact IDs`: `16151505783`, `16150966322`; `10` distinct PNG screenshots verified visually)
- **Read-Only Final Audit:** `docs/development/DEV-34/stream-9/FINAL_AUDIT.md`

## Delivered Capabilities
1. **Simple & Advanced Rule Editors (`FC-UX-SIMPLE-EDIT`, `FC-UX-ADVANCED-EDIT`):** Unified canonical `RuleSpec` v2 JSON editing across Simple builder mode (trigger + single predicate + action) and Advanced JSON editor mode inside `/app/rules` (`RulesView.tsx`, `RuleSimpleEditorPanel.tsx`, `RuleAdvancedEditorPanel.tsx`) with lossless `SIMPLE <-> ADVANCED` roundtrip preserving compound `predicate.op == "all"` trees.
2. **Rule Compilation, Syntax & Budget Validation (`FC-MOD-RULE`):** `CR-09.rule.draft.save.v1` and `CR-09.rule.{list,projection}.v1` reusing Frozen `crates/runtime/src/rules/syntax::parse_rule` and `validate_compilation` (`400` fail-closed rejection on invalid RE2 regex syntax, budget overflow, or schema violations), optimistic CAS (`409` stale `expected_version`), role-free RBAC (`member=403`, `foreign=404`, `applicant=404||403`), and DEV-25/26 empty-input preflight `409 INVALID_STATE`.
3. **Zero-Side-Effect Dry-Run Preview (`FC-MOD-PREVIEW`):** Immutable read-only `CR-09.rule.preview.v1` in `preview.rs` evaluating exact rule versions against synthetic sample events with verified zero mutations (`durable_quota_used == 0`, `effects_emitted_count == 0`).
4. **Step-Up Guarded Publish, Monotonic Rollback & Disable (`FC-MOD-PUBLISH`, `FC-MOD-ROLLBACK`):** `CR-09.rule.{publish,rollback,disable}.v1` gated by assurance/Step-Up (`management_ops::is_supported_assurance_command`) with single-use proof replay rejection (`409`), monotonic versioned history (`v6 PUBLISHED` with `rolled_back_from_version=3`), rule disabling, and PostgreSQL (`dev11_mfa.state`) persistence across Core `SIGTERM` restart.
5. **Mini App Workspace (`/app/rules`):** Bilingual RU/EN views, responsive `320x640` mobile (zero horizontal overflow), `1280x800` desktop 2-column layout, keyboard `Tab` focus navigation, and offline banner recovery verified in headless Chromium CDP + 10 CI screenshots.

## Non-Claims & Governance Flags
- `engineering_progress=100`
- `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`
- `production_ready=false`
- `achieved_level=NONE`
- `GUI_NOT_RUN=false`
- `TELEGRAM_LIVE_GUI_NOT_RUN=true`
- `DEFERRED={F14-01,F14-02,F17-01,F17-02}`
- `0` protected path modifications; `0` code/test/runner diff after `7688b9cd78bb371c0c5ea95276ad7e6b2bf61f03`; `DEV-35` not started; `origin/main` untouched.
