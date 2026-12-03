# D10-INT03 — S3 diagnostic publication correction

DEV10 [███████████░░░░░░░░░]59.5%,Δ0pp Chief-confirmed. S1 [████████████████░░░░]80% IDLE; S2 [████████████████░░░░]80% IDLE; S3 [████████████░░░░░░░░]60% IDLE after publication; S4 [████████░░░░░░░░░░░░]40% ACTIVE; S5 [██████░░░░░░░░░░░░░░]30% ACTIVE. O is NOT assigned PASS. No independent audit verdict.

Chief8dc09161716ccbb18fc1b8ee53623f34b7eeee7b consumed. Personal existing S3 only; no subagents/new AI/reviewers/delegation. This correction changes only owned publication records/recorders, public hash inventories and documentation. No runtime source, product bodies, stdout/stderr, after.stdout bounded facts, main/frozenD2/DEV09, CI/freeze/merge/deployment/DEV11/audit2 changes or reruns.

## Corrected current public copies

Seven records were checked and explicitly marked REDACTED_COPY_NOT_ORIGINAL_RECORD_BYTES: refresh-pg-02/03, int05/native-01/02 and mounted-01/02/03 RECORD.json. Private provisioning command arrays are replaced by fixed PRIVATE_PROVISIONING_ARGV_REDACTED labels, original canonical argv SHA256 and exact actual exit. Original whole-record byte SHA256, original subject/tree/binary bindings and every actual outcome/error/cleanup result are retained. The complete transparent mapping, including original/current public file hashes, is [CORRECTION.json](evidence/int03-publication-correction/CORRECTION.json).

These are corrected public diagnostic copies, NOT the original raw record bytes. Original stdout/stderr and privacy-safe after.stdout facts are unchanged. Git history is not rewritten; the prior delivery9b057d54 and original hashes remain provenance, not relabeled sanitized originals. No private argv is republished in this correction.

Eight standalone owned driver recorders now hash and label private provisioning execution argv before public recording. Actual subprocess execution still uses the private input in memory; public records contain only its fixed label/hash/exit. Mounted recorder name-key and PG recorder label-key contracts are preserved. Recorder revisions occurred after the historical executions; their original executed-driver hashes are retained. The new recorder programs have NOT been used to repeat product runs.

The categorical handoff phrase that DB credentials were never in argv is withdrawn in V2_COMPONENT_HANDOFF.md and D10_INT05.md. Private provisioning execution and public diagnostic publication are different boundaries. This correction does not infer a production credential incident or production readiness from destroyed isolated test credentials.

## Metadata-only verification and applicability

[verify_publication.py](evidence/int03-publication-correction/verify_publication.py) parses each actual driver and executes ONLY its recorder helpers with a fake subprocess and nonoperational canary. It verifies private argv absence, fixed labels, correct original argv digest and a preserved failed exit101, plus unchanged ordinary argv. It never imports/runs a product driver, container or product body.

The same verifier checks all seven redacted records against exact prior Git bytes: original record hash, unchanged subject/results/nonredacted commands/exits; scans every public JSON diagnostic for PostgreSQL URI; confirms runtime source and original stdout/stderr/bounded facts unchanged; and reads back the updated existing public inventories. Result: eight recorder helpers/seven records PASS_METADATA_ONLY. This is not criterion O PASS or a repeated functional test.

Existing V2_HASHES/int05 HASHES entries now describe the current explicitly redacted public bytes and corrected recorder bytes. Original hashes are preserved in CORRECTION.json and each affected record, rather than silently treating new bytes as old raw evidence. Product execution subjects and prior successful/failed outcomes remain exactly separate; no functional applicability is awarded to a new source by this reporting edit.

Remaining: Chief privacy disposition/readback and overall DEV10 qualification. S3 IDLE. achieved_level=NONE;production_ready=false.
