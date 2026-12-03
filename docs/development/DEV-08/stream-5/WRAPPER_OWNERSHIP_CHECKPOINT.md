# S5 wrapper checkpoint / S2 pinned-control contract

Implementation scope: only dev08_common.py, dev08_control_proposal.py,
dev08_run.py and dev08_collect.py. Apply this checkpoint after the owner changes;
Chief integrates and freezes the final composed source, not this branch alone.

Consumed S3 source: 2134437bba7262a5752fbcd24a5a03d84d07d665,
tree 7685f76548c10dbbea7990222b9b63e17766a778;
handoff 3ea5b56e03ac2c4fcf5f4275d3decfac66e06a1a.
S1 native source e55828d674da24498217e710f0b14b1fe7d03526 and
S4 driver/inventory/fixtures source 4054844ca3b04aa0ccb23e0b76a61279bdfb2bc8
are owner publications; Chief reports their integration at 155b5318.
S5 did not edit any transferred S1/S3/S4 file in this checkpoint.

## Required S2 helper schema update before Chief freeze

The root DEV08 binding gains one REQUIRED field:
`native_tamper_controls: array[string]`. Its canonical value is the sorted list
returned by `dev08_common.native_tamper_controls()` from the final pinned source.
It is exactly S3's `MANDATORY_FULL_TAMPER_NAMES` (37 unique names, old24+new13),
not a count, lower bound or optional subset. The DEV07 child binding is unchanged.
S2 must retain this field when generating/validating the root proposed/frozen
binding and require equality to the final source's canonical list. No default,
omission fallback or historical24 fallback. This contract requests that helper
adaptation; S5 has not edited S2's helper or generated a frozen control.

Proposal writes the canonical field. Runner preflight requires exact canonical
list equality before execution. Runner and collector require the selfcheck
receipt's rejected names to equal the complete canonical set, with no duplicate,
missing or extra names; receipt order is immaterial. Existing exact receipt status
and `product_tests_reexecuted is False` checks remain mandatory. Targeted-only
`subset-not-full` is not a full-run control. All existing raw semantic validation,
old39 pins and new source-byte pins remain in place.

Output paths and requirement metadata remain derived through S4's `full_paths`
and `definitions`; no fixed8093 output count. New qualification bytes are pinned
through existing `new_pins`, including the final S3/S4 programs. Chief must build
control metadata from the final composed source and current S4 inventory.

## Verification and boundaries

Static only: AST parsed the four changed Python files; AST-literal extraction
confirmed the wrapper's24+13 names equal S3's source-published37 names with no
duplicates. Read-only review confirmed S4 inventory exports the consumed APIs.
`git diff --check` passed and changed paths were checked against ownership.
No program imports, selfcheck, native/unit/full tests, CI, control generation,
freeze or Delivery were executed. Historical raw evidence remains unchanged;
missing new timing/probe fields intentionally cannot qualify under the new rules.
No PASS inferred from static checks. achieved_level=NONE, production_ready=false.
Main, frozen D2, Cargo, vendor and accepted old39 inputs are unchanged.

S5 assigned minimal wrapper checkpoint complete after publication; stop here.
Chief owns final integration, freeze and the single full locked CI run.
