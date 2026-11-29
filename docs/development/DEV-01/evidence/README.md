# DEV-01 S5 engineering verification preparation

Status: **COVERAGE_REVIEWED_PENDING_CHIEF_X**. This is not final qualification or independent acceptance. Assignment baseline `13e7d64dd71e5cea91949ea3001ff097cd82b451`, tree `459f0c1f73348ca4a0766b2144a4ce5ec0be3579`. S5 owns only this evidence directory. No other AI agents/sessions are used.

The chief approved runtime config seams `from_bytes`, `from_reader`, `StaticConfig`, `ConfigError`. S4 owns its config code, fixtures and tests. S5 reviews actual assertions and maps them in `config_coverage.json`; the map is now reviewed against S4 dc1c0e0de5994465657564484296c2f68e42aaa4; final execution still requires chief X. Existing S4 tests run through `cargo test --workspace --locked`. No extra harness, temporary test target, manifest alteration or fourth workspace member is currently introduced. If a real mandatory coverage gap appears, report it to S4/chief before choosing the smallest permitted supplement.

`run_checks.py` must itself be present unchanged in the exact integrated X supplied by chief. It creates a new raw Git snapshot and external target directory, verifies exactly three workspace members, builds release with `--locked`, executes the resulting binary help/version and unsupported CLI cases, then executes workspace Rust tests. Required config cases must be reviewed against source-pinned Rust assertions and must appear as successfully executed tests. Testing only file existence or validating JSON with Python does not satisfy this map. Failure stops subsequent checks and records exit codes/log digests. Original source bytes are checked again after execution. No database, listeners, external service credentials, readiness or binding activation is needed.

The reviewed coverage map pins exact test names, source paths/SHA256 and assertions for: valid config/defaults; duplicate/unknown/missing keys; wrong type; >64KiB; invalid UTF-8; enum/bounds; static cross-field rejection. S5 read all9actual S4 tests and mapped10required categories; no extra harness is needed. This is assertion review, not an execution result. The final X must include this reviewed map and runner. No final run is authorized by this preparation commit.

## Toolchain route checked

Official rustup installer from `https://static.rust-lang.org/rustup/dist/x86_64-unknown-linux-gnu/rustup-init`, SHA256 verified against the official `.sha256` file:

`b1c8cb14e30889e7e2999e6b69e62d9e9b9ffc0f4df8180564d306d9680e6c55`

Installed outside repository with minimal profile, `--no-modify-path --default-toolchain 1.85.0`, task-specific CARGO_HOME/RUSTUP_HOME. No system PATH or repository config edited. Observed:

- rustc 1.85.0 (4d91de4e4 2025-02-17), host x86_64-unknown-linux-gnu, LLVM 19.1.7.
- cargo 1.85.0 (d73d2caf9 2024-12-31).
- GNU C compiler available. Dependency resolution/locked build of the integrated candidate remains unexecuted.

Installation and version-command exits were0. This confirms tool availability, not compatibility of an unbuilt candidate or dependency security. Binaries/caches remain outside Git.

## Authorized final invocation template

After chief supplies exact X/tree, run the script extracted from that X (no substitution of a later checker):

```sh
CARGO_HOME=/workspace/dev01-s5-tools/cargo \
RUSTUP_HOME=/workspace/dev01-s5-tools/rustup \
PYTHONDONTWRITEBYTECODE=1 python PATH_TO_X_RUNNER/run_checks.py \
  --repo /workspace/s5 --source-sha EXACT_X --source-tree EXACT_TREE \
  --output NEW_SCRATCH_DIRECTORY \
  --cargo-bin /workspace/dev01-s5-tools/cargo/bin \
  --cargo-home /workspace/dev01-s5-tools/cargo \
  --rustup-home /workspace/dev01-s5-tools/rustup \
  --qualification-authorized
```

The runner records cargo/rustc versions, commands, actual/expected exits, log digests, binary SHA256, complete source file hashes and changed-input findings. It makes no bitwise reproducibility claim. Copy reviewed, anonymized result/log artifacts only as new files under evidence/final/, exactly the23paths listed in final_artifact_paths.json. Existing runner/map/README paths must not change after X. Enumerate exact reporting paths and prove code/lock/fixture/test/runner inputs unchanged from X to delivery D before publishing. Main and integration branch belong to chief.

Limits: no D2 requalification, PostgreSQL/bootstrap/migrations, serve/readiness, domain handlers, Mini App, live Telegram, release signing, deployment or purchases. Full task2/FC-CORE-ARCH remains incomplete. Independent audit1 not performed by S5; audit2=UNASSIGNED. No overall READY or independent PASS assigned.
