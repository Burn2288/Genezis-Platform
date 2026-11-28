# FIELD_PROTOCOL final schema closure · FP-01 / FP-02

Source review: S4 `c5a397`, FIELD_PROTOCOL_SECURITY_REVIEW.md. Current coordinated data is630 authoritative fields. This record consolidates schema/DDL/internal-procedure/vector closure; earlier own-scope responses are historical checkpoints. Runtime remains NOT_RUN.

| Finding | Final editor response and exact artifacts |
| --- | --- |
| D2-S4-FP-01 / P1 | RESOLVED editor-side. correction_job four *_applied fields are monotonic bigint revisions; entity schema rejects true/false. A revision is only a summary after durable privacy_store_ack quorum, never standalone evidence. Each checkpoint persists ID/version, tenant, watermark ID/revision, target kind/ID/revision, required/applied revision, subsystem/store/generation/projection_kind, manifest digest and acknowledgment time. privacy_watermark seals nonempty required_consumers plus digest over its ID/version, target scope/revision and stable ordered consumer set. privacy-checkpoint.schema.json completion request uses those exact entity records; completion result carries exact checkpoint IDs, watermark/target revisions and digest. Missing, stale or foreign records preserve RUNNING/PENDING and visibility deny. |
| D2-S4-FP-02 / P2 | RESOLVED editor-side. IP-privacy-watermark.write.v1 explicitly enumerates correction, deletion, audience narrowing/update, unpublish, handle release, capability revoke, owner acceptance and binding disconnect. Its closed internal request now has caller_id constrained to the exact allowlist and conditional caller→action match. Authority derives from actual owner dispatcher/transaction, never action text. Each source revision/epoch, watermark and invalidation is committed atomically. Procedure guards, algorithm references and actual119 registered caller IDs are checked. |

## Exact durable checkpoint comparison

Owner loads the persisted watermark and its immutable required_consumer manifest. It recomputes manifest_digest using the canonical UTF-8 JSON object containing watermark id/version, tenant_id, target_kind/target_id/target_version and consumers sorted by subsystem/store_id/store_generation/null-safe projection_kind. Caller-provided digest never establishes truth. The manifest is sealed from the authenticated current store registry, not chosen by a user. Empty manifests are invalid.

For every required member, find a durable checkpoint with exact tenant, watermark_id, watermark_revision, target_kind/target_id, target_revision=required_revision=watermark.target_version, manifest_digest, subsystem/store_id/store_generation and null-safe projection_kind. Confirm it is from that authenticated consumer's durable store read-back. applied_revision must meet the required revision. Duplicate copies of one checkpoint count once; one store acknowledgment cannot satisfy another consumer. Checkpoints from a prior store generation or manifest revision are inapplicable even when their integer is positive.

Only after all required members pass may the owner summarize per-subsystem minima and set confirmed. The completion receipt/event retains the exact matched checkpoint IDs and manifest identity. Missing members produce zero/no-proof summary for that category, keep the job pending and keep protected reads/cache/jobs/restore closed. Source mutation or store rebuild changing the required generation seals a new manifest revision and invalidates prior completion for that generation. Replay loads current authoritative scope/revision and cannot reuse an old true or old-generation acknowledgment.

## Typed entry-policy and closure graph

IP-entry-policy.write.v1 now owns all nine entry_policy fields through a closed request/result schema, immutable published version and reciprocal Community/resource owner transaction. No public route was added. Original136 missing fields are preserved exactly in FIELD_PROTOCOL_CLOSURE_136.csv. Annex29 comprises entry_policy9, privacy_watermark2 and privacy_store_ack18. FIELD_PROTOCOL_CLOSURE_CURRENT.csv therefore contains165 unique typed field targets. Their input/result/storage pointers resolve495 direct locations.

There are36 internal procedure schemas with163 exact typed write targets, plus the two separately documented validated-client transforms. All existing public119 operations remain unchanged in count and authority. Internal port source snapshots are computed/verified by the owner algorithm; typed values alone never confer authority.

## Concrete vectors and validation

PRIVACY_CHECKPOINT_VECTORS.json includes a sealed four-consumer manifest and four exact persisted checkpoint records for the positive case. Schema-valid negatives cover stale positive applied revision, wrong tenant, wrong target, stale watermark revision, stale target revision, wrong projection kind, old store generation, missing consumer and duplicate-source false quorum. Those are expected semantic-deny cases NOT_RUN. Schema-invalid true acknowledgment and empty consumer manifest are rejected. Canonical boolean compatibility is a derived UI summary only, never a stored proof.

INTERNAL_PROTOCOL_TYPED_VECTORS.json covers36 closed requests/write sets and unknown-source/unknown-write field rejection. FIELD_CLIENT_TRANSFORM_VECTORS.json retains exact frozen SourceAnswer transformation proofs. The current validation reports full local refs and all public119 request/result/error examples. These document checks validate typed shape and reference identity; they do not execute product authorization, storage or runtime state machines.
