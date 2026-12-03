# S5 qualification seam proposal — pending Chief agreement

This proposes observable contracts, not shared Rust names/signatures. S1–S4 and
Chief must publish exact import paths, visibility, ownership and types in shared
API_SEAMS before S5 binds implementation-dependent imports. Normative references
N1–N15 are defined in NORMATIVE_REVIEW.md. No shared file is changed here.

| Seam to agree | Inputs and observable result needed by S5 | Proof obligation |
| --- | --- | --- |
| Build candidate registry | Trusted descriptor set + manifest/schema/handler/port bindings; either immutable generation or typed conflict | Stable fingerprint/count; duplicate/conflicting tuple rejects whole candidate, no partial publish (N5,N10). |
| Activate/snapshot generation | Valid candidate + expected prior generation; snapshot held by in-flight request | Atomic old→new; failed activation unchanged; held old schema remains valid while current revoke is rechecked (N5). |
| Decode/resolve | Bounded raw request, manifest/child/version, server-authenticated context source | Closed DTO/schema; client selectors resolve server-side; no context injection; unknown/version denial before handler (N2,N3,N7). |
| Admission | Resolved target + fresh current authority/assurance/readiness evidence | Instrumented ordered admission/handler/commit trace; unavailable/missing source fails closed; denial zero handler/foreign read/effect (N12,N13). |
| Invoke handler | Validated DTO + immutable context + owner-scoped ports | No raw SQL/transport/secrets access; negative compile/access probes and actual denied scoped-read trace (N2,N14). |
| Transactional handler | Existing DEV08 UoW/CAS/idempotency/audit ports | Real PG before/after/atomic joins; rollback on required audit failure; authorized replay/no extra write (N4,N11). |
| Public outcome | Exact selected child result/error codec; dispatch admission receipt separately | ADMITTED is not success of target; no private-lane/error-codec downgrade, no secret diagnostics (N7,N9,N15). |

Harness needs an isolated synthetic descriptor provider and counters for resolver,
authority, handler, scoped storage and external-effect attempts. These are test
observations, never authority sources for ordinary product paths. Mutable public
constructors for trusted context or granting unrestricted storage/egress to make
tests easy are unacceptable. Exact isolation/feature boundary awaits ownership.

Extensibility proof: keep dispatcher bytes fixed, register a second trusted
synthetic child through normal descriptor composition, run it through the same
admission path; compare dispatcher blob hashes before/after. Rejection probes:
direct handler entry, forged context, alternate private lane, foreign scope port,
unregistered handler, direct transport/SQL. Compile failures must be attributable
to the forbidden API, not an unrelated missing import or tool failure.

## CI / collector / external binding design

Chief alone freezes final source and separate external control, then authorizes
full CI. No full CI now. Proposed control contains source commit/tree, H8/X8/D8
refs, frozen D2 tree, old program byte pins, exact previous named Counters and
matrices, exact37 old tamper names, new case IDs/requirements, actual feature/test
inventory, schema/fixture/checker/workflow hashes, finite generated output paths,
expected isolated infrastructure/profile and qualification-only boundaries.
No self-SHA cycle, branch-HEAD substitution or control inferred from producer PASS.

Collector independently checks exit/raw traces, descriptor fingerprints, ordered
gate/handler observations, before/after PG semantic joins, full denial snapshots,
zero effect/foreign read, Counter equality and case-to-requirement coverage. Output
inventory is source-derived, not historical8099 hardcoding. Distinguish NOT_RUN,
FAIL, CANCELLED and engineering completion; forbid a missing case becoming PASS.
Retain failed attempts and original subjects; never retrofit raw evidence.

Carry forward INT03 portability: resolve local source reads; validate producer
argv against recorded absolute POSIX --repo and exact program/flags, independently
of readback root. Source/hash/inventory/exit semantic checks remain mandatory.
Tamper plan additionally covers wrong generation/schema/authority epoch, forged
zero handler/effect counters, dropped denial record, altered foreign-read snapshot,
partial activation, extra outputs and mismatched source/control. Names become exact
mandatory sets only after source-defined implementations and Chief agreement.

Dependencies: full assignment and final A–R wording; Chief resolution of N6/N11
owner interpretation; S1–S4 concrete registry/admission/context/ports/transaction
seams; exact new test inventory. Independent preparatory cases can proceed without
these imports. All runtime/product/native/CI checks currently NOT_RUN.
