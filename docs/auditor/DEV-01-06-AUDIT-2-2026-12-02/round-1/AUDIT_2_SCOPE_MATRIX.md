# Exact candidate scope and dispositions

The frozen subject is `5652009cef9e0d66d74512387ded8331736a42de` / `046137e134def3af7785b6a9f917f03c0bd7012a`. [The independent scope check](evidence/SCOPE_CHECK.json) records the historical subjects, actual and ledger path lists, and the 12 normative blob and SHA-256 bindings. The DEV-06 ledger is historical. Its current delta is the one R1 test file.

| Scope | Requirements and current source examined | Later scope paths | Disposition |
|---|---|---:|---|
| DEV-01 | BUILD_RUN_CONFIG §§1–5, common and deployment configuration schemas. Workspace and toolchain pins, `contracts/src/lib.rs`, `positive_integer.rs`, runtime `config/{mod,parse,validate}.rs`, CLI entry. Exact decimal versions, closed load, provenance, process modes and origin comparison. | 17 | Withheld pending full clause-by-clause and changed-file dispositions |
| DEV-02 | RELEASE_TRUST trusted approval and release authorization/issuer registry schemas. `release_authorization/{mod,time}.rs` object checks, exact signed numbers, external revision floor, scope construction, signature check and full-fraction/leap time. | 3 | Withheld pending full clause-by-clause and changed-file dispositions |
| DEV-03 | BUILD_RUN_CONFIG §§2 and 6, RELEASE_TRUST digest/plan, release manifest schema. `release_manifest/{mod,json}.rs`, `release_integrity/mod.rs` and `release_verification/mod.rs`. Exact number canonicalization, selected bytes, layout, path policy, vendor/asset/phase0 digest, and migration ordering. | 4 | Withheld pending full clause-by-clause and changed-file dispositions |
| DEV-04 | DEV-04 README, R1 path exclusion and RELEASE_TRUST snapshot constraints. `release_filesystem/mod.rs` and `release_filesystem_verification/mod.rs`. Pinned traversal/procfs/type/read checks, directory exclusions and one owned snapshot. Caller establishes provenance. | 3 | Withheld pending full clause-by-clause and changed-file dispositions |
| DEV-05 | DEV-05 criteria N01–N18 and R1 custody/object/revision/time conditions. `installed_release_context.rs`, `installed_release_verifier/{mod,time}.rs`, CLI. Independent selection, registry protection and final time recheck. | 0 | Withheld pending full clause-by-clause dispositions |
| DEV-06 | BUILD_RUN_CONFIG §§3–5 and 9, DEV-06 prompt §§7–8, criteria, requirements and API seams. `effective_config.rs`, `secret_resolver/{mod,linux}.rs`, `config_snapshot/{lifecycle,change,cell,policy}.rs`. Secret custody, TTL, revocation, snapshot publication and unavailable ports. | 1 test | Findings open |
| Composition | ReleaseAuthorization → selected snapshot → Linux filesystem → installed verifier → configuration lifecycle → secret resolver and unavailable downstream ports. | See all rows | Findings open |

Withheld rows have concrete source review observations in the report. They carry no Audit 2 PASS and do not alter the Chief Auditor's historical dispositions.
