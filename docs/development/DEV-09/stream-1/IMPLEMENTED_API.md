# S1 exact domain Registry API — implemented component

Consumes approved common seams d2fb5360 and full task/ownership4ffa93c5/latest3f1b66e8. Source solely command_dispatch/registry.rs; Chief owns module/lib wiring. This replaces the earlier private-algorithm-only checkpoint description. No peer types/stubs implemented in S1; actual PolicySpec and ExecutionContract are consumed. Actual peer composition compiled and module tests passed; see COMPONENT_HANDOFF.md for exact applicability and limits.

## Exact implemented constructors/getters

Public metadata CommandId::parse_selector(String)->Result<Self,RegistryError>, as_str(); ContractVersion::parse_selector(&str)->Result<Self,RegistryError>, value()->&PositiveInteger; ContractManifest::{V2,parse_selector(&str)}; CommandKey::new(ContractManifest,CommandId,ContractVersion), manifest(),command_id()->&CommandId,contract_version()->&ContractVersion. Key/version are Clone/Eq/Ord exact opaque/integer metadata, not authority. PositiveInteger has no new machine cap; manifest parser accepts exact wire2 only.

DispatchLane::{Normal,SecretIntake,OpAuth,OpCase,OpCaseRead}; ExecutionKind::{Read,ProtectedMutation}. Crate-only trusted constructor:

```rust
CommandDescriptor::new(key:CommandKey,module_owner:&'static str,lane:DispatchLane,
    kind:ExecutionKind,policy:policy::PolicySpec,execution:execution::ExecutionContract)
    ->Result<CommandDescriptor,RegistryError>;
TrustedModuleRegistration::new(descriptor:CommandDescriptor)
    ->Result<TrustedModuleRegistration,RegistryError>;
RegistryCandidate::build(Vec<TrustedModuleRegistration>)->Result<Self,RegistryError>;
RegistryCandidate::into_snapshot(self,generation:PositiveInteger)->RegistrySnapshot;
RegistrySlot::new(RegistrySnapshot)->RegistrySlot;
RegistrySlot::snapshot(&self)->Result<Arc<RegistrySnapshot>,RegistryError>;
RegistrySlot::activate(&self,expected:&PositiveInteger,next:PositiveInteger,
    candidate:RegistryCandidate)->Result<(),RegistryError>;
```

Descriptor getters key()/module_owner()/lane()/kind() are read-only metadata; crate-only policy()->&PolicySpec,execution()->&ExecutionContract,schemas()->&SchemaBindings. No caller/serde descriptor constructor. S4 synthetic registration factories use actual constructor above; compiled handler/schema references are contained in ExecutionContract, not arbitrary supplied callbacks to S1.

RegistrySnapshot::lookup(self:&Arc<Self>,&CommandKey)->Result<SelectedCommand,RegistryError>, len()/is_empty()/fingerprint()/generation(). SelectedCommand is opaque Clone metadata retaining Arc snapshot+exact key, with descriptor(),same_registration(&Self)->bool,generation()->&PositiveInteger,fingerprint(). Identity is Arc pointer equality plus exact key, not generation/hash alone. RegistryFingerprint::as_hex()->String gives deterministic semantic digest for evidence; Debug redacted.

RegistryError fixed safe categories approved in API_SEAMS (including GenerationConflict). Public require_registry_publication_authority()->Result<(),RegistryError> always AuthorityUnavailable before state/DB access. Internal activation is synthetic mechanics, not durable production registration/audit.

## Exact S3/S4 metadata methods consumed by actual Registry code

S3 PolicySpec actual37d24cbd/f1e00d52 already provides realm/lane/selector_resolver/capability/assurance_policy/port_ids/fingerprint_material. Only Product+Normal executable in this scope. No policy current-state snapshot is stored in Registry.

S4 actual ExecutionContract consumed methods: schemas(), module_owner(), kind(), handler().id(), handler().port_ids(), validate_registration(), fingerprint_material(). Registry consumes actual BoundSchema child()/version()/role()/reference()/digest()/source()/validator_id() and SchemaBindings request()/result()/error(). Consumed S4 source12dac1cb; actual S3 policy sourcefd798e4e. No dummy contracts or peer source changes.

Descriptor build revalidates exact key/schema child+positive version+role, closed validator ID and immutable source SHA; reference must be root# canonical local relative reference, no remote/path traversal/encoded indirection. Required/unique policy ports max30 and exact execution-port set checked; owner/handler metadata valid, execution kind equal. S4's actual compiled-schema constructor enforces supported validator features before BoundSchema exists. Missing actual methods is compile failure, never successful registration.

Reserved actual product/private/bootstrap IDs and every non-Normal lane reject; executable IDs only dev09.fixture.* READ and exact dev08.fixture.create.v1/update.v1 protected version1. A DEV09 mutation alias cannot select DEV08 authority. Duplicate keys reject entire candidate. Fingerprint includes sorted keys, exact versions/manifest, owner/lane/kind/stable handler ID, policy material, sorted execution ports, schema roles/refs/validator/digests; no pointer addresses or Debug. Generation is separate positive metadata, not part of descriptor-set fingerprint. No global command-count limit invented.

The first six pure algorithm checks at source77219257 remain historical evidence only. Twelve final typed Registry tests pass against actual peers; earlier full command_dispatch module run passed29. Exact subjects, raw logs, failures and input hashes are in evidence/composed-01/. No old test/fixture/Cargo/D2/DEV08 edits; no production activation or independent audit claim. Registry progress credit awaits Chief acceptance.
