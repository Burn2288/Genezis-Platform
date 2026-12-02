# D2-CORRECTION-R1 · State/delivery closure

Editor /root/d2_states. Assignment covers full stateful scope and audit A01…A08, not only the original contradictory rows. Audit ea3167e package includes the main report, assignment, delegation, findings/work/gate/progress tables, three reviews, reproduction checks and evidence. All22 manifest entries matched size/SHA-256. Original private source bytes were not newly available to this editor; source norms use the accepted D1 and verified source ledger with the correction audit.

| Audit | State/delivery correction |
| --- | --- |
| A01 | Restricted bootstrap session and one-use BootstrapPermit, independent initial control review, FIRST_FACTOR/ADDITIONAL/RECOVERY enrollment modes, FactorEnrollment PENDING→VERIFIED, permit/recovery-authorization consume/expiry/revoke and concurrent completion. |
| A02 | LOCAL_MUTATION binds proof to durable mutation receipt; EXTERNAL_OPERATION binds to Operation. Same-key replay and second-key denial; local publish has no fake external effect. |
| A03 | Closed proof ACTIVE/BOUND/EXPIRED/REVOKED, enrollment PENDING/VERIFIED/EXPIRED/REVOKED and binding STAGED/ACTIVE/DEGRADED/DISABLED. All record/operation inventory, state-schema bindings, event examples and auth status DTO cases checked together. |
| A04 | Tagged TENANT/GLOBAL_OWNER scope with explicit storage mapping, canonical RESTORE manifest member, scoped/current-generation exact ACK quorum and completion evidence; stale/wrong/missing ACK fail closed. |
| A05 | Per-consumer application record, evaluation/event/mode dedup, durable compute-upper-bound reserve BEFORE compute with lease/fence, then atomic whole-plan settlement, reservation/plan/item/outbox/commit evidence, full held compute charge for ambiguous crash; only proven-completion unused refund, partial fan-out restart and late replay fences. |
| A06 | Detector records are owned by normative RuleSpec/data editors. Delivery consumes their typed threshold observations through the same authorized whole-plan/outbox path. Immutable flood observations and numeric bounded windows receive producer protocols rather than fake lifecycle machines. |
| A07 | Immutable initial-space policy frozen on submission, canonical grant dedup (tenant,submission,resource), persisted membership/episode/policy provenance, current eligibility checks, no silent changes to existing grants or unfinished attempts. |
| A08 | DRAFT migration with sealed observed cohort/coverage, migration_epoch/expires_at, member progress/cursor, plan/start/pause/resume/finish/cancel/internal expiry and independent Operations. |

AUTOMATA_INVENTORY.csv classifies every current data entity and public operation. STATE_SCHEMA_BINDINGS.csv provides exact stored state property or the explicit append-fact mapping for MutationReceipt committed_at; FormDraft aliases form_version.DRAFT. Reads/resume/routing have exact non-machine reasons. Every lifecycle-changing command has a transition. Stateful records have closed enums coordinated with the schema editor.

STATE_SCHEMA_VALIDATION.json records destination-property conformance for every transition target and a complete positive event envelope for every transition. AUTH_STATUS_SCHEMA_VALIDATION.json checks complete auth status DTOs, including rejected INVALID proof, COMPLETED enrollment, ISSUED browser and REJECTED approval aliases. These are document-schema checks, not runtime execution. STATE_PROTOCOL_VECTORS.json specifies first/additional/recovery factor paths, local proof consume, scoped restore, per-consumer fan-out, reservation crash/GC, frozen grants and migration restart.

Numerical choices are documented under CHIEF_ENGINEER_UNDER_OWNER_DELEGATION, not personal approvals invented for the owner. Real deployment inputs and future runtime evidence remain typed gates. No product code, live calls, commit or child tasks were performed by this editor.

## Validation boundary

The state destination check validates the exact stored state-property closed enum for every concrete transition target, not arbitrary permissive strings. MutationReceipt is the explicit exception: COMMITTED is derived from the immutable committed_at append fact; it has no fabricated mutable state column. Event checks validate complete closed event envelopes. Auth status checks validate complete record-kind conditional result DTOs. These checks do not claim full-field validity of every possible entity record or semantic execution of the writer. Full-record construction can depend on the separately edited RuleSpec schema and domain fixtures; this editor does not report that optional broader check as passed.

Current inventory covers all75 data entities and127 public operations, with no PENDING_EXACT_MAPPING entries. There are207 transitions with complete per-transition object/schema links. Auth status has38 complete positive cases and4 negative alias controls. This count records coverage, not a percentage of product readiness. The final generated JSON results carry exact validity outcomes and are the authoritative check result.

Stored-alias negative checks reject SAME and CURRENT for stored lifecycle enums (read_projection.CURRENT is the explicit legitimate exception). TeamInvitation was split from CapabilityGrant to preserve invitation ACCEPTED versus grant ACTIVE. Exact check counts reside in generated JSON and supersede intermediate prose counts.


## Final whole-record verification

The current FULL_STATE_RECORD_VALIDATION.json reports207 transitions expanded into218 complete destination-record fixtures, all PASS;88 complete entity fixtures, all PASS; zero FAIL or BLOCKED. A local referencing.Registry resolves schema and EVENT_CATALOG array-pointer resources with absolute file bases; network resolution is forbidden. jsonschema.FormatChecker is enabled. Public transition links validate306 exact request/result/error instances from the current canonical vectors. Event checks validate207 complete event envelopes. Auth status checks validate38 complete result instances and reject4 incompatible state aliases. Earlier property-only counts are supporting checks, not the evidence for this whole-record result. External RuleSpec4a3f42e is present and resolves, so no external-rule blocked class remains.

CE-R1-EVAL-01 is the selected current evaluator protocol: compute admission reserves/debits its upper bound durably before interpreter execution; insufficient admission budget creates zero-hold STOPPED and performs no compute; ambiguous completion burns the held bound and never reruns or refunds on lease expiry. Proven completion alone permits unused-compute refund. All E1/E2/recovery paths lock TENANT minute→RESOURCE minute→root→reservation and settle the original persisted minute. Reservation lifecycle RESERVED→COMMITTED→CLOSED is distinct from EvaluationCommit MATCH/NO_MATCH/STOPPED. Current FactorEnrollment starts PENDING; only nomination/permit/challenge issuance uses ISSUED.
