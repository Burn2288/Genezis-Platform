# S4 DEV-07 — normative readback and acceptance plan

## Norm -> concrete integration obligation

| Source | Readback / required behavior |
|---|---|
| BUILD_RUN_CONFIG §§1,3 | Rust1.85 edition2024, PostgreSQL16.8, sqlx0.8.3/Tokio1.43/rustls0.23.23. Keep parse/validate -> installed release -> exact deployment binding -> required secret resolver -> DB TLS -> schema/migration -> future authority order. Unknown flags64, invalid config78, unavailable dependency30s/69, no HTTP/startup activation beyond this package. |
| BUILD_RUN_CONFIG §§4,9 | database_ref/secrets_root STATIC. Preserve A202 resolver binding and all retired history. No DB secret in argv/env/output. ConfigRevision activation/audit/CAS remain unavailable. |
| BUILD_RUN_CONFIG §6, RELEASE_TRUST §§1–6 | Current signed installed release supplies schema min/max and actual selected plan/phase0 checksum. Empty DB schema0 never serves. Positive sequence1 is not phase0. In-progress, gap, unknown row, drift or incompatible schema closes startup. No implicit migrate/DDL or stale authorization replay. No second untrusted manifest read. |
| 03_ARCHITECTURE; 09_DATA | One primary PostgreSQL, existing modular monolith/composition root, no second adapter/DB implementation. Exact opaque IDs and deployment scopes retained. Product UOW/modules/idempotency outside this package. |
| OPERATIONAL_STORAGE inventory/DDL | schema_migrations is positive sequence, immutable checksums, transactional completion; bootstrap_metadata is deployment-scoped with explicit state. Eight phase0 operational tables only, artifact belongs S2. Installation/maintenance permissions do not become runtime/tenant authority. |
| operational-records.schema.json | SchemaMigration statuses APPLIED/IN_PROGRESS and UTC timestamps; BootstrapMetadata states PHASE0_READY/INSTALLED/MIGRATING/READY/RESTORE_LOCKED. DbSourceDescriptor kind is INSTALLER/MAINTENANCE, signed and time-bounded; it contains no normative RUNTIME kind. Do not invent a signed RUNTIME descriptor or add schema fields. Missing relevant source authority stays unavailable. |
| OP_SECURITY, 08_CONTRACTS | Client/CLI values never mint authority. Operator/JIT/session/cold capabilities are separate; an observation or synthetic test DB is not current installation/maintenance authority. No bool proof, no raw DSN/SQL/driver error leak. |
| 10_DELIVERY_STATES | Preserve separate current authority/readiness and external effect fences; this DB foundation introduces no dispatch, listener, lease/effect or UNKNOWN reconciliation action. |
| 15_ACCEPTANCE; IMPLEMENTATION_LEVEL_MATRIX; REQUIREMENTS_TRACEABILITY | Scope and evidence source-bound; engineering checks are not independent audit or FUNCTIONAL_TEST attainment. achieved_level remains NONE, READY closed. Product capability implementation remains outside S4 DB prerequisites. |
| DATA_DICTIONARY; OPERATIONAL_INVENTORY | Use exact existing ownership/record references; no new DB marker table to patch a trust gap. Runtime identity checking must use S2 actual observation with its normative source, not a string invented by S4. |
| release-manifest/release-authorization/common/deployment-config schemas | Preserve exact OpaqueId, strict config and signed actual file/plan binding. Existing contract parser discards schema bounds: retention seam needs explicit ownership approval. |

NORMATIVE_INVENTORY.json pins input SHA256; selective source review is limited to these applicable obligations. Frozen D2 is not edited. Main closure status follows the new accepted baseline, not stale historical AGENTS sections.

## Existing dependency and environment inventory

Baseline manifests/lock have no sqlx, Tokio or rustls. S1 owns their exact normative additions and all manifests/lock/module registration. Do not add a competing version from S4. Available toolchain: rustc1.85.0 (4d91de4e4 2025-02-17); Docker client/server29.9.2 reachable. No psql binary observed and no local Docker image listed at inventory time. This does not block design; disposable PostgreSQL16.8, certificates and real SQL qualification are S5-owned. No container, DB or product network effect has been started by this inventory.

## Proposed acceptance fixture plan

S4 unit tests, under owned lifecycle_tests.rs only, will exercise phase ordering and fixed diagnostics without making mock results count as actual DB acceptance. Metadata tests use existing accepted release fixtures and retain historical tests. No production success synthetic port. Preserve all257 ordinary tests; S5 counts actual new inventory without changing old expectations.

S5 real PostgreSQL harness must consume the actual async lifecycle/serve path with synthetic signed installed release, mounted SecretResolver inputs, and isolated PostgreSQL16.8. Required witnesses:

1. Deployment mismatch/invalid authorization stops before secret/root and DB connection attempts (A201 retained).
2. Root A pinned/revoked; failed attempt B never opens B, keeps current epoch/retired history and old snapshot (A202 retained).
3. Unreachable DB, wrong credentials, wrong TLS CA/hostname, forbidden DSN downgrade: stop after secrets and before inspection/schema. Credentials absent from output.
4. Successful connection is distinguishable from verified inspection; wrong DB/name/marker/role/superuser/BYPASSRLS denied by S2. Missing descriptor authority is NOT_RUN/unavailable, never forged.
5. Empty DB/schema0; out-of-range schema; sequence/drift/duplicate contradictions; IN_PROGRESS/stale progress all fail closed through actual S3 reader. Release schema/plan comes from same signed snapshot, not config or separate file.
6. Allowed actual read-only DB/ledger checks may report prerequisites verified but future epochs/privacy/restore, Registry/modules/listeners/CAS/audit remain unavailable. complete_startup cannot return success; serve never emits READY or starts listeners.
7. Read-only startup performs no DDL/migration success metadata or implicit phase0 execution; compare actual PostgreSQL catalog/rows before and after.
8. Connection closes on ordinary success/failure, including inspection/schema errors; timeout/cancellation policy is explicit and bounded by shared30s budget.
9. Preserve accepted synchronous prepare_startup semantics as a pre-DB preparation, accepted artifact verify CLI and R2/F01 tests. New serve parser validates exactly normative flags and path binding; no alternate startup parser or verifier.

Actual DB/TLS/SQL/lock/transaction witnesses belong to real PostgreSQL qualification; mocks/compile-only checks stay labelled. Commands/exits/logs/source tree/hashes and failed attempts will be retained. No full qualification before Chief source freeze.

## Remaining gate

Chief confirmation of API_PROPOSAL.md and precise metadata-path ownership, plus reconciled S1/S2/S3 seams. No user permission request is needed; this is the explicitly assigned internal seam gate. Production work has not started. S4 progress15% (normative inventory and concrete proposal complete); shared/other stream percentages are Chief's responsibility and are not inferred here.
