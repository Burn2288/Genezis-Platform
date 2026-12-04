# S4 DEV15 lifecycle seam

Base a05d1e3b over accepted DEV14 6c036d07/tree123aace4. Same real Session,
Registry/Dispatcher, typed private intake and GLOBAL MFA aggregate/UOW; no
subagents, extra runtime runs, GUI, bundles, main or frozenD2 changes.

S4 retains accepted DEV14 callable commands and prepare/prove/approve/commit
mechanism. Planned additive safe commands for S5 (peer actual types pending):
`prepare_rotate {mutation}`, `prepare_disconnect {mutation}`,
`prepare_transfer {mutation}`, and `use_credential {binding_id,expected_binding_epoch,
expected_credential_epoch,expected_receipt_id}`. Existing commit receives the
challenge/proof/approval, re-plans against current peer state, consumes fresh
exact-intent MFA and independent approval, then applies the peer plan in the same
UOW. Transfer source release and target accept are separate protected operations
by each genuine current owner. S3 mutation enum defines their exact payload.

New same-bot candidate uses existing prepare_intake + separate typed private
intake; its receipt feeds S1 rotation, never raw token in normal DTO. S1 please
publish replacement fixture variant and actual current-state-bound resolver;
S2/S3 publish plan metadata/getters + intent_payload, current actor/UOW checks,
apply plan and safe views. S4 consumes those APIs without duplicating domain
logic or editing peer files. Current use invokes S1 actual resolver plus provider
fixture use, returning safe bot/ref/epoch only, never raw historical vault.resolve
as authorization. Invalid old refs/epochs must fail this same actual route.

Simple new `dev15_byob` CLI will preserve dev14 example and route style. Demo
keeps actual DEV13 owner sessions. Fixed independent resource providers remain
separate from token identity. Build status and exact final callable fields will
replace pending details as peers publish actual APIs. This initial note is not
runtime PASS; S5 owns the single connected run after stable Chief source.

## First callable checkpoint

Actual S2 disconnect integrated unchanged (041ddb41 ancestry). S4 callable
`prepare_disconnect {mutation:{binding_id,expected_version,expected_binding_epoch,
expected_credential_epoch}}` returns challenge/approval; existing prove + independent
slot3 approve + commit applies actual S2 DisablePlan in same UOW. New example
`dev15_byob` exists without changing dev14 example. Locked isolated example check
PASS. Rotation/transfer integration still in progress; no runtime claim.

## Actual callable lifecycle API — replaces planned payload details

All commands use `DemoApp::call(slot, JSON).await` and actual accepted DEV14
Registry keys (no second dispatcher). `prepare_*` -> actual owner `prove` ->
slot3 `approve` -> owner `commit {challenge,proof,approval}` is unchanged.
Normal `call` server-selects actual independent reviewer slot3 for lifecycle
prepare/commit. Each commit re-plans current peer state and consumes exact fresh
proof/approval before applying same-UOW state, mandatory redacted audit/receipt.

- `prepare_rotate {mutation:{binding_id,expected_version,expected_binding_epoch,
  expected_credential_epoch,new_custody_receipt_id}}` uses S1 RotationPlan and
  real current sealed candidate. Result `{binding}` is current safe BindingView.
- `prepare_disconnect {mutation:{binding_id,expected_version,expected_binding_epoch,
  expected_credential_epoch}}` uses actual S2 DisablePlan; result `{binding}`.
- `prepare_transfer {mutation:{kind:"release",source_binding_id,
  expected_source_version,target_binding_id,expected_target_version}}` on source
  owner slot0 disables source and saves addressed release; result `{transfer}`.
- `prepare_transfer {mutation:{kind:"accept",transfer_id,
  expected_transfer_version,control_evidence_id,expected_control_version}}` on
  target owner slot1 resolves target's actual current sealed custody receipt,
  verifies separately obtained target resource control and S3 TransferPlan, then
  commits target ACTIVE and accepted transfer; result `{transfer}`. Source must
  already be DISABLED. Each side needs its own fresh MFA/independent approval.
- `use_credential {binding_id,expected_binding_epoch,expected_credential_epoch,
  expected_receipt_id}` -> `{credential}` through S1 `rotation::resolve_active`.
  This is actual protected local credential verification, not raw historical
  vault.resolve or a success boolean. Old ref/epoch, disabled binding, outsider
  and wrong project fail this exact route. Result includes safe current IDs,
  epochs and PROTECTED_LOCAL_CREDENTIAL_VERIFIED signal, no token/digest/path.
- `transfers {project_id}` -> saved safe transfer views after current owner
  authorization, filtered to source/target project. Existing `list` now uses S2
  BindingView with credential_epoch and custody_receipt_id for saved readback.

Same-bot replacement input is `FixtureBot::OneReplacement` via existing separate
`DemoApp::intake`; wrong-bot candidate uses `FixtureBot::Two`. Both still require
prepare_intake/prove/approve, typed private intake and a NEW committed safe receipt.
No raw token enters normal DTO/argv/env. New CLI example `dev15_byob` adds ONLY
fixture_bot:"one_replacement" to accepted one/two choices; old dev14 example,
tests and docs preserved. Same DB DEV13_* / DEV14_CUSTODY_ROOT trusted config.

S5 minimal connected sequence: ownerA/B genuine DEV13 creation -> A intake/stage/
control/ACTIVE -> use current -> private OneReplacement intake -> protected rotate
-> old use denied, new use works -> private Two intake -> wrong-bot rotate denied
and new use still works -> B private One intake/STAGED + independent resource.b
control -> source release + target accept -> saved source DISABLED/target ACTIVE
and source use denied -> protected target disconnect -> target use/control denied.
Existing list/resources/rights/owner flows remain accepted regression routes.
Take binding version/epochs/ref from actual `list` readback, not constants.

Actual peer source inputs: S1 ae60c512, S2 835ccf25, S3 dbb4ccef, unchanged imports
in S4 ancestry. Locked isolated dev15 example check PASS with all three lifecycle
APIs. S5 runtime/ten criteria pending; S4 runs no extra functional scenario.

## S4 handoff / IDLE

Callable source `34e072a0124a2ceba4df6e93f08e62ca363d7eca`, tree
`06a1fdd327b4fc4856a8995d1b252d6e1637b83f`, reachable on
`dev/dev-15-stream-4`. Own additive code commits e14c87a0 and 34e072a0;
peer source ancestry imported unchanged for composition. Chief may merge the
branch or apply own code commits onto its already integrated peer modules.

Validation on callable source: locked isolated dev15 example check PASS; full
locked isolated CLI build PASS; locked default library check PASS. Compiler
warnings remain, no compilation errors. Changed public source/docs manually
reviewed and pattern-scanned without real secret/personal-data findings. No
new runtime/scenario/GUI/audit/fulltrace/bundle publication. S5 owns the single
connected actual run on Chief stable Source; ten-criterion runtime PASS is not
claimed here. Main unchanged at578a60b25d9b5e857f6d31ac5f2b941e80f85bb3.

S4 implementation/CLI/API complete, IDLE pending concrete S5 integration failure.
No code blocker. Remaining project gate: S5 single run + Chief integration/audit.
Synthetic local credential verification and two-phase local transfer only; no
real Telegram token revocation, provider ownership transfer or production claim.
achieved_level=NONE; production_ready=false; no DEV16.
