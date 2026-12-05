# GENEZIS-Platform — Infrastructure-Only CI Activation (`ANTIGRAVITY-MIGRATION-03`)

## 1. Activation Candidate Scope

- **Base commit (`main`):** `77fd56309a22e07ee6363128e3b69d2c8b1195ee` (tree `e6551e070e509be009301e7bb89565f1ffffc8b3`).
- **Strictly 3 infrastructure files in this candidate:**
  1. `scripts/ci/run_functional_ci.py` — hardened, stdlib-only Python 3 isolated CI control wrapper (`smoke` and `functional` modes).
  2. `.github/workflows/functional-test-ci.yml` — `workflow_dispatch`-only GitHub Actions workflow pinned to exact action commit SHAs.
  3. `docs/handover/ANTIGRAVITY-BOOTSTRAP/CI_ACTIVATION.md` — this activation record and single smoke plan.
- **Explicit exclusions:**
  - Zero `DEV-19`–`DEV-20` product code, runtime, schema, or test files.
  - Zero changes to `AGENTS.md` on `main`.
  - Zero changes to `Cargo.lock`, `vendor/*`, frozen `docs/d2/v2`, or historical audit/delivery reports.

## 2. Hardened CI Wrapper & Publication Guarantees

`scripts/ci/run_functional_ci.py` and `.github/workflows/functional-test-ci.yml` enforce fail-closed provenance, output sanitization, gated explicit-file publication, and synthetic isolation:

- **Exact Source Commit & Tree Binding:** Preflight verifies `git rev-parse HEAD == expected_commit`, `git rev-parse HEAD^{tree} == expected_tree`, clean `git status --porcelain`, and non-symlink presence of `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml` (`channel = "1.85.0"`), `vendor/sqlx-core/`, and `vendor/sqlx-postgres/`. In `functional` mode, `RESULT_SUMMARY.json` must also bind `source == verified_commit` and `tree == verified_tree`.
- **Strict Summary Allowlist & Canonical Serialization:** `validate_and_sanitize_summary` enforces `<= 64 KiB` valid UTF-8 JSON object, mandatory keys (`status`, `source`, `tree`, `cleanup_ok`, `production_ready`, `achieved_level`, `build_exit`, `test_exit`), and a strict key allowlist (`status`, `source`, `tree`, `criteria`, `failed_stage`, `failure_class`, `cleanup_ok`, `production_ready`, `achieved_level`, `build_exit`, `test_exit`, `GUI_NOT_RUN`). Any extra key (e.g. `steps`, raw diagnostics, trace, env) is rejected; validated summaries are canonically re-serialized into `RESULT_SUMMARY.json`, and raw unvalidated summaries are never staged on failure.
- **Full Expected Criteria Set Enforcement & Fail-Closed `RUNNER_PASSED`:** `functional` mode requires non-empty `expected_criteria` (e.g. `1,2,3,4,5,6,7,8,9,10`, parsed via `parse_expected_criteria` with strict key format and uniqueness checks). `RUNNER_PASSED` requires ALL of: `preflight_ok`, `runner_exit == 0`, `summary["status"] == "FUNCTIONAL_SCENARIOS_PASSED"`, exact `source`/`tree` match, `cleanup_ok is True`, `production_ready is False`, `achieved_level == "NONE"`, `build_exit == 0`, `test_exit == 0`, `set(criteria.keys()) == expected_criteria` (fail-closed `criteria_set_mismatch` if any expected criterion is missing or unexpected key is present) with every criterion equal to `"PASS"`, safe `functional.stdout.txt` staging, and passing staging directory audit.
- **Content-Level `stdout` Safety Scan:** Beyond the `<= 256 KiB` size cap, `inspect_stdout_bytes` enforces valid UTF-8, zero NUL bytes, no raw binary control characters, and defense-in-depth regex rejection of database connection URIs (`postgres://`/`postgresql://`), private key PEM blocks, GitHub tokens, auth/cookie headers, and secret/token key-value pairs. Any match fails closed (`sensitive_material_detected_in_stdout`) and withholds `functional.stdout.txt`.
- **Gated Explicit-File Artifact Publication & Staging Audit:** Both `stage_dir` (`ci-published`) and `failure_manifest_dir` (`ci-failure-manifest`) must start absent or empty and non-symlink. There are **zero** blind `if: always()` upload steps:
  - **Verified success only:** When `ci_wrapper` succeeds (`outcome == 'success'`) and emits `publish_verified=true` after passing `audit_stage_dir`, the workflow uploads explicit file paths only (`ci-published/CI_RUN_MANIFEST.json` for `smoke`; strictly the 3 explicit files `CI_RUN_MANIFEST.json`, `RESULT_SUMMARY.json`, `functional.stdout.txt` for `functional`).
  - **Any failure (including staging audit failure):** The wrapper wipes `ci-published` completely (`_clear_dir_contents`), writes only a separately constructed fixed-schema `ci-failure-manifest/CI_FAILURE_MANIFEST.json` (audited via `audit_failure_manifest_dir`, never raw stdout/`steps`/env/unverified files), and emits `publish_verified=false` and `publish_failure_manifest=true`. If a job fails before `ci_wrapper` emits `publish_failure_manifest=true`, a fallback step writes a minimal fixed-schema `CI_FAILURE_MANIFEST.json` (`pre_wrapper_or_unexpected_job_failure`, digits-only run id/attempt). Only `ci-failure-manifest/CI_FAILURE_MANIFEST.json` is uploaded on failure.
- **Synthetic Ephemeral Isolation:** Workflow triggers strictly via `workflow_dispatch`, runs on ephemeral `ubuntu-24.04` with `permissions: contents: read`, `persist-credentials: false`, zero `secrets.*`, inputs passed strictly through `env:`, compiler/Python override env vars unset, private temporary runner output deleted in `finally`, and disposable `--internal` Docker resources cleaned up unconditionally.

## 3. Exact Single Infrastructure Smoke Plan

Executed **only once** and **only after explicit owner authorization** following merge of this 3-file infrastructure candidate into `main`.

- **Workflow:** `.github/workflows/functional-test-ci.yml` (`workflow_dispatch` only)
- **Dispatch Inputs:**
  - `mode`: `smoke`
  - `source_commit`: exact 40-hex commit SHA of the verified `main` activation commit
  - `source_tree`: exact 40-hex `HEAD^{tree}` SHA matching `source_commit`
  - `run_label`: `ci-smoke-01`
  - `runner_path`: `""` (empty; wrapper rejects non-empty `--runner` in `smoke` mode, and workflow omits `--runner`/`--schemas`/`--expected-criteria` unless `mode == "functional"`)
  - `schema_paths` / `expected_criteria`: unused in `smoke` mode
- **Checks Performed (Infrastructure-Only):**
  1. Linux runner (`ubuntu-24.04`, `sys.platform == "linux"`) and clean checkout matching `source_commit` / `source_tree` plus non-symlink `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml` (`1.85.0`), `vendor/sqlx-core/`, `vendor/sqlx-postgres/`.
  2. Availability of pinned `rustc +1.85.0` / `cargo +1.85.0`, `python3`, `openssl`, `docker` CLI, and Docker daemon (`docker info`).
  3. Pull and inspection of only the 2 already-accepted images: `postgres:16.8-alpine` and `debian:trixie-slim` (zero third image).
  4. Disposable temporary CA (`ca.key`/`ca.crt`) and leaf TLS certificate (`server.key`/`server.crt` with SAN `DNS:ci-smoke-db` and `extendedKeyUsage=serverAuth`) in a `0700` temporary directory (auto-deleted in `finally`, never published).
  5. Disposable `--internal` Docker network (`ci-smoke-net-<hex8>`), ephemeral `postgres:16.8-alpine` TLS server (`--network-alias ci-smoke-db`, `--tmpfs /var/lib/postgresql/data`, `ssl=on`, verified via `pg_isready`), and ephemeral `postgres:16.8-alpine` TLS client verifying an actual `sslmode=verify-full sslrootcert=/ca.crt` handshake (`SELECT current_setting('ssl'), ssl FROM pg_stat_ssl WHERE pid = pg_backend_pid()` == `on|t`, recording `pg_tls_verify_full_ok=true`).
  6. Ephemeral `debian:trixie-slim` non-root probe (`--tmpfs /private:mode=0700`, `docker exec --user 10001:10001 <probe> id -u == 10001`).
  7. Mandatory cleanup of all 3 disposable containers (`probe`, `tls_client`, `pg`), the `--internal` network, and the temporary cert directory in `finally` verifying `cleanup_ok=true`.
  8. Staging allowlist audit and gated explicit-file upload of strictly `ci-published/CI_RUN_MANIFEST.json` (`status: "SMOKE_PASSED"` only if preflight, images, TLS `verify-full`, probe, `cleanup_ok=true`, and staging audit all pass).
- **Explicitly NOT Executed in Smoke:** Zero `DEV-01`–`DEV-20` product tests, zero product SQL schemas, zero Cargo builds, zero `DEV-21` work.

## 4. Safe Targeted `AGENTS.md` CRLF/LF Remediation Procedure

Windows worktrees initialized from this repository may exhibit an inherited line-ending diff (` M AGENTS.md`). Before starting any assigned task in a worktree:

1. Run targeted file-only restore on `AGENTS.md`:
   - `git checkout -- AGENTS.md` (or `git restore --worktree -- AGENTS.md`)
2. Verify clean status with `git status --short --branch` before branching or editing assigned files.
3. **Prohibited:** Never run `git reset --hard`, `git clean`, or repository-wide line-ending normalization commits to address this worktree diff. `AGENTS.md` on `main` (`77fd56309a22e07ee6363128e3b69d2c8b1195ee`) is untouched by this candidate.

## 5. Explicit Project Boundaries

- `DEV-21=NOT_STARTED` (no product implementation without separate Chief Auditor assignment)
- `production_ready=false`
- `achieved_level=NONE`
- `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST` (priority `FUNCTIONAL_TEST` directive 2026-12-04)
- Next accumulated product merge boundary: `DEV-24`
- Deferred items preserved without `PASS`: `F14-01`, `F14-02`, `F17-02` (`DEFERRED_TO_LATER_FUNCTIONAL_TEST`), `F17-01` (`DEFERRED_TO_STANDARD`)
