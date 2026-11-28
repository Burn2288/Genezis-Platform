# FIELD_PROTOCOL security review

Subject488e12597b1e48b20ceaf2d0082bf25ee772103f. Reviewer Stream4 /root. Scope inspected: INTERNAL_PROTOCOLS.json privacy/approval/correction/profile deletion/projection procedures, linked state review, exact client source-transform definitions and guards. This is a targeted documentary review, not independent acceptance of all136 fields or runtime validation.

## Remaining defects

| ID | Priority | Exact evidence | Required correction |
| --- | --- | --- | --- |
| D2-S4-FP-01 | P1 | IP-correction-job.write.v1 writes source_applied/projections_applied/jobs_applied/cache_applied as SQL boolean with assignments referring to acknowledged watermark versions. IP-profile-deletion-job.write.v1 correctly uses bigint revisions. | Define explicit boolean derivation ack_version>=required_watermark with durable acknowledgment revisions retained, or change correction fields/schema/DDL to monotonic revisions. Update typed fixtures and ST-088…090 guards. An arbitrary positive acknowledgment or stale true cannot prove the current watermark was applied. |
| D2-S4-FP-02 | P2 | IP-privacy-watermark.write.v1 lists callers delete submission/profile and unpublish only, while source actions include CORRECT and REVOKE and projection fencing also applies to corrections, audience narrowing and release. | Enumerate the permitted correction/update/release/revocation callers or their explicit owner transaction links. Demonstrate each watermark producer commits target revision and invalidation atomically. Do not infer authority from action text or generic trusted_context. |

## Confirmed within review scope

Client FSEM-183/194 maps exactly validated SourceAnswer to stored answers.source/self_report, accepted_rules=true, without copying authority or observed/campaign evidence. Frozen choice validation, local membership episode ownership, CAS and same-key payload conflict are explicit. Privacy-deleted receipts cannot restore answers. Two client transforms are internal owner writes, not new public routes.

Approval writer derives approver from independent authenticated context, with capability/assurance recheck. Internal callers are trusted owner ports and cannot be invoked through HTTP. Current epochs/watermarks precede writes/read delivery, missing authority fails closed. Profile cleanup accepts DELETION_PENDING/DELETED sources, uses monotonic subsystem acknowledgments and keeps visibility denied until completion. No scope bypass was found in these stated guards; this conclusion depends on their future implementation.

The public surface remains119 operations. Runtime/semantic vectors NOT_RUN. Review text contains public source identifiers and specification findings only; reviewed for credentials and personal data before publication, none identified. No new children; previous children done.
