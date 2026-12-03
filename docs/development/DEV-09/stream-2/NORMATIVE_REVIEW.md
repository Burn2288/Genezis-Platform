# DEV-09 S2 — normative readback

Status: DOCUMENTARY REVIEW; runtime NOT_RUN. Prepared personally by existing S2 without subagents/delegation. This is not independent audit or implementation acceptance.

## Provenance

Repository Burn2288/Genezis-Platform. Work branch `dev/dev-09-stream-2` starts at exact H8 `3bc87d5bd23a82f466fd85f2f1be389467006e9e`, tree `5ebfd5bccbb396b86b1b8ffdbd392a3f70f2900a`. D2 at H8 is subtree `edc8f929ceea476e7a3a269e6417b69d10247f5f`, accepted D2 source `5d1c3262e936c5a2bb3f8cdb1743cee099103842`. New authorization/ownership read from Chief `4ffa93c5` on `dev/dev-09-registry-dispatch`; earlier DEV09 prohibition superseded by explicit assignment. No shared source edits authorized before seam approval.

All D2 paths below are relative to `docs/d2/v2/` at that accepted source. JSON references use exact semantic ID/pointer rather than unstable line numbers.

## Requirement-to-design mapping

| Requirement | Exact normative source | S2 consequence / dependency |
|---|---|---|
| One common admission path | `03_ARCHITECTURE.md:35`, `:92`; `08_CONTRACTS.md:64–66` (§8) | Descriptor-driven sequence, no per-child routing. MOD08 DTO/transport and MOD06 active Registry/execution remain separate responsibilities. |
| Exact lookup and immutable generation | `08_CONTRACTS.md:66`; `15_ACCEPTANCE.md:107` A-63 | `(manifest,child,version)` lookup; no fallback. Duplicate rejects entire generation. Pin schema/handler during drain; current revocation remains live. S1 owns mechanism. |
| Extensibility and absence of effects on denial | `15_ACCEPTANCE.md:97` A-58; `:107` A-63 | New synthetic descriptor without dispatcher diff; zero invocation/effect counters on refusals; scoped ports prevent foreign read/direct send. |
| Strict selected DTO | `08_CONTRACTS.md:7–9`; `schemas/registry-descriptor.schema.json#/oneOf`; `schemas/common.schema.json#/$defs/Version` | Exact schema refs, closed unknown fields, correct nullable unions, bounded strict decode, no floating-point version coercion. S4 owns validation boundary. |
| Client selectors are not authority | `08_CONTRACTS.md:11`; `03_ARCHITECTURE.md:92`; `COMMAND_CATALOG.json` entry id=`CR-17.registry.dispatch.v1`, fields `semantics`, `scope_policy` | S3 derives identity/scope/audience and selected operation context; neither input UID/scope nor registration module string authenticates caller. |
| Mandatory selected capability/assurance | `CAPABILITY_MATRIX.csv` rows `CR-17.registry.register.v1` and `CR-17.registry.dispatch.v1`; `08_CONTRACTS.md:11–13` | Register requires system.registry.configure/SYSTEM_TRUSTED_CONFIGURATION; dispatch system.registry.dispatch/SESSION does not grant target child capability. Selected child requirements still apply. Missing security reference may pass schema but must fail semantic policy. |
| Typed scoped execution only | `08_CONTRACTS.md:66`; `03_ARCHITECTURE.md:33–35` | Validated DTO + immutable context; exact owned ports. No generic SQL, secret or direct-send interface. S4 controls effects/UoW. |
| Typed safe error visibility | `08_CONTRACTS.md:13`; `15_ACCEPTANCE.md:107`, `:114`; `schemas/CR-17.registry.dispatch.v1.schema.json#/$defs/error` | Restricted lookup diagnostics, safe canonical wire code, no backend/payload string. Canonical code presence alone does not authorize public disclosure. |
| Replay and transactional integrity | `08_CONTRACTS.md:17–19`, `:40`, `:66`; catalog dispatch `idempotency`, `concurrency`, `delivery`, `postcondition` | Selected server child participates in intent identity; same-key replay rechecks current visibility. Output validation/required audit before commit; external I/O outside SQL. Dispatcher must preserve S4/DEV08 outcome uncertainty. |
| Trusted registration sources | `INTERNAL_PROTOCOLS.json#/protocols` entry protocol_id=`IP-command-registration.write.v1`, `inputs.source_records`, `coordinator`; `schemas/IP-command-registration.write.v1.schema.json#/$defs/request` | Descriptor module/version/digest from trusted static loader, not dispatch payload. Internal writer/coordinator is not an HTTP-routable Registry command. S1 builds generation; S2 cannot implement public arbitrary registration. |
| Separate OP and secret lanes | `03_ARCHITECTURE.md:146–148`, `:170`; `11_TELEGRAM_REGISTRY.md:112–114`; `schemas/registry-descriptor.schema.json#/oneOf`; `schemas/op-registry-descriptor.schema.json#/$defs/OpCaseReadDescriptor` | Reserved private children cannot downgrade. Real sealed private ingress/session required; tenant/install credentials cannot promote. Normal handlers never receive raw token. Missing adapters stay unavailable. |
| Bounded task and unavailable production authority | `docs/roadmap/TASKS.md:58–71` (repository root); Chief ENGINEER_PROMPT §§4,9 | Limited foundation, finite isolated commands; no identity/session/MFA/bootstrap/live Telegram/deployment implementation. No production authorization inferred from isolated success. |

## Important distinctions and risks

1. `CR-17.registry.dispatch.v1` schema request carries `input.command_id`, positive `command_version`, `request_reference_id`, plus mutation envelope. It is not a generic arbitrary embedded child DTO. Catalog semantics require an internal validated request reference. Its result has dispatch_id/state=ADMITTED/operation_id; postcondition explicitly says admission is not fabricated domain version and child outcome is obtained from its own contract. Keep internal common execution reply separate from public CR-17 receipt. No public CR-17 product implementation is claimed.
2. `registry-descriptor` has multiple closed lanes, including separate OP_AUTH, OP_CASE and exact secret-intake policies; it is not merely a flat NORMAL struct. Schema reserved-ID checks belong to descriptor validation; dispatcher executes a generic lane check. OP_CASE reader exact tuple and selected error codec remain private; request `caller_id`/same-shaped IDs do not authenticate a module.
3. General positive contract version has minimum 1 and no JSON maximum. Existing `contracts::PositiveInteger` compares exact numbers without f64/expansion; OpaqueId preserves exact Unicode/whitespace and 1..128 scalar constraint. PostgreSQL bigint writer compatibility is a separate checked boundary, not a new wire limit.
4. Schema validity cannot prove current authorization, idempotency, CAS, receipt/audit joins or semantic cross-field equality. A generic schema stub or always-allow public policy trait would violate the task. S3 context and proof construction must remain sealed and finite fixture authority cannot reach production execution.
5. Validating protected output only after commit could return an error after irreversible mutation. S4 must validate the candidate result in the protected transaction and enforce completion obligations; encoding/commit uncertainty is separately typed and never converted into success or automatic retry.
6. Configured old generation does not freeze revocation/readiness/privacy. These checks occur before disclosure and effects; an old receipt or pinned descriptor cannot resurrect access.

## Existing H8 boundaries inspected

`crates/contracts/src/lib.rs` OpaqueId and `positive_integer.rs` are representation primitives, not authority. `crates/runtime/src/postgres/record_version.rs` separates logical Version from checked PostgreSQL representation. `postgres/unit_of_work.rs:80` production `require_product_transaction_authority` returns AuthorityUnavailable; UoW begin_isolated is gated and owns completion/commit machinery. No request in DEV09 preparation changes these or grants fixture authority product permissions. Exact reuse API for mutation execution remains S4's responsibility; S2 proposes no raw connection access.

## Review evidence and limits

Performed: fetched origin; verified H8 HEAD/tree and frozen subtree with git rev-parse; read assignment and ownership; read cited architectural/contract/acceptance passages, relevant catalog/capability rows, registration protocol, targeted schema structures and H8 primitive/UoW definitions. Large initial dumps were truncated; only bounded targeted follow-up content supports this review. This is not exhaustive line-by-line validation of every product schema or all 146 operations.

Build, unit/integration/isolated/PostgreSQL tests, full CI, handler execution and tamper controls: NOT_RUN (documentation-only preparation). No existing tests/fixtures/expectations changed. Documentation diff/ownership and frozen-input equality must be checked before publication; final commit/tree are reported in handoff outside these documents to avoid self-reference.

Remaining: Chief approves shared seams and numeric resource bounds; S1/S3/S4 provide agreed implementations, then S2 implements its one source file and S5 qualifies exact integrated source. Overall DEV09 confirmed progress remains 0% (delta 0); no peer percentages inferred. Preparation is ready for Chief review, not a PASS or full S2 completion. Main, D2 and accepted DEV08 objects retained; achieved_level=NONE, production_ready=false; no merge/deployment/DEV10/audit2.
