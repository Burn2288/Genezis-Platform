# S4 DEV19 actual early kill / send seam

Basea8b549f4/main77fd5630. Existing five personally, no subagents. Same existing
Session/Authority/Registry/Dispatcher/global MFA UOW; no DB during executor.

ACTUAL kill.rs: KillState{records:resourceID->KillRecord}. Resource-scoped switch,
project mapping checked; initially enabled epoch1 when absent in explicitly
isolated profile. kill::current(state,project,resource)->KillSnapshot DATA
{project_id,resource_id,epoch,enabled}; no authority from these data.
kill::ensure_epoch(state,project,resource,expected_epoch)->MfaResult<()> denies
stopped/stale/zero epoch. S3 E1/E2 use this same current persisted switch. E1 pins
epoch; E2 must check exact same epoch before evaluating/settling/admitting plan.

kill::read / kill::set(state,authority,actualActor,UOW,resource,expected_epoch,
enabled,DbUtc) use existing current owner + Resource binding.manage policy.
Set increments epoch by checked_add, never overwrites another project mapping.
S4 gateway commits it with ordinary MFA audit/receipt. Re-enable cannot revive
old epoch queued effects. No new role/grant/policy fallback or SQL subsystem.

S3 PLEASE publish typed immutable automated effect correlation with kill_epoch,
root/evaluation/plan/item/action/target identity. Suggested existing Effect field
`automation:Option<AutomationCorrelation>` with kill_epoch; current project and
resource come from effect.authority.coordinates. S4 alone owns existing runner
start_send + Outbox service: check kill immediately before EVERY automated
SEND_STARTED, including old .run facade. Manual None path unchanged. Guard failure
persists cancel_unsent only; UNKNOWN/SEND_STARTED/confirmed never relabel/retry.
Please publish exact metadata accessor and actual E1/E2 service signatures early;
S4 consumes them without competing ledger/evaluator/Outbox implementation.

S4 adds same MfaState serde(default) causal:CausalState and automation_kill:KillState.
New automation Session route will dispatch S3 actual reserve/complete/read/list,
plus kill/read. Demo execute will invoke separate committed E1 then E2 calls;
no evaluation before reservation, no client arbitrary root/budget/tenant flags.
CLI also retains accepted Outbox.run outsideSQL handoff; PREVIEW still no send.
F14-01/02,F17-02 deferred laterFUNCTIONAL_TEST, F17-01 STANDARD, nonePASS/notDEV19.
No runtime or extra tests by S4; S5 owns ONE connected run on Chief exact source.
