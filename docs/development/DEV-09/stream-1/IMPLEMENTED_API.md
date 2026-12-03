# S1 independent algorithm checkpoint

Status PRIVATE_ALGORITHM_PREPARED, not completed Registry or integrated build. Sole source registry.rs at7721925781da266930ad71d7b6b910dbd574316f/tree8637ce881d3584ac5d8e4019c0e9105b0c636dd8. All current helpers PRIVATE, no public/shared API or dummy PolicySpec/ExecutionContract provided. Chief alone owns module wiring. H8/DEV08/D2 inputs preserved; no external production registration path introduced.

Read full prompt/ownership/decisions/baseline4ffa93c5 and newly published common API d2fb5360ed9ff16f5e5b8b683d17f74fcb0c31ab. The latter is now the implementation decision; earlier S1 proposed peer role names are superseded: S2 dispatcher, S3 PolicySpec/admission, S4 BoundSchema/SchemaBindings/ExecutionContract/handlers. MOD06 active Registry and MOD08 transport/descriptor/IP writer are role-specific contracts, not a D2 defect and not a reason to rewrite it.

## Actual helper signatures

- IndexCandidate<K:Ord,V>::build(impl IntoIterator<Item=(K,V)>)->Result<Self,IndexError>: complete temporary BTreeMap, every duplicate key rejects even identical value, no live slot change.
- IndexSnapshot<K,V,G>::get(&K)->Option<&V>, ordered_entries(): exact key only and deterministic ordered iteration.
- SnapshotSlot<K,V,G:Ord>::new(candidate,generation), snapshot()->Result<Arc<IndexSnapshot>,IndexError>, publish(&expected,next,candidate)->Result<(),IndexError>: compare generation and require advancement under one write lock, then replace one complete Arc. Existing references keep old immutable map/generation. Lock poisoning fails closed. No mutable map reference exported.
- IndexError::{DuplicateKey,GenerationConflict,Unavailable}, private fixed categories.

G and K are generic internal algorithms: tests use finite tuple/integer witnesses, NOT a new production version/generation cap or final CommandKey representation. Final wrappers will use exact existing PositiveInteger/OpaqueId semantics. Candidate presently validates uniqueness only; it is NOT a trusted-descriptor/schema validator, fingerprint or policy admission. Its private publish method is an algorithm, not a production registration capability or durable audited activation.

Six tests of complete current source passed through standalone rustc1.85 --test (not extracted blocks, no mock peers): exact tuple/no nearest version/case separation, identical+conflicting duplicate rejection without current snapshot change, stale/nonadvancing generation rejection, old held snapshot across whole replacement, canonical iteration independent of candidate order, two concurrent publish contenders with exactly one expected-generation winner. Raw commands/exits/source/hash/output under stream-1/evidence/algorithm-01. No runtime cargo wiring check, schema/policy/handler claim, native test, accepted old test replay or full CI run. Unit timing is not performance evidence.

## Next agreed integration work

Approved wrappers/signatures are those in Chief API_SEAMS: CommandId/ContractVersion/Manifest/Key, CommandDescriptor(S3 PolicySpec,S4 ExecutionContract), TrustedModuleRegistration, RegistryCandidate/RegistrySnapshot/SelectedCommand/RegistrySlot, exact lookup classifications, fingerprint and reserved-lane/kind/port/owner/schema validation. Executable identifiers are only dev09.fixture.* plus exact dev08.fixture.create.v1/update.v1 bridges; full CR product handlers remain unavailable. Positive versions are not inferred from suffixes, and unknown versions never fall back.

The private algorithms are ready to back those types. Needed actual peer metadata seams: S3 PolicySpec read-only realm/lane/resolver/capability/assurance/current-check/allowed-port identity; S4 ExecutionContract exact schema command/version/manifest/role/source/ref/digest, execution kind, stable handler ID and scoped-port identity. These are frozen trusted metadata for binding/fingerprinting, NOT an authority callback or Debug-text digest. Actual method names will follow peer implementation/Common API through Chief, not invented replacement peer types in S1. Schema classes belong to S4 per approved decision.

Snapshot holders pin descriptor/schema metadata only; proving current revocation on old in-flight selections belongs to actual S3 recheck+S2/S4 integrated path and is NOT passed by this helper test. Fingerprinting, reserved/private/bootstrap downgrade rejection and current policy checks remain actual implementation work; no completion percentage self-awarded. Last confirmed DEV09 global0%, S1 ACTIVE. S2–S5 confirmed initial0% per Chief STREAM_REPORTS, implementation liveness not inferred from commits. Targeted pure algorithm checks use only owned source; all five personally work without new agents or shared-file edits.
