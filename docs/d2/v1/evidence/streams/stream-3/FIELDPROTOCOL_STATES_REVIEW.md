# Field protocol state/transaction review

Input /tmp/fieldjoins.csv, source S5 6849824, has 136 exact_missing_protocol rows. Two validated-client paths belong to contracts; internal derivation/writer coverage belongs to the data editor. This review owns the state/transaction implications and does not claim a field is closed merely because a broad entity name appears in a machine.

Added exact internal writer transitions for Inbox receipt/apply/quarantine, Outbox lease/close, CausalRoot allocation/reservation/closure, CorrectionJob and ProfileDeletionJob enqueue/part/complete, ExportJob ready/expire, and ReadProjection stale/rebuild. All use internal child actions and explicit CAS/atomic guards. Source/projection/job/cache acknowledgements require the target watermark, and possible-send/quota reservations cannot be freed merely on lease expiry.

Numeric quota counters, event records, source IDs, verified observations and digests are classified as derivation/immutable transaction facts. They receive no invented read transition. The data editor's exact per-field protocol rows remain the evidence for field-level closure. Review checks state guards, atomicity, replay identity, privacy fences and causal recovery; field joins must point to those exact owner protocols.

This is document conformance work, runtime NOT_RUN. No commit or child tasks.

## Exact internal protocol inspection

Inspected INTERNAL_PROTOCOLS.json with 34 typed owner procedures covering the 134 internal fields. Each lists concrete source_records, field assignments, typed schema pointers, transaction, errors and restore. Reusing the common tenant/scope/epoch/CAS guard is valid for reference resolution only when the listed field assignment and owner transaction supply the exact source. It cannot replace the per-field assignment.

Requested data-editor corrections before closure: replace stale NO_ENTITY_MACHINE placeholders for mutable inbox/outbox/root/jobs/export/projection with ST-080…ST-097; distinguish historical immutable append from current-version CAS; allow deletion workers to consume DELETION_PENDING/DELETED source records; permit closed-root reconciliation while denying new allocation. An indiscriminate “active source” guard would prevent cleanup and historical event recording. Digest conflicts and duplicate reservation identities require no second write; stale fencing tokens cannot commit or free quota. These are explicit review conditions, not inferred runtime success.

Internal failure handling is fail-closed on unavailable authoritative source/watermark and rolls back the field assignment, owner aggregate update, event and receipt together. Hidden references return NOT_FOUND; visible stale references VERSION_CONFLICT; forbidden lifecycle INVALID_STATE; mismatched receipt payload IDEMPOTENCY_CONFLICT. After restore, current deletion/revocation/binding/privacy markers precede reads and writer replay. Immutable input provenance is retained as a bounded append fact without claiming it is current permission. Part-applied cleanup flags are restored only with evidence of the required watermark; absent evidence keeps the job pending and reads denied.
