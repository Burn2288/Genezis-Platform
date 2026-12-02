# genezis-contracts — DEV-01 Stream 2

Status: S2 component implemented and tested; verification update below supersedes
the historical toolchain-blocked attempts.
No independent audit, implementation level or global readiness is assigned.

## Approved seam

Chief approved `genezis-contracts` / `use genezis_contracts::OpaqueId` in the existing
Stream2 chat. This is the sole exported primitive in this package. No Version,
Registry operation, trusted actor or authorization behavior is implemented.
`OpaqueIdError` describes construction failure without echoing the rejected value.

Source baseline: `13e7d64dd71e5cea91949ea3001ff097cd82b451`, tree
`459f0c1f73348ca4a0766b2144a4ce5ec0be3579`.
Norm: `docs/d2/v2/schemas/common.schema.json#/$defs/OpaqueId` at that source,
file SHA256 `33e74b5c950e5c177d688deb1f11dbe38b6f68d3b20f675b68e3a34cad1f1c68`.
The schema specifies string length1..128 with no pattern, trim or normalization.
Rust counts Unicode scalar values, not UTF-8 bytes or grapheme clusters.

The field is private. `TryFrom<String>` and custom `Deserialize` use the same
validation. `Serialize` emits the original string. `as_str` borrows it;
`into_string` returns it unchanged. There is no unchecked public constructor,
mutable inner accessor or default empty value.

## Dependencies and composition

- Rust edition2024, minimum Rust1.85, required package toolchain1.85.0.
- `serde` via workspace: approved exact root pin `=1.0.218`.
- Test-only `serde_json` via workspace: approved exact root pin `=1.0.139`.
- Stream1 owns root workspace configuration and Cargo.lock. This package does not
  create a second lock or change the root. In isolation at the source baseline,
  workspace-inherited dependency resolution requires the forthcoming composition.

Only `crates/contracts/**` is edited. Historical D2 worktrees/commits are retained.
No frozen D2 file, main, live service, DB, listener or deployment is changed.
Work performed personally in the existing Stream2 chat without additional AI.

## Initial authoring checks (historical)

The following commands were attempted after authoring the tests:

| Command | Observed result |
| --- | --- |
| `cargo test --manifest-path crates/contracts/Cargo.toml` | exit127: cargo not found |
| `cargo fmt --all -- --check` | exit127: cargo not found |

Earlier probes also found no rustc/cargo/rustup in PATH or checked conventional
Cargo locations. No Rust build/test/fmt success is claimed. The final package
manifest was parsed with Python3 `tomllib`; that verifies TOML structure only.
`git diff --check` and a bounded added-payload key/token signature scan are
publication checks, not substitutes for Rust execution.

Five Rust integration tests exercise constructor and serde boundaries0/1/128/129,
multibyte/supplementary characters and combining sequences, exact whitespace and
control/normalization preservation, JSON type and unpaired-surrogate rejection,
round trip and bounded validation errors. At initial authoring these Rust results were NOT_RUN. The verified continuation
below records the subsequent real execution with the approved toolchain.

Required next checks from the composed workspace with Rust1.85.0 and root lock:

```
cargo fmt --all -- --check
cargo test --locked -p genezis-contracts
cargo build --release --locked -p genezis-contracts
```

S5/chief handles final clean workspace/CLI/config verification. Passing this
package alone will not establish the static loader, complete Core, authority,
readiness or either required independent implementation audit.


## Verified continuation on integrated source

Tested source `bdef197fc5dc6cfd9e797370d9aedbab789a414c`, tree
`08d7941104c54a335b1d1e866330cd842d5caaea`, in a detached scratch worktree.
It contains the real Stream1-owned root Cargo.lock and workspace. No source or
lock changes were needed. The package manifest, library and integration-test
bytes are identical to the published Stream2 source `bf76eb98126fa8088144d0e97074911bea3e6594`.

Installed rustup-init from the official
`https://static.rust-lang.org/rustup/dist/x86_64-unknown-linux-gnu/rustup-init`,
verified using that URL's official `.sha256` (`sha256sum --check`: exit0), then
installed with `--no-modify-path --profile minimal --default-toolchain 1.85.0`.
Task-specific CARGO_HOME `/tmp/genezis-s2-cargo` and RUSTUP_HOME
`/tmp/genezis-s2-rustup` avoid modifying the user's toolchain/PATH startup files.
Added official rustfmt component for that toolchain. Actual versions:

- rustc1.85.0 (`4d91de4e4`,2025-02-17)
- cargo1.85.0 (`d73d2caf9`,2024-12-31)

From the exact scratch source, with those environment paths selected:

| Command | Actual result |
| --- | --- |
| `cargo test --locked -p genezis-contracts` | exit0; five integration tests passed, zero failed; no unit/doc tests defined |
| `cargo fmt -p genezis-contracts -- --check` | exit0; formatting unchanged |

No defect was found and no Rust source fix was made. This README update is
report-only; it does not change tested manifest/library/test/lock inputs. The
main workspace/CLI/config/release build and clean reproduction remain with
chief/S1/S5. This is component engineering verification, not independent audit,
full Core readiness or an achieved implementation level. S2 component COMPLETE;
no remaining S2 blocker in the approved seam.

Exact tested component input SHA256:

- `crates/contracts/Cargo.toml`: `9468bc975aae1c6a10a0357e2df9812fca02c903403822f549e958338754a86b`
- `crates/contracts/src/lib.rs`: `f2677fcc37e15fe7ff7116b9f641f5c36098f36d5fa57138df9f439febcbbc5d`
- `crates/contracts/tests/opaque_id.rs`: `01208c5e83b545b8dfb2c0247161df8c996e24ce69ebb90f8bce8e7035969044`
