# DEV-29 Stream 10 — CI Functional Runner & Confirming Archival Report (`dev29-functional-04`)

## 1. Confirming CI Run Provenance & Boundary Status

- **Stream:** `s10` (CI Runner, Visual Evidence & Delivery Integrity)
- **Branch:** `s10-dev29`
- **Confirming CI Run Label:** `dev29-functional-04`
- **GitHub Actions Run:** `47801451914` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/47801451914`)
- **Job ID:** `146568300679`
- **Workflow Control Ref (`--ref main`):** `c77318d9363f99cfdfb9e25bf8cab41a91197348` (`0` diff on `.github/workflows/functional-test-ci.yml` and `scripts/ci/run_functional_ci.py`)
- **Verified Tested Source Commit:** `7a81686c884f85c48ed4ec8833861a3efdcb7551`
- **Verified Tested Source Tree:** `193d26d52954fd1fb3fac0cedbc954f21321480d`
- **Runner:** `docs/development/DEV-29/run_functional.py`
- **Schemas:**
  - `docs/development/DEV-10/migrations/001_isolated_identity_session.sql`
  - `docs/development/DEV-11/migrations/001_isolated_mfa.sql`
- **Status:** `RUNNER_PASSED` / `FUNCTIONAL_SCENARIOS_PASSED` (`10/10` criteria `PASS`, `18/18` distinct PNGs verified, `preflight_ok=true`, `cleanup_ok=true`, `runner_exit=0`, `build_exit=0`, `test_exit=0`, `finished in 19.42s`)
- **Truthful Governance & Boundary Flags:**
  - `GUI_NOT_RUN`: `false` (real headless Chromium CDP `Chrome/158.0.8127.88` executed against `--release genezis-core` + isolated TLS `verify-full` PostgreSQL `16.8-alpine` across `SIGTERM` restart)
  - `TELEGRAM_LIVE_GUI_NOT_RUN`: `true` (vendored `telegram-web-app.js` + synthetic fixtures only; zero live Telegram Bot API calls)
  - `audit_2`: `NOT_REQUIRED_FOR_FUNCTIONAL_TEST`
  - `production_ready`: `false`
  - `achieved_level`: `NONE`
  - Preserved deferred items without PASS: `F14-01`, `F14-02`, `F17-02` (`DEFERRED_TO_LATER_FUNCTIONAL_TEST`), `F17-01` (`DEFERRED_TO_STANDARD`)

---

## 2. GitHub Actions Artifacts & Confirmed Toolchain (Run `47801451914`)

### Official Artifacts

| Artifact | Artifact ID | Name | Zip Size (bytes) | Artifact Digest | URL |
|---|---|---|---|---|---|
| Functional bundle | `16051581720` | `genezis-ci-functional-dev29-functional-04-47801451914-1` | `4588` | `sha256:0d0ee1fbfc5819ada9b1122f305bd50a2b46774fcd797a35dc74185172d22f6c` | `https://github.com/Burn2288/Genezis-Platform/actions/runs/47801451914/artifacts/16051581720` |
| Screenshots bundle | `16051491895` | `genezis-ci-screenshots-dev29-functional-04-47801451914-1` | `1262672` | `sha256:40ba61816131089fbd4fc3152676e7bb1a9f8b7b9c339e739f6fab035e6ff7a4` | `https://github.com/Burn2288/Genezis-Platform/actions/runs/47801451914/artifacts/16051491895` |

### Confirmed CI Toolchain

| Tool | Exact Recorded Version |
|---|---|
| `rustc` | `rustc 1.85.0 (4d91de4e4 2025-02-17)` |
| `cargo` | `cargo 1.85.0 (d73d2caf9 2024-12-31)` |
| `python3` | `Python 3.12.16` |
| `node` | `v22.14.0` (SHA-256 verified pinned tarball) |
| `chrome` | `Chrome/158.0.8127.88` (real headless Chromium CDP) |
| `openssl` | `OpenSSL 3.0.13 30 Jan 2024` |
| `docker` | `Docker version 28.0.4, build b8034c0` (server `28.0.4`) |

---

## 3. Verified `DEV29_ENTRY_MATRIX_JSON` Summary (Run `47801451914`)

Verbatim JSON emitted in `docs/development/DEV-29/ci/dev29-functional-04/functional.stdout.txt` and validated leak-free (`0` PII/secrets):

```json
{"features":{"FC-ENTRY-STRICT":"PASS","FC-ENTRY-FLEXIBLE":"PASS","FC-ENTRY-GUARD":"PASS","FC-ENTRY-FALLBACK":"PASS","FC-ENTRY-REMINDER":"PASS"},"restart_persisted":true,"steps_count":10,"matrix":{"c01_policy_stepup_cas_basic_reject":true,"c02_strict_join_request_frozen_snapshot":true,"c03_flexible_restriction_manual_sanction_preserved":true,"c04_guard_capable_vs_assigned_expiry_rights_lost":true,"c05_fallback_recovery_channel_discussion_separated":true,"c06_reminder_rolling_24h_unknown_gate_dm_fallback":true,"c07_operations_cancel_reconcile_three_axis":true,"c08_pg_restart_durability_authority_isolation":true,"c09_responsive_320_1280_en_a11y_offline":true,"c10_all_18_distinct_clean_pngs":true}}
```

---

## 4. Integrity Verification Checklist (`dev29-functional-04`)

| Check | Expected | Observed | Status |
|---|---|---|---|
| `CI_RUN_MANIFEST.json:status` | `RUNNER_PASSED` | `RUNNER_PASSED` | PASS |
| `CI_RUN_MANIFEST.json:verified_commit` | `7a81686c884f85c48ed4ec8833861a3efdcb7551` | `7a81686c884f85c48ed4ec8833861a3efdcb7551` | PASS |
| `CI_RUN_MANIFEST.json:verified_tree` | `193d26d52954fd1fb3fac0cedbc954f21321480d` | `193d26d52954fd1fb3fac0cedbc954f21321480d` | PASS |
| `CI_RUN_MANIFEST.json:preflight_ok` / `cleanup_ok` / `runner_exit` | `true` / `true` / `0` | `true` / `true` / `0` | PASS |
| `RESULT_SUMMARY.json:status` / `build_exit` / `test_exit` / `GUI_NOT_RUN` | `FUNCTIONAL_SCENARIOS_PASSED` / `0` / `0` / `false` | `FUNCTIONAL_SCENARIOS_PASSED` / `0` / `0` / `false` | PASS |
| `RESULT_SUMMARY.json:criteria["1".."10"]` | All `PASS` | `10/10 PASS` | PASS |
| `functional.stdout.txt` markers | `DEV29_CRITERION_01..10=PASS`, `DEV29_ENTRY_MATRIX_JSON`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`, `18` `DEV29_SCREENSHOT` lines | All present (`1 passed; 0 failed; 0 ignored; 19.42s`) | PASS |
| 3-way SHA-256 parity (all 21 archived files) | `CI_RUN_MANIFEST` == CI download == archived repo file | `21/21` exact byte-for-byte match | PASS |
| 18 PNG integrity & distinctness | Valid magic/IHDR/IDAT/IEND/CRC-32, `0` `tEXt`/`zTXt`/`iTXt`, `<= 2 MiB`/file, `<= 20 MiB` total, `18/18` distinct hashes | `18/18` PASS (`1,294,577` B total, `18/18` unique SHA-256s, `0` text chunks) | PASS |
| Secret & PII leak scan | `0` tokens, DSNs, cookies, keys, emails | `0` matches across all archived files | PASS |

---

## 5. Exact Checksums of All 21 Verbatim Archived Files (`docs/development/DEV-29/ci/dev29-functional-04/`)

### Functional Files

| File | Bytes | SHA-256 (Downloaded Artifact == Archived Repo File) |
|---|---:|---|
| `CI_RUN_MANIFEST.json` | `6304` | `bfcc0a54d12d2504d32e377f0cb0fb0380102f17f69f8033aa8cb2ee5ce2d197` |
| `RESULT_SUMMARY.json` | `536` | `d77e13222d3f752ff2fca7a1d4393c5fe234c0fe401f13f458f023b5a8154d28` |
| `functional.stdout.txt` | `3991` | `360fe8bd8be639d11a3aa42b9c34b61b4b2d88641b4f113d18b8114b6e63940e` |

### Original Chromium PNG Screenshots (`screenshots/`, `18/18` Distinct Hashes, `1,294,577` Bytes Total)

| # | Filename | Dimensions | Bytes | SHA-256 (Manifest == Artifact == Repo == Stdout) |
|---|---|---|---:|---|
| 1 | `01_entry_policy_strict_mobile.png` | `390x844` | `72745` | `a6fe22e2cdefda9f280b1a41872df927c9ba2cbe56225e996970e17e0d7d20ae` |
| 2 | `02_strict_policy_unsupported_error.png` | `390x844` | `72727` | `6c60bde87a91b30ef1a46445fe492848120d360b1e4f5133988d23392a37aeb7` |
| 3 | `03_strict_join_request_query.png` | `390x844` | `66344` | `d6c477a464ff59e75c062ec833d45b2608fd196afaf5310d2971073d074c2d7f` |
| 4 | `04_flexible_policy_onboarding_restriction.png` | `390x844` | `62267` | `ad8aefb9f6c7dcf6ab02584bd6a3181d25bc6a3017c3fdc716b3cf18f56aa985` |
| 5 | `05_flexible_complete_preserves_manual_sanction.png` | `390x844` | `62316` | `e60a9aba5dfc57558023c02de6f0b23e5d0c10620b2a3b99fcf62bb77bfdb893` |
| 6 | `06_basic_group_restriction_rejected.png` | `390x844` | `65182` | `088b0a79e3d051cdbea171ac925031dfc1953d65c175adf258e360975fde8d5b` |
| 7 | `07_guard_capability_vs_assignment.png` | `390x844` | `61357` | `1ca74e58feeda87eefcb56220ea2381eff0e757fcff66366b2a50148f35db9e5` |
| 8 | `08_guard_query_expired_form_preserved.png` | `390x844` | `68990` | `cd09210c9c961747d6b81c7612c617afe067e00e1081dcb24c7dda466c852838` |
| 9 | `09_guard_rights_lost_degraded.png` | `390x844` | `73949` | `9a66982056086b2d5b7038db05e3316dae29a2c784768335e65928c3b80f9f5f` |
| 10 | `10_fallback_bypass_reenter_action.png` | `390x844` | `78573` | `f2f28657c1f9a6310cee7b30a5541e3d477b6eed3ae5f028ba26960ecdb9dd12` |
| 11 | `11_entry_unavailable_support_only.png` | `390x844` | `79052` | `536731a64c54f49b494e9392a17a6d638060b39a0a3fc82aaa834d3ea7b9e5cd` |
| 12 | `12_channel_vs_discussion_separated.png` | `390x844` | `76777` | `35d413f3f185baad4d8f4414373a120f91a982fc8797bd540e8087547d89f53a` |
| 13 | `13_reminder_scheduled_and_suppressed_24h.png` | `390x844` | `78575` | `3eaf4c2d955280a07d060cbea7465c6ca763e1641cd09bb4d6fb29372519c026` |
| 14 | `14_reminder_unknown_gate_and_dm_fallback.png` | `390x844` | `78942` | `fa691709e2f6d607ff2de8f8d0eebfdaff69723025ae75e2c88a9bfd4d33acf8` |
| 15 | `15_operation_unknown_and_reconcile.png` | `390x844` | `76814` | `dac431bf29d6e586a80be1d1491a1c6eb7cf2ae0f3b03af8cf98e211e811796d` |
| 16 | `16_entry_control_mobile_320px.png` | `320x640` | `47025` | `57c1e912a0e278cc116768bed942b21059c31e024e169be22d5235921e9ddebe` |
| 17 | `17_entry_control_desktop_1280px.png` | `1280x800` | `103168` | `6dba39a3f4ece99b16739df35f7e80878029513a6f246dfda8fd1cbaa0321fa9` |
| 18 | `18_entry_control_english.png` | `390x844` | `69774` | `643957baa13e52eda7d9e6cb9d633966ebd89ffa2304fc9f2c8e76cfd5303d93` |

---

## 6. Wave 1–3 Runner Provenance (Preserved Untouched in Wave 4)

- `docs/development/DEV-29/run_functional.py` authored in Wave 1 (`1b99a3257bc0b154ade8600bd828e1966fda2c39`) and hardened with safe `TS\d+` compiler error tag extraction (`88040a8bf5faa10ec5326639cee18007748717da`), untouched in Wave 4 archival (`0` code/test delta).
