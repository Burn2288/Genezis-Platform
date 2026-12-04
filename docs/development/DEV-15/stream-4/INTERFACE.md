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
