# Wave3 finite security target

Implementation checkpoint, **NOT_RUN**. Source base: `562fefd2c44903fca05cb347f28159519db6075c`, product Wave2 `ffbeeb7de7b18e39ea7decd702c0598c5f621b00`. Only `live_activation_security.rs` and this document are edited by Stream2. The early target contains real rejection/absence/leak/outcome assertions; its single connected test entry will be joined to the actual Stream4 fixture API when published. No fake fixture types, success template, ignored-as-PASS test, or runtime result exists.

## Required fixture seam (pending publication)

S4 must expose real setup/shutdown for an independently disposable security database/workdir and actual release Core pilot HTTP with no session adapter; actual request/cookie contexts; signed WebApp/OIDC variants; legitimate preinstalled reviewer input and actual owner/factor/approval operations; native resource/custody/stage/control/effect operations; mock response controls and bounded worker tick; read-only authority/effect observations; private canary inventory and safe artifacts. No ready owner/session/candidate/proof/approval/effect injection.

The proposed observation JSON consumed by the independent assertions is `{owner_memberships:u64,owner_grants:u64,active_projects:u64,outbox_rows:u64,send_requests:u64}`. S4 should return actual read-only DB and mock counts, not asserted booleans. Proposed effect observation is `{outcome:string,confirmed:bool,send_requests:u64}`; exact persisted outcome labels must be adapted to actual fixture/product API before test wiring. This proposal is not an implemented peer API.

## One bounded sequence

1. Invalid webhook secret: reject and zero outbound sends.
2. Tampered, wrong-token, stale and reordered/replay WebApp input: reject with no new authority/effects. Reordered valid replay must not mint another identity/session. Pilot `/v2/testing/*` routes return404.
3. Wrong OIDC signature/nonce/client/current trust: reject through actual source endpoints, no candidate/owner authority.
4. Wrong Origin, CSRF, cookie and private context: reject without authority/effect changes.
5. Wrong executing reviewer, self-review, wrong credential and incomplete approval: fail via actual native factor/StepUp handlers; no activation or Tenant delivery.
6. Foreign/stale BYOB scope/binding/credential, missing rights and platform token substitution: reject with no unintended effects.
7. Actual definite provider rejection stays unconfirmed. Ambiguous failure persists UNKNOWN and a further actual worker tick produces no automatic resend.
8. Canary secrets are absent from actual safe HTTP summaries/log/artifact outputs; diagnostics contain only safe case/status/count data.

## Private result proposal

After all actual assertions and cleanup succeed, write one private `WORK_DIR/security-result.json`, outside the security fixture's disposable subdirectory: `{schema:"LIVE_ACT_SECURITY_RESULT_V1",source_commit:<exact runner pin>,source_tree:<exact runner pin>,status:"PASS",tests_executed:1,families:[<actually completed required families>],release_core:true,core_mode:"pilot",session_adapter:false,cleanup_ok:true,no_secret_leak:true}`. Before agreement with S4/S3 this is only a proposed schema. Never write PASS on missing setup/failure/cleanup error; functional must reject stale source/tree/missing family/incomplete cleanup. No additional runner environment name.

Only necessary targeted compile/development checks will run here. ROOT pins the integrated test source before one authorized connected run; no runner/workflow/release dispatch by Stream2. Current native verifier is a FUNCTIONAL_TEST credential-comparison model, not hardware/FIDO/WebAuthn or phishing-resistance verification. Reviewer provisioning is a disclosed legitimate initial R1 input; actual verification/enrollment/approval still runs. Real provider/reviewer provisioning PENDING; Telegram GUI NOT_RUN. `production_ready=false`, `achieved_level=NONE`, `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, OBSERVED_ONLY, payments PROPOSED/disabled, F14/F17 deferred.

## Actual peer checkpoint consumed

S4 `67e9c39c32f4c8a6642b28134bf64459bc701b43` is merged as a published dependency, without edits to peer files. Actual APIs: `TargetFixture::allocate("security").await`, `inputs.get/path`, `connect().await`, `write_private`, `start_mock`, `start_core`, `cleanup().await`. Its mock provides real RS256 signing options and actual Bot API counters/modes. Current missing prerequisite is actual canonical signed install/phase0/maintenance/readiness setup, not permission or live provisioning. No generic fixture boolean can substitute for this.

The security file now includes the real shared module and implements bounded literal-loopback Core HTTP, actual pilot testing-route/webhook/WebApp rejection calls, reorder-replay input generation, and read-only `dev11_mfa.state.payload` authority/outbox observations. Native effect labels are `DEFINITIVE_REFUSAL` attempt versus `UNKNOWN` operation; there is no invented persisted `DEFINITE_REJECTED` state. No connected `#[test]` success entry is published before the real setup can execute. No tests>0 or runtime PASS is claimed at this checkpoint.

Exact remaining setup access needed from S4/S1 (proposed accessors, NOT fake implemented API): an actual installed/admitted release pilot startup operation yielding Core URL + exact HTTPS Origin, bootstrap audience, private policy/context and independent reviewer input; private mock ready/config paths (including CA) for existing SDK callback; actual scoped policy-created effect event/config inputs and a bounded real worker-drive operation. These may be methods on actual `TargetFixture`; the security target owns all malicious requests and assertions itself. It does not ask S4 to return precomputed security verdicts. Native source/factor/approval flows will use the actual HTTP request contracts from S1 `056da80e` and S2 `4e7f5177`/`29f1114f`.

Small private result proposal remains `WORK_DIR/security-result.json`, schema `LIVE_ACT_SECURITY_RESULT_V1`, pinned source/tree, status PASS, tests_executed=1, eight completed family IDs `webhook`, `webapp_replay`, `oidc_trust`, `request_boundary`, `factor_review`, `byob_scope`, `provider_outcome`, `secret_outputs`, plus release_core/pilot/no-adapter/cleanup/no-leak facts. Only the security target may write it after actual suite and cleanup succeed; functional must verify closed shape and exact source/tree. It is not created by this checkpoint.

## Current concrete source/checkpoint scope

Actual code now contains callable `bounded_ingress_checks`, `bounded_context_checks`, and `bounded_oidc_checks` sequences using real release Core HTTP and the published S4 provider signer (explicit simulated external provider boundary). The first sequence includes a valid WebApp positive control before reordered replay; reject paths require the actual webhook/WebApp/provider guard codes so unrelated403/503 cannot establish success. Source-context scenarios first require actual committed Begin/Set-Cookie and successful status read; they do not manufacture a Session. OIDC negatives use real signed token variants and Core verification, with no crypto-only assertions. They require actual installed startup metadata (`core`, exact `origin`, bootstrap `audience`, mock URL/private config) still absent from the shared setup API.

Read-only snapshots now also compare actual Session/Identity/bootstrap admission/receipt/context row counts. Authority maps are required to match the real persisted shape (missing aggregate row is distinct from a missing schema). A separate read-only effect observer follows the actual operation -> effect -> last attempt references and persisted status, rather than accepting a mock verdict. Host uses exact public Origin authority independently of the private literal-loopback Core socket.

Necessary development check: `cargo +1.85.0 test --locked --offline -p genezis-runtime --test live_activation_security --features dev07-isolated-harness --no-run`, existing tools/dependencies, no runner dispatch. A compile error from optional unavailable `Utc::now` was corrected to `SystemTime` for the simulated external SDK auth_date; no dependency/features changed. Latest exact-source check is recorded in the accompanying commit body. This is compilation only; target still has no connected `#[test]` entry, hence the mandatory tests>0 requirement is **NOT_MET**, not PASS. Parent runner's nonempty-test check must continue rejecting incomplete source.

Remaining real dependencies: canonical signed install/phase0/current readiness + pilot start; current legitimate preinstalled reviewer registry/credential and actual login; policy-created domain event/outbox and bounded actual worker HTTP drive; current-trust change input. Once S4 publishes actual accessors, Stream2 will wire the single connected entry, remaining current-trust/factor-review/BYOB/effect cases, guaranteed cleanup, safe outputs and source-bound private result. No placeholder successful test, fake returned candidate/proof/approval, or PASS artifact is used to bridge the missing setup. Runtime/evidence remains NOT_RUN.
