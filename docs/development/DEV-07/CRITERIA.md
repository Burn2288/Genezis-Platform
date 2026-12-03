# DEV-07 acceptance

Every A–R group must have actual evidence. Counts are coverage-derived; engineering and independent audits remain separate. No NOT_RUN/BLOCKED may be labelled PASS. The final row-level machine record includes requirement_id,normative_source,scope,expected,actual,exit_status,evidence_path,source_commit,source_tree,simulation.

- DEV07-A: Dependency/clean locked build. Exact pins, clean build/test on1.85.0, lock only necessary changes. Source: BUILD_RUN_CONFIG.md §§1–2.
- DEV07-B: Real connection. Actual PG16.8 using existing resolved secret and strict TLS. Source: BUILD_RUN_CONFIG.md §§3–4.
- DEV07-C: Connection denials. Unavailable/invalid credential/wrong target fail safely. Source: BUILD_RUN_CONFIG.md §3.
- DEV07-D: TLS/server identity. Valid trust/SAN accepted; wrong CA/identity/missing trust denied. Source: OPERATIONAL_STORAGE.md §Exact installer and maintenance credential inputs.
- DEV07-E: Roles/privileges. Actual catalog privileges enforce three profiles; overprivileged roles denied. Source: OPERATIONAL_STORAGE.md §Exact installer and maintenance credential inputs.
- DEV07-F: Phase0 artifact. Exact eight-table SQL; checksum actual bytes bound to release. Source: OPERATIONAL_STORAGE.md §Blank-DB phase zero and installation protocol; RELEASE_TRUST.md.
- DEV07-G: Actual phase0 creation. Eight tables in isolated harness only, not installation authority. Source: OPERATIONAL_STORAGE.md §Design DDL constraints.
- DEV07-H: Constraints/phase0 rollback. PK/FK/UNIQUE/CHECK and whole transaction rollback on error. Source: OPERATIONAL_STORAGE.md §Design DDL constraints.
- DEV07-I: Schema compatibility. Schema0 NOT_READY, accepted boundaries, incompatible denied. Source: BUILD_RUN_CONFIG.md §6.
- DEV07-J: Migration ledger. Detect gaps/duplicates/unknown/checksum drift/version mismatch. Source: BUILD_RUN_CONFIG.md §6.
- DEV07-K: Migration state. In-progress/stale/contradictory state never blind success. Source: BUILD_RUN_CONFIG.md §6.
- DEV07-L: Deployment-scoped lock. Actual contention, separate deployment/lane,30s timeout. Source: BUILD_RUN_CONFIG.md §6.
- DEV07-M: Transactional operation. SQL+success row atomically committed; errors roll back; production unauthorized closed. Source: BUILD_RUN_CONFIG.md §6.
- DEV07-N: Nontransactional rejection. Nontransactional operations denied. Source: BUILD_RUN_CONFIG.md §6.
- DEV07-O: Startup ordering. Release/deployment before secrets before DB before ledger; missing authority NOT_READY. Source: BUILD_RUN_CONFIG.md §3; DEV06R2.
- DEV07-P: No implicit effects. No implicit migration/admission/listeners/READY/CAS/audit grant. Source: BUILD_RUN_CONFIG.md §§3,6,9.
- DEV07-Q: Safe diagnostics/evidence. No DSN/password/private certificates/query secrets in logs or outputs. Source: OP_SECURITY.md; BUILD_RUN_CONFIG.md §4.
- DEV07-R: Full prior regression. Retain257ordinary+5isolatednames/17executions/35+14rows/89CLI/9audit/31extra/66/35/151/12/86/106/49. Source: DEV07 ENGINEER_PROMPT.txt §12.
