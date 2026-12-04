# Bounded DEV10 metadata admission correction

The original X10 discovery and delivery bba5062d remain immutable. No fresh compile, listing, product body, freeze or full CI is authorized by this correction. Chief selects the final X10r.

## Exact failure and mapping

The original traceback reaches DEV09 `baseline`, which anchors both H8 bytes and current bytes to H8 program pins. The only approved exception is `crates/runtime/src/postgres/unit_of_work.rs`: H8 `3bc87d5bd23a82f466fd85f2f1be389467006e9e` and H9 `727ee179efd78ce10e06d18e231d5b44d88e395a` SHA256 `f77358e6e3e5d2b5c58eb0bbe0da89336e9fa9958a94c9e95621d5b65f8ab7b9` map to Chief reviewed commit `158a6ac7633d8305b51744f65b71ed0454090d22` SHA256 `e58cd6f607a6fc61f72fdbb1598d1030729fa59d0a4e8303aa2699c136697bff`. D10-09 and the native contract review this closed commit_session -> identical commit_bound route. The mapping checks both anchors, exact Source/worktree/review bytes, actual reviewed Git blob delta and native-contract route hash.

`dev10_metadata_pins.install_baseline` clones only the immutable DEV09 metadata baseline callable with a private sha binding translating exactly the reviewed byte string for the historical comparison. Every original assertion executes. Returned baseline pins remain the original H8 pins. All other SHA checks remain unchanged; actual new DEV08 program pins report the current hash. Shared hashlib, fixtures, validators and old program bytes are untouched. All importing DEV09 baseline consumers receive the same callable, including receipt/proposal/run/collect.

The explicit new nested metadata launcher installs that same mapping in the DEV09 -> DEV08 subprocess before invoking the unchanged DEV08 runner. A module-local subprocess facade routes only that exact inherited adapter command, preserving the actual new argv in its existing log; a bounded command metadata adapter accepts only the new exact launcher and applies the complete original shape/path check to its inherited equivalent. Other child processes and semantic validators are unchanged. No launcher was executed during the metadata preflight.

## Inventory applicability

`derive_inventory` requires the original discovery SHA256 `7150f5f8862f46e786d67e4cd01c111f4c1425cd0eb8b0f9080eea02999054be`, execution Source `31b335db4ed10e850f514368142e0db23940e24a`, tree `c254bab6f595387d7e1392db6a58e0a592fbd9a2`, and retains original raw inventory as exact UTF8. Only a finite list of these new DEV10 Python metadata files and this document may differ. The proof includes the complete binary Git diff, entry delta, and identical-entry count/digest for EVERY other tracked input. Rust/Toml/lock/toolchain/vendor/build scripts/workflow and original listings/counters/binary hashes therefore remain identical. No deletion, unrelated documentation or arbitrary Python modification is accepted. `fresh_compile=false`; no relabelling of execution Source.

The full binding retains the applicability wrapper; the inherited binding retains execution Source/tree/original SHA and complete applicability proof alongside the applicable Source. Canonical admission independently regenerates the proof. Original raw files are never rewritten.

## Remaining blocker

The metadata-only composed proposal advances past CHANGED_OLD_PROGRAM, then fails unchanged DEV08 `OWNER_CFG_ALIGNMENT_REQUIRED_FOR_LEGACY_ISOLATED_NAMES`: the actual current feature inventory contains additional ignored tests beyond the exact old isolated_names list. No filtering, dropped names, fake counter or expectation weakening is applied. Chief must coordinate that separate admission issue; this correction does not claim PROPOSED_NOT_FROZEN, Q10, product PASS or full-CI readiness.

achieved_level=NONE; production_ready=false.
