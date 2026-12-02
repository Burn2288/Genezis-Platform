# CE-R1-16 · Guided BYOB secret producer

Verified source S3 7acb11f7b73805eaa06f368495461db70f12c4cb (127 operations), S4 55465ba046e4d3fced2f3de985235f7ca2411fa5 BUILD_RUN_CONFIG. Obligation FC-BYOB-CUSTODY, O-01/SEC-05.

## Current gap

No custody/credential/intake public producer is declared in the127-operation catalog. Binding stage/rotate consume references assumed already submitted through isolated custody. §11 describes encrypted material and epochs but no owner-accessible typed intake. BUILD_RUN_CONFIG defines immutable deployment secret-file resolver and read-only mounts, plus contract/app/webhook/health routing. Those resolve installed static credentials; they do not define dynamic owner token ingestion. A reference string without its producer is insufficient. No existing complete route/schema/writer/receipt was found in the reviewed source pair.

This is a substantive accepted-scope gap. UI must not ask a person to write server secret files or send a real token through chat. Token possession never establishes resource/project ownership.

## Concrete bounded lane for S3/S4 adoption

Select a dedicated same-origin adapter ingress POST /v2/custody/bot-credentials, outside generic request-body logging but inside common session/admission/CSRF/assurance gates. Register an explicit typed adapter descriptor referencing its intake schema, allowed scopes, byte limit, audit policy and no-direct-effect capability. If S3 instead allocates a canonical child operation, it must preserve the same isolated body handling and guards. This is an interface proposal awaiting canonical adoption, not an invented implemented endpoint.

Request headers: X-Contract-Manifest:2, application/json, server-bound CSRF token, secure HttpOnly session. JSON required request_id/idempotency_key opaque1..128, tenant/resource selectors, intent_id, purpose STAGE/ROTATE, expected_binding_version positive integer, token secret string bounded1..256 ASCII bytes. Total body <=4096 bytes; reject unknown fields, duplicate keys and oversized body before persistence. Token field is write-only, never a URL/query/header credential and never echoed. UI displays masked input, disables analytics/autocomplete/persistent drafts and clears local field after submission or navigation. Ordinary contract payloads continue to carry opaque references only.

Admission verifies verified actor/audience, target control evidence, binding.manage custody scope, fresh intent-bound strong proof and applicable approval. STAGE allows authorized staged setup after first-factor admission; ROTATE requires current binding/credential epoch. Failed admission never accepts or persists the secret. Server rate-limits actor/resource and binds key to tenant/actor/purpose/intent. Idempotency fingerprint uses keyed server MAC over normalized semantic secret payload; no raw token or reusable plain token hash in audit.

Trusted custody adapter validates syntax and getMe against Telegram, obtaining bot identity only; getMe does not prove group ownership. Read timeout/failed identity returns CREDENTIAL_UNVERIFIED or TEMPORARILY_UNAVAILABLE and creates no stage-consumable verified receipt. Uncertain validation is not an external membership UNKNOWN. Owner fixes resource control independently.

Persist dynamic encrypted credential in dedicated sealed credential store, separate from read-only deployment KEKs. Required record credential_id, tenant_id, binding_id nullable, purpose, bot_id, encrypted_blob, AEAD_nonce, wrapping_key_version, credential_version positive, state STAGED/ACTIVE/REVOKED/EXPIRED, issued/expiry/revoked times and version. AEAD authenticated context includes tenant/purpose/bot/version. Unique nonce allocation under durable key version. Static mounted KEK reference only unwraps; authorized custody writer owns dynamic encrypted record writes through a restricted storage port. No plaintext token stored in domain rows, outbox, traces, request/error logs, metrics or fixtures.

Adapter produces opaque credential_ref and one-use custody_receipt_id with tenant/actor/audience/bot/purpose/intent/binding_version/credential_epoch, issuer_revision, expiry<=300s and record version. Public response returns only receipt_id, safe bot identity, state VERIFIED, expires_at, version; internal credential_ref resolution may remain server-only. Receipt has ISSUED/CONSUMED/EXPIRED/REVOKED and exact consume CAS. Domain stage/rotate resolves receipt through server-owned port, rather than trusting a client credential_ref.

Intake transaction seals credential + receipt + redacted audit + idempotency outcome atomically. Provider validation precedes this local commit. Stage consumes receipt with binding update atomically, checking current epochs and bot exclusivity. Rotation validates new bot identity matches intended existing bot, then atomically switches current credential epoch/version, consumes receipt, revokes old local credential and fences old queued work. Remote Telegram token invalidation remains separately confirmed by authorized provider procedure. Local revoke blocks resolution immediately; pending unsent work stops and possibly sent work remains UNKNOWN.

Expiry of unused receipt revokes unbound staged credential and schedules bounded purge. Same-key replay rechecks current visibility/expiry and returns only safe own status. Changed payload gives IDEMPOTENCY_CONFLICT. Lost response uses same key or authorized status read; no automatic second rotation. Revocation/restore watermarks precede credential use. Deleted credential plaintext/ciphertext retention follows selected secret lifecycle, with tombstone guarding old epochs until all valid backup/replay horizons close.

## X-BYOB-CUSTODY-01 finite trace

1. Owner u_owner has verified session for tA, first factor and current control evidence; resource rA and binding bA are staged/current. SETUP requests typed intake with STAGE intent iA and fresh proof.
2. Adapter verifies admission and getMe, seals synthetic secret value supplied only by fixture adapter, commits credential cA@1 and receipt crA@1 VERIFIED/ISSUED. UI receives safe bot identity and expiry, clears field.
3. binding.stage submits crA plus exact binding/configuration version; coordinator verifies scoped receipt, consumes once, links cA internally and returns STAGED.
4. Rights check independently verifies resource administration, bot permissions and guard capability/assignment. Missing right leaves STAGED/degraded with next action.
5. Activation checks current control/proof/approval/versions and accepted rights, commits ACTIVE. It does not expose secret.
6. Rotation uses new receipt crB purpose ROTATE, commits epoch+1 and revokes prior local reference. Old callback/outbox epochs cannot reactivate.
7. Read model displays credential version/epoch and verified bot identity only. An ambiguous actual Telegram mutation has its own Operation/UNKNOWN, separate from secret custody status.

## Required negative vectors

- Wrong tenant/audience or stolen opaque receipt: neutral scope rejection; no secret resolution or binding change.
- Expired/revoked receipt: no stage/rotate; UI offers a new intake under current intent/proof.
- Same receipt two keys concurrently: one consume; other returns consumed/conflict without duplicate credential activation.
- Failed getMe or wrong bot identity on rotation: no verified usable receipt; prior active credential unchanged.
- Issuer key/credential epoch revoked after intake: consume/dispatch recheck rejects.
- Missing CSRF, stale proof, withdrawn resource-control evidence: deny before secret storage.
- Logging/error inspection: no raw token, provider URL containing token, plaintext secret digest or personal content.
- Read-only deployment filesystem: dynamic custody succeeds only through specified sealed-store writer; never modifies mounted KEK files.
- Restore old credential after epoch revoke: authoritative watermark closes resolution before readiness.
- Token accepted but resource ownership absent: no tenant/resource activation.

S3 owns exact schema/descriptor/store/writer/receipt/state mapping; S4 owns cryptographic custody/admission/retention and build ingress registry. S2 exposes guided intake only after those contracts are published. No real credentials, product code, runtime or live provider call is used by this trace.
