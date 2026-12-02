# A2-02 addressed production test map

| Case | Independent production-path control |
|---|---|
| T01 | actual A/E1 prepare including ordinary and nested recovery; explicit revoke1→2; retired1 refusal |
| T02 | independently valid B preflight; existing A port rejects B as RestartRequired; S5 proves zero B opens |
| T03 | after T02, revoke2→1 still denies; expected-current1 operation denies; later2→3 succeeds, proving current2 retained |
| T04 | independent missing-B variant verified; existing A port rejects it before B access; same retired-history controls remain |
| T05 | normal A/E2 prepare succeeds after both failed B attempts; no resolver-reset success is substituted |
| T06 | same-port31s cache hit, reload after original61s with no extension; ordinary version2 and separate version1; mandatory file-open trace |
| T07 | both recovery fields nested, recovery version2 separate; retired1 and2 denied after2→3; actual reload covers both dependency kinds |
| T08 | remaining dependency ports unavailable, complete_startup refuses, higher-version STATIC root change rejects, unavailable CAS/audit publishes nothing |

## Final received execution reconciliation

The preparation-stage pending status is superseded by S5's published execution:
`15f76fd7a3c750ee21c31fe6a05267f219c1d753`,
`evidence/stream-5/focused/r2/cases/A202-lifecycle/`.
Execution was performed by S5, not S3. S3 performed only read-only Git/hash/trace
reconciliation; no test, qualification or CI was rerun for this handoff.

Applicable combined source: `5ea7d559705d36c132706d2bafbe35579a091a76`, tree
`b6c88b29f7a08f45c95902fd7b4b1ef78d8c1bc6`. S5 records execution start at
`1d62b4a9dcdf601f9ed6c742067173facf946d94`; subsequent paths are metadata and a
read-only delivery guard. Rust inputs and runtime driver applicability are retained.
The S3 test blob equals source85d3156 exactly; the entire SecretResolver subtree,
including F01, equals baselinec190b68 exactly.

| Cases | Received actual support |
|---|---|
| T01 | Native assertions for A/E1 success, revoke1→2 and retired1 refusal passed |
| T02/T03 | Valid-B preflight passed; T02 span has zero B mentions/selections; native RestartRequired and current2/retired1 assertions passed |
| T04 | Missing-B preflight failed as expected; T04 span has zero B mentions/selections; old history assertions passed |
| T05 | A/E2 remained usable; native execution advanced into subsequent cache phases |
| T06 | Cache-hit span has zero ordinary/recovery selections; original-expiry span≈61.04s later selects both v1; ordinary v2 separately selected |
| T07 | Recovery v2 separately selected; v1 cache-isolation span has no selections; after revoke toE3 both v1 selected again; retired1/2 assertions passed |
| T08 | Native STATIC RestartRequired, unavailable CAS/audit, empty manager and no-READY assertions passed; S5 case reports ready=false |

Native result:1 passed/0 failed/0 ignored,61.58s. S5 records readonly roots and
actual secret-file UID10001. `RECEIVED_EXECUTION.json` contains exact phase counts,
source identities, binary hash and relevant received artifact hashes. All431
entries of S5 focused RESULT.artifact_hashes were verified against published Git
bytes; this is the explicitly bounded S3 verification count, not a relabeling of
Chief's broader444-hash integrity check.

This completes the S3 A2-02 acceptance handoff only. It grants no auditor verdict,
READY, full-CI completion or merge authorization. A2-01-T06 legacy CLI and the
already-running Chief full CI remain outside this handoff and were not touched.
