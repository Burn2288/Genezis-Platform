# S3 DEV09 policy proposal — pending Chief common API/ownership

Preparation only. No shared source/API introduced. Suggested physical ownership:
new crates/runtime/src/registry/policy.rs (or equivalent Chief-selected registry
submodule) with private inline tests. This is a path request, NOT permission to edit
before OWNERSHIP/API_SEAMS. Module wiring/Registry/dispatcher/schema/handlers remain
respective owners. No Cargo/vendor/DEV08/D2 changes proposed.

## Proposed local closed types and boundaries

Conceptual Rust signatures below identify needed relationships; SelectedDescriptor
and ValidatedChildRequest are handles supplied by their owners after reconciliation,
not independently implemented by S3. Lifetimes alone do not prove same descriptor.

```rust
pub(crate) struct TrustedServerContext { /* private provenance + product/OP realm */ }
pub(crate) struct PolicyBoundInvocation<'registry> {
    // private selected descriptor identity/generation + validated request identity,
    // immutable current server context, exact child/version/manifest/target binding
}
pub(crate) enum PolicyError {
    AuthorityUnavailable, InvalidContext, Unauthenticated, Forbidden,
    NotFound, StepUpRequired, ApprovalRequired, JitRequired,
    BindingMismatch, UnsupportedLane,
}

// Storage/handler-facing only; no external caller can construct a trusted context.
pub(crate) fn admit<'registry>(
    descriptor: &'registry SelectedDescriptor,
    request: &ValidatedChildRequest,
    context: TrustedServerContext,
) -> Result<PolicyBoundInvocation<'registry>, PolicyError>;

// Unconditional production denial until the actual trusted source exists.
pub(crate) fn require_production_policy_source()
    -> Result<std::convert::Infallible, PolicyError>;
```

No TrustedServerContext::new(actor,scope,...), from_ids, from_json, Deserialize,
public fields, Clone grant, arbitrary authorization trait/callback, with_authorized
bool, or from same-shaped product/OP request. Denied context never reaches handler.
Raw trusted values never implement unrestricted Debug/Display. PolicyBoundInvocation
has no constructor outside policy implementation; it is consumed through the sole
dispatcher-owned invocation path. A handle retained from an unrelated descriptor,
request, realm or generation must fail via opaque identity comparison before call.
No user string/table/SQL/direct-send port travels through the token.

Actor, authoritative scope and audience originate from a real sealed server source;
request selector only selects a resolvable object. No active product source producer
is supplied while prerequisites are absent. A future product source must be bound
to current session/subject/action/target/version/epochs/expiry/privacy/restore state;
this proposal does not implement or claim those missing subsystems. Error codecs
belong to exact child and transport; PolicyError is internal classification only.

## Descriptor-bound decision, not a second registry

Registry owns the immutable trusted descriptor and registration source tuple.
S3 checks policy discriminators/required realm and binding against that descriptor;
S3 must not maintain a separately hardcoded child→capability lookup. Manifest,
contract version, command ID, resolver, schema and allowed port identity are taken
from the selected server descriptor, not parent dispatch request fields. A parent
system.registry.dispatch permit cannot waive child guards. A client cannot downgrade
OP by choosing NORMAL/SECRET_INTAKE or claim SYSTEM_TRUSTED_CONFIGURATION.

One closed realm discriminator distinguishes product TENANT/GLOBAL_OWNER from
private OP_AUTH/OP_CASE, and SECRET_INTAKE/bootstrap have explicit unsupported or
exactly supported specialized routes. Do not build generic union conversion from
OpContext to ordinary actor/scope. Installer role is neither. Case-own-status reads
must not be forced through diagnostics-only JIT/approval requirements; exact selected
policy governs. Unsupported paths return denial, not a synthetic general allow.

No policy success directly grants a UOW or externally visible result. Handler
reachability must require the policy-bound invocation, not merely validated DTO.
Mutation-capable owner ports recheck current authority before commit/effect;
receipt replay rechecks current visibility/privacy. Registry generation/schema can
be pinned for draining requests, but capability/revocation freshness cannot be
frozen into a long-lived token. No externally transferable/serialized permit.
This guards the dispatcher path without asserting a universal production authorizer.

## Finite isolated producer proposal

A separate debug-only isolated facade, reusing the accepted feature guard if Chief
selects it, can produce synthetic context from a finite enum such as
FixturePolicyScenario::{AllowedProduct,DeniedProduct,RevokedProduct,ForeignScope,
ProductAttemptingOp,OpAttemptingProduct,MissingSource,WrongDescriptorBinding}.
Names are candidate test cases, not a new public policy API. No caller-supplied
actor/scope/verified/allowed/epochs/role/JIT bool or generic handler closure.

Isolated producer must tag fixture provenance so it is unrepresentable as an active
product context. Registered synthetic descriptors may be extended through the same
Registry path without editing dispatcher; policy consumes their typed policy data,
not a command-name switch in dispatcher. Fixture errors/allowed outcomes exercise
actual common path, while production producer remains unavailable. No real user
identity/session/authority issuance is inferred. Exact finite policy cases, fresh
state source and handler observation ports must be fixed in Chief seams first.

For time/revocation tests use explicit bounded synthetic source facts; never
constructor booleans presented as authentication. Test permissions may drive test
logic only through that separately closed feature-only facade. Outside the feature,
no fixture context factory/handler admission or execution escape is exported.
No new feature/dependency is requested without the responsible owner decision.

## Needed owner seams / risks before implementation

1. Registry: immutable selected descriptor handle with unforgeable identity plus
   key/lane/policy/source-tuple read-only access. No public raw descriptor permit.
2. Schema validation: sealed validated request bound to that descriptor and exact
   canonical child schema; a shape-valid body/context cannot bypass semantic gate.
3. Dispatcher: one handler invocation entry that requires/consumes policy result;
   failed policy observable as zero handler calls/zero UOW/effects. No direct handler
   registration API accepting a caller allow token.
4. Commit/replay: existing DEV08 UOW/receipt retains closed fixture-only bounds;
   future product current-policy source is unavailable. Do not mutate frozen DEV08
   implementation to manufacture generic authority for DEV09.
5. Qualification: compile-private construction failures, exact mode/version/realm
   mismatch, forged parent selectors, missing source and fresh replay denial; fixed
   result/error redaction; extension synthetic descriptor through shared pipeline.

Implementation/tests/native/CI all NOT_RUN. Suggested S3 accounting for Chief:
10 normative/seams,55 closed policy implementation,25 meaningful integrated guards,
10 final exact-source delivery. Only preparation is published now, no engineering
implementation points claimed before Chief accepts that accounting. DEV09 remains
0% confirmed [░░░░░░░░░░░░░░░░░░░░], S3 ACTIVE, first connected preparation task
delivered. S1/S2/S4/S5 percentages/statuses unknown here. No idle dependency invented:
local finite test inventory above is ready for reconciliation while Chief publishes
full assignment/shared seams. No independent audit/PASS, main/merge/deployment/
production/DEV10; achieved_level=NONE;production_ready=false.
