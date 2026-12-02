# S5 — qualified D6doubleprime validation

Status: QUALIFIED_D_BYTES_AND_ACTUAL_CI_RESULTS_VERIFIED_AUDITOR_VERDICT_PENDING.
This is S5 engineering participant validation, not an independent audit verdict.
The prior15f76fd focused handoff remains historical; its full-CI/T06 pending state
is superseded by this exact D validation. Historical evidence files were not edited.

## Exact subjects

- X6doubleprime:5ea7d559705d36c132706d2bafbe35579a091a76;
  tree b6c88b29f7a08f45c95902fd7b4b1ef78d8c1bc6.
- D6doubleprime:79dbc24efb5321bbffeb9e4b58e61fab88e53a82;
  tree443af156a49496721852a3edc6d7d2bdb525c640.
- Actual qualification control:e915438dedcf5c5becef1385a6839e55740990c1.
- Actual GitHub run46872915014/job143431501317:completed/success.
- Artifact15598732532,5454306 bytes; GitHub archive digest
  sha256:73adc2452977d7b163419e7bd5bb35ae90c83bb2b1421c843f194c6618c0b7da.

GitHub job and artifact APIs were read independently. The observed raw console
pins exact X/tree/control and records successful qualification, collector and
artifact publication. Archive digest is GitHub-reported metadata; S5 did not
redownload/re-hash the ZIP. Actual qualified evidence bytes were read from D Git
objects and independently validated rather than inferred from upload success.

## Checks and actual results

validate_qualified_D.py reads complete ls-tree/cat-file batches, avoiding Compare
pagination. D has exactly8615 entries:6878 qualified source entries plus1737
allowlisted output entries, without overlap or extra metadata. Every qualified
source blob/mode/type is preserved; all6878 source SHA256 values match actual
SOURCE_INPUTS. All1737 files pass the pinned privacy guard before hashing/staging;
all1736 RESULT output hashes recalculate correctly. Zero missing/privacy hits.
QUALIFIED_D_MATRIX.json lists all8615 entries with exact Git metadata and SHA256.

The original exact-source verify_delivery.py passed as a read-only checker.
S5 also loaded the actual control's exact collector/binding from Git and called
only its read-only source graph/result validators. All local inputs used by those
validators were checked against qualified X before imports. No build, product
test, isolated invocation or CI was rerun. Temporary staging was private and
removed; source, qualification drivers and actual D evidence were not modified.

Actual raw workspace results and inventory prove257 ordinary/262 discovered,
all254 historical ordinary names and all209 accepted names with multiplicity,
plus5 isolated names. Actual isolated execution is17:resolver+TTL+five installed
startup cases+nine A201 cases+one A202 lifecycle. All35 original A–N rows and14
R2 rows match their pinned evaluators. A2-01-T06 is ACTUAL_FULL_CI_PASS:the actual
legacy results, raw exits and129 syscall traces confirm89 CLI+9 audit+31 extra.
The unchanged mandatory66/35/151/12/86/106/49 checks match nested results.

Beyond the actual collector, S5 recalculated2124 nested legacy hash references,
checked203 nested actual step exits across8 levels and independently inspected
129 legacy traces plus5 startup traces. The pinned control independently verifies
all10 R2 raw traces/phase boundaries, actual rejection before secret-root access,
TTL/cache/revoke/version behavior and no READY/network/write-open/candidate effects.
These are actual CI artifacts, not the earlier locally focused evidence.

Frozen D2 subtree edc8f929ceea476e7a3a269e6417b69d10247f5f is preserved. F01's
exact tests.rs blob1cb33fdd673f93fdf90ac1aa921851f942ce72f5 remains. Qualified
AGENTS.md is preserved byte-for-byte, as captured in RESULT.json/matrix; no external
owner-policy AGENTS was substituted into the qualified source/delivery.

## Remaining boundary

D validation: ████████████████████100%, from the preceding focused-only/PENDING
state; a prior numeric D-validation rate was not assigned. Full qualification is
now observed successful, not rerun by S5. Current S1–S4/global weighted closure
percentages were not supplied here and are not invented. Progress is distinct
from independent Auditor1/Auditor2 decisions and owner merge authorization.

Chief will supply exact Mdoubleprime separately. S5 has not asserted preservation
for an unfixed M and will only check preservation of all8615 D inputs plus the
explicit metadata allowlist when that exact subject is available. PR/main/D2,
historical X/D/M/Mprime and the shared primary checkout were not changed. DEV07
was not opened. No new agents/sessions were created. No audit PASS or merge
permission is granted by this report.
