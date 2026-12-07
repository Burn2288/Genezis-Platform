# DEV-28 Stream 10 — CI Functional Runner & Confirming Archival Report (`dev28-functional-07`)

## 1. Confirming CI Run Provenance & Boundary Status

- **Stream:** `s10` (CI Runner, Visual Evidence & Delivery Integrity)
- **Branch:** `s10-dev28`
- **Confirming CI Run Label:** `dev28-functional-07`
- **GitHub Actions Run:** `47743551241` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/47743551241`)
- **Job ID:** `146380068565`
- **Workflow Control Ref (`--ref main`):** `c77318d9363f99cfdfb9e25bf8cab41a91197348` (`0` diff on `.github/workflows/functional-test-ci.yml` and `scripts/ci/run_functional_ci.py`)
- **Verified Tested Source Commit:** `553fdb962b91bca8667f027a3c6265a7eedf0a5b`
- **Verified Tested Source Tree:** `a954f142153d66a7f9c8d136577a3da00ec87e07`
- **Runner:** `docs/development/DEV-28/run_functional.py`
- **Schemas:**
  - `docs/development/DEV-10/migrations/001_isolated_identity_session.sql`
  - `docs/development/DEV-11/migrations/001_isolated_mfa.sql`
- **Status:** `RUNNER_PASSED` / `FUNCTIONAL_SCENARIOS_PASSED` (`10/10` criteria `PASS`, `18/18` distinct PNGs verified, `preflight_ok=true`, `cleanup_ok=true`, `runner_exit=0`, `build_exit=0`, `test_exit=0`, `finished in 31.67s`)
- **Truthful Governance & Boundary Flags:**
  - `GUI_NOT_RUN`: `false` (real headless Chromium CDP `Chrome/158.0.8127.88` executed against `--release genezis-core` + isolated TLS `verify-full` PostgreSQL `16.8-alpine` across `SIGTERM` restart)
  - `TELEGRAM_LIVE_GUI_NOT_RUN`: `true` (vendored `telegram-web-app.js` + synthetic fixtures only; zero live Telegram Bot API calls)
  - `audit_2`: `NOT_REQUIRED_FOR_FUNCTIONAL_TEST`
  - `production_ready`: `false`
  - `achieved_level`: `NONE`
  - Preserved deferred items without PASS: `F14-01`, `F14-02`, `F17-02` (`DEFERRED_TO_LATER_FUNCTIONAL_TEST`), `F17-01` (`DEFERRED_TO_STANDARD`)

---

## 2. GitHub Actions Artifacts & Confirmed Toolchain (Run `47743551241`)

### Artifacts

| Artifact | Artifact ID | Name | Zip Size (bytes) | Artifact Digest |
|---|---|---|---|---|
| Functional bundle | `16027555292` | `genezis-ci-functional-dev28-functional-07-47743551241-1` | `4330` | `sha256:bdd81b644198bb1c019d0b3a07a4c5de782a46b44506dc81a2b51e7244029403` |
| Screenshots bundle | `16026617841` | `genezis-ci-screenshots-dev28-functional-07-47743551241-1` | `1226956` | `sha256:0639b485744f5f2c27a1273d97bedde0b0b6b09ac2ada9bb0d54e0eca97add95` |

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

## 3. Verified `DEV28_METRICS_VECTOR_JSON` Payload (Run `47743551241`)

Verbatim JSON emitted in `docs/development/DEV-28/ci/dev28-functional-07/functional.stdout.txt` and validated leak-free (`0` PII/secrets):

```json
{"population":"FIRST_ADMISSION_ATTEMPT_COHORT","control_cohort":{"community_id":"comm-analytics","eligible_count":12,"answered_count":10,"observed_coverage":{"numerator":7,"denominator":10},"campaign_coverage":{"numerator":4,"denominator":10},"discrepancy_rate":{"numerator":1,"denominator":3,"excluded_non_comparable_count":7},"confirmed_reentry_rate":{"numerator":3,"denominator":15},"unmerged_form_versions":[1,2]},"dedup_5x_inserted_count":1,"post_correction_discrepancy":"2/3","post_delete_answered_count":9,"cursor_stale_http_status":409,"comm_small_suppressed":true,"comm_empty_eligible_count":0}
```

---

## 4. Integrity Verification Checklist (`dev28-functional-07`)

| Check | Expected | Observed | Status |
|---|---|---|---|
| `CI_RUN_MANIFEST.json:status` | `RUNNER_PASSED` | `RUNNER_PASSED` | PASS |
| `CI_RUN_MANIFEST.json:verified_commit` | `553fdb962b91bca8667f027a3c6265a7eedf0a5b` | `553fdb962b91bca8667f027a3c6265a7eedf0a5b` | PASS |
| `CI_RUN_MANIFEST.json:verified_tree` | `a954f142153d66a7f9c8d136577a3da00ec87e07` | `a954f142153d66a7f9c8d136577a3da00ec87e07` | PASS |
| `CI_RUN_MANIFEST.json:preflight_ok` / `cleanup_ok` / `runner_exit` | `true` / `true` / `0` | `true` / `true` / `0` | PASS |
| `RESULT_SUMMARY.json:status` / `build_exit` / `test_exit` / `GUI_NOT_RUN` | `FUNCTIONAL_SCENARIOS_PASSED` / `0` / `0` / `false` | `FUNCTIONAL_SCENARIOS_PASSED` / `0` / `0` / `false` | PASS |
| `RESULT_SUMMARY.json:criteria["1".."10"]` | All `PASS` | `10/10 PASS` | PASS |
| `functional.stdout.txt` markers | `DEV28_CRITERION_01..10=PASS`, `DEV28_METRICS_VECTOR_JSON`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`, `18` `DEV28_SCREENSHOT` lines | All present (`1 passed; 0 failed; 0 ignored; 31.67s`) | PASS |
| 3-way SHA-256 parity (all 21 archived files) | `CI_RUN_MANIFEST` == CI download == archived repo file | `21/21` exact byte-for-byte match | PASS |
| 18 PNG integrity & distinctness | Valid magic/IHDR/IDAT/IEND/CRC-32, `0` `tEXt`/`zTXt`/`iTXt`, `<= 2 MiB`/file, `<= 20 MiB` total, `18/18` distinct hashes | `18/18` PASS (`1,265,437` B total, `18/18` unique SHA-256s, `0` text chunks) | PASS |
| Secret & PII leak scan | `0` tokens, DSNs, cookies, keys, emails | `0` matches across all archived files | PASS |

---

## 5. Exact Checksums of All 21 Verbatim Archived Files (`docs/development/DEV-28/ci/dev28-functional-07/`)

### Functional Files

| File | Bytes | SHA-256 (Downloaded Artifact == Archived Repo File) |
|---|---:|---|
| `CI_RUN_MANIFEST.json` | `5904` | `389b445c5aca3c32e0c2e600f82bef6ebb395341fac57500eccf1e7d1079ecff` |
| `RESULT_SUMMARY.json` | `536` | `af438750cefd6980ac9c4090e4be626be680171d2f1087a013f44d4c965e0f37` |
| `functional.stdout.txt` | `3693` | `3f403010bb584da7f57aa8626f6557d360713df0cc3e7778460d172184f25abf` |

### Original Chromium PNG Screenshots (`screenshots/`, `18/18` Distinct Hashes, `1,265,437` Bytes Total)

| # | Filename | Dimensions | Bytes | SHA-256 (Manifest == Artifact == Repo == Stdout) |
|---|---|---|---:|---|
| 1 | `01_source_capture_mobile.png` | `390x844` | `67178` | `6341920aa05b91429d3d98c7116b3343df7700329b25dcb37b8275471cd88acc` |
| 2 | `02_observed_campaign_self_report.png` | `390x844` | `72400` | `fc62b4c076b1f4931562f992487b9d0b4ed6ae9f4c8329c11dc256f864575793` |
| 3 | `03_first_last_touch.png` | `390x844` | `64032` | `4057b53a984110004c1227c0c94e11af3b894a507aa7ee6c411a8aca822ec489` |
| 4 | `04_confirmed_reentry.png` | `390x844` | `76149` | `0c18911ac2fd9f01060e4fc7f2d899554c2dc814505ba4651de2e7c39c8fe40d` |
| 5 | `05_source_answer_read.png` | `390x844` | `68445` | `184fd249741c8a3f2b8f7b6da4f257347e8f10716d58cf6f1d55632eadfc9e20` |
| 6 | `06_source_correction_form.png` | `390x844` | `70430` | `1afa4256bddeddb41479fb4c14c63f83c23991d7100ab095c9a5cf5a1d0d0c38` |
| 7 | `07_source_correction_saved.png` | `390x844` | `75432` | `a6121a65065e4d9f2c8f83d85b13af6c8015b9768897e17abfff164a2d670957` |
| 8 | `08_source_delete_confirmation.png` | `390x844` | `72566` | `096bd5e9bc5b93d6d0beb4b34058cee33a6a6e22a960d6d869d0f22b4f31b915` |
| 9 | `09_source_deleted_status.png` | `390x844` | `63828` | `ace617f07a2235bef4b5a9f463c149e4b21ef8d7d9eefa2ec149a42e93b487ae` |
| 10 | `10_analytics_overview.png` | `390x844` | `63773` | `fc08ff164db4975a000f9bd7b1fc683045683026d6f5f4bb74ae734acc6e438c` |
| 11 | `11_analytics_source_groups.png` | `390x844` | `75551` | `1797a277128896966e4ea9116ca76ca0857306da42a3066a1df99754a8cb4fdb` |
| 12 | `12_analytics_coverage.png` | `390x844` | `56771` | `e89f43c7f615c2bbdf51fe4b0eee3755aaf477bcc46bf4e740ec02b208c1356f` |
| 13 | `13_analytics_period_filter.png` | `390x844` | `73336` | `56fce736a0e8458dcef1438a0f5b7fb5d3fd7d59fee9e76c6f138a8d909fc82b` |
| 14 | `14_analytics_suppressed.png` | `390x844` | `78025` | `b460dd833ea48b9be3306a41aac296cd383e85024202733009e32bb49a40ea82` |
| 15 | `15_analytics_empty.png` | `390x844` | `70312` | `d02278e50aabe4760475747812d48781867806df74413101f450daca19f13f61` |
| 16 | `16_mobile_320px.png` | `320x640` | `47784` | `5bfad71713b417a9f9d13fcee570fed260c609fcf165ffb5f8d115c493cce6fd` |
| 17 | `17_desktop_analytics.png` | `1280x800` | `109792` | `d15f04d62f8690a02be45d11f11da1430d8b405e2839df1d65481babc60c68ab` |
| 18 | `18_analytics_english.png` | `390x844` | `59633` | `047042d9e6ecdf355e4182ecef4adbeee3f9bc59a7a355af0d25c44fe1bdfb2f` |

---

## 6. Wave 1 Runner Preflight Summary (Preserved)

- `docs/development/DEV-28/run_functional.py` authored in Wave 1 (`5f67d8e50c5070002bbf683790fdbd9b44468ef4`) and untouched in Wave 4 archival:
  - Pinned Node `v22.14.0` (`SHA-256 69b09dba...`) + vendored `telegram-web-app.js` (`127770` B, `SHA-256 baa788a6...`, `0` `.map` files).
  - Locked Rust tests (`core_ops::`, `privacy::correction::`, `authority::`), DEV-25/26/27 compile smoke (`--no-run`), release `genezis-core`, isolated TLS `verify-full` PG `dev28_core`, `dev28_functional`, strict `DEV28_METRICS_VECTOR_JSON` & `18/18` distinct PNG validation, and `SUMMARY_ALLOWED_KEYS` parity with `scripts/ci/run_functional_ci.py` (`c77318d9`).

---

## 7. `B28-01` Confirming CI Archival (`dev28-functional-08`, Run `47778298620`)

- **Run Label:** `dev28-functional-08` (`B28-01` suppression-masking closure confirming run)
- **GitHub Actions Run:** `47778298620` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/47778298620`)
- **Job ID:** `146490812218`
- **Workflow Control Ref (`--ref main`):** `c77318d9363f99cfdfb9e25bf8cab41a91197348`
- **Verified Tested Source Commit:** `746429ca88a02441765fefe6cf7579b3b9e6fc15`
- **Verified Tested Source Tree:** `11615df9ba59403596316bc51b66c751259fee6b`
- **Status:** `RUNNER_PASSED` / `FUNCTIONAL_SCENARIOS_PASSED` (`10/10` criteria `PASS`, `18/18` distinct PNGs verified, `preflight_ok=true`, `cleanup_ok=true`, `runner_exit=0`, `build_exit=0`, `test_exit=0`, `GUI_NOT_RUN=false`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`, `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`, `finished in 38.78s`)
- **Preserved Prior Run:** `docs/development/DEV-28/ci/dev28-functional-07/**` remains 100% untouched (`0` diff).

### GitHub Actions Artifacts (Run `47778298620`)

| Artifact | Artifact ID | Name | Zip Size (bytes) | Artifact Digest |
|---|---|---|---|---|
| Functional bundle | `16041782704` | `genezis-ci-functional-dev28-functional-08-47778298620-1` | `4328` | `sha256:0ef059814fcd4ca50bafa72555fcec04030a5c534c17cdc4f6d5878c687a6998` |
| Screenshots bundle | `16041663268` | `genezis-ci-screenshots-dev28-functional-08-47778298620-1` | `1226833` | `sha256:572ac9339f0d34a1b8c60554455d6d6e1fb60eaf2136ebc49c815d2cff1eec5f` |

### Verbatim `DEV28_METRICS_VECTOR_JSON` (Run `47778298620`)

```json
{"population":"FIRST_ADMISSION_ATTEMPT_COHORT","control_cohort":{"community_id":"comm-analytics","eligible_count":12,"answered_count":10,"observed_coverage":{"numerator":7,"denominator":10},"campaign_coverage":{"numerator":4,"denominator":10},"discrepancy_rate":{"numerator":1,"denominator":3,"excluded_non_comparable_count":7},"confirmed_reentry_rate":{"numerator":3,"denominator":15},"unmerged_form_versions":[1,2]},"dedup_5x_inserted_count":1,"post_correction_discrepancy":"2/3","post_delete_answered_count":9,"cursor_stale_http_status":409,"comm_small_suppressed":true,"comm_empty_eligible_count":0}
```

### Exact Checksums of All 21 Verbatim Archived Files (`docs/development/DEV-28/ci/dev28-functional-08/`)

| File | Bytes | SHA-256 (Downloaded Artifact == Archived Repo File) |
|---|---:|---|
| `CI_RUN_MANIFEST.json` | `5904` | `f03ffbf3fded981f27f0f0663046b8789b22924eb7201332f97784d9812f5b1f` |
| `RESULT_SUMMARY.json` | `536` | `2ecd39a48c2202d24ab68d90731ea147d96345a414d31521d4729db926179a50` |
| `functional.stdout.txt` | `3693` | `ae5589f1cbb482c760297245ad06670556085842cdfc3b37bd8004cd314def40` |

| # | Screenshot (`screenshots/`) | Dimensions | Bytes | SHA-256 (Manifest == Artifact == Repo == Stdout) |
|---|---|---|---:|---|
| 1 | `01_source_capture_mobile.png` | `390x844` | `67178` | `6341920aa05b91429d3d98c7116b3343df7700329b25dcb37b8275471cd88acc` |
| 2 | `02_observed_campaign_self_report.png` | `390x844` | `72400` | `fc62b4c076b1f4931562f992487b9d0b4ed6ae9f4c8329c11dc256f864575793` |
| 3 | `03_first_last_touch.png` | `390x844` | `64048` | `acb5fb92a70224c17d3b51660299bedeacaf8c43ab6b918d54927372d0542940` |
| 4 | `04_confirmed_reentry.png` | `390x844` | `75730` | `9ae92893bc2e909cb2a9c13e614d087bc7804e2949abb416b7b06755ad0d15cc` |
| 5 | `05_source_answer_read.png` | `390x844` | `68445` | `184fd249741c8a3f2b8f7b6da4f257347e8f10716d58cf6f1d55632eadfc9e20` |
| 6 | `06_source_correction_form.png` | `390x844` | `70430` | `1afa4256bddeddb41479fb4c14c63f83c23991d7100ab095c9a5cf5a1d0d0c38` |
| 7 | `07_source_correction_saved.png` | `390x844` | `75607` | `9105660001d136080be675c755d35cf9c84049e21773f0d187114ca42dc32c0d` |
| 8 | `08_source_delete_confirmation.png` | `390x844` | `72579` | `13f08d24a8ccb20a61cefb940366d4dace4bc3435e21f591b8aead4bdad4806d` |
| 9 | `09_source_deleted_status.png` | `390x844` | `65198` | `f01d1dbce994ea15af11b9c47bccfaf35249384d1e232e0776494784d9068cf1` |
| 10 | `10_analytics_overview.png` | `390x844` | `63773` | `fc08ff164db4975a000f9bd7b1fc683045683026d6f5f4bb74ae734acc6e438c` |
| 11 | `11_analytics_source_groups.png` | `390x844` | `74201` | `c868cad39fc88d7348060fc4b7c32f8dce5ac079222572b8e1f8f6952d8d2c07` |
| 12 | `12_analytics_coverage.png` | `390x844` | `56771` | `e89f43c7f615c2bbdf51fe4b0eee3755aaf477bcc46bf4e740ec02b208c1356f` |
| 13 | `13_analytics_period_filter.png` | `390x844` | `73383` | `b8a88c2f59be2d73a359b5c59188f0b90ce728185d509063dfb044232bb1c802` |
| 14 | `14_analytics_suppressed.png` | `390x844` | `77003` | `ce6a0e94de9a35510724066b806de12d41c9013272238c3cd8fd4d0789bc49f6` |
| 15 | `15_analytics_empty.png` | `390x844` | `70312` | `d02278e50aabe4760475747812d48781867806df74413101f450daca19f13f61` |
| 16 | `16_mobile_320px.png` | `320x640` | `47784` | `5bfad71713b417a9f9d13fcee570fed260c609fcf165ffb5f8d115c493cce6fd` |
| 17 | `17_desktop_analytics.png` | `1280x800` | `110049` | `251751ae8aa9ca47481686d85fec4a69fbdc541f91c983ef38786e2b0a59dc62` |
| 18 | `18_analytics_english.png` | `390x844` | `59633` | `047042d9e6ecdf355e4182ecef4adbeee3f9bc59a7a355af0d25c44fe1bdfb2f` |

Total PNG payload (`dev28-functional-08`): `1,264,524` bytes (`~1.21 MiB <= 20 MiB`), `18/18` distinct SHA-256 hashes, `0` disallowed PNG text chunks, `0` secret/PII leaks.
