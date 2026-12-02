# Current cross-review S2 → S3 foundations

Reviewed S3 a1213d13d6110090381242c4b8e7f57738fe8b47 INTERFACE_CANDIDATE and chief foundations 94f91d9. No unpublished S4 payload accessed.

| ID | Finding / response | State |
|---|---|---|
| S2R1-01 P1 | Enrollment persisted initial state is ISSUED in S3, PENDING in chief foundations. Select one stored enum and synchronize entity/status/transition/event. UI may show “Awaiting factor confirmation” but must not send a display alias. | Open S3/chief |
| S2R1-02 P2 | S3 eight new IDs are now used in §05/06 interface mapping. X-Contract-Manifest:2 and /v2/contracts transport preserve semantic child v1 IDs. Exact schemas remain pending; no reuse of manifest1 schema authority. | Draft aligned, exact validation pending |
| S2R1-03 P2 | Policy current read is defined, but frozen revision/history read selector is missing from early interface. Require policy_id + revision read authorized in tenant for resumed onboarding, without rebasing to current defaults. | Open S3 |
| S2R1-04 P2 | Migration finish/COMPLETED/cancel/read align. Require read to expose durable cohort coverage, processed/failed/pending counts, cursor generation and per-subject Operation references. Pause cannot label already dispatched work cancelled. | Semantic alignment, schema check pending |
| S2R1-05 P2 | Initial unrestricted project creation could reintroduce bootstrap cycle. Ensure restricted GLOBAL_OWNER session can create staged project before bootstrap.admit, while activation requires first factor/proof and independent approval. Exact create authority must explicitly cover this stage. | Open S3/S4 |
| S2R1-06 | Friday14UTC → Monday10UTC and CLOSED at15:00 agree with CE-R1-OPS-01. Actual staffing remains separate. | Confirmed §07 |

Mutation review across existing public catalog: same-key repeat returns permitted receipt, changed payload conflicts; version conflict reloads before a new confirmation; current capability/assurance/scope are checked before commit and queued effect. All screen paths apply RU/EN accessible errors, focus restoration and status announcements. Internal registry/evaluation/expiry are not public buttons. Exact new DTO conformance remains pending S3 publication.

S2 six package status remains semantic draft complete with integration gates. No children assigned in this review pass; two earlier R1 children completed. No achieved implementation or independent PASS.
