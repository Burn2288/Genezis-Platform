# DEV-07 ownership

All paths relative to repository. One physical editor. Engineers use separate branches dev/dev-07-stream-N from exact baseline06dd02ce55f27cd5c202ab285d6942adb286bc2a; Chief publishes bootstrap branch. No shared checkout mutation. No subagents/additional sessions. Full task ENGINEER_PROMPT.txt remains authoritative.

|Owner|Exclusive physical paths|
|---|---|
|S1|Cargo.toml,Cargo.lock,crates/runtime/Cargo.toml,apps/core/Cargo.toml,crates/runtime/src/lib.rs,crates/runtime/src/postgres/mod.rs,crates/runtime/src/postgres/connection.rs,crates/runtime/src/postgres/connection_tests.rs|
|S2|migrations/phase0.sql,crates/runtime/src/postgres/inspection.rs,crates/runtime/src/postgres/inspection_tests.rs|
|S3|crates/runtime/src/postgres/migration.rs,crates/runtime/src/postgres/migration_tests.rs|
|S4|crates/runtime/src/config_snapshot/lifecycle.rs,crates/runtime/src/config_snapshot/lifecycle_tests.rs,crates/runtime/src/config_snapshot/mod.rs,crates/runtime/src/effective_config.rs only narrowly needed accessors,crates/runtime/src/installed_release_verifier/mod.rs only verified metadata seam,apps/core/src/main.rs,crates/runtime/src/postgres/startup.rs|
|S5|crates/runtime/tests/dev07_*.rs,docs/development/DEV-07/qualification/**,docs/development/DEV-07/fixtures/**,new .github/workflows/dev07-*.yml qualification control; do not modify legacy drivers/expectations|
|EachSn|docs/development/DEV-07/stream-N/** and evidence/stream-N/**|
|Chief|AGENTS.md,all DEV07 master documents,source/delivery/integration/control pinning and CI dispatch,final hashes/matrix/reports; no engineering file changes without explicit editor reassignment|

If another path is essential, request a specific reassignment before editing. S1 alone handles lock and manifests. S4 must consume S1/S2/S3 seams, not duplicate adapters. S5 consumes interfaces and only adds isolated harness paths, not positive production authority. Streams send first normative inventory/seam proposal before production edits; Chief confirms shared exact API within this same full DEV07 assignment.

## S4 verified metadata ownership extension — Chief decision

S4 is the sole editor of crates/contracts/src/release_manifest/mod.rs, crates/runtime/src/release_integrity/mod.rs and crates/runtime/src/release_verification/mod.rs, narrowly to retain already validated exact schema bounds, canonical plan and complete numbered SQL bytes/checksum inventory through the existing closed verified-result chain. Existing schemas/verification/authorization rules and tests remain unchanged. No reread of candidate files. No other stream edits these paths. S4 also owns new postgres/startup.rs as already assigned.

## S1 minimal SQLx upstream API patch ownership — Chief decision

S1 alone owns vendor/sqlx-core/** and vendor/sqlx-postgres/** plus existingCargo rootpatch entries. Exact0.8.3 registry inputs are retained with tarballSHA256/licenses/provenance and narrow reviewed patchmanifest/diff. This is explicitly a local source patchrevision, not unmodified upstream0.8.3. No newdriver/coordinate/version. Two justified differences only: exclusive provisionedCAroots whenexplicitCAconfigured, and additive genuinelyenvironment-free/no-pgpass/no-home/osusername PgConnectOptions constructor for ouradapter. No unsafe processenvironment mutation/secondTCPpin/custominsecureTLSverifier. Patched exactsource becomes qualifiedX7inputs; all qualification/audits must cover it.

## S4 necessary old-test fixture adaptation — Chief decision

S4alonealsoownscrates/runtime/src/installed_release_verifier/tests.rs narrowly to adapt testverified_identity_is_exact_internal_and_debug_is_redacted to new requiredprivate metadatafields. Preserveexacttestname,assertionsforUnicode/exactdeploymentID,DebugandprettyDebugredaction,andpublic/unitreturningsignatures. Supply newreleasefieldthroughactualexistingverifiedsyntheticfixture chain,not productionconstructor/fakepublictoken;selected_manifesttestpathnonsecret. This is setup/coveragepreservation,not weakenedexpectedresult;publishexactbefore/aftermappingandtargetedtestlog. Nootheracceptedtestexpectationchangesauthorized. Ownershipgap causingE0063isresolvedbythisexplicitassignment.

## Chief final qualification control ownership after S5 handoff

S5 delivered final source `5119f49dcf193974d2f6ace4b54fd06c39bd9e9b` and evidence `8bce134ac32a2d93b365cd95404c9c24c8c4081c`. With that handoff complete, Chief alone finalizes `.github/workflows/dev07-qualification.yml` and the external frozen binding/control branch. The remaining narrow control work clears Python optimization/module search and Rust override environment, binds checkout to the exact workflow SHA and checks source checkout cleanliness before execution. This happens before X7 freeze and the first full qualification. S5 no longer edits this physical workflow. Ownership of all other harness and product paths remains as assigned. No new engineering stream, session or auditor is created.
