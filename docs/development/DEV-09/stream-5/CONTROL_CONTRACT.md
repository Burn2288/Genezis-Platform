# Exact C9 helper contract for Chief

Source4cfe01624953fc54ece4f8b19a0123531ecd60fd /
920e2748340ae48f4afa2b8b3bad9e0129978e5c. Actual proposed JSON is
stream-5/evidence/final-source-check/control_proposal.json, status
PROPOSED_NOT_FROZEN, SHA256560a55c5ed5235d28ed981e8b89793c8300e1da304897340a3b1e93ff03ffd7a.
This is not a frozen control or authorization to run.

Freeze only through Chief. Existing `dev09_binding.freeze_status(proposal)` changes
status recursively for root→retained DEV08 root→retained DEV07 child. Source/tree
stay truthful and identical at all layers. No manual replacement of program hashes,
case lists, counters, artifact lists, adapter receipt or historical approval facts.
`validate_binding` recomputes the entire canonical structure from exact source.

New root inputs include:
- inventories: source/tree + four actual profiles default/feature/module/native;
  raw binary listings, binary hashes, exact Counters and ignored Counters.
- adapter_receipt: adapter/guard hashes, exact unchanged old module hashes,
  real current Source/tree and replaced_callable=source_tree.
- old_program_sha256:72 exact accepted pins (old39+DEV08), not a new count gate.
- new_program_sha256:39 current source-defined pins including shared normative
  input/workflow/native/qualification/schema/fixture bytes, not a hardcoded count.
- retained_ordinary_counter310, retained_isolated_counter193, retained_tamper_names37.
- dev09_native_tamper_names19 and package_tamper_names13: exact SOURCE lists from
  dev09_native_selfcheck.NAMES and dev09_selfcheck.NAMES; no len>= or subset checks.
- case_ids21 design IDs, native_case_ids43 actual scenario IDs, requirement_ids18.
- artifact_paths:10378 in this source, dynamically derived from retained inventory
  plus current native/infra/qualified module/private compiler/receipt outputs.

Source and frozen control must stay separate. Frozen control lives only in external
C9 under docs/development/DEV-09/qualification/control_binding.json, never X9.
The workflow on auditor/dev09-approved-qualification is an exact push trigger on
workflow/control bytes (also supports explicit-authorized dispatch); ordinary
source/stream/main pushes do not trigger. Source/Control/actual workflow bytes are
all pinned; real main must remain e235e7c64d75cbc8a2023b845ddb889b8168989c.

Use a clean checkout at the exact Source to validate/generate control. If Chief
chooses a different Source commit, regenerate actual inventories on that commit
or publish a separately reviewed exact-consumed-input applicability mechanism;
never rewrite this recorded discovery subject or claim it was executed later.
The supplied Source already contains final consumed peer source, so no additional
source integration is needed merely to add this evidence carrier.

CI produces A–Q prerequisite evidence; raw R stays NOT_RUN. Chief's actual
Source→Delivery helper invocation completes R in separate appended Handoff reports,
as QUALIFICATION_AND_DELIVERY_CONTRACT requires. Root collector has portable
recorded POSIX argv checks independent of local Windows source root; source reads
resolve locally and all inherited semantic collectors remain intact.
