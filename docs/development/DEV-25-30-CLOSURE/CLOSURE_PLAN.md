# GENEZIS-Platform — DEV-25–30 Integration Closure Plan

- **Branch:** `integration/dev-25-30-functional-closure`
- **Base Candidate:** `35e924c74496841f703d63d724e1712c4ba7e420` (Accepted Delivery DEV-30, tree `d825b213896fa02f77439783953fe851315d4c30`)
- **Current `origin/main` (unchanged):** `c77318d9363f99cfdfb9e25bf8cab41a91197348`
- **Frozen `docs/d2/v2` Tree (matches `origin/main`):** `edc8f929ceea476e7a3a269e6417b69d10247f5f`
- **Level:** `FUNCTIONAL_TEST` (no `STANDARD` / `HIGH_PRODUCTION` escalation, no merge to `main`, no DEV-31 start)
- **Active Swarm Streams:** `ROOT` (integration), `S9` (combined functional integration verification), `S10` (CI, evidence & final handoff); `S1–S8` stay `waiting`/IDLE unless an actual cross-DEV integration defect is found.

## 1. Accepted Delivery Ancestry (`DEV-25..DEV-30` & `main`)

| Item | Commit SHA | Ancestor of `35e924c74496841f703d63d724e1712c4ba7e420` |
| --- | --- | --- |
| `main` | `c77318d9363f99cfdfb9e25bf8cab41a91197348` | Verified `True` |
| `DEV-25` | `f85a3bd5da1c3a73063166e76056558ee930d1c0` | Verified `True` |
| `DEV-26` | `b591ead942b71975e5ad754cad85b52cdeb822f3` | Verified `True` |
| `DEV-27` | `185f05f8203b2475bfd767fdeb16ead39491028f` | Verified `True` |
| `DEV-28` | `be0b41ad0e5d97e67dee2089b2689781110cf0b8` | Verified `True` |
| `DEV-29` | `fa98139d94c41fc047fe1fdaf97470e10359a3a9` | Verified `True` |
| `DEV-30` | `35e924c74496841f703d63d724e1712c4ba7e420` | Verified `True` (`HEAD`) |

## 2. Verbatim Audit Reports Included (No Audit Branch Cherry-Picks)

| Task | Audit Commit | Blob SHA-1 | Bytes | SHA-256 | Repository Path |
| --- | --- | --- | ---: | --- | --- |
| `DEV-25` | `8f846657925d1513523f49dfc07c3194b14d5658` | `7c7153bdf0cef558d12df6c7e6e306d5a8914d71` | 3282 | `53a707eb65adf6d56c0847649adde797ef57d5f5c97723320a12298054f6725f` | `docs/auditor/DEV-25-FUNCTIONAL-TEST-2026-12-06/AUDIT_REPORT.md` |
| `DEV-26` | `9fc63e3738be0e3b131a1d8e30a1315217c29cc6` | `e313226e0f7a8eb8609d43656ae87a381c9b4a8b` | 3479 | `5ba22d6c75e63538b07190bc8e46110cad8b0afb1c52e65d03dbdd8b7c71c8e0` | `docs/auditor/DEV-26-FUNCTIONAL-TEST-2026-12-06/AUDIT_REPORT.md` |
| `DEV-27` | `be8f66b598af4c4da8a6ef20c84962144426077a` | `0146998cf8f41182dd09c11e5e4e7bc90d90af50` | 3826 | `82195f3736e63d2407f0a0e92918e2ac070826557f8c9e1f6761f80961b6c504` | `docs/auditor/DEV-27-FUNCTIONAL-TEST-2026-12-07/AUDIT_REPORT.md` |
| `DEV-28` | `f7118499bcc424db5e9e709ae5da93fd2a2a1944` | `678867fa14e61bad7c2907799f1cd4f857114a02` | 3940 | `bd1fea5ed8fc57a41fde48b6cb8da392148b43a381cda6932948d1edfc6f2185` | `docs/auditor/DEV-28-FUNCTIONAL-TEST-2026-12-07/AUDIT_REPORT.md` |
| `DEV-29` | `891646f4769d10b2e806b7f05137e736a94075d2` | `69c6b1f58a1fe34c5bfc443041928b5e4306d571` | 2818 | `ed92e1bfaf1a48c893e7aceaf131f89c66eb42e3b169731f6176312fe2bc8e51` | `docs/auditor/DEV-29-FUNCTIONAL-TEST-2026-12-07/AUDIT_REPORT.md` |
| `DEV-30` | `099398a58b1b3f4c990f64cb5938baddd978fa0a` | `d0daed12845986f998df8cd823ee63051738d984` | 2322 | `a4c4c0415122b4d445a80a673dd841beaf2a1fdf3a8c48b2600e90e699ee5a9f` | `docs/auditor/DEV-30-FUNCTIONAL-TEST-2026-12-07/AUDIT_REPORT.md` |

## 3. Ownership & Combined Verification Scope

- **`ROOT`:** Branch setup, ancestry + audit report inclusion, integration, status reporting.
- **`S9`:**
  - `crates/runtime/tests/dev25_30_integration.rs`
  - `apps/mini-app/e2e/dev25_30_integration_browser.mjs`
  - `docs/development/DEV-25-30-CLOSURE/stream-9/REPORT.md`
- **`S10`:**
  - `docs/development/DEV-25-30-CLOSURE/run_integration.py`
  - `docs/development/DEV-25-30-CLOSURE/ci/**`
  - `docs/development/DEV-25-30-CLOSURE/HANDOFF.md`
  - `docs/development/DEV-25-30-CLOSURE/RESULT.json`
  - `docs/development/DEV-25-30-CLOSURE/stream-10/REPORT.md`

### Combined 10 Closure Scenarios (`INT25_30_CRITERION_01..10=PASS`)

1. Core & Mini App startup, CSP, SPA routes, vendored `telegram-web-app.js` (`01_entry_roles.png`).
2. Auth session lifecycle (`CR-02.session.{establish,read,refresh,revoke}.v1`) + role switching (`owner`/`admin`/`moderator`/`member`/`applicant`/`owner_with_diag`) + RU/EN toggle.
3. Projects, team invites/assignments, resources & encrypted bot custody lifecycle (`/app/setup`, `/app/team`, `02_projects_team_bots.png`).
4. Published community forms, draft/publish & applicant onboarding submit on `comm-alpha` (`/app/forms`, `/app/community`, `03_forms_onboarding.png`).
5. Traffic attribution & analytics (`/app/analytics`, first/last/repeat touches + privacy suppression + applicant 403, `04_attribution_analytics.png`).
6. `STRICT` / `FLEXIBLE` entry policies on `res-alpha-1` (`/app/entry-control` + basic group fail-closed `409 STRICT_ENTRY_UNSUPPORTED`, `05_entry_policies.png`).
7. Join-request Guard, FLEXIBLE fallback restriction & reminder lifecycle, `CR-10.operation.read.v1`, manual-sanction preservation (`06_guard_fallback.png`).
8. Decision Queue `/app/queue` auto-enqueue from Scenario #4 + filtering + 3-axis Request Detail (`07_decision_queue.png`).
9. Approve, Decline + CAS `409 VERSION_CONFLICT`, Owner Override + immutable history, and Applicant live status on `comm-alpha` with independent Telegram observation (`08_override_applicant_status.png`).
10. Real `SIGTERM` Core restart -> isolated TLS PG persistence across `management_ops`/`onboarding`/`entry`/`access_queue` on fresh port (`09_post_restart_persistence.png`, `10_desktop_overview.png`, `INT25_30_MATRIX_JSON`).
