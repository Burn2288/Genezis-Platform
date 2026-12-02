# W3 data review

Reviewed DESIGN_CANDIDATE and 04_GLOSSARY at 9dc96cc. Scope is own DDL/dictionary and compatibility with typed entity schemas. Schema editor owns matching updates; dictionary field changes were sent directly to the entity-schema editor.

| Finding | Answer and status |
| --- | --- |
| D2-W3-DATA-01, P2. Candidate parameters were only OPEN in storage text and had no exact retention/expiry mapping. | RESOLVED in 09_DATA.md, W3 candidate alignment. Q-13/P-R1-01/P-R1-02 numerical candidates map to persisted fields and seconds, all retain PROPOSED status. |
| D2-W3-DATA-02, P2. Physical names differ from canonical glossary. | RESOLVED in same section with aliases and separate provider/admission/commit time semantics. |
| D2-W3-DATA-03, P1. Community primary resource and versioned entry-policy configuration have no concrete persisted reference. | RESOLVED in own DDL/dictionary. community now persists primary_resource_id and positive entry_policy_revision. Deferred same-tenant circular reference semantics and atomic Community/resource creation are documented. Schema editor received exact fields. |
| D2-W3-DATA-04, P1. D2-D02 Plan and EntitlementGrant are not represented by effective entitlement alone. | RESOLVED in own DDL/dictionary. Added plan and entitlement_grant with issuer/scope/provenance/expiry, plus plan_id/grant_id on effective entitlement. Candidate FREE constraints and downgrade semantics are explicit. Schema editor received exact definitions. |
| D2-W3-DATA-05, P2. Root budget terminology may count events instead of action intents. | RESOLVED in own DDL/dictionary. Renamed to intents_reserved/intent_limit, documented atomic whole-plan reservation and enforced nonnegative bounded quota. Entity schema editor and parent received exact names for downstream alignment. |

Checks executed: dictionary now contains 47 entities/494 unique fields; planned schema changes explicitly delivered to editor; own documentation changes pass whitespace validation. No runtime checks. No child tasks started.

## Final normative closure

S4 bb6fd7e and latest cebb159, plus S1 937782b reviewed. Four addressed items are RESOLVED in own DDL/dictionary and the final normative section of §09: explicit proof epochs and one-operation binding; EXPLICIT_CONTEXT audience and selected authorized contexts; DELETION_PENDING admission with immediate visibility denial and versioned cleanup job; unified concrete retention candidates with approval status preserved. Added factor/recovery/browser lifecycle records required by S4 commands. Entity-schema editor received exact dictionary changes. Dictionary now has 55 entities/601 fields. Latest S4 cebb159 closes the earlier TTL disagreement: challenge/proof 300s/120s and idempotency retention 7d now align. No runtime checks or commits.

## S4 field-protocol security closure c5a397

D2-S4-FP-01 RESOLVED in own DDL/dictionary/procedures: correction progress fields are bigint revisions, and durable privacy_store_ack records retain exact tenant, target kind/id, watermark/required revision, manifest digest, subsystem/store/generation and applied revision. Watermark seals nonempty required_consumer manifest at admission. Completion uses all-member checkpoint-ID quorum, not an arbitrary positive revision or stale boolean/minimum. Missing/unknown consumer, generation or checkpoint keeps source/cache/projection/job/restore closed. Schema and state editors received exact changes.

D2-S4-FP-02 RESOLVED in IP-privacy-watermark.write.v1: correction, deletion, update/publish audience narrowing, unpublish, release, capability revoke, owner acceptance and binding disconnect are explicit allowed producers. Each named owner transaction commits source revision/epoch, watermark and invalidation atomically; action text never grants authority. Entry-policy nine fields now have IP-entry-policy.write.v1 explicit assignments and lifecycle. Dictionary now 627 fields including durable checkpoint additions; runtime remains NOT_RUN.
