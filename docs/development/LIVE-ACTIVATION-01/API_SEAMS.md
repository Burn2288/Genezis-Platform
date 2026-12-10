# FUNCTIONAL-LIVE-ACTIVATION-01 — API Seams & Contracts

## R2 integration facts: source lineage and normal session identity

The genuine OIDC bootstrap creates/resolves the normative reserved CSPRNG InternalIdentity and IndependentBootstrap Session lineage; it is not the earlier WebApp `subj-tg-*`/telegram-platform-binding arm. Stream1's normal browser/worker authentication must rehydrate current legitimate IndependentBootstrap-derived Tenant Sessions as well as current WebApp Sessions, using real current provider/identity/session/source checks in the same UOW. Stream2's current live wizard/activation dispatch must not require a `subj-tg-` string prefix or use subject spelling as authority; accept only the genuine typed current Session/actor supplied by the actual pilot dispatcher. Client-selected IDs/roles cannot substitute. This is completion of the R2 end-to-end route within existing editors, not new ownership.

Keep Session authentication lifetime separate from short-lived nomination/admission authority as required by D2 auth: native transition preserves original hard deadline/lineage and rotates access credentials; source-current deadline checks govern admission/commit, not an invented extension or new arbitrary hard-session lifetime. Review the intermediate8ca47163 helper while connecting the actual producer; it is not a frozen qualified transition.

## Priority B08-R2 complete provider source implementation

Chief9 approves the whole normative BOOTSTRAP-TELEGRAM-V2 source plus necessary minimal new private storage/migrations, not a WebApp-cookie substitute. Exact pre-edit file/editor/purpose/dependency/protection register: B08_R2_IMPLEMENTATION.md. Full final decision/provenance recorded. New provider/policy, primary storage, canonical receipts and closed audience-child source factory are split among the same five streams; Stream1 integrates Session/browser and Stream2 native factor/approval. Exact Rust signatures must come from published implementations and remain sealed/current-UOW bound. Use existing pinned crypto first; no home-made primitives or unapproved dependency change. Actual live policy/provider/reviewer provisioning stays external PENDING, not an engineering blocker. Prior source-blocker observations remain history; implementation/functional C05/C06 are still unproven.

## B08-R1 provider-source prerequisite — complete chain, not reviewer provisioning

Stream1 checkpoint59e89f66 exposes native activation/admission and compiles, but cannot create a genuine BoundBootstrapSubject from a platform WebApp cookie. ROOT read Frozen D2 12_AUTH_PRIVACY.md:146–180: accepted BOOTSTRAP-TELEGRAM-V2 requires independently configured nonce-bound Telegram OIDC/RS256/JWKS candidate verification; private context begin/verify, current signed candidate/reservation, distinct scoped nomination issuer, signed nomination/final bind, then the existing CR-02 restricted-session root with same-primary-UOW current context/admission/receipt/identity joins. BYOB WebApp initData is explicitly a separate source arm. It cannot be relabeled as this bootstrap proof.

No production OIDC candidate/context/final-bind producer or production BoundBootstrapSubject constructor exists in runtime; current constructors are isolated fixtures. A path-scoped search also finds no identity_private/bootstrap context storage in current migrations/runtime identity. D2 requires initial signed empty private tables and exact storage/current release gates; neither startup SQL seeding nor an unexplained ready nomination fixture is accepted as actual production source implementation. Missing actual external provider registration/current trust policy still denies; R1's preprovisioned reviewer disposition does not substitute for owner candidate/nomination/verification operations.

This is the entire additional source chain necessary before the approved native activation route becomes reachable, not a new reviewer recursion or a request for historical qualification. Presented to Chief9 before source/ownership deviation: identify an existing compliant installed provider input, or give explicit bounded implementation/disposition for this source chain consistent with D2 and protected schema/dependency boundaries. No new source factory, OIDC provider, migration/schema or protected input edits are authorized by this observation alone. Stream1 preserves its unfinished session work locally; Stream2 continues owned native orchestration. C05/C06 remain unproven.

## Later B09 approval — 2026-12-10

Chief9 approves the exact mfa/step_up.rs ownership expansion to sole Stream2; full final decision/provenance recorded before edits and OWNERSHIP updated. Genuine current restricted actor provenance is mandatory, not merely removing cfg; keep nomination/purpose/scope/subject/epochs/Session/UOW/factor/proof/independent-approval checks, synthetic fixtures absent in pilot, no manual IntentBinding bypass or ordinary policy weakening. Stream1's project.rs remains its own. B01–B08-R1 and external initial reviewer provisioning PENDING remain. Pending proposal below is historical; implementation is not yet complete.

## Published B08-R1 interface checkpoints (implementation still in progress)

Stream1 `59e89f666f4d3fe1d41db91195fc9ba21b98ba1d` publishes authority_bridge::activate_first_owner_and_admit(locked: &mut LockedMfa, owner: &VerifiedActor, reviewer: &VerifiedActor, owner_bound: &BoundBootstrapSubject, locked_session: &LockedSessionRows, uow: &mut IdentityUnitOfWork, project_id: &str, enrollment_id: &str, proof_id: &str, approval_id: &str, receipt_id: &str, clock: &DbUtc) -> MfaResult<ProjectSessionAdmission>. The current owner nomination carries the trusted reviewer identity; current separate reviewer actor/session/epochs must match the factor-backed approval. Native plan_activation/activate_first_owner/apply_activation and sealed from_candidate only; failed candidate mutation restores the working state. This is callable interface source, not a completed trusted producer/browser route or READY.

Stream2 `df44e9686f2f0f489194f356b05142a91fd27aa8` publishes its input contract in the GitHub commit message (no product delta): same-UOW owner actor/locked Session/current bound nomination; separate current authenticated reviewer actor, preinstalled factor ID and closed current versioned registry/provenance/scope verification from Stream1; distinct trusted nomination issuer; native stage/activation-intent wrapper and normal receipt/clock. Orchestration stages actually verify reviewer factor, enroll/verify owner factor through native admission, confirm activation challenge/proof/request approval, independently decide approval, then native activation/sealed admission. No manually fabricated records, reviewer enrollment branch or synthetic success. ROOT relays exact published signatures through the existing chats; an active-turn send rejection is not delivery and is retried after IDLE.

## L01-B09 proposed exact ownership deviation — mfa/step_up.rs

During actual B08-R1 implementation, Stream2 and ROOT confirmed crates/runtime/src/mfa/step_up.rs::ActorBinding::project_restricted (line249 at d0cc4860) unconditionally rejects outside dev07-isolated-harness/debug/Linux via cfg!. The same projection is called by IntentBinding::first_owner and IntentBinding::matches_actor. Thus existing factor-backed FIRST_OWNER operations cannot execute in a normal release pilot even with genuine current restricted Session/nomination. Its metadata/current checks already require BootstrapRestricted purpose, GlobalOwner scope bound to actor subject, actual nomination ID and matching identity/privacy epochs; keep them. Related project_team/project.rs::activation_intent cfg-denial is in already approved Stream1 ownership.

Proposed sole additional editor Stream2 for exactly crates/runtime/src/mfa/step_up.rs: make the existing restricted intent projection/validation usable by the genuine B08-R1 current typed actor path without opening synthetic fixtures, inventing authority, weakening nomination/current/UOW/factor/proof/approval checks or changing serialized schemas/old tests. No manual intent construction to evade the native API. All other paths retain existing editors; B08-R1 work elsewhere continues. This is a concrete one-file pre-edit request to Chief9, not permission or criterion PASS. No edits to that path are authorized by this proposal alone.

## Priority B08-R1 — preprovisioned reviewer, normative blocker resolved

Chief9 L01-B08-R1=APPROVED_WITH_PREPROVISIONED_REVIEWER supersedes only B08's rejected zero-factor enrollment. The reviewer must already have legitimate phishing-resistant credential provenance and a current versioned deployment reviewer registry/scopes, independently authenticate and actually verify the factor. bootstrap_reviewer_telegram_user_id/1 identifies that reviewer; it is not enrollment admission or arbitrary authority. Keep nomination issuer distinct from reviewer. Trusted deployment input is the normative source; manual PostgreSQL insertion is not legitimate provisioning. No supported real initial import/provisioning mechanism is claimed: LX_INITIAL_REVIEWER_PROVISIONING=PENDING remains an explicit external live-launch condition.

Implementation and isolated functional CI may proceed with a clearly declared preinstalled registry/credential fixture as test initial state. The fixture cannot replace reviewer factor verification, owner nomination/factor verification/independent approval/native FIRST_OWNER activation/sealed Tenant admission/BYOB/Outbox execution. No new enrollment source/schema, historic synthetic service cfg, direct ProofRecord or fo-permit fallback. Track B08_IMPLEMENTATION, B08_FUNCTIONAL_CI, INITIAL_REVIEWER_LIVE_PROVISIONING and TELEGRAM_LIVE_GUI separately. Missing real provisioning does not block engineering/CI and does block any actual live-activation completion claim. Exact final disposition/provenance is recorded before product edits. All existing sole file editors/protected paths and nonclaims remain.

## Later L01-B08 approval and mandatory trust check — 2026-12-10

L01-B08=APPROVED_BOUNDED_TRUST_BOOTSTRAP. Chief #9 approves the entire minimal FIRST_OWNER chain and server-configured distinct reviewer eligibility within existing B01/B06 files; exact response and missing-tail completion are recorded with provenance. ROOT reference: bootstrap_reviewer_telegram_user_id/1; owner_telegram_user_id/1 unchanged. Both must authenticate independently, receive current Sessions, pass actual factor lifecycle and native proof/approval/activation; no owner self-review, synthetic records, arbitrary grants or fallback. In isolated CI use two distinct synthetic Telegram IDs with signed initData and actual fixture factor verification; this is not live Telegram evidence. Required preliminary check: initial reviewer admission must comply with Frozen D2. Stream5 performs this narrow read-only check, not historical qualification. If the first-factor admission has no permitted initial source, present its exact normative conflict before implementation; B08 does not override Frozen D2. Proposal below remains historical; C05/C06 still unproven.

## L01-B08 — complete genuine FIRST_OWNER producer prerequisite, before edits

Stream1 and Stream2 read-only investigation of `14cfa6e6` found no release-callable genuine FIRST_OWNER producer. Historical project_team/service.rs is cfg-isolated and depends on SyntheticRoster/Nominations; enabling it is not acceptable. Current management project creation synthesizes enrollment/nomination metadata, assurance directly inserts ProofRecord instead of FactorState verification, and FIRST_OWNER permits a fallback fo-permit-* rather than mandatory independent approval. These historical synthetic paths cannot mint the real sealed admission authorized by B07. Pilot binding.activate currently routes to the B06 BINDING-only producer, so FIRST_OWNER needs explicit routing as well.

Native project::plan_activation requires a current BoundBootstrapSubject, BootstrapRestricted owner Session, genuinely verified first-factor enrollment with consumed admission and independent reviewer, plus factor-backed activation proof/approval. Complete minimal missing chain: Stream1 identity/audience.rs (genuine final nomination/reviewer-scoped bound subject), identity/store.rs (durable current reservation/binding and locked Session joins), identity/session.rs (restricted first-project admission and Tenant transition), project_team/authority_bridge.rs (existing plan_activation/activate_first_owner/apply_activation then sealed ProjectSessionAdmission::from_candidate); Stream2 management_ops.rs (orchestration via existing FactorState::issue_first/begin/complete and StepUpState::confirm_action/begin/issue_proof/request_approval/decide_approval); Stream1 browser_session.rs (route and commit-bound delivery). All are already B01/B06 owned, but B07's four-file transition alone is insufficient. Neither project_team/service.rs nor shared.rs needs opening/modification; FactorState and StepUpState domains are already release available.

Unresolved trust prerequisite: independent reviewer needs its own current verified Session and valid factor; the initial genuine reviewer producer is absent too. Chief Auditor must give a bounded disposition for that initial configured trust/admission source or identify the existing supported producer. Do not select the reviewer from client fields, invent reviewer/factor/approval records, treat configured platform owner as its own reviewer, weaken sealed checks, or claim C05/C06 PASS. This is a concrete implementation dependency, not a request for historical qualification or a new engine. No B08 product edits have been performed.

## Later L01-B07 approval — 2026-12-10

L01-B07=APPROVED_WITHIN_EXISTING_OWNERSHIP. Chief Auditor #9 accepts the minimal genuine GlobalOwner-to-Tenant transition as completion of B01, using existing sealed ProjectSessionAdmission and Authority lifecycle. Sole Stream1 editor for its already approved authority_bridge.rs, identity/session.rs, identity/store.rs and browser_session.rs. Exact response/provenance is recorded in AUDITOR_OWNERSHIP_DISPOSITION_2026-12-10.md before edits. Actual server authority/project state/contractual confirmations are required; Telegram identity, GlobalOwner role, membership or request tenant alone are insufficient. No fabricated MFA/Step-Up/approval/nomination. Preserve lineage/version/epochs/generation and existing UOW/commit boundaries. Approval replaces pending status below, not the still-missing implementation or C05 evidence.

## L01-B07 — genuine tenant-session transition, pending disposition

Observed on integrated source `14cfa6e605b3f0e955cebcd50d240ab5e4f45104`, tree `5b93c92f8e7d5ea3ca59e3531e853c7d8504f0d6`. Telegram establish and configured-owner promotion currently retain Standard/GlobalOwner scope with no tenant. Existing custody requires current Standard/Tenant actor for that exact project. The historical `plan_project_transition` is debug/isolated-only and requires IsolatedNonProduction ingress; legacy browser activation changes purpose/state/class without a Tenant transition. Stream1 confirmed there is no callable release-pilot path. Thus C05/C06 remain blocked; a compiled but unreachable provider is not completion.

Presented to Chief Auditor #9 before changes: use the existing sealed `ProjectSessionAdmission` only after genuine lifecycle/proof/independent approval in the same locked UOW, then a current Telegram Access-session transition in Stream1's already approved authority_bridge/session/store/browser files. Preserve lineage and current scope checks, CAS/version/session epoch/refresh generation, receipt/audit, rotate cookie/CSRF and release only after matching commit. Platform-owner flag, request tenant and membership lookup alone cannot replace admission; no fabricated MFA, synthetic fallback or parallel auth engine. If the genuine lifecycle itself cannot issue the admission, report that prerequisite rather than minting it. Await exact disposition; no additional files are assigned by this proposal.

Stream1 also published server-only `GENEZIS_ISOLATED_TELEGRAM_API_URL`: literal-loopback HTTP socket origin with explicit port, only pilot/synthetic; no DNS/userinfo/path/query/fragment. Default remains Telegram HTTPS, shared startup configuration for browser/provider/worker/webhook. Pilot effects use the validated static configuration flag; synthetic prohibition remains. These necessary startup fixes do not close B07 or establish live Telegram evidence.

## Runtime integration handoff within existing B01/B05/B06 ownership

Physical Stream2 published the worker contract: DurableWorkerService::new_with_profile(cfg, environment, external_effects_enabled, api_config), then with_pilot_ports(...). PilotWorkerPorts must authenticate the real HttpOnly browser cookie in the same current IdentityUnitOfWork and return the normal VerifiedActor bound to that UOW; Stream2 supplies the concrete scoped current-custody credential lease under B06. Physical Stream1 owns the genuine identity/session bridge and server constructor wiring. Existing mfa::shared::VerifiedActor::from_session(AuthenticatedSession, UOW) is the intended sealed downstream boundary; do not mint an actor from HTTP fields, role strings, synthetic roster or unrelated SQL snapshot. If necessary add the live-current-session bridge only in Stream1's already approved identity/session.rs and identity/store.rs, retaining access-cookie purpose/current epochs/expiry/scope/UOW binding. This is completion of B01, not a new auth engine or broader ownership. Missing ports must stay fail closed and cannot be accepted as completed pilot integration.

Stream1 server session-read must return opaque current session_id and owner_bootstrap_required for legitimate pending owner context without leaking credential/cookie; Stream3 completed reload/replay fix068e73c7 relies on this exact read seam. S1's existing own-cookie replay recovery remains compatible and must not issue a new bearer to a cookie-less replay.

## Published Wave3 runner contract / strict secret fixture prerequisites

Physical Stream4 source baa3cf6f1be19ad978ad89d7ca0a428e337ff00d publishes the closed22-variable LIVE_ACT_ contract in run_live_activation_ci.py (read-only --print-contract). Existing functional wrapper CLI remains --repo/--output/--schema/--schema/--run-once with INPUT_SOURCE_COMMIT/TREE. Fresh real release Core (no isolated feature), security target then functional target, each once; functional owns its loopback mock/Core/browser fixture and invokes Node browser script once. Matrix/markers/screenshots are required; missing inputs are FAILED/SKIPPED, not PASS. Release-only packaging is separate from functional results. Outputs allowlisted summary/stdout/sanitized PNG only; release archive uses the new registered workflow, not an unsafe addition to protected wrapper staging.

Before Wave3 execution, fixture owners must preserve actual SecretResolver ownership (secret files UID10001/0600, trusted directory rules), no pilot non-owner fallback. Account for private runner parent-directory and CA/DB-path accessibility when starting Core with the intended service UID in isolated CI. Set up synthetic credentials with correct ownership/layout through the isolated fixture, not weaker runtime checks or real VDS user changes. No change to SecretResolver or extra production hardening is authorized by this fixture reminder.

## Later B06 approval — 2026-12-10

L01-B06=APPROVED_BOUNDED_OWNERSHIP_EXPANSION by Chief Auditor #9, replacing pending state of the earlier observation. Six exact paths and sole physical editor Stream2 are recorded in OWNERSHIP.md before edits; full decision is preserved in AUDITOR_OWNERSHIP_DISPOSITION_2026-12-10.md. B05+B06 is one C05/C06 implementation using existing Custody/Authority/Binding/WorkerAdmission/UOW/CommitReceipt/Outbox. No platform credential substitution, raw secrets in domain/public artifacts, SyntheticConfirmed-as-live, pilot fallback or UNKNOWN resend. All prior dispositions and protected paths remain. Approval is not PASS or actual Live Telegram evidence.

## L01-B06 — remaining release/live orchestration boundaries, proposed before edits

Physical Stream2 read-only investigation found exact additional call-site dependencies beyond approved B05: byob/custody.rs (SyntheticToken::parse, PrivateCustody::intake/load/use_current_active accept only test credential; need scoped active BYOB credential use without platform-token substitution); byob/rotation.rs (active_permit/resolve_active needs private current-credential handoff after commit); byob/mod.rs (service excluded from release by debug/harness cfg; expose only actual live orchestration, preserve fixture gates); core_ops/management_ops.rs (browser handle_resource_control_verify calls evaluate_synthetic_chat_verification and handle_custody_intake is separate from BYOB custody); effect_outbox/runner.rs (dispatch_identity is fixture-scenario based, completion records SyntheticConfirmed); effect_outbox/model.rs (no canonical live manual/join intents or non-synthetic confirmation evidence). Proposed sole physical owner Stream2 for these six exact paths only, preserving existing Identity/Authority/Custody/WorkerAdmission/UOW/CommitReceipt/current binding and UNKNOWN, no new subsystem or protected-schema/dependency/test changes. This is a request to Chief Auditor #9 before changes, NOT authorization or implementation. Approved B05 work may continue independently.

## Current Wave2 runtime capability and approved B05 seam

Canonical read-only GET /v2/runtime (alias /v2/runtime/capabilities) returns {environment:string,capabilities:{synthetic_personas:boolean,...},...nonclaims}. This matches actual published Stream1 0d5d76bd7716385a4fe3dbb3a69130f2ae7b0517; Stream3 adapts its client to this exact path/nested capability, not /v2/auth/runtime or a client-inferred mode. Missing/unknown response remains fail closed. telegram_session_issuance/owner_bootstrap capabilities must reflect actual implementation readiness, not turn true solely because a route exists. Opaque current session_id is not a bearer cookie and must come from the server auth/read response.

L01-B05 is now APPROVED_BOUNDED_OWNERSHIP_EXPANSION, replacing pending status in the historical observation below. Physical Stream2 owns exactly byob/service.rs and core_ops/worker_bridge.rs in addition to its original files; full disposition and pre-edit ownership are recorded. No further extension or synthetic pilot fallback is allowed.

## Later Chief Auditor disposition — 2026-12-10

L01-B01 APPROVED_BOUNDED_OWNERSHIP_EXPANSION, B02 APPROVED_WITHIN_EXISTING_OWNERSHIP, B03 APPROVED_CONDITIONAL_REASSIGNMENT, B04 ACCEPTED_DEPENDENCY. Exact quotation/provenance: AUDITOR_OWNERSHIP_DISPOSITION_2026-12-10.md; sole physical assignments recorded in OWNERSHIP.md before edits. For pilot use initData max age300 seconds, overriding the generic86400 helper default below. Replay identity must represent verified signed contents independent of URL encoding/order; configured owner is mandatory; session credential unpredictable/revocable and never returned as JSON bearer. Stream1 provides opaque current session_id for refresh/revoke consumers. Stream4 owns deterministic packager correction after historical S7 transfer. These are allowed implementations, not criterion PASS.

**L01-B05 / newly observed remaining call-site ownership gap, pending disposition:** physical Stream2 and ROOT confirm byob/service.rs owns provider calls and core_ops/worker_bridge.rs hardcodes SyntheticExecutor::fixture. The assigned resources.rs/executor.rs can expose bridges but cannot make these unassigned call sites invoke them. Proposed additional sole owner Stream2 for crates/runtime/src/byob/service.rs and crates/runtime/src/core_ops/worker_bridge.rs, only actual pilot selection/wiring with existing authority/binding/UOW/CommitReceipt/UNKNOWN preserved. No edits to these two paths are authorized by this proposal alone; presented to Chief Auditor before deviation.

## Wave 2 observed gaps — 2026-12-10, presented before ownership deviation

These observations do not authorize peer edits or silently change the accepted functional requirements.

- **L01-B01 / Session + owner bootstrap:** exact Wave1 identity/audience.rs has only SourceProvenance::IsolatedNonProduction; ConfiguredAudience, ServerVerifiedSubject and TrustedSessionIngress constructors are closed. require_production_subject_source() unconditionally returns SourceUnavailable. Existing bootstrap reservation/binding producer is FixtureAuthority. browser_session::handle_session_establish requires synthetic launch context and seeds fixtures. Thus HMAC-verified WebApp data alone currently has no installed typed producer into actual Identity/Session/UOW; reusing fixture authority or inventing binding/nomination/SQL authority is not acceptable. Physical Stream1 continues independent HTTP/module/pilot work, reports this exact blocker. Before any ownership exception, Chief Auditor #9 is asked to confirm the bounded real provider/owner-admission seam or identify an existing callable compliant path. Proposed candidate file boundary for an explicit exception: identity/audience.rs (real typed provider), and only if needed identity/session.rs, identity/store.rs, project_team/authority_bridge.rs, project_team/project.rs. None is automatically assigned or edited by this note. No frozen D2/manifests/dependencies/SecretResolver/old tests change, no STANDARD expansion.
- **L01-B02 / client session identity:** physical Stream3 observed that CR-02.session.read.v1 omits opaque session_id while refresh/revoke consumers require it. Physical Stream1 should supply the current server session_id in its owned auth/session response; Stream3 clears stale synthetic hints and accepts only server identity. This is within existing file ownership. Response shape coordination remains through ROOT; no client-manufactured session ID.
- **L01-B03 / release reproducibility:** physical Stream4 observed S7 packager built_at_utc uses current wall time; identical-input byte reproducibility is not yet demonstrated. Any required change to scripts/release/package_linux_x86_64.sh belongs to a separately explicit owner assignment and must be presented before deviation. Do not silently use --allow-non-elf or claim reproducibility from archive existence.
- **L01-B04 / Wave3 harness contract:** S8/S9 tests and browser CLI/env contract do not exist on Wave1. Stream4 defines the bounded runner interface and publishes it for subsequent Wave3; absence is a dependency, never an invented criterion PASS.

All Wave 1–3 modules MUST adhere strictly to these signatures and invariants. No circular module dependencies between `telegram_bot_api`, `telegram_auth`, `telegram_platform_bot`, and `telegram_live_adapter`.

## 1. Secret Custody Layout (Reusing Frozen `SecretResolver::open`)

Secrets reside under `<secrets_dir>` (on VDS `/var/lib/genezis-platform/secrets`, owned by UID/GID `10001` (`genezis`), directory `0700`, secret files `0600`). For test runs executed under arbitrary UIDs in `synthetic` or explicit test host-secret mode, use `browser_session`'s host secret reader helper parity or test temp dirs with explicit opt-in helper.

Secret IDs (`<secret_id>/<version>`):
- `platform_bot_token/1` — `@GenezisPlatformBot` token
- `platform_webhook_secret/1` — Telegram webhook `X-Telegram-Bot-Api-Secret-Token` value
- `owner_telegram_user_id/1` — decimal Telegram numeric user ID of initial Owner (optional until seeded/installed; never hardcoded in repo)

Helper in `telegram_auth` / `telegram_platform_bot`:
- `pub fn read_runtime_secret(secrets_dir: &Path, secret_ref: &str, allow_non_owner_uid_fallback: bool) -> Result<String, ...>`
  - Always tries `crate::secret_resolver::SecretResolver::open(secrets_dir)?.resolve(secret_ref, true)` first; only when `allow_non_owner_uid_fallback` is true (loopback CI/tests running as runner UID instead of `10001`), falls back to strict regular-file non-symlink read in `secrets_dir`! NEVER enable `allow_non_owner_uid_fallback` in VDS `pilot` deployment unless explicitly false in `pilot`.
- NEVER log, Debug-format, or return raw token/secret/URI strings containing the bot token in any `Err(...)`, `Debug` impl, JSON response, or log line! Mask via `[REDACTED_SECRET]`.

## 2. `crates/runtime/src/core_ops/telegram_bot_api.rs` (S5)

Pure synchronous HTTPS/HTTP-loopback Telegram Bot API client using `std::net::TcpStream` + `rustls = "=0.23.23"` (`ClientConnection` + `StreamOwned`, loading PEM CAs via `CertificateDer::pem_slice_iter` from `ca_cert_path` or `/etc/ssl/certs/ca-certificates.crt`). HTTP plaintext is FORBIDDEN except loopback `127.0.0.1` / `::1` / `localhost` for isolated local mock tests!

```rust
#[derive(Clone)]
pub struct TelegramApiConfig {
    pub base_url: String, // e.g. "https://api.telegram.org" or "http://127.0.0.1:<port>" in tests
    pub ca_cert_path: Option<PathBuf>,
    pub timeout_secs: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BotApiErrorKind {
    InvalidConfig,
    InsecureRemoteUrl,
    Network,
    Tls,
    HttpStatus(u16),
    TelegramRejected { error_code: i64, description: String },
    InvalidJson,
}

#[derive(Debug, Clone)]
pub struct BotApiError {
    pub kind: BotApiErrorKind,
    pub message: String, // MUST NEVER include bot_token
}

pub struct TelegramBotApiClient { ... }

impl TelegramBotApiClient {
    pub fn new(config: TelegramApiConfig) -> Result<Self, BotApiError>;
    pub fn call_method(&self, bot_token: &str, method: &str, params: &serde_json::Value) -> Result<serde_json::Value, BotApiError>;
    pub fn get_me(&self, bot_token: &str) -> Result<serde_json::Value, BotApiError>;
    pub fn get_chat(&self, bot_token: &str, chat_id: i64) -> Result<serde_json::Value, BotApiError>;
    pub fn get_chat_member(&self, bot_token: &str, chat_id: i64, user_id: u64) -> Result<serde_json::Value, BotApiError>;
    pub fn send_message(&self, bot_token: &str, chat_id: i64, text: &str, reply_markup: Option<&serde_json::Value>) -> Result<serde_json::Value, BotApiError>;
    pub fn set_chat_menu_button(&self, bot_token: &str, chat_id: Option<i64>, menu_button: &serde_json::Value) -> Result<serde_json::Value, BotApiError>;
    pub fn set_webhook(&self, bot_token: &str, url: &str, secret_token: &str) -> Result<serde_json::Value, BotApiError>;
    pub fn approve_chat_join_request(&self, bot_token: &str, chat_id: i64, user_id: u64) -> Result<serde_json::Value, BotApiError>;
    pub fn decline_chat_join_request(&self, bot_token: &str, chat_id: i64, user_id: u64) -> Result<serde_json::Value, BotApiError>;
    pub fn restrict_chat_member(&self, bot_token: &str, chat_id: i64, user_id: u64, permissions: &serde_json::Value, until_date: Option<i64>) -> Result<serde_json::Value, BotApiError>;
    pub fn delete_message(&self, bot_token: &str, chat_id: i64, message_id: i64) -> Result<serde_json::Value, BotApiError>;
}
```
Note on `Debug` for `TelegramBotApiClient` / `TelegramApiConfig`: implement custom `Debug` that omits sensitive fields if any. Handle `Connection: close` and both `Content-Length` and `Transfer-Encoding: chunked` HTTP/1.1 responses robustly!

## 3. `crates/runtime/src/core_ops/telegram_auth.rs` (S5)

Pure Telegram Mini App `initData` cryptographic validation per official Telegram WebApp spec:
- Key: `secret_key = HMAC_SHA256(key = b"WebAppData", msg = bot_token.as_bytes())`
- Data check string: form-urlencoded pairs from `raw_init_data`, excluding `"hash"`, sorted lexicographically by key (`key=value` joined by `"\n"`, URL-decoded per `application/x-www-form-urlencoded` before joining!).
- Verify `HMAC_SHA256(key = secret_key, msg = data_check_string.as_bytes()) == hex_decode(hash)` using constant-time equality!
- Reject missing/empty `hash`, non-hex or wrong-length `hash`, missing/non-numeric `auth_date`, `auth_date > now_secs + 60` (future skew), `now_secs - auth_date > max_age_secs` (default `86400`), missing `user` JSON or missing/zero `user.id`.
- Compute deterministic `init_data_hash = hex(SHA256(raw_init_data.as_bytes()))` for audit/replay tracking without storing raw `initData`.

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedTelegramWebAppUser {
    pub user_id: u64,
    pub auth_date: i64,
    pub query_id: Option<String>,
    pub username: Option<String>,
    pub first_name: Option<String>,
    pub init_data_hash: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TelegramAuthError {
    MissingHash,
    InvalidHashFormat,
    SignatureMismatch,
    MissingAuthDate,
    ExpiredAuthDate,
    FutureAuthDate,
    MissingUser,
    InvalidUserJson,
}

pub const DEFAULT_INIT_DATA_MAX_AGE_SECS: i64 = 86_400;

pub fn verify_telegram_webapp_init_data(
    raw_init_data: &str,
    bot_token: &str,
    now_secs: i64,
    max_age_secs: i64,
) -> Result<VerifiedTelegramWebAppUser, TelegramAuthError>;

pub fn telegram_subject_id(user_id: u64) -> String; // format!("subj-tg-{user_id}")
pub fn owner_session_id(user_id: u64) -> String; // deterministic opaque session tag if needed

// Replay cache / test sign helper (for unit & functional tests):
pub fn sign_telegram_webapp_init_data_for_test(
    pairs: &[(&str, &str)],
    bot_token: &str,
) -> String;
```
Also export `read_runtime_secret(secrets_dir: &Path, secret_ref: &str, allow_non_owner_uid_fallback: bool) -> Result<String, String>`.

## 4. `crates/runtime/src/core_ops/telegram_platform_bot.rs` (S2)

Handles `@GenezisPlatformBot` webhooks & menu setup (uses `telegram_bot_api::TelegramBotApiClient` and `telegram_auth::read_runtime_secret`):
- `verify_webhook_secret(expected: &str, provided: Option<&str>) -> bool`: constant-time comparison (`!expected.is_empty()` and byte lengths match and constant-time XOR fold == 0).
- `build_start_reply_markup(mini_app_url: &str) -> serde_json::Value`: returns Telegram `InlineKeyboardMarkup` with a single `web_app` button opening `mini_app_url` (`https://genezis.jcmir.ru/app/`).
- `build_menu_button(mini_app_url: &str, text: &str) -> serde_json::Value`: returns `{ "type": "web_app", "text": text, "web_app": { "url": mini_app_url } }`.
- `PlatformBotConfig`:
  ```rust
  #[derive(Debug, Clone)]
  pub struct PlatformBotConfig {
      pub public_origin: String, // e.g. "https://genezis.jcmir.ru"
      pub bot_username: String,  // e.g. "GenezisPlatformBot"
      pub mini_app_path: String, // "/app/"
      pub api_config: TelegramApiConfig,
      pub allow_non_owner_uid_fallback: bool,
  }
  ```
- `PlatformBotError`: structured error with HTTP status (`401`/`403` invalid secret, `400` invalid update JSON, `503` bot secret unavailable/outbound failure).
- `handle_webhook_request(secrets_dir: &Path, config: &PlatformBotConfig, provided_secret: Option<&str>, body: &[u8]) -> Result<(u16, serde_json::Value), PlatformBotError>`:
  1. Read `platform_webhook_secret/1` -> constant-time verify `provided_secret`; on mismatch return `401 Unauthorized` without outbound calls or secret leakage.
  2. Parse Telegram `Update` JSON (`update_id`, optional `message.text`, `message.chat.id`).
  3. On `/start` (or `/start <payload>`), read `platform_bot_token/1` and call `TelegramBotApiClient::send_message` to `chat.id` with greeting + `build_start_reply_markup(&format!("{}{}", config.public_origin.trim_end_matches('/'), config.mini_app_path))`, and best-effort/return outcome summary in JSON `{ "ok": true, "handled": "start", "update_id": ..., "outbound_sent": ... }`.
  4. On other valid Telegram updates, return `(200, json!({ "ok": true, "handled": "ignored", "update_id": ... }))`.
- `configure_platform_bot_menu_and_webhook(secrets_dir: &Path, config: &PlatformBotConfig, webhook_url: &str) -> Result<serde_json::Value, PlatformBotError>` (called explicitly during setup/verification or admin CLI if needed).

## 5. `crates/runtime/src/core_ops/telegram_live_adapter.rs` (S3)

Real BYOB resource discovery & live Telegram effect execution/reconciliation using `TelegramBotApiClient` (with crate-internal bridges to `byob::resources::BotRights` and `effect_outbox::executor::AdapterOutcome` so external integration tests never hit `private_interfaces`):
- `LiveBotRights { pub is_administrator: bool, pub can_invite_users: bool, pub can_restrict_members: bool, pub can_delete_messages: bool, pub can_post_messages: bool, pub can_manage_chat: bool }` + `pub(crate) fn to_byob_rights(&self) -> crate::byob::resources::BotRights`
- `LiveControlProbeObservation { pub bot_id: u64, pub bot_username: String, pub chat_id: i64, pub chat_type: String, pub member_status: String, pub rights: LiveBotRights, pub observed_at_utc: String }`
- `probe_byob_resource_control(client: &TelegramBotApiClient, bot_token: &str, chat_id: i64, observed_at_utc: &str) -> Result<LiveControlProbeObservation, String>`:
  - Calls `client.get_me(bot_token)` -> resolves `bot_id`, `bot_username`.
  - Calls `client.get_chat(bot_token, chat_id)` -> resolves `chat_type` (`group`, `supergroup`, `channel`).
  - Calls `client.get_chat_member(bot_token, chat_id, bot_id)` -> inspects `status` (`administrator`/`creator`) and boolean admin permissions (`can_restrict_members`, `can_delete_messages`, `can_invite_users`, `can_manage_chat`), mapping into `LiveBotRights` (`to_byob_rights()` bridges cleanly into `SignedControlObservation` in S4).
  - Maps missing permissions / non-admin status strictly into accurate `false` flags (never fabricates granted rights!).
- `LiveAdapterOutcome { Confirmed, TemporaryNonApplication, AmbiguousPossibleExecution }` + `pub(crate) fn to_executor_outcome(self) -> crate::effect_outbox::executor::AdapterOutcome`
- `LiveEffectOutcome { pub outcome: LiveAdapterOutcome, pub detail_code: String, pub telegram_response: Option<serde_json::Value> }` + `pub(crate) fn executor_outcome(&self) -> crate::effect_outbox::executor::AdapterOutcome`
- `execute_and_reconcile_live_effect(client: &TelegramBotApiClient, bot_token: &str, action_kind: &str, chat_id: i64, target_user_id: Option<u64>, message_id: Option<i64>, permissions: Option<&serde_json::Value>, until_date: Option<i64>) -> LiveEffectOutcome`:
  - Supports `"approve_join_request"`, `"decline_join_request"`, `"restrict_chat_member"`, `"delete_message"`, `"send_message"`.
  - `200 ok: true` -> `LiveAdapterOutcome::Confirmed`
  - `400`/`401`/`403`/`404` Bot API rejection -> `LiveAdapterOutcome::TemporaryNonApplication` (sanitized `detail_code`, no token!)
  - `429`/`5xx`/network timeout/transport uncertainty -> `LiveAdapterOutcome::AmbiguousPossibleExecution`

## 6. HTTP Routes & Pilot Mode Behavior (`crates/runtime/src/core_ops/{mod.rs,http_server.rs,browser_session.rs}`, S1)

1. `StaticConfig` origin/mode wiring:
   - Read `environment`, `public_origin`, `allowed_browser_origins`, optional `telegram_api_base_url` / `telegram_ca_cert_path` / `telegram_bot_username` / `webhook_route_id` / `max_init_data_age_secs` (or env/config override for tests WITHOUT altering `config/validate.rs` unless allowed — note `config/validate.rs` rejects unknown top-level keys if schema checks `additionalProperties`; check before adding keys to `StaticConfig`! Prefer runtime config parameters or `CORE_OPS_TEST_*` / explicit `StaticConfig` fields only if schema allows! Safer: check `StaticConfig` schema first or read optional env vars ONLY inside `core_ops` for test `telegram_api_base_url` while reading `public_origin`, `allowed_browser_origins`, `environment` from `StaticConfig`!).
   - Build `BrowserRequestMeta.expected_origin` from `public_origin` (when configured in `StaticConfig`), NOT hardcoded `http://{bound_addr}`!
   - When `environment == "pilot"`:
     - Cookie flags: add `; Secure` alongside `HttpOnly; SameSite=Strict; Path=/` (and CSRF cookie `SameSite=Strict; Path=/; Secure`). Keep without `Secure` in `synthetic` loopback `http://127.0.0.1:...`.
     - `/v2/testing/*` MUST return `404` when `environment != "synthetic"` OR `live_state.session_adapter.is_none()`.
     - Reject non-allowed `Origin` / `Host` against `allowed_browser_origins` / `public_origin`.
     - Never disable CSRF checks for browser mutations.
2. New HTTP Endpoints:
   - `POST /v2/auth/telegram/webapp` (browser-facing JSON `{ "initData": "..." }`, validates `Origin`/`Host`, resolves `platform_bot_token/1`, calls `verify_telegram_webapp_init_data`, maps user to `subj-tg-<user_id>`, ensures single `owner` vs ordinary role per `owner_telegram_user_id/1` & DB bootstrap state, establishes standard `SessionCookie` + `CsrfCookie` + returns sanitized `{ "authenticated": true, "subject_id": "subj-tg-...", "telegram_user_id": ..., "role": "owner"|"member", "owner_bootstrap_required": bool, "csrf_token": "..." }` — NEVER returns `bot_token` or raw `initData`).
   - `POST /v2/auth/telegram/owner-bootstrap` (requires valid `SessionCookie` + matching `X-CSRF-Token` + allowed `Origin`; verifies verified Telegram subject matches `owner_telegram_user_id/1` in secrets if configured OR claims first-owner only when DB owner table is empty and `owner_telegram_user_id/1` matches; fails closed with `403` for any second/non-owner Telegram user!).
   - `POST /v2/telegram/webhook/<route_id>` (non-browser server-to-server endpoint from Telegram via Cloudflare Tunnel; validates `<route_id>` against expected route id when configured, verifies `X-Telegram-Bot-Api-Secret-Token` via `telegram_platform_bot::handle_webhook_request`; NEVER requires browser session/CSRF cookies; fail-closed `401` on invalid secret, `404` on wrong route id).

## 7. Mini App UI (`apps/mini-app`, S6)

- In `EntryGate.tsx`, `sessionContext.tsx`, `telegram.ts`:
  - Read runtime capabilities/environment from server/session endpoint (never trust client query params in `pilot`!).
  - When running in Telegram WebApp (`window.Telegram?.WebApp?.initData` non-empty): authenticate via `POST /v2/auth/telegram/webapp` sending `{ initData }` (never trust `initDataUnsafe` as authority).
  - If response indicates `owner_bootstrap_required: true`, render explicit **Owner Bootstrap** button (`POST /v2/auth/telegram/owner-bootstrap` with `X-CSRF-Token`).
  - When `environment === "pilot"` / non-synthetic: **NEVER** render synthetic persona selector or call `/v2/testing/*`; outside Telegram Mini App container, show clear fail-closed notice prompting user to open `@GenezisPlatformBot` -> Mini App (`https://genezis.jcmir.ru/app/`).

## 8. 10 Functional Criteria (`LIVE_ACT_CRITERION_01..10`)

1. `01`: `@GenezisPlatformBot` `/start` webhook -> secret verified, `sendMessage` with `web_app` button `https://genezis.jcmir.ru/app/`, wrong secret `401` rejected.
2. `02`: Real `initData` HMAC-SHA256 verified -> session + CSRF cookies issued for `subj-tg-<id>`, tampered/expired/wrong-bot rejected, `initDataUnsafe` ignored.
3. `03`: Owner bootstrap claim binds single `owner` (`owner_telegram_user_id/1`), second non-owner Telegram user fails closed (`403`), `/v2/testing/*` returns `404` in `pilot`.
4. `04`: Chromium headless Mini App against `--release genezis-core` in `pilot` establishes real session without persona switcher or `/v2/testing/*`, captures screenshot + clean console (`0` pageerror/500).
5. `05`: BYOB onboarding wizard + `getMe`/`getChat`/`getChatMember` live probe maps true admin rights vs missing rights into `SignedControlObservation`.
6. `06`: Live moderation/join-request policy + effect outbox execution/reconciliation (`Confirmed`, `TemporaryNonApplication`, `AmbiguousPossibleExecution`).
7. `07`: Live Mini App domain flows (workspace/community home, moderation log, rules/settings toggle + CSRF enforcement, post-reload persistence across Core restart).
8. `08`: `Secure; HttpOnly; SameSite=Strict` cookie attributes + `allowed_browser_origins` `https://genezis.jcmir.ru` + `frame-ancestors` CSP + `0` token/secret leaks in HTTP responses and stdout/stderr logs.
9. `09`: Reproducible `linux-x86_64` release bundle (`MANIFEST.json`, `SHA256SUMS`, `bin/genezis-core`, `web/`, `migrations/`, `deploy/`), `genezis-cloudflared.service` isolated from `cloudflared.service`, systemd/PG isolation verified (`127.0.0.1:18080`, `127.0.0.1:55433`, `172.30.0.0/24`).
10. `10`: Honest status invariants (`FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`, `FC-PLAN-PAYMENTS=PROPOSED`, `billing_payments_enabled=false`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`).
