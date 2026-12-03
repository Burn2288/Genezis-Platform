# S2 implemented dispatcher API — component handoff

Status: READY_FOR_CHIEF_INTEGRATION; engineering component evidence only, not independent PASS. Personally implemented by existing S2; no agents/delegation. Approved seams d2fb5360. Source `a672ed88ae889da60dec51741b4632ea1f64b36a`, tree `5757f7c3075c9bef1c70214b047adadb4230fb14`. Exact peer/input pins: evidence/CONSUMED_INPUTS.json. Chief alone owns shared composition; S2 owns dispatcher.rs and stream-2 documents. Earlier proposals/checkpoints remain history, not the current interface contract.

## Ordinary product surface

Import `genezis_runtime::command_dispatch::dispatcher`:

- `DispatchRequest::new(CommandKey, Vec<u8>)`: untrusted exact selectors plus opaque body; fields private, Debug redacted.
- `Dispatcher::unavailable()->Dispatcher`; async `dispatch(&self,DispatchRequest)->Result<DispatchResponse,DispatchError>`: only ordinary constructible source is unavailable. No fixture context/connection is made. Crate-only `from_snapshot(Arc<RegistrySnapshot>)` is trusted composition, not public authority.
- `DispatchResponse::{wire()->&[u8],into_wire()->Vec<u8>,commit_knowledge()->CommitKnowledge,trace()->&DispatchTrace}`; private construction, redacted Debug.
- `DispatchError::{code()->DispatchErrorCode,commit_knowledge()->CommitKnowledge,trace()->&DispatchTrace}`; fixed Display/redacted Debug, no payload/backend strings. No automatic HTTP status or new serialized product DTO is claimed.
- `CommitKnowledge` is an exact alias of accepted DEV08 `CommitStatus::{NotAttempted,Rejected,NotConfirmed,Confirmed}`. Missing optional S4 status maps only to NotAttempted; confirmed/rejected are never flattened into uncertainty.
- `DispatchErrorCode::{InvalidRequest,NotFound,Forbidden,TemporarilyUnavailable,VersionConflict,IdempotencyConflict,AuditUnavailable}`. Actual transaction kind preserves conflict/audit branches; hidden scope/replay maps NotFound. Unknown child/version publicly share NotFound; restricted diagnostics remain feature-only.
- `DispatchTrace::{stages(),execution_entered(),handler_calls(),correlation_id()}`. Eight finite milestones; actual S4 per-input HandlerObserver counts callback/DEV08 entry, not generic execution attempts. Diagnostic correlation is bounded process-local sequence, never a credential/global uniqueness promise. Debug prints fixed stages only; no raw request or context.

Pipeline:16KiB body bound -> exact immutable snapshot lookup -> S4 strict validate_input -> sealed S3 admit -> current revalidate -> absolute deadline -> S4 execute -> selected output binding/16KiB bound -> release checked output. Product deadline5s; S4 enforces its narrower codec limits and same absolute deadline. There is no outer cancellation timeout around a potentially committing transaction. No per-child switch in the common pipeline, arbitrary callback/Policy trait or direct execute API. Selected request/result/error schemas and handler remain pinned; current revocation never pins. S4 validates selected error schemas before S2 maps safe codes. Only S4-checked output can be released; postcommit output refusal preserves Confirmed.

## Closed isolated facade for S5

Available only `all(feature="dev07-isolated-harness",debug_assertions,target_os="linux")` under `dispatcher::isolated`:

```text
FixtureSet::{EchoOnly,EchoAndExtension,All}
FixtureHarness::new(FixtureSet)->Result<Self,RegistryError>
async dispatch_read(&self,DispatchRequest,&FixturePolicySource)
async dispatch_read_after_admission_change(&self,DispatchRequest,&FixturePolicySource,FixturePolicyChange)
async dispatch_mutation(&self,DispatchRequest,&FixturePolicySource,PostgresConnection,Instant)
async dispatch_mutation_with_fault(&self,DispatchRequest,&FixturePolicySource,PostgresConnection,FixtureFault,Instant)
// all dispatch calls return Result<DispatchResponse,DispatchError>
FixtureHarness::{registered_count()->usize,fingerprint()->String,generation()->String}
```

Reexports actual finite S3 FixturePolicyScenario/Change/Source. No caller actor/scope/allow bool or public context constructor. Default mutation fault None; fault helper accepts only old finite DEV08 FixtureFault. Admission-change hook can revoke/expire/remove readiness/watermark, never grant. All dispatch helpers call SAME core; no alternate execution algorithm. Actual S4 factory composes static descriptors. EchoOnly vs EchoAndExtension runs prove distinct callbacks/results with identical dispatcher bytes. Exact mutation IDs remain dev08.fixture.create.v1/update.v1, manifest2/version1; no alias to arbitrary DEV09 product mutation.

- `refusal_stage(&DispatchError)->RefusalStage` fixed Bounds/Registry/Schema/Policy/Deadline/Execution/Output.
- `lookup_error(&DispatchError)->Option<RegistryError>` exposes actual unknown/unsupported distinction only here.
- `selected_metadata(&DispatchTrace)->Option<SelectedMetadata>` exposes immutable registered child/version/manifest/generation/fingerprint, request/result/error refs+SHA256, stable handler ID, owner/kind/lane. Never raw selectors/context/body. PositiveInteger generation/version display may be canonical exponent form, e.g.2e0; parse mathematical values for comparisons.
- `probe_binding(BindingProbe::{DifferentInput,DifferentDescriptor})->Result<BindingProbeResult,DispatchError>` creates actual validated DTOs and sealed admission privately; reports actual PolicyError and actual handler calls. No token escapes.
- `probe_registry(RegistryProbe::{DuplicateCandidate,StaleActivation,ActivateExtension,ReservedProduct,ReservedPrivate,ReservedSecret})->Result<RegistryProbeResult,RegistryError>` composes actual S1 candidates/slot and finite S4 descriptors. Reports actual before/after fingerprint/generation/count, held snapshot metadata and actual error. No producer PASS or publication permission.

No fabricated SQL/scoped-read/direct-egress counters are provided. Read callbacks receive only S4 scoped view/validated DTO, with no such ports; S5 negative compile probes must prove that boundary directly. Source-specific counters are observations, never authority.

## Evidence and limits

Final targeted check at source above:13/13 dispatcher module tests PASS, exact named Counter verified; default locked/offline cargo check PASS. Earlier feature check PASS at074cc5d4; final qualification-cfg tests compile the feature source. Raw warnings preserved (not a warning-free/fresh full build claim). Final evidence/final-check/RESULT.json pins commands/exits/source/tree/blob/hash and preservation checks. Raw failed attempts01–03 retained with precise causes; no old tests/fixtures/expectations changed.

Chief finding DEV09-INT-02: actual S4 kind/transaction_kind/commit_status mapping implemented; fixed pure output-refusal test preserves Confirmed. Real PG commit-reject/lostACK/audit integration is still S5 qualification, NOT_RUN by S2. Full CI, inherited suite replay, native qualification, release-negative build, independent audit and production remain NOT_RUN/not claimed. No merge/deployment/DEV10/audit2. achieved_level=NONE; production_ready=false.
