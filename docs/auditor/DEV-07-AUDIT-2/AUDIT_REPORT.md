# DEV-07 independent Audit 2

**CORRECTIONS_REQUIRED** for the exact X7/D7 pair. Author `Genezis_Platform_Independent_Auditor_2`, the existing dedicated Codex audit-only chat. Appointment follows the direct owner authorization at `9d5dacc04f95db75290cf6666b5bddd4736122d0` and DEV-07 ENGINEER_PROMPT §16. I did not author DEV-07 product code, qualification or a first-auditor decision. Independence is attested at chat level. The first audit remains outside this decision.

| Subject | Commit | Tree |
|---|---|---|
| X7 | 47b4d2a5f5d2adaad8f8f586b62a15f5de82e567 | 6a89495e5dc7c401b50ce5126d136a142660d9ea |
| D7 | a992803db40bfaf3d5b60085b69389079acf885f | 0328fbea9bf3d09703d59d2ec9cde69a8cfdcadf |
| H7 | 9dc0c7f92c0165d1815a06f91a07dffe5beb9ca1 | ac21bf5e31fc2aaca826d0d160a4a6521566be73 |
| C7 | 5c4c6b66041321c535ca8f27e7c4d23684a4b9c9 | 3284e49890572ac8f29f75ba4d506443528a1926 |

## DEV07-A2-01 · Startup rejects the schema created by a valid additive migration before reading its ledger

**Open. Static source finding.** ENGINEER_PROMPT §§5, 8, 9 and acceptance I/M/O require the package's migration infrastructure and compatible-schema startup prerequisites to compose. Frozen BUILD_RUN_CONFIG §§3 and 6 require schema-range and migration-state checks at startup and explicitly provide for compatible additive migrations. Production descriptor/epoch/restore/CAS/audit remain unavailable, so the expected positive outcome for this package is `PrerequisitesVerified` followed by the applicable unavailable-authority blocker.

The read-only phase0 inspection initializes state as `UnexpectedNonempty` (inspection.rs, `observe`). Its recognition path requires exactly eight relation objects and rejects any additional ordinary relation before validating the deployment marker (inspection.rs:473). Startup rejects that state before calling `migration::inspect_schema` (startup.rs:161 and :174). Consequently the signed additive migration's resulting catalog cannot reach the separately implemented positive ledger and range checks. This is a false refusal in the preparation stage. The unavailable production authority still prevents READY.

The actual M-commit proof asserts both an APPLIED ledger row and the existence of the committed additional ordinary table. The O-compatible case separately asserts the authority-unavailable outcome. These separate positives do not establish that the database after M-commit can reach O-compatible. A scoped corrective acceptance test should combine those existing positive prerequisites in one disposable PostgreSQL16.8 case, assert the signed ledger is checked and reaches prerequisites verified, and keep an unexpected nonempty database rejection control. Keep the installation/maintenance and further-authority blockers intact. I did not run a new native test.

## Scope disposition and provenance

| Scope | Independent observations and disposition |
|---|---|
| §§6 and A–D | Reviewed connection.rs target and credential separation, exact endpoint match, explicit CA roots, VerifyFull, no ambient options, safe opaque errors and bounded lifecycle. Existing native TLS, credentials and endpoint controls are supporting evidence. Full dependency/provenance disposition remains open. |
| §7 and E–H | Reviewed phase0.sql and inspection.rs read-only catalog transactions, role closure, bounded shape, literal eight tables and checksum/marker controls. Phase0-only shape check contributes to DEV07-A2-01 at startup. Full privilege/catalog and DDL clause disposition remains open. |
| §8 and I–N | Reviewed migration.rs ledger, signed known bytes, exact bounds, state and lock queries, 30s lock, debug-only signed-fixture executor, and atomic commit/rollback. Production apply is closed. Cross-component positive is blocked by DEV07-A2-01. |
| §9 and O–P | Reviewed the real prerequisite continuation and its authority boundary. The explicit denial remains effective. Compatible additive migration→startup composition requires correction. |
| §10 and Q–R | Read the exact qualification metadata, acceptance rows and selected cleanup evidence. Native execution is reused engineering CI. A full semantic review of every acceptance row and guarded source/control/legacy evidence remains open. |

Connected GitHub reported success for run 46917495160/job 143589443631. Artifact 15627001385 is tied to C7 and GitHub reports archive SHA-256 `cffddc2cfe87ef55b11a8ea38f96a96b85e84cafd6e7649470cdd06aa89be29c`. This is provider metadata. No new product execution or archive digest recomputation is claimed. [Qualification](https://github.com/Burn2288/Genezis-Platform/actions/runs/46917495160)

The scoped negative decision applies to X7 and D7 because D7 preserves the product inputs. Remaining full-scope work is disclosed above. No merge candidate applicability, production readiness, achieved level or DEV-08 authorization is awarded.
