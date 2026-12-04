# S5 early checkpoint — not an execution result

Assignment: 4c4cf065; accepted DEV13 base c8d92f94. S5 scaffold/plan prepared; implementation and execution pending. production_ready=false; achieved_level=NONE; GUI_NOT_RUN.

Runner reuses accepted DEV13 isolated TLS-PG setup, existing DEV10/11 migrations, private stdin secret provisioning, one locked target build and exactly one ignored connected body. Only DEV14 target, marker and temporary/container names change. Full RESULT.json stays local; publish bounded RESULT_SUMMARY.json and actual functional stdout only. No compile or runtime performed for this checkpoint. The body deliberately fails with NOT_WIRED and emits no PASS markers.

## Connected scenario and asserted observations

1. Locked target build succeeds on Chief exact stable source/tree.
2. Genuine current owner Session submits an in-memory synthetic token through actual private custody intake; no token in command JSON/argv.
3. Actual synthetic getMe returns expected bot identity and sealed safe receipt; inspect public representation without printing token.
4. Check token absence in ordinary responses, actual accessible audit readback and captured public diagnostics. Define observation surface with S4; no invented audit API or claim from redaction alone.
5. Stage through real Registry/Dispatcher/UOW; read back persisted STAGED binding in a separate call.
6. Attempt activation before independent resource-control evidence and require denial; acquire actual synthetic provider evidence separately from token/getMe.
7. Complete current owner checks and activate; read back ACTIVE.
8. A second genuine owner Session in another tenant attempts ACTIVE assignment of the same bot and is denied; original ACTIVE binding remains.
9. Owner registers selected synthetic resource and reads saved resource/bot rights; unrelated genuine actor is denied. Readback uses persisted state, not echoed input.
10. Minimum touched regression: genuine Session and MFA-backed owner/Authority route, current tenant isolation and real dispatch/commit receipts remain operational. Reuse accepted helpers/fixture, without rerunning the whole DEV11–13 suites.

Synthetic users/providers/projects/resources are explicit fixtures. Use actual DEV13 owner activation or S4 bounded accepted fixture preserving VerifiedActor; never owner=true, fabricated role, or token possession as authority. Retain the accepted 64MiB worker stack and boxed async body when wiring.

## Exact remaining coordination

S4 callable import paths/signatures for private custody intake, genuine owner Sessions for two tenants and outsider, stage/activate/readback, independent resource-control producer, resource/rights listing, audit observations and response delivery. S1 owns custody; S2 owns persisted binding/root model; S3 owns resource evidence. S5 will consume actual interfaces, not guess constructors or forge sealed facts. Chief must publish complete stable source/tree before compile/run. No runtime is authorized on this scaffold.
