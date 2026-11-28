# Authentication, authorization and privacy

D2-S4-01…03 and security portion D2-S4-05. Status CANDIDATE_WITH_OWNER_DECISIONS. Normative baseline ACCEPTED: AUTH-01/SEC-03, HANDLE-01/O-05/G-ID, tenant isolation, BYOB, voluntary profile and purpose-bound UID. Concrete parameters below are PROPOSED candidate C-S4-1, requiring reconciliation with the owner decision packet.

Sources are D1 v2 cff2e1bce49084af8aed615217e292dd752ca9ed §10/11 and verified ledger; EX-01…06 and TB-09 in the R1 source ledger at 32fcf69a0d8bdd352f2c04ffa5a0e18122ff571d. Source archive was not independently available to this author. D2 assignment and directives pinned at f0d28357a1d5912b86778ead93d6ebbc6d172101.

## Wire conventions

All operations are JSON POST /api/v1/commands except public projection reads below. TLS and opaque HttpOnly browser session cookie; browser mutation requires server-issued CSRF token bound to session. Command body contains command_id (exact child ID below), request_id (opaque string 1…128), idempotency_key (opaque 1…128 for mutations), selectors object, expected_version (integer >=1 for existing aggregate), input object. Actor, tenant authority, resource permissions, audience, epoch, time and current policy are server derived. Client selectors identify targets only. Unknown properties rejected. Strings are Unicode scalar text; lengths count characters unless bytes specified. Time values are RFC3339 UTC ending Z. Null is rejected unless explicitly allowed.

Result envelope contains request_id, outcome SUCCEEDED or ACCEPTED, aggregate_version positive integer and data exact operation object below. ACCEPTED additionally has operation_id. Error envelope contains request_id, error {code, retryable boolean, correlation_id}; it includes no subject, owner, proof or hidden object fields. Errors UNAUTHENTICATED, NOT_FOUND (hidden and absent targets identical), VERSION_CONFLICT, IDEMPOTENCY_CONFLICT, INVALID_ARGUMENT, TEMPORARILY_UNAVAILABLE, RATE_LIMITED apply universally. Failed preconditions never mutate business data. Audit of rejected attempt remains permitted and redacted.

Idempotency scope is authenticated actor + tenant + child command + key. Canonical semantic payload includes selectors, expected version and input, excludes request_id. Candidate retention 7d; replay reauthorizes visibility and current generation before returning a saved response. Changed payload gives IDEMPOTENCY_CONFLICT. A stale successful claim cannot confirm present ownership. Reads require no idempotency key. Atomic write unit contains aggregate compare-and-swap, dedup result, audit and outbox event. No network call participates in this transaction. Event envelope contains opaque event_id, event_type/version 1, aggregate_id/version, tenant_id where applicable, correlation_id, causation_id, occurred_at UTC and minimal payload. Consumers dedup event_id and apply monotonic versions.

## Trust and assurance

Telegram membership observation proves a scoped external observation. Server-validated initData proves login for the selected BYOB audience. It does not authorize another bot audience. Ordinary session establishes actor; capability establishes permission; confirmation establishes intent; StepUpProof establishes additional authentication assurance. Public profile and handle grant no authority. Cross-tenant linking remains gated by Q-12.

Candidate session policy: access 15 min, member inactivity/max 24h/7d, admin 15 min/8h, refresh rotation and reuse revoke. Authoritative membership/session/binding epochs are checked for mutations and queued effects. Reads may cache policy for <=30s only with event invalidation; this is a bounded revocation window, not immediate global revoke.

Sensitive actions include publish/rollback rules, privileged bot configuration/rotation/disconnect, Admin assignment/delegation and ownership transfer. These require strong MFA plus capability and fresh proof. Owner-specific assignment/transfer requires independent second authorized approval, bound to operation, target scope, version and intent; approval cannot self-approve. OP uses separate identity and phishing-resistant MFA, case-bound JIT, explicit scope and expiry. Failure of MFA or mandatory audit denies issuance and use. Tenant content is absent from aggregated diagnostics. Grant of JIT never implicitly grants tenant owner rights.

## CR-14 child operations

All child IDs are version 1. Identity owns these records and commands.

| ID | Exact input | Exact data result | Preconditions and transition |
| --- | --- | --- | --- |
| CR-14.evaluate.v1 | target_command string <=128; target_selectors {tenant_id, resource_id?} opaque; target_version positive; intent_digest lowercase hex64 | {required:boolean, assurance:"STRONG_MFA", challenge_id?:opaque, expires_at?:UTC} | Verify current capability and target visibility before issuing challenge. Candidate challenge TTL 300s. If protected action needs verification create ISSUED challenge tied to actor/session/audience/scope/action/version/digest. |
| CR-14.establish.v1 | challenge_id opaque; factor_response_ref opaque <=128 | {proof_id:opaque, expires_at:UTC, state:"ACTIVE"} | Trusted MFA adapter validates response once; browser cannot assert success. CAS ISSUED to VERIFIED and create server proof in same transaction. Candidate proof TTL 120s from verified time. |
| CR-14.revoke.v1 | proof_id opaque; reason enum USER_REQUEST,SESSION_REVOKED,SECURITY | {proof_id:opaque,state:"REVOKED"} | Actor owns proof or authorized security revoker; CAS and revocation audit. |
| CR-14.status.v1 | selectors exactly one of challenge_id, approval_id, jit_id, recovery_id (opaque); input empty object | {state:string from selected automaton,version:positive integer,expires_at?:UTC} | Same authorized actor/session or assigned case reviewer, current scope. Unrelated or hidden case returns NOT_FOUND. Never returns factor response. |

Additional errors STEP_UP_REQUIRED, STEP_UP_EXPIRED, APPROVAL_REQUIRED, MFA_REJECTED, CHALLENGE_EXPIRED, PROOF_BOUND_TO_OTHER_OPERATION. Challenge completion retry returns original visible proof only within same session and active lifecycle. At protected mutation acceptance, proof ACTIVE is atomically bound to exactly one Operation and intent; another key/Operation cannot reuse it. Proof record fields: proof_id, protected actor_ref, session_epoch, membership_epoch, binding_epoch, audience, target_command, target_scope, target_version, intent_digest, issued_at, expires_at, revoked_at nullable, operation_id nullable, version. Client never supplies authoritative proof DTO.

Dedicated-browser fallback uses same backend and single-use state bound to initiating session and audience. Return verifies original session, challenge and intent. Failed or unsupported flow leaves mutation unaccepted. Provider choice and recovery enrollment remain owner/security decisions; recovery cannot bypass original assurance. Lost factors suspend sensitive actions until independently verified recovery with notifications and revocation of affected sessions.

Worker checks bound proof, operation intent, approvals, epochs, JIT, current capabilities and bot rights before effect. If definitely unsent and proof expires, Operation EXPIRED; revoke gives CANCELLED. If send might have occurred, UNKNOWN followed by reconciliation. New proof does not resend UNKNOWN. Case-bound JIT candidate TTL 30min; grant includes case_id/action/resource scope, issuer, independent approver when required, issued/expires/revoked timestamps and version. Open/closed case and audit availability checked at each use.

Example request: {"command_id":"CR-14.evaluate.v1","request_id":"rq-1","idempotency_key":"idem-1","selectors":{},"input":{"target_command":"CR-09.publish.v1","target_selectors":{"tenant_id":"t-1","resource_id":"r-1"},"target_version":3,"intent_digest":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}}
Expected authorized result has required true and challenge_id. Same ordinary session directly publishing without proof yields STEP_UP_REQUIRED, no policy/outbox write (A-55). Expiry after enqueue blocks unsent effect; possible previous send yields UNKNOWN (A-60).

## Profile and handle dictionary

Profile fields: profile_id opaque PK, protected owner_ref FK InternalIdentity, version positive, state PRIVATE/PUBLISHED/DISABLED/DELETED, display_name string <=80 nullable, bio string <=500 nullable, notice_version positive, visibility {audience:PRIVATE or EXPLICIT_CONTEXT, context_ids:array opaque max32}, published_fields subset [display_name,bio,handle], privacy_epoch positive, created_at/updated_at UTC, deletion_requested_at/completed_at nullable. Contexts must be authorized and explicitly selected. Candidate avoids global directory. Default PRIVATE, empty fields. Profile owner uniqueness one active profile per InternalIdentity; no client owner UID.

HandleReservation fields: normalized_key PK unique globally in single primary-region authoritative registry, normalization_version positive, reservation_id opaque, generation positive, protected owner_ref, profile_id nullable, state RESERVED/COOLDOWN/REISSUE_ELIGIBLE, version positive, claimed_at, released_at nullable, eligible_at nullable, review_state PENDING/APPROVED/REJECTED. Candidate canonicalization ASCII lowercase [a-z][a-z0-9_]{2,23}; trim ASCII surrounding whitespace then lowercase; reject Unicode/confusables rather than transliterate. Policy version pins algorithm. Cooldown candidate 30d and independent impersonation review before reissue. Values are PROPOSED; uniqueness and safe lifecycle ACCEPTED.

## CR-15 child operations

Each mutation emits ProfileCreated/Updated/Published/Unpublished/DeletionRequested or Deleted version 1, carrying only profile_id/version/privacy_epoch and event class. Read owner data never enters common audit.

| ID | Exact input | Exact data result | Transaction and authority |
| --- | --- | --- | --- |
| CR-15.create.v1 | notice_version positive; opt_in literal true | {profile_id, state:"PRIVATE",version:1} | Own authenticated subject; unique active owner; create private defaults and dedup atomically. |
| CR-15.read.v1 | none; selectors.profile_id opaque | {profile_id,version,state,fields:{display_name?:string,bio?:string,handle?:string}} | Owner sees own fields; others see only current published permitted fields. Absent/hidden returns NOT_FOUND. |
| CR-15.update.v1 | fields object with display_name string or null and/or bio string or null; at least one | {profile_id,version,state,privacy_epoch} | Owner + expected_version; fields update, version increment. New fields stay unlisted until publish. |
| CR-15.publish.v1 | published_fields array unique max3; visibility {audience:"EXPLICIT_CONTEXT",context_ids array 1…32} | {profile_id,version,state:"PUBLISHED",privacy_epoch} | Owner, allowed contexts, current notice; CAS and invalidate old projections. |
| CR-15.unpublish.v1 | none | {profile_id,version,state:"PRIVATE",privacy_epoch} | Owner CAS; immediate authoritative deny and invalidate all public projections. Reservation persists. |
| CR-15.delete.v1 | confirmation literal "DELETE_PROFILE" | {profile_id,version,state:"DISABLED",operation_id} | Owner CAS, privacy epoch increment and deletion job atomically. Bind handle release intent. Worker deletes fields and projections, then DELETED. |

DELETED read is unavailable except own deletion status in authorized operation read. Delete is independent of operational identity and membership. Changes publish no field content. Unpublish/delete/scope narrowing invalidate lookup, cache and queued projection writes. Readers check current privacy watermark; unavailable watermark denies affected read. Cleanup failures remain DELETION_PENDING and never reopen visibility. Candidate cleanup deadline 24h, backup expiry rolling 30d PROPOSED; legal approval remains Q-13.

Example create input {"notice_version":1,"opt_in":true} returns PRIVATE v1. Publish expected_version 1 with fields ["display_name"] and context ["community-1"] returns PUBLISHED v2. Other context read gets NOT_FOUND. Unpublish v2 returns PRIVATE v3; replay old publish key cannot reactivate it (A-57).

## CR-16 child operations

| ID | Exact input | Exact data result | Exact semantics |
| --- | --- | --- | --- |
| CR-16.availability.v1 | candidate string 3…64 | {availability:"AVAILABLE" or "UNAVAILABLE",normalization_version:1} | Preliminary rate-limited query; never discloses reservation reason/owner/profile. Candidate 10 requests/min per session, 100/min per tenant. Registry outage gives TEMPORARILY_UNAVAILABLE. |
| CR-16.claim.v1 | candidate string 3…64; normalization_version literal 1 | {reservation_id,generation,version,normalized_handle} | Own profile optional, subject verified. Normalize then unique-key atomic insert or eligible-generation CAS; no owner supplied. Global authority primary region. |
| CR-16.release.v1 | none; selectors.reservation_id opaque | {reservation_id,generation,version,state:"COOLDOWN",eligible_at} | Own reservation expected version; sever public lookup and profile handle, increment privacy epoch and reserve cooldown atomically. |
| CR-16.reissueReview.v1 | decision APPROVE or REJECT; reason_code string <=64 | {reservation_id,version,review_state} | Restricted security reviewer with scoped capability, strong assurance and independent subject. Never owner self-review. |

Errors HANDLE_UNAVAILABLE generic, NORMALIZATION_VERSION_UNSUPPORTED, RATE_LIMITED. Claim of "Alpha" concurrent with "alpha" produces one successful reservation and one HANDLE_UNAVAILABLE (A-56). Availability never promises claim success. Reissue requires both elapsed cooldown and APPROVED review. New generation invalidates old public links; profile links resolve immutable profile ID + generation, never silently redirect to new holder. Replay checks generation and returns no confirmation of current ownership after release/reissue.

## Privacy, deletion and threats

| Data purpose | Candidate retention and deletion trigger | Access |
| --- | --- | --- |
| Session and challenge | Expiry plus 24h minimal dedup; revoke on compromise | Identity only; no raw factor logging |
| Proof/approval/JIT | 90d minimal security audit after completion; factor material never stored here | scoped security audit |
| Profile fields | Until withdrawal; disabled immediately, cleanup <=24h, backups expire within rolling 30d PROPOSED | owner and explicit published audience |
| Handle cooldown | 30d after release plus review lifecycle; retain only necessary anti-impersonation marker | registry; generic availability |
| Form answer | 90d after membership ends candidate; correction retains minimal revision metadata, deleted text removed | subject and scoped answers.read |
| Operation/audit | 30d after closure for Operation, 90d for security audit, 14d for redacted diagnostic logs candidate; no form/profile body | own visible result or scoped diagnostic capability |

All retention values PROPOSED pending Q-13 legal/platform and owner decision; they are concrete implementation candidate limits. Restore first applies external deletion/revocation journal, current session/binding epochs, privacy and reservation generations. If journal unavailable, affected reads/jobs pause. Tombstone never reidentifies a deleted person. Data export separates aggregates, individual answers and own-data requests, logs purpose and scope, excludes secrets and foreign memberships. Small cohort candidate suppression k=5 prevents direct breakdown disclosure; overlapping queries need rate controls and review.

Threat cases: forged audience denied by server binding; role escalation denied by delegation subset and ancestry checks; stolen ordinary admin session requires step-up; OP compromise constrained by separate phishing-resistant identity and case JIT; handle enumeration limited generic responses; reissue impersonation blocked by generation/cooldown/review; stale backup cannot resurrect publication; untrusted AI/text cannot create capabilities. FUNCTIONAL_TEST uses synthetic identities and MFA adapter fixtures explicitly; STANDARD tests real selected factor and revocation; HIGH_PRODUCTION adds phishing, recovery, concurrency and restoration threat vectors. All are future NOT_RUN.

Capability semantics are in CAPABILITY_MATRIX.csv. Grants contain issuer, subject, tenant/resource/action scope, expiry and parent grant. Child scope/action/expiry is a subset; revocation invalidates descendants and pending invitations before effect. Owner override creates a new versioned decision with reason in own scope. Telegram admin status grants no GENEZIS permission. System prohibition always wins. All commands recheck current authority on replay and external effect.

## Supplemental assurance and support operations

Candidate initial-owner enrollment is a supervised bootstrap invitation signed by platform deployment authority, addressed to a verified provider subject, single use and 15min expiry. It creates tenant ownership only after independent project-control review and fresh strong MFA. Bot token possession alone is insufficient. This mechanism remains PROPOSED under Q-10/bootstrap; production bootstrap stays disabled until selected.

These child commands use the same envelope and transaction rules. Typed shorthand opaque means nonempty string <=128, UTC means RFC3339 Z, version means integer >=1. Result record identity fields are opaque, version fields positive integers, states exact enums in tables. All omitted optional properties are absent, never null.

| Child ID | Input and selectors | Data result | Error and atomic write |
| --- | --- | --- | --- |
| CR-14.enrollBegin.v1 | input {factor_kind:"PHISHING_RESISTANT" or "STRONG_MFA"} | {enrollment_id:opaque,expires_at:UTC,challenge_ref:opaque} | Reauthentication required; enrollment pending record, expires in 120s candidate. ENROLLMENT_NOT_ALLOWED. |
| CR-14.enrollComplete.v1 | input {enrollment_id:opaque,response_ref:opaque} | {factor_id:opaque,version:version,state:"ACTIVE"} | Adapter verification, single-use enrollment CAS plus factor record and audit. FACTOR_REJECTED. For OP only phishing-resistant factor accepted. |
| CR-14.factorRevoke.v1 | selectors {factor_id:opaque}; input {reason:"LOST" or "COMPROMISED" or "REPLACED"}; expected_version | {factor_id:opaque,version:version,state:"REVOKED"} | Existing fresh independent factor or approved recovery. Atomically revoke associated proofs/sessions by epoch. LAST_FACTOR_REQUIRES_RECOVERY. |
| CR-14.recoveryRequest.v1 | input {case_reference:opaque,provider_proof_ref:opaque} | {recovery_id:opaque,state:"PENDING_REVIEW",version:1} | Verified subject, rate limit and no active duplicate. Create case without restoring access. RECOVERY_NOT_ELIGIBLE. |
| CR-14.recoveryDecide.v1 | selectors {recovery_id:opaque}; input {decision:"APPROVE" or "REJECT",reason_code:string 1…64}; expected_version | {recovery_id:opaque,state:"APPROVED" or "REJECTED",version:version} | Independent security reviewer, phishing-resistant MFA and case JIT. Two distinct reviewers candidate for loss of all factors. Approval permits reenrollment only, revokes old factors/proofs and triggers notifications. REVIEW_CONFLICT. |
| CR-14.approvalRequest.v1 | input {operation_intent_id:opaque,intent_digest:hex64,target_version:version,target_scope:{tenant_id:opaque,resource_id?:opaque}} | {approval_id:opaque,state:"PENDING",version:1,expires_at:UTC} | Initiator current owner-specific capability; record tied to exact intent. Candidate approval expiry 900s. |
| CR-14.approvalDecide.v1 | selectors {approval_id:opaque}; input {decision:"APPROVE" or "REJECT",reason_code:string 1…64}; expected_version | {approval_id:opaque,state:"APPROVED" or "REJECTED",version:version} | Distinct current authorized approver with strong MFA. SELF_APPROVAL_DENIED, APPROVAL_EXPIRED. No scope widening. |
| CR-14.approvalRevoke.v1 | selectors {approval_id:opaque}; input {reason_code:string 1…64}; expected_version | {approval_id:opaque,state:"REVOKED",version:version} | Approver or authorized security revoker. Stops unsent effects; possible sent effect reconciles UNKNOWN. |
| CR-14.jitRequest.v1 | input {case_id:opaque,actions:array unique string <=128 max16,resource_ids:array unique opaque max32,reason_code:string 1…64} | {jit_id:opaque,state:"PENDING",version:1} | Separate OP identity, phishing-resistant MFA, open assigned case, requested actions subset of OP policy. |
| CR-14.jitDecide.v1 | selectors {jit_id:opaque}; input {decision:"APPROVE" or "REJECT"}; expected_version | {jit_id:opaque,state:"ACTIVE" or "REJECTED",version:version,expires_at?:UTC} | Independent authorized OP approver where policy requires dual, mandatory audit durable. Approved scope immutable; maximum candidate TTL 1800s. JIT_CASE_CLOSED, AUDIT_UNAVAILABLE. |
| CR-14.jitRevoke.v1 | selectors {jit_id:opaque}; input {reason_code:string 1…64}; expected_version | {jit_id:opaque,state:"REVOKED",version:version} | Issuer, case controller or authorized security revoker. CAS plus revocation event. Use checks current case/epoch before data access and effects. |

All approvals retain actor and approver protected refs, intent/version/scope, expiry, revocation and audit version. JIT never changes tenant content ownership. Failed audit makes JIT issuance/use TEMPORARILY_UNAVAILABLE with no sensitive access. Factor recovery cannot be completed by claimant alone. Concrete external factor provider and legal retention remain OPEN; candidate protocol only exchanges opaque references with trusted adapter, never raw secrets through command/audit.

Exact error payload example {"request_id":"rq-2","error":{"code":"SELF_APPROVAL_DENIED","retryable":false,"correlation_id":"corr-2"}}. TEMPORARILY_UNAVAILABLE and RATE_LIMITED have retryable true; all other defined policy/conflict/validation errors false, requiring new input or explicit renewed operation. AUTH errors expose no hidden object state. Every transition emits corresponding minimal Factor/Recovery/Approval/Jit event version 1 with envelope above. Approval/JIT/recovery reads use the single CR-14.status.v1 contract defined above.

A-55 also checks failed enrollment/recovery and self-approval; A-60 covers audit failure, closed case, expired JIT and revoked independent approval before dequeue. Synthetic example: op-1 requests jit for case-1 actions ["diagnostics.view"], r-1; op-2 approves with fresh factor. JIT grants only redacted r-1 diagnostics until expiry. Reading answers under that grant returns NOT_FOUND/denial without answer payload.


Candidate factor implementation is WebAuthn through a trusted server adapter, with user verification required, allowlisted RP ID/origin and server challenge binding. OP additionally requires phishing-resistant attestation policy selected before deployment. Provider integration remains proposed. Adapter accepts opaque response_ref pointing to a separately bounded WebAuthn response (maximum 16KiB, one response, no arbitrary URL). It verifies RP ID hash, origin, challenge, user verification and signature, and rejects unknown credential or replay. Recovery of an OP identity with no usable independent factor stays suspended until two distinct authorized reviewers approve reenrollment under the recovery case. No temporary bypass credential is issued.

CR-14.browserBegin.v1 input {challenge_id:opaque}; result {browser_flow_id:opaque,authorization_url:string HTTPS <=2048,expires_at:UTC}. Server constructs an allowlisted same-backend URL, never client return URL, and binds state to initiating actor/session/audience/intent. Candidate expiry 120s. CR-14.browserComplete.v1 input {browser_flow_id:opaque,state:opaque,completion_ref:opaque}; result {challenge_id:opaque,state:"CONFIRMED_ADAPTER_RESPONSE",factor_response_ref:opaque}. Trusted adapter confirmation and one-time browser-state consumption occur atomically; challenge remains ISSUED until CR-14.establish.v1 consumes factor_response_ref, changes challenge to VERIFIED and creates proof. Mismatch gives INVALID_CONTEXT, replay returns the same visible adapter-confirmation state only to the initiating session while the challenge is active. Proof is established exclusively via CR-14.establish.v1. Cross-session callback, changed audience, or expired flow yields no proof and no protected mutation. Add these child operations to the common MFA audit envelope and A-55.


## Final normative integration precedence

Canonical child IDs, scope/input spelling and request/result/error fields are the 113 rows of CAPABILITY_MATRIX.csv pinned to S3 dba61c507fcb90a1a2dfbf006282c409ae62ab68. Earlier short child IDs in this document are semantic draft aliases, not additional wire endpoints. Missing lifecycle mappings remain D2-W3-S4-03 OPEN. S1 ca920df4da9026cc98f1b8184600c0e18a87ff20 supplies the shared PROPOSED candidate: challenge300s, proof120s, approval900s, JIT1800s; handle ASCII3–24 with five claim requests/minute/subject and cooldown30d; rolling backup30d. Earlier numeric examples yield to this table. Initial owner requires two verified persons and independent approval; absence keeps binding STAGED. No recovery bypass is implied. Publication audiences still require explicit reconciliation under D2-W3-S4-02.

## Reviewer confirmation at S3 45ab28d

The119-operation CAPABILITY_MATRIX is the current field/action/authority map. It supersedes the113-row map and short draft aliases. Canonical lifecycle aliases and field transforms are COMMAND_CATALOG.aliases on45ab28dae4661407bc9e234f85c31c3fdf2977b0. Enrollment completion uses factor.enroll, six new routes provide enrollment begin, approval revoke, JIT decide/revoke, recovery decide and reissue review. Proof ACTIVE/BOUND/EXPIRED/REVOKED is a closed authority enum; BOUND can continue only its original operation with current freshness. Profile persisted DELETION_PENDING immediately denies publication, DISABLED is its visibility-only response alias, DELETED means completed cleanup. Publication uses selected EXPLICIT_CONTEXT. Shared challenge300/proof120/approval900/JIT1800 seconds remain PROPOSED. Provider selection remains open. Matrix specializes system dispatch/evaluate, provider login, factor receipt, browser handoff, independent approval and OP controls rather than treating a session as sufficient.
