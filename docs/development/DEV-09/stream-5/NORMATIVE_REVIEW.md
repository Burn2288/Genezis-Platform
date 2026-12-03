# S5 normative review — DEV-09 preparatory cut

Status: DESIGN_ONLY / implementation and qualification NOT_RUN. Authority is the
Chief's explicit DEV09 continuation assignment; older DEV09 prohibitions in H8
are superseded for this assigned scope only. No independent audit verdict.

Base H8: 3bc87d5bd23a82f466fd85f2f1be389467006e9e,
tree 5ebfd5bccbb396b86b1b8ffdbd392a3f70f2900a.
Frozen D2 subtree: edc8f929ceea476e7a3a269e6417b69d10247f5f, accepted documentary
carrier 5d1c3262e936c5a2bb3f8cdb1743cee099103842. All citations below resolve at H8;
JSON pointers distinguish exact fields from prose. Referenced inputs are hashed
in PREPARATORY_EVIDENCE.json. No D2 correction or old expectation change proposed.

## Normative sources and consequences

| Ref | H8 source | Required consequence |
| --- | --- | --- |
| N1 | docs/roadmap/TASKS.md §4, lines59–71 | FC-REG-REGISTER/DISPATCH/EXTEND: add synthetic command without editing dispatcher; reject duplicate, unknown version and policy bypass. Full authority integration is milestone19, not implied by DEV09. |
| N2 | docs/d2/v2/03_ARCHITECTURE.md lines7,72,92–97 | Trusted descriptors built before admission; bounded/schema-valid input; server scope and capability/assurance/current checks; handlers receive no raw ingress, SQL connection, transport client or secrets. |
| N3 | docs/d2/v2/08_CONTRACTS.md §1, lines7–13 | Manifest2 canonical child and closed schema, bounded Unicode and positive versions; client selectors never actor/tenant authority. Hidden and absent targets indistinguishable; current revocations before disclosure/effect. |
| N4 | same §2, lines17–19 | Scoped semantic idempotency, original authorized receipt, CAS; mutation/event/audit/receipt/outbox atomic, no external send inside SQL. |
| N5 | same Registry paragraph, line66 | Key=(manifest,child ID,version); trusted static descriptors; reject whole conflicting generation; atomic activation; draining requests retain schema, current revocation never pinned. |
| N6 | COMMAND_CATALOG.json /operations/70 | CR-17.registry.register.v1, MOD-06, system.registry.configure, SYSTEM_TRUSTED_CONFIGURATION; trusted deployment registration, no user plugin code; postcondition registry_generation=old+1, rejected candidate unchanged. |
| N7 | COMMAND_CATALOG.json /operations/71 | CR-17.registry.dispatch.v1, MOD-06, system.registry.dispatch, SESSION; request_reference_id resolves validated concrete schema; target's own transaction and common effect gate. ADMITTED is admission, not child completion. |
| N8 | schemas/CR-17.registry.register.v1.schema.json #/$defs/request and result | Closed request; module_id and descriptor_ids (max100), expected_version/idempotency required; result generation>=2, registered_ids max100. Empty descriptor list is shape-valid, so do not invent schema minItems. |
| N9 | schemas/CR-17.registry.dispatch.v1.schema.json #/$defs/request and result | Closed TENANT selector; command_id/version/reference; result dispatch_id, ADMITTED, operation_id. No arbitrary handler pointer, actor or raw request body in envelope. |
| N10 | schemas/registry-descriptor.schema.json #/oneOf; schemas/op-registry-descriptor.schema.json #/$defs/OpCaseReadDescriptor | Validate exact descriptor branches and schema/resolver/capability/assurance/owner-port/handler tuple; port_ids max30. SECRET_INTAKE/OP_AUTH/OP_CASE cannot be downgraded to NORMAL. |
| N11 | INTERNAL_PROTOCOLS.json /protocols/26, protocol_id IP-command-registration.write.v1; matching schema; command_registration.entity.schema.json | Typed trusted source_records; descriptor canonical SHA256; locked versions/current authority; registered event+redacted audit+receipt atomic; HTTP command_id cannot call internal coordinator/writer. Entity has ACTIVE state; no fabricated lifecycle states. |
| N12 | INTERNAL_PROTOCOLS.json /ordinary_readiness_guard | Missing current roots/head/control/clock/install/config/release/schema/key/privacy/audit barriers closes ordinary paths. Synthetic context is isolated, not product authorization. |
| N13 | CAPABILITY_MATRIX.csv CR-17.registry.register.v1 and dispatch.v1 rows | Recheck actor scope, current epochs, visibility and exact capability/assurance; opaque proof/approval/JIT refs remain selectors. |
| N14 | 15_ACCEPTANCE.md A-58,A-63,D2-05 | Extension without dispatcher diff; fingerprint/count unchanged on conflict; zero handler calls, foreign reads and external effects on denial; explicit negative bypass proofs. |
| N15 | 11_TELEGRAM_REGISTRY.md ingress/mutation/error sections and lines110–114 | Telegram outside Core TX; ambiguous send UNKNOWN. Private normal-lane downgrade forbidden; bootstrap fixed exception grants no generic Registry authority. No Telegram calls required to prove this foundation. |

## Concrete coordination issues, not invented resolutions

1. N6 assigns public Registry MOD-06, while N11 writer.owner_module and
coordinator.owner_module both say MOD-08. Chief must publish an implementation
ownership/port interpretation preserving both frozen contracts. S5 will check
that agreed seam, not silently rewrite D2 or assign a new owner.
2. Full ENGINEER_PROMPT/OWNERSHIP/API_SEAMS and the auditor's exact A–R group names
are pending. A_R_MATRIX.md is an 18-cell preparatory crosswalk, not a claim that
its labels are the unpublished normative labels. Reconcile all cells to the
published assignment before source/control freeze; no cell may be discarded.
3. Schema error enums are broader than operation.errors. Public disclosure of
UNKNOWN_COMMAND/UNSUPPORTED_COMMAND_VERSION follows A-63 authorized-diagnostic
boundary; do not infer an enumeration oracle from enum membership.
4. Runtime schema manifest/version and old draining generation must be distinguished
from current authority epoch. Pinning one cannot freeze the other.
5. No authority/session/MFA/installer implementation is fabricated here. Production
must deny missing prerequisites; positive synthetic admission must be explicitly
isolated and incapable of opening production routes.

## Regression contract

Preserve H8, X8 e8a22ce080bfe4d1b26ee39d0d0433a7d3e2fbf8 and D8
70a01699765f7bbe3175d11499cdeaba8924389f as immutable objects. H8 HANDOFF.md is the
baseline statement, not a new S5 rerun: 310 ordinary (308 default+2 feature-only),
193 isolated/native (160+33), DEV08 A–P16, previous68+21+8+2 matrices, exact37
mandatory tamper names, DEV07 256/257. Preserve named Counters, not just totals;
keep old160 and DEV08 native33 separately attributable. Old39 bytes remain pinned.
New cases/counters are additive, separately identified, never substituted for old
rows. Actual extraction/verification against final composed source remains NOT_RUN.

No product/native/full CI was executed. Engineering verification is not independent
PASS; achieved_level=NONE; production_ready=false. Exactly five existing streams,
no agents/new sessions/delegation. Only stream-5 files are edited in this cut.

## Chief coordination update — published assignment4ffa93c5

The full ENGINEER_PROMPT.txt §6 and OWNERSHIP.md are now consumed from
4ffa93c5 on dev/dev-09-registry-dispatch. A_R_MATRIX.md now uses the exact
normative group names; the preliminary crosswalk is superseded.
Chief resolved the owner interpretation using 03_ARCHITECTURE §6: admission,
physical writer and coordinator are separate roles. MOD06 owns active Registry /
execution; MOD08 owns descriptor/transport and the IP-command-registration writer
and coordinator. This role-specific mapping resolves preparatory issue1; it is
not a blocking D2 contradiction, does not grant generic SQL and changes no D2.
Exact Rust seams remain pending. Only S5-owned qualification/fixtures/stream-5
files are modified; no existing DEV08 programs/tests/fixtures are rewritten.
