# Responses to S4 c5a397 field protocol security review

| ID | State/transaction response | Remaining cross-editor evidence |
| --- | --- | --- |
| D2-S4-FP-01 / P1 | Resolved in own scope. ST-088…ST-093 and §10 require monotonic applied revisions >= exact required watermark, bound to target/subsystem/store generation and durable checkpoints. Missing/stale evidence leaves RUNNING/PENDING with reads/cache/jobs denied. Boolean compatibility is derived only from the complete predicate and cannot replace stored revision evidence. | Matching data/schema/DDL now use bigint revisions and durable privacy_store_ack scoped records; sealed consumer manifest and exact ACK-ID quorum are mandatory. Completion event schemas carry all evidence references. Resolved in consolidated documentary scope. |
| D2-S4-FP-02 / P2 | Resolved in own scope. §10 enumerates registered watermark producer classes and atomic owner revision+invalidation boundary, including correction, audience narrowing, release and revocation. Action labels confer no authority. Immutable entry policy revision writer is a separate trusted owner route. | Exact producer operation allowlist, target assignment and immutable entry-policy protocol now present in data/schema documents. Resolved in consolidated documentary scope. |

Subject is the exact two findings in S4 c5a397 FIELD_PROTOCOL_SECURITY_REVIEW.md. This response is documentary, with future semantic-negative stale-checkpoint/cache/jobs/restore cases, runtime NOT_RUN. No commit or child tasks.

Final completion evidence uses sealed required_consumers, manifest_digest, watermark/target revisions, exact scoped ACK IDs and current generation. Aggregate minima never establish quorum. Runtime NOT_RUN.
