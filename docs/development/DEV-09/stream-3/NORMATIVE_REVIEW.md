# S3 DEV09 policy path — normative review

Exact H8 base3bc87d5bd23a82f466fd85f2f1be389467006e9e,
tree5ebfd5bccbb396b86b1b8ffdbd392a3f70f2900a. H8 carries accepted bounded DEV08
X8e8a22ce080bfe4d1b26ee39d0d0433a7d3e2fbf8 and delivery evidence; it is not main.
Frozen D2 subtree edc8f929ceea476e7a3a269e6417b69d10247f5f retained. New DEV09
authorization supersedes historical DEV09 prohibition. Main/merge/deployment/DEV10
and any independent-audit claim remain excluded. Personal work only, no delegation.

This is the assigned preparation, NOT policy implementation or qualification.
Only stream-3 documents added. Shared API/ownership remain Chief's decision.

## Exact citations and policy disposition

References are docs/d2/v2 at H8 unless noted; exact input blobs/hashes in INPUTS.json.

| Source / requirement | Required S3 behavior |
| --- | --- |
| 03_ARCHITECTURE.md:80,88,92; common admission / TX-01 | Registry resolves trusted descriptor before common admission; target/current authoritative epoch and expected version validated; missing handler or common guard cannot be bypassed by direct call. Mutation/audit/idempotency retain one UOW, external effects outside TX. |
| 08_CONTRACTS.md:7–13 | Manifest2 closed request DTOs; scope selector is NOT authoritative actor/principal/audience/owner/scope. GLOBAL_OWNER owner_subject_id comes from verified session, never client UID. Hidden/missing share NOT_FOUND. Current PEP/PDP, privacy/revocation watermarks precede receipt delivery/effect. |
| 08_CONTRACTS.md:17–19 | Exact trusted scope/actor/child/version/target replay identity; saved receipt is historical, not permission. Same-key replay must reauthorize; expected version/intent binding cannot be swapped via security references. |
| 08_CONTRACTS.md:64–66 | Registry key=(manifest,child ID,version); trusted static module tuple includes schemas/resolver/capability/assurance/handler/scoped ports. Handler receives validated DTO+immutable server context, no raw SQL/secrets/direct-send port. Generation drain pins schema, not stale revocation authority. |
| 11_TELEGRAM_REGISTRY.md:3,107,110–116 | NORMAL/SECRET_INTAKE distinct from reserved ten OP_AUTH/six OP_CASE IDs. Actual private OpSession middleware/source tuple mandatory; tenant cookie/install role/body flags cannot select OP realm. Bootstrap is one fixed pre-session exception, not generic Registry authority. RecoveryControl/ReadyAck missing or stale closes ordinary startup/reads/mutations/workers. |
| COMMAND_CATALOG.json:8918–9008; CR-17.registry.dispatch.v1 | Parent system.registry.dispatch does not itself authorize selected child. Internal validated request reference resolves exact child schema; server context generated; common admission/effect gate mandatory; unknown ID/version no handler. catalog owner MOD-06/capability SESSION does not replace child's stronger exact policy. |
| COMMAND_CATALOG.json:8799 onward; CR-17.registry.register.v1 | system.registry.configure/SYSTEM_TRUSTED_CONFIGURATION is trusted module registration, not self-reported module_id or a public route to attach arbitrary handler. |
| schemas/registry-descriptor.schema.json:17–71,123 onward,239 | Closed descriptor branch fields; NORMAL/SECRET_INTAKE and reserved private child exclusion. No caller-supplied handler/capability/resolver/policy tuple. |
| schemas/op-registry-descriptor.schema.json#/$defs/OpCaseReadDescriptor | Exact command/module/request/result/error/capability/assurance/handler/selector_resolver/OP_CASE/port tuple; own-status and diagnostics have different requirements. No universal JIT/approval prerequisite assigned to every private read. |
| schemas/CR-17.registry.dispatch.v1.schema.json#/$defs/request | command_id/version/request_reference_id and scope/security references are request selectors; closed DTO excludes trusted context. command_version cannot forge admitted server descriptor identity. |
| schemas/common.schema.json#/$defs/ScopeSelector,AuthorityScope | Tagged TENANT/GLOBAL_OWNER shape and server owner identity distinct. Shape validation is necessary, never proof of current membership/capability. |
| CAPABILITY_MATRIX.csv:72–73 and exact per-child rows | Configure/dispatch parent authority and actual selected child authority remain separate; exact proof/approval/JIT/expiry/revoke/audience/intent/version checked by source owner. Do not blanket-conflate product StepUpProof and private OpProof. |
| INTERNAL_PROTOCOLS.json:153 and analogous caller_semantics clauses | Trusted internal ports are not public Registry registrations; same-shaped IDs/body caller_id cannot authenticate an internal module. |
| 15_ACCEPTANCE.md:32,145 and D2-07 / schema-vs-semantic contract | JSON Schema validates form, not authorization/CAS/uniqueness. Child authority/tx/idempotency must be exact; family alias is not universal operation. |
| docs/roadmap/TASKS.md:58–70; task4 / FC-REG-REGISTER,FC-REG-DISPATCH,FC-REG-EXTEND | Depends on task3; new synthetic command without dispatcher edits, duplicate/unknown version/policy bypass denied. Full authority integration is later milestone19, not permission to pretend it exists in DEV09. |

## H8 prerequisites actually present / absent

Accepted DEV08 supplies owned UOW, CAS and same-transaction replay/audit foundation
under finite synthetic fixture authority. postgres/idempotency.rs:46 finite fixture
context,111 production_context unconditional AuthorityUnavailable;458 onward actual
fixture fact checks are not a product Identity/Session/PDP implementation. Its
unit_of_work::isolated::execute_fixture remains debug feature-only. No S3 DEV09 code
may reinterpret these fixture selectors/allowed flags as product authority.

Production identity/session/MFA/proof issuers, full Registry product bindings,
private OP middleware and installer/source admission are missing prerequisites,
not inherited from release verification or accepted engineering tests. Preserve
fail-closed startup and product transaction authority. A policy decision from a
static descriptor alone cannot authorize production. Missing authority returns a
fixed unavailable/unauthenticated denial before handler/UOW/side effect.

Schema-valid absent security references can require semantic STEP_UP_REQUIRED;
missing source itself is unavailable. Use exact selected child error codec and
current knowledge; do not leak hidden target existence through internal diagnostics.
No external transport, Telegram operation, session mint/MFA, provider IO, OP_CASE
engine or production installer in this S3 task.

## Concrete preparation tests (NOT_RUN)

- Selector/body actor/UID/tenant/owner/security reference spoof never constructs
  trusted context; GLOBAL_OWNER selector cannot choose an owner subject.
- Product context cannot invoke OP child; OP context cannot gain ordinary owner
  rights; reserved private ID cannot be registered as NORMAL or SECRET_INTAKE.
- Correctly shaped descriptor from wrong module/handler/schema/resolver tuple fails.
- Descriptor operation/version/generation mismatch with validated request or sealed
  policy call fails; unknown version and direct handler bypass produce zero calls.
- Missing session/proof/private-source/restore head stays missing; receipt presence,
  bool authorized or existing DEV08 fixture admission never fills the gap.
- Pinned old Registry generation retains codec but must recheck fresh revocation;
  withdrawn scope/epoch/privacy state blocks replay/effect.
- Finite isolated allowed/denied/expired/revoked/foreign-scope fixture scenarios
  exercise common policy path with explicit test provenance, not production users.
- Debug/error outputs contain fixed codes/correlation only, no raw context/secret.

No tests/native/CI run in preparation. No extra production checks rewritten.
Dependencies/risks: Chief descriptor/request handles and physical ownership;
common schema engine/error codec; single dispatcher-only handler reachability;
explicit current-policy recheck seam and closed synthetic test source. Proposed
names in API_PROPOSAL are local design candidates, not an imposed common API.
