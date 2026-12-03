# DEV-09 S4 execution-contract proposal

PROPOSED_LOCAL_SURFACE_ONLY. Normative and exact H8 hashes: NORMATIVE_REVIEW.md. No source/shared API/fixtures changed. Chief aligns names/ownership with other streams; none of the names below is an approved common API or a request for new authority. S4 proposes only the execution-schema/result integrity boundary. Registry/admission/dispatcher ownership remains with their assigned editors.

## Proposed private contract model

ExecutionContract retains the selected trusted descriptor identity plus exact canonical child ID,child version,wire manifest,module,execution kind and three schema references. Registration resolves these against the pinned trusted schema set and catalog policy before publication. No public `from_json`, client-selected path, Deserialize or constructor from loose IDs/booleans. A handler reference is statically installed executable code, not a string to eval/load from a request. Catalog kind=query remains read-only even over POST; kind=mutation does not confer authority.

SchemaRef is a validated immutable local artifact+JSON pointer, not a URL fetcher. A resolved descriptor's request/result/error schemas must remain the same tuple through admission,execution,replay and response validation. Same JSON shape under another child/version is insufficient. Descriptor execution-kind metadata is an internal catalog binding,not an invented field silently added to frozen registry descriptor JSON.

Proposed S4 type names (all fields private,crate-internal,no public positive constructors): ExecutionContract,ValidatedExecutionInput,CheckedReadOutput,PreparedMutationOutput,CheckedExecutionOutput,ExecutionContractError. Input/result holders omit Debug or redact it; no request payload,secret,session,SQL or driver error in diagnostics. Immutable pure contract metadata may be borrowed; pending results cannot be cloned into authority.

```rust
// Candidate S4-owned functions, no production dispatch entrypoint.
pub(crate) fn validate_input(
    contract: &ExecutionContract,
    wire: &[u8],
) -> Result<ValidatedExecutionInput, ExecutionContractError>;

pub(crate) fn validate_read_output(
    contract: &ExecutionContract,
    input: &ValidatedExecutionInput,
    wire: &[u8],
) -> Result<CheckedReadOutput, ExecutionContractError>;

pub(crate) fn prepare_mutation_output(
    contract: &ExecutionContract,
    input: &ValidatedExecutionInput,
    wire: Vec<u8>,
    pending: crate::postgres::transaction_audit::PendingOutput,
) -> Result<PreparedMutationOutput, ExecutionContractError>;

pub(crate) fn release_mutation_output(
    prepared: PreparedMutationOutput,
    receipt: &crate::postgres::unit_of_work::CommitReceipt,
) -> Result<CheckedExecutionOutput, ExecutionContractError>;
```

These are signatures for Chief discussion, not a proposal that handlers obtain raw UnitOfWork/SQL or construct pending storage facts. A closed coordinator must additionally bind input and output to the same selected descriptor/admitted context. Schema validators never mint server context,capability,proof or production transaction authority. A read result is exposed only through a currently admitted read path; CheckedReadOutput alone is not authorization. S4 cannot define that missing admission constructor locally.

prepare_mutation_output validates/serializes the exact prospective result while rollback is still possible,retains same-execution binding and consumes an actual storage-produced PendingOutput; the coordinator poisons/rolls back the UOW on any validation failure. S4 cannot waive DEV08 RequiredCompletion or audit obligations. release_mutation_output must call PendingOutput::confirmed_result with the actual matching CommitReceipt and check the returned receipt/aggregate/version against the prepared closed result semantics. No loose `committed: bool`,string receipt ID or JSON response supplies that proof. Failure after acknowledged COMMIT cannot be relabeled rollback; preserve confirmed knowledge,deny normal response if needed,and recover via a fresh authorized semantic-key path.

This preparatory signature requires a carefully allocated coordinator: accepted DEV08 public isolated facade currently releases FixtureTransactionResult only after commit,and does NOT expose the pending phase. Do not edit that frozen facade now just to implement these names. If Chief selects reuse without a new internal adapter,S4 can instead validate the closed already-confirmed fixture result and report any output-validation failure as post-commit failure; it must not claim audit rollback in that case. Chief chooses the smaller bound approach and actual paths before implementation.

## Input/result/error validation contract

- Exact child/version/manifest tuple selected server-side,not supplied by input. Validate closed JSON types,required vs optional vs explicit null,exact numbers,known fields,Unicode and exact schema refs. Resolve only the compiled/pinned schema graph. Reject unsupported schema features honestly; no partial validator advertised as general JSON Schema2020-12.
- Cross-document semantics are explicit owner rules: request expected version and exact target/result version relationship,catalog state and result target,receipt replay version,request/correlation binding. Read does not write or increment; a replay may return original version1 while current read is2.
- Product error DTOs must follow common.schema.json Error and catalog branch; fixed safe field-error reasons only. Do not directly serialize TransactionError,SQLSTATE text or pretend CommitNotConfirmed is a successful local200/external202. Missing authority remains a denial before executing a handler or exposing result existence.
- UNKNOWN external Telegram outcome is not local SQL commit uncertainty. No external effect or full operation dispatcher is introduced by this layer.
- OP_AUTH/OP_CASE,SECRET_INTAKE and bootstrap source exceptions remain reserved. Synthetic descriptor registration cannot claim their IDs or bypass capture/privacy/assurance policies. Product scope is TENANT/GLOBAL_OWNER resolved by server context,not arbitrary actor/tenant fields.

## Controlled synthetic extension and DEV08 bridge

Propose a bounded trusted synthetic read contract (closed nonsecret input/output) and a separately registered synthetic protected-mutation descriptor. Add a second synthetic handler through registration/composition only; dispatcher code must not branch on its command ID. The synthetic descriptor is not a new D2 product operation and cannot make real CR-* children executable.

Use accepted DEV08 isolated facade only under its existing all(feature=dev07-isolated-harness,debug_assertions,target_os=linux) boundary with finite synthetic fixture context and fixed create/update contracts. Tests may demonstrate Registry admission followed by explicitly marked fixture execution. They must record BOTH selected synthetic descriptor and actual DEV08 fixture child/version; they cannot claim idempotency/audit were bound to a different arbitrary Registry child. If exact new synthetic child attribution is required,Chief must allocate a narrow new adapter/fixture contract retaining the selected tuple end-to-end before implementation. Never silently map all registered mutations to one DEV08 create/update namespace.

Production mutation route must return unavailable without opening a UOW,using a fixture actor or modifying real DB. No identity/session/MFA/installer producer is fabricated. A caller cannot implement an open authorization trait/callback to turn true into authority. Read fixtures likewise grant no product read access.

## Prepared finite vectors and evidence plan (NOT_RUN)

| Vector | Required observation |
| --- | --- |
| Contract tuple mismatch | Same-shape input/output from another child/version/manifest rejected; handler calls0 on pre-execution failures. |
| Invalid schema | Unknown field,null-vs-missing,wrong integer,Unicode surrogate,unresolved ref/conditional mismatch all deny safely; no general-validator claim from typed DTO parsing alone. |
| Query / mutation separation | Read handler has no mutation port/UOW; current snapshot version unchanged. Registering/querying via POST never grants write authority. |
| Mutation rollback | Actual permitted isolated CAS/audit/receipt/result one transaction; invalid tentative output or audit failure rolls back full tuple. PostgreSQL evidence,not mocks. |
| Commit knowledge | Pending/wrong-TX receipt cannot release output; actual definitive commit rejection or lost ACK emits no normal success. Preserve source/driver/binary subjects separately. |
| Original replay | Same key/payload,current authorization returns exact old receipt/version,no duplicate audit; later current read can differ. Foreign scope/revoked context deny. |
| Synthetic extension | New compiled descriptor+handler+schemas registered without dispatcher edit; atomic duplicate rejection/unsupported version and reserved-ID downgrade denial. |
| Privacy | Diagnostics show fixed error/correlation only; no request/security references/credential/driver text; invalid result cannot leak arbitrary JSON. |

Dependencies to Chief: sole source paths,selected descriptor identity/context types,schema resolver capabilities,read vs mutation port packaging,which existing DEV08 entry is reused,ownership of rollback on result rejection,and synthetic child/version attribution. S4 can prepare vectors/closed DTO layouts independently; it will not implement guessed shared interfaces or edit frozen DEV08 to remove these dependencies. No expensive/full CI; actual checks here are Git-object reads,hashes and documentation diff only. No independent audit/PASS,main/merge/deployment/DEV10. Full agreed scope remains for subsequent coordinated implementation.
