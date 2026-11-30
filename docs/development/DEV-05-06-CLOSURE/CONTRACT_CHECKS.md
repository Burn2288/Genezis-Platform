# S3 contract checks: exact DEV-06 X6

Engineering checks only. These probes do not constitute independent audit2,
DEV-06 audit1 approval, merge authorization or full Core readiness.

Candidate X6: `ec2534650b3b61b9c6fa7c281153ac7987bee980`, tree
`c7b66b4970b93c7e907778cf18e05d4d1dd427c1`.
Evidence branch starts at D6 `88bbec838000f2a39eebfb95d84ad554b3348327`.
External probe source: `950ca72b346ae26f35bb4965bb347cacf172d11f`, tree
`c29653836539393603a0957f1cb5ac0e29756529`.
No accepted implementation, frozen D2 or main files are changed.

## Method and reproduction

`evidence/contract-checks/run.py --source CLEAN_EXACT_X6_CHECKOUT --output NEW_DIRECTORY --cargo CARGO_1_85_0`
creates a standalone crate outside the candidate checkout. It links the exact
runtime/contracts through their public APIs and reuses the candidate lock inputs.
Set CARGO_HOME/RUSTUP_HOME to the local Rust1.85 installation as needed. Docker
must be available; the Dockerfile uses debian:bookworm-slim and the Rust-built
probe executable. It runs with networking disabled. First image pull/build needs
network access. TTL execution takes approximately62 seconds in two31-second
observations. No product clock override or expiry shortcut is used.

Public probes use specially constructed configuration mutations derived from the
frozen schema and a synthetic config fixture. Default expectations are read from
the actual frozen schema, rather than from implementation constants. All secret
contents and identifiers are explicitly synthetic. Runtime diagnostics/results
contain case IDs, durations and fixed errors, never exposed secret contents.

Snapshot mechanism probes compile the unchanged X6 `cell.rs`, `change.rs`,
`policy.rs` and `lifecycle.rs` by external path modules. They use those files'
existing cfg(test) Synthetic release/secret/authority ports solely to reach the
local mechanism. No synthetic adapter is inserted into the product or claimed
as working release custody, durable CAS, audit authority or actual startup. The
separate public-API probes exercise production unavailable release admission.

## Frozen D2 controls

| Group | Frozen requirement | Observation tested |
|---|---|---|
| C01 | BUILD_RUN_CONFIG §4; deployment-config config_version minimum1 | Exact decimal/exponent equality, >u64 revisions, huge compact exponents; noninteger/string/zero/negative refusal |
| C02 | §4 defaults/provenance; schema defaults | Every schema default materializes with Default provenance; file mode remains File and matching CLI assertion is separately tracked |
| C03 | §4 strict UTF8 JSON<=64KiB | Ordinary/decoded duplicate keys, unknown field, comments, trailing input, invalid UTF8, oversize and numeric string reject |
| C04 | §4 ordinary reference grammar; recovery schema patterns | Separate typed dependencies; nested recovery accepted, ordinary nesting refused; traversal/empty segments/version bounds denied |
| C05 | §3 parse→validate→release→secrets | Invalid config/mode stops before release; valid config with unavailable production release stops there |
| C06 | §4 nonlogging references/secret values | Ref Debug and loader diagnostics omit a synthetic marker and raw reference |
| C07 | §4 file mounted secrets | Actual UID10001 exact0600 ordinary/nested recovery files resolve through production open/resolve APIs |
| C08/C09 | §4 reference+version cache TTL60s | Existing value remains cached before60s; same-file changed contents are reloaded after60s, actual monotonic observations recorded |
| C10 | §4 explicit revoke immediately evicts/denies old epoch | Ordinary and recovery old epoch deny; new epoch rechecks bad file mode rather than using cache; retired epoch cannot reactivate |
| C11 | §4 keep previous snapshot on failure; §3 startup | Failed unavailable CAS/audit and static change preserve previous Arc; missing secrets fail; all remaining ports unavailable and complete_startup refuses |
| C12 | §4 hot update strictly greater version | Adjacent >u64 versions order correctly; mathematically equal representation is not increasing; effective version-only update has no hot changes |
| C14 | §4 secret values must not enter Debug/logs | Production resolved SecretValue, SecretRef and resolver Debug checked in a container process running UID10001; no synthetic contents/reference present |
| C13 | §4 atomic snapshot replacement | Four concurrent readers,500 publications, checksum invariant, old Arc unchanged and stale writer refusal; local synthetic authority only |

## Scope and gate limits

The matrix groups assertions; it is not a replacement for the full S2 regression,
254 ordinary tests, isolated startup suite, existing89 CLI cases or audit probes.
Successful local atomic publication is not proof of durable authoritative CAS.
Cached values are checked only inside the specified TTL and explicit epoch API;
this probe does not claim that revocation can retract copies already exposed to a
consumer. Full credential-consumer authority remains an external prerequisite.

An initial container attempt did not execute the product: Docker COPY preserved
no execute permission for /probe. The external Dockerfile was corrected with
`chmod 755 /probe`; the initial error is retained as infrastructure history. It
is not counted as a product contract discrepancy.

Final raw outputs and machine summary are in `evidence/contract-checks/results/`.
Any required first-audit/second-audit/owner merge gates remain separate decisions.

## Results

Fourteen contract groups completed: six public-API groups, three independent
snapshot mechanism tests, four actual-file TTL/revocation groups and one actual
service-UID resolved-value Debug group. All recorded command exits are0. The TTL
observations and exact counts are recorded in the machine summary and raw logs.
No product contract discrepancy was reproduced within these probes. This is a
bounded finding, not a claim that the entire implementation is defect-free.
The failed pre-execution infrastructure attempt is separately retained; it does
not change the fourteen completed control-group results.
