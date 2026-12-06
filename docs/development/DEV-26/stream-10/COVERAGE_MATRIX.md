# DEV-26 Stream 10 — Verified Functional Coverage Matrix (`dev26-functional-04`)

- **Confirming Run:** `dev26-functional-04` (GitHub Actions Run `47688337708`, Job `146204898353`)
- **Tested Source Commit:** `40f61d656a93c495d7b8c358fd0fbc77dcb8a084`
- **Tested Source Tree:** `912888bd358b9c120ef96bbca5f7a1593b08c77c`
- **Archived Evidence:** `docs/development/DEV-26/stream-10/results/functional-04/`
- **Truthful Status Markers:**
  - `GUI_NOT_RUN`: `false`
  - `TELEGRAM_LIVE_GUI_NOT_RUN`: `true`
  - `audit_2`: `NOT_REQUIRED_FOR_FUNCTIONAL_TEST`
  - `production_ready`: `false`
  - `achieved_level`: `NONE`

---

## 1. Acceptance Criteria Coverage (`C01`–`C10`)

| Criterion | Stdout Marker | Summary Status | Associated Screenshots | Scope Verified in `dev26-functional-04` |
|---|---|---|---|---|
| `C01` | `DEV26_CRITERION_01=PASS` | `PASS` | — | Build, pinned `Node v22.14.0`, verified vendored `telegram-web-app.js` (`0` `.map`), locked Rust unit tests + release `genezis-core`, isolated TLS `verify-full` PG `dev26_core`, Chromium CDP bootstrap (`Chrome/158.0.8127.88`) |
| `C02` | `DEV26_CRITERION_02=PASS` | `PASS` | `01_projects_mobile.png`, `02_project_setup_mobile.png` | `FC-BYOB-VERIFY-OWNER`: independent owner verification, bot-token-as-owner `403` rejection, `STAGED -> ACTIVE` first-owner project creation, persistence across relogin, cross-tenant denial |
| `C03` | `DEV26_CRITERION_03=PASS` | `PASS` | `03_team_list_mobile.png`, `04_team_invitation_mobile.png` | `FC-TEAM-INVITE`: Step-Up gated invitation creation, separate browser context acceptance, visual and structural separation of `PENDING` vs active authority |
| `C04` | `DEV26_CRITERION_04=PASS` | `PASS` | `05_team_grants_mobile.png` | `FC-TEAM-GRANT`: delegation subset enforcement, Step-Up grant revocation, `capability_version` bump, subsequent revoked call returns `403` |
| `C05` | `DEV26_CRITERION_05=PASS` | `PASS` | `06_custody_safe_status.png` | `FC-BYOB-CUSTODY`: write-only `DEV26_TEST:` custody intake, real Telegram token format rejection, zero token leakage in DOM/storage/stdout/PNGs, safe status persistence across relogin |
| `C06` | `DEV26_CRITERION_06=PASS` | `PASS` | `07_binding_staged.png`, `08_binding_active.png` | `FC-BYOB-BIND`: `STAGED -> ACTIVE` bot binding requiring verified resource + custody receipt + global bot uniqueness, persisted across relogin |
| `C07` | `DEV26_CRITERION_07=PASS` | `PASS` | `09_resources_rights.png` | `FC-BYOB-RESOURCE`: `GROUP`/`CHANNEL` registration, insufficient rights vs `UNKNOWN` vs `VERIFIED` control verification states, CAS resource update |
| `C08` | `DEV26_CRITERION_08=PASS` | `PASS` | `10_rotation_confirmation.png`, `11_transfer_confirmation.png`, `12_binding_disconnected.png` | `FC-BYOB-ROTATE`, `FC-BYOB-TRANSFER`, `FC-BYOB-DISCONNECT`: credential epoch advance on rotation, independent-approval cross-project transfer with exclusive target activation, local disconnect preserving `external_state: "UNKNOWN"` across relogin/restart |
| `C09` | `DEV26_CRITERION_09=PASS` | `PASS` | `13_diagnostics_scoped.png` | `FC-DIAG-OWNER`: explicit `diagnostics.read` capability enforcement (`403` without grant even for owner), redacted operational read + `correlation_id` + `UNKNOWN`, cross-tenant denial |
| `C10` | `DEV26_CRITERION_10=PASS` | `PASS` | `14_mobile_320px.png`, `15_desktop_responsive.png`, `16_english_management.png` | Responsive mobile `320x640` and desktop `1280x800` layouts without horizontal overflow, RU/EN bilingual management screens, zero console/page errors, zero secret/storage leaks |

---

## 2. Ten Mandatory DEV-26 Features Coverage

| # | Feature ID | Screens | Core Handlers | Criterion | Screenshots | CI Status (`dev26-functional-04`) |
|---|---|---|---|---|---|---|
| 1 | `FC-BYOB-VERIFY-OWNER` | `BOOTSTRAP_IDENTITY`, `SETUP` | `management_ops::handle_bootstrap_establish`, `handle_project_create`, `handle_binding_activate_first_owner` | `C02` | `01_projects_mobile.png`, `02_project_setup_mobile.png` | `PASS` |
| 2 | `FC-TEAM-INVITE` | `TEAM` | `management_ops::handle_team_list`, `handle_capability_invite`, `handle_capability_accept` | `C03` | `03_team_list_mobile.png`, `04_team_invitation_mobile.png` | `PASS` |
| 3 | `FC-TEAM-GRANT` | `TEAM`, `HOME` | `management_ops::handle_capability_revoke` + `AuthorityState` | `C04` | `05_team_grants_mobile.png` | `PASS` |
| 4 | `FC-BYOB-CUSTODY` | `SETUP` | `management_ops::handle_custody_intake`, `handle_custody_status` | `C05` | `06_custody_safe_status.png` | `PASS` |
| 5 | `FC-BYOB-BIND` | `SETUP` | `management_ops::handle_binding_stage`, `handle_binding_activate`, `handle_binding_list`, `handle_binding_read` | `C06` | `07_binding_staged.png`, `08_binding_active.png` | `PASS` |
| 6 | `FC-BYOB-RESOURCE` | `SETUP` | `management_ops::handle_resource_register`, `handle_resource_verify`, `handle_resource_read`, `handle_resource_update` | `C07` | `09_resources_rights.png` | `PASS` |
| 7 | `FC-BYOB-ROTATE` | `SETUP` | `management_ops::handle_binding_rotate` | `C08` | `10_rotation_confirmation.png` | `PASS` |
| 8 | `FC-BYOB-TRANSFER` | `SETUP` | `management_ops::handle_binding_transfer` | `C08` | `11_transfer_confirmation.png` | `PASS` |
| 9 | `FC-BYOB-DISCONNECT` | `SETUP` | `management_ops::handle_binding_disconnect` | `C08` | `12_binding_disconnected.png` | `PASS` |
| 10 | `FC-DIAG-OWNER` | `DIAGNOSTICS` | `management_ops::handle_operation_list`, `handle_operation_read`, `browser_session::handle_diagnostics_read` | `C09` | `13_diagnostics_scoped.png` | `PASS` |

---

## 3. All 16 Verified PNG Screenshots Mapping

| # | Filename | Criterion | Dimensions | Bytes | Archived Parity |
|---|---|---|---|---|---|
| 1 | `01_projects_mobile.png` | `C02` | `390x844` | `72449` | 3-way SHA-256 PASS |
| 2 | `02_project_setup_mobile.png` | `C02` | `390x844` | `74049` | 3-way SHA-256 PASS |
| 3 | `03_team_list_mobile.png` | `C03` | `390x844` | `83581` | 3-way SHA-256 PASS |
| 4 | `04_team_invitation_mobile.png` | `C03` | `390x844` | `75037` | 3-way SHA-256 PASS |
| 5 | `05_team_grants_mobile.png` | `C04` | `390x844` | `86266` | 3-way SHA-256 PASS |
| 6 | `06_custody_safe_status.png` | `C05` | `390x844` | `79780` | 3-way SHA-256 PASS |
| 7 | `07_binding_staged.png` | `C06` | `390x844` | `72773` | 3-way SHA-256 PASS |
| 8 | `08_binding_active.png` | `C06` | `390x844` | `64085` | 3-way SHA-256 PASS |
| 9 | `09_resources_rights.png` | `C07` | `390x844` | `68389` | 3-way SHA-256 PASS |
| 10 | `10_rotation_confirmation.png` | `C08` | `390x844` | `77359` | 3-way SHA-256 PASS |
| 11 | `11_transfer_confirmation.png` | `C08` | `390x844` | `77426` | 3-way SHA-256 PASS |
| 12 | `12_binding_disconnected.png` | `C08` | `390x844` | `76287` | 3-way SHA-256 PASS |
| 13 | `13_diagnostics_scoped.png` | `C09` | `390x844` | `89567` | 3-way SHA-256 PASS |
| 14 | `14_mobile_320px.png` | `C10` | `320x640` | `49745` | 3-way SHA-256 PASS |
| 15 | `15_desktop_responsive.png` | `C10` | `1280x800` | `101305` | 3-way SHA-256 PASS |
| 16 | `16_english_management.png` | `C10` | `390x844` | `69674` | 3-way SHA-256 PASS |

---

## 4. Deferred & Non-Closed Items (Preserved Without PASS)

| Item | Disposition | Note |
|---|---|---|
| `F14-01` | `DEFERRED` (`DEFERRED_TO_LATER_FUNCTIONAL_TEST`) | Preserved open; not closed by DEV-26 |
| `F14-02` | `DEFERRED` (`DEFERRED_TO_LATER_FUNCTIONAL_TEST`) | Preserved open; not closed by DEV-26 |
| `F17-02` | `DEFERRED` (`DEFERRED_TO_LATER_FUNCTIONAL_TEST`) | Preserved open; not closed by DEV-26 |
| `F17-01` | `DEFERRED` (`DEFERRED_TO_STANDARD`) | Preserved open; not closed by DEV-26 |
| Live Telegram Client / Bot API | `TELEGRAM_LIVE_GUI_NOT_RUN=true` | Synthetic local Core + headless Chromium CDP + vendored SDK only |
| Second Independent Audit | `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST` | `production_ready=false`, `achieved_level=NONE` |
