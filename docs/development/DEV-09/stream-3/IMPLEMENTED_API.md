# S3 actual policy checkpoint — implementation continues

Own policy.rs now implements PolicySpec, PolicyRealm, PolicyError, closed ordinary
PolicySource::unavailable, immutable TrustedServerContext and feature-only isolated
fixture source/change types. No completed admit/revalidate or composed build is
claimed at this first peer checkpoint. No stub successful admission is supplied.

S1 actual constructor proposal now in code: PolicySpec::new(PolicyRealm,DispatchLane,
resolver:&'static str,capability:&'static str,assurance:&'static str,
ports:&'static [&'static str])->Result<Self,PolicyError>. Realm/lane exact:
Normal/Product,SecretIntake/SecretIntake,OpAuth/OpAuth,OpCase|OpCaseRead/OpCase.
Reject missing metadata/duplicate or missing ports. Private fields, Clone allowed
ONLY static spec metadata. Getters realm/lane/selector_resolver/capability/
assurance_policy/port_ids; fingerprint_material()->Vec<u8> uses exact static
length-framed fields incl CURRENT_REQUIRED, not pointer identity. No child registry
inside S3. Registry must enforce static owner/contract/schema/port/trusted source
and reserved namespace itself; a PolicySpec alone never authorizes invocation.

S2 facade: feature-only isolated::FixturePolicySource::new(FixturePolicyScenario)
with eleven finite variants named as approved scenarios. source()->&PolicySource
is crate-only; ordinary product path must use unavailable. transition(FixturePolicyChange)
only Revoke/Expire/MakeNotReady/RemoveCurrentWatermark from granted fixture states;
no user bool/UID/scope/epochs, no regrant. One private shared state supports fresh
revocation after admission. Errors and contexts redacted; no serde/Clone permits.

S4 context read-only actor_id/scope_kind/scope_id map actual DEV08 actor-a and
TenantA/GlobalOwnerA. feature-only fixture_scope_actor() returns actual old typed
FixtureScope/FixtureActor, never user fields. No production context constructor.

Needed peer methods to finish approved admit/revalidate without fake inputs:
S1 SelectedCommand::{descriptor(),same_registration(&Self)}, descriptor.policy()->&PolicySpec.
S4 ValidatedInput::{selected()->&SelectedCommand,binding()->InputBinding,
requested_scope()->Option<&str>}; S4 InputBinding::matches(&Self)->bool is an opaque
retained identity (private Arc field), binding copy not DTO/authority. requested_scope
is an optional SELECTOR only, canonical fixture scope ID; absence uses the fixed
source scope, Some must equal fixed scope or deny. If S4 chooses different exact
spelling publish it; S3 will consume real code. No raw payload/context JSON getter
needed by policy. Source context remains unavailable outside fixture boundary.

Planned remaining S3 token stores retained SelectedCommand+InputBinding+private
TrustedServerContext+retained source handle; checks exact current source before
execution and output/replay release. No public factory/owned arbitrary permits.
Specialized production lanes remain UnsupportedLane/AuthorityUnavailable, not
fictional OP/secret-intake implementations. Tests will exercise real descriptor/
validated input handles once peer source is published, no structural substitutes.

## Admission implementation and fixture permission classes

Actual admit and PolicyBoundInvocation::revalidate now implemented (not compiled
with peers yet), retaining exact SelectedCommand clone + S4 InputBinding and a
private retained current-source handle. selected()/context() read-only; revalidate
checks same registration/input identity and current source, not a pinned grant.

To prevent granted fixture source authorizing arbitrary required capabilities,
PolicySpec::fixture_read() / fixture_mutation() expose TWO exact compiled policy
classes, not a child-ID lookup. Both realm Product/lane Normal and resolver
`dev09.fixture.scope.resolve.v1`, assurance `FIXTURE_CURRENT`, mandatory currentcheck
`CURRENT_REQUIRED`. Read: capability `dev09.fixture.read`, ports exactly
[`dev09.fixture.read.v1`]. Mutation: capability `dev09.fixture.mutation`, ports
exactly [`dev08.fixture.transaction.v1`]. PolicySpec::current_check()->&str provided.
Source must match one complete class; unknown resolver/capability/assurance/ports
deny. Extension uses the same read class, no dispatcher or child switch added.
Spec fingerprint sorts allowed port IDs; no pointer/runtime state in metadata.
S1/S4 should build these fixed synthetic classes or publish their actual tuple
names through Chief; an arbitrary string requirement is not implicitly satisfied.
No fixture source authorizes private or secret/bootstrap lane execution.

## Composed implementation result

All stated getters/methods consumed actual S1 4abe9c74 and S4 12dac1cb code, with
Chief6dac9642 module wiring. Earlier peer dependency paragraph is historical, not
current missing names. Actual check subject ed8fcc3824acb68732e45e710b4ad8742e1281cb
imports S4's exact execution.rs blob with no source edits; S3 component source is
bec7110b. Default7passed/isolated10passed. Identity tests use ACTUAL RegistryCandidate,
SelectedCommand and validate_input, not fabricated same-shaped structs or local
stubs. Native/full qualification remains S5/Chief-owned. Exact raw pins/hashes in
stream-3/evidence/SOURCE_APPLICABILITY.json. First exit101 peer-method mismatch
failure remains preserved. Merge conflict during temporary composition was aborted;
no manual foreign source repair. Static rustfmt/diff checks passed.

Explicit ProductAttemptingOp and OpAttemptingProduct scenarios now always return
WrongRealm (even with ordinary descriptor); they are closed negative test source
states, never a latent grant. GrantedTenantA/GrantedOwnerA are the only positive
contexts. Context fixture_scope_actor maps real accepted DEV08 types only within
feature/debug/Linux. No active source/API escapes into default product entry.

Post-commit policy/output failure handling belongs to S4's ExecutionError commit
knowledge: S3 returns denial classification only and never asserts rollback. Do not
map a denial after actual committed DEV08 outcome to an unattempted transaction.
