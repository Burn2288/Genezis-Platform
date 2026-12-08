# DEV-34 Acceptance Criteria & Feature Coverage Matrix (`C01–C10`)

- **Features Covered (`6/6`):** `FC-UX-SIMPLE-EDIT`, `FC-UX-ADVANCED-EDIT`, `FC-MOD-RULE`, `FC-MOD-PREVIEW`, `FC-MOD-PUBLISH`, `FC-MOD-ROLLBACK` (`FUNCTIONAL_TEST`)
- **Required Stdout Tokens (`docs/development/DEV-34/run_functional.py`):**
  - `DEV34_CRITERION_01=PASS` .. `DEV34_CRITERION_10=PASS`
  - `DEV34_RULES_MATRIX_JSON={"features":{"FC-UX-SIMPLE-EDIT":"PASS","FC-UX-ADVANCED-EDIT":"PASS","FC-MOD-RULE":"PASS","FC-MOD-PREVIEW":"PASS","FC-MOD-PUBLISH":"PASS","FC-MOD-ROLLBACK":"PASS"},"lossless_roundtrip_verified":true,"preview_side_effect_free":true,"rollback_history_verified":true,"restart_persisted":true,"scenarios_count":10,"matrix":{...}}`
  - `TELEGRAM_LIVE_GUI_NOT_RUN=true`

| Criterion | Functional & Security Verification Scope | PNG Evidence |
|---|---|---|
| `C01` | Rules workspace `/app/rules` loads; role-free RBAC (`mod` read+preview only `403` on draft/publish, `member` `403`, unjoined `applicant` `404`, foreign `proj-beta` `404`), lists rules (`CR-09.rule.list.v1`) | `01_rules_workspace.png` (`390x844`) |
| `C02` | `FC-UX-SIMPLE-EDIT` + `FC-MOD-RULE`: Edit/create rule in Simple Editor and save `DRAFT` via `CR-09.rule.draft.save.v1`; verify CAS `409` & invalid regex rejection `400` | `02_simple_rule_editor.png` (`390x844`) |
| `C03` | `FC-UX-ADVANCED-EDIT`: Switch `SIMPLE -> ADVANCED`, author nested logical `all`/`regex` AST (`http://` + `isNewcomer`), toggle `ADVANCED -> SIMPLE -> ADVANCED` without losing complex predicate (`simple-complex-preserved-banner`), save `DRAFT` | `03_advanced_lossless_roundtrip.png` (`390x844`) |
| `C04` | `FC-MOD-PREVIEW`: Run dry-run `CR-09.rule.preview.v1` on sample events (`MATCH`, `NO_MATCH`, empty -> `NOT_EVALUATED`) verifying `durable_quota_used=0` & `effects_emitted_count=0` | `04_preview_dry_run.png` (`390x844`) |
| `C05` | `FC-MOD-PUBLISH`: Missing Step-Up rejected `403`, Step-Up replay rejected `409`, valid Step-Up `CR-09.rule.publish.v1` creates immutable `v2 PUBLISHED` (and `v3 DRAFT -> v4 PUBLISHED`) | `05_published_stepup.png` (`390x844`) |
| `C06` | `FC-MOD-ROLLBACK`: Step-Up `CR-09.rule.rollback.v1` to `v2` appends monotonic `v5 PUBLISHED` (`rolled_back_from_version=2`) preserving full history; Step-Up `CR-09.rule.disable.v1` disables `rule-alpha-spam-disable` | `06_rollback_and_disable.png` (`390x844`) |
| `C07` | Real `SIGTERM` Core restart + PostgreSQL durability: `v5` rollback, `DISABLED` rule, preserved complex AST, `audit_log`, and `0` preview side-effects survive restart | `07_post_restart_history.png` (`390x844`) |
| `C08` | Mobile `320x640` viewport zero horizontal overflow (`scrollWidth <= 320`) & `>= 44px` touch targets | `08_mobile_320px.png` (`320x640`) |
| `C09` | Desktop `1280x800` layout, keyboard `Tab` focus & offline limited banner recovery | `09_desktop_rules.png` (`1280x800`) |
| `C10` | Full English locale (`0` Cyrillic / `0` raw keys in view & header), clean console/assets, `DEV34_RULES_MATRIX_JSON` verified | `10_english_rules.png` (`390x844`) |
