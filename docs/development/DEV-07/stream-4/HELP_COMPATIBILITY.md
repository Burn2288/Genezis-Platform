# S4 — narrow HELP compatibility correction

Exact original X7 `bd5757b3c60ff042a54d7b6fafef45d80116d77c` / tree `2286d84da91e66f076c9b5d766446d55cf8ee1cf` is preserved, as is failed CI46912365618.

Source `d790ce700f48088672c6ed8b09780076f52fad8d` / tree `9fc0b3d12fd964f46f2b5fbd759bca1038cb862b`, direct child of exact X7. Branch `dev/dev-07-stream-4-help-fix`. Only the last HELP line changes to `Listeners, application admission and readiness are not implemented.\n`. All other bytes of main.rs and all other source-tree entries are identical. Serve behavior is unchanged.

Executed only `/tmp/s4-cargo/bin/cargo +1.85.0 test --locked -p genezis-core --test cli help_and_version_are_information_only`, with recorded CARGO_HOME/RUSTUP_HOME/CARGO_TARGET_DIR. **1 passed,0 failed,6 filtered out,exit0.** The old apps/core/tests/cli.rs and its expectations are byte-identical; no ignore or assertion change. Raw stdout/stderr, argv/env/exit, SHA256, exact source diff and source/tree binding: `../evidence/stream-4/help-compatibility/RESULT.json` and sibling files. Existing vendor/runtime warnings remain in raw stderr; they did not fail this test.

No previous successful12realstartup or other completed checks were repeated. No fullCI dispatched. This report grants no full qualification or audit result. Chief integrates this source with the S5 collector correction and freezes the next candidate. Main/frozenD2/DEV08 unchanged. Prior S4 sourceb9fa9ae and evidence44ea88b remain untouched.

S4 narrow correction: ████████████████████ **100%**. Source, targeted test and separate evidence complete; own blockers none. Stop after this handoff.
