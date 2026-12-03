# S2 implementation coordination — approved d2fb5360

Work in progress; this early exact-name notice is not compile/test PASS. Source owner S2, no peer files edited. Base approved Chief d2fb5360ed9ff16f5e5b8b683d17f74fcb0c31ab, own proposal retained by merge.

S2 consumes the approved free functions `execution::validate_input`, async `execution::execute`, `policy::admit`; `RegistrySnapshot::lookup(&Arc<_>, &CommandKey)`; descriptor-owned binding, no per-child routing. Dispatcher owns an optional pinned Arc snapshot; public `Dispatcher::unavailable()` contains none and `dispatch` always uses `PolicySource::unavailable()`. Private composition may supply snapshot, but public callers cannot inject source or ports.

Proposed concrete shared getters needed for routine alignment: `CheckedOutput::into_wire(self)->Vec<u8>`; `CheckedOutput::commit_knowledge(&self)->CommitKnowledge`; `ExecutionError::kind()` + `commit_knowledge()`; `PolicyError::kind()` or finite enum classification; `ExecutionPorts::read_only()`; S3 fixture source and S4 registration factory names to align on actual peers immediately. If peer publishes a different spelling, S2 adapts its own imports, not peer files.

DispatchRequest::new(key:CommandKey, wire:Vec<u8>); wire is private and Debug redacted. Dispatcher bounds raw bytes before lookup, selected input validation then admission then execution. Trace stores fixed milestones only, bounded by finite enum state count, no payload strings. DispatchError exposes fixed safe code and commit knowledge; lookup-specific distinctions available only closed isolated diagnostic facade. No source or context is serialized.

Public isolated facade exists only cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux")); consumes closed scenario, fixed compiled registration set and read-only or accepted DEV08 connection ports. It invokes the SAME core pipeline. Exact facade spelling and peer signatures will be updated once actual implementations publish. Product API creates no fixture source/connection. Tests added only behind dev09_real_qualification plus isolated gate to preserve inherited default inventories.

## Source checkpoint 1 (not final / NOT_RUN)

Actual dispatcher.rs now has the single sequence, redacted request/response/error,
8-milestone fixed trace, public unavailable source entry, private snapshot composition,
finite body/output bounds and meaningful redaction/trace/commit-knowledge module tests.
S3 actual PolicyError finite mapping consumed from source37d24cbd. ForeignScope masks
NOT_FOUND; wrong realm/denied/revoked/expired/unsupported lane maps FORBIDDEN; missing
source/current metadata/internal binding maps unavailable. All input failures stop before
admit, all policy failures stop before execute. No callback/child switch in dispatcher.

This checkpoint is intentionally not an integrated compile claim: S4 has not yet
published CheckedOutput/error/ports exact methods and S1 wrappers are still being built.
Execution-error commit mapping and closed isolated facade are still being aligned with
actual peers; generic Unknown is conservative interim code, not completed semantics.
Finite resource bounds proposed concretely:16KiB body/output,5s product deadline;
S4 may have stricter supported codec bounds. Chief can refine numeric defaults.
No runtime test was run against fake peer stubs. Rustfmt only; first rustfmt attempt
failed because RUSTUP_HOME was unset; rerun with existing /tmp toolchain succeeded.

## Routine alignment update (S4 schema checkpoint09c39e25 / S3 f1e00d52)

S2 now preserves DEV08 `CommitStatus` exactly via public alias CommitKnowledge
(NotAttempted/Rejected/NotConfirmed/Confirmed), rather than inventing transaction
start knowledge from a commit status. Consumes actual ExecutionError::{kind,
commit_status} and finite ExecutionErrorKind. Request/schema and execution errors
map separately; missing schema/ports/internal binding is unavailable, bad request
is INVALID_REQUEST, policy denial FORBIDDEN. Need S4 expose original transaction
error kind (if available) to preserve VERSION_CONFLICT/IDEMPOTENCY_CONFLICT/
AUDIT_UNAVAILABLE outward instead of flattening all TransactionFailed.

Needed final getters on CheckedOutput: commit_status()->Option<CommitStatus>,
into_wire()->Vec<u8> (or publish actual spelling; S2 adapts). S4 must already have
performed current release recheck before returning this nonforgeable output.

Facade composition request to Chief/S4: publish actual compiled registration factory
names for EchoOnly/EchoAndExtension/All fixtures and read-only/accepted-PG ports.
S2 will expose a finite fixture set, retained source transitions and same-core dispatch,
not caller callbacks or arbitrary positive source/context. Zero-effect evidence must
use S4 actual handler counter, not S2 ExecutionEntered (which may still deny).

## Facade/tests source checkpoint 2 — implementation, not compile PASS

Actual S2 isolated API now: FixtureSet::{EchoOnly,EchoAndExtension,All},
FixtureHarness::new(set)->Result<Self,RegistryError>, dispatch_read(request,&source),
dispatch_mutation(request,&source,PostgresConnection,FixtureFault,absolute_deadline),
registered_count(). Reexports finite S3 FixturePolicyScenario/Change/Source. Calls
same Dispatcher::run, no alternate algorithm, no public arbitrary handler/registry
constructor. Isolated refusal_stage(error) exposes only fixed stage, no body/context.

Routine S4 names currently consumed by source pending peer alignment:
fixture_registrations(include_extension:bool,include_mutations:bool)->Result<Vec<TrustedModuleRegistration>,ExecutionError>;
ExecutionPorts::{read_only(),protected(connection,FixtureFault)};
CheckedOutput::{commit_knowledge()->CommitStatus,into_wire()->Vec<u8>}.
S2 will adapt to actual published names without editing S4. Source-added tests use
actual fixture registrations and full pipeline (no substituted peer mocks): success
and distinct Unicode extension output; unsupported large logical version and unknown
child masking; malformed/duplicate/null/unknown/trailing/surrogate/UTF8 input; finite
authority failures; bounds/deadline before execution; redaction and bounded trace.
All gated dev09_real_qualification + existing isolated feature/debug/Linux. NOT_RUN
until real peer source and Chief wiring exist.

Chief finding DEV09-INT-02 is addressed in source mapping: error.commit_status()
passes through exact existing DEV08 categories, None means no known commit attempt;
there is no unconditional Unknown. Rejected/Confirmed never collapse to NotConfirmed.
Final composed tests/evidence still required; no closure/PASS inferred here.

## S4 actual831355d8 alignment / INT-02 correction

S2 now consumes actual ExecutionPorts::{ReadOnly,FixtureMutation(connection)},
CheckedOutput::{commit_status()->Option<CommitStatus>,into_wire()}, and
ExecutionError::transaction_kind(). dispatch_mutation signature therefore takes
NO separate fault argument; actual audit/commit failure probes belong to real
accepted PG/transport fixture controls, not user-supplied wire flags. Typed outward
mapping preserves version/idempotency/audit conflicts and commit knowledge.
S4 validate_error checks selected error schema before any outward classification;
its synthetic error bytes are never advertised as product HTTP Error DTO.

Finite dispatch_read_after_admission_change(request,&FixturePolicySource,FixturePolicyChange)
uses SAME core with only revoke/expire/readiness/watermark transitions after admit,
then calls invocation.revalidate before execution; no grant callback. New real-pipeline
module test proves revoke after admission leaves ExecutionEntered absent. This is
not a frozen authority snapshot. Public product test uses a real pinned fixture Registry
but ordinary unavailable source, proving refusal at policy rather than merely no registry.

## First actual composed check (FAIL, preserved)

Consumed Chief composition6dac9642 with actual S1/S3/S4 sources; merge resolved ONLY
S2 source/docs, no peer source edits. cargo check --locked --offline -p genezis-runtime
exit101: five E0599 from Registry calling S4 ExecutionContract module_owner/handler_id/
port_ids. Actual S4 currently has schemas()/handler().id()/handler().port_ids();
module owner exact static metadata still needs agreed getter/factory. Raw failure in
evidence/attempt-01; no PASS, no fabricated peer stubs. S2 now fully consumes actual
ports/checkedoutput/error methods. Final factory still needs S4 compiled registrations
(or S2 can compose actual constructors once agreed owner getter exists). Chief and
owners can resolve routine naming without a permission gate.

## S4 actual12dac1cb consumed — final name alignment

Consumed owner commit12dac1cb by cherry-pick (unchanged peer bytes); actual factory
now exists and S1 getter mismatch is resolved. S2 trace retains S4 per-input
HandlerObserver after validation; trace.handler_calls() returns ACTUAL entry count,
not execution attempts. Scope/policy/port errors before callback count0. Run trace
correlation_id() is a fixed bounded process-local diagnostic sequence, never request
material/token/authority and no global uniqueness promise. Public Debug remains redacted.

FixtureHarness mutation default uses actual protected(connection,FixtureFault::None).
Finite fault controls can be an additive helper if S5 requires; no wire fault field.
isolated::lookup_error(&DispatchError)->Option<RegistryError> reveals fixed unknown/
unsupported diagnostic distinction only within feature boundary; product code masks it.
Success verifies checked.selected() matches originally selected registration before release.

## Targeted check checkpoint

At exact074cc5d4 default locked/offline check PASS and feature check PASS. First
qualification-cfg module test compilation FAIL: S2 observer assignment replacement
also touched a trace-only unit test, where input does not exist (E0425 line748).
This is an S2 mistake, not a peer issue; correcting own test and preserving attempt-02.
No test execution PASS claimed from the two successful checks.

## Additive closed S5 observations

FixtureHarness fingerprint()->String, generation()->String, registered_count();
trace.handler_calls()/correlation_id()/stages(). dispatch_mutation_with_fault adds
only the accepted finite DEV08 FixtureFault enum; ordinary dispatch_mutation uses None.
probe_binding(BindingProbe::{DifferentInput,DifferentDescriptor}) returns actual
PolicyError and actual summed handler calls using real validated inputs/admission.
No sealed invocation escapes. probe_registry(RegistryProbe::{DuplicateCandidate,
StaleActivation,ActivateExtension,ReservedProduct,ReservedPrivate,ReservedSecret})
returns actual before/after fingerprint/generation/count + held snapshot metadata and
actual RegistryError, no producer PASS bit. All helpers share actual S1/S3/S4 code,
no replacement algorithms/positive authority constructor. Native access-negative probes
must still demonstrate forbidden API privacy directly; these observations grant no SQL,
transport or context construction.

## Targeted execution attempt-03 (11 PASS / 2 FAIL retained)

Real tests executed at e7fd7c4d. One failure exposed consumed old S3
ProductAttemptingOp fixture allowing NORMAL; S3 had independently published exact
a9d99774 fix, now consumed unchanged. The other was own NEW probe test expecting
PositiveInteger Display literal2,while actual canonical representation is2e0;
corrected to exact parsed mathematical equality. No old fixture/test expectation
changed; raw failed logs retained. All schema negatives, extension result, sealed
binding probes, after-admission revoke, unavailable source and redaction already
passed in this attempt; final successful rerun still required.

## Targeted execution attempt-04: 13/13 PASS at91bd2ffe

Actual locked/offline module tests passed; raw stdout/stderr and source/tree retained.
This covers shared real modules, not PostgreSQL/CI/production or independent audit.
For S5 exact selected-tuple evidence, additive feature-only selected_metadata(trace)
returns immutable selected command/version/manifest/generation/fingerprint, request/
result/error ref+SHA256, stable handler ID, owner/kind/lane. Never client context or
raw body. Product Debug does not disclose metadata or lookup distinctions. Actual
handler counter assertions are added for each finite denial and restricted lookup
diagnostics now checked explicitly; final source rerun follows these additions.
No fabricated scoped-read/SQL/direct-egress counters are exposed: the read view has
no such ports. S5 compile-negative evidence must establish that structural boundary.
