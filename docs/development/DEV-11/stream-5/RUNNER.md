# S5 — one functional integration run

Prepared runner: `python3 docs/development/DEV-11/run_functional.py --run-once --output /tmp/dev11-functional-01 --schema docs/development/DEV-10/migrations/001_isolated_identity_session.sql --schema <S4 DEV11 migration>`.

This is preparation, NOT an execution result. S5 waits for the S4 shared public seam and integrated revision before the ONE real integration run. No old qualification, source freeze or six-profile inventory. S5 owns only its test, this script and stream-5 notes/results.

Runner: one locked build of target `dev11_functional` with existing `dev07-isolated-harness`, one explicitly ignored test body `dev11_functional`, fresh internal Docker network/TLS PG16, no published ports, runtime UID10001, automatic container/network cleanup. Existing DEV10 fixture compatibility: database host `dev10-s4-db` (also `dev11-db`), trust CA `/ca.crt`, resolver root `/run/dev10-secrets`, reference `file:///database?version=1`, epoch1, and ephemeral `dev10_session_mac/1`. PG trust is confined to the internal synthetic fixture network; no real data/secrets. S4 migration is installed with the existing isolated Identity/Session schema. No application write via runner SQL; actual operations must use existing Registry/Dispatcher/UOW.

The Rust test will assert (2) first/additional factor, (3) invited enrollment, (4) step-up real sensitive mutation, (5) independent approval, (6) consumed proof reuse denial, (7) two-reviewer recovery/re-enrollment and old Session denial, (8) browser server routes and client route availability, (9) missing proof/approval deny without mutation, (10) focused Identity/Session/Registry/Dispatcher/UOW regression. Criterion1 is the actual build. Only after each assertion emits `DEV11_CRITERION_02=PASS` … `DEV11_CRITERION_10=PASS` may the runner report the scenario as observed. Missing seam/test/marker or zero test bodies is a failure, never a success stub.

Pending dependency: exact S4 seam and migration; then focused Rust harness. No product body or build has been executed for DEV11 yet. Synthetic reviewer/factor adapters must be explicitly named in the final short result. Industrial providers, adversarial/load/concurrency/rare failures and historical full requalification are deferred STANDARD/HIGH_PRODUCTION per owner directive. production_ready=false; achieved_level=NONE.

## S4 facade wiring requested for the single body

Read S4 `64936933` INTERFACE and actual S1 factors/S3 recovery at Chief `006741d4`. `dev11_functional.rs` now supplies the real existing DEV10 TLS/resolver/Session establishment, protected cookie delivery, distinct-Session fixture collection, exact Registry/Dispatcher/Confirmed assertions, denial and durable counter helpers. No test body is registered yet: this preparation cannot produce a false scenario PASS. No build/integration was launched.

Requested finite public method (proposal for S4 to confirm, not a claim it exists): `MfaHarness::dispatch(&self, request:DispatchRequest, subject:ServerVerifiedSubject, ingress:TrustedSessionIngress, cookie_name:&str, cookie:&str, connection:PostgresConnection, output_connection:PostgresConnection, resolver:SecretResolver, deadline:tokio::time::Instant) -> Result<DispatchResponse,DispatchError>`; same actual port shapes as SessionHarness. `MfaHarness::new(SyntheticRoster { target, reviewer_one, reviewer_two, invited })` uses four actual participant identities; S5 needs the published finite participant constructor/enum and an identity selector getter to populate this server roster, including first/recovery restricted target Session handling. Never derive four reviewers by creating four Sessions for one Identity.

Proposed exact tagged operation names (`{"op":"…",…}` inside argument string): `status`, `first.request`, `first.review`, `enrollment.begin`, `enrollment.complete`, `additional.prove`, `additional.request`, `invited.request`, `proof.challenge`, `proof.complete`, `approval.request`, `approval.decide`, `sensitive.execute`, `recovery.start`, `recovery.review`, `recovery.enroll`. IDs/challenge/proof selectors come from actual preceding responses; synthetic credential/challenge_response are possession inputs, never a trusted boolean. Independent reviewer identity comes from its own authenticated cookie. `status` should expose bounded counters/factor count/recovery state (no credentials), and successful mutations must expose their actual receipt/version. Denials may be finite domain `DENIED` results or DispatchError: S4 must publish the exact response shape so S5 asserts the real outcome and unchanged protected counter. Browser request route must invoke the same facade; publish its actual startup/route signature and GET client asset path for the same single test body. These are bounded coordination requests, not extra product scenarios or authority requirements. S5 will adapt operation spellings to S4's actual committed API before execution.


## Actual single body checkpoint (before browser wiring)

The body now uses actual S4 operation tags from `ee25fbcadda299160764693a53e2aa1e33f3e3d7`: `status`, `nominate`, `approve_first`, `begin_first`, `complete`, `begin_additional`, `invite`, `begin_invited`, `prepare_action`, `complete_step`, `approve_action`, `mutate`, `start_recovery`, `review_recovery`, `begin_replacement`. The earlier proposed dotted names above are superseded. Calls use actual `dispatch_with_peer` (one connection, resolver, optional genuine PeerSession), not the earlier proposed output-connection signature. Every success checks Confirmed, same eight Dispatcher stages, one handler and actual receipt/version. Body asserts first/additional/invited, independently enrolled reviewer, missing proof/approval without protected counter change, actual increment, consumed reuse denial, two distinct recovery reviewers, rejection of duplicate reviewer, revocation of TWO actual old target Sessions, replacement enrollment and old-factor refusal. No private values are printed.

One private read-only runner rendezvous obtains four subject IDs from actual established Session rows and installs the synthetic server roster. There is no application SQL write, new runtime pool, fake actor factory or caller role flag. Existing SessionHarness creates the actual identities/Sessions first. Four Sessions of the same identity cannot satisfy this check.

Criterion8 remains explicitly unwired until S4's actual browser module/server arrives; the current ignored body ends with an explicit failure for that criterion and MUST NOT be executed yet. No runtime test, build or list has run. The useful body is published early for composition. S5's branch includes Chief dd82228a as a merge for real APIs; apply only owned test/runner/notes changes, not a divergent peer source replacement. Focused compile will follow actual S4 proof/browser integration. production_ready=false; achieved_level=NONE.


## Browser wired; focused compile blocker

S4 `d6ff58c6c9312157bf7db713ee0995eefed39141` now supplies the actual `mfa::browser::BrowserApp`. The same single body starts that real loopback server, fetches the actual guided HTML, checks its scenario routes, POSTs status and missing-proof/approval mutation, and asserts actual replacement-factor readback plus unchanged counter after DENIED. No second scenario suite or fake browser model. HTTP route/client availability is checked; this does not claim graphical-browser clicks or industrial WebAuthn integration. The previous explicit criterion8 panic is removed. Compose the actual S4 browser commit before building.

Focused check on composed Chief `28a97629` + S5 (local source `aaa0106109396ae94616699c9e8f0c4e4a9ba6ad`): `cargo +1.85.0 check -p genezis-runtime --test dev11_functional --features dev07-isolated-harness --locked` -> exit101 BEFORE compilation: lockfile needs update after runtime chrono/serde enablement. No test body/list/integration executed. Cargo.lock is Chief-owned, untouched. Minimal expected Chief patch against `28a97629`, existing chrono0.4.39 dependency list:

```diff
 dependencies = [
  "num-traits",
+ "serde",
 ]
```

Chief should generate/verify the actual lock update rather than drop --locked. After that, run the focused compile on the composed browser/test and then the ONE actual runner. No other compile error has yet been observed. The original failed check log is retained locally at `/tmp/dev11-focused-check.stderr.txt`; its complete error is the lockfile-needs-update message, no product scenario results. production_ready=false; achieved_level=NONE.


## Necessary attempt01 / test-stack correction

Focused --locked compile passed on Source65e72ec0aca41bc0035c96b16e87766329f67ba1/treead36f3659e7b0f9b87031230b2a3da0ba2f955f2 (same tree as Chiefa1d22e8c). The one runner build exited0 and installed both schemas. Actual test exited134 before the first scenario with `thread dev11_functional has overflowed its stack`. Cleanup succeeded. Original FAILED RESULT/stdout/stderr are preserved in results/attempt-01, not counted as a scenario PASS. No operation was reported passed. S5 gives only its composed debug test worker/browser thread a64MiB stack (and pins its large future); existing runtime/product behavior and assertions are unchanged. A targeted corrected run is necessary under Chief authorization, no broad qualification.


Attempt02: Sourceb9325386ef5557130d7d5b62eb6fa14b54159eaa/treeb304b0da69969b5588b4665a0cfa02227e8f89f3. Build0, actual four distinct established identities, functional exit101 at `MFA Registry`, cleanuptrue. Root cause in existing Registry finite allowlist/policy map: DEV11 child was missing. S4 independently published exact owner fix57af3682 (add only dev11.fixture.mfa.execute.v1 contract1 normal protected mutation and exact PolicySpec::mfa under existing debug/Linux feature gate). Original failure preserved in results/attempt-02. S5 will compose that published owner correction, not edit the peer file. A necessary corrected single test remains; no broad suite. HTTP route checking is distinct from S4's graphical button journey; this test does not claim that a GUI click occurred or bypass any UI-tool approval.


Attempt03 Source52ce8847941d9d68105bb08efa4f25a5c0619594/tree868a9789ada304ac5c86f2a2e0c7a454ff435c7d: build0; criteria02/03/05/04/06/09 observed, overall FAILED101 during old-Session rejection assertion. Existing PreparedDispatch::refuse_policy explicitly returns TemporarilyUnavailable/NotAttempted before handler (dispatcher.rs304); S5 had incorrectly expected Forbidden there. Correct only the two old-Session assertions to that exact category PLUS zero handler calls/NotAttempted. Domain missing-proof/approval expectations remain Forbidden. Persisted counter readback after confirmed mutation is also explicit. Original failure retained in results/attempt-03; overall PASS remains unclaimed. Cleanuptrue. Necessary corrected run follows.
