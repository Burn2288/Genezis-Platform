# DEV-31–36 Closure & `STAND-01` Stream 6 (`s6`) Report

- **Branch:** `s6-closure36`
- **Base SHA:** `52e933b3645246468fc72c8f8ca966923615fbb0` (`WAVE0_SHA`, tree `37a30a77f08461ea3dafef844f2a9d95d8cbbf50`)
- **Exclusive Owned Files (3):**
  1. `docs/development/DEV-36/TEST_STAND_RUNBOOK.md` (UPDATED)
  2. `docs/development/DEV-36/MANUAL_TEST_CHECKLIST.md` (UPDATED)
  3. `docs/development/DEV-31-36-CLOSURE/stream-6/REPORT.md` (NEW)
- **Mode:** `FUNCTIONAL_TEST` (`TELEGRAM_LIVE_GUI_NOT_RUN=true`, `OBSERVED_ONLY`, `FC-PLAN-PAYMENTS=PROPOSED`, `production_ready=false`, `achieved_level=NONE`)

## Summary of Changes

1. **`docs/development/DEV-36/TEST_STAND_RUNBOOK.md`:**
   - Replaced manual CLI-heavy setup as the primary path with the automated **`STAND-01`** lifecycle commands (`START_TEST_STAND`, `STOP_TEST_STAND`, `RESTART_TEST_STAND`, `RESET_TEST_STAND`) for both Linux/WSL2 (`scripts/test_stand/*.sh`) and Windows PowerShell 5.1 (`scripts/test_stand/*.ps1`).
   - Documented entry URL `http://127.0.0.1:8080/app/`, health endpoints, configurable `STAND01_*` env vars, automatic PostgreSQL TLS (`pg_stand_ctl.py`) + DEV-10/11 migrations (`stand01_provision.rs`) + persistent background server + idempotent demo seeding (`seed_demo_data.py`), Windows WSL2 Ubuntu-24.04 prerequisites + Linux direct alternative, and strict `FUNCTIONAL_TEST` / `TELEGRAM_LIVE_GUI_NOT_RUN=true` / `FC-PLAN-PAYMENTS=PROPOSED` boundaries.
   - Documented all **12 synthetic personas** selectable in `EntryGate` (`owner`, `owner_with_diag`, `admin`, `moderator`, `member`, `applicant`, `foreign_owner`, `bootstrap_owner`, `invitee`, `approver`, `analytics_only_admin`, `privacy_agent`) with exact `subject_id`s verified against `crates/runtime/src/core_ops/browser_session.rs` and `management_ops.rs` / `model.rs`.

2. **`docs/development/DEV-36/MANUAL_TEST_CHECKLIST.md`:**
   - Covered all **10 product contours** across `DEV-25`–`DEV-36` (Entry/Roles/Team/BYOB, Forms/Onboarding/Analytics/Queue, Spaces/Grants, Migration, Moderation & Signals, Simple/Advanced Rules, Anti-Spam/Profanity/Flood/Raid, Support/Appeals/OP JIT, Voluntary Profile & Global Handle, Freemium Plans/Quotas + `RESTART_TEST_STAND` durability) plus base shell/i18n/320px/1280px/offline checks.
   - Every scenario explicitly provides all 5 required structured fields: **Роль входа** (exact `EntryGate` persona), **Экран / маршрут**, **Пошаговые действия** (UI-only, zero manual SQL/API), **Ожидаемый результат**, and **Восстановление исходного состояния** (`RESET_TEST_STAND`).

## Verification

- Verified LF-only (`0` CR, `0` TAB, trailing LF) across all 3 owned files.
- Verified strictly 3 files modified/created per `docs/development/DEV-31-36-CLOSURE/OWNERSHIP.md`, zero edits to any protected path, and zero sensitive strings/tokens.
