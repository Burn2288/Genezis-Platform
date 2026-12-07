# DEV-32 Acceptance Criteria & Feature Coverage Matrix (`C01–C10`, `FC-ENTRY-MIGRATION`)

- **Feature Covered:** `FC-ENTRY-MIGRATION` (`FUNCTIONAL_TEST`)
- **Required Stdout Tokens (`docs/development/DEV-32/run_functional.py`):**
  - `DEV32_CRITERION_01=PASS` .. `DEV32_CRITERION_10=PASS`
  - `DEV32_MIGRATION_MATRIX_JSON={"features":{"FC-ENTRY-MIGRATION":"PASS"},"restart_persisted":true,"unknown_ops_preserved":true,"scenarios_count":10,"matrix":{...}}`
  - `TELEGRAM_LIVE_GUI_NOT_RUN=true`

| Criterion | Functional & Security Verification Scope | PNG Evidence |
|---|---|---|
| `C01` | Migration workspace loads, role-free cap isolation (`mod`/`member` -> `403`, foreign `proj-beta` -> `404`), coverage shows `PARTIAL`/`UNKNOWN` & excludes unverified candidates | `01_migration_workspace.png` (`390x844`) |
| `C02` | `CR-06.migration.plan.v1` `PREVIEW` (session) + `COMMIT` (Step-Up required `403`, replay `409`), creates `DRAFT` plan over verified cohort only & honest `unknown_count` | `02_migration_plan_commit.png` (`390x844`) |
| `C03` | `CR-06.migration.start.v1` (`ACTIVATE` with `preview_token` + Step-Up -> `RUNNING`) + initial notice/grace cursor step (`CR-06.migration.step.v1`) | `03_migration_running_notice.png` (`390x844`) |
| `C04` | `CR-06.migration.pause.v1` (`RUNNING -> PAUSED`) & `CR-06.migration.resume.v1` (`PAUSED -> RUNNING` via fresh `RESUME` `preview_token` + Step-Up); preserves cursor & idempotency keys | `04_migration_pause_resume.png` (`390x844`) |
| `C05` | Post-grace `CR-06.migration.start.v1` (`AUTHORIZE_ENFORCEMENT` via fresh `preview_token` + Step-Up -> `enforcement_authorized=true`, receipt ID) & linked `CR-10.operation.read.v1` | `05_enforcement_authorized.png` (`390x844`) |
| `C06` | `CR-06.migration.finish.v1` (`COMPLETED`) keeps individual `UNKNOWN` operations unmasked; second plan `CR-06.migration.cancel.v1` (`CANCELLED`); invalid/CAS `409` | `06_migration_finished_unknown_ops.png` (`390x844`) |
| `C07` | Real `SIGTERM` Core restart + PostgreSQL `dev11_mfa.state` durability: paused/running migration resumes cleanly at exact `last_committed_ordinal` without duplicate jobs or scheduling unverified candidate | `07_post_restart_resume.png` (`390x844`) |
| `C08` | Mobile `320x640` viewport zero horizontal overflow (`scrollWidth <= 320`) & `>= 44px` touch targets | `08_mobile_320px.png` (`320x640`) |
| `C09` | Desktop `1280x800` layout, keyboard `Tab` focus & offline limited banner | `09_desktop_migration.png` (`1280x800`) |
| `C10` | Full English locale (`0` Cyrillic / `0` raw keys), clean console/assets, `DEV32_MIGRATION_MATRIX_JSON` verified | `10_english_migration.png` (`390x844`) |
