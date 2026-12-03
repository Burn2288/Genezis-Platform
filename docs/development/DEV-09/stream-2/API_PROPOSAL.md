# DEV-09 S2 — dispatcher API proposal

Status: PROPOSED, NOT APPROVED; documentation only. Author: existing Stream 2, personally; no agents or delegation. No implementation or runtime qualification is claimed.

## Exact inputs and ownership

Base H8 `3bc87d5bd23a82f466fd85f2f1be389467006e9e`, tree `5ebfd5bccbb396b86b1b8ffdbd392a3f70f2900a`; frozen D2 subtree `edc8f929ceea476e7a3a269e6417b69d10247f5f`. Assignment: Chief commit `4ffa93c5`, `docs/development/DEV-09/ENGINEER_PROMPT.txt` and `OWNERSHIP.md`. This proposal changes only S2 documents. Future S2 source is `crates/runtime/src/command_dispatch/dispatcher.rs`; Chief owns composition/mod.rs, S1 registry.rs, S3 policy.rs, S4 execution.rs. Signatures below require their agreement through Chief; names do not assert existing APIs.

## Single execution sequence

1. Receive trusted transport metadata separately from untrusted child/version selectors and raw bounded bytes. Enforce body/depth/node/string limits before allocation-heavy parsing. Reject unsupported transport/manifest and malformed selectors without exposing Registry inventory.
2. Pin one immutable S1 generation and perform exact `(manifest, child, contract_version)` lookup. No latest-version fallback, trimming, Unicode normalization, per-command match or dynamic function-name loading. Pin descriptor, schema and handler together for the entire call.
3. Check descriptor lane against sealed ingress source. Missing private/secret adapter fails closed before ordinary parsing/handler. Reserved OP and SECRET_INTAKE commands cannot downgrade to NORMAL; lane restrictions are S1 descriptor validation plus S3 source verification, never hardcoded child routing in dispatcher.
4. Strictly decode once and validate exact selected request schema. Reject duplicate keys at every depth, malformed UTF-8/surrogates, trailing JSON, unknown fields, wrong null/type/range/format and unresolved schema refs. Preserve exact positive integers; do not round through f64 or impose u64 on D2 Version. S4 returns opaque validated input, not a caller-constructible serde Value marker.
5. Always call concrete sealed S3 policy entry with selected descriptor identity and validated selectors. It derives actor/scope/audience from trusted records, checks capability, assurance, current epochs/readiness, revocation/privacy, required proof/approval/JIT and lane. Schema-valid omitted security references are semantic denial when required. An unavailable source is denial, never a fallback permit. Context is immutable and bound to generation/key/schema/handler identity and semantic intent.
6. S4 admission/preparation checks selected mode, resource limits, idempotency/CAS and required transactional prerequisites before handler. Invoke only the registered handler bound to that selection, with validated input, sealed context and exact scoped ports. No raw connection/SQL, secret, arbitrary closure or direct network port.
7. Validate selected handler result/error through exact descriptor codecs. For protected mutation, validate prospective result and required audit/receipt metadata inside S4 transaction before commit, then disclose only acknowledged completion. S4 owns rollback/poison and commit uncertainty; dispatcher does not retry unknown commits or fabricate success. Read output also requires current disclosure policy. A postcommit encoding failure suppresses payload and never implies rollback.
8. Return selected typed outcome with safe correlation and preserved request ID where valid. No response body or diagnostics reveal hidden data, raw payload, SQL/backend strings or credentials. All rejection paths before step 6 have handler_calls=0.

## Proposed exact signatures

```rust
// Shared aliases/types placed by their owners after Chief agreement.
type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

// S1: exact logical versions reuse contracts::PositiveInteger; IDs reuse OpaqueId.
struct DispatchKey {
    manifest: PositiveInteger,
    child: OpaqueId,
    contract_version: PositiveInteger,
}
impl Registry {
    fn pin(&self) -> Result<PinnedGeneration, RegistryUnavailable>;
}
impl PinnedGeneration {
    fn lookup_exact(&self, key: &DispatchKey)
        -> Result<SelectedCommand<'_>, LookupFailure>;
}
// SelectedCommand is borrowed, non-forgeable, contains descriptor/codec/handler
// binding; metadata accessors never expose an invocable handler to callers.

// S2: constructor and fields restricted to composition; no injected Policy trait.
impl Dispatcher {
    pub(crate) fn new(registry: Registry, policy: PolicyPath,
                      execution: ExecutionBoundary, limits: DispatchLimits) -> Self;
    pub(crate) fn dispatch<'a>(&'a self, ingress: &'a TrustedIngress,
        key: DispatchKey, body: &'a [u8])
        -> BoxFuture<'a, Result<DispatchReply, DispatchFailure>>;
}
// TrustedIngress: S3 sealed construction; not Deserialize, no public fields.
// DispatchLimits: validated finite byte/depth/node/output/deadline limits,
// chosen explicitly by Chief; no invented production numeric defaults.

// S4: strict schema validation and execution use the SAME selected binding.
impl ExecutionBoundary {
    fn validate_request(&self, selected: &SelectedCommand<'_>,
        body: &[u8], limits: &DispatchLimits)
        -> Result<ValidatedInput, InputFailure>;
    fn execute<'a>(&'a self, selected: &'a SelectedCommand<'a>,
        input: ValidatedInput, context: AuthorizedContext,
        limits: &'a DispatchLimits)
        -> BoxFuture<'a, Result<ValidatedOutcome, ExecutionFailure>>;
}
// execute requires S3's non-Clone, non-Deserialize authorized context by value.
// S4 binds/rechecks it against selected; invokes only after admission succeeds;
// validates output BEFORE protected commit and preserves DEV08 completion rules.

// S3: concrete implementation, no caller-implemented always-allow extension.
impl PolicyPath {
    fn authorize<'a>(&'a self, ingress: &'a TrustedIngress,
        selected: &'a SelectedCommand<'a>, input: &'a ValidatedInput)
        -> BoxFuture<'a, Result<AuthorizedContext, PolicyFailure>>;
}
// Context constructor private to S3, execution-only consumption; immutable
// read accessors provide typed actor/scope/audience/selected child/epochs.
// Fixture construction only existing nondefault debug/Linux finite harness.
```

These are interface proposals, not a compilable patch. Lifetime representation and owned-vs-borrowed generation handle require a joint compile check after approval. No Cargo dependency change is proposed. If Rust module privacy requires proof consumption helpers, S3 must own them; sibling-visible constructors must not mint unchecked context. Public callers must never obtain an independent invoke method. S4 must reject forged/mismatched bindings even from internal paths; privacy is supplemented by sealed proof and state checks.

`DispatchReply` is an opaque validated outcome, carrying selected schema identity and bounded encoded bytes; fields/constructors are private. `DispatchFailure` contains a finite safe category, server correlation, optional bounded field-reason list and restricted lookup reason. It implements no payload-bearing Debug/Display. Suggested internal categories: InvalidRequest, UnsupportedManifest, UnknownCommand, UnsupportedVersion, InvalidContext, PolicyDenied, AuthorityUnavailable, SchemaUnavailable, ExecutionUnavailable, InvalidHandlerOutput, CommitUncertain. These are INTERNAL variants, not new wire codes.

Wire mapping must use the selected common/OP error codec: invalid input -> INVALID_REQUEST; missing authoritative source/schema/required infrastructure -> TEMPORARILY_UNAVAILABLE; actual auth denials -> S3 canonical code; hidden/absent scope -> indistinguishable NOT_FOUND. UNKNOWN_COMMAND/UNSUPPORTED_COMMAND_VERSION are restricted diagnostic distinctions under A-63, not automatic public inventory disclosure. Before selection, use a lane-appropriate closed transport error boundary with no echo. S3 must define diagnostic entitlement; until then collapse lookup detail into safe denial. No arbitrary error strings from handlers reach clients.

## Dependencies and decisions requested through Chief

| Owner | Required decision/delivery | Fail-closed behavior while absent |
|---|---|---|
| S1 | Generation pin lifetime; exact key; selected immutable fingerprint and schema/handler binding; lookup taxonomy; generation all-or-nothing publication | No selection or execution |
| S3 | Sealed TrustedIngress/AuthorizedContext; lane/current-readiness checks; exact selected binding; canonical denial and diagnostic disclosure entitlement | AuthorityUnavailable; zero handler calls |
| S4 | Closed schema bundle/strict parser; ValidatedInput/Outcome constructors; single proof-consuming execution entry; output validation before protected commit; safe error codec | Schema/ExecutionUnavailable; zero handler calls before prerequisites |
| Chief | Compose modules, finite resource limits, approve type visibility and signatures; no new dependencies without justified decision | Docs only until seams approved |
| S5 | Instrumented call/effect counters and traces, exact-source fixtures, negative compile/bypass checks, extension diff witness | All runtime claims NOT_RUN |

Limits are resource safeguards, not semantic narrowing of positive integer values. Full JSON Schema conformance cannot be claimed from a hand-written subset. If the existing dependency set cannot validate selected supported schemas, register only an explicitly qualified finite synthetic codec family and reject unsupported schemas at generation build; never silently skip validation or claim all product commands supported.

Public CR-17.registry.dispatch.v1 is a distinct mutation with request_reference_id and ADMITTED receipt. A trusted resolver must bind that reference to the concrete selected child DTO, reauthorize it and preserve the child's transaction/result. The common internal dispatcher must not manufacture CR-17 ADMITTED for every direct child call, recurse unrestrictedly, or treat a request reference/client child ID as authority. Implementing the public CR-17 handler/resolver is not implied by this proposal.

## Proposed qualification (all NOT_RUN)

Exact synthetic handler success returns its own schema-valid result and preserved IDs; second synthetic descriptor dispatches without dispatcher diff. Unknown manifest/child/version, duplicate generation, malformed/deep/oversized/duplicate-key input, unavailable schema/policy, denied authority, forged selectors, wrong lane and binding mismatch yield zero calls/effects. Invalid output never escapes. Mutation output/audit failure rolls back; unknown commit has no retry/success claim. Generation swap preserves old schema binding while current revocation still denies. Product context cannot invoke OP and ordinary context cannot receive raw secret. Positive-integer and opaque-ID edge cases retain accepted semantics. S5 records requirement/source/expected/actual/exit/evidence/SHA; existing tests and fixtures remain intact.

State: preparation completed for review, implementation pending approved seams; no build/test/CI/PostgreSQL run. achieved_level=NONE; production_ready=false. No merge/deploy/DEV10/audit2.
