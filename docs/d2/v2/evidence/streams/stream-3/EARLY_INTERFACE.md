# D2 R1 early S3 interface

Audit ea3167e7b4751532341fb3df81c72e1861ae2130, subject3564b6bc4273e6098aec05bdac487e7b91ca189b. Draft interface for S2/S4/S5, not final closure.

- Scope is a discriminated tenant/global-owner object. TENANT requires tenant_id; GLOBAL_OWNER requires protected owner_ref and forbids tenant_id. Same scope travels through watermark, manifest, ACK, completion and RESTORE consumer. Client owner references never establish authority.
- Proof binding is LOCAL_MUTATION with mutation_receipt_id, or EXTERNAL_OPERATION with operation_id, exact XOR. Admission consumes ACTIVE→BOUND once; dispatch checks the bound operation without another consumption. Expiry/revoke persist EXPIRED/REVOKED. Enrollment completion persists VERIFIED. Binding local offboarding persists DISABLED.
- First enrollment uses a durable one-time bootstrap permit, independently approved nomination and control evidence, scoped to verified subject/audience and enrollment. Ordinary additional-factor and recovery paths retain their own assurance. Concrete schemas will define permit/enrollment/recovery records and public operations.
- Durable delivery adds consumer_application unique consumer/event, evaluation unique tenant/rule/version/event/mode, explicit reservation identity/status/lease and evaluation plan/outbox item mapping. Recovery reads those records, not unnamed markers.
- InitialSpacePolicy is immutable versioned policy with typed item rows. Onboarding freezes policy revision; initial grants derive deterministically from that revision and current eligibility. New defaults do not retroactively change existing grants or silently rebase active submissions.
- MigrationCampaign starts DRAFT with explicit known-member cohort/coverage snapshot. Plan/read/start/pause/resume/cancel/finish have aggregate CAS, progress/checkpoint and separate effect Operations. Unknown Telegram membership coverage stays explicit.

Integration delta for S2: add policy save/read/history and migration read/cancel/finish actions from forthcoming canonical child IDs. S4: align first-factor permit, local proof discrimination, privacy scope/RESTORE and evaluator reservation protocol; provide authoritative anti-flood records/producer schema. S5: rerun full post-state/storage joins and original counterexamples on v2. No scope reduction or public endpoint bypass.
