# CE-R1-16 Stage A UX review

Source ef8e1648b8f384b1d2b71ccdde9e90635878f66b: read CE_R1_16_STAGE_A and independent REVIEW, both custody schemas, catalog descriptors and current custody sections08–11. Chief selected Registry children and same-PG restricted encrypted storage; S4 reconciliation is separate pending work.

129 operation rows now have exact current request/result definitions, error/schema refs, capability/assurance/transaction and screen mapping. New intake/status map SETUP.105journey rows retained, BYOB custody/bind/rotate explicitly include intake→safe status→receipt consumer.

| Counterexample | Reviewed disposition |
|---|---|
| Lost intake response | original_request_id is persisted scoped locator; safe status recovers pending/verified outcome without token or new proof. |
| Pending validation | nullable receipt fields remain unusable; no stage/rotate until VERIFIED and ISSUED current receipt. |
| Read timeout | RETRYABLE_VALIDATION/current worker bounds, not membership UNKNOWN. |
| Duplicate intake | keyed secret MAC and original safe locator; UI does not persist/re-enter secret for recovery. |
| Receipt expired/revoked/consumed | Continue disabled or existing authorized outcome shown; fresh intake needs its own proof; receipt cannot activate twice. |
| getMe | Bot identity only; independent resource ownership/rights and activation still checked. |
| Rotation | Own intake proof bound before I/O, separate stage/rotate proof/intent gate; old local epoch revoked atomically; remote revoke separately verified. |
| Write-only token | SECRET_INTAKE boundary before generic body parsing/logging; no draft/URL/header/analytics/read token, no credential_ref in status. |
| Same-PG vs mounted keys | Dynamic restricted ciphertext writer is separate from static read-only key resolver, external current nonce/revoke authority remains outside SQL. |

Checks: exact catalog extraction129rows,105feature rows retained;12 canonical request/result/error fixtures for custody intake/status and binding stage/rotate validated with JSON Schema2020-12/local refs. This is bounded documentation validation, not full Stage B regression or runtime. Initial checker path extraction was corrected before the successful run.

Remaining concrete integration: S4 must replace competing POST/GET adapter routes, separate payload-DB topology, post-getMe sealing/SEALED and orphan timing with the selected pre-I/O PENDING/VERIFIED same-PG protocol; full Stage B fixtures/refs/inventory checks remain outstanding. No new S3 internal custody blocker found in this bounded UX review. This does not close invited-first-factor or unrelated whole-scope findings without final source verification.

No new child process assigned; all previously assigned S2 children completed. Publication review contains specification/synthetic examples only; exact payload hashes updated before push. Runtime/provider/live NOT_RUN; no global READY/PASS.
