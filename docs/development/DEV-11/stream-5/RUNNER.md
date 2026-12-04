# S5 DEV11 — final functional result

S5 complete, final IDLE. No further test depth or execution planned. Engineering functional checks only; independent audit belongs to Chief Auditor. GUI_NOT_RUN; production_ready=false; achieved_level=NONE.

Final tested source: `f44ff6f7583b52d4e3f1cd13965e864dedd74c61`.
Final tested tree: `fff09d6e046dd587b4a3892e7aa88d7cfebbc1b5`.
Actual result: `results/attempt-06/RESULT.json`, original `functional.stdout.txt`, empty `functional.stderr.txt`.

This source includes Chiefe1662a8b: actual stored approval issuer Session/Identity/scope/epochs currentness at Mutate (S2b96f1229/S47b916c8f), exact Registry owner fix, browser commit knowledge, lock correction and the prior single body. Only S5 browser denial assertion changed for the actual DTO: require DENIED AND commit_knowledge=NotAttempted instead of removed mutation_committed=false; the unchanged durable counter assertion remains. No product/core edits by S5 and no new scenario or test depth.

Actual command (cargo1.85.0 on PATH, cached CARGO_HOME/RUSTUP_HOME):

```sh
python3 docs/development/DEV-11/run_functional.py --run-once --output /tmp/dev11-functional-06 --schema docs/development/DEV-10/migrations/001_isolated_identity_session.sql --schema docs/development/DEV-11/migrations/001_isolated_mfa.sql
```

Runner exit0. Locked target build exit0; ONE actual composed test body exit0,1passed/0failed/0ignored,3.53s. All ten criteria passed: build; first/additional factor; invited enrollment without privilege; exact-intent step-up plus persisted protected counter increment; independent authenticated reviewer approval with its own enrolled factor; consumed-proof reuse DENIED; two-reviewer recovery/re-enrollment, both actual old target Sessions denied before handler, old factors denied; actual loopback HTML/HTTP server route; missing proof/approval without mutation; minimum real Identity/Session/Registry/Dispatcher/UOW regression. Every successful facade operation checks Confirmed, one handler, eight Dispatcher milestones, actual audit receipt/version. No broad historical suite.

Isolation: fresh internal Docker network, no published ports, TLS PG16.8, ephemeral synthetic resolver credentials, runtime UID10001. SessionHarness establishes four distinct actual InternalIdentity/Session records; one PRIVATE read-only SQL rendezvous reads their subject IDs for the server-only roster. No domain write/raw COMMIT/new runtime pool from the test. Actual operations use S4 dispatch_with_peer and same Registry/Dispatcher/UOW. Cleanup succeeded. The source was committed and clean during execution.

Simulations: finite signed synthetic identity provider, synthetic possession credentials/challenge echoes, server-installed reviewer roster. Browser criterion checks actual guided HTML, POST status and missing-proof/approval HTTP route plus unchanged durable counter. It does NOT claim graphical button clicks, real WebAuthn or industrial provider assurance. GUI_NOT_RUN; S4 reports its separate GUI approval blocker.

Preserved history (raw results are never relabelled):

- attempt01: FAILED134 before scenarios, default libtest debug stack overflow; only test worker/browser thread stacks sized64MiB.
- attempt02: FAILED101 at MFA Registry creation after four real identities; composed S4's exact published owner fix57af3682.
- attempt03: FAILED101 on S5 old-Session error-code expectation after core positive scenarios; adapted to existing TemporarilyUnavailable/NotAttempted, asserting zero handler calls. Domain proof/approval refusals remain Forbidden.
- attempt04: actual PASS10/10 Source73ebafb3e73c4d23dbaed93a215a86eb9f8d559c/treed6457817af38f6cbdd5eec6472dcf02808aca5d1. Historical earlier core, not qualification of the later current-approver changes.
- attempt05: FAILED101 Sourceb2b358e785abe106477e624681481f41a538347c/treee4d3b28be79afb8de13261660dfc368d9ce5de3b. Changed core scenarios passed, final HTTP assertion referenced the removed DTO field. Corrected only that assertion as described above; cleanuptrue.
- attempt06: final current-core PASS10/10, exact Source/tree above, cleanuptrue.

Deferred STANDARD/HIGH_PRODUCTION: real providers/WebAuthn, broader capability/reviewer policy, adversarial/load/concurrency/rare failures, production resilience, exhaustive DEV01–10 qualification and old DEV10 advanced metadata admission. No DEV12/merge/deployment/audit2. Final report additions do not change tested Rust/runner bytes; no rerun for reporting.
