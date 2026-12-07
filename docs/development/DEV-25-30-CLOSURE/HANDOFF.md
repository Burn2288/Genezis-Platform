# GENEZIS-Platform — DEV-25–30 Integration Closure Handoff (`READY_FOR_DEV_25_30_MAIN_MERGE`)

## 1. Status & Governance Boundaries

- **Status:** `READY_FOR_DEV_25_30_MAIN_MERGE`
- **Target Integration Branch:** `integration/dev-25-30-functional-closure`
- **Active Level:** `FUNCTIONAL_TEST`
- **Audit 2:** `NOT_REQUIRED_FOR_FUNCTIONAL_TEST`
- **Production Ready:** `false`
- **Achieved Level:** `NONE`
- **GUI Not Run:** `false` (real headless Chromium CDP `Chrome/158.0.8127.88` executed against `--release genezis-core` + isolated TLS `verify-full` PostgreSQL `16.8-alpine` across a real `SIGTERM` Core restart)
- **Telegram Live GUI Not Run:** `true` (vendored `telegram-web-app.js` + synthetic fixtures only; zero live Telegram Bot API calls)
- **Preserved Deferred Items (without PASS):** `F14-01`, `F14-02`, `F17-01`, `F17-02`
- **Merge Gate Note:** `origin/main` (`c77318d9363f99cfdfb9e25bf8cab41a91197348`) is a verified ancestor of `Tested Source` `f5062a1286477a57665bd4cb7dbeb7356deaa786`, so `main -> final candidate` is cleanly **fast-forwardable**. Actual merge to `main` is **NOT performed** here and awaits independent audit and explicit owner directive. No `DEV-31` work has been started.

---

## 2. Program Progress Counters

| Counter | Value | Share |
|---|---:|---:|
| Accepted Roadmap Tasks | `30 / 36` | `83.33%` |
| Merged Roadmap Tasks | `24 / 36` | `66.67%` |
| DEV-25–30 Integration Cycle Ready | `6 / 6` | `100.00%` |

---

## 3. Tested Source, Confirming CI Run & Artifacts

- **Tested Source Commit:** `f5062a1286477a57665bd4cb7dbeb7356deaa786`
- **Tested Source Tree:** `ed68116443f8bba3b1714a5b56d9a0db4cfd45cf`
- **Confirming CI Run:** `dev25-30-integration-03` — Run `47832542760`, Job `146674900698` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/47832542760`, `conclusion=success`, `finished in 32.74s`)
- **Workflow Control Ref (`--ref main`):** `c77318d9363f99cfdfb9e25bf8cab41a91197348`
- **Runner:** `docs/development/DEV-25-30-CLOSURE/run_integration.py` (unmodified in archival)
- **Toolchain Verified in CI:** `rustc 1.85.0 (4d91de4e4 2025-02-17)`, `cargo 1.85.0 (d73d2caf9 2024-12-31)`, `Python 3.12.16`, `node v22.14.0`, `Chrome/158.0.8127.88`, `OpenSSL 3.0.13`, `Docker 28.0.4`

### Official GitHub Actions Artifacts (Run `47832542760`)

| Artifact | Artifact ID | Name | Zip Size (bytes) | Artifact Digest |
|---|---|---|---|---|
| Functional bundle | `16066755265` | `genezis-ci-functional-dev25-30-integration-03-47832542760-1` | `3346` | `sha256:76ecb9505dea6427604f97ac94c6f5095770574f29207cb8bfdc172f64d4c9d4` |
| Screenshots bundle | `16066292953` | `genezis-ci-screenshots-dev25-30-integration-03-47832542760-1` | `726469` | `sha256:6f41eda0e9a3f8a6a31ef868bcede609dccc8967b6624014921a8122d23bea55` |

### Verbatim `INT25_30_MATRIX_JSON`

```json
{"scenarios_passed":10,"restart_persisted":true,"closure_ready":true,"dev_range":"DEV-25..DEV-30","scenarios":{"c01_launch_csp_spa_vendor":true,"c02_auth_session_roles_i18n":true,"c03_projects_team_custody_binding_bot_token_reject":true,"c04_forms_onboarding_submit":true,"c05_attribution_analytics_rbac":true,"c06_entry_policy_strict_flexible_basic_reject":true,"c07_guard_expiry_flexible_sanction_reminder_op":true,"c08_decision_queue_live_enqueue_three_axis":true,"c09_approve_cas_decline_override_applicant_status":true,"c10_post_restart_durability_desktop_tab_offline":true}}
```

---

## 4. Fast-Forward Ancestry, Frozen `docs/d2/v2` & Protected Path Invariance

- **Fast-Forward Check:** `git merge-base --is-ancestor c77318d9363f99cfdfb9e25bf8cab41a91197348 f5062a1286477a57665bd4cb7dbeb7356deaa786` = `0` (`True`).
- **Frozen `docs/d2/v2` Tree:** `edc8f929ceea476e7a3a269e6417b69d10247f5f` — byte-for-byte identical to `origin/main:docs/d2/v2`.
- **Protected Paths Diff vs `origin/main` (`c77318d9`):** `0` diffs across `docs/d2/v2/**`, `.github/**`, `scripts/ci/**`, `Cargo.toml`, `Cargo.lock`, `vendor/**`, `crates/secret_resolver/**`.

### Verified Ancestor Chain (`DEV-25`..`DEV-30` & `main`)

| Ref / Delivery | Commit SHA | Ancestor of `f5062a12` |
|---|---|---|
| `origin/main` | `c77318d9363f99cfdfb9e25bf8cab41a91197348` | `PASS` (`rc=0`) |
| `DEV-25` Accepted Delivery | `f85a3bd5da1c3a73063166e76056558ee930d1c0` | `PASS` (`rc=0`) |
| `DEV-26` Accepted Delivery | `b591ead942b71975e5ad754cad85b52cdeb822f3` | `PASS` (`rc=0`) |
| `DEV-27` Accepted Delivery | `185f05f8203b2475bfd767fdeb16ead39491028f` | `PASS` (`rc=0`) |
| `DEV-28` Accepted Delivery | `be0b41ad0e5d97e67dee2089b2689781110cf0b8` | `PASS` (`rc=0`) |
| `DEV-29` Accepted Delivery | `fa98139d94c41fc047fe1fdaf97470e10359a3a9` | `PASS` (`rc=0`) |
| `DEV-30` Accepted Delivery | `35e924c74496841f703d63d724e1712c4ba7e420` | `PASS` (`rc=0`) |

---

## 5. Six Verbatim Independent Audit Reports Included (`git hash-object` Verified)

| Task | Blob SHA-1 | Bytes | SHA-256 | Repository Path |
|---|---|---:|---|---|
| `DEV-25` | `7c7153bdf0cef558d12df6c7e6e306d5a8914d71` | `3282` | `53a707eb65adf6d56c0847649adde797ef57d5f5c97723320a12298054f6725f` | `docs/auditor/DEV-25-FUNCTIONAL-TEST-2026-12-06/AUDIT_REPORT.md` |
| `DEV-26` | `e313226e0f7a8eb8609d43656ae87a381c9b4a8b` | `3479` | `5ba22d6c75e63538b07190bc8e46110cad8b0afb1c52e65d03dbdd8b7c71c8e0` | `docs/auditor/DEV-26-FUNCTIONAL-TEST-2026-12-06/AUDIT_REPORT.md` |
| `DEV-27` | `0146998cf8f41182dd09c11e5e4e7bc90d90af50` | `3826` | `82195f3736e63d2407f0a0e92918e2ac070826557f8c9e1f6761f80961b6c504` | `docs/auditor/DEV-27-FUNCTIONAL-TEST-2026-12-07/AUDIT_REPORT.md` |
| `DEV-28` | `678867fa14e61bad7c2907799f1cd4f857114a02` | `3940` | `bd1fea5ed8fc57a41fde48b6cb8da392148b43a381cda6932948d1edfc6f2185` | `docs/auditor/DEV-28-FUNCTIONAL-TEST-2026-12-07/AUDIT_REPORT.md` |
| `DEV-29` | `69c6b1f58a1fe34c5bfc443041928b5e4306d571` | `2818` | `ed92e1bfaf1a48c893e7aceaf131f89c66eb42e3b169731f6176312fe2bc8e51` | `docs/auditor/DEV-29-FUNCTIONAL-TEST-2026-12-07/AUDIT_REPORT.md` |
| `DEV-30` | `d0daed12845986f998df8cd823ee63051738d984` | `2322` | `a4c4c0415122b4d445a80a673dd841beaf2a1fdf3a8c48b2600e90e699ee5a9f` | `docs/auditor/DEV-30-FUNCTIONAL-TEST-2026-12-07/AUDIT_REPORT.md` |

---

## 6. Changed Files Summary

- **Since `origin/main` (`c77318d9..f5062a12`):** `421` files across the cumulative DEV-25–30 functional stack plus closure test harness & audit reports (`0` protected path diffs).
- **Since Accepted DEV-30 Delivery (`35e924c7..f5062a12`, `12` files before archival):**
  - `apps/mini-app/e2e/dev25_30_integration_browser.mjs`
  - `crates/runtime/tests/dev25_30_integration.rs`
  - `docs/auditor/DEV-25-FUNCTIONAL-TEST-2026-12-06/AUDIT_REPORT.md`
  - `docs/auditor/DEV-26-FUNCTIONAL-TEST-2026-12-06/AUDIT_REPORT.md`
  - `docs/auditor/DEV-27-FUNCTIONAL-TEST-2026-12-07/AUDIT_REPORT.md`
  - `docs/auditor/DEV-28-FUNCTIONAL-TEST-2026-12-07/AUDIT_REPORT.md`
  - `docs/auditor/DEV-29-FUNCTIONAL-TEST-2026-12-07/AUDIT_REPORT.md`
  - `docs/auditor/DEV-30-FUNCTIONAL-TEST-2026-12-07/AUDIT_REPORT.md`
  - `docs/development/DEV-25-30-CLOSURE/CLOSURE_PLAN.md`
  - `docs/development/DEV-25-30-CLOSURE/run_integration.py`
  - `docs/development/DEV-25-30-CLOSURE/stream-9/REPORT.md`
  - `docs/development/DEV-25-30-CLOSURE/stream-10/REPORT.md`
- **Archival & Handoff Addition (`f5062a12..HEAD`, `16` files, zero code/test/runner delta):**
  - `docs/development/DEV-25-30-CLOSURE/ci/dev25-30-integration-03/{CI_RUN_MANIFEST.json, RESULT_SUMMARY.json, functional.stdout.txt}`
  - `docs/development/DEV-25-30-CLOSURE/ci/dev25-30-integration-03/screenshots/01_entry_roles.png` .. `10_desktop_overview.png`
  - `docs/development/DEV-25-30-CLOSURE/HANDOFF.md`, `RESULT.json`, `stream-10/REPORT.md`

---

## 7. Verbatim Archived CI Evidence & 10-PNG SHA-256 Table (`docs/development/DEV-25-30-CLOSURE/ci/dev25-30-integration-03/`)

### Functional Evidence Files (`1:1` Parity Verified, `0` CR, `0` Leaks)

| File | Bytes | SHA-256 |
|---|---:|---|
| `CI_RUN_MANIFEST.json` | `3866` | `d4556e7b2903eb388e26879b5025aab9c812923fe3b3422f6f29920bed498c61` |
| `RESULT_SUMMARY.json` | `536` | `6dede8331a43bb5f934653c6043c8ba27659118e036c2d0e749d368efff217ee` |
| `functional.stdout.txt` | `2567` | `427c5a560291f9428dd44240f33e12da3ff174e64b77513aacc96b769b8033f4` |

### 10 Original Chromium PNG Screenshots (`747,025` Bytes Total, `10/10` Distinct SHA-256s, `0` Disallowed Text Chunks)

| # | Filename | Dimensions | Bytes | SHA-256 (Manifest == Artifact == Repo == Stdout) |
|---|---|---|---:|---|
| 1 | `01_entry_roles.png` | `390x844` | `66599` | `791f009549a90d869ba85cd26f75d84c6241f9f6a35d02597d96113653652fde` |
| 2 | `02_projects_team_bots.png` | `390x844` | `66874` | `3161d305ce17a4502f6ed46c91f222509c189ee60f446cbebd8fe1f600222e02` |
| 3 | `03_forms_onboarding.png` | `390x844` | `74188` | `73a877ce77d5c3cabaf6eb79a9965f8d0b0e6fb2392e8a225a120a4bea606782` |
| 4 | `04_attribution_analytics.png` | `390x844` | `68434` | `8ac0f0b45752e0919ee5235dea3a7133e3adcb66b46f0e8d013872b059ddfd43` |
| 5 | `05_entry_policies.png` | `390x844` | `72287` | `b9ba1376f0a07462dff75c69e84ef91a45bd6afb2876dddd14726e285c619310` |
| 6 | `06_guard_fallback.png` | `390x844` | `67627` | `b3ad1efd3d325619788aee487f074248c4dc8a678737d645e26e4f3daa8374c0` |
| 7 | `07_decision_queue.png` | `390x844` | `67344` | `46c2972da2439867660dfb75dbc6dc67afc230032e8e1254a685064e3850cfe7` |
| 8 | `08_override_applicant_status.png` | `390x844` | `72772` | `b40686623d2fdd525ea97a7c927c829bc8743d036eb6cd13a45cd1676dbb65d0` |
| 9 | `09_post_restart_persistence.png` | `390x844` | `72737` | `90a372f06e1f75e0c23d51e1c863c74cf4bc5a30482f2602fe290b006f8500fe` |
| 10 | `10_desktop_overview.png` | `1280x800` | `118163` | `48abda9de959973741a08ca3c7fc5718c35b26ae401f3c7a283745b3f7b0abb4` |
