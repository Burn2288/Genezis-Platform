# DEV-10 S3 — Session normative preparation and proposed seams

Status: PREPARATION_DELIVERED / IDLE_PENDING_CHIEF_API_SEAMS after publication. Personally prepared by the existing Stream 3. No subagents, extra AI/cloud sessions, workers, reviewers, sixth stream or delegation. This pass publishes only this document and API_PROPOSAL.json. No runtime implementation or shared-type commitment.

DEV10 [░░░░░░░░░░░░░░░░░░░░] 0% engineering credit awarded locally, Δ0pp. S1 [░░░░░░░░░░░░░░░░░░░░] unassessed; S2 [░░░░░░░░░░░░░░░░░░░░] unassessed; S3 [░░░░░░░░░░░░░░░░░░░░] credit pending Chief weighting, ACTIVE during preparation then IDLE; S4 [░░░░░░░░░░░░░░░░░░░░] unassessed; S5 [░░░░░░░░░░░░░░░░░░░░] unassessed. Empty bars do not claim peer completion is zero. Prep completeness is the concrete two-file delivery, not a new whole-stage estimate. Chief alone aggregates DEV10 progress. No independent audit/qualification claim.

## Exact baseline and authority

Branch `dev/dev-10-stream-3-prep` starts at H9 `727ee179efd78ce10e06d18e231d5b44d88e395a`, tree `1847decaefc98e93c0f82366f4b040f78c38de99`. Frozen D2 subtree verified exactly `edc8f929ceea476e7a3a269e6417b69d10247f5f`. Main `e235e7c64d75cbc8a2023b845ddb889b8168989c` is not the reset baseline. Accepted candidate `4c2d6210c4f6e6ad2e6f208fa4bf4f6a6f19a5b0` / tree `72208067afb7c9758690e76f2b65bd46849f2874`, D9 `44f55577b6ab719c95a8bc6704651a1d391bd5d8` are retained provenance, not new Session test results.

The direct DEV10 assignment supersedes H9 AGENTS.md's historical DEV10 prohibition only within this new scope. Chief task prompt/ownership/seams were not yet published at initial fetch; Git returned missing branch `dev/dev-10-identity-session`. Fetch by exact H9 succeeded, so preparation proceeded without replacing the baseline. Letter labels H/I/J/K/O/Q are carried from the assignment; exact clause-to-API mapping must be checked against Chief's published full prompt before code, not guessed here.

Read normative sources: roadmap TASKS.md task5 lines74–86 (purpose-bound identity, audience, Session, independent Telegram producer); D2 INDEX current normative layer; 08_CONTRACTS §§1/2/3/8; 12_AUTH_PRIVACY lines19–27,152–196,203,206; OP_SECURITY session-codec/restore paragraphs176–178; 09_DATA Session DDL and current corrections; INTERNAL_PROTOCOLS `IP-session.write.v1`, `IP-session-refresh-use.write.v1`, session_activity_port, session_cookie_codec, limited_session_reauth, session_restore_invalidation, ordinary_readiness_guard. Exact schema fields, full writer assignments and hashes of 36 inspected inputs, including the recursive 17-file `$ref` closure, are in [API_PROPOSAL.json](API_PROPOSAL.json). Schema-valid data alone never proves a producer or current authority.

## Exact states and projections

| Operation | Stored transition / requirement | Meaning for DEV10 foundation |
| --- | --- | --- |
| ST-007 ordinary establish | ABSENT → ACTIVE; verified audience/fresh assertion | Requires actual verified provider/identity producer, never client UID or session selector |
| ST-183 bootstrap establish | ABSENT → BOOTSTRAP | Public result state ACTIVE only together with BOOTSTRAP_RESTRICTED; no tenant grant |
| ST-111 refresh | ACTIVE → ACTIVE; valid unused refresh/current epochs | Rotation and immutable reuse fence; no automatic hard lifetime renewal |
| ST-008 revoke | ACTIVE → REVOKED | Current admitted action, version/epoch fences and descendant invalidation |
| ST-274 authenticated consumed-token reuse | ACTIVE or BOOTSTRAP → REVOKED | Actual old private HMAC and changed semantic request required; guessed ID cannot revoke |
| ST-276 restore invalidation | ACTIVE or BOOTSTRAP → REVOKED | Fixed isolated cold service only, same-TX zero-live result/marker; not ordinary user API |
| FIRST_OWNER future coordinator | Restricted row → ACTIVE/STANDARD tenant-scoped only in actual five-write UOW | Out of DEV10 implementation scope; no promotion API or shortcut proposed |

Stored Session enum is exactly ACTIVE/BOOTSTRAP/REVOKED. Do not add EXPIRED, INVALID, CURRENT or SAME states: expiry is an effective denial predicate. Purpose writer selects STANDARD or BOOTSTRAP_RESTRICTED even though entity property alone is broad text. Authority class is PRIVILEGED/MEMBER/BOOTSTRAP, from current server authority, not a client tier. Explicit source-state transition coverage matters; do not infer arbitrary BOOTSTRAP refresh/revoke from public ACTIVE projection. Chief seam question S3-SEAM-03 records that distinction.

Session schema has 27 required fields and additionalProperties=false. ID strings 1…128; positive integer versions/epochs/generation; calendar-valid RFC3339 UTC ending Z; hashes exactly lowercase64hex; audience and purpose max2048. Tenant XOR global-owner nullability is exact: TENANT has tenant_id/non-null and global_owner_id/null; GLOBAL_OWNER has tenant_id/null and actual identity owner/non-null. Public GLOBAL_OWNER selector carries no owner ID. Subject is actual InternalIdentity.id, never Telegram UID/OIDC sub. New bootstrap subject_id=global_owner_id=actual reserved/resolved identity; session version/session_epoch/refresh_generation start1. ID is actual CSPRNG allocation, not a nominal constant.

Audience lineage is a separate tagged concept from authority scope. BOT_BINDING requires actual audience_binding_id and binding_epoch. INDEPENDENT_BOOTSTRAP has both null and real bootstrap_nomination_id/current signed lineage. A future genuinely promoted management session may remain independent-bootstrap audience while tenant-scoped; scope alone must not synthesize a BotBinding or epoch. Initial identity is ESTABLISHED and ProviderBinding VERIFIED; the Session public ACTIVE result cannot change those sources or create ownership.

## Deadlines, activity and generations

| Authority class | Original hard deadline | Idle timeout | Access deadline |
| --- | --- | --- | --- |
| PRIVILEGED | created_at + 8h | 900s | min(issue DB UTC+900s, original hard, last_activity_at+idle) |
| BOOTSTRAP | created_at + 8h | 900s | same formula; authority separately capped by current parent nomination/permit |
| MEMBER | created_at + 7d | 86400s | same 900s access formula |

All deadlines are exclusive: now at or beyond an applicable deadline denies. Refresh cannot turn the original hard bound into now+8h/7d. Current privilege gain may shorten the bound or require new verified login, never silently lengthen it. A bootstrap nomination/permit is capped by its own300s/upstream expiry; a still-authenticated Session after parent expiry cannot renew project/enrollment authority. Do not use 300s as Session hard TTL or8h as nomination TTL.

Trusted BUSINESS activity admission only, after strict body/current authentication/PDP, calls internal.session.activity.touch.v1 under Session row lock. Set last_activity_at=GREATEST(stored,DB UTC); do not change Session.version, session_epoch or hard_expires_at. Auth/status polling/refresh/limited reauth/background requests are not activity. Idle-expired credentials cannot keep themselves alive. Exact successful fresh-factor reauth can reset idle inside its guarded refresh UOW, but full factor/step-up chain is not implemented by this task; without its real producer return STEP_UP_REQUIRED/fresh verified login as applicable.

Keep separate: aggregate version CAS, Session.session_epoch, identity_epoch, applicable binding_epoch, privacy_epoch, refresh_generation, key version, external current auth_generation. All issued snapshots require current equality; ordinary refresh never copies newer identity/binding/privacy epochs to salvage a revoked session. Authentication privacy_epoch aliases InternalIdentity.identity_epoch, not Profile.privacy_epoch or a fabricated universal privacy row. Per-target command privacy watermarks are separate checks. The exact future own FIRST_FACTOR continuation may adopt only the generation advanced by that same verified ceremony; no generic update operation for this exception.

## Private credential lifecycle

PrivateCookieFrame has codec1,session_id,secret,credential_generation only. The secret is exactly32 independent CSPRNG bytes, canonical unpadded base64url43 characters with final character `[AEIMQUYcgkosw048]`. Both encoded and decoded canonical UTF-8 JSON frame <=512bytes. Reject duplicate/extra keys, padding, alternate encodings, noncanonical trailing bits/trailing bytes and wrong field kinds before lookup. Cookie header name selects ACCESS vs REFRESH; body cannot select purpose. Secure/HttpOnly/SameSite=Strict/Path=/; exact same-origin/CSRF mutation gates, no CORS/capture/public DTO/URL/argv/env/log. The bootstrap context cookie is a distinct nonauthorizing presession mechanism, not either Session credential.

Two distinct random access/refresh secrets; store only purpose-separated HMAC-SHA256 lowercasehex64. SESSION_ACCESS_V1 vs SESSION_REFRESH_V1, cookie-name purpose, codec, session ID, credential generation and raw secret all bind the MAC. Constant-time private comparison is required as implementation choice; no public hash oracle. Generation in frame must equal current Session.refresh_generation. Exact MAC preimage framing and cookie header literals must be agreed in seams (see below), not invented as normative facts.

Refresh owner locks the actual Session and semantic key, verifies current private HMAC/purpose/epochs/idle/hard bounds and CAS version, then atomically rotates both credentials, increments refresh_generation, appends previous refresh hash ledger and saves receipt/audit/idempotency. SessionRefreshUse has immutable version1, exact prior generation/hash/key version, request_key_digest (keyed scoped key digest), request_payload_digest (private canonical semantic MAC of child/version/session/expected version/generation), result_generation=prior+1, used_at=commit DB UTC and expires_at=original hard_expires_at+7d. Both unique(session_id,generation) and unique(hash_key_version,token_hash) must hold. Referenced restore/audit horizon can retain history longer without reusable authority.

Exact original semantic replay authenticates retained old-cookie lineage, reauthorizes safe original result and emits no Set-Cookie/new secret/generation/TTL. Changed request reuse, proved by that consumed credential rather than an ID, atomically revokes current lineage/version/session_epoch+1 and descendant proofs/unsent work. Preserve existing possible-effect UNKNOWN, never claim undo. Lost rotated-cookie response requires explicit verified new login; status/idempotency must not reconstruct or re-emit a bearer. Commit uncertain/rejected/confirmed outcomes must remain distinct through DEV08 CommitStatus; PendingCookieDelivery releases only after actual confirmed owner commit.

Revoke/restore need not replace stored hashes with newly invented random values: preserved historical bytes are nonauthorizing through row state/epoch fences. Restore policy SESSION_REVOKE_V1 requires fixed target current ticket<=60s/fence/host/profile/isolation and same target-primary UOW remaining ACTIVE/BOOTSTRAP count0 plus actual RecoveryTargetMarker digest. A caller remaining_active=0 is not evidence. No blanket invalidation on genesis or ordinary restart. This is a dependency boundary, not a recovery implementation in this pass.

## SecretResolver and existing code constraints

H9 already exposes typed session_credential_hash_key_ref/version via config/effective_config. Config only proves static shape. Use existing SecretRef grammar and actual SecretResolver under trusted configured secrets_root/current externally supplied authority epoch. Linux resolver denies stale epoch before cache, cache TTL strictly<60s, no stale fallback; revoke clears cache. Typed refs and SecretValue are redacted; expose callback is the consumer boundary, not permission to log/retain plaintext. Resolve key outside SQL locks, then bind/check its current authority at use/commit. Resolver's generic UTF-8/file policy does not define Session-specific key text/length codec; exact adapter must validate it. Existing mounted key safety checks/limits cannot be bypassed by test strings or reading env/config bytes as a key.

Actual runtime source currently has no identity/session implementation. H9 command_dispatch policy/source/context is closed synthetic fixture authority, ordinary PolicySource unavailable. DEV08 require_product_transaction_authority remains AuthorityUnavailable, and UOW available source is isolated foundation. A Session proposal cannot claim those producers now exist or change old files to pretend production readiness. Chief must approve exact storage/coordinator/session context seam after the actual new producers are integrated. No Cargo/vendor/shared lib or peer edit in this pass.

## Proposed seams and producer prerequisites

Names/signatures in API_PROPOSAL.json are proposals, not frozen shared types. Prefer private StoredSessionState, SessionPurpose, AuthorityClass, SessionAudienceLineage, SessionEpochs, SessionRecord; sealed VerifiedSessionSource; purpose-typed PrivateCookieFrame; immutable AuthenticatedSession; move-only PendingCookieDelivery. Do not expose from_fields/Deserialize for verified facts, raw cookie Debug or context builders accepting caller booleans/UID/epochs. Shared IDs/positive integer/time/errors must reuse Chief-approved types, without silently narrowing D2 values to u64/f64.

| Coordination party | Required producer / consumer seam |
| --- | --- |
| S1 | Exact verified InternalIdentity/ProviderBinding/epoch/audience records, IDs/time/integer/error types, current source reader and trusted CSPRNG/clock interface |
| S2 | Bootstrap gateway sealed context handle and current receipt/admission/nomination source; one consume+Session UOW, same semantic replay binding |
| S4 | Private transport credential stripping/Origin/CSRF, committed Set-Cookie sink; actor authentication distinct from capability/assurance; current readiness/revocation recheck and closed bootstrap whitelist |
| Chief | Confirm ownership split, typed UOW/store and error/commit outcomes, crypto/key codec/cookie-name implementation binding; integrate new descriptors/context without weakening old DEV09 controls |

Bootstrap lock order is context→admission→provider tuple→identity→nomination→session/receipt. In one primary UOW verify all current receipt signatures, issuer/key scopes/revocations, source/identity/auth_generation/privacy/readiness, exact nominee/audience/project/expiry; once-only consume creates/resolves identity, VERIFIED provider binding, ISSUED nomination, stored BOOTSTRAP Session, immutable consume and actual MutationReceipt/audit/idempotency. FK uniqueness alone is insufficient. Initial nomination's assigned reviewer is not completed independent review. No network/SecretResolver I/O under SQL locks.

Read first-owner bridge `evidence/streams/stream-3/resume-01/FIRST_CONTROL_BOOTSTRAP_BRIDGE.json`: verified bootstrap commit precedes STAGED project; independently reviewed permit and real factor enrollment precede fresh FIRST_OWNER proof+approval and actual five-write activation; resource control occurs afterwards. Fixture poststates are not producers. Session foundation preserves those prerequisites but does not implement MFA/recovery/FIRST_OWNER activation or tenant authorization. Missing issuer/reviewer/identity/current sources/schema/owner permissions/audit/storage/recovery readiness fail closed. No installer/OP/live Telegram/BYOB fallback or seed identity.

Open exact bindings for Chief: S3-SEAM-01 access/refresh literal cookie names absent in pinned INTERNAL_PROTOCOLS (0 `__Host-` and0 `cookie_name` occurrences), despite OP_SECURITY reference; S3-SEAM-02 unambiguous versioned MAC framing and Session key text codec; S3-SEAM-03 BOOTSTRAP lifecycle source-state coverage. These do not block this preparation and are not a request for new owner authorization. Resolve in approved API_SEAMS before affected implementation. No new TTL, nonce type, token-state enum, producer authority or unchecked construction is selected here.

## Addressed future tests — proposed, NOT_RUN

| ID | Actual test trigger and expected witness |
| --- | --- |
| S3-T01 | Sealed verified establish commits row v1/generation1 + two distinct private secrets; raw bytes absent in DB/public DTO/audit |
| S3-T02 | Exact bootstrap source commits stored BOOTSTRAP and public ACTIVE/BOOTSTRAP_RESTRICTED only; no grant/tenant/factor |
| S3-T03 | Client UID/audience/scope/epoch/verified flag cannot construct source; wrong source joins deny before row write |
| S3-T04 | Invalid enum/purpose/nullability/date/positive integer/hash rejects; no float truncation or persisted CURRENT/SAME |
| S3-T05 | Forged/missing cookie or session-ID-only access fails authentication; cookie purpose swap fails MAC |
| S3-T06 | Duplicate/extra JSON keys, >512 encoded or decoded bytes, padding/trailing/noncanonical bits reject before lookup |
| S3-T07 | Mutate codec/session ID/generation/secret under valid frame; original MAC cannot authorize changed tuple |
| S3-T08 | Boundary now==access/idle/hard deadline denies; one tick before verifies only with every current source |
| S3-T09 | Per-class original8h/7d and idle900/86400; refreshed access <=900s and original hard unchanged |
| S3-T10 | 300s expired nomination with live8h authentication yields safe own status/deny, no project/enrollment authority |
| S3-T11 | Independently stale identity/binding/privacy/session/key/current readiness denies; refresh cannot adopt newer epoch |
| S3-T12 | Independent bootstrap null binding vs true BotBinding requires exact lineage; no fabricated bot after hypothetical promotion |
| S3-T13 | BUSINESS touch changes only monotonic last_activity_at; AUTH/status/refresh/background do not touch |
| S3-T14 | Already idle-expired token cannot touch; clock rollback cannot reduce last activity or lengthen hard bound |
| S3-T15 | One current refresh transaction changes version/generation/hashes, appends exact immutable old hash and receipt |
| S3-T16 | Exact consumed-token semantic replay returns original safe result without Set-Cookie/new generation/TTL |
| S3-T17 | Different-key/payload authenticated consumed-token reuse revokes lineage; guessed ID cannot revoke |
| S3-T18 | Concurrent refresh serializes exact CAS/ledger; loser follows actual replay/reuse semantics, no second live lineage |
| S3-T19 | Fail injected ledger/audit/receipt/CAS/commit rejection rolls back all affected writes and releases no cookies |
| S3-T20 | Commit ACK loss stays NotConfirmed; no guessed secret re-emission; new explicit verified entry needed |
| S3-T21 | Lost delivery replay never emits bearer; raw data absent from Debug/errors/SQL parameter capture/URLs/env |
| S3-T22 | Revoke advances version/session_epoch and fences descendants; saved hash/generation/hard remain nonauthorizing |
| S3-T23 | Missing key/current authority/resolver revocation/cache expiry fails closed, no stale-key fallback |
| S3-T24 | Full reauth producer absent: STEP_UP_REQUIRED/fresh login; no client boolean/synthetic FIDO substitute |
| S3-T25 | Session BOOTSTRAP public projection never enables first-owner/factor/tenant action; wrong realm OP/install cookies deny |

Future bounded restore integration additionally requires actual target writes/count0/same-TX marker, rollback/no marker, stale ticket refusal and no restart blanket invalidation, through the owning cold service when separately integrated. No declaration that a schema-shaped result proves this behavior. New DEV10 product inputs require new actual exact-source tests; old retained read-only runs cannot qualify them.

## Preservation and handoff

H9 source/evidence retained: historical C2 run47159649900 FAILED/PARTIAL unchanged, C3 read-only47183520131 retained-C2 success unchanged. Profiles354 ordinary / retained310 Counter /193 isolated /43 native /57 module /19 tamper /4 compiler /25 package are retained separate counts, never summed or relabeled DEV10 tests. No old tests/product bodies rerun merely for this report; no fullCI/PG.

Only documentation readback/JSON/ref closure/hash/diff validation in preparation. No runtime tests, crypto producer, key custody success, DB writes, Session issuance, live person/provider, deployment or readiness claim. Only the two owned docs are added to exact H9. Remaining work: Chief confirms shared seams/ownership/full prompt mapping, then specifically assigned implementation and actual fresh tests. After publication S3 IDLE pending those seams. Main/frozen D2/H9/DEV08–09 artifacts unchanged; no merge/deploy/production/DEV11/full MFA/step-up/recovery/owneractivation/tenantauth/BYOB/liveTelegram/MiniApp. achieved_level=NONE; production_ready=false.
