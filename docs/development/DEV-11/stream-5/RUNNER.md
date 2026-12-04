# S5 DEV11 — functional result

S5 complete, IDLE. Engineering functional checks only; independent audit is Chief Auditor's task. production_ready=false; achieved_level=NONE.

Tested source: `73ebafb3e73c4d23dbaed93a215a86eb9f8d559c`.
Tested tree: `d6457817af38f6cbdd5eec6472dcf02808aca5d1`.
Final actual result: `results/attempt-04/RESULT.json`, with original `functional.stdout.txt` and empty `functional.stderr.txt`.

Command (cargo1.85.0 on PATH, cached CARGO_HOME/RUSTUP_HOME):

```sh
python3 docs/development/DEV-11/run_functional.py --run-once --output /tmp/dev11-functional-04 --schema docs/development/DEV-10/migrations/001_isolated_identity_session.sql --schema docs/development/DEV-11/migrations/001_isolated_mfa.sql
```

Runner exit0. Locked target build exit0; ONE actual composed test body exit0, 1passed/0failed/0ignored,4.51s. All ten criteria passed: build; first/additional factor; invited enrollment without privilege; exact-intent step-up plus persisted protected counter increment; independent authenticated reviewer approval with its own enrolled factor; consumed-proof reuse DENIED; two-reviewer recovery/re-enrollment, both actual old target Sessions denied before handler, old factors denied; actual loopback HTML/HTTP server route; missing proof/approval without mutation; minimum real Identity/Session/Registry/Dispatcher/UOW regression. Every successful facade operation checks Confirmed, one handler, all eight Dispatcher milestones, actual audit receipt/version. No broad historical suite.

Isolation: fresh internal Docker network, no published ports, TLS PG16.8, ephemeral synthetic resolver credentials, runtime UID10001. SessionHarness establishes four distinct actual InternalIdentity/Session records; a single PRIVATE read-only SQL rendezvous reads their subject IDs for the server-only synthetic roster. No domain write/raw COMMIT/new runtime pool from the test. Actual operations use S4's `dispatch_with_peer` and same Registry/Dispatcher/UOW. Containers/network and private temporary material were removed successfully. Final test/runner/source remained committed and clean during execution.

Declared simulations: finite signed synthetic identity provider, synthetic possession credentials/challenge echoes and server-installed reviewer roster. Browser criterion checks S4's real served guided HTML, POST status and missing-proof/approval route plus unchanged durable counter. It does NOT claim graphical browser button clicks, real WebAuthn or industrial provider assurance; S4 reports its separate GUI status.

Necessary failed attempts remain unchanged, not relabelled:

- attempt01 (source65e72ec0): build0, test134 before scenario from libtest debug stack overflow; S5 sized only its worker/browser test threads to64MiB.
- attempt02 (sourceb9325386): build0, four real identities established, test101 at MFA Registry creation. S4's published exact Registry owner fix57af3682 was composed (only DEV11 child contract1/normal/protected mutation/exact MFA policy under existing debug/Linux feature gate).
- attempt03 (source52ce8847): build0, criteria02/03/04/05/06/09 observed, test101 because S5 expected Forbidden for revoked Session. Existing PreparedDispatch::refuse_policy intentionally returns TemporarilyUnavailable/NotAttempted before handler. Corrected only the two exact expectations and asserted zero handler calls; domain proof/approval denials remain Forbidden.

The corrected attempt04 is the only completed successful composed journey. No failed attempt is an overall PASS. Earlier focused --locked cargo check passed after Chief-owned chrono/serde lock correction; no production code was changed by S5. Beyond owned test/runner/notes/results, the branch composes Chiefa1d22e8c and S4's published Registry correction with original author; Chief should retain that exact owner fix when integrating.

Deferred STANDARD/HIGH_PRODUCTION: real providers/WebAuthn, broader capability/reviewer policy, adversarial/load/concurrency/rare failures, production resilience, exhaustive DEV01–10 qualification and old DEV10 advanced metadata admission. No DEV12/merge/deployment/audit2.


## Final changed-core applicability run (current)

Chief e1662a8b adds actual approval issuer Session/Identity/scope/epochs currentness (S2b96f1229/S47b916c8f) and the S4 browser commit-knowledge DTO correction. Prior attempt04 PASS is retained as history; it does not qualify changed core. Composed sourceb2b358e785abe106477e624681481f41a538347c/treee4d3b28be79afb8de13261660dfc368d9ce5de3b had no Rust/Cargo differences from Chiefe1662a8b and unchanged S5 test/runner versus prior PASS. Its attempt05 build0 and actual scenarios02/03/04/05/06/07/09/10 completed, but overall body101: the final browser denial assertion still expected removed DTO field mutation_committed=false. Current S4 returns status DENIED plus commit_knowledge=NotAttempted. Change ONLY that one assertion to exact NotAttempted; retain DENIED and actual unchanged counter assertions. No new scenario/test depth, no core edit. Original attempt05 FAILED retained with cleanuptrue. The necessary same-body corrected run follows; no updated overall PASS is claimed until it completes. GUI_NOT_RUN, production_ready=false, achieved_level=NONE.
