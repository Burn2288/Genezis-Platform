# S5 — final actual Git evidence and provisional integration review

Status: S5_REVIEW_COMPLETE_AUDITOR_VERDICT_PENDING. This is engineering participant
review, not independent audit1/audit2, owner merge approval or production readiness.
FINAL_GIT_REVIEW.json is the machine result; verify_published_ci.py is the read-only
reviewer. No product execution, qualification rerun or CI dispatch was performed.

## Exact reviewed objects

- X6prime: c190b680ac0df28b59b3bb8a25030bcdb8ca5a6c;
  tree cf917526c19ab5d30511f0b0923b73cab6dfeb69.
- D6prime: 9a4a228a68ade0fac5896c57de201175dd2f12d7;
  tree14c8a35cfc2a7f0b2abecbaa0696d1d1e1a84b06.
- Provisional M: 689fbc4d250d690ff475c20eb256c3b5a1ff507b;
  tree9df8e72dbc9ff5616068d237f785653f19107096.
- Unchanged qualification control:8f5bf11b16348102347a5e9873ed7de081af0f63.
- Actual full CI:46539878509, attempt1, job142275464716, completed/success.

## Verified actual bytes

Read exact Git blobs, without API Compare pagination. Recomputed all6871 source
SHA256 values, and matched path/blob/mode/type against X6prime. All6871 entries
are preserved in D6prime and provisional M. All1435 allowlisted actual output
files are present, match CI manifest SHA256 and retain exact blobs/modes/types
in provisional M. Recomputed all1434 RESULT output hashes. No missing or blocked
outputs. These are checks of actual Git bytes, not artifact-download metadata.

The unchanged control collector verifies254 ordinary successes,257 discovered,
209 accepted names,3 isolated names with actual resolver/TTL executions and5
installed-startup cases. All35 rows cover A–N with PASS and executed bindings.
Legacy counts are89 CLI+9 audit+31 extra, and66/35/151/12/86/106/49 regressions.
S5 additionally read129 legacy syscall traces and5 startup syscall traces,
checked actual exits and execution/network/write restrictions. Recursive legacy
review verified8 levels,2124 nested hash references and203 actual step exits.
All1435 artifact files passed the original diagnostic privacy guard.

Frozen D2 subtree edc8f929ceea476e7a3a269e6417b69d10247f5f is unchanged across
X6prime,D6prime and provisional M. Production/fixtures/dependencies are unchanged;
the sole approved X6 correction is the test-only deterministic mode transition,
as established in SOURCE_INTEGRATION_REVIEW.json (6870 other entries identical).
Workflow/collector remain exactly control8f5bf11. Rejected tmpfs proposal95007d60
is not an ancestor of reviewed integration; no TMPDIR workaround is adopted.

D6prime→provisional M changes exactly12 listed handoff/documentation files in
the machine report; qualified source and raw evidence are untouched. This proves
applicability to this exact provisional M only. Chief still freezes final Mprime;
its separate integrity-only CI must verify the complete matrix after metadata
integration. No full qualification rerun is needed or requested by S5.

## Supersession and remaining gates

Historical partial report e2af4a9 is SUPERSEDED for current S5 artifact review.
ACTUAL_CI_STATUS.json and prior INTEGRATION_REVIEW.md retain their historical
observations. Download failure is no longer a blocker: Git publication was read.
Historical failed runs and rejected95007 proposal retain their original status.

Current S5 assignment:100%, complete. No S5 content/provenance blocker remains.
Final Mprime freeze/integrity CI and independent auditor verdicts remain external
closure gates. Main, PR, product, D2 and qualification CI were not changed by S5.
DEV07 not started; achieved_level remains NONE.

## Progress (20 segments,5 percentage points each)

Chief-supplied correction: ██████████████████░░90% (+35pp versus previous55%).
Chief-supplied overall closure: █████████░░░░░░░░░░░45% (+20pp versus previous25%).
S5 current review: ████████████████████100% (prior PARTIAL had no numeric S5 rate).
S1: ░░░░░░░░░░░░░░░░░░░░ — current percent not supplied; not interpreted as0%.
S2: ░░░░░░░░░░░░░░░░░░░░ — current percent not supplied; not interpreted as0%.
S3: ░░░░░░░░░░░░░░░░░░░░ — current percent not supplied; not interpreted as0%.
S4: ░░░░░░░░░░░░░░░░░░░░ — current percent not supplied; not interpreted as0%.
No independent verdict is inferred from progress or this engineering completion.
