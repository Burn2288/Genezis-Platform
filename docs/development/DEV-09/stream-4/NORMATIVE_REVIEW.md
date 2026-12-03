# DEV-09 S4 normative review — execution contracts / DEV08

REVIEWED_DESIGN_ONLY; implementation/tests/fixtures execution NOT_RUN. Existing Stream4 personally performs this work, no subagents/new sessions/reviewers/delegation. Exact H8 base `3bc87d5bd23a82f466fd85f2f1be389467006e9e`, tree `5ebfd5bccbb396b86b1b8ffdbd392a3f70f2900a`; retains X8 `e8a22ce080bfe4d1b26ee39d0d0433a7d3e2fbf8` and delivery evidence. Verified frozen D2 tree `edc8f929ceea476e7a3a269e6417b69d10247f5f`. New branch dev/dev-09-stream-4; only this owned directory edited. Historical DEV09 prohibition in H8 AGENTS is superseded by the new explicit assignment, not edited by S4; Chief owns shared instructions and new ownership.

## Dependency and scope

`docs/roadmap/TASKS.md:58–70` task4 depends on transaction/audit task3: versioned handler/schema collection through server context and permitted ports; synthetic extension without dispatcher edit; reject duplicate/unknown version/policy bypass. Full authority integration is later milestone19, not permission to invent identity/installer/session/MFA now. DEV08 accepted for continuation is a limited foundation: `unit_of_work.rs:80` production authority always denies; begin_isolated is debug/feature/Linux only; isolated.rs uses finite FixtureScope/Actor/Child and fixed request/result types. Schema-valid caller data, fixture enums, old receipt or a successful fixture commit cannot admit a real product command. Existing startup remains unavailable-authority, no product readiness.

## Exact normative requirements

| Local ID | Frozen citations | Execution consequence |
| --- | --- | --- |
| S4-EXEC-BIND | 03_ARCHITECTURE.md:33–35,64–70,90–94; registry-descriptor.schema.json oneOf; COMMAND_CATALOG operations[].id/kind/request_schema/result_schema/error_schema | Selected trusted descriptor binds canonical child ID,contract_version,module/handler,all three schema identities and allowed ports. Client never supplies replacement schema/handler/kind. Kind comes from the catalog/closed registration binding; registry descriptor schema does not itself contain a generic execution_kind field. |
| S4-EXEC-DTO | 08_CONTRACTS.md:7–13; common.schema.json; exact per-child schemas | Reject unknown fields,unversioned DTO,wrong scalar/null/type,unpaired surrogate,invalid calendar instant; positive integer semantics remain exact, no binary64 narrowing. Schema validation is distinct from authority and cross-document semantic guards. Registry manifest2 differs from child .v1 version; do not conflate. |
| S4-EXEC-READ | COMMAND_CATALOG CR-01.project.read.v1 kind=query/postcondition READ_SNAPSHOT; corresponding request/result schemas; CAPABILITY_MATRIX same operation row | POST can be read-only. Read returns current authorized snapshot revision,never expected+1 or a write/receipt simply because transport is POST. Require current capability/scope before exposing even a saved result. |
| S4-EXEC-MUTATE | 08_CONTRACTS.md:17–19; 10_DELIVERY_STATES.md:11–19; COMMAND_CATALOG CR-09.rule.draft.save.v1 postcondition and schemas | Create sentinel1 -> actual version1; update -> expected+1,exact current authority and CAS; local mutation/event/audit/receipt/result share UOW. Do not enforce one generic result target across all children: catalog defines exact target/version class. |
| S4-EXEC-REPLAY | 08_CONTRACTS.md:17; 10_DELIVERY_STATES.md:13,19; 15_ACCEPTANCE.md X-06 | Scope+actor+selected child+manifest+target+key bind semantic input/expected_version; request_id/security refs do not make a new domain intent. Same key/payload returns original currently disclosable typed receipt,not current aggregate version. Changed payload conflicts; revoked/deleted scope denies. |
| S4-EXEC-COMMIT | 10_DELIVERY_STATES.md:17,81; IP-audit-event.write.v1 / IP-mutation-receipt.write.v1; accepted DEV08 UnitOfWork/RequiredCompletion/PendingOutput | Audit refusal rolls back protected mutation; pending schema-valid result is not success. Only matching confirmed commit releases local success. NotConfirmed must not become normal success/automatic rerun; explicit same-key recovery reauthorizes. Confirmed-cleanup error preserves knowledge and must not invite duplicate mutation. |
| S4-EXEC-REALM | 08_CONTRACTS.md:11,13; 11_TELEGRAM_REGISTRY.md:110–114; registry descriptor reserved child branches | NORMAL/SECRET_INTAKE cannot impersonate OP_AUTH/OP_CASE,pre-session bootstrap or custody. No fake product actor/scope/OP variant. Ordinary extension must not claim reserved IDs or grant special source exceptions. |
| S4-EXEC-EXTEND | 15_ACCEPTANCE.md A-58,A-63,D2-05; task4 | Trusted synthetic module supplies a complete descriptor+schema+typed handler set through common registration/admission path. No dispatcher command-ID branch,partial publication,generic SQL/transport handle or caller authorization bool. Rejections call handler zero times. |

## Concrete schema readback (examples, not new product handlers)

CR-01.project.read.v1 request requires request_id/scope/input; TENANT scope requires kind/tenant_id and permits optional resource_id; input is closed empty object. Result requires request_id/result/correlation_id; result requires project_id/name/version/state, states STAGED/ACTIVE/DISABLED and optional precisely shaped resource_setup. No input write is authorized by its query kind. Catalog's generic idempotency prose does not override this operation's read-only postcondition.

CR-09.rule.draft.save.v1 request requires request_id/scope/input/idempotency_key/expected_version; input requires rule_id/rule_version/rule/write_mode, rule references rules.schema.json. Result requires rule_id/version/state DRAFT/evaluation NOT_EVALUATED/write_mode; CREATE version=1,UPDATE version>=2. Schema alone does not prove update version==expected+1 or RuleSpec/authority validity; those remain closed owner semantic guards. This review does not implement Rule Engine or execute this production operation.

registry-descriptor.schema.json has closed oneOf branches for ordinary descriptors,OP_AUTH,exact SECRET_INTAKE control verification and OP_CASE. Required command_id/contract_version/module/schema refs/selector_resolver/capability/assurance/port_ids/handler_reference bind a trusted registration, not a JSON capability. Preserve branch-specific fields/policies and reserved-ID downgrade denials; do not simplify the schema to a single permissive DTO. Request/result/error schema references must resolve against a fixed trusted local schema set, no network fetch or client-controlled path.

## Independent fixture/vector preparation (design only)

Prepare finite vectors for: exact child/version/schema tuple; same-shape wrong-child result; wrong manifest vs unsupported child version; unknown/extra/null/Unicode/large exact integer fields; read handler requesting mutation port; attempted pending result before ACK; wrong-TX commit receipt; required audit failure; lost ACK/no normal success plus fresh same-key receipt recovery; replay original version after later update; output serialization failure before protected commit; reserved OP/bootstrap/SECRET_INTAKE IDs; duplicate descriptor and missing result schema; adding a second synthetic handler without dispatcher edits. Count handler invocations and compare full actual SQL rows for mutation fixtures; mocks may exercise pure DTO guards but do not replace PostgreSQL transaction evidence.

## Dependencies and risks to resolve in Chief seams

1. S1 Registry selected-descriptor identity/schema resolver ownership and atomic registration; S2/S3 admission/context/handler ownership must be named before implementing S4 source. No source path is assumed from prior DEV08 ownership.
2. No general JSON Schema validator is assumed available: agree either exact supported trusted-schema subset/closed typed synthetic DTOs,or an approved existing implementation. Never label serde unknown-field checks as full validation of refs/oneOf/conditionals/calendar/exact integers.
3. DEV08 isolated facade accepts only fixed fixture children; arbitrary registered DEV09 IDs must not be relabeled as its create/update child for idempotency/audit attribution. Prefer isolated extension tests invoking the accepted fixture facade with explicit fixture-only identities,unless Chief allocates a precisely bound synthetic adapter preserving selected child/version throughout. Production adapter unavailable.
4. Validate result shape/semantic binding before protected commit where possible; output validation after a durable mutation cannot be described as rollback. Transport serialization/commit uncertainty needs explicit safe error/receipt recovery,not fictitious success or blind retry.
5. Keep HTTP200/202 contract mapping separate from storage CommitStatus and external UNKNOWN. No Telegram IO/listeners/live deployments in this foundation.

Progress: DEV09 confirmed start0%,S4 design delivered for acceptance only; other stream progress/status not observed. No prior DEV08 objects rewritten; no main/DEV10/deployment/audit2. Engineering verification is not independent PASS.

## Consumed input identity (exact H8 blobs)

| Path | Git blob | SHA256 |
| --- | --- | --- |
| `AGENTS.md` | `dd3923310e7ee74a44a000b4e2cc9d0525d9b251` | `31afb177273e7e57b9dfcaf37c171a59454d7be29ad7562db39d253fc2052608` |
| `docs/roadmap/TASKS.md` | `bc71a3a49999debccf05b5adccfa0834f1994044` | `a48c926fc765e5f0a20181814967108dc87646d0626c4ff1fd24ee1c416ea825` |
| `docs/d2/v2/03_ARCHITECTURE.md` | `bfcf308c1301655de3e8bf265c5de5a66ddfc0fc` | `ac66b2c65187ee56d09f722840c37b169ea5fa9b618c066d59e285a4eeb44962` |
| `docs/d2/v2/08_CONTRACTS.md` | `b93f839c8704ac1a21f4945e638748c5016fe79f` | `e5d1c10a908284917b2fa841681b78842452252ee4db7af371a449b6bf5e7ee7` |
| `docs/d2/v2/09_DATA.md` | `69337f1ab08937faa5a506a02d90efcc89c6ca34` | `ab08ab22392087e960f2abd4317da9672ddada95f5285261c762fd4acc45fed8` |
| `docs/d2/v2/10_DELIVERY_STATES.md` | `52d724bd9e9719b376c84827c989a33ea733939b` | `645ebc15a0c77d39d9b407c0f966d196f0c63ca69037f5e19741eb79d03c19bf` |
| `docs/d2/v2/11_TELEGRAM_REGISTRY.md` | `78c707b7c8cd59c38eea25ecb5c8e105de69cf80` | `304986b089fa9e7111f51eeac0f8da726f2e7443a892c9e1176183157217be60` |
| `docs/d2/v2/COMMAND_CATALOG.json` | `bd77e9bd55b30943084dd2a76ebdee20f621acca` | `cc82a17329ed74849fdf1f9fd3ec570cce52c67e3ce03af1322f2460b2c6f50a` |
| `docs/d2/v2/INTERNAL_PROTOCOLS.json` | `6225b019aa4767ae65143198b6cdcf4a2f92a3ba` | `23d43877a2288f74f859c15b027d4fcbca170c5bc090147b802881e040de35da` |
| `docs/d2/v2/CAPABILITY_MATRIX.csv` | `1ab47c9ca72106e39b09cf673c785844fd0063d7` | `c4cad90dd7eaf3ec228d90edc2e527e2c41cab6214b1747dbaaee37bf48f5468` |
| `docs/d2/v2/15_ACCEPTANCE.md` | `2107dba015fd53498fed049a2c66330251f30422` | `4ec2b35292d8d65bb1862cba733499f6781d1707376deab6b63b351a3023efd7` |
| `docs/d2/v2/schemas/registry-descriptor.schema.json` | `81f7d2715b6dd4924978b7a42cdc2b35a9652562` | `5826b9737c856211b0e7cb082b1c3a6e14a8172de0f940cf72c1b04acc1b8204` |
| `docs/d2/v2/schemas/common.schema.json` | `73cb091f5bcbdb5ab2703028a89cfbca5dc525cc` | `33e74b5c950e5c177d688deb1f11dbe38b6f68d3b20f675b68e3a34cad1f1c68` |
| `docs/d2/v2/schemas/CR-01.project.read.v1.schema.json` | `a2f72dab08abbecaa80b12bd6868c1e060da44c6` | `36787b53d1aa7e9a6b2bfcf7997136aea05b244c55f9fea3d056af2a9a2a15de` |
| `docs/d2/v2/schemas/CR-09.rule.draft.save.v1.schema.json` | `582e83a86b6c55ed31303c93897fae17cc792fb3` | `a184497cd61f53ffe1e2e90c41746fde528b10499e347ca468c41439955e98c6` |
| `crates/runtime/src/postgres/unit_of_work.rs` | `0252570d7232c8e2ce1fceeefb188a946d9437cc` | `f77358e6e3e5d2b5c58eb0bbe0da89336e9fa9958a94c9e95621d5b65f8ab7b9` |
| `crates/runtime/src/postgres/unit_of_work/isolated.rs` | `42071517336b7242a1852a95e98a43ea73de4107` | `b578250a96b0fec01f09fc561235f1f5b9f36d8ea0d9a5716f8661a504247bfe` |
| `crates/runtime/src/postgres/transaction_audit.rs` | `1c7bcd50db95b24fcf2e28083fe345faa1ae8186` | `63875c69779e9439928239586587012399ab6fab61eed637ed4028ee89ae3aac` |
| `crates/runtime/src/postgres/idempotency.rs` | `aaed45e1a83e2a4cc8fd3c858e97dc30d190c769` | `e121062f4ced14656d70aa45d809caf5039bb48f7c7524cb47f44f1221f8d434` |
| `crates/runtime/src/postgres/startup.rs` | `fedf211610da9909ba54d8d8753f8c8eb3b96d1d` | `4efae9b57ac2ed07de5ff001ef4f16eeedfdff38d5fe897733934193cd02cac0` |
