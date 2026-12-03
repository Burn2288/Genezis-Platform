# S1 DEV-09 Registry normative review

Status DESIGN_READBACK / implementation NOT_RUN. Exact base H8 3bc87d5bd23a82f466fd85f2f1be389467006e9e, tree5ebfd5bccbb396b86b1b8ffdbd392a3f70f2900a. Verified docs/d2/v2 subtree edc8f929ceea476e7a3a269e6417b69d10247f5f. H8 carries accepted X8 e8a22ce080bfe4d1b26ee39d0d0433a7d3e2fbf8 and D8 evidence; DEV08 objects are inputs, not editable DEV09 implementation. New dev/dev-09-stream-1 starts at H8 exactly. No main push/merge; main e235e7c64d75cbc8a2023b845ddb889b8168989c remains unchanged.

New explicit DEV09 authorization supersedes old DEV09 prohibition in historical AGENTS.md; Chief owns shared directive/docs updates. S1 changes only this stream's new documents. Exactly the existing five streams work personally; no subagents/new sessions/reviewers/workers/delegation. No source/shared file edit before common API/ownership. Full DEV09 prompt and final S2–S4 role/path assignment remain Chief inputs; this proposal does not preempt them.

## Task dependency and scope

ROADMAP task4 (docs/roadmap/TASKS.md:58–70) depends on task3. Exit is a synthetic command added without dispatcher modification, duplicate/unknown version/policy bypass rejection. Full authority integration is explicitly deferred to milestone19. DEV08 supplies accepted local transaction machinery; its isolated actors/claims are not general Registry identity/admission. Sessions/MFA/identity/PDP/installer/current epoch producers remain missing and must deny production execution. Registry metadata lookup does not resolve any of these prerequisites.

## Normative trace

Line numbers below refer to frozen H8 D2; JSON pointers are authoritative where schemas are referenced. DEV09-S1-* are proposed local trace IDs, not replacement D2 requirement IDs.

| Local requirement | Source | Exact consequence |
| --- | --- | --- |
| DEV09-S1-KEY | 08_CONTRACTS.md:7–11,64–66; registry-descriptor.schema.json oneOf branches/properties command_id,contract_version | Key includes manifest + exact child ID + positive contract version. Do not equate manifest2 with .v1 suffix or choose a nearest/latest fallback. Preserve 1..128 Unicode-scalar ID representation and existing PositiveInteger semantics without new u32/u64/f64 cap. |
| DEV09-S1-TRUST | COMMAND_CATALOG.json operations CR-17.registry.register.v1 (8799 onward), capability/assurance/semantics; CAPABILITY_MATRIX.csv:72 | Trusted deployment static descriptor registration, no user plugin/code path. module/handler/ports/capability/schema links come from trusted module source, not dispatch payload. system.registry.configure/SYSTEM_TRUSTED_CONFIGURATION metadata is not an implemented grant. |
| DEV09-S1-SCHEMAS | 08_CONTRACTS.md:7,9,66; schemas/registry-descriptor.schema.json required properties and additionalProperties:false | Request/result/error bindings must be concrete exact schema/fragment/manifest, selected together. Binding a URI or hash alone does not validate JSON. Unknown fields/nullable/Unicode/positive integer semantics remain S2 validation requirements. No remote $ref, directory traversal or caller-replaced schema. |
| DEV09-S1-ATOMIC | 08_CONTRACTS.md:66; 15_ACCEPTANCE.md A-58:97/A-63:107; CR-17.register transaction | Duplicate/conflicting candidate rejected as a whole; previous generation/count/fingerprint unchanged. Draining request pins its selected generation/schema, while current revocation/authority remains freshly checked. Memory publication is not a durable audit/registration receipt. |
| DEV09-S1-CHILD | COMMAND_CATALOG.json CR-17.registry.dispatch.v1 (8918 onward); schemas/CR-17.registry.dispatch.v1.schema.json#/$defs/request/properties/input | command_id,command_version,request_reference_id select the actual child. The wrapper's own contract/capability does not replace child's schema/owner/policy/semantic identity. Internal validated request reference, not raw handler invocation. Unknown/unsupported selection means zero handler calls. |
| DEV09-S1-PORTS | 03_ARCHITECTURE.md:33,35,59–76; INTERNAL_PROTOCOLS.json caller_semantics, e.g.:153 | MOD06 runtime Registry/execution coordinator, MOD08 transport/DTO admission; handlers receive immutable server context plus declared owner-scoped ports, no SQL/secrets/direct Telegram send. Internal IP names are trusted ports, not public Registry registrations. |
| DEV09-S1-REGISTER-WRITER | INTERNAL_PROTOCOLS.json IP-command-registration.write.v1:4262–4384; ST-121; schemas/command_registration.entity.schema.json | Static validated immutable module descriptor + canonical descriptor SHA256, CAS aggregate fields, event/audit/dedup under current authority. Writer ownership says MOD08 while Registry runtime ownership is MOD06: maintain declared port/coordinator separation; do not silently relabel D2 or confer both authorities to an S1 builder. |
| DEV09-S1-LANES | registry-descriptor.schema.json oneOf0–4; op-registry-descriptor.schema.json#/$defs/OpCaseReadDescriptor; 11_TELEGRAM_REGISTRY.md:110–114 | Reserved OP_AUTH ten IDs, OP_CASE four mutation IDs and OP_CASE read descriptors cannot downgrade to NORMAL/SECRET_INTAKE. Custody intake and resource-control verify have distinct closed SECRET_INTAKE policies, not one permissive normal handler. Bootstrap fixed pre-session exception is not generic Registry authority. |
| DEV09-S1-ERROR | 15_ACCEPTANCE.md A-63:107; 08_CONTRACTS.md:11–13 | UNKNOWN_COMMAND/UNSUPPORTED_COMMAND_VERSION only in allowed diagnostics; outer policy must mask hidden context/target existence. No request/payload/credentials/raw SQL in errors. Handler counter zero on every refusal. |

Additional schema details read directly: descriptor requires command_id,contract_version,module_id,request_schema,result_schema,error_schema,selector_resolver,capability,assurance_policy,port_ids,handler_reference. Port list max30 is a descriptor bound, NOT a global Registry capacity. CR-17.register input descriptor_ids max100 is a request-batch bound, NOT total registered-command limit. Frozen catalog has146 operation records; that number is an inventory, not146 implemented handlers or permission to fake them.

The five descriptor union branches are ordinary/legacy custody SECRET_INTAKE, OP_AUTH, dedicated resource-control SECRET_INTAKE, OP_CASE mutations, and referenced OpCaseReadDescriptor. Whole special policy bundles matter; preserving only a dispatch_lane string is insufficient. Unsupported special lanes stay unavailable rather than being parsed as NORMAL. Exact reserved-ID sets must be derived from frozen branches/OP descriptor schema, not prefix heuristics or guessed case normalization.

## Concrete boundaries and unresolved prerequisites

1. Metadata registration/selectability is not execution/admission authority. No public bool/trait callback can claim current session/capability/proof. Production dispatcher must remain fail-closed when trusted context is unavailable.
2. CR-17 registration's static descriptor IDs do not authorize arbitrary request-provided schema bytes/function pointers/SQL identifiers or plugin loading. Synthetic extension is a controlled compiled module addition in isolated contour.
3. Schema binding is S1 responsibility; executing exact request/result/error validators is a coordinated S2/S4 responsibility. Existing dependencies do not automatically provide a full JSON Schema2020-12 engine. Decide finite supported validators and fail closed for unsupported bindings; do not call schema hashes validation.
4. Snapshot generation and descriptor fingerprint must cover all policy/schema/port/handler metadata with deterministic canonicalization; function addresses/debug formatting are not stable fingerprints. Rejected build must not modify a live slot. Atomic in-memory swap does not prove a durable CR-17 register transaction/audit was committed.
5. The accepted UoW cannot mint actor/session authority; do not reuse DEV08 fixture identity as a production context. Broad product handlers, Telegram effects, OP/JIT/bootstrap flows, durable registration installer/authority and DEV10 are not silently included.

## Preparatory verification plan (all NOT_RUN)

| Scenario | Required evidence |
| --- | --- |
| Exact key lookup | Manifest2 child/version match; case/Unicode-preserved selectors; no suffix-derived version, no other-generation fallback. |
| Same-key duplicate | Even identical duplicate rejects complete candidate; count/fingerprint/current generation before/after unchanged, no handler call. |
| Unknown ID/version/manifest | Distinct fixed internal categories, masked outward where required; zero handler calls. Positive versions beyond machine integer range are represented exactly and not rounded to a registered version. |
| Bad schema/ports/owner | Missing fragment, cross-manifest role swap, caller URI/path, unsupported schema, undeclared handler port and mismatched module all reject before activation/dispatch. |
| Extensibility | Register second compiled synthetic module without changing generic dispatcher; no arbitrary user callback/plugin loader. |
| Snapshot switch | Old in-flight selection retains exact old validator/descriptor; new lookup sees complete new generation; current revoke denies old in-flight execution. |
| Private-lane downgrade | Every reserved special ID rejected in NORMAL even if capability string is supplied; missing policy/context never routed to generic handler. |
| Policy bypass | Raw request/forged selector/handler key cannot construct admitted invocation; no direct SQL/secret/direct-send port. |

Actual checks this turn: Git exact H8/tree/D2 verification, static normative/schema/catalog reading, own document diff checks only. Build/unit/native/CI/application/schema conformance runs NOT_RUN. No independent PASS or achieved level; production_ready=false. Global DEV09 confirmed start0%; no per-stream credit inferred before agreed weights. Remaining dependency: Chief common roles/ownership, schema-validator and handler binding seams; independent design work is delivered now without waiting for auditor type-name permission.
