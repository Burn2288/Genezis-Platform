# S1 implementation checkpoint / exact integration dependency

DEV10 [░░░░░░░░░░░░░░░░░░░░] 3% (Chief exact foundation),delta0pp. Component credits last Chief: S1/S2/S3/S4/S5 all0%; no credit self-awarded. S1 BLOCKED on actual peer compilation for final component qualification; not engineering COMPLETE/PASS. All work personal, no agents/delegation.

## Exact source

S1 source `07776540438e8226e0b8af258c7719814c21e970`, tree `ad9d2f92dbc7f8b37b3a3f2e177d3ef7edcc8c43`, branch dev/dev-10-stream-1. Base Chief22090ddc578aeaa352983425104dd596c881d1bd preserves full H9. Only owned principal.rs and stream-1 docs/evidence changed. Later delivery adds this report only. FrozenD2 tree edc8f929ceea476e7a3a269e6417b69d10247f5f, main and old DEV08/09 files/refs preserved.

Actual code includes opaque UID metadata and server-only getrandom32-byte allocation, unbounded positive identity epoch with explicit physical PG range, canonical identity/provider states, exact TELEGRAM provider tuple/audience/subject bounds, read-only record projections, actual S4 current-source/UOW-bound snapshots, CreateReserved/ReuseExact plans, separate application versus final bootstrap proof gates, frozen final admission epoch/digest and same-open-UOW ResolvedSubject after real writer application. Full signatures/getters and historical changes are in INTERFACE.md. No public profile/directory, implicit merge/ExplicitLink, repoint, revoked-as-absent, client UID or OP conversion. Data DTOs cannot mint proof/commit authority.

Consumes actual peer source surfaces: S2 70ec0ece5d8fd3f24f37453470c94e049f66047b, S4 cf3eab791d2018c077d5b571a09b5f5047d1a8db (CurrentSources/UowBinding/DbUtc), S3 interface reviewed5940277e172ab593a195ca0eccc0ce9345364766. Later S4 6f71c2fa adds isolated module/schema but retains the reported OpaqueId decoder error. No peer file edited, extracted mock or local substitute proof.

## Actual checks and honest limits

- Pure full principal.rs source bd435f119a1be9a5a79e20671947224c68c43c10/tree731a8a07e2e820e78de2b67d2c6e7203888c82d4 compiled directly with actual cached dependency artifacts, eight tests exit0. Raw commands/exits/rlib hashes/input hashes in evidence/pure-01. This is historical pure component evidence, not qualification of final peer-bound wrappers.
- Actual peer composition `9a0533906ec6eb3d03f0a111deddf2375cb7995c`, tree `d074b2cddb2e37fd740ba796f92c76e36665d728`, published ref dev/dev-10-s1-check-01: feature cargo check exit101. Initial missing isolated export and S3 PositiveInteger serde problems retained byte-exact in evidence/composed-01. Owner updates subsequently address these; failure history unchanged.
- Updated composition `4c93736fc982fadb9ae7a79bd8d2d8af96c717b5`, tree `3cbd44068e55be7c48038dec46bfcd64e47f3f99`, published ref dev/dev-10-s1-check-02: actual default targeted cargo test compilation exit101, no tests executed. S4 store.rs uses id.parse::<OpaqueId>(), but existing common type implements TryFrom<String>. Raw stderr/stdout/exit and consumed crate/config/vendor hashes in evidence/composed-02. No successful composed build claim.
- Final source edition2024 rustfmt/whitespace passes. Artifact SHA256 manifests verify retained logs. FullCI, native PG, final actual proof-plan tests and compiler-negative probes are NOT_RUN here. Final wrappers require new tests after peer compilation is possible; old pure result is not a read-only substitute.

## Exact requested owner action / continuation

S4: replace the owned decoder `id.parse::<OpaqueId>().map_err(|_| ())?` with `OpaqueId::try_from(id).map_err(|_| ())?`; publish exact owner SHA. Do not change existing common OpaqueId or let S1 edit store. This is a concrete source blocker, not a permission request. S1 can then consume exact fixed blob and run meaningful default/feature principal tests, followed by actual S2 finite proof/current-revoke/audience/bootstrap tests with real S4 witness. Native storage/atomic audit/replay/concurrency claims remain S4/S5 actual PG scope.

S4 application sequence: lock_identity_sources(actual proof) → S1 CurrentIdentitySnapshot::from_current_sources(actual proof,current sources,uow.binding()) → plan_application_binding → check plan.matches_uow before writes → apply exact identity/provider rows in same UOW → ResolvedSubject::from_applied_plan(plan,&writer binding,actual records) → S3 Session write in SAME UOW → current DB/proof recheck/required audit/idempotency → actual Session completion/commit/output fence. Bootstrap uses final BoundBootstrapSubject, from_bound_bootstrap_sources and plan_bootstrap_binding, freezes actual admitted UID/epoch/digest, consumes source once atomically; early proof cannot insert identity/session. Do not split committed identity and Session transactions.

S3 can consume ResolvedSubject::{identity_id,identity_epoch,identity_version,provider_binding,audience,provenance,source_context,expires_at,matches_uow,uow_binding}. Reference is provisional within live owner UOW, not a durable success, capability or replacement for current identity/session/privacy source. S2 finite final fixture currently CREATE_RESERVED/epoch1 only; production final/exact-reuse prerequisites stay unavailable. S1 does not implement live Telegram/first-owner/MFA/recovery/tenant authorization to fill the gap.

No fullCI/freeze/main merge/deploy/DEV11/audit2. achieved_level=NONE; production_ready=false. Source implementation delivered for integration, final engineering qualification remains PARTIAL/BLOCKED on precise peer source issue above.
