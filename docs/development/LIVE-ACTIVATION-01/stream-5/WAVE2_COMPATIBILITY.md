# Wave2 compatibility: Stream5 read-only baseline

## Current C06 example correction — ROOT-directed, NOT_RUN

This documentary correction supersedes the older fe84acd2 proposal below; no product inspection, tests/build/CI/runtime or audit was performed. ROOT supplies actual S2 implementation7fe7a60d, S1 live ingress4b1921e5 and S4 getUpdates mock141bf450. The inherited rules model requires **limitsVersion:2**, not1 (rules/model.rs:166 as identified by ROOT).

**Actual minimal C06 scenario:** provider `chat_member` update through actual BYOB getUpdates -> immutable `MODERATION_FACT` with `fact.kind=TELEGRAM_MEMBERSHIP_PRESENT` or `TELEGRAM_MEMBERSHIP_ABSENT`, `fact.count=1`, **no event.text** -> existing RuleSpec predicate on the selected membership fact -> one Restrict action with durationSeconds>=30 -> existing causal reservation/evaluation/atomic plan/outbox -> committed live adapter observation. Rule configuration uses **limitsVersion:2** and actual Tenant/resource/version inputs. Do not use MESSAGE/Contains text as the implemented example, and do not substitute ready inbox/input/plan/outbox/confirmed rows or a direct send for the operation under test.

**Current sole-editor routing from ROOT934+39ca:** S1 owns genuine ingress; **S2 owns orchestration** (including the existing rule/causal integration); S3 owns browser. S4 owns its shared fixture/getUpdates mock. The older suggestion of S1 orchestration and proposed unassigned path routing below is superseded by this published allocation, not an instruction to reopen ownership or another auditor loop.

C06 remains **NOT_RUN**. ROOT reports the7fe7a60d E0521 compile issue is known and being corrected by S2; this document neither repeats compilation nor claims a successful build or functional result. All live provisioning/real GUI nonclaims and FUNCTIONAL_TEST limits remain unchanged.

## Superseded historical C06 proposal (fe84acd2)

The following analysis is retained as historical source evidence only. Its MESSAGE/Contains/limitsVersion1 example and suggested ownership are superseded by the current membership/limitsVersion2 scenario above.

## C06 narrow RuleSpec -> causal atomic plan -> outbox seam

Read-only Base `fe84acd2a12b11628dc7121a9ff2ab169465c439`, tree `3ce4eb9b419a4c8970cb5ac2a665c95c41d25430`. No product edits, tests/CI/runtime, second audit or historical qualification. This concrete C06 gap supersedes any broader inference from the earlier positive C05 callsite readback: that readback did not prove event -> RuleSpec -> atomic outbox execution.

| Existing crate-private API / exact file:line | Reuse contract |
|---|---|
| `rules::syntax::parse_rule` -> `ValidatedRule`; `rules::model::RuleSpec` (`rules/model.rs:237`) | Real typed configuration: rule_id/tenant_id/resource_id/version/enabled/trigger/predicate/actions/limits_version/priority. `rules::service::apply(&mut IdentityUnitOfWork,&VerifiedActor,&command_dispatch::rules::Adapters,&mut LockedMfa,Request)->MfaResult<Outcome>` saves/reads/observes rules at service.rs:241. Save validates syntax+compilation and current resource/owner BindingManage authority; initial declared valid rule configuration is acceptable, not an already evaluated plan. |
| `rules::service::{resource,input}` (`rules/service.rs:159,209`) -> `ResolvedIngress` / `TrustedInput` | Must resolve current Tenant actor/UOW, owner+BindingManage, actual active resource/binding/custody epochs and immutable actual inbox event/digest/subject. Current implementation still uses SyntheticBotAdapter/MembershipSnapshot and `TrustedInput::from_saved(InputFixture)`; it is NOT a genuine message projection. |
| `rule_automation::bridge::resolve_source(&MfaState,&VerifiedActor,&IdentityUnitOfWork,&Adapters,rule_id:&str,version:&RuleVersion,input_id:&str,grant_id:&str,&DbUtc)->MfaResult<VerifiedEvaluationSource>` (`bridge.rs:130`) | Checks saved rule/input/current source, kill epoch and actual grant through `effect_outbox::authorization::for_creation`; freezes real AuthoritySnapshot. Its current probe intent is SyntheticModeration (line181), not permission to fake a live source. Grant ID is a current checked selector, never an authority constructor. |
| `rule_automation::service::apply(&mut IdentityUnitOfWork,&VerifiedActor,&Adapters,&mut LockedMfa,Request,Option<ledger::CommittedReservation>)->MfaResult<Outcome>` (`service.rs:217`) | E1 Reserve -> `ledger::reserve(&mut CausalState,&VerifiedEvaluationSource,&IdentityUnitOfWork,&DbUtc)` (`ledger.rs:208`). Persist whole LockedMfa/audit/receipt and commit E1 FIRST; release `Outcome.pending: PendingReservation` with matching actual kernel CommitReceipt, retain move-only CommittedReservation server-side by evaluation ID. E2 Complete TAKES it once; never reconstruct from client evaluation ID. |
| `bridge::compute(CommittedReservation,&MfaState,&VerifiedActor,&IdentityUnitOfWork,&Adapters,&DbUtc)->MeasuredEvaluation`; `settle_and_outbox(&mut MfaState,MeasuredEvaluation,&VerifiedActor,&IdentityUnitOfWork,&Adapters,&DbUtc)->MfaResult<model::Commit>` (`bridge.rs:241,349`) | compute validates current rule/input, uses SAME `rules::limits::Budget` for `evaluator::evaluate(&ValidatedRule,&TrustedInput,&mut Budget)->Result<bool,EvalError>` (evaluator.rs:283) and `plan::build_plan(&[RuleAction],matched,&mut Budget)->LimitResult<PreviewPlan>` (plan.rs:20), then budget.finish. PreviewPlan alone is not executable authority. E2 ledger::settle creates whole causal plan/items; per-item `for_automation_creation`+`creation::create` stages outbox in one candidate with root/evaluation/plan/item/rule/input and event-digest causation. Persist candidate+audit+receipt in same UOW; no partial direct effect insert. |
| Existing live execution (`effect_outbox/executor.rs:74,116,142–175,228`) | `PendingExecution::for_live_effect` -> release only after actual commit -> LiveExecutor::execute. Executor already maps `EffectIntent::AutomaticRule {action: RuleAction::Restrict{duration_seconds,..},..}` with duration>=30 to restrict_chat_member. Warn/Review are not supported live Telegram actions here; choose Restrict. Preserve current custody/rights/WorkerAdmission/kill/causation and Confirmed/TemporaryNonApplication/AmbiguousPossibleExecution semantics. |

**Actual wire forms today are fixture routes, not claimed production HTTP:** `command_dispatch::rules::COMMAND = dev18.fixture.rules.execute.v1`, payload `{op:"rules",command:{kind:"save",rule_json:"<closed RuleSpec JSON>"}}`; observe is `{op:"rules",command:{kind:"observe",source_event_id,fixture}}` and must NOT be relabeled as genuine ingress. `command_dispatch::automation::COMMAND = dev19.fixture.automation.execute.v1`, payload `{op:"automation",command:{kind:"reserve",rule_id,version,input_id,grant_id}}`, then `{op:"automation",command:{kind:"complete",evaluation_id}}`. RuleVersion is parsed from original JSON, not converted through an invented numeric/string convention. These are existing core selectors to reuse behind actual authenticated integration, not new live URLs or client-supplied actor/plan/authority fields.

**Finite concrete gaps to connect:** (1) genuine BYOB inbox -> immutable actual SavedInput/TrustedInput projection must replace fixture text/facts and synthetic adapter assumptions (`rules/shared.rs`, `rules/service.rs`, `rule_automation/bridge.rs`); S1 already handles ingress, no platform/start webhook substitute. (2) `rules::service`, causal ledger/bridge/service/shared and `authorization::for_automation_creation` are currently debug+dev07-isolated-harness gated (`rules/mod.rs`, `rule_automation/mod.rs`, `effect_outbox/authorization.rs:451`). Add a bounded genuine release path preserving all actual guards; do not simply expose fixture routes/constructors or create a new engine. (3) release orchestration must implement the existing E1 commit/release -> E2 measured atomic settle/persist -> committed live executor chain. workerreceive queue_* direct effect creation is not this chain.

**Ownership routing:** S1 owns current ingress/browser/worker integration; S2 owns live adapter/intent/custody execution in its registered files. The additional existing rules/shared/service/mod, rule_automation/{bridge,ledger,service,shared,mod} and effect_outbox/authorization paths above require ROOT's exact sole-editor registration if actually changed; this readback does not assign peer files or request another audit. S5 edits this document only. Reuse existing current Authority/Binding/UOW/CausalAdmission/Outbox, not fabricated grants or framework replacement.

**One minimal C06 scenario:** disclosed enabled MESSAGE RuleSpec for the actual Tenant/resource with predicate Contains(EventText,"blocked") and one Restrict{durationSeconds:30,dimension:sendMessages}; limitsVersion1 and valid version/priority via existing parser. Configuration may be a declared scenario input or saved through actual authorized save. Deliver a genuine mock Telegram BYOB message with text containing "blocked" from the target user through resolved current resource ingress; create the immutable input from that actual event, then E1 reserve/commit/release and E2 evaluate/atomic plan+outbox commit. Execute its actual AutomaticRule restriction through the live adapter against loopback Bot API, observe restrictChatMember and durable reconciliation. No ready inbox/input fixture text, evaluation/plan/outbox/confirmed row, direct send or direct workerreceive effect substitutes for the operation under test. Existing finite C06 failure observations can distinguish definite rejection/ambiguity without inventing a new qualification suite. C06 and all functional evidence remain NOT_RUN; external live provisioning PENDING; production_ready=false/achieved_level=NONE/OBSERVED_ONLY unchanged.

## Wave3 factor-contract correction — documentary checkpoint only

Base `562fefd2c44903fca05cb347f28159519db6075c` / tree `5b6c6ab19c5f5f2f7c255c4335ea2a46486b57c8`; product Wave2 `ffbeeb7de7b18e39ea7decd702c0598c5f621b00` / tree `f8abcaca0593c36fc92af824f0cc74bb26a9c4e6`. Read the published WAVE3_EXECUTION and runner contract only; unchanged product/D2/history was not rechecked. ROOT-reported normal release check on that product is separate from previous S5 exact-source evidence and is not a new S5 execution result.

Current accepted native FactorState complete/verify_credential verifies the challenge and compares credential_digest. It is an inherited FUNCTIONAL_TEST comparison model, not actual WebAuthn/FIDO hardware/phishing-resistant verification. Corrected Step6 in [WAVE3_MATRIX](WAVE3_MATRIX.md): exercise that actual API, owner enrollment, native proof and independent approval, with no new virtual authenticator/auth engine and no hardware/phishing-resistance PASS. Historical stronger wording below is not evidence that such verification exists.

Declared R1 preinstalled reviewer credential is initial trust only: it does not seed owner authority, candidate/Session/proof/approval/effect success or pre-approve any owner action. Actual supported credential checking and owner operations must run. Live provider and real reviewer provisioning remain PENDING; real Telegram/all real GUI evidence NOT_RUN. All functional results stay NOT_RUN until actual CI; the future simulated provider/browser boundary is separately labeled.

This first short checkpoint changes only the two owned Markdown files. Next finite compatibility/coverage readback uses actual S2 security/S3 functional/S4 two-path shared fixture publications when ROOT supplies them; no invented imports or exhaustive rejection expansion. No product edits, new code checks/tests/runtime, CI dispatch, independent audit or historical qualification.

## Connected positive-route compatibility — S1 edd59662

Read-only engineering API check, not an independent audit or functional qualification. Exact reviewed connected source: `edd5966201bba49b9081fde2e02c1a4cd4a1dc69`, tree `5c68348fea2dfc16307f37ef0168e99de8c718bb`; ROOT checkpoint `69ceeb63dec60fe29adaca20bcf75a6f96964a74`, tree `4d6a43896fb862f13b06b33e6f7dabd7703c4c65`. S1 source explicitly includes S2 native stage29f1114f and S3 signed root-ID/SDK f87bf398. Read relevant commit messages and bounded callsite windows only; no new build/tests/runtime/PG/audit, exhaustive negatives or historical review.

**Finding: no omitted call or incompatible ID/version/envelope was found in the selected positive backend route. Concrete gap list: empty within this scope.** This does not claim successful execution or general correctness. S1-reported normal check of edd59662 is separate from S5's earlier actual check of3f9377b7; no new S5 build evidence is created here.

All following file:line references are `crates/runtime/src/` at exact S1 edd59662:

| Positive handoff inspected | Actual matching call/selector/commit |
|---|---|
| Provider verification -> candidate reservation/sign/persist | `identity/bootstrap_service.rs:1103–1131`: real reserve_pending_candidate -> source.issue_candidate(authenticated, policy, actual assertion, context, pending) -> finish_candidate consumes the SAME pending and signed candidate ReceiptRecord. Context capability is refreshed after CAS; no guessed Locked input. |
| Nomination -> signed final bind | `identity/bootstrap_service.rs:1235–1255,1347–1381`: current scoped reviewer/provider joins -> source.issue_nomination -> persist_nomination; bind loads actual stored candidate/nomination, calls issue_final then bind_final. Flat bind result carries actual provider_assertion_receipt_id=final receipt ID and nomination_receipt_id=signed nomination ID plus policy audience. |
| Source refs -> native Session -> source consume | `core_ops/browser_session.rs:8540–8669`: audience/final/nomination request refs compared with current policy/pending stored rows; prepare_consume -> bind_bootstrap_source -> native()/retained genuine nomination+ingress -> resolve_bootstrap -> plan_bootstrap_establish -> write_bootstrap_session. SessionConsume IDs come from resolved actual provider/identity, bound nomination and native Session/receipt; SAME native completion feeds complete_consume. |
| Native completion -> matching commit -> cookies | `core_ops/browser_session.rs:8665–8700`, `identity/store.rs:384–400,2886`: commit_current_bootstrap_source(native, source_completion, current source/ingress/bound/service) invokes native commit guard path and confirms source completion against kernel receipt. Pending cookie release uses that receipt plus freshly loaded current source/Session; no JSON bearer or cookie-before-commit handoff found. |
| FIRST_OWNER native factors/proof/approval -> Tenant | `core_ops/management_ops.rs:7967–8218`: actual factors.verify_credential/begin/complete, native confirm/issue_proof/request_approval/decide_approval and trust.activate, not ready proof records. `core_ops/browser_session.rs:8823,8891–8916`: trust calls native activate_first_owner_and_admit; returned actual admission feeds plan_native_first_owner_tenant_transition/stage_native_first_owner_tenant_session in SAME UOW. SAME generated mutation receipt feeds apply_native_first_owner and write_op; only committed pending.release produces Tenant cookies/result flags. |
| Tenant -> real register/intake/stage/control/activation | `core_ops/browser_session.rs:4666–4798`: current actual cookie actor routes register/stage/activate to handle_live_* wrappers; SAME generated receipt goes to wrapper and write_op/commit. Wizard prepare commits before observe, then reauthenticates and completes observation in a new UOW. `core_ops/management_ops.rs:8546–8601`: live stage uses native Stage plan/apply and real custody receipt/version; output has actual binding ID/version and updated receipt_version. `:7758–7850`: activation checks actual evidence target/binding version, signed current control and native assurance, then registers real resource state. |

Concrete envelope/version compatibility: normal management responses are `{request_id,result,correlation_id}`. S2 live intake uses only `{resource_id,token,purpose:STAGE}`; native stage uses `{resource_id,custody_receipt_id,expected_receipt_version}` with outer expected_version=current resource version. Returned binding.version, receipt_version and resource_version are distinct values, not interchangeable constants. ROOT69ceeb63 `apps/mini-app/src/state/sessionContext.tsx:650–678` retains returned IDs/versions and checks resource/custody/bot associations before advancing. FIRST_OWNER uses its dedicated `{request_id,pre_session_context_ref,command}` endpoint and committed Tenant result; source protocol envelopes stay flat. No envelope substitution was found in these inspected handoffs.

S1 separately owns dedicated SDK CSP/COOP and bounded stored replay; S3 is implementing the real FIRST_OWNER UI against published HTTP. These active tasks were not duplicated or declared complete. Source/nomination cache restart limitations remain owner-tracked, not expanded into a second normative/history audit here. Next evidence is connected Wave3 execution at ROOT's exact designated source, not another abstract peer-interface blocker.

All functional criteria/provider/native/full-flow proof remain NOT_RUN by S5. Live provider and initial reviewer provisioning remain external PENDING, not required for this source review or a new engineering blocker. Prior exact normal-build/crypto evidence and production/payment nonclaims below remain unchanged.

Pinned connected source: [S1 browser/native callsites](https://github.com/Burn2288/Genezis-Platform/blob/edd5966201bba49b9081fde2e02c1a4cd4a1dc69/crates/runtime/src/core_ops/browser_session.rs), [S1 source protocol](https://github.com/Burn2288/Genezis-Platform/blob/edd5966201bba49b9081fde2e02c1a4cd4a1dc69/crates/runtime/src/identity/bootstrap_service.rs).

## Current read-only compatibility update — ROOT 02fa6b22

This section supersedes historical abstract peer-blocker/status statements below. Documentary inspection only: no new code, build, tests, audit, PG or Wave3 execution. Reviewed ROOT source `02fa6b2207782f71e6274d2429c7e30fcf37edec`, tree `94476f72f145db957351bbffe4129550fa57c2e6`; earlier exact review/build sources remain historical evidence, not coverage of this source. S5 own implementation/result4a206d4f and normal build source3f9377b7 are separate from this ROOT snapshot. UI053 is ROOT's supplied abbreviated component reference; UI state is reviewed through the exact ROOT snapshot rather than guessing its full SHA.

| Actual published boundary | Current compatibility/dependency statement |
|---|---|
| `identity::bootstrap_service::BootstrapRuntime::{begin,authenticate_context}` -> `AuthenticatedBootstrapContext::ensure_current` (S1 b8b92106; begin bc89c562; ROOT snapshot) | Real current cookie/CSRF/origin/policy/external head/readiness capability exists. No longer an abstract missing source input. Context references/selectors still cannot authorize a different context/UOW. |
| `identity::bootstrap_provider::{BootstrapProvider,VerifiedProviderAssertion}` and `bootstrap_policy::BootstrapPolicy` | Real RS256/JWKS/nonce/current-policy implementation; S3 stored-hash nonce API a5f26d7d is published. Test transport uses its actual isolated TLS override; policy identity/nonce/signature constraints stay checked. Before protected SQL, perform current selected-key revalidation; stored/restart continuation must not invent a verified assertion from decoded JSON. |
| `bootstrap_storage::{reserve_pending_candidate,PendingCandidate::admission,finish_candidate}` (9266c10e) -> `audience::bootstrap_source::issue_candidate` | Actual pre-sign SQL reservation closes the signing cycle. S5 requires `&PendingCandidate`; S1 must consume it with signed receipt through finish_candidate and matching audited commit. No invented Locked or pre-signed candidate fixture. |
| `bootstrap_storage::{prepare_consume,PendingConsume::{ensure_current,claim_source},complete_consume}` (662832cb) -> S5 `bind_bootstrap_source` | Real move-only outstanding obligation exists before native Session issuance. Factory claims once, retains token in BoundBootstrapSource; native() repeats current guards; into_pending() feeds actual native completion+same-TX consume. Structural dependency is resolved. |
| `bootstrap_storage::PendingConsume::bootstrap_nomination_id` and fixed private observer (S4 `737beb086c245a3a2df601ced81352a33396ae1f`) | Published fix now uses actual locked signed nomination ReceiptRecord.id, satisfying S5 fail-closed equality/Frozen auth192. Earlier fresh-ID blocker is resolved in this peer source. Observer recognizes only exact signed migration/catalogue shape. This later peer revision is distinct from ROOT02fa6b22 and was not newly compiled/tested by S5. Its reported old S5 OpaqueId compile error is superseded by S5 constructor fix+checked source3f9377b7; this does not establish a new combined observer build result. |
| S1 actual native writer/`SessionCompletion` -> S4 consume -> `SessionCommitGuard` | ROOT confirms S1 resumed against the published S5 factory and exact native completion interfaces. Concrete integration work is active; do not retain “unknown abstract peer API” as current blocker. Connected native issuance/consume/commit/cookie evidence remains NOT_RUN, not proof merely because APIs exist. |
| S1 `CurrentNativeStandardReviewTrust`, pilot `CR-14.assurance.establish/approve` -> S2 `apply_native_standard_assurance` (9c1f9748, integrated ROOT02fa6b22) | Current cookie actor, protected registry-selected distinct reviewer, legitimate existing factor and actual native factor/approval path are wired in source. Reviewer factor deployment selector identifies an existing credential, never enrollment/authority. Volatile cookie handles reverify actual cookies; opaque session_id/UID/role is not an actor or bearer. Actual factor/approval evidence is still NOT_RUN. |
| Pilot cookie/worker authentication of consumed IndependentBootstrap-derived Tenant Sessions (9c1f9748) | Source uses actual consume/native receipt+audit/provider/identity/session/current generation/policy joins; ordinary Session access/idle/hard deadlines stay distinct from expired short nomination authority. WebApp source remains separate; no subj-tg spelling/membership/role-to-Tenant shortcut. Restart/refresh/worker behavior remains to be demonstrated in connected fixtures. |
| S4 runner `run_live_activation_ci.py` + `.github/workflows/release-build-linux-x86_64.yml` | Existing published closed LIVE_ACT_ environment/marker/matrix contract is real. R2 provider, reviewer, signed migration and native fixture prerequisites must be bound by owners through actual published runner/test interfaces; this document adds no guessed variables, targets or synthetic ready outcomes. |

Evidence boundaries: normal Cargo1.85 locked/offline release check **exit0/43.70s** applies only to `3f9377b7ffaa6e1fa298d934c4a144240346da7b` / tree `b0b3fa36e4ac1b08d1361f23dc901465b494b23f`. Four receipt crypto tests passed on the earlier unchanged receipt component; neither result covers ROOT02fa6b22 + later737beb08 as a connected flow. B08_PROVIDER_IMPLEMENTATION=COMPONENTS_PUBLISHED_INTEGRATION_IN_PROGRESS; B08_PROVIDER_FUNCTIONAL_CI=NOT_RUN; provider/native/full-flow proof=NOT_RUN; LIVE_PROVIDER_PROVISIONING=PENDING; INITIAL_REVIEWER_LIVE_PROVISIONING=PENDING; TELEGRAM_LIVE_GUI=NOT_RUN. External live provisioning is not an engineering-CI blocker. No independent audit PASS or Wave2-final claim.

Current finite fixture plan is in [WAVE3_MATRIX](WAVE3_MATRIX.md). No additional history qualification/new tests are requested by this update. `production_ready=false`, `achieved_level=NONE`, `audit2=NOT_REQUIRED`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`, `OBSERVED_ONLY`, payments PROPOSED/disabled; F14/F17 deferred.

Pinned current sources: [ROOT Session/assurance source](https://github.com/Burn2288/Genezis-Platform/blob/02fa6b2207782f71e6274d2429c7e30fcf37edec/crates/runtime/src/core_ops/browser_session.rs), [ROOT runner contract](https://github.com/Burn2288/Genezis-Platform/blob/02fa6b2207782f71e6274d2429c7e30fcf37edec/docs/development/LIVE-ACTIVATION-01/run_live_activation_ci.py), [later S4 canonical nomination/observer](https://github.com/Burn2288/Genezis-Platform/blob/737beb086c245a3a2df601ced81352a33396ae1f/crates/runtime/src/identity/bootstrap_storage.rs).

## Historical checkpoint record (revision-specific)

Status: PARTIAL_WITH_EXPLICIT_BLOCKERS. This is source inspection and a review plan, not an independent audit PASS, compilation result, or functional qualification. No peer changes were merged; no build, runtime, browser, Telegram, VDS, or deployment action was performed.

## Exact reviewed revisions

- Product Base: `edb4bde7b6efaa964cfb805bd7b179bfbc45c5a7`; tree `bcc2d7468debfb34989db7359059ec1ae1b78fe1`.
- Instruction revision: `e2a0441ce270a191475a0992f48a083e519493e5`; tree `064e4b2bb86cc523b8efadb1389eecfad77bd027`. Its STREAM5_ENGINEER_PROMPT and CODEX_MIGRATION are instructions, not a product overlay. ROOT's direct delivery supersedes historical PREPARED_NOT_DELIVERED notes.
- API_SEAMS.md is identical between these two revisions (path-scoped git diff empty). Normative sections 5–8 define the integration and ten criteria. Frozen D2 is not modified or requalified.
- Historical product review remains Wave1 only. Later decisions and supplied partial inputs are recorded separately below; they do not establish an integrated Wave2 result. ROOT must provide exact integrated SHA/tree for delta review.

Only the two stream-5 Markdown paths are owned by this delivery. Physical Streams1–5 are the five existing executors; historical S1–S10 are responsibilities, not additional agents.

## Later normative update and partial inputs

Normative ROOT revision: `f0e2f70a4a6bef340c732b012a6eba34ffb79a98`; tree `634afe70603a31a3ec95d01358e4e83e710bfd01`. Read its API_SEAMS.md, OWNERSHIP.md and AUDITOR_OWNERSHIP_DISPOSITION_2026-12-10.md. Later approved entries supersede pending proposals retained below them in those documents. B01–B06 resolve ownership/coordination permission, not implementation acceptance or criterion PASS.

| ROOT-supplied partial input | Scope and evidence boundary |
|---|---|
| Stream1 transport `0d5d76bd7716385a4fe3dbb3a69130f2ae7b0517` | Partial transport/runtime capability input; not proof that typed identity/owner admission is complete. |
| Stream3 final reload fix `068e73c7caf9cce25d27cebe0babe2b7093f61a9`, ROOT merge `21f19d3309bc0bfab68cf48958c7ac4d0c076faf` | Published UI component accepted/merged by ROOT; not full integrated Wave2 runtime evidence. |
| Stream2 bridges `ea814d185ed2ea73a7f5084b3796d68d85a8c904` | Partial bridges; actual credential/provider/intent orchestration remains subject to B05+B06 implementation evidence. |
| Stream4 pipeline `4bdb704b` (ROOT-supplied abbreviated input) | Partial pipeline input; no runner targets/environment/CLI inferred from this reference. Bind tests only to actual published runner contract. |

These are supplied partial inputs, not newly reviewed product deltas in this documentary update. No build/runtime results are attributed to them.

Current required semantics for the later integration:

- Pilot initData TTL is **300 seconds**. Generic helper default86400 is not the pilot contract. Replay identity uses **verified signed contents**, invariant under equivalent URL encoding and pair order; a raw initData hash alone is insufficient.
- Configured `owner_telegram_user_id/1` match is mandatory. No first-visitor owner fallback. Owner admission uses existing identity/authority lifecycle, not fixture provenance or client JSON.
- Actual session credential is unpredictable/revocable and never returned as JSON bearer. Server-provided current opaque `session_id` is an identifier, not that bearer credential.
- Reload with a valid session restores it without repeating initData exchange. Pending bootstrap is an explicit server flag (`owner_bootstrap_required`), not inferred from a failed read or client role. Explicit bootstrap still needs CSRF and configured-owner admission.
- Canonical `GET /v2/runtime` returns nested JSON `capabilities.synthetic_personas`; documented alias is `/v2/runtime/capabilities`. Do not use `/v2/auth/runtime`, hostname or query parameters as mode authority. Missing/unknown capability response fails closed.
- Stream1 owns bounded identity additions: `identity/{audience,session,store}.rs`, `project_team/{authority_bridge,project}.rs`, plus current-session response in its existing browser_session.rs.
- Stream2 owns B05 call sites `byob/service.rs`, `core_ops/worker_bridge.rs`, and B06 `byob/{custody,rotation,mod}.rs`, `core_ops/management_ops.rs`, `effect_outbox/{runner,model}.rs`. Use actual current BYOB credentials via existing Custody/Authority/Binding/WorkerAdmission/UOW/CommitReceipt/Outbox. No platform-token substitution, raw-secret domain records/public artifacts, synthetic pilot fallback or SyntheticConfirmed-as-live. Execute outside SQL after commit; preserve honest UNKNOWN without automatic resend.
- Stream4 owns bounded packager correction. Criterion09 compares **two packaging runs with identical inputs**, stable timestamp and byte/checksum comparison. It does not require two full compiler builds or assert binary reproducibility. No actual VDS checks were run.

## Historical Wave1 seams and material gaps

All paths/evidence below are historical observations at the pinned Wave1 product Base. Routing reflects later approved ownership; code completion is NOT_RUN/unverified here. Required seams do not invent implemented Rust symbols.

| Boundary and actual paths/callables | Baseline evidence and incompatibility | Required seam / sole owner routing |
|---|---|---|
| `crates/runtime/src/core_ops/mod.rs`; sibling `telegram_auth.rs`, `telegram_bot_api.rs`, `telegram_platform_bot.rs`, `telegram_live_adapter.rs` | Wave1 files exist, but mod.rs does not declare the Telegram modules. Their source alone does not establish linked runtime availability. | Stream1 wires module declarations under ROOT coordination; compile visibility must be checked by integration owner. |
| `core_ops/telegram_auth.rs::verify_telegram_webapp_init_data` → `VerifiedTelegramWebAppUser`; `core_ops/http_server.rs::build_browser_request_meta` / `browser_session.rs::BrowserRequestMeta` | HTTP builds `expected_origin` as `http://{bound_addr}` (http_server.rs:811). No Telegram auth/owner-bootstrap routes occur in this Base HTTP source. Verified DTO alone is not session authority. | Stream1: server-owned public origin, pilot cookie policy, authenticated exchange, CSRF, single-owner bootstrap and server capabilities/current session projection; Stream3 consumes sanitized response. |
| `crates/runtime/src/identity/audience.rs::{ServerVerifiedSubject,TrustedSessionIngress,require_production_subject_source}` | `require_production_subject_source()` returns `Result<Infallible, AudienceError>` with `SourceUnavailable` (302–304); no live Telegram typed producer exists. Current session/owner admission cannot be assumed from a Telegram ID or browser JSON. | B01 assigns bounded typed identity/owner implementation to Stream1; completion still requires actual evidence before end-to-end acceptance. Do not bypass provenance with fixture constructors. |
| `core_ops/http_server.rs::handle_testing_endpoint`; `BrowserSessionService` | Testing handler checks ingress mode and session_adapter presence. No explicit synthetic-environment check here. Existing synthetic behavior is not proof of pilot 404 isolation. | Stream1: synthetic AND adapter gate; pilot must reject every testing route regardless of client parameters. |
| `apps/mini-app/src/bridge/telegram.ts`; `state/sessionContext.tsx`; `screens/EntryGate.tsx`; `api/client.ts::syntheticEntry` | Bridge exposes rawInitData as transport input; session context imports/calls syntheticEntry. No Telegram exchange/bootstrap call occurs in these session/client files. Persona-driven establish is not live admission. | Stream3: server exchange and capabilities, explicit bootstrap, reload/current-session recovery, outside-WebApp fail closed; no query-based pilot authority or initDataUnsafe authority. Runtime response contract owned by Stream1. |
| `core_ops/telegram_platform_bot.rs::{handle_webhook_request,verify_webhook_secret}` → HTTP webhook | Wave1 handler source does not install its HTTP route. | Stream1: route-id dispatch, wrong route 404 / wrong secret 401 before outbound, no browser CSRF on Telegram webhook. Mock request capture required later. |
| `core_ops/telegram_live_adapter.rs::{LiveBotRights::to_byob_rights,LiveControlProbeObservation,probe_byob_resource_control}` → `byob/resources.rs::SignedControlObservation`; `byob/service.rs::apply` | pub(crate) rights conversion exists, but it does not mint a signed observation. service.apply accepts SyntheticToken/SyntheticRoster and invokes ad.resources.observe at line757. Wizard completion cannot prove a live signed control observation. | Stream2 integrates probe→validated/signable observation using existing trust boundary. B05 now assigns `byob/service.rs` to Stream2; B06 covers actual custody and orchestration. Ownership blocker resolved; implementation evidence remains required. No unsigned or client-supplied rights admission. |
| `core_ops/telegram_live_adapter.rs::{LiveAdapterOutcome::to_executor_outcome,LiveEffectOutcome::executor_outcome,execute_and_reconcile_live_effect}` → `effect_outbox/executor.rs::AdapterOutcome`; `core_ops/worker_bridge.rs::run_effect_lifecycle` | pub(crate) outcome conversion exists. worker_bridge owns SyntheticExecutor, constructs fixture(), and lifecycle invokes synthetic execution (line1049 onward). Updating executor.rs alone cannot prove live worker dispatch. | B05 assigns worker_bridge to Stream2; B06 assigns canonical intents and live orchestration. Ownership blocker resolved; implementation evidence remains required. Preserve commit-before-network boundary and three outcomes; ambiguous must not grant success or permanent failure. |
| Assigned future artifact paths: `docs/development/LIVE-ACTIVATION-01/run_live_activation_ci.py`, `.github/workflows/release-build-linux-x86_64.yml`, `crates/runtime/tests/live_activation_security.rs`, `crates/runtime/tests/live_activation_functional.rs`, `docs/development/LIVE-ACTIVATION-01/live_activation_browser.mjs` | None of these named future artifacts exists in Base inventory. Their CLI/result schema is not an implemented interface at this revision. Existing functional-test-ci.yml remains protected. | Stream4 publishes actual runner CLI/targets/environment, tested source/tree, artifact paths, exit/result mapping, mock endpoint injection, lifecycle/cleanup; Wave3 Stream2 security and Stream3 functional/browser bind only after published Wave2. Do not invent imports into private pub(crate) APIs from external integration tests. |
| `scripts/release/package_linux_x86_64.sh` | line187 uses current UTC time; manifest line206 includes built_at_utc. Two otherwise equal builds can differ in bytes. No reproducibility claim is established by this inspection. | Stream4/ROOT: deterministic timestamp/input policy or explicit narrower artifact claim, then two identical-input packaging runs with byte/checksum comparison, without a binary reproducibility claim. Packager is read-only for Stream5. |

## Integration gates and ownership blockers

1. B01–B06 resolve ownership: Stream1 identity/owner, Stream2 actual live custody/calls/intents, Stream4 deterministic packager. Remaining gate is completed implementation and observable evidence, not further ownership permission.
2. Streams1/3 implement the current semantics above: canonical runtime capability JSON, opaque current session identifier, valid-session reload and explicit pending-bootstrap flag. Rust type names beyond existing code must be published by owners, not invented by this report.
3. Stream4 publishes runner contract; Stream2/3 tests use public product surfaces or explicitly owned in-crate test seams. External tests cannot import pub(crate) types directly.
4. ROOT supplies integrated Wave2 SHA/tree; Stream5 then reviews actual deltas against this baseline and the adjacent matrix. Present documents do not approve future code.

Delivery readiness is documentary only. Functional integration remains PARTIAL_WITH_EXPLICIT_BLOCKERS. `production_ready=false`, `achieved_level=NONE`, `audit2=NOT_REQUIRED`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`, `OBSERVED_ONLY`; payments PROPOSED/disabled. F14/F17 deferred, never PASS. No STANDARD/HIGH_PRODUCTION/DEV37 expansion.

## Pinned sources

- [docs/development/LIVE-ACTIVATION-01/API_SEAMS.md](https://github.com/Burn2288/Genezis-Platform/blob/edb4bde7b6efaa964cfb805bd7b179bfbc45c5a7/docs/development/LIVE-ACTIVATION-01/API_SEAMS.md)
- [crates/runtime/src/identity/audience.rs](https://github.com/Burn2288/Genezis-Platform/blob/edb4bde7b6efaa964cfb805bd7b179bfbc45c5a7/crates/runtime/src/identity/audience.rs)
- [crates/runtime/src/core_ops/http_server.rs](https://github.com/Burn2288/Genezis-Platform/blob/edb4bde7b6efaa964cfb805bd7b179bfbc45c5a7/crates/runtime/src/core_ops/http_server.rs)
- [crates/runtime/src/core_ops/telegram_live_adapter.rs](https://github.com/Burn2288/Genezis-Platform/blob/edb4bde7b6efaa964cfb805bd7b179bfbc45c5a7/crates/runtime/src/core_ops/telegram_live_adapter.rs)
- [crates/runtime/src/byob/service.rs](https://github.com/Burn2288/Genezis-Platform/blob/edb4bde7b6efaa964cfb805bd7b179bfbc45c5a7/crates/runtime/src/byob/service.rs)
- [crates/runtime/src/core_ops/worker_bridge.rs](https://github.com/Burn2288/Genezis-Platform/blob/edb4bde7b6efaa964cfb805bd7b179bfbc45c5a7/crates/runtime/src/core_ops/worker_bridge.rs)
- [scripts/release/package_linux_x86_64.sh](https://github.com/Burn2288/Genezis-Platform/blob/edb4bde7b6efaa964cfb805bd7b179bfbc45c5a7/scripts/release/package_linux_x86_64.sh)

## Pinned later normative sources

- [API_SEAMS.md](https://github.com/Burn2288/Genezis-Platform/blob/f0e2f70a4a6bef340c732b012a6eba34ffb79a98/docs/development/LIVE-ACTIVATION-01/API_SEAMS.md)
- [OWNERSHIP.md](https://github.com/Burn2288/Genezis-Platform/blob/f0e2f70a4a6bef340c732b012a6eba34ffb79a98/docs/development/LIVE-ACTIVATION-01/OWNERSHIP.md)
- [AUDITOR_OWNERSHIP_DISPOSITION_2026-12-10.md](https://github.com/Burn2288/Genezis-Platform/blob/f0e2f70a4a6bef340c732b012a6eba34ffb79a98/docs/development/LIVE-ACTIVATION-01/AUDITOR_OWNERSHIP_DISPOSITION_2026-12-10.md)

## Intermediate integrated Cargo check (NOT_FUNCTIONAL_PASS)

ROOT assigned a narrow ordinary Cargo check of published intermediate source `a2deaf3310daafbe00d4de898bb3235d0b39294e`, tree `b128cffa40574c6c0a8b405b5287bb83e3dc3de8`. This includes the ROOT-reported S1 login/current-actor bridge acc9a44c, S2 767b8982 and accepted S3/S4 components. Browser wizard/worker integration was still in progress: this is **not WAVE2_FINAL** or a full delta review.

Actual Linux command, from the exact source's normal workspace root:

```sh
CARGO_HOME=/workspace/dev01-s5-tools/cargo RUSTUP_HOME=/workspace/dev01-s5-tools/rustup CARGO_TARGET_DIR=/workspace/s5-live01-check-target /workspace/dev01-s5-tools/cargo/bin/cargo +1.85.0 check --locked --offline -p genezis-core --release
```

Result: exit **0**, `Finished release profile [optimized] target(s) in 59.11s`; Cargo `1.85.0 (d73d2caf9 2024-12-31)`. Warnings were emitted; this is not a warning-free claim. No compiler error/file-owner remediation is required by this run. Local full diagnostic log: `/tmp/s5-a2deaf33-cargo-check.log` (ephemeral, not a published artifact).

The initial complete temporary checkout exhausted disk space before the check. A separate detached sparse checkout at `/workspace/s5-live01-sparse-a2deaf33` materialized root manifests plus actual `apps`, `crates`, `vendor`, `migrations`; the ordinary Cargo graph was used without module-mount harness, replacement modules or manifest edits. Prior working copies were preserved. Initial setup attempts did not produce compiler results; the successful command above is the reported check. Source HEAD/tree matched the assigned revision and `git status --porcelain` was empty after the check. Target output is external to the checkout.

Scope is compile checking only: no linked release artifact, tests, runtime, browser, PG, Telegram or VDS validation. Every functional criterion remains NOT_RUN by S5; status **INTERMEDIATE_CHECK_OK / NOT_FUNCTIONAL_PASS**. ROOT must still provide exact final integrated Wave2 SHA/tree before final compatibility review. Historical no-build statements above describe the earlier documentary deliveries, not this later explicitly authorized check.

## Follow-up intermediate source 14cfa6e6: compile check and B07

Exact source `14cfa6e605b3f0e955cebcd50d240ab5e4f45104`, tree `5b93c92f8e7d5ea3ca59e3531e853c7d8504f0d6`. ROOT supplied new product deltas: S1 browser wizard/worker ports20759c90, literal-loopback server environment573b175f, pilot configured-effects startup/readinessc62bf899. The previous a2deaf33 check does not cover these deltas.

Ran the same ordinary workspace command as above, with Cargo1.85.0, `--locked --offline -p genezis-core --release`, same external target and existing sparse worktree advanced from clean detached HEAD to this exact revision. Result **exit0**, `Finished release profile [optimized] target(s) in 42.20s`, with warnings. Diagnostic log `/tmp/s5-14cfa6e6-cargo-check.log` is local/ephemeral. Source worktree remained clean; no product/manifests/dependencies/D2 changes, module harness, tests, runtime, PG or Telegram calls. **INTERMEDIATE_CHECK_OK / NOT_FUNCTIONAL_PASS**, not WAVE2_FINAL.

Narrow read-only seam observations at this revision:

- `core_ops/mod.rs` implements `PilotWorkerPorts::authenticate` for `BrowserSessionService`, returning `(IdentityUnitOfWork, VerifiedActor)` through `begin_telegram_actor`. `browser_session.rs:1975` authenticates the actual cookie and current Telegram session, then calls `into_verified_actor` in that UOW. This establishes source-level wiring, not successful runtime admission.
- `core_ops/http_server.rs::BrowserHttpConfig::from_server_environment` and loopback endpoint validation (line305) constrain the isolated endpoint; `core_ops/mod.rs::cli_serve` wires live management/worker ports and passes validated `static_config.external_effects_enabled()` into readiness/worker configuration. Neither route existence nor an effects flag proves C05/C06 execution.
- **B07 remains OPEN / C05 BLOCKED**: ROOT reports that the GlobalOwner Telegram session lacks the genuine Tenant transition. `byob/custody.rs::current_actor` (244–261) requires current Standard purpose, Tenant scope, matching tenant, same UOW and clock binding; otherwise `CustodyError::Denied`. A GlobalOwner actor alone cannot satisfy that custody gate. The new current-actor bridge does not by itself establish the missing authorized transition.
- ROOT has already submitted B07 to Chief9; disposition/implementation ownership must come through that coordination. S5 does not change code, infer a Tenant actor from a membership lookup, weaken scope checks, or claim C05 PASS. Actual tenant-context transition and later execution evidence remain required. B01–B06 approvals do not silently close B07.

The API_SEAMS handoff at this source also records the published S4 runner reference and strict fixture ownership prerequisites. No runner contract or fixture was executed here; this narrow task does not requalify them. All functional rows remain NOT_RUN by S5.

## B08 preliminary Frozen D2 trust-source review

Control source: `57628a134c1677f805b0e9494dca0c94f822672b`, tree `42b1d1339237cd550b2050a302d8b8981216e9b8`; Frozen D2 `docs/d2/v2` subtree verified as `edc8f929ceea476e7a3a269e6417b69d10247f5f`. Compared subtree with the local reviewed D2 (path-scoped diff empty). Narrow read-only normative review only; no tests, runtime, PG, product, D2 or secret changes. B08 conditions are supplied by ROOT, not asserted present in the older control-source disposition file.

**Conclusion: NORMATIVE_CONFLICT for the proposed zero-factor reviewer enrollment chain as currently specified; the deployment reviewer trust source itself is COMPATIBLE.** Do not interpret this as a requirement for an infinite reviewer chain or two additional reviewers. Frozen D2 does not require independent approval of the deployment registry's initial provisioning in the cited contracts. It does require actual independent phishing-resistant review of the owner and a valid enrollment admission, neither of which follows from a configured Telegram ID alone.

Exact normative basis (line numbers at control source, unchanged frozen subtree):

| Frozen D2 path:line | Exact rule / consequence |
|---|---|
| `BUILD_RUN_CONFIG.md:109` | “trusted_issuer_registry_ref and trusted_reviewer_registry_ref resolve private immutable versioned registries”; “These registries are MOD-02 trust roots only, never tenant grants.” Thus a deployment-provisioned initial reviewer trust entry is allowed, but not a GlobalOwner/OP/tenant-admin grant. |
| `14_OPERATIONS.md:125` | “Provision ... current verifier/nomination issuer roles/scopes/keys and distinct reviewer registry through trusted deployment input”; incomplete policy “never creates a new issuer/root or skips review.” A secret ID may select the verified person but does not replace the versioned registry/policy/issuer inputs. |
| `08_CONTRACTS.md:34` | “Trust anchor — versioned deployment reviewer registry ... reviewer subject refs/permissions и независимым phishing-resistant factor.” Registry membership is not proof of completed factor verification or owner review. |
| `12_AUTH_PRIVACY.md:15` | “Selected bootstrap is verified nominee plus ONE independent authorized phishing-resistant reviewer, with nomination issued by installed trusted service.” This is two verified actors, explicitly not a claim about physical human count. |
| `12_AUTH_PRIVACY.md:188` | Assigned reviewer must have current Approver + BootstrapControlReviewer/deployment/audience scopes and identity distinct from nominee; “If no eligible reviewer exists, deny issuance”; assignment is not completed review. No placeholder/self review is allowed. |
| `12_AUTH_PRIVACY.md:166,190` | Current authenticated installed BootstrapNominationIssuer with exact deployment/audience/key scopes issues the addressed nomination; signing service “does not manufacture that review.” Configured reviewer cannot silently become nomination issuer. |
| `12_AUTH_PRIVACY.md:23–25` | FIRST_FACTOR needs independently reviewed bootstrap permit before enrollment.begin; actual WebAuthn registration completes enrollment. This is the nominated subject/project path, not a reviewer-only config exception. |
| `12_AUTH_PRIVACY.md:48,55` | Exactly one of FIRST_FACTOR / INVITED_FIRST_FACTOR / ADDITIONAL / RECOVERY admission sources; ADDITIONAL needs existing fresh strong proof; RECOVERY needs completed two-reviewer recovery. |
| `schemas/CR-14.assurance.factor.enrollment.begin.v1.schema.json:35–103` | Closed admission oneOf: FIRST_FACTOR + bootstrap_permit_id (41–53), ADDITIONAL (59), RECOVERY + recovery_authorization_id (71–83), INVITED_FIRST_FACTOR + invited_permit_id (89–101). No INITIAL_CONFIGURED_REVIEWER source exists. |
| `12_AUTH_PRIVACY.md:35–37` | INVITED_FIRST_FACTOR requires an addressed invitation/owner-transfer parent, ACTIVE tenant and current independent approval; it cannot be fabricated to bootstrap an otherwise empty installation. |

Concrete unresolved step: `bootstrap_reviewer_telegram_user_id/1` (distinct from configured owner) → verified identity/current own session is not, by itself, any of the four admitted sources for that reviewer's first local factor. Calling the normal enrollment API with no permit/proof, inventing a permit/nomination, or labeling config trust as completed independent review conflicts with the exact source union above. Real WebAuthn registration after such a bypass would not retrospectively make enrollment admission valid. This is a normative admission gap, not an industrial qualification request or a compiler finding.

Minimal decision for Chief9/ROOT: either (1) use the already provisioned current registry reviewer with a genuinely established phishing-resistant credential and legitimate session/admission provenance, then perform the actual independent owner review; no extra owner/tenant/OP rights are implied; or (2) if B08 specifically requires a zero-factor reviewer to enroll solely from server configuration, explicitly reconcile that narrowly scoped initial-reviewer enrollment source with the frozen closed admission contracts before implementation. This report does not authorize or modify D2, add a new source, or demand extra historical qualification. Until the source is identified or reconciled, keep B08 reviewer enrollment blocked and owner activation/C05 NOT_RUN/BLOCKED. No self-review, fake factor, membership authority or configuration-to-privilege shortcut.

Pinned evidence: [Frozen D2 auth](https://github.com/Burn2288/Genezis-Platform/blob/57628a134c1677f805b0e9494dca0c94f822672b/docs/d2/v2/12_AUTH_PRIVACY.md), [trust roots](https://github.com/Burn2288/Genezis-Platform/blob/57628a134c1677f805b0e9494dca0c94f822672b/docs/d2/v2/BUILD_RUN_CONFIG.md), [closed enrollment admission](https://github.com/Burn2288/Genezis-Platform/blob/57628a134c1677f805b0e9494dca0c94f822672b/docs/d2/v2/schemas/CR-14.assurance.factor.enrollment.begin.v1.schema.json).

## B08-R2 Stream5 initial typed interface checkpoint

Implementation Base `eded8ba7019ae08171340a992a828be7a383f6e6`, tree `492d44a27c7a289191ee2681a7100d9cac491272`; existing branch advanced by ordinary fast-forward merge. Sole new code paths: identity/bootstrap_receipts.rs and identity/bootstrap_source.rs (audience child declared by S1). R1 resolves initial reviewer as external preinstalled input, R2 permits full source chain; historical conflict is not a functional PASS.

Concrete receipt API being implemented at `crate::identity::bootstrap_receipts`:

```rust
pub(crate) enum ReceiptError { Shape, Signature, Expired, Binding, Trust }
pub(crate) struct VerifiedTelegramCandidateReceipt; // exact closed wire shape, not authority
pub(crate) struct BootstrapNominationSourceReceipt; // exact closed wire shape, not authority
pub(crate) struct VerifiedTelegramBootstrapReceipt; // exact closed wire shape, not authority
pub(crate) fn parse_candidate(bytes: &[u8]) -> Result<VerifiedTelegramCandidateReceipt, ReceiptError>;
pub(crate) fn parse_nomination(bytes: &[u8]) -> Result<BootstrapNominationSourceReceipt, ReceiptError>;
pub(crate) fn parse_final(bytes: &[u8]) -> Result<VerifiedTelegramBootstrapReceipt, ReceiptError>;
pub(crate) fn nomination_digest(receipt: &BootstrapNominationSourceReceipt) -> Result<[u8;32], ReceiptError>;
```

Wire structs have no authority constructor: strict duplicate/unknown fields, required null identity_link_receipt_id, safe integral numerics, bounded strings, exact constants, canonical base64url signature, UTC/time and lowercase digest validation. Purpose-separated Ed25519 verification signs `{body,protected}` with signature omitted from body, NUL domain and RFC8785. Crypto validity alone never mints BoundBootstrapSubject.

Required peer contract before the final source API can be made concrete: S3 supplies sealed VerifiedProviderAssertion plus validated current policy/registries, including actual issuer key+role+deployment/audience scopes and deterministic eligible distinct reviewer; S4 supplies a non-publicly constructible locked current context/admission/reservation/receipt capability tied to the actual same IdentityUnitOfWork, provider replay/identity epochs/auth_generation/privacy/readiness and committed consume/CAS lineage. Please relay exact published import paths/accessors for these types; do not construct substitutes. S1 declares `bootstrap_receipts` as identity sibling and `bootstrap_source` as audience child using path attribute. Source factory will take these sealed peer objects by reference, not JSON/role booleans. Current policy/storage recheck at bind/consume remains mandatory; Arc lifetime is not a DB freshness proof.

Implementation/CI/live provisioning/initial reviewer/GUI states remain separate PENDING/NOT_RUN. No new module is claimed compiled before S1 declares it in the actual graph. Next checkpoint supplies implemented receipt crypto; source factory follows exact peer APIs, with no visibility widening in audience.rs.

### R2 receipt and provider-lineage implementation checkpoints

`078eba28` publishes actual closed receipt code; `d34775be` adds the audience-child provider-lineage gate against S3 checkpoint75594167. Exact added source API:

```rust
pub(crate) fn verify_chain(candidate: VerifiedTelegramCandidateReceipt,
    nomination: BootstrapNominationSourceReceipt, final_receipt: VerifiedTelegramBootstrapReceipt,
    verifier_key: &ed25519_dalek::VerifyingKey, nomination_key: &ed25519_dalek::VerifyingKey,
    now: chrono::DateTime<chrono::Utc>) -> Result<VerifiedReceiptChain, ReceiptError>;
pub(crate) fn check_provider_lineage<'a>(chain: &'a VerifiedReceiptChain,
    policy: &'a BootstrapPolicy, assertion: &'a VerifiedProviderAssertion,
    now: chrono::DateTime<chrono::Utc>) -> Result<ProviderReceiptLineage<'a>, ReceiptError>;
```

VerifiedReceiptChain is explicitly cryptographic evidence, not current key trust or Session authority. ProviderReceiptLineage borrows the actual sealed policy/provider objects and checks policy version/hash/issuer metadata, provider identity/nonce/MAC/time and registry lineage. It is not BoundBootstrapSubject. Source issuance/final authority remains IN_PROGRESS pending published S4 locked proof APIs and S3 current key/reviewer/sign accessors; no dummy authority constructor is supplied. Independent verifier/nomination roles remain checked by their actual current scopes, not by requiring unrelated issuer IDs to differ; reviewer must be independently eligible/distinct from owner and nomination issuer as required by the actual registry/service identity.

Targeted tests authored inside the new receipt module cover valid/tampered/wrong-key/wrong-purpose Ed25519, duplicate/unknown/missing-null/unsafe-integer inputs, reviewer-bound nomination digest, whole-chain success, expiry and signed context rebinding. They are NOT_RUN until the actual combined module graph is published by ROOT/S1. rustfmt edition2024 and git diff --check pass; no standalone/mount harness result or old normalCargo result is attributed to these new files.

### R2 issuance/current-source dependency handoff

Checkpoint68093cc8 implements same-UOW `check_locked_lineage(ProviderReceiptLineage, LockedReceiptInputs, &IdentityUnitOfWork, &DbUtc) -> Result<LockedReceiptLineage, ReceiptError>` against actual S4 e01ec7cb Locked<T>/row/matches APIs. It checks BOUND context/admission/three stored signed receipt bodies+digests, source/provider/policy/reviewer linkage and expiry. LockedReceiptLineage remains explicitly non-authoritative.

Checkpoint1c64c159 implements receipt issuance against actual S3 a03bc32f current signing_issuer/with_signing_key/reviewer APIs:

```rust
issue_candidate(&BootstrapPolicy, &VerifiedProviderAssertion,
    &Locked<ContextRow>, &Locked<AdmissionRow>, &IdentityUnitOfWork, &DbUtc)
    -> Result<VerifiedTelegramCandidateReceipt, ReceiptError>;
issue_nomination(&BootstrapPolicy, &VerifiedTelegramCandidateReceipt,
    &Locked<ContextRow>, &Locked<AdmissionRow>, &Locked<ReceiptRecord>,
    &IdentityUnitOfWork, &DbUtc) -> Result<BootstrapNominationSourceReceipt, ReceiptError>;
issue_final(&BootstrapPolicy, &VerifiedTelegramCandidateReceipt, &BootstrapNominationSourceReceipt,
    &Locked<ContextRow>, &Locked<AdmissionRow>, &Locked<ReceiptRecord>, &Locked<ReceiptRecord>,
    &IdentityUnitOfWork, &DbUtc) -> Result<VerifiedTelegramBootstrapReceipt, ReceiptError>;
```

All live signing is private to this source component and takes sealed policy/current keys plus actual locked rows; no raw signing public API, caller-selected project/reviewer or claimed identity constructs authority. Candidate binds actual provider assertion; nomination selects the current scoped distinct reviewer and generates one addressed project; final verifies persisted immutable candidate/nomination. Service must persist each via exact current CAS and return only matching committed outcomes, never an uncommitted fresh receipt as delivered result. Existing stored nomination replay must return the old signed nomination, not call issuance again. Crypto/current key re-verification of all signatures is included in provider-lineage checking.

**Single remaining consolidated coordination dependency for the final closed source factory:** published S1/S4 typed current-source capability/API that proves (a) actual private context-cookie+CSRF authentication, (b) locked current provider tuple reservation/current identity and epoch for CREATE_RESERVED or EXISTING_EXACT_BINDING, (c) current external normal readiness/auth_generation/privacy/schema gate, and (d) current CAS/consume lineage and the same primary UOW binding. S4 e01ec7cb exposes actual Context/Admission locks and SchemaGate, but explicitly not those missing authority checks; S1 aa1b8331 exposes selectors, not a validated current-source gate. S3 current policy/provider inputs and receipt crypto are now concrete. Required final factory input must be non-publicly constructible from booleans/IDs/row DTOs and must provide actual current check plus transaction binding, not merely Arc metadata. ROOT should relay the exact S1/S4 import/accessors after publication; S5 can then complete native BoundBootstrapSubject/TrustedSessionIngress production inside the audience child without widening parent visibility. This is a peer engineering dependency, not missing live provider/reviewer provisioning or a request for user approval/new ownership.

No substitute factory is supplied while that prerequisite is absent. Thus source component remains **PARTIAL_WITH_EXPLICIT_BLOCKERS**, not helper-only whole READY. Targeted tests are authored but NOT_RUN; published combined source with actual module graph/current peers is required before normal integrated Cargo and focused crypto/source tests. Product-component code changes are limited to the two explicitly owned new Rust files; documentation to the two owned Markdown files. Frozen D2, manifests/dependencies/vendor, SecretResolver, historical tests/migrations and protected CI remain unchanged.

### S1 actual authenticated capability integration checkpoint

Consumed exact S1 b8b921069595b27b535baf04245e0255655dd249 API (and ROOT-reported begin bc89c562, stored-hash nonce S3 a5f26d7d). S1 `bootstrap_service::AuthenticatedBootstrapContext` is genuine, nonserde/nonclone, constructed by actual cookie/CSRF/origin/current policy+head/readiness checks. All three issuance functions now take `&AuthenticatedBootstrapContext` as their first argument and call `ensure_current(uow,clock,locked_context,policy)` before signing; this repeats current context/UOW/policy/head/generation/readiness/privacy checks rather than trusting row metadata.

New actual preparation API in `audience::bootstrap_source`:

```rust
prepare_bound_source<'a>(&'a AuthenticatedBootstrapContext, LockedReceiptLineage<'a>,
    &bootstrap_storage::ProviderIdentityLock, &bootstrap_storage::SchemaGate,
    &IdentityUnitOfWork, &DbUtc) -> Result<PreparedBootstrapSource<'a>,ReceiptError>;
PreparedBootstrapSource::ensure_current(&self,&IdentityUnitOfWork,&DbUtc) -> Result<(),ReceiptError>;
```

This joins S1 current authenticated capability, current S3 chain/policy/provider and actual S4 same-UOW tuple/identity/schema locks; exact reuse checks actual established identity, verified provider, epochs and stored binding version. Preparation exposes only selectors/digest/current check, no native authority accessor. A Bound->native Session->same-TX consume must remain one closed transaction with pending consume obligation registered before native authority escapes.

**Exact remaining S4 API requirement:** (1) create a same-UOW pending admission+identity reservation first, before candidate signing; lend its actual locked admission to issuance, then atomically persist signed candidate+replay and advance context CAS; no request to invent Locked<AdmissionRow>. (2) register a move-only pending-consume capability before releasing native BoundBootstrapSubject/TrustedSessionIngress; it must carry same UOW/context/admission/final-receipt digest/identity+epoch and an outstanding native completion obligation, have a current check against the actual locks, and be finishable only with actual native SessionCompletion plus matching identity/provider/nomination/Session/MutationReceipt joins. Unfinished/drop/error must make commit impossible. Please relay the exact published type/method import names rather than treating this requirement as an invented implemented API. Current S4 1c5c5e7f reserve_candidate still requires the signed candidate and therefore cannot feed the pre-sign locked admission; complete_consume is post-native only. S4 is already assigned this split; no additional auditor permission is requested.

Normal integrated check and focused tests remain NOT_RUN for this checkpoint; preparation is not final authority/whole READY.

### Actual pending-candidate/current graph checkpoint

Ordinarily merged ROOT graph `8f9353b11f4626a2945078646579756d9d74d0c9` (tree `52b6fdb8f944e6158290473dbc158aacec0acd3e`) and the specifically supplied actual S4 candidate dependency `9266c10ef5c82a7848eab06ae9da2b1078b7e819`, preserving branch/history. These merge imports are peer code, not Stream5 edits.

Owned source commit `871f1176591241dca45b49f750ff22632b00ccdc` / tree `cbedf41b9577c8e9217623867eb3c227bf1b3df8` narrows `issue_candidate` admission parameter to `&bootstrap_storage::PendingCandidate`; only pending.admission() actual inserted SQL reservation can feed signing. Normal actual module graph check `cargo +1.85.0 check --locked --offline -p genezis-core --release` exited0 in41.40s (warnings). This supersedes NOT_RUN only for compilation at this specific product source, not functional criteria or later deltas. Source5e620a48 additionally verifies predecessor signatures before final signing; necessary follow-up check pending at this checkpoint. Four targeted new receipt tests are compiling through ordinary Cargo library test filter; no historical tests/runtime/PG are requested or executed.

New actual S4 pending-consume `662832cbd462592de4807b6ee3a14db6c0db06b6` publishes prepare_consume / PendingConsume getters / ensure_current / claim_source and completion obligation. The structural API requirement is now concrete. Exact correctness issue to resolve before a successful final factory: `PendingConsume::bootstrap_nomination_id` is freshly allocated, whereas Frozen `12_AUTH_PRIVACY.md:192` says “BootstrapNomination.id is the service-generated nomination_receipt_id”. Final source must retain that signed ID, not manufacture a different native nomination. S5 will require equality with verified nomination.receipt_id; ROOT/S4 should use that actual stored signed ID in the capability. This is a bounded implementation correction in existing S4 scope, not a normative exception or another auditor loop.

### Actual pending-consume native factory and validation result

Published actual S4 PendingConsume662832cb is integrated by ordinary merge (alongside its successor ffcf4fdd, including peer-owned signed migration runtime code; none of those peer files was edited by S5). The previous missing-capability requirement is resolved structurally. The remaining signed nomination ID mismatch below is a concrete implementation correction, not missing ownership/provisioning.

Actual owned native source API (`identity::audience::bootstrap_source`):

```rust
bind_bootstrap_source(pending: bootstrap_storage::PendingConsume,
    authenticated: &AuthenticatedBootstrapContext, policy: &BootstrapPolicy,
    assertion: &VerifiedProviderAssertion, context: &Locked<ContextRow>,
    admission: &Locked<AdmissionRow>, schema: &bootstrap_storage::SchemaGate,
    uow: &mut IdentityUnitOfWork, clock: &DbUtc)
    -> Result<BoundBootstrapSource, ReceiptError>;
BoundBootstrapSource::native(&self, &IdentityUnitOfWork, &DbUtc,
    &Locked<ContextRow>, &Locked<AdmissionRow>, &AuthenticatedBootstrapContext,
    &BootstrapPolicy) -> Result<(&BoundBootstrapSubject, &TrustedSessionIngress), ReceiptError>;
BoundBootstrapSource::into_pending(self) -> bootstrap_storage::PendingConsume;
```

Factory checks actual pending/current context, current cryptographic candidate/nomination/final chain, scoped issuer/reviewer keys, provider/reservation/identity epoch/version/schema/UOW lineage, then calls the real move-only pending.claim_source exactly once. Native Bound/ingress are private, nonserde/nonclone and borrowable only through repeated current checks. The independent-bootstrap audience lineage is built directly inside its permitted audience child, never via fixture authority, WebApp cookie, client role or membership. Existing TelegramPlatform provenance denotes the genuinely verified Telegram provider, while Lineage::IndependentBootstrap (not Application/telegram-platform-binding) binds the distinct source/policy. S1 must retain genuine source-specific native guards rather than opening historical fixture arms.

The returned wrapper retains the outstanding native consume obligation. Native Session writer -> actual SessionCompletion -> wrapper.into_pending() -> S4 complete_consume -> matching native SessionCommitGuard/primary commit is the required service sequence; cookie/CSRF delivery only after that matching commit. No successful factory/crypto check alone permits commit or owner capability. S3 selected provider-key/JWKS revalidation must occur before SQL locks; factory does no network and does not replace that service step. Stored/restart key revalidation and the connected service route remain integration evidence to be supplied by owners, not claimed executed here.

Actual verification:

- Ordinary Cargo1.85.0 `check --locked --offline -p genezis-core --release` on committed source `3f9377b7ffaa6e1fa298d934c4a144240346da7b`, tree `b0b3fa36e4ac1b08d1361f23dc901465b494b23f`: **exit0, 43.70s**, warnings. All new modules are mounted in the real S1 graph; no replacement module/harness. Two intermediate factory check failures E0277 were owned OpaqueId constructor mistakes, corrected using the actual `OpaqueId::try_from(String)` API before this successful check. Local final log `/tmp/s5-final-factory-owned-check.log` is ephemeral, not a published CI artifact.
- Normal Cargo1.85.0 `test --locked --offline -p genezis-runtime --lib --release identity::bootstrap_receipts::tests`, with CARGO_BUILD_JOBS=1, on the receipt code at5e620a48: **exit0; 4 passed, 0 failed, 682 filtered out**. Library test compilation10m44s, test execution0.00s. Only new duplicate/shape/numeric, domain/key/tamper signature, reviewer digest and chain/rebind/expiry tests ran. These tests do not execute the later native factory, PG, browser, provider or historical suites. Receipts code is unchanged by later factory fixes. Local log `/tmp/s5-receipt-tests.log` is ephemeral.
- Same installed CARGO_HOME/RUSTUP_HOME/external target paths as earlier actual checks; rustfmt edition2024, diff/owned-path/protected-subtree checks recorded in delivery. No dependencies/manifests/locks/vendor/D2/SecretResolver/historical tests or migrations edited by S5.

**PARTIAL_WITH_EXPLICIT_BLOCKERS** remains: actual S4 prepare_consume662832cb/ffcf4fdd still sets bootstrap_nomination_id=fresh_id() at bootstrap_storage.rs:1764. Factory deliberately rejects it unless equal to verified signed nomination.receipt_id (Frozen auth192). ROOT/S4 should preserve that signed ID, then S1 connect the actual Bound -> native Session -> same-TX consume+SessionCommitGuard path. Functional criteria, real provider/browser/native lifecycle and migration application are NOT_RUN by S5. This is implemented and compile-checked source code with focused crypto evidence, not helper-only whole READY or independent audit PASS.
