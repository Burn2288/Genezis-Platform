# S1 Registry API proposal for common seam reconciliation

Proposal only, based exactly on H8 3bc87d5bd23a82f466fd85f2f1be389467006e9e / frozen D2 edc8f929ceea476e7a3a269e6417b69d10247f5f. Normative references/risks are in NORMATIVE_REVIEW.md. No source/shared edits or claim these types already exist. Suggested physical path crates/runtime/src/registry.rs (or registry/ submodule) requires Chief sole-editor decision; no exports/Cargo changes assumed.

## Exact key and immutable descriptor types

Use existing genezis_contracts::{OpaqueId,PositiveInteger}. CommandId wraps OpaqueId unchanged (no regex/prefix/case normalization added by S1). ContractVersion wraps exact PositiveInteger, with equality/order independent of input notation and no machine-number cap. Manifest2 and child contract version1 are separate dimensions. A '.v1' suffix is not parsed as the selector version. Schema fragments/roles are exact source-bound typed references, not untrusted filesystem paths.

```rust
pub struct CommandId { /* private OpaqueId */ }
impl CommandId {
    pub fn parse_selector(value: String) -> Result<Self, RegistryError>;
    pub fn as_str(&self) -> &str;
}
pub struct ContractVersion { /* private PositiveInteger */ }
impl ContractVersion {
    pub fn parse_selector(value: &str) -> Result<Self, RegistryError>;
    pub fn value(&self) -> &genezis_contracts::PositiveInteger;
}
pub enum ContractManifest { V2 }
pub struct CommandKey { /* private manifest, child ID, version */ }
impl CommandKey {
    pub fn new(manifest: ContractManifest, child: CommandId,
        version: ContractVersion) -> Self;
}
pub enum SchemaRole { Request, Result, Error }
pub struct BoundSchema { /* private canonical ref/fragment, manifest, role,
                           immutable source bytes/hash, closed validator key */ }
pub struct SchemaBindings { /* private request/result/error BoundSchema */ }
pub enum DispatchLane { Normal, SecretIntake, OpAuth, OpCase, OpCaseRead }
pub struct CommandDescriptor { /* all fields private; fixed owner/policies/ports */ }
```

All descriptor-required metadata is retained: exact key, module/owner, request/result/error schema bindings, resolver key, capability/assurance-policy keys, typed permitted ports, handler key, kind/scope policy and exact lane policy bundle. Extra metadata needed to enforce a frozen special policy is not discarded merely because ordinary descriptors lack it. DispatchLane enum does not assert an executable special-lane producer; missing validators/context/adapters deny. Source Schema oneOf carries the complete OP/secret policy objects; OpCaseRead is a distinct typed branch even if its wire lane spelling is inherited from its exact schema. Internal enum names above are proposals, not new wire values.

BoundSchema cannot be created by an HTTP caller supplying a URI/hash. Its factory is crate-internal and accepts only known compiled source/schema entries and exact local fragments. Reject role/version/manifest/ref mismatches, unsupported dialect/features and forbidden external refs. S2 owns actual DTO validation and must not accept serde_json::Value merely because the descriptor has a schema ID. Do not add a generic JSON Schema dependency or a second positive-number parser without a concrete agreed need.

## Candidate build and exact lookup

```rust
pub(crate) struct TrustedModuleRegistration { /* private compiled metadata/handler binding */ }
pub(crate) struct RegistryCandidate { /* complete checked immutable candidate */ }
pub struct RegistrySnapshot { /* immutable generation, entries, fingerprint */ }
pub struct SelectedCommand { /* private Arc<RegistrySnapshot> + entry identity */ }
pub struct RegistryFingerprint { /* fixed SHA256 digest, not permission */ }
pub enum RegistryError {
    InvalidSelector, UnsupportedManifest, UnknownCommand,
    UnsupportedCommandVersion, RegistryConflict, InvalidDescriptor,
    InvalidSchemaBinding, UnsupportedSchema, InvalidPortBinding,
    ReservedLaneMismatch, AuthorityUnavailable, StorageUnavailable,
}

impl RegistryCandidate {
    pub(crate) fn build(modules: &[TrustedModuleRegistration])
        -> Result<Self, RegistryError>;
    pub(crate) fn into_snapshot(self,
        generation: genezis_contracts::PositiveInteger) -> RegistrySnapshot;
}
impl RegistrySnapshot {
    pub fn lookup(self: &std::sync::Arc<Self>, key: &CommandKey)
        -> Result<SelectedCommand, RegistryError>;
    pub fn fingerprint(&self) -> &RegistryFingerprint;
    pub fn len(&self) -> usize;
}
impl SelectedCommand {
    pub fn descriptor(&self) -> &CommandDescriptor;
    pub fn schemas(&self) -> &SchemaBindings;
    pub(crate) fn handler_key(&self) -> &HandlerKey;
    pub(crate) fn same_registration(&self, other: &Self) -> bool;
}
```

TrustedModuleRegistration/descriptor constructors are crate-internal composition-root operations over compiled trusted modules, not public user plugin/serde factories or authority traits. Exact constructor field types (S2 validator key, S3 resolver/policy key, S4 handler/port key) must be reconciled with owners before implementation. Missing these bindings is a candidate-build error, not a dummy handler. Only supported concrete descriptors/handlers are active; frozen catalog inventory146 is not an assertion that all product routes execute. Reserved lane IDs remain protected even when their handlers are unavailable.

Build fully validates then freezes candidate; duplicate exact key rejects even byte-identical duplicates. Same child/version may have separate manifest histories but not mixed DTO validation. Lookup never selects 'latest' when requested version is absent. If the ID exists for selected manifest but requested version is absent: UnsupportedCommandVersion; absent ID: UnknownCommand; unsupported manifest rejected before lookup. Errors are fixed/redacted, and detailed lookup categories remain internal/authorized diagnostic output per A-63; S2/S3 own public masking to safe contract errors.

Fingerprint is deterministic canonical semantic descriptor data sorted by complete key, including every schema digest/fragment, policy/port set and stable handler binding key. Never use function pointer addresses, HashMap iteration order or Debug strings. Same-registration identity binds S2 validated DTO and S4 call to one selected snapshot entry. SelectedCommand is metadata and may be retained, but is NOT a capability, verified actor, admission proof or UoW completion.

RegistrySnapshot is immutable and pinned via Arc through request lifetime. A controlled slot may later publish a fully checked Arc atomically under a std lock; build/rejection must not mutate current snapshot. Compare expected generation/rollback old snapshot on failed activation; no partial entry-by-entry insertion. Actual production registration activation additionally needs current trusted authority, durable registration/audit transaction and recovery; those are not manufactured by into_snapshot. No public activate(candidate,bool) or caller-made success receipt. DEV09 isolated composition can exercise snapshot selection/atomic rejection while real production publication stays unavailable.

## Proposed S2–S4 handoff, subject to Chief role assignment

- **S2 request/schema path:** accepts an untrusted key selector, does exact Registry selection, validates request with selected BoundSchema and returns a sealed ValidatedCommand retaining SelectedCommand plus closed DTO. Its constructor is private; same-registration must be checked before invoking a handler. Result/error schemas are retained with the selection for typed egress validation. No client chooses a validator/handler reference independently.
- **S3 context/admission path:** consumes/borrows that validated selection plus verified server context source, resolves exact selector/owner scope and fresh capability/assurance/epochs. Returns sealed AdmittedCommand tied to selection+context. Missing identity/session/proof/authority yields fail-closed unavailable/deny before handler. A general caller bool/callback/trait implementation cannot mint it. Special OP/secret/bootstrap lanes remain their exact independent gates; no ordinary downgrade.
- **S4 generic dispatch/execution path:** accepts only AdmittedCommand, resolves the compiled HandlerKey and supplies only descriptor-declared scoped ports. No per-command match in dispatcher; adding a controlled synthetic handler changes module registration, not dispatcher policy flow. It owns typed asynchronous handler interface and result/error validation/UoW invocation; handler registry is private, not a public direct-call escape. DEV08 transaction result is released only after confirmed completion and current allowed visibility; do not convert SelectedCommand into a DEV08 synthetic authority context.

These roles are proposed dependencies, not unilateral reassignment of their files. S1 will adapt exact names after reading their proposals. No duplicate validator, context builder or execution subsystem in S1. Public CR-17 dispatch's request_reference_id resolves an actual validated child request through trusted owner storage; it is not raw JSON admitted on the wrapper's capability alone. Trusted child command ID/contract version for idempotency/audit come from SelectedCommand, never wrapper payload overwriting them.

## Preparatory fixture vectors and boundaries

S5 can prepare: two independently compiled synthetic descriptors sharing generic dispatch; duplicate same-key and different-policy collision; ID-case/Unicode preservation; manifest mismatch and exact positive version including beyond-u64 logical representation; missing/request-result swapped schema fragment; unknown port/handler/owner; unsupported schema fail-closed; reserved OP/SECRET_INTAKE-to-NORMAL downgrade attempts; snapshot replacement with old request pinning and fresh revoke; zero handler counters on every lookup/schema/context/admission refusal. Exact schema bytes/expected hashes and source revision are fixed before execution. Normalization of input representation must not round version or change command identity. Error diagnostics contain no request/credentials.

No tests/fixtures were run or installed in this turn, no synthetic production grant or new handler invented, no Cargo/vendor/D2/DEV08 input changed. Full prompt, approved paths and exact peer bindings remain Chief's common-seam work; not an artificial auditor permission gate. Current deliverable is normative/API proposal; implementation/verification/native qualification NOT_RUN, global DEV09 confirmed start0%, individual credit unassigned, achieved_level=NONE/production_ready=false. No DEV10, deployment or main merge.
