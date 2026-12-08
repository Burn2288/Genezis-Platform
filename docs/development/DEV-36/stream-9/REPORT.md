# DEV-36 Stream 9 Report — Combined Functional Harness & Headless Chromium CDP E2E Suite

- **Stream:** `s9` (QA / Functional & Chromium E2E)
- **Wave:** Wave 3B
- **Base Commit:** `6453a7482ec61747a32a3a5641584394c02f031d` (`s9-dev36`)
- **Level:** `FUNCTIONAL_TEST` (`audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`)

## Exclusive Files Delivered

1. `crates/runtime/tests/dev36_functional.rs`
2. `apps/mini-app/e2e/dev36_browser.mjs`
3. `docs/development/DEV-36/stream-9/REPORT.md`

Zero files outside exclusive S9 ownership were modified.

## Functional Architecture & Runner Contract Alignment

- **Rust Harness (`crates/runtime/tests/dev36_functional.rs`):**
  - Entrypoint `#[test] #[ignore] fn dev36_portal_functional_test()` running on a 64 MiB stack worker thread (`#![cfg(all(feature = "dev07-isolated-harness", target_os = "linux"))]`).
  - Supports both `DEV36_*` and `DEV36_TEST_*` environment variables passed by `docs/development/DEV-36/run_functional.py`.
  - Packages a signed `rel-dev36-v1` release bundle (`DEPLOYMENT_ID = "dep-dev36-functional"`, `DB_ENV_NAME = "DEV36_DB_DSN"`) with compiled `apps/mini-app/dist`, verifies fail-closed exit `78` (`EXIT_CONFIG`) on `web/index.html` tampering, installs onto blank TLS `verify-full` PostgreSQL (`dev36_core`), applies DEV-10/DEV-11 schemas, and exercises Core Instance #1 -> `SIGTERM` -> direct PG `dev11_mfa.state` (`payload::text`) `portal` durability verification -> Core Instance #2 on a distinct loopback port -> `SIGTERM`.
  - Validates `DEV36_CRITERION_01=PASS`..`DEV36_CRITERION_10=PASS`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`, single-line bounded `DEV36_PORTAL_MATRIX_JSON` (`<= 24576` bytes, all 24 features `"PASS"`, all 8 booleans `true`, `scenarios_count == 10`, `matrix.len() >= 10`), and 10 distinct screenshot SHA-256 hashes.
- **Headless Chromium CDP E2E (`apps/mini-app/e2e/dev36_browser.mjs`):**
  - Pure Node 22.14.0 ESM (zero npm dependencies), emitting granular `DEV36_BROWSER_FAIL: C<NN>_<TAG>:` diagnostics.
  - Uses real synthetic personas verified against `browser_session.rs` (`owner`, `owner_with_diag`, `moderator`, `member`, `applicant`, `foreign_owner`, `privacy_agent`) and real `browser_receipt_id` Step-Up handoff parsing.

## Coverage Matrix (C01–C10 & 24 Features)

| Criterion | Verified Scope | Features | Screenshot |
| --- | --- | --- | --- |
| `C01` | `/app/` delivery, CSP, SPA deep-links (`/app/{support,profile,plans}`), immutable vendored `telegram-web-app.js`, fail-closed RBAC (`applicant` `404/403`, `foreign_owner` `404`, `member` MY/hours allowed & QUEUE/OP/plan denied `403`, regular `owner` OP lane denied `403`), Support workspace | `FC-SUPPORT-HOURS`, `FC-SUPPORT-LIST` | `01_support_workspace.png` |
| `C02` | Full ticket lifecycle (`create` -> `list QUEUE` -> `assign` -> `PUBLIC` + `INTERNAL` replies -> team-only `INTERNAL` visibility isolation -> `escalate` -> empty close `400` -> `close` -> stale CAS `409` -> `reopen`) | `FC-SUPPORT-CREATE`, `FC-SUPPORT-LIST`, `FC-SUPPORT-ASSIGN`, `FC-SUPPORT-REPLY`, `FC-SUPPORT-ESCALATE`, `FC-SUPPORT-CLOSE`, `FC-SUPPORT-REOPEN` | `02_support_lifecycle.png` |
| `C03` | `APPEAL` validation (`400` without `restriction_id`), appeal submission on `restr-appeal-1`, `OVERTURN` review, strict measure isolation (`restr-sibling-2` remains `ACTIVE`) | `FC-SUPPORT-APPEAL` | `03_support_appeal.png` |
| `C04` | Redacted diagnostic link (`op-diag-alpha-1`), OP actor #1 (`privacy_agent`) case open + JIT request + `403 SELF_APPROVAL_FORBIDDEN`, independent OP actor #2 (`owner_with_diag`) approval + UI/API redacted read (`tenant_redacted=true`, `secrets_stripped=true`) + expired-JIT `403` + JIT revoke & case close + post-revoke `403` | `FC-DIAG-CASE-LINK`, `FC-OP-JIT` | `04_op_case_diagnostics.png` |
| `C05` | Voluntary profile `opt_in=false` `400`, UI create (`PRIVATE`, `published_fields=[]`), stale CAS `409`, update, `COMMUNITY` publish with field minimization, `PUBLIC` audience denied, withdraw (`withdraw != delete`), delete advancing `deleted_watermark` & `cache_ack_generation` while keeping operational UID active | `FC-PROFILE-CREATE`, `FC-PROFILE-READ`, `FC-PROFILE-UPDATE`, `FC-PROFILE-PUBLISH`, `FC-PROFILE-WITHDRAW`, `FC-PROFILE-DELETE` | `05_profile_privacy.png` |
| `C06` | Owner-blind `@Nova_Handle` availability check, UI claim (`gen #1`), duplicate claim `409`, UI release to `QUARANTINED`, naive reclaim `409`, missing Step-Up `403`, UI Step-Up reissue approval (`gen #2`), reclaim (`gen #2`), link token rotation, stale `gen #1` release `409` | `FC-HANDLE-AVAILABILITY`, `FC-HANDLE-CLAIM`, `FC-HANDLE-RELEASE`, `FC-HANDLE-REISSUE` | `06_handle_registry.png` |
| `C07` | `FREE` entitlements (`entitlement_grants_admin_rights=false`, `billing_payments_enabled=false`), quota overflow `403`, consume `2`, missing Step-Up `403`, Step-Up upgrade `FREE -> PRO` + proof replay `409/403`, consume `3` (`rules_used=5`), UI Step-Up downgrade `PRO -> FREE` preserving `rules_used=5` & `read`/`support`/`export`/`correction`, post-`SIGTERM` PG + Core #2 restart durability | `FC-PLAN-ENTITLEMENT`, `FC-PLAN-QUOTA`, `FC-PLAN-CHANGE` | `07_plans_entitlements.png` |
| `C08` | Exact `320x640` mobile viewport across `/app/support`, `/app/profile`, `/app/plans` with zero horizontal overflow and `>= 44px` touch targets | Mobile ergonomics | `08_mobile_320px.png` (`320px` exact) |
| `C09` | `1280x800` desktop layout across all 3 views, keyboard `Tab` focus traversal, offline network emulation -> `support-offline-banner` -> clean reconnect recovery | Desktop & offline | `09_desktop_portal.png` (`1280x800`) |
| `C10` | Pure English locale across `/app/support`, `/app/profile`, `/app/plans` + header (`0` Cyrillic, `0` raw i18n keys), clean runtime (`0` exceptions/console errors/failed assets/external origins), `0` secret leaks, 10 distinct PNGs, `DEV36_PORTAL_MATRIX_JSON`, `TELEGRAM_LIVE_GUI_NOT_RUN=true` | i18n, hygiene & matrix | `10_english_portal.png` |

## Local Verification & Non-Claims

- Host environment is Windows PowerShell 5.1 (no local Linux Rust/Node/Chromium/Docker); full static audit executed via `python -B`:
  - Exact 3-file scope, LF-only (`0` CR), `0` tabs, `0` sensitive patterns.
  - Rust 1.85.0 / edition 2024 static checks (`0` let-chains, `0` `let gen`, `0` ambient `Utc::now()`/`Local::now()`, `payload::text` PG query, balanced delimiters).
  - JS syntax/delimiter balance, `0` `factor_kind`, real `browser_receipt_id`, all contract IDs verified in `crates/runtime/src/**`, all `data-testid`s verified in `apps/mini-app/src/**/*.tsx`, all `C<NN>_<TAG>` step tags verified against `run_functional.py` regex.
  - `DEV36_PORTAL_MATRIX_JSON` validated directly through `docs/development/DEV-36/run_functional.py::validate_portal_matrix_line`.
- Live CI execution (`dev36-functional` on Linux runner) is required to establish `PASS` for runtime/PostgreSQL/Chromium evidence.
- `production_ready=false`, `achieved_level=NONE`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`, `FC-PLAN-PAYMENTS` remains `PROPOSED`.

## Targeted CI Fix #1 (`#650` — `dev36-functional-03` `C10` Hardening)

- **Base SHA:** `6528123ba0b8cfc3475b6230ae65d23c8d9abaf6` (`s9-dev36`)
- **Files Modified (exclusive S9 scope):**
  1. `apps/mini-app/e2e/dev36_browser.mjs`:
     - In `C09` offline recovery `finally` block, added `await sleep(350)` after disabling network offline emulation and before clearing `ownerPage.allowExpectedNetworkErrors = false` so asynchronous Chromium offline network console events settle while expected errors remain suppressed.
     - In `C10`, split `setStep` into granular diagnostic tags (`C10_TOGGLE_EN`, `C10_EN_SUPPORT`, `C10_EN_PROFILE`, `C10_EN_PLANS`, `C10_EN_FINAL`, `C10_PNG_10`, `C10_CLEAN_RUNTIME`, `C10_SECRET_LEAKS`, `C10_PNG_VERIFY`) and added explicit `waitSupportSettled()` + `await sleep(150)` settle pauses after each English view check.
  2. `docs/development/DEV-36/stream-9/REPORT.md`: appended this Targeted CI Fix #1 note.
- **Verification:** LF-only (`0` CR, `0` TAB), balanced JS delimiters, all step tags verified against `run_functional.py` `C\d{2}_[A-Z0-9_]{1,24}` regex, `0` changes outside exclusive S9 files.

## Targeted Micro-Diagnostic Edit (`#653` — `dev36-functional-05` `C10` Pinpointing)

- **Base SHA:** `c8549e4c2632e836cb7c9d2922a2268b6ef269e4` (`s9-dev36`)
- **Files Modified (exclusive S9 scope):**
  1. `apps/mini-app/e2e/dev36_browser.mjs`: split `assertPureEnglishView` into micro-step tags (`<prefix>_{BTN,LEN,CYR_HDR,CYR_VIEW,CYR_{PRIV,HNDL,PLAN,TCKT,OP,SHELL},RAWKEY,KEY_*}`) for `C10_SU`/`C10_PR`/`C10_PL`/`C10_SF`, and added `C10_PR_CLICK` + `C10_PR_SETTLE` DOM-state classifier (`C10_PR_ST_{LOAD,ERR,FORB,OFF,SUP,NOPRV,NOHND,OTH}`).
  2. `docs/development/DEV-36/stream-9/REPORT.md`: appended this micro-diagnostic note.
- **Verification:** LF-only (`0` CR, `0` TAB), balanced JS delimiters, every literal and expanded `setStep(...)` tag verified against `^C\d{2}_[A-Z0-9_]{1,24}$`, `0` changes outside exclusive S9 files.
