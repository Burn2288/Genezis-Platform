# Wave3 finite security target

Level: FUNCTIONAL_TEST. Runtime assertions **NOT_RUN**; no executed security result exists. Root assignment base `562fefd2c44903fca05cb347f28159519db6075c`; actual S1 `55c6f60c`, S4 `13451fce` and ROOT reviewer registration `dbdc19dd` consumed as published dependencies. Only Stream2 owns this report, `live_activation_security.rs`, and the separately registered test-only `live_activation_fixture/reviewer.rs`. A concrete reserved-identity prefix bug was corrected in the previously owned worker bridge; peer files are not edited.

## Runnable target

Exactly one nonignored `release_pilot_fail_closed_security` test calls actual `live_activation_fixture::prepare("security")`, then performs real release Core HTTP with separate cookie contexts. There is no session adapter, fake typed fixture, success template or empty passing target. Only S4's actual prepared namespace/installed signed history/OP maintenance/current readiness/start APIs may establish prerequisites. Invalid or missing setup fails the test. ROOT alone dispatches the connected runner/CI after pinning source.

The fixture's explicit cleanup runs on success. A panic/error drops the owned S4 fixture, whose existing Drop stops children, drops its fresh database through an independent runtime and removes private work; the parent additionally destroys its owned namespace/PG container. No security result is written on failure or cleanup error. Functional uses a different fresh fixture/database/workdir.

## Legitimate initial reviewer input

`reviewer::provision_initial_reviewer(&TargetFixture,&ReviewerInput).await` is test-only R1 provisioning. It gets an actual external signed WebApp wire from the shared provider, logs in through the real WebApp verifier and Session creation, calls real Session.read, then checks current actual Session/Identity/ProviderBinding and exact pinned reviewer registry/policy/roles/scopes/time/epochs. It inserts only one disclosed initial reviewer ACTIVE factor using the accepted native credential-comparison codec and existing aggregate version CAS. It requires factor/proof/approval/project/authority/BYOB/outbox maps empty and preserves the entire remaining aggregate. It never writes owner enrollment/proof/approval/grants, replaces an aggregate, changes Session audience or opens a production constructor. Credential/cookie output has no Debug/Serialize/Clone and remains private. API/preconditions are in commit `6a330355`.

## Finite families and controls

| Family | Actual operations/assertions |
|---|---|
| webhook | Wrong secret must reach401/INVALID_WEBHOOK_SECRET; all mock mutation-method counters remain zero. |
| webapp_replay | Tampered hash, wrong MAC key and correctly signed stale input reach the actual WebApp guard. A separate foreign platform principal is a positive control; reordered no-cookie replay creates no second Session/Identity. The genuine OIDC owner tuple remains unclaimed before its source workflow. |
| oidc_trust | Actual S4 RSA signer provides bad signature/nonce/client inputs to real Core provider verification; current pinned issuer bytes are changed/revoked only in the disposable fixture, must deny, then restored and rechecked. |
| request_boundary | Actual committed Begin/cookie/status positive control; wrong Origin with correct Host, wrong CSRF/context cookie, missing cookie and foreign context fail without new authority/effects. Pilot testing routes404. |
| factor_review | Actual OIDC verify/issuer nomination/final bind/native restricted Session, native project/factor enrollment, current owner/reviewer cookies. Self/wrong executing reviewer, wrong reviewer credential, wrong owner challenge/credential and incomplete approval deny; actual independent reviewer approval and committed Tenant are positive controls. |
| byob_scope | Actual native resource/custody/stage/control/activation using returned IDs/versions and native factor/proof/independent approval. Foreign tenant/resource, stale version, actual missing provider rights, missing private credential and platform-token substitution deny. Protected private credential bytes are restored; no persisted rights or ready proofs are manufactured. |
| provider_outcome | Actual policy-authorized local queue -> Outbox -> adapter control requests; definite refusal vs ambiguous UNKNOWN. Each makes exactly one real mock mutation request; next actual worker tick leaves UNKNOWN and does not resend. This security control does not qualify an automatic event->policy producer. |
| secret_outputs | Public runtime metadata, failed HTTP output and bounded safe method/path/status/count summary are scanned for actual owner/reviewer/BYOB/platform/webhook/DB/cookie canaries; no raw request/header/JWT/cookie/credential output is logged. |

Rejected operations are checked against real repeatable-read READ ONLY observations of native aggregate digest, authority membership/grants/projects/outbox and actual Session/Identity/bootstrap context/admission/receipt counts. The effect observer follows actual operation -> effect -> last attempt references. No request or mock verdict asserts absence of authority or a persisted outcome. Hardware/FIDO/WebAuthn/phishing-resistance verification is not qualified; the inherited native verifier is a FUNCTIONAL_TEST credential-comparison model.

## Private executed-result agreement

S3's current `SecurityEvidence` reader matches the following closed shape at `WORK_DIR/security-result.json`, outside the deleted security subdirectory: schema `LIVE_ACT_SECURITY_RESULT_V1`, exact runner `source_commit`/`source_tree`, status `PASS`, tests_executed `1`, families exactly `webhook,webapp_replay,oidc_trust,request_boundary,factor_review,byob_scope,provider_outcome,secret_outputs`, release_core true, core_mode pilot, session_adapter false, cleanup_ok true, no_secret_leak true. Source pins are checked against actual Git HEAD/tree. The file is created fresh mode0600 only after every family and explicit cleanup succeed. No file currently exists as evidence; absent/stale/incomplete results must not supply functional PASS.

## Concrete current integration findings

- S4 `13451fce` still inserts a partial initial MFA aggregate/factor before login. Remove that insertion and call the published R1 helper after admitted Core startup, letting actual login initialize the full native default codec. Helper refuses to replace it or overwrite workflow results.
- S4 currently chooses `liveact-independent-bootstrap` while actual reviewer WebApp audience is the decimal platform bot ID; existing native review requires equal audience strings. Align legitimate configured input/typed source handling without rewriting Session or platform/independent-bootstrap lineage.
- S4 Core args shown in `13451fce` omit required `--byob-custody-root`; actual pilot startup refuses missing custody ports. Supply an owned trusted directory through the actual existing CLI.
- S1 worker authentication currently calls `begin_telegram_actor`; genuine reserved OIDC Tenant actors require actual native current-source Session handling. S2 removed the additional spelling check in its worker bridge.
- S2 live control currently derives external Telegram ID from subject spelling. It needs a genuine same-UOW ProviderBinding subject capability from S1; caller UID or fake actor metadata is forbidden. Exact requested seam is in `ae87306f`.
- The current shared mock mode API controls send outcome only. Missing-rights scenario requests `rights:false/true` and explicitly asserts the actual signed provider observation. S4 must implement/confirm that bounded external input; an ignored input fails the positive control and cannot count as missing-rights coverage.

These are concrete runtime/fixture dependencies and assertions, not permission or live-provider/reviewer-provisioning blockers. No guard is bypassed to make the suite pass.

## Validation / nonclaims

No runner or connected execution was started here. Earlier helper checkpoints compiled; after final entry connection exactly one necessary targeted compile is scheduled, with its exact outcome recorded in delivery commit body. Existing component crypto tests and historical suites are not repeated. Runtime/CI/GUI remain NOT_RUN until actual pinned execution. `production_ready=false`, `achieved_level=NONE`, `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, OBSERVED_ONLY, payments PROPOSED/disabled, F14/F17 deferred; external provider/reviewer provisioning PENDING and real Telegram GUI NOT_RUN.
