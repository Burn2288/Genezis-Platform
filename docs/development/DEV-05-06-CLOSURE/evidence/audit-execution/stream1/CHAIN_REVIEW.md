# S1 — source chain review, 2026-12-01 Europe/Kiev

Subject M `4c3f0cfe2bc5d3f4eca2a25d5696fc051088b96d`, tree `6e463651be01d19db030affff3b3eef8b977489a`. Qualified source X6 `ec2534650b3b61b9c6fa7c281153ac7987bee980`, tree `c7b66b4970b93c7e907778cf18e05d4d1dd427c1`.

**SOURCE_CHAIN_REVIEW_COMPLETE_NOT_INDEPENDENT_AUDIT.** No full suite, product, Docker, auditor or merge was launched. No blocking source-chain defect identified within the review coverage. This is not a prediction that a fresh execution will succeed and not a PASS of DEV06 or audit2.

## Actual chain and source binding

The complete text of nine orchestration runners was read: DEV06 → DEV05/R1 → DEV05 → DEV04/R1 → DEV04 → DEV03/R1 → DEV03 → DEV02/R1 → DEV02. The final DEV02 runner creates a fresh exact Git archive and target and builds/tests the current source with Cargo/Rust 1.85.0 and `--locked`; legacy packages are not substituted for the current product. Each enclosing runner checks child exit and completion status, then executes its added probes. Seven `regression` components from DEV06's `legacy` output reach the archive created by DEV02; the hardcoded roots agree across the chain.

The full M workflow and original M collector were read, as were DEV06 isolated drivers, fixture generator, privacy guard/selfcheck, requirement matrix and Rust integration program; DEV05 custody/suite/generator; DEV05/R1 extra driver, mutation fragment and augmenter; source/preparation/delivery helpers. Historical auditor `probes.py` was also read during the earlier assigned correction review and remains source-bound. `INPUT_HASHES.json` inventories 73 source/support inputs and verifies that all X6 inputs included there remain byte-identical at M. Python inputs parse successfully. Hash inventory is broader than semantic review: it does **not** claim a new line-by-line semantic audit of every historical Rust probe, saved fixture or product function.

Workflow checkout pins source X6/tree and checks control checkout against `github.workflow_sha`. It unsets optimization/import/build override variables, installs 1.85.0 and Python3.12 and creates signing venv with copies. Signing versions are checked against exact requirements before execution. Git history is available for nested `git show`, archive and ancestry checks. The outer runner verifies checker bytes, frozen D2, unchanged historical checker inputs, and ultimately every extracted source blob/type/mode and absence of extra objects. Nested scripts written from Git blobs require no local package imports; DEV06 sibling imports are from the checked source script directory. `qualification_matrix` and `privacy` are source-pinned.

## Expected outcomes, no-skip and false PASS checks

Every required command must have its expected exit, including deliberate CLI64 cases and baseline mismatch handling confined to explicit baseline modes. Final mode requires no mismatch. Parent success alone is insufficient: counts and raw successful names are reconciled. The required 209 historical tests remain present; discovered ordinary tests must actually appear in successful execution output. Three isolated tests are intentionally ignored by ordinary Cargo execution and are then explicitly run by exact test name. Their transcripts must contain one successful test, not a zero-test filtered result. Collector independently expects 254 ordinary, 257 discovered, 3 isolated and 5 startup cases.

Resolver tests run in real Docker UID10001/0600 fixtures with a real child mount; no network, read-only consumer mounts and no capabilities. The 60-second TTL uses actual elapsed time and an external fixture writer. Startup component tests use the real installed verifier/custody and signed generated material while keeping downstream production authority unavailable; they are explicitly component tests, not the installed CLI qualification. Installed CLI qualification separately executes the pinned trusted binary in real custody containers. Trace checks reject unexpected executable/network/write activity and candidate execution. Missing Docker/kernel/tool capabilities fail or return UNAVAILABLE; they are not converted into successful skips.

Fresh signing material derives from recorded current container UTC. Test-only delay is external strace injection, not a product clock override. Parent/child timeouts fail closed; cold builds, Docker/apt availability or a slow host can still prevent completion. Mutable apt availability is not a source-integrity guarantee or a promise of bitwise reproduction.

## Publication boundary

Original M collector requires GitHub push execution on the auditor-approved branch, exact clean source/tree, D6 tree and X→D preservation. It validates 1435 unique normalized relative allowlist paths, regular contained files, source entry equality, counts/raw names and expected exits; staged raw hashes must match output hashes. Only the staged directory is uploaded. Known synthetic private bytes are inspected before staging or hashing candidate output. Missing/blocked outputs and validation failures retain incomplete status and return nonzero. `if: always()` may upload incomplete diagnostic evidence, but it does not turn a failed replay into semantic PASS. Workflow context explicitly denies audit2/merge authority.

No new S2 collector was authored or reviewed here; a replacement needs its own exact source/hash review. Report records are separate from immutable M. No self-referential delivery SHA is embedded; report commit/tree are supplied externally.

## Findings and minimal scope

**CHAIN-N1 — nonblocking timing reliability.** `check_secret_environment.py` submits the rotation container before launching the reader. `secret_environment.py rotate` waits five seconds, but there is no acknowledgement of the reader's initial read. If reader startup is delayed past that interval, the initial BEFORE assertion fails. This is fail-closed and cannot yield false PASS. Minimal optional repair is a test-only initial-read handshake before rotation, retaining the real 60-second TTL and all product code. Do not silently modify X6/M; any repair needs separate reviewed checker provenance.

**CHAIN-N2 — declared privacy coverage.** The guard covers known raw fixture values and prefix, not every transformation or unknown secret. This limitation is already documented in source; it is not universal confidentiality proof. New collector/redaction review remains S2's responsibility.

No blocker is claimed without an executable reproducer. No full replay was performed. The timing finding is a source-derived scheduling condition, not an observed failure of this environment.

## Authorship and independence

S1 authored DEV06 loader accessors/CLI assertion, module exports, earlier dependency/lock maintenance and closure Git-integrity evidence. These overlap product/build inputs under review. Available session history does not show S1 authoring the historical full-qualification runners, and no independent authorship attestation is inferred from shared Git identity. S1 is not author of S2 collector. This engineering source review must not be represented as independent audit1/audit2 or self-review-free acceptance.

Only `docs/development/DEV-05-06-CLOSURE/evidence/audit-execution/stream1/` is modified. M, X6, D2, main and qualified code remain unchanged. After publication: stop; no DEV07.
