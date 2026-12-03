# S2 actual Rust interface checkpoint 1

Source audience.rs, base Chief22090ddc. Actual private fields/types/getters now published; no positive producer/compilation PASS claimed. Sole editor S2 personally, no agents/delegation. Peers consume exact Git blobs, not substitute proofs. Chief owns module wiring. Runtime/crypto/PG/CI checks NOT_RUN at this early checkpoint; implementation continues.

- Public types ConfiguredAudience,ServerVerifiedSubject (early),BoundBootstrapSubject (late),TrustedSessionIngress; no public constructors/serde/Clone permits. ConfiguredAudience Clone is immutable metadata only and does not mint evidence.
- ConfiguredAudience::as_str public metadata; crate getters origin(),application_binding()->Option<(&str,&PositiveInteger)>,is_bootstrap(),provenance(). Separate private application(binding ID+epoch) vs independent(policy version+hash) lineage. No OP conversion.
- ServerVerifiedSubject crate getters audience()->&ConfiguredAudience,provider()->&str,provider_subject()->&str,verified_at()/expires_at()->DateTime<Utc>,context_id()->&str,ensure_current(DateTime<Utc>),provenance(). No internal UID on early proof. S1 may plan application binding using exact tuple and current source; early bootstrap proof must not create established identity/Session.
- BoundBootstrapSubject crate getters subject()->&ServerVerifiedSubject,reserved_identity_id()/admission_id()/nomination_id()/prospective_project_id()->&str,ensure_current(DateTime<Utc>). Late proof is separate noncloneable type; only actual future validated receipt producer may construct it.
- TrustedSessionIngress crate getters audience()/context_id()/ensure_current(DateTime<Utc>)/provenance(); no raw Origin+bool constructor. Current source check includes generation/current issuer revision/revoke/readiness, equality expiry denies.
- SourceProvenance::IsolatedNonProduction is crate-only and does NOT implement a production conversion. Production require_production_subject_source()->Result<Infallible,AudienceError> always SourceUnavailable. No installed Telegram producer/private ingress/current trust is manufactured.
- AudienceError finite typed categories SourceUnavailable,InvalidEvidence,AudienceMismatch,IssuerMismatch,NonceMismatch,Expired,Revoked,IdentityConflict,ContextMismatch,CurrentStateUnavailable,UnsupportedRealm,PurposeMismatch,GenerationMismatch,EntropyUnavailable; fixed Display, proof Debug redacted.

Next: concrete feature/debug/Linux signed fixture producer, actual Ed25519 verification under fixture-specific domains, current issuer/key/context/nonce/audience/expiry binding, separate early-reservation vs signed candidate/nomination/final late gate. It is not Telegram RS256 and never production provenance. Fixture reservation will allocate actual CSPRNG internal ID in private nonproduction admission before final chain, without inserting established identity/Session. S4 positive store must enforce nonproduction same-UOW provenance; no fixture-to-production adaptation. Names for actual fixture facade follow promptly; do not treat this declaration-only checkpoint as completed runtime authority or fake PASS.

## Actual signed fixture checkpoint 2 (checks NOT_RUN)

Under existing feature/debug/Linux only, audience::isolated now defines:
FixtureProfile::{ApplicationTenantA,IndependentBootstrapA}; FixtureAuthority::new(profile)->Result<Self,AudienceError>;
verify_case(FixtureProbe)->Result<ServerVerifiedSubject,AudienceError>;
ingress()->Result<TrustedSessionIngress,AudienceError>;
reserve_bootstrap(ServerVerifiedSubject)->Result<FixtureReservation,AudienceError>;
bind_bootstrap(FixtureReservation)->Result<BoundBootstrapSubject,AudienceError>;
bind_bootstrap_case(FixtureReservation,FixtureProbe) for finite negative cases;
transition(FixtureChange::{Revoke,MakeNotReady,AdvanceAuthGeneration,ChangeIssuerRevision,ExpireIssuer,RemoveIssuerScope,ChangePolicy}).

Concrete purpose-separated Ed25519 signing AND strict verification now exist, with bounded canonical closed typed receipt bodies, exact fixture issuer/key/purpose/profile audience/origin/context/nonce/current generation/expiry/policy checks. These domains start DEV10_ISOLATED_* and are NOT Telegram RS256 or production D2 receipt domains. Keys exist ONLY inside this isolated cfg; no actual installed provider assertion or production ingress is claimed. Current source is shared privately; proof creation is not trusted=true. Tampered signatures/claim mismatches are verified, not returned from a boolean fixture verdict.

Early reserve allocates actual CSPRNG IDs once in private per-context fixture reservation (repeated early proof uses SAME reservation), with no established identity/Session write. Late gate signs/verifies candidate+nomination+final and exact parent digest/context/subject/admission/reserved identity chain; no earlier proof can substitute the BoundBootstrapSubject type. Fixture late mode is CREATE_RESERVED/epoch1 only, not an implemented production EXACT_REUSE/link producer. Bound getter identity_epoch()->&PositiveInteger and final_receipt_digest()->[u8;32] added. S1/S4 must freeze/recheck this admitted epoch and exact tuple and consume actual rows once in SAME UOW; proof alone is not a durable consume result.

ServerVerifiedSubject::ensure_ingress(&TrustedSessionIngress,DateTime<Utc>) checks exact audience/context/private current-source identity plus both currentness gates. ConfiguredAudience holds exact UTF8 string (ordinary max2048 scalars; bootstrap max128), avoiding a new ordinary128-character cap. No normalization. Actual getters previously published remain unchanged. Positive fixture ingress is a sealed NONPRODUCTION in-process adapter, not proof of an HTTP/Origin/CSRF middleware deployment; production entry remains unavailable. S3/S4 must preserve provenance and never promote it.

## Current-source checks and component test source

CurrentBinding now checks supplied server UTC for issuer expiry; S1/S3/S4 must pass actual DbUtc, not client time. Proof expiry equality and before-issued clock deny. Late ensure_current also checks actual retained reservation IDs. Eleven qualification-cfg tests now exercise real signature/key/domain, closed parser, exact subject/audience limits, issuer/currentness, two-phase stable reservation/late-chain tamper and unavailable production. Tests do not claim a live provider, HTTP gateway or PG integration. They are gated dev10_real_qualification and existing isolated cfg so old ordinary inventory is preserved. Complete audience.rs can be checked directly with exact locked cached dependency artifacts while peer modules are still being composed; no peer stubs or extracted snippets.

## First actual compile failure retained

Complete owned file direct rustc against actual locked cached artifacts failed (pure-01, build exit1): chrono deliberately has std but no clock feature, so Utc::now was unavailable; own reservation-check edit also left undefined now. Corrected only own source: fixture clock uses existing std::time::SystemTime conversion, no dependency feature change, while production/current checks still receive actual DB UTC through S4. No tests ran in failed attempt. New source requires rerun; no fake peer stubs/build PASS.

## Pure check passed; additional actual epoch/issuer tests

Complete audience.rs at29d5fa89 directly compiled and11/11 tests PASS using exact cached artifacts (pure-02 records hashes/commands/exits). Not a locked Cargo/PG/live-provider qualification. Additive FixtureChange::AdvanceBindingEpoch now invalidates application proofs/ingress; independent bootstrap refuses that change instead of fabricating bot epoch. Current issuer not-before/expiry and ingress issued/expiry checked at server time. WrongNominationIssuer negative verifies an actual signed local receipt cannot substitute InstallationIssuer. Same-context reservation and late current checks share the private source lock; no unlocked stale-row replacement. Next source rerun required after these additions.

## Component result checkpoint 3

Complete actual source ba87d4f8:11/11 addressed tests PASS (pure-03) with exact source/tree/compiler/dependency artifact hashes and raw exits. Additional external positive consumer compiled/ran, plus four negative compilation probes PASS at their expected forbidden boundary: no from_ids (E0599), no Clone permit (E0599), no Deserialize proof (E0277), private ingress field (E0616). Actual source compiled as a library first; failures are not missing imports/peer stubs. Records/raw logs under evidence/compile-boundary-01. This does NOT qualify locked Cargo/PG/live provider or full CI.

Chief158a6ac7 V2 compatibility decisions reviewed: S2 API is compatible; privacy/key preflight/store uniqueness remain owner S3/S4 concerns. S2 does not edit their files. Latest actual fixture source can be consumed byteexact from this branch; S2 is proceeding to actual composed/default check once source is pinned. Global last Chief3%, all component credits0; no credit self-awarded.

## Isolated export cfg checks

At unchanged ba87d4f8 source, complete source libraries built successfully with feature absent and with debug assertions disabled. External import of isolated::FixtureAuthority failed specifically at configured-out export (E0432) in both. Raw source/arguments/exits/hashes under evidence/cfg-guards-01. This is not the workspace-wide release-feature rejection test or cross-platform build.

## First actual locked composition

Consumed Chief158a6ac7 and exact owner S4 store8213ecfd (OpaqueId compatibility/preflight) unchanged. Default cargo check --locked --offline PASS at887b3c01/tree in composed-01 record; no peer source edit/stub. Integration is check-only, not frozen qualified source. Current newer S2 fixture source adds exact assigned reviewer ID/identity-ref/registry-version to signed nomination/final and late current scope, with self-assignment/wrong issuer/current removal negatives. This follows D2 assigned reviewer semantics only: no completed independent review, MFA or owner grant is created. Early provider verification is still possible without the downstream reviewer assignment. Late BoundBootstrapSubject reviewer_id()/reviewer_identity_ref() are crate-only read accessors. Final source requires its own feature check/tests.

## D10-INT02 addressed — canonical precision BEFORE signing

Chief24cffced finding confirmed: PG timestamptz microseconds cannot roundtrip arbitrary nanosecond verified_at. FixtureAuthority now chooses real SystemTime UTC truncated to exactly representable microseconds BEFORE issuing/signing its receipt; signed expiry remains issued+300s exactly. Fixture stamp uses six fractional digits. Verifier explicitly refuses submicrosecond issued/expiry values even with valid fixture signature. Precise current/expiry checks still use full server DateTime (expiry−1ns allowed,equality denied). S4 must preserve the verified timestamp exactly; no post-verification proof rounding is authorized. Production source/TTL/contracts unchanged. New addressed test covers exact PG-compatible timestamp, no next-second rounding, fixed300s TTL, exact encode/decode and signed submicrosecond negatives; new source checks follow.

Executed composition refs pushed for Chief readback: dev/dev-10-s2-check-default-01 at887b3c01 and dev/dev-10-s2-check-feature-01 at22daaae4. Feature composition at22daaae4 passed11/11 own tests (242 filtered out); default earlier887b3c01 passed locked/offline check. These prior subjects remain distinct from the precision fix; no applicability assumed without new test.
