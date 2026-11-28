# Authentication, authorization and privacy

Current normative D2 v2. Sources are accepted D1 v2 AUTH-01/SEC-03, HANDLE-01/O-05/G-ID, EX-01…06 and TB-09, D2-R1 audit ea3167e7b4751532341fb3df81c72e1861ae2130 and OWNER_DELEGATION.md. Chief decision CE-R1-AUTH-01 below selects one complete design. Actual issuer keys, RP origin, reviewer identities and legal applicability are deployment inputs. No product runtime is claimed.

## Authority and wire surface

Public commands use POST /v2/contracts/{canonical child ID}, X-Contract-Manifest:2, JSON Schema2020-12 and canonical request/result/error envelopes in §08. CAPABILITY_MATRIX contains current127 operations and exact schema refs. AuthorityScope is TENANT{tenant_id} XOR GLOBAL_OWNER{owner_subject_id}; public GLOBAL_OWNER{} derives owner from session. Resource is a separately validated selector, not a third authority-scope variant. AutomationWindow TENANT/RESOURCE is a quota partition and grants no authority.

Opaque identifiers are strings1…128, versions positive integers, UTC timestamps RFC3339 ending Z. Client selectors do not authorize. Sensitive mutations check current session/membership/binding epochs and action/resource capability, strong assurance, intent and applicable independent approval. Authentication audience derives from application/BYOB configuration, never profile visibility. Replay rechecks visibility and returns original historical receipt only while disclosable; it never grants renewed ownership or reruns a mutation. Idempotency scope includes manifest, actor, authority scope, child ID, target and key, retention7d.

Ordinary session proves actor. Capability permits action. Confirmation records intent. StepUpProof proves stronger authentication. Public Profile/Handle conveys no capability. Protected actions include rule/config publication and rollback, Admin assignment/delegation, owner transfer, BYOB rotation/transfer/offboarding. Owner-specific dual flow requires independent current authorized approver for exact intent/scope/version. OP uses separate identity, phishing-resistant MFA and case-bound JIT. Failure of MFA or mandatory audit closes issuance/use. JIT never implicitly authorizes tenant content.

## CE-R1-AUTH-01 — initial trust and recovery

Decision date2026-11-28 UTC; author CHIEF_ENGINEER_UNDER_OWNER_DELEGATION; source explicit chief instruction plus D2-R1 OWNER_DELEGATION. Alternatives were pre-enrolled external credential import, nominated subject plus one independent authorized reviewer, or two independent reviewers in addition to nominee. Selected bootstrap is verified nominee plus ONE independent authorized phishing-resistant reviewer, with nomination issued by installed trusted service. These are two verified actors; this does not assert two distinct physical humans. Rationale: independent control verification closes first-factor cycle without broad privileged bypass or extra unsupported review requirement. Lost-all-factor recovery separately requires TWO independent authorized reviewers, both different from target. Impact: bootstrap session/admit, enrollment, recovery, activation, storage and A-55/A-60/X-01/X-02/X-10.

Permit300s, enrollment/challenge300s, proof120s, approval900s, JIT maximum1800s. Every child expiry is capped by upstream receipt/admission expiry. Review evidence and issuer trust version are durable. Expired/revoked issuer/nomination/review denies enrollment or activation. No factor is needed to obtain the limited first-enrollment permit; tenant activation remains protected by the newly enrolled factor.

### Exact first-session to activation path

1. CR-02.bootstrap.session.establish.v1 verifies configured provider assertion receipt and service-signed nomination against installed issuer key/version and nonce, exact subject/bootstrap audience/prospective project. It persists BootstrapNomination and restricted GLOBAL_OWNER session purpose BOOTSTRAP_RESTRICTED. No tenant grant is created.
2. CR-01.project.create.v1 uses that session only for the nominated prospective project. Validate live nomination ISSUED/REVIEWED for the exact prospective_project_id; create project STAGED with protected candidate-owner reference, immutable receipt and audit atomically. Project STAGED is a Tenant state, never a BootstrapNomination enum. It cannot grant active owner/admin capability, read tenant content or allocate arbitrary projects.
3. CR-14.bootstrap.admit.v1 verifies nominated subject plus ONE independent authorized reviewer receipt, signed control evidence, key version, expiry/revoke and STAGED project. It persists one ISSUED BootstrapPermit. Unique nomination identity prevents duplicate permit issue. Permit bound subject/audience/project authorizes only FIRST_FACTOR enrollment.
4. CR-14.assurance.factor.enrollment.begin.v1 selects admission FIRST_FACTOR{bootstrap_permit_id}; atomically consume ISSUED permit and create PENDING FactorEnrollment plus challenge. No preexisting proof required.
5. CR-14.assurance.factor.enroll.v1 validates trusted WebAuthn registration response for exact enrollment/session/audience/challenge. CAS enrollment PENDING→VERIFIED, insert ACTIVE factor and consume challenge with audit/receipt atomically. Factor completion alone grants no tenant capability.
6. CR-14.assurance.establish.v1 validates assertion from that factor and produces ACTIVE proof bound to exact CR-01.binding.activate.v1 intent.
7. CR-01.binding.activate.v1 input.intent FIRST_OWNER invokes COORD-first-owner.activate. It locks nominated Tenant, session, proof and admission lineage; expected_version compares Tenant.version. It verifies restricted nominated subject/audience, STAGED tenant, current independent control approval, consumed-but-not-revoked permit lineage, VERIFIED enrollment/ACTIVE factor, fresh exact FIRST_OWNER proof and current epochs. One UnitOfWork performs five authoritative writes: (1) Tenant STAGED→ACTIVE/version+1; (2) first owner CapabilityGrant ACTIVE/version1; (3) nominated restricted session→STANDARD tenant authority/version+1; (4) immutable MutationReceipt for FIRST_OWNER; (5) proof ACTIVE→BOUND LOCAL_MUTATION referencing that receipt. Audit, events and idempotency receipt commit with these writes. This branch does not activate BotBinding, require Telegram verification or enqueue any external effect. Ordinary input.intent BINDING separately checks binding.manage, resource/Telegram verification and BotBinding CAS/effect gates.

No additional public bootstrap.request/review/activate routes exist. Nomination/control receipt production is an internal installation procedure. Installed issuer service is trusted deployment authority, never client actor_type. No universal bootstrap capability is minted.

## CE-R1-AUTH-02 — invited zero-factor recipient

Chief-directed selection2026-11-28 UTC under OWNER_DELEGATION, author CHIEF_ENGINEER_UNDER_OWNER_DELEGATION. Alternative requiring preexisting factor before accepting an invitation creates the same enrollment cycle; unrestricted enrollment admission would grant excessive trust. Selected INVITED_FIRST_FACTOR is a limited enrollment permit for an addressed zero-factor Admin/Moderator invitee or owner-transfer recipient in an ACTIVE tenant.

Permit issuer is Identity-owned admission service after verifying current addressed invitation/transfer, target verified subject/audience, ACTIVE tenant, source issuer capability and current issuer/session/ownership epochs. It freezes parent type TEAM_INVITATION or OWNERSHIP_TRANSFER, parent ID/version, target subject, tenant, audience, issuer and epoch, expiry and intended role/action. TTL<=300s and <=parent invitation/transfer/approval expiry; revoked/expired/consumed parent invalidates permit. A permit can create one enrollment only, never accept invitation, issue role, activate tenant or transfer owner.

Enrollment admission union gains INVITED_FIRST_FACTOR{invited_enrollment_permit_id}. At issue, begin and completion recheck parent state/address/expiry/revoke, target/audience, ACTIVE tenant, issuer epochs and the current required independent approval bound to the parent action/scope/intent/version. Approval expiry or revocation invalidates this admission even if the parent invitation remains visible. Begin atomically consumes permit and creates PENDING enrollment; completion creates ACTIVE factor only. Recipient then establishes fresh proof for existing guarded CR-12 invitation acceptance or CR-12.owner.transfer.accept.v1. Only guarded acceptance with current parent/issuer scope and required approval grants privilege; losing/revoked invitation leaves a factor without tenant privilege.

INVITED_FIRST_FACTOR permit must have typed authoritative store and own-state read mapping equivalent to bootstrap/recovery one-use admission. Current S3 766a681 enrollment schema has FIRST_FACTOR/ADDITIONAL/RECOVERY only. Exact remaining gap S4-R1-INVITED-01: add closed discriminant plus invited permit record/schema/writer/status and issue/read producer mapped to existing addressed invitation/transfer routes; register expiry/revoke/consume transitions and parent epoch checks. This selected rule is normative, while the missing S3 DTO/storage integration remains explicit and prevents claiming full zero-factor invitee closure.

## Persistent admission and assurance

| Record | Exact authority fields and lifecycle |
| --- | --- |
| bootstrap_nomination | id/version/created_at/updated_at, subject_id, audience, prospective_project_id, issuer_id, issuer_key_version, nomination_digest, reviewer_id, issued_at, expires_at, revoked_at, state ISSUED/REVIEWED/CONSUMED/EXPIRED/REVOKED. Writer Identity trusted receipt intake; unique nomination digest and prospective project. Control-review evidence is stored on bootstrap_permit, not an invented nomination field. |
| bootstrap_permit | subject_id, audience, project_id, nomination_id, reviewer_id, control_evidence_ref, nomination/control digests, trust_anchor_version, enrollment_id nullable, expires/consumed/revoked timestamps. ISSUED→CONSUMED/EXPIRED/REVOKED, writer bootstrap.admit/enrollment coordinator. |
| factor_enrollment | subject_id, session_id, audience, challenge_id, permit_id nullable, recovery_authorization_id nullable, authorizing_proof_id nullable, factor_id nullable, expiry. Exactly one admission source; PENDING→VERIFIED/EXPIRED/REVOKED; VERIFIED requires factor and consumed challenge. |
| recovery_case / recovery_authorization | Case fields id/version/timestamps, subject_id, case_reference, provider_proof_ref, reviewer_ids, decision_reason, state PENDING_REVIEW/APPROVED/REJECTED/CLOSED. Authorization fields id/version/timestamps, subject_id, recovery_case_id, reviewer_one_id, reviewer_two_id, enrollment_id nullable, expires_at, consumed_at nullable, state ISSUED/CONSUMED/EXPIRED/REVOKED. Two distinct independent reviewers precede APPROVED and authorization issue. |
| step_up_proof | subject/session/challenge/intent/audience/scope, assurance, current epochs, target command/scope/version/digest, issued/expiry/revoke, binding_kind, operation_id nullable, mutation_receipt_id nullable, bound_at nullable. ACTIVE/BOUND/EXPIRED/REVOKED only. |
| Approval/JIT | Immutable intent/scope/version and protected issuer/approver refs; current expiry/revoke and case ID. JIT scope subset requested/approved actions/resources. Independent approval never self-approved. |

All writes atomically include aggregate CAS, typed event, redacted audit and idempotency receipt. Enrollment begin consumes exactly once; completion races produce one factor. Restart reads durable permit/enrollment/challenge, never trusts client completion or regenerates review evidence. Rejected/expired permits cannot be reused. GC retains admission provenance90d and dependent lifetimes, receipts7d. Credential custody stores only needed registered public-key/opaque adapter references; private authenticators never enter audit.

Additional factor admission ADDITIONAL{proof selector} requires existing fresh strong factor proof. Recovery admission RECOVERY{recovery_authorization_id} requires completed TWO-reviewer case and consumes only reenrollment authority. Old factor/session/proof epochs are revoked before replacement use. Recovery authorization read is CR-14.assurance.recovery.authorization.read.v1 and returns own state only. Neither claimant alone nor a bootstrap permit can replace a factor on an already established identity.

## Proof consume and terminal invariants

ACTIVE is UNBOUND with both binding IDs and bound_at null. BOUND is LOCAL_MUTATION with mutation_receipt_id nonnull, operation_id null, bound_at nonnull; OR EXTERNAL_OPERATION with operation_id nonnull, mutation_receipt_id null, bound_at nonnull. EXPIRED/REVOKED must preserve exactly the prior binding tuple, including nulls for formerly unbound proof. Writer compares old and new tuple; changing kind/IDs/bound_at is forbidden once bound. Terminal state never bypasses XOR. Target/intent/epochs immutable. Unique challenge/receipt/operation constraints prevent second consume.

Local rule publish commits policy version+MutationReceipt+proof ACTIVE→BOUND LOCAL_MUTATION atomically; no external Operation/outbox is invented. Same-key replay returns original visible receipt, second key is a different intent and denies consumed proof. Failed transaction leaves proof ACTIVE. External intent commits Operation/outbox/receipt and EXTERNAL_OPERATION binding atomically. Worker rechecks current proof/approval/JIT/epochs/bot rights. Definitely unsent expiry→EXPIRED, revoke→CANCELLED; possible prior send→UNKNOWN and reconcile. New proof does not resend UNKNOWN.

## Browser ceremony — WEBAUTHN-NETWORK-1

Current S3 766a681 factor.enrollment.begin returns typed public_key_creation_options; assurance.evaluate returns typed public_key_request_options. Options are server-owned challenge/RP/user/credential constraints for the admitted enrollment or proof intent. Browser calls navigator.credentials.create/get and posts bounded raw base64url authenticator_response to existing factor.enroll or assurance.establish alternative input. The trusted adapter validates configured RP ID, origin, WebAuthn type, exact challenge, signature, user verification, credential owner, session/audience/intent, expiry and replay before generating an internal verified receipt. Public caller cannot claim a trusted response_ref without a reachable producer.

Registration response carries id/rawId/type public-key and response clientDataJSON/attestationObject. Assertion response carries id/rawId/type and response clientDataJSON/authenticatorData/signature/userHandle nullable. Each field and whole decoded body obey current linked schemas and adapter byte limits; unknown properties rejected. Client options cannot replace server challenge, RP ID, audience or user-verification policy. Oversize/malformed/wrong-origin response produces no factor/proof.

Dedicated-browser start/complete retain one-use handoff bound to initiating session/audience/intent. Complete returns adapter confirmation/factor receipt only, never proof; pending challenge remains ISSUED until establish. WebView fallback must use the same server-owned ceremony options and bounded raw-response branches, with no session credential cross-audience reuse.

## Profile and handle dictionary

Profile fields: profile_id opaque PK, protected owner_ref FK InternalIdentity, version positive, state PRIVATE/PUBLISHED/DELETION_PENDING/DELETED, display_name string <=80 nullable, bio string <=500 nullable, notice_version positive, visibility {audience:PRIVATE or EXPLICIT_CONTEXT, context_ids:array opaque max32}, published_fields subset [display_name,bio,handle], privacy_epoch positive, created_at/updated_at UTC, deletion_requested_at/completed_at nullable. Contexts must be authorized and explicitly selected. Selected avoids global directory. Default PRIVATE, empty fields. Profile owner uniqueness one active profile per InternalIdentity; no client owner UID.

HandleReservation fields: normalized_key PK unique globally in single primary-region authoritative registry, normalization_version positive, reservation_id opaque, generation positive, protected owner_ref, profile_id nullable, state RESERVED/COOLDOWN/REISSUE_ELIGIBLE, version positive, claimed_at, released_at nullable, eligible_at nullable, review_state PENDING/APPROVED/REJECTED. Selected canonicalization ASCII lowercase [a-z][a-z0-9_]{2,23}; trim ASCII surrounding whitespace then lowercase; reject Unicode/confusables rather than transliterate. Policy version pins algorithm. Cooldown selected 30d and independent impersonation review before reissue. Values are ACCEPTED_UNDER_OWNER_DELEGATION; uniqueness and safe lifecycle ACCEPTED.

## CR-15 child operations

Each mutation emits ProfileCreated/Updated/Published/Unpublished/DeletionRequested or Deleted version 1, carrying only profile_id/version/privacy_epoch and event class. Read owner data never enters common audit.

| ID | Exact input | Exact data result | Transaction and authority |
| --- | --- | --- | --- |
| CR-15.profile.create.v1 | notice_version positive; opt_in literal true | {profile_id, state:"PRIVATE",version:1} | Own authenticated subject; unique active owner; create private defaults and dedup atomically. |
| CR-15.profile.read.v1 | none; selectors.profile_id opaque | {profile_id,version,state,fields:{display_name?:string,bio?:string,handle?:string}} | Owner sees own fields; others see only current published permitted fields. Absent/hidden returns NOT_FOUND. |
| CR-15.profile.update.v1 | fields object with display_name string or null and/or bio string or null; at least one | {profile_id,version,state,privacy_epoch} | Owner + expected_version; fields update, version increment. New fields stay unlisted until publish. |
| CR-15.profile.publish.v1 | published_fields array unique max3; visibility {audience:"EXPLICIT_CONTEXT",context_ids array 1…32} | {profile_id,version,state:"PUBLISHED",privacy_epoch} | Owner, allowed contexts, current notice; CAS and invalidate old projections. |
| CR-15.profile.unpublish.v1 | none | {profile_id,version,state:"PRIVATE",privacy_epoch} | Owner CAS; immediate authoritative deny and invalidate all public projections. Reservation persists. |
| CR-15.profile.delete.v1 | confirmation literal "DELETE_PROFILE" | {profile_id,version,state:"DELETION_PENDING",operation_id} | Owner CAS, privacy epoch increment and deletion job atomically. Bind handle release intent. Worker deletes fields and projections, then DELETED. |

DELETED read is unavailable except own deletion status in authorized operation read. Delete is independent of operational identity and membership. Changes publish no field content. Unpublish/delete/scope narrowing invalidate lookup, cache and queued projection writes. Readers check current privacy watermark; unavailable watermark denies affected read. DISABLED is a visibility-only UI alias for DELETION_PENDING; it is never persisted. Cleanup failures remain DELETION_PENDING and never reopen visibility. Selected cleanup deadline 24h, backup expiry rolling 30d ACCEPTED_UNDER_OWNER_DELEGATION; legal deployment review is a required launch input.

Example create input {"notice_version":1,"opt_in":true} returns PRIVATE v1. Publish expected_version 1 with fields ["display_name"] and context ["community-1"] returns PUBLISHED v2. Other context read gets NOT_FOUND. Unpublish v2 returns PRIVATE v3; replay old publish key cannot reactivate it (A-57).

## CR-16 child operations

| ID | Exact input | Exact data result | Exact semantics |
| --- | --- | --- | --- |
| CR-16.handle.availability.v1 | candidate string 3…24 | {availability:"AVAILABLE" or "UNAVAILABLE",normalization_version:1} | Preliminary rate-limited query; never discloses reservation reason/owner/profile. Selected 5 claim requests/min per subject; availability 10 requests/min per session and 100/min per tenant. Registry outage gives TEMPORARILY_UNAVAILABLE. |
| CR-16.handle.claim.v1 | candidate string 3…24; normalization_version literal 1 | {reservation_id,generation,version,normalized_handle} | Own profile optional, subject verified. Normalize then unique-key atomic insert or eligible-generation CAS; no owner supplied. Global authority primary region. |
| CR-16.handle.release.v1 | none; selectors.reservation_id opaque | {reservation_id,generation,version,state:"COOLDOWN",eligible_at} | Own reservation expected version; sever public lookup and profile handle, increment privacy epoch and reserve cooldown atomically. |
| CR-16.handle.reissue.review.v1 | decision APPROVE or REJECT; reason_code string <=64 | {reservation_id,version,review_state} | Restricted security reviewer with scoped capability, strong assurance and independent subject. Never owner self-review. |

Errors HANDLE_UNAVAILABLE generic, NORMALIZATION_VERSION_UNSUPPORTED, RATE_LIMITED. Claim of "Alpha" concurrent with "alpha" produces one successful reservation and one HANDLE_UNAVAILABLE (A-56). Availability never promises claim success. Reissue requires both elapsed cooldown and APPROVED review. New generation invalidates old public links; profile links resolve immutable profile ID + generation, never silently redirect to new holder. Replay checks generation and returns no confirmation of current ownership after release/reissue.

## Privacy, deletion and threats

| Data purpose | Selected retention and deletion trigger | Access |
| --- | --- | --- |
| Session and challenge | Expiry plus 24h minimal dedup; revoke on compromise | Identity only; no raw factor logging |
| Proof/approval/JIT | 90d minimal security audit after completion; factor material never stored here | scoped security audit |
| Profile fields | Until withdrawal; disabled immediately, cleanup <=24h, backups expire within rolling 30d ACCEPTED_UNDER_OWNER_DELEGATION | owner and explicit published audience |
| Handle cooldown | 30d after release plus review lifecycle; retain only necessary anti-impersonation marker | registry; generic availability |
| Form answer | 90d after membership ends selected; correction retains minimal revision metadata, deleted text removed | subject and scoped answers.read |
| Operation/audit | 30d after closure for Operation, 90d for security audit, 14d for redacted diagnostic logs selected; no form/profile body | own visible result or scoped diagnostic capability |

Retention is the selected design profile; legal/platform deployment review validates applicability before real data. Restore first applies external deletion/revocation journal, current session/binding epochs, privacy and reservation generations. If journal unavailable, affected reads/jobs pause. Tombstone never reidentifies a deleted person. Data export separates aggregates, individual answers and own-data requests, logs purpose and scope, excludes secrets and foreign memberships. Small cohort selected suppression k=5 prevents direct breakdown disclosure; overlapping queries need rate controls and review.

Threat cases: forged audience denied by server binding; role escalation denied by delegation subset and ancestry checks; stolen ordinary admin session requires step-up; OP compromise constrained by separate phishing-resistant identity and case JIT; handle enumeration limited generic responses; reissue impersonation blocked by generation/cooldown/review; stale backup cannot resurrect publication; untrusted AI/text cannot create capabilities. FUNCTIONAL_TEST uses synthetic identities and MFA adapter fixtures explicitly; STANDARD tests real selected factor and revocation; HIGH_PRODUCTION adds phishing, recovery, concurrency and restoration threat vectors. All are future NOT_RUN.

Capability semantics are in CAPABILITY_MATRIX.csv. Grants contain issuer, subject, tenant/resource/action scope, expiry and parent grant. Child scope/action/expiry is a subset; revocation invalidates descendants and pending invitations before effect. Owner override creates a new versioned decision with reason in own scope. Telegram admin status grants no GENEZIS permission. System prohibition always wins. All commands recheck current authority on replay and external effect.




## Privacy scope and restore

AuthorityScope TENANT{tenant_id} or GLOBAL_OWNER{owner_subject_id}; storage global_owner_id is same protected subject resolved by Identity. Public GLOBAL_OWNER selector contains no subject. Tenant purge targets separate target_subject_id within tenant and never removes global voluntary profile. Global profile deletion preserves operational membership. Exact sealed manifest includes SOURCE/PROJECTION/JOBS/CACHE/RESTORE with target revision/store generation and owner scope. Wrong owner/tenant/revision/generation, missing consumer or unsealed manifest denies completion and reopening. Restore applies current revocation/deletion/privacy/handle-generation watermarks before reads/jobs. Terminal ACK cannot satisfy another store generation. Privacy ledger retained at least37d and all referenced restore horizons.

Acceptance A-55/A-60/X-01/X-02 cover no-factor first enrollment, duplicate/expired/revoked/wrong-audience permit, concurrent completion, restart, additional factor deny, two-review recovery, local consume/replay/new-key deny and possible-send UNKNOWN. A-56/A-57/X-08/X-11 cover handle races, withdrawal, old links/cache/reissue and restore. These are documentary vectors and future runtime NOT_RUN.
