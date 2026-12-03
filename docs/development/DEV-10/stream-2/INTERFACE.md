# S2 implemented audience / subject boundary

READY_FOR_CHIEF_INTEGRATION; actual component source, not independent/global qualification. Personally implemented in sole-owned identity/audience.rs. Base Chief22090ddc/H9; V2 compatibility decisions reviewed. Exact current tested source `7b66441fe2c8a8c47428b4937034908c4b823bad`, tree `d226491aaa54c424645af68d2c1f2ffe3ae00aac`. Complete consumed owner/Chief Git pins and hashes: evidence/CONSUMED_INPUTS.json. No peer source editing/stubs, extra agents or deployment.

## Actual shared Rust types

Public types under `genezis_runtime::identity::audience`: ConfiguredAudience, ServerVerifiedSubject, BoundBootstrapSubject, TrustedSessionIngress, AudienceError. Proof/ingress fields private; no public new/from_ids/bool/serde/open verifier trait or Clone permit. ConfiguredAudience Clone/Eq is immutable metadata only. All Debug redacted; error Display is fixed IDENTITY_SOURCE_DENIED, enum categories contain no caller/driver strings.

ConfiguredAudience:
- public as_str()->&str, exact UTF8 metadata;
- crate origin(),application_binding()->Option<(&str,&PositiveInteger)>,is_bootstrap(),provenance();
- ordinary max2048 Unicode scalars vs bootstrap max128, no normalization;
- separate application binding+epoch and independent bootstrap policy+hash lineage, no OP conversion.

ServerVerifiedSubject (EARLY provider evidence, not internal UID/Session/capability):
- crate audience(),provider(),provider_subject(),context_id(),verified_at()/expires_at()->DateTime<Utc>,provenance();
- ensure_current(server_utc)->Result<(),AudienceError> checks issuer validity/scope, current policy/readiness/revoke/auth-generation/issuer-revision/application binding epoch and proof time;
- ensure_ingress(&TrustedSessionIngress,server_utc) additionally binds exact audience/context/private source identity;
- S1 application planner may resolve exact current tuple. Early bootstrap may reserve only; it cannot establish identity/Session.

BoundBootstrapSubject (separate LATE candidate/nomination/final receipt gate):
- crate subject()->&ServerVerifiedSubject,reserved_identity_id(),admission_id(),nomination_id(),prospective_project_id(),identity_epoch()->&PositiveInteger,final_receipt_digest()->[u8;32],reviewer_id(),reviewer_identity_ref();
- ensure_current(server_utc) rechecks source, bootstrap purpose, exact retained reservation and current assigned-reviewer scope;
- fixture mode CREATE_RESERVED/epoch1 only; no production EXACT_REUSE/EXPLICIT_LINK producer claimed. S1/S4 must recheck frozen admitted epoch, exact tuple and one-use consumption in SAME actual UOW. No prior committed identity requirement or durable-success claim from this proof.

TrustedSessionIngress:
- crate audience(),context_id(),provenance(),ensure_current(server_utc);
- actual current-source and issued/expiry fence, no public Origin/CSRF/current=true constructor.

SourceProvenance::IsolatedNonProduction is crate-only, carries no conversion to production. The only ordinary public production-source entry require_production_subject_source()->Result<Infallible,AudienceError> always denies SourceUnavailable. Missing installed Telegram provider/private ingress/current registry remains missing.

AudienceError: SourceUnavailable,InvalidEvidence,AudienceMismatch,IssuerMismatch,NonceMismatch,Expired,Revoked,IdentityConflict,ContextMismatch,CurrentStateUnavailable,UnsupportedRealm,PurposeMismatch,GenerationMismatch,EntropyUnavailable. Owners map through exact safe canonical errors; internal distinctions need not be public diagnostics.

## Concrete isolated producer for S4/S5

Only `all(feature="dev07-isolated-harness",debug_assertions,target_os="linux")` exposes `audience::isolated`:

```text
FixtureProfile::{ApplicationTenantA,IndependentBootstrapA}
FixtureAuthority::new(FixtureProfile)->Result<Self,AudienceError>
verify_case(FixtureProbe)->Result<ServerVerifiedSubject,AudienceError>
ingress()->Result<TrustedSessionIngress,AudienceError>
reserve_bootstrap(ServerVerifiedSubject)->Result<FixtureReservation,AudienceError>
bind_bootstrap(FixtureReservation)->Result<BoundBootstrapSubject,AudienceError>
bind_bootstrap_case(FixtureReservation,FixtureProbe)->Result<BoundBootstrapSubject,AudienceError>
transition(FixtureChange)->Result<(),AudienceError>
```

FixtureProbe variants: Valid,TamperedSignature,WrongAudience,WrongIssuer,WrongNonce,WrongContext,Expired,FutureIssued,WrongPurpose,WrongGeneration,WrongPolicy,ZeroSubject,FractionalSubject,OversizedSubject,OidcSubInsteadOfProfileId,OpRealm,MissingProducer,WrongCandidateSignature,WrongNominationSignature,WrongNominationIssuer,WrongReviewer,WrongFinalSignature,WrongReservedIdentity,WrongNominationDigest. Late-only probes passed to early verifier deny PurposeMismatch.

FixtureChange variants: Revoke,MakeNotReady,AdvanceAuthGeneration,ChangeIssuerRevision,AdvanceBindingEpoch,ExpireIssuer,RemoveIssuerScope,RemoveReviewerScope,ChangePolicy. Denial-only transitions, no regrant/allowed bool. Binding epoch applies only to application; reviewer removal applies only to bootstrap. No fake bot epoch on bootstrap.

This is a REAL concrete Ed25519 signer AND strict verifier over bounded canonical closed receipts with four distinct DEV10_ISOLATED_* purpose domains/keys. These are NOT Telegram RS256 or actual D2 production receipts. Fixture claims cannot become production evidence. No public arbitrary assertion/UID/key/endpoint/claims input. Actual nonce/context/IDs use getrandom, provider tuple is authenticated by fixture signature then semantic/current checks, not seeded verified=true. Source state private/shared; old proof cannot freeze current revocation.

Two phases: early signed provider proof -> actual CSPRNG private nonproduction admission reservation (stable IDs for replay, no established identity row) -> signed candidate/nomination/final chain with exact parent digests/reserved identity/context. Assigned distinct reviewer is an actual finite fixture registry assignment, NOT completed independent control review/MFA or owner grant. Current reviewer removal denies late proof while early provider verification remains possible. Final receipt/time do not renew on replay. Store must perform actual once-only consume/identity/provider/Session/audit/receipt together; the fixture source alone is not that SQL transaction.

Fixture ingress is sealed in-process NONPRODUCTION adapter provenance, not a deployed HTTP Origin/CSRF gateway or production fact. S3/S4 must retain provenance and require actual locked/current sources. Readiness/data DTOs and source metadata alone do not authorize. Production BYOB/OP/bootstrap provider implementations remain unavailable; no live Telegram/JWKS/MFA/owner activation service is implemented.

## D10-INT-02 precision correction

Fixture timestamp is chosen from actual server SystemTime at microsecond-representable precision BEFORE signing. Signed expiry=issued+300s exactly; stamp uses six fractional digits. Verifier rejects validly signed submicrosecond issued/expiry, rather than rounding a proof after verification. Currentness/expiry checks keep full DateTime precision: expiry−1ns allowed, equality denied. S4 must preserve verified_at exactly. Production timestamp contracts/TTL unchanged; real PG roundtrip remains S4/S5 qualification.

## Actual addressed checks

At source above: locked/offline default cargo check exit0; qualification-cfg feature tests12/12 exit0 (242 filtered out), actual name Counter verified. New precision test checks no next-second rounding, fixed300s TTL, exact representation and signed unrepresentable negatives. Final external full-source library control compiles/runs, four forbidden API probes fail at expected E0599/E0277/E0616. Previous cfg guards at ba87d4f8 prove isolated export absent without feature/debug assertions; guard unchanged, not a workspace release/cross-platform build claim. Full source/direct checks use actual dependencies, never peer stubs/extracted blocks. Raw warnings remain.

Earlier failed pure-01 compile retained: unavailable chrono clock feature and own undefined now; corrected with existing std SystemTime only, no Cargo feature change. Minimal cached default check repeated solely to recover a transient missing tool-session exit; no product/PG test body repeated for reporting. All records/raw exits/source/tree/dependency hashes retained. Full CI/native/PG/live-provider/inherited-suite replay/independent audit NOT_RUN. Main/frozen D2/DEV09 preserved. achieved_level=NONE; production_ready=false.
