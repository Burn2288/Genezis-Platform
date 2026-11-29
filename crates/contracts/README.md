# genezis-contracts — DEV-01 Stream 2

Status: source and local tests authored; Rust execution blocked in this environment.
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

## Local verification facts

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
round trip and bounded validation errors. Test source is present; results are
NOT_RUN until the approved toolchain and composed workspace are available.

Required next checks from the composed workspace with Rust1.85.0 and root lock:

```
cargo fmt --all -- --check
cargo test --locked -p genezis-contracts
cargo build --release --locked -p genezis-contracts
```

S5/chief handles final clean workspace/CLI/config verification. Passing this
package alone will not establish the static loader, complete Core, authority,
readiness or either required independent implementation audit.
