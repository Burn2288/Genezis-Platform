# Later scope path dispositions

Exact accepted source anchors are the six rows in round 1 `evidence/SCOPE_CHECK.json`. The following dispositions account for all 27 later path entries for DEV-01–05. The DEV-03 manifest file also appears under DEV-01 because the contracts root overlaps both scopes.

| Scope | Path | Disposition |
|---|---|---|
| DEV-01 | `Cargo.toml` | Exact dependency pins added for scoped crypto, JSON, time and Linux work. Workspace members, edition and rust-version retained. |
| DEV-01 | `Cargo.lock` | Release and FD dependency graph added. Existing exact-target locked build is the compatibility evidence. |
| DEV-01 | `apps/core/src/main.rs` | Help follows expanded supported scope. Version/unsupported behavior retained. New verifier path exact-arg, fixed-error and platform guarded. |
| DEV-01 | `apps/core/tests/cli.rs` | Adds malformed and non-UTF-8 paths, non-echo diagnostics and missing-input 78 control. |
| DEV-01 | `crates/contracts/Cargo.toml` | JSON becomes a runtime dependency with raw token support. Time and JCS pins support release inputs. |
| DEV-01 | `crates/contracts/src/installed_release_context.rs` | Adds separate lexical context and migration types, raw exact revision and map-only checks. Runtime custody remains in DEV-05. |
| DEV-01 | `crates/contracts/src/lib.rs` | Additional module exports. Existing OpaqueId construction/deserialization unchanged. |
| DEV-01 | `crates/contracts/src/positive_integer.rs` | Adds bounded-floor and arbitrary exact ordering. Retains the same normalized parse/equality representation. |
| DEV-01 | `crates/contracts/src/release_manifest/README.md` | Documents closed structure, exact-number limits, phase0 and future authority boundaries. |
| DEV-01 | `crates/contracts/src/release_manifest/json.rs` | Adds bounded depth and duplicate-aware root/file decoders, preserving original numbers. Config parser remains separate. |
| DEV-01 | `crates/contracts/src/release_manifest/mod.rs` | Adds manifest-specific equality with canonical values and bounded signed plan rules. No new ceiling on shared PositiveInteger. |
| DEV-01 | `crates/contracts/tests/installed_release_context.rs` | Covers object shapes, exact revisions, identity syntax, clocks, paths and redaction. |
| DEV-01 | `crates/contracts/tests/positive_integer_minimum.rs` | Controls equal digit lengths, virtual padding, native boundary, equivalent notation and huge powers. |
| DEV-01 | `crates/contracts/tests/positive_integer_order.rs` | Controls total ordering and equality, enormous exponents and native comparison. |
| DEV-01 | `crates/contracts/tests/release_manifest.rs` | Controls strict shape, duplicate keys, numeric exactness, date syntax, field values and plan semantics. |
| DEV-01 | `crates/runtime/src/config/mod.rs` | Adds borrowed effective values, exact typed number/provenance getters and mode assertion. No loader override or mutation. |
| DEV-01 | `crates/runtime/src/config/tests.rs` | Exercises default and file provenance, absence, >u64 exactness and mode assertion. |
| DEV-02 | `crates/runtime/src/release_authorization/README.md` | Documents final recheck of the same proof and the installed caller's current registry obligation. |
| DEV-02 | `crates/runtime/src/release_authorization/mod.rs` | Opaque proof stores intervals after strict verification. Exact registry revision and recheck are crate-private. Debug stays redacted and stable. |
| DEV-02 | `crates/runtime/src/release_authorization/tests.rs` | Adds key/auth boundaries, leap and subnanosecond cases, revision and compatibility checks. |
| DEV-03 | `crates/contracts/src/release_manifest/mod.rs` | Only date predicate visibility changes from module-private to crate-private at this anchor. Body and manifest admission unchanged. |
| DEV-03 | `crates/runtime/src/release_verification/README.md` | Explains retained proof and unchanged public construction boundary. |
| DEV-03 | `crates/runtime/src/release_verification/mod.rs` | Retains the proof returned for the selected snapshot. Recheck maps to the prior error category. |
| DEV-03 | `crates/runtime/src/release_verification/tests.rs` | Adds final key/auth expiration, revocation and debug checks using the selected snapshot path. |
| DEV-04 | `crates/runtime/src/release_filesystem/mod.rs` | Adds optional crate-private pinned-object rejection at root/entry selection before read. Public wrapper uses empty list. |
| DEV-04 | `crates/runtime/src/release_filesystem/tests.rs` | Checks root, directory, regular file and hardlink alias refusal before payload access, and preserved behavior with no forbidden objects. |
| DEV-04 | `crates/runtime/src/release_filesystem_verification/mod.rs` | Threads the forbidden list to acquisition and retains one owned snapshot for verification. Public API unchanged. |
| DEV-05 | Zero paths under its ledger prefixes | Accepted R1 product paths are identical. Their calling boundaries were still reviewed in DEV-01–04 and the DEV-06 addendum. |

The DEV-06 historical correction is a separate single test-file delta already dispositioned in round 1.
