# DEV-01 Stream 3 component readback

Baseline: `13e7d64dd71e5cea91949ea3001ff097cd82b451`, tree `459f0c1f73348ca4a0766b2144a4ce5ec0be3579`.
Tested code source: `2d813cf7a93f2a346f79d7bf73835512ba9f177e`, tree `72796831ecf73f697fdfbdd63a4a8d340efd4593`.
Branch: `dev/dev-01-stream-3`. S3 worked personally without additional AI/subagents/sessions.

Owned delivery: apps/core package, binary and executable probes; runtime manifest and `src/lib.rs` exporting `pub mod config;`. Runtime dependencies are genezis-contracts path, serde/serde_json workspace. No additional dependency selected. S1 source `4dda7edaecbc45a4980202c55543bcc03a7dbf29` root manifest/toolchain was read: package versions and dependency inheritance are compatible. No S1/S4 file was edited or copied into this branch.

## Observed CLI execution

Installed isolated official Rust toolchain in `/tmp`, without changing PATH or global toolchain settings:

- rustc `1.85.0 (4d91de4e4 2025-02-17)`
- cargo `1.85.0 (d73d2caf9 2024-12-31)`

Commands from repository root, after setting `CARGO_HOME=/tmp/dev-01-s3-cargo` and `RUSTUP_HOME=/tmp/dev-01-s3-rustup`:

```sh
CARGO_PKG_VERSION=0.1.0 /tmp/dev-01-s3-cargo/bin/rustc --edition 2024 -C opt-level=3 apps/core/src/main.rs -o /tmp/dev-01-s3-check/genezis-core
env CARGO_PKG_VERSION=0.1.0 CARGO_BIN_EXE_genezis-core=/tmp/dev-01-s3-check/genezis-core /tmp/dev-01-s3-cargo/bin/rustc --edition 2024 --test apps/core/tests/cli.rs -o /tmp/dev-01-s3-check/cli-tests
/tmp/dev-01-s3-check/cli-tests --nocapture
/tmp/dev-01-s3-check/genezis-core --help
/tmp/dev-01-s3-check/genezis-core --version
sha256sum /tmp/dev-01-s3-check/genezis-core
```

Every command above exited0. Three executable tests passed: help/version and their aliases; nine unsupported argv combinations (including no arguments, serve, combined help/serve, extra version argument, config/check and unknown option) all exit64, emit no stdout and do not echo input values; Linux non-UTF-8 argv also exits64 rather than panicking. Manual help reports the limited scope; version prints `genezis-core 0.1.0`.

Measured CLI binary SHA256: `49446e1e28658fba3886f59b34c9e3c0621d489fa6d8fd382e14f0bacf101580`. This is one measured standalone rustc build, not a Cargo artifact or proof of byte-for-byte reproducibility.

Formatting: pinned rustfmt formatted CLI files. Initial invocation on runtime lib stopped because the S4 config module is not yet present; formatting that export with `skip_children=true` succeeded. No fake config implementation was added.

## Boundaries and remaining dependency

Status: CLI implementation and direct executable probes delivered; component Cargo composition remains pending actual S2 contracts and S4 config source. Full `cargo build --workspace --release --locked` and Cargo integration tests are NOT_RUN by S3 at this checkpoint. Root workspace/lock are S1-owned; no stand-in contracts/config or edited lock is published. Static loader behavior is S4's component and S5 performs unified evidence checks. No listeners, startup, DB access, authority, readiness, Mini App, live provider, deployment or main change performed. No global READY or independent PASS assigned; achieved_level remains NONE.

Only `apps/core/DEV01_CHECKS.md` is added after the tested source; all five consumed CLI/manifest/runtime-export input files must remain byte-identical. No new verification is claimed from this report-only addition. The CLI code and test SHA remain the tested source above.
