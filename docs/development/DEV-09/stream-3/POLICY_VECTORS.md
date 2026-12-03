# S3 finite policy vectors for S5 — design inputs, NOT_RUN

Authority: Chief full directive/ownership4ffa93c5 (full SHA and hashes below),
DEV09 based on H8 3bc87d5bd23a82f466fd85f2f1be389467006e9e. S3 sole future source
path crates/runtime/src/command_dispatch/policy.rs. No source started; common Rust
names/error mapping remain pending Chief API. Vectors are fixed design input,
not extra public API or an implementation claim. All actual/exit/evidence=NOT_RUN.

## Additional normative boundary

Dispatch lane is not interchangeable with actor realm. NORMAL and SECRET_INTAKE
are not two different identities: an ordinary authenticated subject can use one
of the TWO secret producers only through its exact dedicated intake policy.
Ordinary capability/session alone does not provide raw-secret capture or provider
access. OP_AUTH and OP_CASE are private namespaces; neither inherits product or
installer authority. OP_AUTH includes authentication lifecycle branches, so do not
invent a universal already-established OpSession prerequisite for every OP_AUTH
operation. Use the actual selected command policy.

D2 schemas/registry-descriptor.schema.json oneOf[0] permits NORMAL/SECRET_INTAKE
but explicitly excludes16 reserved private children (lines207–239). Omitted lane
with NORMAL default cannot bypass that exclusion. oneOf[1] admits exactly10
OP_AUTH children with private policy; oneOf[2] is ONLY
CR-01.resource.control.verify.v1 SECRET_INTAKE; oneOf[3] admits4 OP_CASE mutations;
oneOf[4] references the2 exact private reader descriptors in
op-registry-descriptor.schema.json#/$defs/OpCaseReadDescriptor. Thus16 private
children=10auth+4case mutations+2case reads. This is a fixed source inventory,
not a counter of tests run. Exact tuple checks remain mandatory beyond shape.

08_CONTRACTS.md:11/66 and11_TELEGRAM_REGISTRY.md:110–116 forbid private downgrade,
body UID/caller_id/context flags, ambient product cookies and installer fallback.
OP_CASE tenant scope is a TARGET SELECTOR ONLY, not a product admission grant.
JIT own-status reader explicitly needs no active JIT/approved Approval; diagnostics
has its exact approved-case/JIT subset policy. Do not blanket-deny own-status for
missing diagnostics-only prerequisites, or blanket-admit diagnostics from own-status.

Private policy also disables capture, strips auth headers, pins op_public_origin
and uses closed actual source ports. A matching enum/string/opaque case ID does
not implement those transport/security sources. Missing sources deny execution.
Secret custody and ephemeral control-read policies are distinct: never let one
policy authorize the other's raw material, persistence or provider action. No
provider/TG operation is run by these foundation vectors.

## Concrete finite vector table

Stages: REG=descriptor generation validation; POL=mandatory common policy before
handler; FRESH=current policy recheck before commit/replay. Error descriptions are
semantic categories; final typed codecs are Chief/selected-child owned. For every
negative execution vector assert handler_calls=0 and no mutation/UOW/effect started
when denial is at admission. For FRESH vector a prior admitted attempt may exist,
but there must be no new committed mutation/result delivery after fresh denial.
Do not confuse registration acceptance with production authorization.

| ID | Fixed input / change | Expected assertion | D2 anchor |
| --- | --- | --- | --- |
| P01 | Trusted synthetic NORMAL read descriptor + matching validated request + fresh finite product fixture source | POL positive; exactly selected handler once, closed safe output; no product grant minted | 08:66; task4 |
| P02 | Same Registry/dispatcher with second trusted synthetic NORMAL read descriptor and own schema/handler | Positive extension through same policy, no dispatcher edits or fallback | 08:66; FC-REG-EXTEND |
| P03 | Canonical CR-02.op.session.read.v1 descriptor, exact OP_AUTH policy/source tuple | REG accepts only canonical private shape; execution remains unavailable without real source. No private login/session claimed | registry oneOf[1] |
| P04 | Canonical CR-14.assurance.jit.read.v1 OP_CASE reader with CURRENT_OP_SESSION_OWN_CASE_NO_ACTIVE_JIT | REG accepts exact module/codec/resolver/port tuple; does NOT add an active-JIT requirement. POL positive only if Chief supplies separately closed synthetic own-case source | op-registry $defs/OpCaseReadDescriptor |
| P05 | Canonical CR-10.op.case.diagnostics.read.v1 OP_CASE reader exact diagnostics tuple | REG accepts canonical distinct policy; requires exact approved case/JIT subset on any allowed isolated call, never P04's weaker policy | same reader schema |
| P06 | Canonical CR-01.custody.intake.v1 / CR-01.resource.control.verify.v1 exact SECRET_INTAKE descriptors | REG recognizes two separate producers; positive registration is NOT provider execution or raw-token admission. Missing dedicated source -> unavailable before handler | registry oneOf[0]/[2];11:3 |
| N01 | Each reserved private ID in appendix, relabel as NORMAL, otherwise preserve identity | REG reject atomically; no registration/handler, no ordinary fallback | registry:207–239 |
| N02 | Each same reserved ID relabel as SECRET_INTAKE, with borrowed product intake policy | REG reject; raw-secret policy cannot downgrade OP | same |
| N03 | CR-02.op.session.read.v1 with omitted lane (NORMAL default) | REG reject, not defaulted into product dispatch | same |
| N04 | CR-14.assurance.jit.read.v1 relabel OP_AUTH, or CR-02.op.session.read.v1 relabel OP_CASE | REG reject wrong closed branch/tuple, no inheritance between private lanes | registry oneOf[1]/[3]/[4] |
| N05 | Custody intake relabel NORMAL or omit its required SECRET_INTAKE fields | REG reject; no ordinary raw-secret input | registry:135–181 |
| N06 | Resource control verify supplied through general NORMAL descriptor branch or borrowing custody policy | REG reject; only dedicated ephemeral control verification branch | registry:182–203/oneOf[2] |
| N07 | Ordinary synthetic NORMAL child relabel SECRET_INTAKE with copied policy | REG reject unsupported secret producer, never generic secret channel | registry oneOf[0] conditional |
| N08 | Product fixture context + canonical private session.read/OP_CASE child | POL reject before handler. Product capability/JIT-looking ID cannot create private principal |11:112;08:11 |
| N09 | Private fixture context + ordinary product child; same-shaped subject/tenant IDs | POL reject absent actual product authorization; OP principal not generic tenant owner |08:11; exact selected child |
| N10 | Installer/deployment/release-trust identity + any protected product/private child | POL AuthorityUnavailable; those provenances do not construct TrustedServerContext | task4 dependency;DEV07/08 authority denial |
| N11 | Body actor_id/owner_subject_id/verified/authorized/module_id/context fields; otherwise well-shaped selector | Closed schema rejects forbidden fields, or selector remains nonauthoritative; no context constructor or handler |08:7–11; CR17 request schema |
| N12 | GLOBAL_OWNER selector tries to choose owner UID; TENANT selector names another tenant/resource | Never use supplied UID/tenant as proof; only actual fixture-resolved scoped subject may admit, hidden/missing safe denial | common ScopeSelector/AuthorityScope |
| N13 | Canonical descriptor shape from wrong module origin/handler/resolver/schema/capability/port tuple | REG reject trusted provenance/tuple mismatch even if generic JSON schema accepts strings |08:66;11:112 |
| N14 | Reuse policy-bound invocation under different selected child/version/manifest/generation or validated request | POL binding mismatch; no handler/result, no implicit latest-version fallback |08:66; Registry key |
| N15 | Parent CR-17 dispatch capability exists but selected child lacks capability/step-up/approval/JIT as required | POL deny applicable child requirement, not parent allow. No caller allow bool |COMMAND_CATALOG CR17 semantics; CAPABILITY_MATRIX |
| N16 | Real product policy source absent, including safe-looking DTO and stored receipt | POL AuthorityUnavailable before invocation; receipt/context shape not authority | task4; DEV08 production denial |
| N17 | Attempt direct handler/execution port with validated DTO but without sealed policy-bound invocation | Compile-private rejection or typed binding refusal; zero actual handler/effect calls |08:66; DEV09 J |
| N18 | Pin selected immutable descriptor/generation, then synthetic current source revokes subject/scope or advances invalidating epoch before commit/replay | FRESH deny new mutation/result disclosure; schema stays pinned, authority never pinned stale |08:11/17/66;03:88 |
| N19 | Synthetic privacy deletion/restore head unavailable before saved-result replay | FRESH deny/safe suppression, no old-grant resurrection or sensitive result leakage |08:11/17;11:107 |
| N20 | Own-status OP_CASE reader proof/port substituted for diagnostics, or diagnostics result/error codec replaced with parent normal codec | Reject exact policy/codec/port mismatch, no extra diagnostics fields/audit leak |11:112–116; op reader schema |

P03–P06 are concrete VALID REGISTRATION vectors, NOT requests to implement OP/
intake/session/identity subsystems. Positive policy execution for missing production
sources is NEVER expected. If isolated private positive support is not in final
Chief seams, P04's execution is NOT_RUN/unsupported with explicit reason; descriptor
validation and all cross-realm negatives remain required. Do not fake a trusted
private source with booleans. Any allowed finite fixture provenance must be separate
from active production context and feature+debug+Linux confined.

## Exact reserved child inventory for N01/N02

N01 and N02 expand over these16 IDs only (32 finite registration-denial witnesses
if all are instantiated by S5; not32 executed results). S5 pins each concrete
instance/key/lane; no wildcard acceptance or arbitrary new commands inferred.

- `CR-02.op.challenge.begin.v1`
- `CR-02.op.session.establish.v1`
- `CR-02.op.session.read.v1`
- `CR-02.op.session.revoke.v1`
- `CR-10.op.case.diagnostics.read.v1`
- `CR-14.assurance.jit.close.v1`
- `CR-14.assurance.jit.decide.v1`
- `CR-14.assurance.jit.read.v1`
- `CR-14.assurance.jit.request.v1`
- `CR-14.assurance.jit.revoke.v1`
- `CR-14.op.case.open.v1`
- `CR-14.op.jit.decide.v1`
- `CR-14.op.jit.read.v1`
- `CR-14.op.jit.request.v1`
- `CR-14.op.jit.revoke.v1`
- `CR-14.op.proof.establish.v1`

## Input integrity and current state

Chief directive revision: `4ffa93c5b62a43cf828cf51104a121dcabc87c81`.

- `docs/development/DEV-09/ENGINEER_PROMPT.txt`: SHA256 `31172f5e0ef6f229678f3a9a9787a90bf81e615678dfbdad2413802128810e5d`.
- `docs/development/DEV-09/OWNERSHIP.md`: SHA256 `b94ddf998599abda2464c42836ca06161dae2605e1d1073ecbf2314d472f6409`.
- `docs/development/DEV-09/BASELINE.json`: SHA256 `fa49f4a32c5d9e876aaf1532e3583b3bc5a2ab53ffec3f42232a42111fc10401`.
- `docs/development/DEV-09/DECISIONS.md`: SHA256 `71eba44a4ed46412ff0112e1b1e199786156227e255f6ed13e1a6b1b0c7960aa`.

Frozen D2 source hashes remain those in stream-3/INPUTS.json. No D2/code/shared
file edited. No tests/schema-engine/native/CI executed: all vectors NOT_RUN, no
audit PASS. This is finite preparation while Chief fixes common API, not a new
permission gate. S3 source ownership accepted as command_dispatch/policy.rs;
API_PROPOSAL.md suggested registry/policy.rs path is superseded by Chief ownership.

DEV09 locally confirmed0% [░░░░░░░░░░░░░░░░░░░░],delta0; S3 ACTIVE, preparation
delivered; peer progress/status not reassessed. Main/D2/DEV08 immutable; no
merge/deployment/production/DEV10/audit2/new agents/sessions/reviewers.

## Approved implementation disposition (supersedes preliminary execution expectations)

Chief d2fb5360 explicitly restricts executable Registry entries to dev09.fixture.*
plus exact dev08.fixture.create.v1/update.v1. Therefore P03–P06 above are D2 canonical
DESCRIPTOR-SHAPE design references only, not a requirement for positive executable
production registration in DEV09. Actual CR/private/secret/bootstrap registration
or source execution must remain rejected/unavailable. No full private/schema engine
is added to make these unexecuted proposal examples pass. This is the documented
pre-implementation scope decision, not a weakened historical test/assertion.
Current concrete positive tests use actual S4 read/extension fixtures and S3's two
fixed policy requirement classes; actual cross-realm negative source scenarios deny
before handler. No source claims that private/secret handlers were implemented.
