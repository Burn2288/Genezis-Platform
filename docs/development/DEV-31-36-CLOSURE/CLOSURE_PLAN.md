# GENEZIS-Platform — Final Functional Integration (`DEV-31–36`) & `STAND-01` Closure Plan

- **Integration Branch:** `integration/dev-31-36-functional-closure`
- **Candidate Base (`DEV-36` Accepted Delivery):** `75c1765d2bf4a62c97b86aecf6e51fbb1bdf79ae` (tree `d1a61aea0511184cc0fbda60b3cc65f7e1cad3ab`)
- **Current `origin/main` (untouched):** `1d9090ed98b37630329c80ed2a1b2d8ae56e9062` (verified ancestor of `75c1765d`)
- **Frozen `docs/d2/v2` Tree (matches `origin/main`):** `edc8f929ceea476e7a3a269e6417b69d10247f5f`
- **Active Level:** `FUNCTIONAL_TEST` (`audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`, `GUI_NOT_RUN=false`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`, `OBSERVED_ONLY`)
- **Program Scope:** Final functional integration closure of accepted packages `DEV-31`–`DEV-36` + practically launchable interactive owner test stand **`STAND-01`** (`http://127.0.0.1:8080/app/`). Not a new product milestone (`DEV-37`), no merge to `main`, no `STANDARD` / `HIGH_PRODUCTION`.

---

## 1. Accepted Delivery Ancestry (`DEV-31`–`DEV-36` & `main`)

| Item | Commit SHA | Ancestor of `75c1765d` |
| --- | --- | --- |
| `origin/main` | `1d9090ed98b37630329c80ed2a1b2d8ae56e9062` | Verified `True` |
| `DEV-31` Accepted Delivery | `9562065c206ca5ed5602949f9c929671927f831e` | Verified `True` |
| `DEV-32` Accepted Delivery | `150dd02c90753445087271f5826d81b169d23b79` | Verified `True` |
| `DEV-33` Accepted Delivery | `9adb5440c3cfc7737ae46d59796b3651a84d371b` | Verified `True` |
| `DEV-34` Accepted Delivery | `76bed845c2284e20a94b0cfe6922955f9c5a6a5d` | Verified `True` |
| `DEV-35` Accepted Delivery | `f251661d822f43ad8ea965f4f8c8c3cff80f83f1` | Verified `True` |
| `DEV-36` Accepted Delivery | `75c1765d2bf4a62c97b86aecf6e51fbb1bdf79ae` | Verified `True` (`HEAD`) |

---

## 2. Verbatim Original Audit Reports Included (`6/6`)

| Package | Audit Commit SHA | Blob SHA-1 | Bytes | Repository Path |
| --- | --- | --- | ---: | --- |
| `DEV-31` | `dd4f86444dcc7df46f38629c22165395b911fe9f` | `6268df278afc97073610cee78fdcc75f9467ca62` | 2863 | `docs/auditor/DEV-31-FUNCTIONAL-TEST-2026-12-07/AUDIT_REPORT.md` |
| `DEV-32` | `1257ec11035865b145208bdb12827c40d1ccd06a` | `cc85bd7ea35a3cedda30a568ff1208ce829ed842` | 2642 | `docs/auditor/DEV-32-FUNCTIONAL-TEST-2026-12-08/AUDIT_REPORT.md` |
| `DEV-33` | `4909ab22cea1edfbe5dad4e31b3515519c618294` | `2ead303df9559de62d45e337d67693c57ad1a3bf` | 2760 | `docs/auditor/DEV-33-FUNCTIONAL-TEST-2026-12-08/AUDIT_REPORT.md` |
| `DEV-34` | `ccbf6bbc96e70f0d0c2f0eedab91bec117dd57e2` | `d85343f9388da24ca1b2598866e9025fba3e43ad` | 2851 | `docs/auditor/DEV-34-FUNCTIONAL-TEST-2026-12-08/AUDIT_REPORT.md` |
| `DEV-35` | `ec46caa9078b0b12e0fe4a5524fa809fe7b512b3` | `f9eb011d28cdc884ca06c9ae3e954f3ad5013eb3` | 2734 | `docs/auditor/DEV-35-FUNCTIONAL-TEST-2026-12-08/AUDIT_REPORT.md` |
| `DEV-36` | `a9d9054de2b3f202111ea96181c3fbb8dd166d44` | `6a66fc3e40ecd88afda518fdf104e19aafb3d2c8` | 3097 | `docs/auditor/DEV-36-FUNCTIONAL-TEST-2026-12-08/AUDIT_REPORT.md` |

---

## 3. Combined End-to-End Integration Contours (`INT31_36_CRITERION_01..10`)

1. Core (`genezis-core --release serve --mode all`) + Mini App (`apps/mini-app/dist`, CSP, vendored `telegram-web-app.js`), Auth, Roles (`EntryGate` incl. `owner`, `admin`, `moderator`, `member`, `applicant`, `privacy_agent`, `foreign_owner`), Projects, Team & BYOB Bots (`/app/setup`, `/app/team`, `01_roles_projects_team.png`).
2. Communities, Forms, Onboarding, Analytics, Entry Policies & Decision Queue (`DEV-27`–`DEV-30` smoke, `02_forms_analytics_queue.png`).
3. Starter Spaces & Additional Grants (`DEV-31`, `/app/spaces`, `03_spaces_grants.png`).
4. Member Migration Workflow (`DEV-32`, `/app/migration`, `04_migration_workflow.png`).
5. Manual Moderation, Effective State & Observable Signals (`DEV-33`, `/app/moderation`, `05_moderation_signals.png`).
6. Simple & Advanced Rule Editors (`DEV-34`, `/app/rules`, `06_rules_editor.png`).
7. Anti-Spam, Anti-Profanity, Anti-Flood & Newcomer/Raid Protection (`DEV-35`, `/app/protection`, `07_protection_detectors.png`).
8. Support, Appeals & Independent Two-Person OP JIT (`DEV-36`, `/app/support`, `privacy_agent`, `08_support_appeals_op_jit.png`).
9. Voluntary Profile, Global Handle Registry & Freemium Plans/Quotas (`DEV-36`, `/app/profile`, `/app/plans`, `FC-PLAN-PAYMENTS=PROPOSED`, `09_profile_handle_plans.png`).
10. Real `SIGTERM` Core Restart Persistence in TLS `verify-full` PostgreSQL + Desktop `1280x800` + Pure EN Locale (`0` Cyrillic) + Clean Runtime (`0` page/console/asset/leak errors) + 10 Distinct PNGs + `INT31_36_MATRIX_JSON` (`10_post_restart_desktop.png`).

---

## 4. `STAND-01` Interactive Test Stand Architecture

- **Entry URL:** `http://127.0.0.1:8080/app/`
- **Lifecycle Commands:**
  - `START_TEST_STAND`: `bash scripts/test_stand/START_TEST_STAND.sh` (Windows WSL2 wrapper: `powershell -ExecutionPolicy Bypass -File scripts/test_stand/START_TEST_STAND.ps1`)
  - `STOP_TEST_STAND`: `bash scripts/test_stand/STOP_TEST_STAND.sh` (`STOP_TEST_STAND.ps1`)
  - `RESTART_TEST_STAND`: `bash scripts/test_stand/RESTART_TEST_STAND.sh` (`RESTART_TEST_STAND.ps1`)
  - `RESET_TEST_STAND`: `bash scripts/test_stand/RESET_TEST_STAND.sh` (`RESET_TEST_STAND.ps1`)
- **Automated Isolated Provisioning:** TLS CA+certs + persistent Docker PostgreSQL `16.8-alpine`, signed release package + installation permit (`stand01_provision.rs`), `config install`, DEV-10/11 schemas, detached `genezis-core serve --mode all`, idempotent synthetic demo seeding (`seed_demo_data.py` via standard HTTP session + CSRF endpoints without auth bypass), persistent running server until explicit stop.
- **Role Switching:** Dropdown in `EntryGate` (`SYNTHETIC TEST ADAPTER` strictly loopback-isolated) with all 12 roles including `privacy_agent` (`subj-dev28-privacy`) and `analytics_only_admin`.
- **CI Verification of `STAND-01`:** `run_integration.py` runs real Linux `START -> synthetic auth & marker mutation -> RESTART (persistence verified) -> RESET (clean seed restored) -> STOP`.
- **Host Environment Note (Windows Host):** Current operator Windows host lacks an installed WSL2 distro, Docker Engine, Rust toolchain, Node.js, and local PostgreSQL binaries. Primary Linux/WSL2 `.sh` scripts and Windows `.ps1` WSL2 wrappers are delivered; full runtime execution of `STAND-01` is factually proved in Linux CI (`ubuntu-24.04`).

---

## 5. Disposition of Historical `DEFERRED` Items (Preserved Without `PASS`)

| Item | Original Definition (DEV-13..18) | Disposition in `DEV-31–36` Functional Build | Status |
| --- | --- | --- | --- |
| `F14-01` | Group & channel connected, typed, persisted, visible via live Telegram resource probe | Retained `DEFERRED` without `PASS` (`TELEGRAM_LIVE_GUI_NOT_RUN=true`, external Bot API not exercised) | `DEFERRED_TO_LATER_FUNCTIONAL_TEST` |
| `F14-02` | Rejection when connecting unavailable Telegram resource / insufficient permissions | Retained `DEFERRED` without `PASS` (requires live Telegram Bot API probe) | `DEFERRED_TO_LATER_FUNCTIONAL_TEST` |
| `F17-02` | Minimal synthetic reconciliation `UNKNOWN` preserving result only on confirmed observation | Retained `DEFERRED` without `PASS` (no external Telegram Effect Outbox `UNKNOWN` reconciliation run in closure) | `DEFERRED_TO_LATER_FUNCTIONAL_TEST` |
| `F17-01` | Stale lease/fence rejected without another adapter invocation | Explicitly preserved deferred until `STANDARD` operational hardening | `DEFERRED_TO_STANDARD` |
