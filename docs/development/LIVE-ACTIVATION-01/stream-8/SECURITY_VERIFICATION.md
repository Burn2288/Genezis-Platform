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
