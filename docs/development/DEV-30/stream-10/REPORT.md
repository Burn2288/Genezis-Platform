# DEV-30 Stream 10 — CI Functional Runner & Confirming Archival Report (`dev30-functional-03`)

## 1. Confirming CI Run Provenance & Boundary Status

- **Stream:** `s10` (CI Runner, Visual Evidence & Delivery Integrity)
- **Branch:** `s10-dev30`
- **Confirming CI Run Label:** `dev30-functional-03`
- **GitHub Actions Run:** `47821005765` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/47821005765`)
- **Job ID:** `146635204255`
- **Workflow Control Ref (`--ref main`):** `c77318d9363f99cfdfb9e25bf8cab41a91197348` (`0` diff on `.github/workflows/functional-test-ci.yml` and `scripts/ci/run_functional_ci.py`)
- **Verified Tested Source Commit:** `44ec062eab944d5356cbc7c68dd9a8f467d7f72c`
- **Verified Tested Source Tree:** `0e9c798c9d34c0d9895153c4644cb3ad72940762`
- **Runner:** `docs/development/DEV-30/run_functional.py` (unmodified in archival; `0` code/test/runner edits)
- **Schemas:**
  - `docs/development/DEV-10/migrations/001_isolated_identity_session.sql`
  - `docs/development/DEV-11/migrations/001_isolated_mfa.sql`
- **Status:** `RUNNER_PASSED` / `FUNCTIONAL_SCENARIOS_PASSED` (`10/10` criteria `PASS`, `13/13` distinct PNGs verified, `preflight_ok=true`, `cleanup_ok=true`, `runner_exit=0`, `build_exit=0`, `test_exit=0`, `finished in 30.06s`)
- **Truthful Governance & Boundary Flags:**
  - `GUI_NOT_RUN`: `false` (real headless Chromium CDP `Chrome/158.0.8127.88` executed against `--release genezis-core` + isolated TLS `verify-full` PostgreSQL `16.8-alpine` across `SIGTERM` restart)
  - `TELEGRAM_LIVE_GUI_NOT_RUN`: `true` (vendored `telegram-web-app.js` + synthetic fixtures only; zero live Telegram Bot API calls)
  - `audit_2`: `NOT_REQUIRED_FOR_FUNCTIONAL_TEST`
  - `production_ready`: `false`
  - `achieved_level`: `NONE`
  - Preserved deferred items without PASS: `F14-01`, `F14-02`, `F17-02` (`DEFERRED_TO_LATER_FUNCTIONAL_TEST`), `F17-01` (`DEFERRED_TO_STANDARD`)

---

## 2. GitHub Actions Artifacts & Confirmed Toolchain (Run `47821005765`)

### Official Artifacts

| Artifact | Artifact ID | Name | Zip Size (bytes) | Artifact Digest | URL |
|---|---|---|---|---|---|
| Functional bundle | `16060538504` | `genezis-ci-functional-dev30-functional-03-47821005765-1` | `3677` | `sha256:883793b00f6193b2861162824a802dd28c4e1a3ab93cae306ef3a838c0e804dc` | `https://github.com/Burn2288/Genezis-Platform/actions/runs/47821005765/artifacts/16060538504` |
| Screenshots bundle | `16060217837` | `genezis-ci-screenshots-dev30-functional-03-47821005765-1` | `925579` | `sha256:7321fb96950e1ccd2c94bc9afcc84884441d3612ed39672755311cdcca3c8751` | `https://github.com/Burn2288/Genezis-Platform/actions/runs/47821005765/artifacts/16060217837` |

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

## 3. Verified `DEV30_QUEUE_MATRIX_JSON` Summary (Run `47821005765`)

Verbatim JSON emitted in `docs/development/DEV-30/ci/dev30-functional-03/functional.stdout.txt` and validated leak-free (`0` PII/secrets):

```json
{"features":{"FC-ACCESS-QUEUE":"PASS","FC-ACCESS-DECIDE":"PASS","FC-ACCESS-OVERRIDE":"PASS"},"restart_persisted":true,"steps_count":10,"matrix":{"c01_product_build_serve_csp":true,"c02_onboarding_submit_enqueues_pending":true,"c03_queue_filters_and_detail_card":true,"c04_approve_decide_operation_no_fake_telegram":true,"c05_stale_cas_conflict_and_decline_reason":true,"c06_owner_override_and_immutable_history":true,"c07_applicant_status_decision_independent_telegram":true,"c08_role_capability_and_tenant_isolation":true,"c09_pg_restart_durability_fresh_port":true,"c10_empty_320px_1280px_en_offline_13_pngs":true}}
```

---

## 4. Integrity Verification Checklist (`dev30-functional-03`)

| Check | Expected | Observed | Status |
|---|---|---|---|
| `CI_RUN_MANIFEST.json:status` | `RUNNER_PASSED` | `RUNNER_PASSED` | PASS |
| `CI_RUN_MANIFEST.json:verified_commit` | `44ec062eab944d5356cbc7c68dd9a8f467d7f72c` | `44ec062eab944d5356cbc7c68dd9a8f467d7f72c` | PASS |
| `CI_RUN_MANIFEST.json:verified_tree` | `0e9c798c9d34c0d9895153c4644cb3ad72940762` | `0e9c798c9d34c0d9895153c4644cb3ad72940762` | PASS |
| `CI_RUN_MANIFEST.json:preflight_ok` / `cleanup_ok` / `runner_exit` | `true` / `true` / `0` | `true` / `true` / `0` | PASS |
| `RESULT_SUMMARY.json:status` / `build_exit` / `test_exit` / `GUI_NOT_RUN` | `FUNCTIONAL_SCENARIOS_PASSED` / `0` / `0` / `false` | `FUNCTIONAL_SCENARIOS_PASSED` / `0` / `0` / `false` | PASS |
| `RESULT_SUMMARY.json:criteria["1".."10"]` | All `PASS` | `10/10 PASS` | PASS |
| `functional.stdout.txt` markers | `DEV30_CRITERION_01..10=PASS`, `DEV30_QUEUE_MATRIX_JSON`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`, `13` `DEV30_SCREENSHOT` lines | All present (`1 passed; 0 failed; 0 ignored; 30.06s`) | PASS |
| 1:1 SHA-256 parity (all 16 archived files) | `CI_RUN_MANIFEST` == CI download == archived repo file | `16/16` exact byte-for-byte match (`0` CR in text/JSON files) | PASS |
| 13 PNG integrity & distinctness | Valid magic/IHDR/IDAT/IEND/CRC-32, `0` `tEXt`/`zTXt`/`iTXt`, `<= 2 MiB`/file, `<= 20 MiB` total, `13/13` distinct hashes | `13/13` PASS (`949,141` B total, `13/13` unique SHA-256s, `0` text chunks) | PASS |
| Secret & PII leak scan | `0` tokens, DSNs, cookies, keys, emails | `0` matches across all archived files | PASS |
| Code & runner invariance | `docs/development/DEV-30/run_functional.py` and all Rust/TS/config files unmodified | `0` diff outside `ci/dev30-functional-03/**` and `stream-10/REPORT.md` | PASS |

---

## 5. Exact Checksums of All 16 Verbatim Archived Files (`docs/development/DEV-30/ci/dev30-functional-03/`)

### Functional Files (Clean LF, `0` CR, Byte-Identical to CI Download)

| File | Bytes | SHA-256 (Downloaded Artifact == Archived Repo File) |
|---|---:|---|
| `CI_RUN_MANIFEST.json` | `4529` | `1a06ee2c10a32d0ee9460581c38d2869e49b3831dd7a4632730c8572ae106d0e` |
| `RESULT_SUMMARY.json` | `536` | `3c6a2a8a501b48a33e7dfe71b6c8297b2eefd631e210a94d047138f185ae6ab9` |
| `functional.stdout.txt` | `2928` | `bd6580b00aa1d0dde59cd098a46ed68e18c6ba3295d70c51a4ad829e95a31b21` |

### Original Chromium PNG Screenshots (`screenshots/`, `13/13` Distinct Hashes, `949,141` Bytes Total)

| # | Filename | Dimensions | Bytes | SHA-256 (Manifest == Artifact == Repo == Stdout) |
|---|---|---|---:|---|
| 1 | `01_decision_queue.png` | `390x844` | `77697` | `c08159268556cd4d16f28b35fab6318e4e192cc7b3b4cfb49a0e5b4d9218e5ca` |
| 2 | `02_request_details.png` | `390x844` | `67344` | `46c2972da2439867660dfb75dbc6dc67afc230032e8e1254a685064e3850cfe7` |
| 3 | `03_approve_confirmation.png` | `390x844` | `72483` | `06f472101c8728b4ff503a2eef3b3a9fcb624fb65fe71288d7876a04f64c973a` |
| 4 | `04_approved_request.png` | `390x844` | `73113` | `bbc405c973a637d8ca520ab96b7b7c5c730ec1fb6d7f397e073a54bc8537c72c` |
| 5 | `05_decline_confirmation.png` | `390x844` | `69284` | `8e2fb2355c88fa1c9ec782c3f30ee755a05f80b98972b75195ea4cf32632a518` |
| 6 | `06_declined_request.png` | `390x844` | `72023` | `8f369f2fa1cb476c462f5bb2b1fb7091862b16b47f1f8a29a8a0c49b1c576e6e` |
| 7 | `07_owner_override.png` | `390x844` | `66792` | `8215c01ec8ebcbb4b380943c1feede870432694632499d1cc943ae5ab033c0a6` |
| 8 | `08_decision_history.png` | `390x844` | `70319` | `31008467aac1c99f997b0550c897da59c684db034a85f7af6383c20837e51ef8` |
| 9 | `09_applicant_status.png` | `390x844` | `72513` | `ab728dee96d16cea275f4d311d9befbec84c3671fdc7aeac507955cc78faf022` |
| 10 | `10_empty_queue.png` | `390x844` | `68700` | `79fe6c904a44790e24eb9f573fef41c7712eea88c9cda95b7055df9cfb0986f8` |
| 11 | `11_mobile_320px.png` | `320x640` | `49882` | `22e781d24b1aba373c9ab25561b1fc7eb888390206359a39febf030ec4e7fdc1` |
| 12 | `12_desktop_queue.png` | `1280x800` | `118198` | `f7e0cd3f84da906c12334bb7a3b7a25e0b84e4098055b28ca7b6a99ecc419112` |
| 13 | `13_english_queue.png` | `390x844` | `70793` | `ad618344347d3ced8526150db654f0ec34a318a3986bf93e4c677943df1ef1a1` |

---

## 6. Wave 1 Runner Provenance (Unmodified in Wave 4)

- `docs/development/DEV-30/run_functional.py` authored in Wave 1 (`90935c139aa31e783bb731b8686212238a9e249d`) and confirmed unmodified during Wave 4 archival (`0` code/test/runner edits).
