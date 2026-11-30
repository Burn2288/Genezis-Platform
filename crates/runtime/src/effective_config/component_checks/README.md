# S2 component checks, before integrated X

Source `bbc571a214df9aeda396369335ff8eeacfb3af08`, S1 dependency `fa7ea11406b1adb065823a8c12986be840e506fd`, S3 dependency `1a0d2f8c0d9c19f0dc8d7a0d485cdc7ece36e762`. All consumed S2/S1/S3 source bytes were compared with the corresponding Git blobs. RESULT.json records input hashes, commands, actual results and raw output hashes. No resolved secret values were produced or recorded.

Reproduce in a disposable worktree at the S2 source commit using Rust/Cargo 1.85.0:

1. Restore `crates/runtime/src/config` and `crates/runtime/src/lib.rs` from exact S1 above, and `crates/runtime/src/secret_resolver` from exact S3 above. These are byte-exact imports, not edited copies or alternative implementations.
2. Copy registration.rs to `crates/runtime/tests/dev06_s2_component.rs` and test_forward.rs to `crates/runtime/src/tests.rs`. They register actual source modules for this pre-export component check only. No product file or interface is simulated. The forwarding file handles Rust path-module resolution for the unmodified tests.
3. Run the four commands recorded in RESULT.json. The effective-config command runs seven selected tests; twelve actual S3 tests are compiled but filtered, not counted as passed by S2. The loader command runs fifteen tests. Contracts runs forty-seven tests including four new exact-order tests.
4. Check consumed input hashes before treating results as applicable. The complete final integrated qualification runs only after Chief pins X, using S1's actual module exports; it is not replaced by this registration harness.

The component checks exercise all 52 field classifications, materialised defaults/provenance, process modes and listener plans, pilot shape/pairs, dependency completeness including nested recovery, exact huge revision comparisons/change detection, forwarded loader boundaries and redaction. Successful config validation is neither activation nor startup readiness. Full regression belongs to S5; no independent PASS is claimed.
