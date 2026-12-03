# S3 DISPOSITION-256 component handoff

Approved execution/plan/authority/ownership read from exact bootstrap
 a3768920d8241759d85cac9ebe00bcc91361ff69 /
89861590e5c89f96458f34d4f811f8d3a1430abd. Only DEV07-A1-03/DEV07-A2-03,
representing one defect. Worked personally; no agents/sessions/reviewers created.

Source:78878f2d663fb202cc11074fe7a547eb9cb753ef,
tree0b35b2458ad9a1b9d2848d19088557c61b669c00,
branch dev/dev-07-cb-stream-3. Published before unit runs for S5 composition.
Only crates/runtime/src/postgres/migration.rs and migration_tests.rs changed.

Exactly one >256 column check added to existing validate_fixture_effects, returning
existing UnsupportedSql. Both fixture_sql and supported_effects already consume
the common parser ending in this validation. Executor validates selected SQL before
connection_mut/BEGIN/acquire/SQL; the rejection therefore precedes those actions.
No observer budget, public API/parser, startup/inspection/connection, authority,
signed suffix, lock/30s, atomic SQL+APPLIED/rollback, owned RO scope/fence/deadline/
cleanup or other implementation changed. No truncation. No new admission path.

One appended unit sql_admission_per_table_column_boundary_is_256_without_truncation
covers both wrappers:256 accepted with original SQL and all256 ordered names/types/
nullability/PK flags checked;257 rejected UnsupportedSql in both. All previous test
bytes are an exact prefix, including all assertions and names. Raw source diff,
SHA-256 and exact-prefix assertion are in evidence/stream-3/SOURCE_APPLICABILITY.json.

Only this exact unit ran:default1 passed/0failed/159filtered, isolated-feature1
passed/0failed/159filtered; exit0 each. Two configurations, one new test name,
not two distinct tests. No old group/full CI/PG rerun. Raw command/env/source/tree,
exits/stdout/stderr/hashes: evidence/stream-3/{default,isolated}/COMMAND.json and
HASHES.json. No Docker/DB/credential/container/volume provisioned; cleanup not
applicable to this Rust-only run. Actual signed PostgreSQL cases remain S5.

Remote main read-only query confirms06dd02ce55f27cd5c202ab285d6942adb286bc2a;
source frozen D2 subtree equals edc8f929ceea476e7a3a269e6417b69d10247f5f. Local
main ref absent (probe exit128), so remote check used without creating a ref.
No historical qualified object changed. No fullCI/merge/deployment/DEV08/M7.
achieved_level=NONE; production_ready=false. Disposition approval is not audit PASS.

Current correction evidence supports baseline10+S3 implementation/unit25=35%
[███████░░░░░░░░░░░░░] (+25pp since baseline10), offered to Chief for aggregation.
S3 [████████████████████]100% assigned component supplied; stopping after delivery.
S5 [░░░░░░░░░░░░░░░░░░░░]0% confirmed here, current peer results not assessed.
S1/S2/S4 [░░░░░░░░░░░░░░░░░░░░]stopped/not assigned (not restarted).
Remaining: signed S5 acceptance25, integration/collector15, full locked CI/evidence/
delivery25 under Chief; no claim of completed package or re-audit readiness yet.
