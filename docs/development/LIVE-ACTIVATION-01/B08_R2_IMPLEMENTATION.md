# B08-R2 consolidated implementation and ownership

Chief9 B08-R2=APPROVED_BOUNDED_PROVIDER_SOURCE_IMPLEMENTATION; full exact final disposition/provenance is in AUDITOR_OWNERSHIP_DISPOSITION_2026-12-10.md. This register is published before new R2 edits. It completes the missing BOOTSTRAP-TELEGRAM-V2 source, not a new authority engine or a new DEV. Existing B01-B09 work is retained. All execution uses ROOT and exactly the five existing Codex chats, personally, without subagents/new sessions.

## Accepted inputs and unproven intermediates

Main remains a08f7feccaec2b3c4488d136c32d33c7265d33d4. Wave0/1 complete. Integrated B08 native admission and commit-bound Tenant transition checkpoint8ca47163 is helper/source work, not functional PASS: provider/browser inputs are not yet installed. Stream2 NativeFirstOwnerTrust orchestration is in progress. Existing UI068e73c7 and pipeline baa3cf6f remain. Compile14cfa6e6 exit0 does not cover new R2 inputs. Wave2 remains open; Wave3 starts only after its published integrated source.

## Sole physical editors (all paths are repository-relative)

| Existing stream | Exact path | Normative purpose |
|---|---|---|
| Stream1 | crates/runtime/src/identity/mod.rs | declare/re-export the new crate-private source modules; no public authority constructor |
| Stream1 | crates/runtime/src/identity/bootstrap_service.rs | actual context/verify/nomination/bind/consume orchestration and current readiness/policy/privacy/auth-generation checks |
| Stream1 | crates/runtime/src/identity/audience.rs | existing B01 typed integration and child module declaration for bootstrap_source.rs |
| Stream1 | crates/runtime/src/identity/session.rs | genuine restricted Access root and native sealed Tenant transition, preserve current lifecycle |
| Stream1 | crates/runtime/src/identity/store.rs | existing primary UOW Session/identity/receipt joins, no parallel DB subsystem |
| Stream1 | crates/runtime/src/project_team/authority_bridge.rs | native current stage/activation/admission trust bridge |
| Stream1 | crates/runtime/src/project_team/project.rs | only necessary genuine activation-intent availability/current checks |
| Stream1 | crates/runtime/src/core_ops/browser_session.rs | actual private context and current-cookie handlers, FIRST_OWNER/management routing and commit delivery |
| Stream1 | crates/runtime/src/core_ops/http_server.rs | normative same-origin context endpoints, middleware context handle/CSRF, fixed server configuration only |
| Stream1 | crates/runtime/src/core_ops/mod.rs | source/service construction and release/readiness integration |
| Stream2 | crates/runtime/src/core_ops/management_ops.rs | native FactorState/StepUpState/reviewer/FIRST_OWNER orchestration |
| Stream2 | crates/runtime/src/mfa/step_up.rs | exact approved B09 genuine restricted projection/intent release boundary, provenance preserved |
| Stream3 | crates/runtime/src/identity/bootstrap_policy.rs | strict closed normative policy/registry loading, current version/digest/scope verification with existing SecretResolver |
| Stream3 | crates/runtime/src/identity/bootstrap_provider.rs | actual bounded OIDC RS256/JWKS/nonce verification and sealed verified candidate output, network outside SQL |
| Stream3 | docs/development/LIVE-ACTIVATION-01/bootstrap_policy.example.json | deployment reference template only, no real IDs/keys/credentials or ready authority |
| Stream3 | apps/mini-app/src/bridge/telegram.ts | existing owned UI transport, only necessary explicit genuine bootstrap/provider flow |
| Stream3 | apps/mini-app/src/state/sessionContext.tsx | existing owned current server context/cookie/session refresh behavior |
| Stream3 | apps/mini-app/src/screens/EntryGate.tsx | existing owned explicit user bootstrap entry; no client-manufactured authority |
| Stream4 | crates/runtime/src/identity/bootstrap_storage.rs | primary-UOW private contexts/admissions/reservations/receipts/replay/consume CAS and current schema gate |
| Stream4 | migrations/20261210_identity_bootstrap.sql | new signed-empty identity_private initialization only, never rewrite historical migrations/seed owners |
| Stream4 | docs/development/LIVE-ACTIVATION-01/run_live_activation_ci.py | existing owned runner, only required new-source/migration fixture integration |
| Stream4 | scripts/release/package_linux_x86_64.sh | existing owned packager, only necessary inclusion/checking of new migration payload |
| Stream4 | .github/workflows/release-build-linux-x86_64.yml | existing owned workflow, only necessary integration correction; release candidate not selected yet |
| Stream5 | crates/runtime/src/identity/bootstrap_receipts.rs | canonical signed candidate/nomination/final receipts, current issuer/reviewer scopes and verification |
| Stream5 | crates/runtime/src/identity/bootstrap_source.rs | child of audience.rs: genuine closed BoundBootstrapSubject production from verified/current same-UOW source; no public/serde authority constructor |
| Stream5 | docs/development/LIVE-ACTIVATION-01/stream-5/WAVE2_COMPATIBILITY.md | current source/conditions/interface result, not independent audit |
| Stream5 | docs/development/LIVE-ACTIVATION-01/stream-5/WAVE3_MATRIX.md | subsequent functional coverage; all unexecuted criteria remain NOT_RUN |

Stream2 retains its previously approved B05/B06 files for actual adapter fixes. Stream3/4 retain previously accepted component ownership; do not refactor working code without a concrete integration need. ROOT owns this plan, OWNERSHIP/API_SEAMS/CODEX_MIGRATION/recorded dispositions and final integration/handoff. A new unlisted path requires ROOT registration before edits within R2's permitted functional scope; protected inputs are not implicitly unlocked.

## Dependency and integration order

### Registered current primary-kernel integration, before edits

Stream1 additionally owns exactly crates/runtime/src/core_ops/authority_port.rs, restricted to a read-only bootstrap current-auth-generation/head accessor over its existing authoritative external store loader. No OP identity/session/grant/seed/mutation behavior is changed or opened. The source must use the current trusted external head for the actual deployment, never a body/config boolean, a primary-DB restored row, constant generation1 or an invented OP authority. Missing/invalid/unavailable current control remains denial. Existing authoritative recovery/readiness/privacy gates remain required independently; no new OP subsystem.

Current-source capability allocation: Stream1 bootstrap_service.rs produces a non-publicly constructible authenticated context/current runtime guard only after actual cookie/CSRF/Origin, current policy, existing external head/readiness/privacy and same-UOW checks. Stream4 produces the same-UOW current reservation/identity/receipt/consume SQL capability after real locks/joins/CAS. Stream5 combines those actual sealed peer inputs with verified current provider/receipt/policy lineage into the closed audience source. Raw selectors, Locked<Row> metadata or caller-provided ready flags alone are not these capabilities. Publish exact import paths/accessors before peer consumption. These are parts of the existing R2 source chain, not a new audit.

Avoid a consume/Session cycle: source creation uses the actual locked BOUND lineage plus authenticated runtime guard and a move-only pending consume capability bound to the existing UOW completion obligation. The actual source CAS/SessionConsume references are written with the real Session/receipt in the same transaction before commit, fulfilling that obligation; dropping the capability must not permit an unconsumed source Session to commit. Do not require a previously created Session/CONSUMED source merely to create the very first bound subject. For later requests distinguish source consumption/admission from Session authentication: a consumed lineage is the actual anchor, and short nomination expiry denies new project/enrollment authority without inventing a shorter hard Session lifetime.

Stream4 additionally owns exactly crates/runtime/src/postgres/unit_of_work.rs and crates/runtime/src/postgres/migration.rs. Purpose: a sealed audited bootstrap SourceCompletion accepted by the existing commit_bound machinery (no fake Session/MFA mutation for context begin/verify/bind), and applying only the new signed-empty identity_private migration through the existing authorized migration path/readiness gates. Existing completion obligations/poisoning/binding/atomicity and historical migration behavior/tests remain. Stream1 alone adds the corresponding IdentityUnitOfWork wrapper in its existing store.rs. This is a concrete necessary R2 runtime extension registered by ROOT under the final consolidated authorization, not a protected dependency/schema exception or a new PG engine. No other postgres file is assigned by this entry.

All five begin from the exact published register commit/tree supplied in their prompts. Preserve previous branches/worktrees/dirty deltas. One editor per path. Results and interface changes through GitHub. Module declarations belong to Stream1; other streams must not edit them or replace normal product compilation with a synthetic success harness.

1. Stream3 publishes the exact policy/current registry and sealed verified-provider output API; first check actual locked crypto/TLS/JSON components. Stream4 publishes exact current locked row/CAS/receipt storage API. Stream5 publishes exact receipt/typed source API. Publish initial concrete signatures as small GitHub checkpoints, not invented DTO contracts. ROOT relays them; continue independent owned implementation.
2. Policy/provider module owns actual verification, not eligibility inferred from getMe/WebApp/configured ID. BootstrapPolicy and provider claims should be crate-private, immutable validated/sealed inputs; raw requests or decoded JSON must not mint verified facts. Strict normative schemas and bytes/digests/current scopes are the contract.
3. Storage may expose locked metadata/current-UOW proofs after actual reads/CAS, not an authority constructor. Receipt verification and typed source construction recheck actual current policy/signatures/lineage against locked rows. Preserve primary UnitOfWork binding and lock order. No network under SQL locks; do not auto-create schema on startup.
4. bootstrap_receipts is a normal identity sibling. bootstrap_source is deliberately an audience child (declared by Stream1 using the exact owned path), allowing genuine closed constructors without widening private field visibility. All sensitive factory inputs must derive from verified provider/receipt/current storage proofs, not caller booleans. Any source seal is consumed/revalidated through actual primary storage/current policy.
5. Stream1 implements full begin -> verify -> committed candidate -> trusted nomination -> bind -> restricted establish/consume -> downstream native FIRST_OWNER -> Tenant delivery, joining Stream2 NativeFirstOwnerTrust to exact published APIs. Stream2 runs actual factor/StepUp/approval, no record fabrication. WebApp login remains a separate source arm. Caller refs alone/private-cookie loss do not reissue bearer or authority.
6. ROOT merges published owned checkpoints into feature, returns combined source to owners, then runs one appropriate normal integrated Linux build/current functional scenario through existing streams/CI. A component not compilable before peer modules arrive is incomplete, not evidence to fake types or weaken checks. Subsequent Wave3 exercises actual real release Core/loopback provider/browser; prior work is not restarted.

## Normative sources and required behavior

### ROOT integration checkpoint, 2026-12-10

Before edits, ROOT additionally assigns `crates/runtime/src/postgres/inspection.rs` exclusively to physical Codex Stream4. Concrete necessity: its `validate_applied_catalog` currently rejects non-public signed effects, while the registered empty bootstrap migration creates `identity_private`. Extend only the exact signed bootstrap schema/catalog observation and matching prefix checks in already-owned migration.rs. Preserve general unexpected-schema/object denial, historical migration semantics and tests; no blanket non-public allowance, new parser framework or protected-input changes. This runtime seam is covered by the consolidated B08-R2 authorization.

Concrete storage correction: frozen 12_AUTH_PRIVACY output mapping requires native BootstrapNomination.id to equal the actual signed nomination_receipt_id. PendingConsume must use that locked receipt ID instead of generating an unrelated random nomination ID. S5's equality gate remains required; no auditor escalation or signature/schema relaxation.

Published feature source `8f9353b11f4626a2945078646579756d9d74d0c9`, tree `52b6fdb8f944e6158290473dbc158aacec0acd3e`, combines S1 `bc89c562` (actual authenticated context and audited HTTP begin), S2 `52cb26c9` (native project/Home/community data and factor-backed post-Tenant BYOB wrappers), and S3 `a5f26d7d` (actual stored nonce-hash verification). These are implementation checkpoints, not connected functional acceptance. Protected D2/dependency/CI paths have no diff from prior ROOT checkpoint `58bbbe17`; main remains unchanged.

S1 now connects actual native standard-assurance/resource/BYOB HTTP callsites using one actual mutation receipt minted before the wrapper and reused by write_op. S3 connects actual returned project/community IDs and requires fresh matching STANDARD/TENANT Session before project continuation. S2 publishes the precise native request/response contract without starting Wave3. S4 `9266c10e` publishes actual pre-sign SQL reservation (`PendingCandidate::admission`, then `finish_candidate`) with an outstanding kernel obligation; S5 consumes it and S1's authenticated capability. S4's pending-consume capability and S5's final closed source factory remain necessary before the full provider-to-Tenant flow can be claimed. New source checkpoints must be compiled against the actual combined graph; historical qualification is not repeated.

Overall engineering remains 47%, Wave2 40%; these local checkpoints do not close an additional Wave2 gate. B08_PROVIDER_FUNCTIONAL_CI=NOT_RUN; LIVE_PROVIDER_PROVISIONING=PENDING; INITIAL_REVIEWER_LIVE_PROVISIONING=PENDING; TELEGRAM_LIVE_GUI=NOT_RUN. All five existing chats remain the only engineering streams.

Frozen docs/d2/v2/12_AUTH_PRIVACY.md:146-190; bootstrap-telegram-identity-source.schema.json and its closed policy/context/admission/candidate/nomination/final/consume shapes; OP_INTERNAL_PORTS/OP_INVENTORY bootstrap namespace; existing CR-02 bootstrap Session and native project/FactorState/StepUpState contracts. Read the relevant complete shapes before defining types; do not re-audit all DEV history.

Provider: fixed approved issuer/JWKS/client/origin, actual RS256 >=2048-bit RSA signature, issuer/audience/nonce/time/profile.id checks, bounded JWKS current refresh/no redirects/caller key fallback, no raw JWT persistence or secret logging. Use existing locked library crypto verification; DER/base64/JSON encoding is not permission to implement custom RSA primitives. If pinned components cannot correctly supply a mandatory operation, provide one consolidated exact minimal dependency blocker instead of changing manifests or weakening verification.

Context/private source: exact cookie/Origin/CSRF, policy/auth generation/privacy/readiness, signed purpose-separated canonical receipts/current issuer and distinct reviewer scopes, versioned registry/current key checks, candidate identity reservation, replay/CAS/expiry/immutable addressed project and final bind. New empty private storage is initialized by the existing signed release/migration process with its actual readiness gates. No startup DDL/seeding or ready owner/session records. Consumption, actual Identity/ProviderBinding/Nomination/Session/MutationReceipt/audit all share the current primary UOW; failure rolls everything back. Cookie release only after matching commit. Preserve original Session/source lineage and revoke old credentials on transition.

Real Telegram application/allowed origin/client registration, live policy/issuer credentials/registries and legitimate initial reviewer provisioning are external PENDING conditions. Do not install them now. Isolated CI uses trusted test provider/synthetic keys and a declared preinstalled reviewer credential/registry input, and actually executes OIDC/nonce/context/candidate/nomination/bind/consume plus reviewer factor/owner factor/approval/activation/Tenant/BYOB/effect. Never substitute pre-signed success fixture for an operation under test. Missing actual live provisioning does not block engineering/CI and forbids live activation claims.

## Protected inputs and acceptance boundary

Zero unauthorized diff: docs/d2/v2/** and its JSON schemas; all Cargo manifests/lockfile, package manifests/lockfiles, vendor/**, SecretResolver, historical tests/fixtures/audit reports/migrations, scripts/ci/**, .github/workflows/functional-test-ci.yml. New private storage migration above is explicitly allowed; historical migrations stay unchanged. No main/VDS/Cloudflare/real secrets/deployment, no new agent/chat, no STANDARD/HIGH_PRODUCTION/DEV37. Any necessary additional runtime path must be registered before edits; protected input exceptions need separate explicit disposition.

Track B08_PROVIDER_IMPLEMENTATION, B08_PROVIDER_FUNCTIONAL_CI, LIVE_PROVIDER_PROVISIONING, INITIAL_REVIEWER_LIVE_PROVISIONING, TELEGRAM_LIVE_GUI separately. C05/C06 remain unproven until actual connected evidence. All FUNCTIONAL_TEST nonclaims/deferred F14/F17 scope preserved. No full-history qualification or second audit. Final target remains READY_FOR_LIVE_ACTIVATION_IMPLEMENTATION_AUDIT; no automatic main merge.
