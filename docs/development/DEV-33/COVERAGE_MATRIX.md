# DEV-33 Acceptance Criteria & Feature Coverage Matrix (`C01–C10`)

- **Features Covered (`3/3`):** `FC-MOD-MANUAL`, `FC-MOD-EFFECTIVE`, `FC-MOD-SIGNALS` (`FUNCTIONAL_TEST`)
- **Required Stdout Tokens (`docs/development/DEV-33/run_functional.py`):**
  - `DEV33_CRITERION_01=PASS` .. `DEV33_CRITERION_10=PASS`
  - `DEV33_MODERATION_MATRIX_JSON={"features":{"FC-MOD-MANUAL":"PASS","FC-MOD-EFFECTIVE":"PASS","FC-MOD-SIGNALS":"PASS"},"restart_persisted":true,"cause_isolation_verified":true,"signal_separation_verified":true,"scenarios_count":10,"matrix":{...}}`
  - `TELEGRAM_LIVE_GUI_NOT_RUN=true`

| Criterion | Functional & Security Verification Scope | PNG Evidence |
|---|---|---|
| `C01` | Moderation workspace loads on `/app/moderation`; role-free RBAC (`member`/`applicant` -> `403`, foreign `proj-beta` -> `404`), permitted actions visible for `owner`/`mod` | `01_moderation_workspace.png` (`390x844`) |
| `C02` | `FC-MOD-SIGNALS`: Displays separated `TELEGRAM_BOT_FLAG` (`is_bot=true`), `CONFIRMED_VIOLATION`, `SUSPICION`, `UNKNOWN_OBSERVATION` with provenance & timestamps | `02_observable_signals.png` (`390x844`) |
| `C03` | `FC-MOD-SIGNALS`: Recording synthetic signals preserves separation & rejects `NAME_SCRIPT_ONLY`/`LANGUAGE_ONLY`/`SILENCE_ONLY`/`MISSING_MEMBERSHIP_ROW` as proved violation/bot (`400`) | `03_signal_guardrails.png` (`390x844`) |
| `C04` | `FC-MOD-MANUAL`: Timed `CR-08.restriction.apply.v1` (`MANUAL` with reason + `until` UTC Z) succeeds with operation receipt, persists `IN_FORCE`; BasicGroup `res-alpha-basic` fails closed (`409`) | `04_manual_measure_applied.png` (`390x844`) |
| `C05` | `FC-MOD-EFFECTIVE`: Co-existing independent causes (`ONBOARDING` + `MANUAL` + `SPAM`) compute combined `RESTRICTED` dimensions & active causes | `05_combined_measures.png` (`390x844`) |
| `C06` | `FC-MOD-MANUAL` + `FC-MOD-EFFECTIVE`: Lifting `MANUAL` (`CR-08.restriction.lift.v1`) transitions ONLY that sanction to `LIFTED`, leaving `SPAM` in force & keeping effective permissions `RESTRICTED` | `06_cause_isolation_lift.png` (`390x844`) |
| `C07` | Real `SIGTERM` Core restart + PostgreSQL durability: signals, audit log, active restrictions (`SPAM`), and `UNKNOWN` external readback (`raise_rights_deferred=true`) survive restart | `07_post_restart_effective.png` (`390x844`) |
| `C08` | Mobile `320x640` viewport zero horizontal overflow (`scrollWidth <= 320`) & `>= 44px` touch targets | `08_mobile_320px.png` (`320x640`) |
| `C09` | Desktop `1280x800` layout, keyboard `Tab` focus & offline limited banner | `09_desktop_moderation.png` (`1280x800`) |
| `C10` | Full English locale (`0` Cyrillic / `0` raw keys), clean console/assets, `DEV33_MODERATION_MATRIX_JSON` verified | `10_english_moderation.png` (`390x844`) |
