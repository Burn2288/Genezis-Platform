# DEV-07-CORRECTION-R2 — S5 SOURCE_HANDOFF

S5 targeted implementation and evidence publication are complete. This is an engineering handoff for Chief source/control freeze and subsequent cold qualification. It does not declare READY or independent audit PASS. No completed native test was rerun during packaging; full CI and historical T01 were not run.

## Exact Git roles

| Role | Commit | Tree |
| --- | --- | --- |
| S5 implementation, strict collector included | `41c5bb5ff2ef7713ff469ec1caf88f4a781cfc58` | `182189ed26771cdb3065560ef63f14875d6fe40b` |
| Guarded evidence carrier | `a41599dc5468aee5438b6e170b04ee026037a54e` | `ae4d02439ba756c223ccc450e3bc6377d43206f6` |
| Final temporary composition; not qualified source | `6c980cc181dfaca8c9a54230a3df811a83772ca9` | `eb0b4c2d0b156095e9c775985148f9e74dca7a56` |
| Actual signed 8-case matrix and initial rollback | `d9525e55db67fd1f027d073d3910dd3115b40a03` | `f71a78f933afeb4fc3f988559e3ca46673ee61e9` |
| Actual enhanced rollback with PostgreSQL error capture | `f707d4c5be45dc70a0ddcf933b1c2ae08a772cbf` | `8964c08668db464940f3559b5d6f06b1e5173d4f` |

S3 implementation `9f814a9296ee0c9cbcbc2b4ea93ba0df6a300a23` and final owner handoff `ac4dc91063e877e8112e4c7a51f6887923fcbb6c` have identical migration production/test blobs in this composition. All 38 pinned consumed programs match the S5 implementation bytes. Chief integrated source `b31bce275630af12803aca0024f292c6a17f00eb` is not claimed as an actual execution subject of this package.

`SOURCE_APPLICABILITY.json` enumerates byte-identical product/native/SQL inputs and every later changed path. Later strict collector, diagnostic mapping mode and wrapper changes are not retroactively attributed to earlier executions. The final temporary composition manifest records every tracked input's mode, type, blob and SHA256 (17,739 files).

## Actual results and bounded meaning

Eight signed SQL admission cases passed in 19 native invocations on actual PostgreSQL 16.8: table63, table64, column63, column64, duplicate tables, duplicate columns, multiple primary keys, and supported types. Accepted cases prove actual untruncated catalog byte lengths, signed ledger checksum, same database identity and startup PrerequisitesVerified/DatabaseAuthorityUnavailable. Refusals prove unchanged full catalog/constraints/ledger state. Raw native output and syscalls remain attached.

M-rollback preserves the existing `SqlFailed` assertion and original ledger0/first-table-absent proof. Operator setup precreates only SECOND; FIRST is created inside the transaction. Raw PostgreSQL output records `relation "dev07_fixture_second" already exists`; rollback removes FIRST and ledger changes and preserves the preexisting SECOND including catalog identity. The enhanced run has complete error capture. The earlier run predates this diagnostic capture and explicitly lacks only its two error-log stream files.

Fresh old/new signed mapping verifies Ed25519 signatures, manifest and plan bindings and equality of the new signed SQL checksum to the actual executed checksum. Fresh mapping signatures are not represented as historical CI signatures; historical T01 was not replayed.

The final read-only collector accepts the actual 8/19 package. Fourteen tamper variants are rejected, including wrong-startup-id; selfchecks do not reexecute product tests. Final full-wrapper output policy is finite: 6,230 success paths and 38 consumed program hashes. Existing DEV06 `r2/` remains distinct from `sql-admission-r2/`.

Discovery only: default 298 = 289 ordinary + 9 ignored; feature 300 = 289 ordinary + 11 ignored. The old 286 ordinary Counter and exact 11 isolated names are retained; three new ordinary names are S3 tests. The sealed previous R1 inventory retains 136 isolated invocations, including 21 R1 cases / 60 calls. Final collection subtracts validated R2 calls and requires exact previous per-name counts. Discovery is not a claim that 289 ordinary tests executed here. The old 68 A–R / 66 cases and other preserved closure requirements remain pinned; full cold regression qualification is pending Chief.

## Evidence and integrity

All published evidence lives under `docs/development/DEV-07/CORRECTION-R2/evidence/stream-5/targeted/`. `HASHES.json` covers exactly 638 other files; package total 639, no missing/extra file. Every byte passed Guard before persistence and hashing. Private material, credentials, signing keys, binaries and scratch source are excluded. Dynamic private-value guarding was performed by the original run; packaging repeats the static fail-closed guard.

- `targeted-01/`: complete finite matrix raw output, commands, timings, signed public bindings, source/tree and cleanup.
- `rollback-01/`, `rollback-02/`: both actual mapping runs, source/tree, native assertions, full catalog proof and cleanup; latter includes actual PostgreSQL error.
- `observations/`: build/discovery output, strict collector and 14-case selfcheck, fresh signed mapping, source provenance and final freeze proposal.
- `PACKAGE_SCOPE.json`, `SOURCE_APPLICABILITY.json`, `COMPOSED_GIT_INPUT_MANIFEST.json`: exact roles and applicability.
- `cleanup-now/`: read-only final Docker inventory: no containers or volumes; only bridge/host/none networks. Original run receipts prove owned-resource and private-staging cleanup.

## Chief continuation

Existing branch: `dev/dev-07-r2-stream-5`. Integrate `41c5bb5f` after the already integrated `d67a1861`, then evidence and this handoff. Evidence/report commits add no consumed program changes. Freeze exact final integrated source/tree and control before Chief cold qualification. The supplied proposal is PROPOSED_REQUIRES_CHIEF_FREEZE and names the temporary composition, so Chief must regenerate/bind it to the final integrated source. S5 has not edited Chief workflow/control, main or frozen D2, and has not initiated DEV08 or new AI sessions.

R2 progress remains last confirmed 0 until Chief acceptance. For Chief review only, the completed scope baseline, implementation and targeted acceptance support a proposed 60 (10+25+25); qualification 30 and delivery 10 remain pending. `achieved_level=NONE`, `production_ready=false`.
