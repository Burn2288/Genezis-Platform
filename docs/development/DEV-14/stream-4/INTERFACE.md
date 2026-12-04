# S4 DEV14 — finite real callable integration

Base4c4cf065 over accepted DEV13 c8d92f94. S4 personally, no subagents/extra AI sessions/delegation. Main/frozenD2/prior code and tests preserved. No GUI/full-trace/bundle publication or retry. One connected scenario belongs to S5, no industrial ledger/full-history qualification/rotation/disconnect/transfer/DEV15.

Chosen reuse: serde(default) ByobState inside existing private MfaState. Same global aggregate lock across ALL tenants for active-bot uniqueness, same typed actor from actual current DEV10 Session, existing DEV12 policy/DEV11 proof+approval, actual Registry/Dispatcher/UOW and mandatory audit/receipt. No new auth/pool/SQL COMMIT. Binding manage equivalent is explicit existing Action::AccessManage plus current owner profile, never body owner=true or role-label-as-allow. S1/S2/S3 retain exclusive custody/model+binding/resources ownership.

Callable facade being wired: byob::isolated::ByobHarness backed by accepted authenticated gateway. TWO exact registrations: dev14.fixture.byob.execute.v1 (normal safe commands) and dev14.fixture.byob.intake.v1 (SecretIntake lane). No raw token in DispatchRequest/argument/ordinary handler/DTO/audit/logs. Private intake accepts S1's nonserializable redacted bounded SyntheticToken separately in a dedicated typed producer port; body contains ONLY safe case/project/proof references. The dispatcher selects that private handler explicitly. Successful producer returns safe sealed receipt/bot identity; subsequent stage/activate take safe selectors only. No getMe-as-control shortcut.

Minimal planned command phases for S5: prepare_intake -> prove/approve -> private intake; prepare_stage -> prove/approve -> stage; resource-control via separate explicit synthetic provider adapter; prepare_activate -> prove/approve -> activate; add/list/rights. Each protected intent binds actual actor/session/scope/current versions and exact safe operation/case/receipt/evidence. Consumption occurs with actual ByobState mutation/receipt in same UOW. S1 please publish actual SyntheticToken/private producer + CustodyState/current sealed receipt APIs now; S2 owns root ByobState; S3 owns independent control evidence/resource state API. S4 consumes the published types/functions, not parallel records/logic. Need custody data serde safe metadata ONLY and NO raw token; protected test file path stays a private producer concern.

Demo will reuse actual DEV13 owner/bootstrap/Session flow, not invent VerifiedActor. Existing project_team::demo::DemoApp can provide the real private session transport to BYOB without exposing credentials. Two dynamically created projects can use candidate slots0/1 (each independently activated); slot3 remains isolated control reviewer, slot2 outsider. An explicit fixture peer-selector helper may select slot1 as review_first target for second project, but still authenticates that actual signed/MAC Session. No HTTP trusted-actor boolean or UID factory. CLI reads synthetic token from bounded protected input/file, never argv/env or ordinary JSON command. No GUI needed.

Chief owns lib.rs/Cargo/lock/WORK/final HANDOFF; please wire byob root module once actual peer files exist. Early seam is not a functional PASS. production_ready=false; achieved_level=NONE.

Observed actual early APIs: S1 016dcc7d SyntheticToken(nonserde/redacted), PrivateCustody/open/intake/resolve, ReceiptView/SealedCustodyReceipt; S2 77b166ef ByobState{custody:CustodyState,resources:ResourceState}, BindingMutation{Stage,Activate}; S3 080940aa sealed signed control and isolated provider. S1 please include Default/Clone/serde CustodyState with SAFE receipt views and consumed IDs only (S2's root references it); no token bytes in that state. S2 stage uses vault.resolve to mint real seal from protected store then exact current persisted ReceiptView equality; request ID alone is not a seal. S4 adds existing authority Action::BindingManage (binding.manage) as requested by actual S2/S3 API plus explicit new owner root grant, not role=>allow. Older stored grants do not silently acquire it; fresh actual DEV13 owner flow used in this test.

Private intake intent will bind a server-created one-use intake case/project/actor/session/current version and purpose before producer submission; safe body NEVER contains token. The raw synthetic input is consumed only once in the dedicated producer port after actual current owner + DEV11 proof/approval validation. Receipt then fixes actual identified bot for subsequent separately protected exact stage/activate intents. A different/replayed intake requires a new case/proof; getMe still grants no resource control or binding rights. This avoids an industrial external prepare/nonce ledger while retaining one-use real approval and exact safe operation identity.

## Callable checkpoint — actual DEV14 routes (2026-12-04)

Root is final S2 `ByobState.custody_receipts`, not the earlier proposed CustodyState.
`byob::demo::DemoApp::from_environment().await` retains actual DEV13 private Sessions;
`identities()`, `project(slot, command)`, `project_with_peer(slot, command, Some(peer))`
reuse DEV13 flow. The peer override supports review_first of the second actual
owner candidate (slot1) by independent control slot3. Do not first invite slot1
into project A: it must remain restricted for its own owner activation.

`call(slot, command).await` sends normal safe BYOB JSON through real Registry /
Dispatcher / Session / global MFA UOW. `intake(slot, command, FixtureBot::One).await`
sends an opaque token through a separate typed port, never DispatchRequest JSON.
Harness lower API: `ByobHarness::fixture(actual_sources, private_root)`, `dispatch`,
`dispatch_intake(..., SyntheticToken, deadline)`, `fixture_input(FixtureBot)`.
Private root is trusted server configuration, absolute and mode0700 (new leaf is
created); default demo `/private/byob`, override DEV14_CUSTODY_ROOT. Existing DB
configuration remains DEV13_*; same DB and transaction kernel.

Closed `kind` commands:
- prepare_intake {project_id} -> challenge, approval (one-use private input slot)
- prepare_binding {mutation:{kind:stage,project_id,resource_id,custody_receipt_id,expected_receipt_version:1}}
- prepare_binding {mutation:{kind:activate,binding_id,expected_version:1,control_evidence_id,expected_control_version:1}}
- prepare_resource {evidence_id,expected_version:1}
- prove {challenge,factor,credential} -> proof; actual owner factor from DEV13
- approve {approval,factor,credential} on slot3 -> actual independent factor approval
- commit {challenge,proof,approval} for binding/resource mutations
- intake {challenge,proof,approval} ONLY through separate typed intake method
- control {binding_id,resource_id} -> evidence_id,version:1 (independent provider)
- list {project_id} -> persisted bindings/resources; rights {resource_id}; status.

Prepare then prove then approve then commit/intake, before another BYOB mutation:
exact intents bind ByobState/Authority versions and actual actor/session. Fresh
control observation changes BYOB version, so obtain it before preparing activation.
Activation changes binding version: observe again AFTER ACTIVE to register a
resource. No token identity is used by resource provider. Fixed resource roster:
`dev14.resource.a`, `dev14.resource.extra` controlled by slot0; `dev14.resource.b`
by slot1; all bot900001, separate provider chats -140001/-140002/-140003. Rights:
administrator/invite/restrict/delete=true; post=false. Slot2 is not a controller.

CLI `cargo run -p genezis-runtime --example dev14_byob --features dev07-isolated-harness --locked`:
JSON lines `{slot,route:"project"|"byob"|"intake",command}`; optional peer_slot only
for project route, fixture_bot:"one"|"two" only selects opaque private fixture input.
No raw token field, environment value or argv token is supported. Normal output
contains safe detail under result.detail, DENIED on known rejected mutation.
No token/private path/key/digest is in public result or audit. Source uses only
synthetic fixtures; custody uses OS-protected local test files, not encryption or
industrial ledger. Rollback may leave an unreferenced private file.

Locked isolated library and CLI `cargo check` PASS at this checkpoint. Functional
criteria are NOT yet asserted; S5 owns the single connected runtime run. No GUI,
fulltrace, bundles, main change, production claim or DEV15.

## S4 handoff to Chief / S5

Callable source `f97b7de9301971ab1e74430d10fa7a8dd999f6fe`, tree
`d85d7a45453273925fe96bc912cf6b6815fe2915`, published on
`dev/dev-14-stream-4` atop Chief `f72124f3` (peer files unchanged).

Validation on that source: locked isolated library check PASS; locked isolated
`--example dev14_byob` check PASS and full build PASS; locked default library
check PASS. Compiler warnings remain, no compilation errors. No extra runtime
scenario or GUI run. Changed payload review: 15 source/document files, no real
secret or personal-data findings; outputs published here are bounded facts only.

S4 implementation/API delivered, IDLE pending concrete integration/run feedback.
S5 owns the one functional run and its actual ten-criterion outcome. This handoff
is not READY_FOR_DEV_14_AUDIT for the whole project. No implementation blocker;
remaining dependency is S5 connected runtime validation and Chief integration.
No external Telegram, production, rotation/disconnect/transfer or DEV15.
Main verified unchanged at 578a60b25d9b5e857f6d31ac5f2b941e80f85bb3.
