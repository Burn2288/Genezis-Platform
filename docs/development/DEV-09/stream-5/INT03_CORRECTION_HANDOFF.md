# DEV09-INT-03 — workflow stage path correction

Corrective implementation Source:
063cab30e672d17494a87eca2655d04226839578 /
17f4a9ef443e9058ef4bbcc1aa44c79d6c51bb1f.

Relative to S5 carrier bd206479, the implementation delta is exactly the workflow
and new stream-5/INT03_WORKFLOW_CHECK.py. All FOUR stale DEV-08 stage paths in the
new workflow are corrected: push control path, env default control path, runner
entrypoint and collector entrypoint. Existing DEV08 regression references/programs
are untouched. No main/frozen refs/D2/old programs changes.

Actual metadata-only check at that exact committed Source:
`PYTHONDONTWRITEBYTECODE=1 python docs/development/DEV-09/stream-5/INT03_WORKFLOW_CHECK.py --repo . --source 063cab30e672d17494a87eca2655d04226839578`

INT03_WORKFLOW_EVIDENCE.json records the actual result, source/tree, workflow SHA256,
Source-defined pin, exact Git mode/type/blob/hash of BOTH existing entrypoints,
matching push/env control paths and seven rejected metadata negatives. Source /
modeled Control / modeled executed workflow byte equations agree. No actual C9
exists or was created/frozen: this proves the required byte-pin model and workflow
checks, not a fictional live control publication. Actual C9 agreement remains a
Chief freeze/run prerequisite. Wrong old-stage path, mismatched push/env path,
missing entrypoint, changed control/workflow bytes and wrong pin all reject.

The earlier YAML parser check tested trigger/permissions but missed nonexistent
program paths. Its limited result did not close INT03. This corrected source and
path/pin-specific checks address the actual finding; no workflow/CI run is claimed.

Previous 43 native /57 module /19 native tamper /4 compiler evidence remains at
its recorded Source4cfe01624953fc54ece4f8b19a0123531ecd60fd. It is NOT automatically
assigned to this new SHA. All old raw subjects/provenance remain untouched.
No native/product/module/full inherited tests repeated. No new sessions/agents.
No X9/C9 freeze. R raw remains NOT_RUN until separate D9.

Chief integrates/reviews this corrective source, then separately assigns fresh
four-profile discovery on the exact frozen X9. That later discovery must execute
NO test bodies and publish only an external inventory carrier, without changing
frozen Source. S5 goes IDLE after publishing this correction and proof.
