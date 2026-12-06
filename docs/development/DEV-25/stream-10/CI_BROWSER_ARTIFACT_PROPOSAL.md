# DEV-25 Stream 10 — Fail-Closed Safe-PNG CI Browser Artifact Proposal

- **Authority Reference:** `docs/development/DEV-25/ENGINEER_PROMPT.txt` Section 25 & Section 26
- **Proposal Branch:** `origin/s10-dev25-preflight-ci` (for integration on `dev/dev-25-mini-app-shell` ONLY)
- **Protected `origin/main`:** `a49fa63274b8dc1f443a1866dadb355177b71dba` — **UNTOUCHED** (`main_unchanged=true`)
- **Initial CI Execution Rule:** `dev25-functional-01` MUST run strictly against `--ref main` using the current approved `main` workflow/wrapper. This proposal does **not** alter `main` and does **not** bypass the existing safe artifact policy.

---

## 1. Infrastructure Need

In `origin/main` (`a49fa63274b8dc1f443a1866dadb355177b71dba`), `scripts/ci/run_functional_ci.py` (`STAGE_ALLOWED_BY_MODE["functional"]` and `audit_stage_dir`) and `.github/workflows/functional-test-ci.yml` publish strictly three safe files from functional CI runs:
1. `CI_RUN_MANIFEST.json`
2. `RESULT_SUMMARY.json`
3. `functional.stdout.txt`

DEV-25 (`ENGINEER_PROMPT.txt` §§24–26) introduces the first real browser GUI qualification requiring 10 genuine Chromium PNG screenshots (`01_owner_mobile.png`..`10_settings_reduced_motion.png`) tied to the exact Tested Source so the Chief Auditor can open and inspect them. Without an explicit, fail-closed PNG staging path in `run_functional_ci.py` and `functional-test-ci.yml`, screenshots written by `docs/development/DEV-25/run_functional.py` into `<output>/screenshots/` are deleted during `private_output` cleanup and never uploaded as GitHub Actions artifacts (while `dev25-functional-01` on `--ref main` still validates all 10 PNGs locally inside the runner and records their dimensions/SHA-256 in `functional.stdout.txt`).

---

## 2. Minimal Proposed Changes (Branch Proposal Only)

### 2.1 `scripts/ci/run_functional_ci.py`

1. **Preserve 100% existing contract & backwards compatibility:**
   - `STAGE_ALLOWED_BY_MODE`, `SUMMARY_ALLOWED_KEYS`, `SENSITIVE_STDOUT_PATTERNS`, `stage_safe_outputs(...)`, `CI_FAILURE_MANIFEST.json`, and `smoke` mode behavior remain completely unchanged.
   - When `private_output/screenshots` does not exist (e.g., DEV-23, DEV-24, or any non-GUI run), `stage_safe_screenshots(...)` returns `[]`, `audit_stage_dir(...)` enforces strictly `["CI_RUN_MANIFEST.json", "RESULT_SUMMARY.json", "functional.stdout.txt"]`, and `publish_screenshots=false` is written to `GITHUB_OUTPUT`.
2. **Fail-closed safe-PNG validation (`validate_png_bytes` + `stage_safe_screenshots`):**
   When `private_output/screenshots` exists in `mode == "functional"`:
   - Rejects any symlink on `private_output`, `private_output/screenshots`, `stage_dir/screenshots`, or any file inside `screenshots/`.
   - Rejects non-regular files and subdirectories inside `screenshots/`.
   - Enforces max `20` files (`MAX_SCREENSHOT_COUNT = 20`).
   - Enforces strict lowercase filename allowlist `^[a-z0-9_-]{1,64}\.png$` (`SCREENSHOT_NAME_RE`).
   - Enforces max `2 MiB` per file (`2,097,152` bytes) and max `20 MiB` total (`20,971,520` bytes).
   - Verifies exact 8-byte PNG signature (`\x89PNG\r\n\x1a\n`).
   - Walks every PNG chunk structurally from byte 8 to exact EOF, validating every chunk's CRC-32 (`zlib.crc32`), verifying chunk 0 is `IHDR` with exact length `13` and bounds `100 <= width <= 4096` and `100 <= height <= 4096`, and verifying the final chunk is `IEND` with length `0` and zero trailing bytes.
   - Copies validated regular bytes to `stage_dir/screenshots/<name>` and records deterministic metadata (`name`, `bytes`, `width`, `height`, `sha256`) inside `CI_RUN_MANIFEST.json` (`screenshots` array) and `staged_files`.
3. **Fail-closed staging audit (`audit_stage_dir`):**
   - `mode == "smoke"` unconditionally rejects any `screenshots/` directory (`unexpected_staging_files`).
   - `mode == "functional"` re-verifies every file under `stage_dir/screenshots/` against the exact same non-symlink, filename, size, and `validate_png_bytes` rules before `publish_verified=true` is emitted.

### 2.2 `.github/workflows/functional-test-ci.yml`

- Keeps the existing `Upload verified functional artifacts` step (`CI_RUN_MANIFEST.json`, `RESULT_SUMMARY.json`, `functional.stdout.txt`) completely untouched.
- Adds one conditional step `Upload verified functional browser screenshots` gated strictly on:
  `steps.ci_wrapper.outcome == 'success' && steps.ci_wrapper.outputs.publish_verified == 'true' && steps.ci_wrapper.outputs.publish_screenshots == 'true' && inputs.mode == 'functional'`
  uploading `${{ runner.temp }}/ci-published/screenshots/*.png` (`if-no-files-found: error`, `retention-days: 30`) to `genezis-ci-screenshots-${{ inputs.run_label }}-${{ github.run_id }}-${{ github.run_attempt }}`.

---

## 3. Local Fail-Closed Self-Verification

The proposed `scripts/ci/run_functional_ci.py` changes were verified locally with Python 3 (`ast.parse` + programmatic test suite) confirming:
- Valid synthetic PNGs (`390x844`, `320x640`) pass `validate_png_bytes`, `stage_safe_screenshots`, and `audit_stage_dir`.
- Backwards-compatible functional runs without `screenshots/` pass identically to `main`.
- Fail-closed rejection confirmed for: empty file, bad PNG magic, tampered CRC-32, dimension `< 100`, dimension `> 4096`, missing `IEND`, trailing bytes after `IEND`, file `> 2 MiB`, uppercase/disallowed filename, `> 20` files, and `screenshots/` present in `smoke` mode.

---

## 4. Governance & Activation Path

- `origin/main` is **NOT** modified in DEV-25 (`main_unchanged=true`).
- Initial DEV-25 CI (`dev25-functional-01`) runs strictly on `--ref main`, validating all 10 screenshots inside the Linux runner and emitting their exact dimensions/byte sizes/SHA-256 digests in `functional.stdout.txt`.
- To publish PNG artifacts directly from GitHub Actions runs on `--ref main`, the Chief Auditor / owner can review and approve cherry-picking this exact two-file proposal (`.github/workflows/functional-test-ci.yml` and `scripts/ci/run_functional_ci.py`) onto `main` as a dedicated CI-infrastructure update.
