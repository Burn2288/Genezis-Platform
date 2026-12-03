# S3 source implementation handoff (not full R1 qualification)

Source 6bf8d6bebbac0a8ee875a210cf694e42f3570454, tree
bda5668835edda93aaadb58c124897eff37d888f, parent exact approved Chief base
9ad9bf6dbfd3ceb2934da72cea3fad4b8f58b77c. Only migration.rs and
migration_tests.rs change. This source is published for S2/S4 compilation and S1
review; consume commit6bf8d6be (two-file diff), not prior historical S3 source.

Implemented exact approved SchemaObservation/binding/retained prefix/effect API.
One consumed connection, one original absolute deadline, shared session try-fence
on unchanged key BEFORE BEGIN, REPEATABLE READ READ ONLY snapshot. Existing ledger
function now operates on the same raw connection; the old transaction API delegates
to it without changing checks. No self-referential transaction/unsafe/new driver.
Prefix verification clears prior proof before any await, verifies actual ledger/
full signed inventory and compatibility, derives only applied SQL effects through
the same restricted parser and retains proof only inside that scope. Binding is
private Arc identity, effects have private fields/getters. Duplicate/overlong or
unsupported structural effects deny; execution grammar remains unchanged.

Normal close attempts rollback, checked-true unlock and consuming connection close
under the same deadline. Failure denies and still destroys connection. begin errors
also consume/close. Cancellation drops owned socket; backend cleanup is eventual,
not asserted synchronous. No extra task/pool/borrowed session escapes. Existing
executor lock/30s/atomic SQL+APPLIED/rollback/signed suffix and production denial
remain unchanged. No phase0/TLS/secret/Cargo/vendor/startup/inspection edits.

Native exact-source cargo test migration target:14 passed,0 failed,139 filtered.
All ten historical tests/assertions are byte-preserved as the original file prefix.
Four added tests verify exact effect types/order/effective PK nullability, shared
parser denial behavior and nonrepresentable effects, multi-statement interpretation
and independent Arc bindings. Debug isolated-feature cargo check exit0. These unit
facts do not replace S5 native concurrent writer/cancellation/cleanup acceptance.

Raw commands/exits/stdout/stderr/SHA-256 are in evidence/stream-3/unit and feature;
SOURCE_APPLICABILITY.json pins source and hashes; HASHES.json covers evidence.
Initial tool environment denial is recorded verbatim as observed-response
transcription, with intermediate raw unit output separately labelled superseded.
No containers/volumes/DB/credentials created in this Rust-only check; no PG cleanup
claim is inferred. Full CI was not run before Chief freeze.

Done: accepted design and owned implementation, targeted unit/build evidence.
Current/remaining: S1 actual diff review, S2/S4 composition and S5 actual T02–T10,
then Chief freeze/full qualification/delivery. No organizational blocker; those are
remaining integration dependencies. Chief-confirmed R1 overall25%, delta0pp here;
five confirmed stream floors30/10/10/10/20. S3 owner delivery now covers design10+
implementation60=70%, offered for Chief acceptance; targeted20/final integration10
remain pending actual integrated evidence (unit evidence alone does not claim20).
Other streams' current completion is not inferred. Historical engineering100 is
separate; both audits CORRECTIONS_REQUIRED, achieved_level=NONE,
production_ready=false; main/frozen D2/history unchanged, DEV08 prohibited.
