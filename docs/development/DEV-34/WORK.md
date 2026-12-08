# DEV-34 Work Breakdown & Wave Plan (`ROOT + S1–S10`)

## Wave 0 — ROOT
- Create `dev/dev-34-rule-editors` from `9adb5440c3cfc7737ae46d59796b3651a84d371b`.
- Write `BASELINE.md`, `ENGINEER_PROMPT.txt`, `WORK.md`, `API_SEAMS.md`, `OWNERSHIP.md`, `COVERAGE_MATRIX.md`.

## Wave 1 — Foundation & CI Runner (`S1` + `S10`)
- **S1:** Author `crates/runtime/src/core_ops/rule_editor/{mod,model}.rs` + Wave 2 stubs (`authz.rs`, `draft.rs`, `preview.rs`, `lifecycle.rs`, `projection.rs`); wire `pub mod rule_editor` in `core_ops/mod.rs`; add `pub(crate) rule_editor: RuleEditorState` in `mfa/mod.rs`; register `CR-09.rule.{publish,rollback,disable}.v1` in `management_ops::is_supported_assurance_command`; wire `browser_session.rs` (keeping empty-input `CR-09.rule.publish.v1` fallback to `handle_guarded_preflight` for DEV-25/26!); wire `home_projection.rs` (`handle_home_read_with_all_domains_and_rule_editor`); write `docs/development/DEV-34/stream-1/REPORT.md`.
- **S10:** Author `docs/development/DEV-34/run_functional.py` (`DEV34_*`, `DEV34_CRITERION_01..10=PASS`, `DEV34_RULES_MATRIX_JSON` with all 6 `FC-*` features, `lossless_roundtrip_verified=true`, `preview_side_effect_free=true`, `rollback_history_verified=true`, `restart_persisted=true`, `scenarios_count=10`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`, 10 distinct PNGs, PG DB `dev34_core`).

## Wave 2 — Rule Editor Backend (`S2`, `S4`, `S5`, `S7`, `S8`)
- **S2:** `rule_editor/draft.rs` (`CR-09.rule.draft.save.v1`, `CR-09.rule.list.v1`).
- **S4:** `rule_editor/projection.rs` (`CR-09.rule.projection.v1`).
- **S5:** `rule_editor/lifecycle.rs` (`CR-09.rule.publish.v1`, `CR-09.rule.rollback.v1`, `CR-09.rule.disable.v1` with `consume_step_up_proof_shared`).
- **S7:** `rule_editor/authz.rs` (role-free `RuleEditorCapability` + `Status::Revoked` + tenant isolation).
- **S8:** `rule_editor/preview.rs` (`CR-09.rule.preview.v1` strictly read-only dry-run evaluator).

## Wave 3A — Mini App UI (`S3`, `S6`, `S7`)
- **S3:** `apps/mini-app/src/api/ruleEditor.ts`, `apps/mini-app/src/i18n/ruleEditorCopy.ts`, `apps/mini-app/src/screens/RulesView.tsx`.
- **S6:** `apps/mini-app/src/components/{RuleSimpleEditorPanel.tsx, RuleAdvancedEditorPanel.tsx, RulePreviewAndHistoryPanel.tsx}`.
- **S7:** Route `/app/rules` (`router.ts`, `AppShell.tsx`, `App.tsx`, `styles/global.css`).

## Wave 3B — Functional Suite (`S9`)
- **S9:** `crates/runtime/tests/dev34_functional.rs` & `apps/mini-app/e2e/dev34_browser.mjs` (`C01–C10`, real `SIGTERM` Core restart, 10 distinct PNGs).

## Wave 4 — CI Verification & Closure (`S10`, `S9`, `ROOT`)
- Linux CI `functional-test-ci.yml` (`dev34-functional-01`), visual PNG review, archival `docs/development/DEV-34/ci/<run_label>/`, `stream-9/FINAL_AUDIT.md`, `HANDOFF.md`, `RESULT.json`.
