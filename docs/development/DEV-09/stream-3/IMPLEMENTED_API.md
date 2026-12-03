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
