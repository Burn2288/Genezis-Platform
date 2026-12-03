# S5 addendum — POSIX Git object path

Chief observed that Windows `str(Path(...))` produced backslashes in `git show source:path`. The read-only collector now uses `(R2/'fixtures/r2_cases.json').as_posix()`. This is the only program change; all source/tree and fact assertions remain unchanged.

The corrected collector verified the previous exact actual subject `d9525e55db67fd1f027d073d3910dd3115b40a03` / tree `f71a78f933afeb4fc3f988559e3ca46673ee61e9`: 8 signed cases / 19 invocations. All 14 tamper variants remain rejected, including wrong-startup-id. These read-only runs occurred on Linux; PureWindowsPath POSIX serialization was checked locally. Actual Windows execution remains Chief's verification.

New guarded output and hashes: `docs/development/DEV-07/CORRECTION-R2/evidence/stream-5/posix-git-path/`. The prior evidence package was rechecked: 639 exact files / 638 hashes, unchanged. Prior handoff is unchanged. No native test or full CI was rerun.

Chief must regenerate the consumed collector hash when freezing final source/control. The prior 38-program / 6,230-output proposal remains historical evidence and is not relabelled as matching this later collector. This correction does not change the finite output policy or historical 286 ordinary / 136 isolated requirements. No product, main, D2 or DEV08 changes.
