# DEV-26 Stream 10 — Verified Functional Coverage Matrix (`dev26-functional-05` R1)

- **Confirming R1 Functional Run:** `dev26-functional-05` (GitHub Actions Run `47692722420`, Job `146218660961`, Artifact `16005992234`)
- **Tested Source Commit:** `2db3deffcf97c3cfa6582c09bae89e85f3c050e0`
- **Tested Source Tree:** `833e893bbb2ffc4f45c934cf2cacde43f07bac93`
- **Archived Confirming R1 Evidence:** `docs/development/DEV-26/stream-10/results/functional-05/`
- **Preserved Visual Artifact (Auditor §5):** `dev26-functional-04` (Run `47688337708`, Artifact `16004053391`, archived verbatim under `docs/development/DEV-26/stream-10/results/functional-04/screenshots/`)
- **Truthful Status Markers:**
  - `GUI_NOT_RUN`: `false`
  - `TELEGRAM_LIVE_GUI_NOT_RUN`: `true`
  - `audit_2`: `NOT_REQUIRED_FOR_FUNCTIONAL_TEST`
  - `production_ready`: `false`
  - `achieved_level`: `NONE`

---

## 1. Acceptance Criteria & R1 Blocker Closure (`C01`–`C10` + `B26-01`/`B26-02`)

| Criterion / Check | Stdout Marker | Summary Status (`dev26-functional-05`) | Associated Screenshots | Scope Verified in `dev26-functional-05` |
|---|---|---|---|---|
| `C01` | `DEV26_CRITERION_01=PASS` | `PASS` | — | Build, pinned `Node v22.14.0`, verified vendored `telegram-web-app.js` (`0` `.map`), locked Rust unit tests + release `genezis-core`, isolated TLS `verify-full` PG `dev26_core`, Chromium CDP bootstrap (`Chrome/158.0.8127.88`) |
| `C02` | `DEV26_CRITERION_02=PASS` | `PASS` | `01_projects_mobile.png`, `02_project_setup_mobile.png` | `FC-BYOB-VERIFY-OWNER`: independent owner verification, bot-token-as-owner `403` rejection, `STAGED -> ACTIVE` first-owner project creation, persistence across relogin, cross-tenant denial |
| `C03` | `DEV26_CRITERION_03=PASS` | `PASS` | `03_team_list_mobile.png`, `04_team_invitation_mobile.png` | `FC-TEAM-INVITE`: intent-bound Step-Up gated invitation creation, separate browser context acceptance, visual and structural separation of `PENDING` vs active authority |
| `C04` | `DEV26_CRITERION_04=PASS` | `PASS` | `05_team_grants_mobile.png` | `FC-TEAM-GRANT`: delegation subset enforcement, intent-bound Step-Up grant revocation, `capability_version` bump, subsequent revoked call returns `403` |
| `C05` | `DEV26_CRITERION_05=PASS` | `PASS` | `06_custody_safe_status.png` | `FC-BYOB-CUSTODY`: write-only `DEV26_TEST:` custody intake, real Telegram token format rejection, zero token leakage in DOM/storage/stdout/PNGs, safe status persistence across relogin |
| `C06` | `DEV26_CRITERION_06=PASS` | `PASS` | `07_binding_staged.png`, `08_binding_active.png` | `FC-BYOB-BIND`: `STAGED -> ACTIVE` bot binding requiring verified resource + custody receipt + global bot uniqueness + intent/target-bound Step-Up proofs, persisted across relogin |
| `C07` | `DEV26_CRITERION_07=PASS` | `PASS` | `09_resources_rights.png` | `FC-BYOB-RESOURCE`: `GROUP`/`CHANNEL` registration, insufficient rights vs `UNKNOWN` vs `VERIFIED` control verification states, CAS resource update |
| `C08` | `DEV26_CRITERION_08=PASS` | `PASS` | `10_rotation_confirmation.png`, `11_transfer_confirmation.png`, `12_binding_disconnected.png` | `FC-BYOB-ROTATE`, `FC-BYOB-TRANSFER`, `FC-BYOB-DISCONNECT`: credential epoch advance on rotation, independent-approval cross-project transfer with exclusive target activation (server-enforced approval regardless of client flags), local disconnect preserving `external_state: "UNKNOWN"` across relogin/restart |
| `C09` | `DEV26_CRITERION_09=PASS` | `PASS` | `13_diagnostics_scoped.png` | `FC-DIAG-OWNER`: explicit `diagnostics.read` capability enforcement (`403` without grant even for owner), redacted operational read + `correlation_id` + `UNKNOWN`, cross-tenant denial |
| `C10` | `DEV26_CRITERION_10=PASS` | `PASS` | `14_mobile_320px.png`, `15_desktop_responsive.png`, `16_english_management.png` | Responsive mobile `320x640` and desktop `1280x800` layouts without horizontal overflow, RU/EN bilingual management screens, zero console/page errors, zero secret/storage leaks |
| `B26-01` + `B26-02` (R1) | `DEV26_B26_02_INTENT_BOUND=PASS` | `PASS` | — | Live intent-bound & target-bound Step-Up enforcement: cross-command replay `403`, cross-target replay `403`, cross-scope `browser.complete`/`establish` `403`, command tamper `403`, transfer `require_approval: false` override rejected (`PENDING`/`APPROVE`) and missing `approval_ids` rejected (`403`) |

---

## 2. Ten Mandatory DEV-26 Features Coverage

| # | Feature ID | Screens | Core Handlers | Criterion | Screenshots | CI Status (`dev26-functional-05`) |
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

Preserved visual evidence from `dev26-functional-04` (Run `47688337708`, Artifact `16004053391`, archived under `results/functional-04/screenshots/`) plus live regeneration & validation in `dev26-functional-05` (Run `47692722420`, digests recorded in `results/functional-05/CI_RUN_MANIFEST.json`):

| # | Filename | Criterion | Dimensions | Preserved `functional-04` Bytes | R1 `functional-05` Bytes | Verification |
|---|---|---|---|---|---|---|
| 1 | `01_projects_mobile.png` | `C02` | `390x844` | `72449` | `72415` | Preserved 3-way PASS + R1 CI PASS |
| 2 | `02_project_setup_mobile.png` | `C02` | `390x844` | `74049` | `74056` | Preserved 3-way PASS + R1 CI PASS |
| 3 | `03_team_list_mobile.png` | `C03` | `390x844` | `83581` | `83581` | Preserved 3-way PASS + R1 CI PASS |
| 4 | `04_team_invitation_mobile.png` | `C03` | `390x844` | `75037` | `75032` | Preserved 3-way PASS + R1 CI PASS |
| 5 | `05_team_grants_mobile.png` | `C04` | `390x844` | `86266` | `86266` | Preserved 3-way PASS + R1 CI PASS |
| 6 | `06_custody_safe_status.png` | `C05` | `390x844` | `79780` | `79029` | Preserved 3-way PASS + R1 CI PASS |
| 7 | `07_binding_staged.png` | `C06` | `390x844` | `72773` | `69392` | Preserved 3-way PASS + R1 CI PASS |
| 8 | `08_binding_active.png` | `C06` | `390x844` | `64085` | `64142` | Preserved 3-way PASS + R1 CI PASS |
| 9 | `09_resources_rights.png` | `C07` | `390x844` | `68389` | `68389` | Preserved 3-way PASS + R1 CI PASS |
| 10 | `10_rotation_confirmation.png` | `C08` | `390x844` | `77359` | `78846` | Preserved 3-way PASS + R1 CI PASS |
| 11 | `11_transfer_confirmation.png` | `C08` | `390x844` | `77426` | `76582` | Preserved 3-way PASS + R1 CI PASS |
| 12 | `12_binding_disconnected.png` | `C08` | `390x844` | `76287` | `76287` | Preserved 3-way PASS + R1 CI PASS |
| 13 | `13_diagnostics_scoped.png` | `C09` | `390x844` | `89567` | `90292` | Preserved 3-way PASS + R1 CI PASS |
| 14 | `14_mobile_320px.png` | `C10` | `320x640` | `49745` | `51281` | Preserved 3-way PASS + R1 CI PASS |
| 15 | `15_desktop_responsive.png` | `C10` | `1280x800` | `101305` | `100981` | Preserved 3-way PASS + R1 CI PASS |
| 16 | `16_english_management.png` | `C10` | `390x844` | `69674` | `69476` | Preserved 3-way PASS + R1 CI PASS |

---

## 4. Deferred & Non-Closed Items (Preserved Without PASS)

| Item | Disposition | Note |
|---|---|---|
| `F14-01` | `DEFERRED` (`DEFERRED_TO_LATER_FUNCTIONAL_TEST`) | Preserved open; not closed by DEV-26 / R1 |
| `F14-02` | `DEFERRED` (`DEFERRED_TO_LATER_FUNCTIONAL_TEST`) | Preserved open; not closed by DEV-26 / R1 |
| `F17-02` | `DEFERRED` (`DEFERRED_TO_LATER_FUNCTIONAL_TEST`) | Preserved open; not closed by DEV-26 / R1 |
| `F17-01` | `DEFERRED` (`DEFERRED_TO_STANDARD`) | Preserved open; not closed by DEV-26 / R1 |
| Live Telegram Client / Bot API | `TELEGRAM_LIVE_GUI_NOT_RUN=true` | Synthetic local Core + headless Chromium CDP + vendored SDK only |
| Second Independent Audit | `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST` | `production_ready=false`, `achieved_level=NONE` |
