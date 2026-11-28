# Authentication and privacy — normative D2 v2

Status EDITORIAL_CORRECTION_FOR_REAUDIT. Sources: accepted D1 v2 cff2e1bce49084af8aed615217e292dd752ca9ed AUTH-01/HANDLE-01; EX-01…06 and TB-09; D2 audit at base ea3167e, findings A01/A02/A03 and OWNER_DELEGATION.md. Source archive remains independently unread by this cloud author. Full auditor package, including review evidence and owner delegation, was read for this correction. Decisions are selected by CHIEF_ENGINEER_UNDER_OWNER_DELEGATION, 2026-11-28 UTC, subject to chief integration. This file replaces the v1 draft auth vocabulary. Canonical wire child IDs and envelopes come from COMMAND_CATALOG and §08, with changes explicitly listed below. Short CR-14/15/16 names in profile tables are semantic aliases resolved through that catalog, never additional routes.

## Selected security profile

Server derives actor, tenant/resource authority, audience, session/membership/binding epochs, capabilities and current time. Client IDs select objects. Ordinary login, action permission, intent confirmation, strong assurance and independent approval remain distinct predicates. Sensitive rule/config publication, Admin assignment/delegation, ownership and BYOB changes require strong MFA and current scoped capability. Owner-specific assignment/transfer also requires distinct current authorized approver bound to same intent/version/scope. OP identity is separate, uses phishing-resistant WebAuthn, case-bound JIT and durable audit; failed MFA/audit denies issuance and use. JIT grants no implicit tenant content.

Selected WebAuthn adapter verifies RP ID/origin, challenge, signature and user verification. RP ID/origin and actual reviewers are typed deployment inputs, never fabricated values. Factor material stays in credential store; commands carry opaque bounded references. Provider response maximum 16KiB. Browser fallback shares backend, single-use server state, actor/session/audience/intent; no client-controlled return URL. Callback confirms adapter response only; establish validates it and creates proof. Unsupported flow denies protected mutation.

Selected durations: challenge/enrollment 300s; proof120s; approval900s; JIT1800s; bootstrap permit300s; bootstrap admission24h; browser handoff300s. Session access15min, member inactivity24h/max7d, admin inactivity15min/max8h, rotated refresh with reuse revoke. Protected mutations and effects require authoritative epoch checks. Read cache<=30s with event invalidation has a bounded revoke window. Idempotency receipts7d; security audit90d; diagnostic logs14d; completed Operations30d. Daily backup00:00UTC retained30d, RPO24h. Support weekdays07:00–15:00UTC, RTO4 working hours. Legal compliance validation remains a launch input.

## First owner, first factor and activation

Choose supervised nomination with two independent existing security reviewers. Reviewers authenticate through deployment-authority OP IdP with phishing-resistant MFA. Their initial identity configuration is a typed installation trust input; no tenant MFA is required to validate their independent external identity. This closes initial-owner circularity while keeping privileged tenant activation behind the new owner's first factor.

1. Ordinary provider assertion establishes nominated subject and audience. Bootstrap request creates PENDING admission, tenant STAGED. No factor or tenant capability is granted.
2. Each reviewer independently verifies project-control evidence and named subject binding; signed evidence references and decisions persist. Two distinct reviewers, neither subject, approve exact admission digest. Bot token possession alone is insufficient.
3. Trusted admission service issues one FIRST_FACTOR EnrollmentPermit only after both approvals and current subject/audience checks. Permit cannot authorize publication, ownership activation, login impersonation, JIT or arbitrary factor addition.
4. Enrollment begin consumes permit once and writes PENDING FactorEnrollment with server challenge. No StepUpProof is required on this one explicitly limited path.
5. Verified WebAuthn registration atomically transitions enrollment PENDING→VERIFIED and creates first ACTIVE FactorRegistration. It does not activate tenant.
6. Owner uses that new factor to establish proof for bootstrap.activate intent. Activation atomically checks current admission, independent reviews, factor, proof, epochs and tenant STAGED version, binds proof to LOCAL_MUTATION receipt, sets owner capability and tenant ACTIVE. Binding resource activation separately still requires validated Telegram rights.

Duplicate invite/admission uses same subject/audience/tenant uniqueness, and cannot mint multiple live permits. Expiry/revoke/wrong audience denies begin. CAS permits one concurrent enrollment completion. Restart resumes stored enrollment/challenge, never reconstructs approval from UI. Failed enrollment permits explicit replacement only after old enrollment is REVOKED/EXPIRED and old permit consumed state retained; unique ACTIVE factor constraint prevents duplicates.

## Durable auth records

All IDs opaque nonempty strings<=128; versions integers>=1; digests lowercase hex64; timestamps RFC3339 UTC Z. Writers MOD-02 except tenant activation MOD-01 transaction. Every mutable record carries version, created_at, updated_at, actor_ref protected, audit correlation. Scoped FK and unique constraints checked server-side.

| Record/store | Required fields beyond common | States/keys/retention |
| --- | --- | --- |
| BootstrapAdmission / bootstrap_admission | admission_id PK, tenant_id, nominated_subject_ref, audience, session_epoch, evidence_digest, expires_at, revoked_at nullable | PENDING→APPROVED/REJECTED/EXPIRED/REVOKED; APPROVED→ACTIVATED/EXPIRED/REVOKED. Unique live(tenant,subject,audience). Security evidence90d after terminal. |
| AdmissionReview / auth_independent_review | review_id PK, case_kind BOOTSTRAP/RECOVERY, case_id FK, reviewer_ref, decision APPROVE/REJECT, evidence_ref, evidence_digest, assurance_receipt_ref, expires_at | immutable decision; UNIQUE(case_kind,case_id,reviewer_ref); revocation record invalidates approval. No credentials or evidence body in common audit. |
| EnrollmentPermit / enrollment_permit | permit_id PK, kind FIRST_FACTOR/RECOVERY, subject_ref, audience, tenant_id nullable for global recovery, admission_id or recovery_id exclusive FK, intent_digest, expires_at, consumed_enrollment_id nullable | ISSUED→CONSUMED/EXPIRED/REVOKED; unique live(case,subject,audience). CONSUMED only with enrollment FK. Audit90d, dedup7d minimum. |
| FactorEnrollment / factor_enrollment | enrollment_id PK, subject_ref, audience, session_epoch, admission_kind FIRST_FACTOR/RECOVERY/ADDITIONAL, permit_id nullable, proof_id nullable, challenge_id FK, factor_kind, expires_at, factor_id nullable | PENDING→VERIFIED/EXPIRED/REVOKED. Exactly one admission source. VERIFIED requires factor_id and consumed challenge. Enrollment terminal metadata90d; challenge factor response removed after use. |
| RecoveryCase / auth_recovery_case | recovery_id PK, subject_ref, audience, evidence_digest, expires_at, permit_id nullable | PENDING_REVIEW→APPROVED/REJECTED/EXPIRED/REVOKED; APPROVED→COMPLETED/EXPIRED/REVOKED. Two independent review rows required before APPROVED. Completion requires verified new factor; old factors/session epochs revoked. |
| StepUpProof / step_up_proof | proof_id PK, subject_ref, audience, session/membership/binding epochs, target_command, scope, target_version, intent_digest, issued/expires, binding nullable union below | ACTIVE→BOUND/EXPIRED/REVOKED; BOUND→EXPIRED/REVOKED. No INVALID. Security metadata90d. |

FactorRegistration persists credential public key/reference, opaque credential ID, factor kind, protected owner, version and ACTIVE/REVOKED states, counters and verification metadata. Secrets are never placed in this documentation or public audit. Approval/JIT records retain immutable target intent/scope/version and separate expiry/revoke; use always checks current case and authority. Every writer atomically records state CAS, immutable event, redacted audit and command receipt. Browser return does not write factor or proof.

## Exact admission operations

Use canonical command envelope request_id, scope, input, idempotency_key and expected_version on existing aggregate. scope is selected, validated against server authority. Internal IP-bootstrap procedures in the table are receipt production specifications, not public command routes. Results use canonical request_id/result/correlation_id envelope. Error code enum includes INVALID_ARGUMENT, NOT_FOUND, VERSION_CONFLICT, IDEMPOTENCY_CONFLICT, TEMPORARILY_UNAVAILABLE and operation-specific codes below; never hidden subject data. No external Operation for these local transactions.

| Operation | Exact input fields | Exact result fields | Authority/atomic semantics |
| --- | --- | --- | --- |
| IP-bootstrap.nomination.receive.v1 | tenant_id opaque, nomination_ref opaque, provider_assertion_ref opaque, evidence_digest hex64 | admission_id opaque, state PENDING, version1, expires_at UTC | Verified ordinary nominated session; create STAGED admission+receipt. Same live admission returns visible reference. |
| IP-bootstrap.control.review.v1 | admission_id opaque, decision APPROVE/REJECT, evidence_ref opaque, evidence_digest hex64 | admission_id, review_id opaque, state PENDING/APPROVED/REJECTED, version positive | Independent deployment-authority reviewer with fresh phishing-resistant assertion; append unique reviewer evidence and admission CAS. REJECT closes admission; second valid approval sets APPROVED. |
| CR-14.bootstrap.admit.v1 | admission_id opaque | permit_id opaque, kind FIRST_FACTOR, state ISSUED, version1, expires_at UTC | Internal admission service; two current approvals plus live subject/audience. Unique live permit create+receipt. Ordinary user cannot call as service. |
| CR-14.assurance.factor.enrollment.begin.v1 | factor_kind PHISHING_RESISTANT, admission union {kind:FIRST_FACTOR,bootstrap_permit_id} or {kind:RECOVERY,recovery_authorization_id} or {kind:ADDITIONAL,proof_id} | enrollment_id opaque, enrollment_version positive, challenge_ref opaque, state ISSUED, expires_at UTC | FIRST/RECOVERY consume exact permit and create enrollment+challenge atomically. ADDITIONAL checks fresh existing-factor proof and binds local receipt. No generic bypass branch. |
| CR-14.assurance.factor.enroll.v1 | enrollment_id opaque, response_ref opaque | enrollment_id, enrollment_version positive, factor_id opaque, factor_version1, state VERIFIED | Trusted adapter verifies exact challenge/audience/session and factor response; CAS ISSUED; insert ACTIVE factor; challenge consume; receipt/event/audit atomically. |
| existing project activation coordinator | admission_id opaque, factor_id opaque, proof_id opaque | tenant_id opaque, tenant_version positive, state ACTIVE, mutation_receipt_id opaque | Live approved admission, VERIFIED enrollment and ACTIVE first factor, fresh owner proof for exact activate intent; CAS tenant STAGED and admission APPROVED→ACTIVATED plus owner grant+proof local binding+receipt atomically. |
| CR-14.assurance.recovery.decide.v1 | recovery_id opaque, decision APPROVE/REJECT, evidence_ref opaque, evidence_digest hex64 | recovery_id, recovery_version positive, state PENDING_REVIEW/APPROVED/REJECTED, permit_id optional opaque | Each distinct reviewer writes evidence; only second valid approval creates RECOVERY permit. Revoke old credentials/proofs/sessions before new factor allowed. No StepUpProof from lost subject required; reviewers carry their own strong assurance. |

Error predicates: ADMISSION_EXPIRED, ADMISSION_REVOKED, REVIEWER_NOT_INDEPENDENT, EVIDENCE_MISMATCH, PERMIT_EXPIRED, PERMIT_REVOKED, PERMIT_ALREADY_CONSUMED, AUDIENCE_MISMATCH, ENROLLMENT_EXPIRED, FACTOR_REJECTED, STEP_UP_REQUIRED, PROOF_BOUND_TO_OTHER_INTENT. Failures leave domain aggregate unchanged except explicit expiry/revocation transition and audit. Normal factor addition always requires current strong proof; first-factor permit cannot add another factor once first exists. Recovery request creates only a review case, never credentials/access. Lost-factor claimant cannot approve their own case.

CR-14.assurance.read.v1 selects reference_id and returns record_kind plus exact persisted state/version/expires_at. ENROLLMENT enum ISSUED/VERIFIED/EXPIRED/REVOKED; PERMIT ISSUED/CONSUMED/EXPIRED/REVOKED; BOOTSTRAP PENDING/APPROVED/REJECTED/ACTIVATED/EXPIRED/REVOKED; RECOVERY PENDING_REVIEW/APPROVED/REJECTED/COMPLETED/EXPIRED/REVOKED. Client aliases do not alter persisted states. Browser callbacks remain adapter confirmation and never return enrollment COMPLETED.

## Proof binding for local and external work

binding is a discriminated union: null while ACTIVE; {kind:LOCAL_MUTATION,mutation_receipt_id:opaque} or {kind:EXTERNAL_OPERATION,operation_id:opaque} while BOUND. BOUND retains same binding through EXPIRED/REVOKED for audit. Global unique proof binding once; referenced receipt immutable; local mutation_receipt_id FK references authoritative MutationReceipt carrying aggregate/action/version and immutable intent. External operation_id FK Operation. Union forbids both IDs, empty binding or a fake local external Operation.

Local publication commits RuleSpec version, MutationReceipt, proof ACTIVE→BOUND with LOCAL_MUTATION binding and audit/event atomically. No external outbox or Telegram operation is invented. Same semantic key replay reauthorizes current visibility and returns immutable receipt; second key even with same payload is another mutation and fails consumed proof. Failed transaction leaves proof ACTIVE. EXPIRED/REVOKED block future mutation; a previously committed local result remains historical truth. External intent commits Operation+outbox+receipt+EXTERNAL_OPERATION binding atomically, then worker rechecks proof/approval/JIT and current epochs before send. Definitely unsent expiry becomes EXPIRED; revoke CANCELLED; possible previous send UNKNOWN and reconcile. New proof never blindly repeats UNKNOWN.

Acceptance traces: no-factor subject→two durable independent reviews→one permit→ISSUED enrollment→VERIFIED factor→fresh proof→local activate. Negative cases include wrong audience, expired permit, duplicate/concurrent consume and restart. Normal add without proof fails. Recovery one approval stays PENDING_REVIEW; second approval permits reenrollment only. Local rule publish binds once, same-key replay returns receipt, second key denied, and external Operation count stays zero. A-55/A-60 and X-01/X-02/X-09/X-10/X-11 retain their original scope.

## Profile and handle dictionary

Profile fields: profile_id opaque PK, protected owner_ref FK InternalIdentity, version positive, state PRIVATE/PUBLISHED/DELETION_PENDING/DELETED, display_name string <=80 nullable, bio string <=500 nullable, notice_version positive, visibility {audience:PRIVATE or EXPLICIT_CONTEXT, context_ids:array opaque max32}, published_fields subset [display_name,bio,handle], privacy_epoch positive, created_at/updated_at UTC, deletion_requested_at/completed_at nullable. Contexts must be authorized and explicitly selected. Selected avoids global directory. Default PRIVATE, empty fields. Profile owner uniqueness one active profile per InternalIdentity; no client owner UID.

HandleReservation fields: normalized_key PK unique globally in single primary-region authoritative registry, normalization_version positive, reservation_id opaque, generation positive, protected owner_ref, profile_id nullable, state RESERVED/COOLDOWN/REISSUE_ELIGIBLE, version positive, claimed_at, released_at nullable, eligible_at nullable, review_state PENDING/APPROVED/REJECTED. Selected canonicalization ASCII lowercase [a-z][a-z0-9_]{2,23}; trim ASCII surrounding whitespace then lowercase; reject Unicode/confusables rather than transliterate. Policy version pins algorithm. Cooldown selected 30d and independent impersonation review before reissue. Values are ACCEPTED_UNDER_OWNER_DELEGATION; uniqueness and safe lifecycle ACCEPTED.

## CR-15 child operations

Each mutation emits ProfileCreated/Updated/Published/Unpublished/DeletionRequested or Deleted version 1, carrying only profile_id/version/privacy_epoch and event class. Read owner data never enters common audit.

| ID | Exact input | Exact data result | Transaction and authority |
| --- | --- | --- | --- |
| CR-15.create.v1 | notice_version positive; opt_in literal true | {profile_id, state:"PRIVATE",version:1} | Own authenticated subject; unique active owner; create private defaults and dedup atomically. |
| CR-15.read.v1 | none; selectors.profile_id opaque | {profile_id,version,state,fields:{display_name?:string,bio?:string,handle?:string}} | Owner sees own fields; others see only current published permitted fields. Absent/hidden returns NOT_FOUND. |
| CR-15.update.v1 | fields object with display_name string or null and/or bio string or null; at least one | {profile_id,version,state,privacy_epoch} | Owner + expected_version; fields update, version increment. New fields stay unlisted until publish. |
| CR-15.publish.v1 | published_fields array unique max3; visibility {audience:"EXPLICIT_CONTEXT",context_ids array 1…32} | {profile_id,version,state:"PUBLISHED",privacy_epoch} | Owner, allowed contexts, current notice; CAS and invalidate old projections. |
| CR-15.unpublish.v1 | none | {profile_id,version,state:"PRIVATE",privacy_epoch} | Owner CAS; immediate authoritative deny and invalidate all public projections. Reservation persists. |
| CR-15.delete.v1 | confirmation literal "DELETE_PROFILE" | {profile_id,version,state:"DELETION_PENDING",operation_id} | Owner CAS, privacy epoch increment and deletion job atomically. Bind handle release intent. Worker deletes fields and projections, then DELETED. |

DELETED read is unavailable except own deletion status in authorized operation read. Delete is independent of operational identity and membership. Changes publish no field content. Unpublish/delete/scope narrowing invalidate lookup, cache and queued projection writes. Readers check current privacy watermark; unavailable watermark denies affected read. DISABLED is a visibility-only UI alias for DELETION_PENDING; it is never persisted. Cleanup failures remain DELETION_PENDING and never reopen visibility. Selected cleanup deadline 24h, backup expiry rolling 30d ACCEPTED_UNDER_OWNER_DELEGATION; legal deployment review is a required launch input.

Example create input {"notice_version":1,"opt_in":true} returns PRIVATE v1. Publish expected_version 1 with fields ["display_name"] and context ["community-1"] returns PUBLISHED v2. Other context read gets NOT_FOUND. Unpublish v2 returns PRIVATE v3; replay old publish key cannot reactivate it (A-57).

## CR-16 child operations

| ID | Exact input | Exact data result | Exact semantics |
| --- | --- | --- | --- |
| CR-16.availability.v1 | candidate string 3…24 | {availability:"AVAILABLE" or "UNAVAILABLE",normalization_version:1} | Preliminary rate-limited query; never discloses reservation reason/owner/profile. Selected 5 claim requests/min per subject; availability 10 requests/min per session and 100/min per tenant. Registry outage gives TEMPORARILY_UNAVAILABLE. |
| CR-16.claim.v1 | candidate string 3…24; normalization_version literal 1 | {reservation_id,generation,version,normalized_handle} | Own profile optional, subject verified. Normalize then unique-key atomic insert or eligible-generation CAS; no owner supplied. Global authority primary region. |
| CR-16.release.v1 | none; selectors.reservation_id opaque | {reservation_id,generation,version,state:"COOLDOWN",eligible_at} | Own reservation expected version; sever public lookup and profile handle, increment privacy epoch and reserve cooldown atomically. |
| CR-16.reissueReview.v1 | decision APPROVE or REJECT; reason_code string <=64 | {reservation_id,version,review_state} | Restricted security reviewer with scoped capability, strong assurance and independent subject. Never owner self-review. |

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



## Privacy scope and restore integration

Privacy scope is discriminated TENANT {tenant_id} or GLOBAL_OWNER {owner_subject_id}; target_subject_ref is a separate protected selector for tenant subject deletion, validated against the TENANT scope; global-owner work has no fabricated tenant selector. Tenant purge touches only selected tenant-owned records and local aliases; it does not delete global Profile/Handle. Global Profile delete touches owner profile/public projections and related handle generation, preserving independent operational membership. Unique receipt keys include scope kind and all typed key fields. Consumers reject wrong scope, stale revision or store generation. S3 owns exact sealed-manifest and restore-barrier DTO/storage mapping; normative requirement is that a restored store remains unreadable for affected data until current deletion/revocation/visibility watermarks and all required sealed-consumer barriers are applied. No stale ACK satisfies a new store generation. Missing consumer prevents completion. This authority rule must be mapped into v2 §09/10 before integration closure.

Status of this local authored slice is READY_FOR_INTEGRATION_REVIEW. Entity/DDL/command schema changes are assigned to S3; links marked S3_INTEGRATION_PENDING in CAPABILITY_MATRIX are explicit delivery dependencies, not final published schema references. Remaining real values are deployment inputs (RP origin, external IdP configuration, named reviewers and legal applicability), while the selected design contract is concrete.


### Bootstrap control scope and wire identity

Internal bootstrap receipt producers use installation control context admission_id and trust-anchor revision. This is an internal authority context, not an additional public ScopeSelector variant; public commands use S3 GLOBAL_OWNER{}. It authorizes only named bootstrap protocol operations and never general tenant reads or writes. Service principal is installation-authenticated admission service with bootstrap.permit.issue capability; reviewer principal is externally authenticated deployment-authority identity. These trusted identities are configured as installation inputs, checked against local installation trust root and durable review receipts. A nominated user cannot submit a client actor kind to become either identity.

No new public factor-enrollment root route is introduced. Existing CR-14.assurance.factor.enrollment.begin.v1 accepts the typed admission union; existing CR-14.assurance.factor.enroll.v1 completes it. Bootstrap control scope supplies verified admission context to those existing routes. Permit is still bound to nominated subject, original audience, target tenant and challenge; it cannot be consumed in another installation or tenant. Additional-factor enrollment uses normal authenticated subject scope and fresh existing-factor proof.

Proof local binding uses the S3 exact field mutation_receipt_id, referencing authoritative MutationReceipt with immutable intent, target and result. External binding uses operation_id, whose authoritative Operation links to the accepted mutation receipt. operation_id is absent for LOCAL_MUTATION. Existing 119 matrix operation IDs are retained without deletion or renaming; three auth protocol additions yield 122 rows in the Stream 4 subset. All other additions are input/state corrections to existing factor/recovery routes. S3 schema/catalog integration must preserve these names and discriminants.


Handle wire input field is candidate (string length3…24); the normalized output is normalized_handle. ASCII normalization [a-z][a-z0-9_]{2,23} uses version1. Exactly five claim attempts per subject per UTC rolling minute are admitted; excess returns RATE_LIMITED without registry mutation. Availability is separately bounded and never promises claim success.


## Canonical S3 interface reconciliation a1213d1

Public wire manifest is 2, header X-Contract-Manifest:2, POST /v2/contracts/{child ID}. Semantic .v1 child IDs remain unchanged. AuthorityScope GLOBAL_OWNER contains owner_subject_id from session; public GLOBAL_OWNER selector has no owner field. TENANT scope and resource selectors remain server-authorized.

Exactly three new auth public operations are added to the baseline119:
- CR-02.bootstrap.session.establish.v1 input provider_assertion_receipt_id/audience; trusted adapter verifies configured assertion and returns restricted GLOBAL_OWNER session. No tenant or BYOB authority is granted.
- CR-14.bootstrap.admit.v1 input staged project selector, signed nomination receipt and independent control_review receipt. Verify two distinct trusted reviewer subjects, issuer key/version, exact nominated subject/audience/project, digest, nonce, expiry and revoke. Atomically issue one ISSUED bootstrap permit and receipt. Permit allows only FIRST_FACTOR enrollment.
- CR-14.assurance.recovery.authorization.read.v1 returns own authorization state/version/expiry after authorized recovery approval; it does not expose another subject or enable arbitrary actions.

Nomination receive and control review are INTERNAL deployment-authority receipt procedures, not new public endpoints. Existing project activation consumes fresh proof after first factor verification and independent control admission. There are no public bootstrap.request/review/permit.issue/activate endpoints. Enrollment begin admission is exactly FIRST_FACTOR{bootstrap_permit_id}, ADDITIONAL{proof selector}, RECOVERY{recovery_authorization_id}. Persisted FactorEnrollment starts ISSUED and completion writes VERIFIED. Recovery authorization has its own durable one-use record and is distinct from bootstrap permit.

Proof binding is exactly LOCAL_MUTATION{mutation_receipt_id} XOR EXTERNAL_OPERATION{operation_id}; Operation stores its receipt correlation. Stream4 matrix122 is an explicit subset retaining baseline119 plus three auth additions. Five nonauth S3 additions (initial_spaces publish/read and migration read/cancel/finish) remain assigned to S3 canonical127 integration. This subset does not claim full127 closure.


## Current schema authority and cross-review a59c7f98

The127-operation CAPABILITY_MATRIX now maps exactly to S3 a59c7f980ec550147647bdef509dbd779c8259a9 request/result/error refs and request/input field names. Earlier122 subset/count and interim request tables are integration provenance only; exact wire fields are this current matrix and linked schemas. Bootstrap input is bootstrap_audience, not generic audience. Persisted GLOBAL_OWNER scope maps to global_owner_id in storage and owner_subject_id in AuthorityScope, both same protected authenticated subject resolved by Identity; public GLOBAL_OWNER selector carries neither.

Current persisted admission evidence maps to bootstrap_permit (nomination_id, reviewer_id, signed nomination/control digests, trust_anchor_version), not an additional independently mandated BootstrapAdmission table. Independent reviewers are verified receipt producers; two different nominated/reviewer subjects are required by the S3 contract. Recovery requires two distinct independent reviewers. Earlier table describing two independent bootstrap reviewers is superseded by nomination subject plus independent control reviewer, with allowlisted issuer and phishing-resistant reviewer trust. This reconciles the selected S3 interface without relaxing recovery dual evidence. Enrollment is factor_enrollment PENDING/VERIFIED/EXPIRED/REVOKED. Its permit_id/recovery_authorization_id/authorizing_proof_id form the admission XOR. Recovery authorization is distinct durable recovery_authorization. Scope-specific permits cannot authorize tenant reads.

Typed proof binding matches step_up_proof.binding_kind and XOR nullable mutation_receipt_id/operation_id. No extra external receipt property is introduced. Security review findings are recorded in evidence/stream-4/S3_AUTH_STORAGE_REVIEW.md; current127 field/schema parity does not close those semantic findings.


Current S3 recheck07595d0ec7151a2a3a88334879e193da2c9c6ed4 selects FactorEnrollment PENDING→VERIFIED/EXPIRED/REVOKED. Earlier enrollment ISSUED language is superseded by this exact mapping; permits and Challenge remain ISSUED. Restricted bootstrap nomination→STAGED create is now specified in storage. Owner-activation transaction and terminal proof write-port enforcement remain review findings in S3_AUTH_STORAGE_REVIEW.md, so this file does not claim end-to-end auth closure.
