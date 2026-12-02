# D2-CORRECTION-R1 · Stream 5 interface proposal

Audit authority ea3167e7b4751532341fb3df81c72e1861ae2130, subject3564b6bc4273e6098aec05bdac487e7b91ca189b. Initial interface delivery; six work packages remain active until evidence-backed review.

## Review contract

Every normative object supplies stable ID, owner, authoritative source, input and stored type, writer/coordinator, allowed pre/post states, CAS/creation/replay distinction, error and read projection. Schema conformance and semantic closure have separate outcomes. Public/internal records are checked together; every state transition receives an entity-positive poststate fixture and applicable status/result/event mapping. A missing mapping is an addressable defect, never inferred from a shared field name or general A-ID.

V2 checks require JSON Schema2020-12, local ref registry, actual Gregorian timestamp validation (FormatChecker with explicit calendar fallback for finite UTC fixtures), positive/negative controls, and exact source SHA. Unknown format acceptance is tested with invalid month/day/time, not assumed from keyword presence. Cross-type joins compare public→trusted→writer→storage→read types, nullability, scope discriminators and versions. Each mutation distinguishes absent-create sentinel, existing CAS, idempotent replay and external UNKNOWN.

## Required subject interfaces

S3 supplies COMMAND_CATALOG, INTERNAL_PROTOCOLS, DATA_DICTIONARY, STATE_TRANSITIONS, EVENT_CATALOG and canonical schemas. Bootstrap permit/enrollment, local-only proof binding, tenant/global scope, RESTORE ACK, durable consumer/evaluation/reservation, initial spaces and migration records must expose exact intermediate record IDs and types. S4 supplies one operational profile, detector/window state and typed build/run/config/deployment inputs. S2 supplies exact request/result schema references and role journeys. S1 records each delegated design decision and maintains accepted105 feature scope.

Selected operating profile from chief instruction: daily backup00:00UTC, RPO24h, rolling30d, support weekdays07:00–15:00UTC, RTO4workinghours. Actualdeployment identities, credentials, domains, measured values and legal facts are typed gates; no invented actual values.

## Own deliverables

15_ACCEPTANCE, three-level matrix, requirement and field semantic matrices, examples, reproducible checks, cleanroom walkthrough, current findings, own six-package closure, proposal inputs for30package/24gate/12area integration. Source history is referenced by immutable SHA rather than copied. Root manifest/handoff remain chief ownership.

Runtime NOT_RUN, achieved implementation NONE. Design decisions are attributed to CHIEF_ENGINEER_UNDER_OWNER_DELEGATION with separate evidence; publication reviews exact payload bytes before push. No independent PASS is assigned by Stream5.
