# BYOB custody — CE-R1-16 Stage A

Current structural source is S3 3bced1b Stage B, CE_R1_STAGE_B.md, CE_R1_16_STAGE_B_REVIEW.md and STAGE_B_SOURCE_COUNTEREXAMPLE_REPLAY.json. Chief retention selection300/60/360 below overrides the stale24h literal in that S3 snapshot. This replaces competing adapter-route, separate-payload-database and post-verification-sealing proposals. S3 reports bounded Stage B validation; S4 reverse checks below remain documentary and do not assign global PASS.

## Registry and secret boundary

Canonical children CR-01.custody.intake.v1 and CR-01.custody.status.v1 use common Registry manifest2 transports and exact linked schemas. Registry descriptor SECRET_INTAKE sends bounded raw token only to MOD-03 trusted parser/custody adapter. MOD-08 defines descriptor format, MOD-06 Registry/UoW, MOD-02 PDP, MOD-01 binding admission, MOD-03 all Telegram I/O and BotBinding writes. Ordinary handler receives only server-created sealed reference. No separate AD-BYOB endpoint is enabled.

UI submits token privately under session/CSRF/current binding.manage and exact custody-intent proof, scoped resource control and applicable approval. Raw body never enters logs/APM/analytics/drafts/events/outbox/common DTO. getMe URL contains token and is suppressed at every logging/error layer. Status and stage/rotate never accept token. getMe establishes bot identity only, never resource ownership or Telegram mutation success.

## T0 durable encrypted admission

Short read validates actor/audience/control evidence/current epochs/proof and target version. MOD-03 calls typed custody.prepare.admit.v1 SERVICE_POLICY before ReserveNonce. PrepareCase fixes tenant/actor/audience/purpose/intent/proof/MAC/resource, expiry=min(proof expiry,now+300s), stable intake/credential IDs and payload identity. Its operational durable uniqueness prevents duplicate prepare per proof/intent/MAC; signed current prepare status is required before every external allocation/seal. Outside SQL, custodian reserves external nonce and seals token as PENDING_VALIDATION candidate. Then T0 locks and rechecks authority, atomically publishes custody_intake, encrypted sealed_credential, nonce-head projection, MutationReceipt, actual proof LOCAL_MUTATION binding and idempotency/audit/event before getMe. No SQL lock spans external seal or provider I/O. Revoke winning before T0 prevents publication; external allocation remains burned orphan.

Selected topology is ONE PostgreSQL database with restricted custody schema/role. Ciphertext tables are inaccessible to ordinary domain/tenant read roles; only MOD-03 storage port resolves them. The four canonical records are custody_intake, sealed_credential, custody_receipt and custody_nonce_counter. These participate in local SQL T0/T1 alongside proof/receipt. Independently current CUSTODY-LEDGER-1 allocation/key/revocation authority remains external; no distributed rollback is claimed.

HMAC identity version1 is canonical sorted UTF-8 JSON with exact tenant/actor/audience/resource/binding-or-null/purpose/intent/expected binding version/credential epoch/token fields. Dedicated MAC key version is separate from AEAD product key. Only keyed MAC/version persist, not preimage/plain token hash. Same semantic key/MAC returns original own intake; changed payload conflicts. original_request_id persists under unique tenant/actor/audience locator for lost response without re-entering token.

## Validation and T1

Fenced worker reads/decrypts admitted pending ciphertext only after current proof/session/control/issuer/binding/credential epochs and external journal checks. It atomically increments validation_attempts before each getMe. At most5 attempts within intake deadline and current bound proof validity; timeout is RETRYABLE_VALIDATION, with no usable receipt and no membership UNKNOWN. Process restart resumes original pending ciphertext/attempt identity; it does not require token re-entry merely because memory was lost.

T1 rechecks bound admission proof/current authority, lease/fence, verified safe bot identity and external seal generation. It atomically changes intake VERIFIED, credential STAGED, and creates one ISSUED custody_receipt plus outcome/audit/idempotency. It does not consume proof again. Failed verification enters REJECTED; deadline/revoke terminates with no usable receipt. Existing bound proof survives failure and cannot be freed or rebound.

Intake/candidate/receipt TTL maximum300s and capped by upstream authority expiry. Proof120s may end usable validation earlier: worker cannot publish/consume under expired proof. RETRYABLE does not extend proof or candidate deadline. After authority expiry, status remains readable under current visibility; new authorized mutation requires fresh explicit intent/proof. Bounded encrypted retention supports reconciliation and audit, not continued authority.

## Receipt use and current status

binding.stage and binding.rotate input.custody_receipt_id reference exact ISSUED scoped receipt. The historical secret_receipt_id is not current. Consume CAS shares binding transaction and verifies purpose/intent/version/resource/tenant/actor/audience/current proof/control/credential epochs/external generation. Stage/rotate use their own fresh intent-bound proof, distinct from consumed intake proof. Concurrent consume one winner.

Rotation verifies same bot and atomically switches credential epoch, consumes candidate receipt and locally revokes old credential. Failure preserves old ACTIVE material. Remote token invalidation is separate and not inferred from local revoke. ACTIVE credential expiry becomes null unless explicit expiry policy applies; receipt TTL does not revoke active credential.

Status selects original_request_id or custody_receipt_id, resolves only same current actor/audience/scope and safe outcome. It returns intake state/version and separate receipt state under exact canonical schema. Unknown/foreign locator NOT_FOUND. PENDING_VALIDATION/VERIFYING/RETRYABLE_VALIDATION never yields usable receipt. VERIFIED identifies current verified intake, not tenant activation. No secret, provider URL or raw error is returned.

## External cryptographic authority

Ops CUSTODY-LEDGER-1 ReserveNonce/Encrypt/Seal owns PRODUCT_DEK and returns signed reservation/head/allocation/store generation. Mounted KEK is WRAP_ONLY, never direct token encryption. No DEK/KEK leaves custodian. Nonce is externally reserved random96bit unique per key; every reseal uses new payload/credential version and reservation. Failed SQL never releases external nonce allocation.

AAD binds tenant/resource/intake/purpose/bot nullable/credential version/payload/product key/key generation/store generation/reservation. Local custody_nonce_counter is signed external-head projection only; its next_counter is highwatermark and nonce_prefix cannot generate nonce. Publication/consume/decrypt require current external seal status, exact ciphertext digest and generations. Restore verifies independent current journal and all required retained segments before reopening. Missing/fenced key/journal/descriptor closes readiness.

## Retention and purge

CE-R1-CUSTODY-01 at5ab1c8abdded9347c9df9afc81d1693b2ea48848: intake/candidate validity<=300s from T0; receipt expiry=min(publication+300s,intake expiry). Unused/failed/revoked live candidate ciphertext is purged after the earlier terminal invalidation or candidate expiry, scan interval<=60s, batch<=256; hard expiry purge deadline<=created_at+360s. ACTIVE is excluded. A missed deadline is a reportable privacy/operations breach and never authorizes secret use. Nonsecret tombstones37d+ and encrypted backups30d remain separate; current restore/key/revocation denial prevents resurrection. External nonce/key metadata retains its own reference/backup horizon. This replaces rejected24h candidate retention.

## Exact records and supersession map

Schemas and writers are S3 custody_intake.entity/IP-custody-intake.write, sealed_credential.entity/IP-sealed-credential.write, custody_receipt.entity/IP-custody-receipt.write and custody_nonce_counter.entity/IP-custody-nonce-counter.write. BYOB_INVENTORY.json enumerates every actual field/schema/ref from pinned source. Earlier CustodyIntakeAdmission→custody_intake; CustodyObject→sealed_credential; CustodyReceipt→custody_receipt; previous object nonce bookkeeping→custody_nonce_counter projection plus external custodian reservation. No separate attach protocol or cross-database application payload transaction remains.

Checks required in Stage B: full129 schema/example/state vectors; unknown/oversized/raw-token safe lane; pre-I/O proof consume; original-request locator; concurrent receipt consume; crash before/after T0/T1; stale proof/parent epoch; restored nonce/revocation head; purge horizon. Runtime/live NOT_RUN, no global PASS. No actual credential examples.

## PrepareCase reverse mapping and exact remaining literal gap

The public producer graph is Registry SECRET_INTAKE→MOD02 PDP/session/CSRF/current binding.manage and intent proof→MOD03 typed prepare adapter→custody.prepare.admit.v1→signed PrepareCase→ReserveNonce→Encrypt/Seal→local T0 recheck and actual proof receipt bind→getMe→T1 VERIFIED. No client string can create SERVICE_POLICY authority. PrepareCase returns server-stable intake/credential/payload IDs before encryption. Same intent/MAC replay resolves existing signed case; changedMAC conflicts, ambiguity burns/quarantines old allocation and cannot auto-increment credential version. Subject10/rolling60s and max2 live/resource gates are external current policy. Missing current proof/control/epoch/head denies preparation and publication.

Status by original_request_id is persisted tenant/actor/audience locator and requires current visibility, not token resubmission or fresh proof. custody_receipt_id resolves through same intake. Current-head checks remain necessary on prepare/allocate/seal/T0/T1/consume/resolve, not only restore.

OPEN CUSTODY-RETENTION-3BCED: S3 §09/StageB/review and sealed-credential nullability prose still explicitly choose24h and say no300s physical purge alternative. Chief now selects300/60/360. S3 must update purge predicate, vectors, schema descriptions and terminal encrypted_blob nullability reference to this300s boundary before integrated closure. Structural adoption does not hide that literal conflict. Ops owns typed PrepareCase record/ports/trust inventory; this document maps its producer and signed-result use without duplicating operational schema.


## Current post-B custody source (supersedes Stage B open findings)

Reviewed S3 8b10f93e7a70821935ba14e14ba66d98f5b1431d. CUSTODY-RETENTION-3BCED and PREPARE-T1-INTEGRATION are CLOSED_DOCUMENTARY_ON_CURRENT_SOURCE for the exact producer/schema joins in OP_S3_DELTA. T0 prepare_ref and actual receipt confirmation are durable before getMe; full signed safe attestation is persisted before external append, verified_phase_ref before external version2 reseal. T1 confirmation binds actual custody_receipt.id; receipt_usable stays false/EXTERNAL_CONFIRMATION_PENDING until confirmed. Lost acknowledgments reuse exact persisted bodies/refs, never a new proof or version3 fallback.

Never-active candidates retain validity<=300s, scan<=60s, hard T0+360s. A formerly ACTIVE credential revoked later uses revoked_at+60s; expiry is set to revoked_at in the revoke transaction. ACTIVE ciphertext is excluded from orphan purge; tombstones37d+/backup30d/current external denial remain separate. CREATE absent-binding uses server-reserved prospective epoch1 with expected absent version1; NULL issuance proof snapshot stays genuinely inapplicable. Existing targets use locked actual epochs. Earlier3bced1b observations above are historical snapshot evidence. No runtime/provider/SQL or independent whole-product PASS is claimed.
