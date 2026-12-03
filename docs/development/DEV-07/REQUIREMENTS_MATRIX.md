# DEV-07 initial coverage matrix

Exact cases refined by each owner and S5 after normative review; all executions initially NOT_RUN. Final granular machine rows must bind source commit/tree, commands and raw exits, simulation and evidence, not merely aggregate labels.

|ID|Scope|Normative source|Expected|Actual|Exit|Evidence|Source|Simulation|
|---|---|---|---|---|---|---|---|---|
|DEV07-A|Dependency/clean locked build|BUILD_RUN_CONFIG.md §§1–2|Exact pins, clean build/test on1.85.0, lock only necessary changes|NOT_RUN|NOT_RUN|Pending|NOT_QUALIFIED|No mock credit for DB semantics|
|DEV07-B|Real connection|BUILD_RUN_CONFIG.md §§3–4|Actual PG16.8 using existing resolved secret and strict TLS|NOT_RUN|NOT_RUN|Pending|NOT_QUALIFIED|No mock credit for DB semantics|
|DEV07-C|Connection denials|BUILD_RUN_CONFIG.md §3|Unavailable/invalid credential/wrong target fail safely|NOT_RUN|NOT_RUN|Pending|NOT_QUALIFIED|No mock credit for DB semantics|
|DEV07-D|TLS/server identity|OPERATIONAL_STORAGE.md §Exact installer and maintenance credential inputs|Valid trust/SAN accepted; wrong CA/identity/missing trust denied|NOT_RUN|NOT_RUN|Pending|NOT_QUALIFIED|No mock credit for DB semantics|
|DEV07-E|Roles/privileges|OPERATIONAL_STORAGE.md §Exact installer and maintenance credential inputs|Actual catalog privileges enforce three profiles; overprivileged roles denied|NOT_RUN|NOT_RUN|Pending|NOT_QUALIFIED|No mock credit for DB semantics|
|DEV07-F|Phase0 artifact|OPERATIONAL_STORAGE.md §Blank-DB phase zero and installation protocol; RELEASE_TRUST.md|Exact eight-table SQL; checksum actual bytes bound to release|NOT_RUN|NOT_RUN|Pending|NOT_QUALIFIED|No mock credit for DB semantics|
|DEV07-G|Actual phase0 creation|OPERATIONAL_STORAGE.md §Design DDL constraints|Eight tables in isolated harness only, not installation authority|NOT_RUN|NOT_RUN|Pending|NOT_QUALIFIED|No mock credit for DB semantics|
|DEV07-H|Constraints/phase0 rollback|OPERATIONAL_STORAGE.md §Design DDL constraints|PK/FK/UNIQUE/CHECK and whole transaction rollback on error|NOT_RUN|NOT_RUN|Pending|NOT_QUALIFIED|No mock credit for DB semantics|
|DEV07-I|Schema compatibility|BUILD_RUN_CONFIG.md §6|Schema0 NOT_READY, accepted boundaries, incompatible denied|NOT_RUN|NOT_RUN|Pending|NOT_QUALIFIED|No mock credit for DB semantics|
|DEV07-J|Migration ledger|BUILD_RUN_CONFIG.md §6|Detect gaps/duplicates/unknown/checksum drift/version mismatch|NOT_RUN|NOT_RUN|Pending|NOT_QUALIFIED|No mock credit for DB semantics|
|DEV07-K|Migration state|BUILD_RUN_CONFIG.md §6|In-progress/stale/contradictory state never blind success|NOT_RUN|NOT_RUN|Pending|NOT_QUALIFIED|No mock credit for DB semantics|
|DEV07-L|Deployment-scoped lock|BUILD_RUN_CONFIG.md §6|Actual contention, separate deployment/lane,30s timeout|NOT_RUN|NOT_RUN|Pending|NOT_QUALIFIED|No mock credit for DB semantics|
|DEV07-M|Transactional operation|BUILD_RUN_CONFIG.md §6|SQL+success row atomically committed; errors roll back; production unauthorized closed|NOT_RUN|NOT_RUN|Pending|NOT_QUALIFIED|No mock credit for DB semantics|
|DEV07-N|Nontransactional rejection|BUILD_RUN_CONFIG.md §6|Nontransactional operations denied|NOT_RUN|NOT_RUN|Pending|NOT_QUALIFIED|No mock credit for DB semantics|
|DEV07-O|Startup ordering|BUILD_RUN_CONFIG.md §3; DEV06R2|Release/deployment before secrets before DB before ledger; missing authority NOT_READY|NOT_RUN|NOT_RUN|Pending|NOT_QUALIFIED|No mock credit for DB semantics|
|DEV07-P|No implicit effects|BUILD_RUN_CONFIG.md §§3,6,9|No implicit migration/admission/listeners/READY/CAS/audit grant|NOT_RUN|NOT_RUN|Pending|NOT_QUALIFIED|No mock credit for DB semantics|
|DEV07-Q|Safe diagnostics/evidence|OP_SECURITY.md; BUILD_RUN_CONFIG.md §4|No DSN/password/private certificates/query secrets in logs or outputs|NOT_RUN|NOT_RUN|Pending|NOT_QUALIFIED|No mock credit for DB semantics|
|DEV07-R|Full prior regression|DEV07 ENGINEER_PROMPT.txt §12|Retain257ordinary+5isolatednames/17executions/35+14rows/89CLI/9audit/31extra/66/35/151/12/86/106/49|NOT_RUN|NOT_RUN|Pending|NOT_QUALIFIED|No mock credit for DB semantics|
