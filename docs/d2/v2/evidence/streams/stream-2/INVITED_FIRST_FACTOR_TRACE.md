# X-AUTH-INVITED-01 · zero-factor invited privileged actor

Source checked S3 07595d0ec7151a2a3a88334879e193da2c9c6ed4; decision CE-R1-AUTH-01 at88be6df. Scope accepted Admin/Moderator and recipient ownership-transfer paths. This is an A01 analogue, not a new product feature.

## Existing-contract counterexample

CR-12.capability.accept.v1 accepts input invitation_id with SESSION, atomically INVITED→ACCEPTED and creates an ACTIVE grant. CR-14.bootstrap.admit.v1 accepts only project_id/nomination_receipt_id/control_review_receipt_id; its guard requires restricted bootstrap actor and STAGED project. CR-14.assurance.factor.enrollment.begin.v1 FIRST_FACTOR accepts bootstrap_permit_id; ADDITIONAL requires existing proof; RECOVERY requires lost-factor recovery authorization. No existing declared producer issues an invited-first-factor permit for an ACTIVE tenant. Therefore accepting a grant does not make a first factor reachable. A transfer recipient requiring fresh proof has the same dead end before accept. Creating a dummy STAGED project or treating never-enrolled as lost-all recovery is invalid.

Exact schema references:
- schemas/CR-12.capability.accept.v1.schema.json#/$defs/request/properties/input
- schemas/CR-14.bootstrap.admit.v1.schema.json#/$defs/request/properties/input
- schemas/CR-14.assurance.factor.enrollment.begin.v1.schema.json#/$defs/request/properties/input/properties/admission

## Required safe interface delta S3/S4

Extend the canonical admission producer with a discriminated INVITED_PRIVILEGED first-factor route, or allocate a named producer with equivalent exact contract. No caller text alone grants this route. Required inputs are addressed invitation/transfer-intent selector, expected invitation/intent version, and independent approval selector. Subject/audience/tenant/issuer authority are derived by server. New permit purpose is INVITED_FIRST_FACTOR with target tenant, exact subject/audience, invitation/transfer generation and approved role/intent, trust/issuer epoch, issued/expires (<=300s and earliest source expiry), state ISSUED/CONSUMED/EXPIRED/REVOKED, version. It grants only enrollment and own status reads.

Guard: active tenant; current independently approved addressed invitation or transfer nomination; verified issuer has current strong assurance and delegation/transfer authority; issuer/independent reviewer differ from target subject; no first active local factor; fresh verified target session/audience; invitation not expired/revoked/consumed incompatibly. Reviewer authority derives from current registry, not client-selected identity. Permit is not a tenant capability and does not activate the proposed grant/transfer.

Writer/transaction requirement: admission coordinator reads invitation/transfer version + issuer and approval epochs, writes permit + redacted audit + immutable mutation receipt atomically. FIRST_FACTOR enrollment consumes exact own permit with invitation/issuer epoch recheck and atomically creates PENDING enrollment/challenge. Revoking source invitation invalidates unconsumed permit and pending enrollment; verified credential completion rechecks source admission before factor issuance. If an independent permitted credential already exists, use normal ADDITIONAL with existing proof, never this branch.

## Concrete positive trace

Synthetic tenant t_active is ACTIVE. Subject u_invited has verified bot audience bot_A and no factor. Issuer u_owner has current owner capability and strong factor. Invitation inv_admin version3 is addressed to u_invited, scope resource r_A, approved independently as appr_7 version2, issuer_epoch8.

1. TEAM opens inv_admin after own verified login; shows proposed role and “Set up strong verification”. It does not expose protected admin configuration.
2. Admission request selects inv_admin@3/appr_7@2. Server derives target and active tenant, checks current issuer_epoch8 and independent reviewer, returns permit p_inv@1 ISSUED exp<=issued+300s.
3. factor.enrollment.begin selects FIRST_FACTOR p_inv. Atomic permit CONSUMED + enrollment e_inv@1 PENDING + challenge c_inv. Same-key replay returns same permitted IDs; another-key race cannot create second enrollment.
4. Typed ceremony begin supplies bounded public WebAuthn options. Authenticator response is posted through declared adapter endpoint; validated receipt is issued only after RP/origin/challenge/signature/UV/subject/session/audience verification.
5. factor.enroll consumes receipt and e_inv@1, commits e_inv@2 VERIFIED and factor f_inv ACTIVE. Restart reads authoritative e_inv/f_inv; no fabricated proof is created.
6. Subject establishes fresh proof for exact Admin acceptance/action, with independent approval as required. CR-12 acceptance activates approved grant only after applicable checks; already SESSION-accepted invitation must remain privilege-pending or gate every sensitive action until the factor/proof predicates hold.
7. Admin publishes permitted config under exact scope/version and LOCAL_MUTATION proof binding. Transfer recipient instead establishes proof bound to addressed transfer intent; accept checks original owner approval, issuer/source versions and recipient identity before ownership change. Enrollment alone never executes transfer.
8. Result read separates local mutation receipt, granted role/ownership, and any actual external Operation. Possible prior external send remains UNKNOWN, with no automatic resend after a new proof.

## Negative and concurrency vectors

| Vector | Expected result |
|---|---|
| Invitation revoked after preview, before admit | Deny; no permit or tenant privilege |
| Revoked after permit, before enrollment/complete | Invalidate permit/pending enrollment; no new ACTIVE factor from this admission |
| Wrong bot audience or session subject | INVALID_CONTEXT/neutral hidden-scope rejection; no cross-tenant data |
| Issuer epoch changes or grant/delegation revoked | Deny at admit and consume/complete; stale approval cannot authorize |
| Target self-review or issuer authority supplied by client | Deny independent authority guard |
| Expired permit or approval | Deny first enrollment; own status offers refresh from current valid invitation |
| Two concurrent enrollment requests | One consumed permit and one enrollment; visible same semantic replay only |
| Transfer recipient with no factor calls accept directly | STEP_UP_REQUIRED; no ownership mutation; reachable admitted enrollment route shown |
| Moderator without sensitive grant completes enrollment | Factor exists but capability remains absent; protected action FORBIDDEN |
| Recovery selected by never-enrolled actor | RECOVERY_NOT_ELIGIBLE; route to addressed-invitation admission |
| Source revoked after completed factor | Credential ownership handled by security policy; no revoked invitation restores role/transfer, proof/capability checks still deny |

Current status SUBSTANTIVE_GAP_S3_S4. Required change is exact producer/schema/guard/writer/receipt and state transitions, followed by fixture verification. All127 existing UX rows remain; no unimplemented wire operation is invented as canonical. Runtime NOT_RUN.
