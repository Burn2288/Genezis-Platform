# FT-STARTUP-RESCUE-01 — bounded result, 2026-12-11

**BLOCKED_ROOT_CAUSE_UNDETERMINED**

Engineering progress: **80%, unchanged**. This report closes the authorized bounded diagnostic task; it does not close FT-B03 or claim a working startup. `production_ready=false`, `achieved_level=NONE`. No merge or deployment is authorized by this result.

## Performed

ROOT used the two existing Codex chats Stream 1 and Stream 4. Stream 1 checked the actual CLI/listener/startup contract; Stream 4 supplied the existing-release startup entry. Other streams remained IDLE. No new chats or subagents were created.

Exactly **one isolated diagnostic job** ran: [48856011679](https://github.com/Burn2288/Genezis-Platform/actions/runs/48856011679). No full functional CI #4, security/browser suite or historical qualification was run. Confirmation iterations: **0**; there is no demonstrated correction to confirm.

The initial workflow-dispatch request returned HTTP 404 because the workflow was absent from the default branch. It executed no diagnostic. The small feature-only explicit-marker trigger corrected that launch limitation without changing main. It is not a correction of FT-B03. The unrelated release workflow's push-registration job completed without building a release.

## Source and release identity

| Input | Exact identity |
| --- | --- |
| Diagnostic source | `80958fa0d3050e521b314a8015daa731a8c34a2b` |
| Diagnostic tree | `9140d30e2e6d030c5a4317228ff68d7352d84ce6` |
| Existing release run | [48617983071](https://github.com/Burn2288/Genezis-Platform/actions/runs/48617983071) |
| Existing release source | `638aba1dc20242ed5c0fbea901820aac131bf445` |
| Existing release tree | `be73ffcbc23e1158fb72f42ae055f332d454b488` |
| Archive | `genezis-release-live01-638aba1dc202-linux-x86_64.tar.gz` |
| Archive SHA-256 | `ed83511fb6ad7224f185d3ed6f46a6525843549c21ae5a89e28a3efc557fcd3a` |

The diagnostic downloaded and verified that existing archive, reused its Core and web assets, and checked migration bytes. Only the dedicated Rust integration helper and its library dependencies compiled. Core and Mini App were not rebuilt. ROOT confirmed no changes to product sources, migrations, dependencies, release scripts or web sources against the release source. This does not claim reproducible binaries.

Entry: [run_startup_rescue.py](https://github.com/Burn2288/Genezis-Platform/blob/80958fa0d3050e521b314a8015daa731a8c34a2b/docs/development/LIVE-ACTIVATION-01/run_startup_rescue.py). The job uploaded only `STARTUP_RESCUE.json` in artifact `ft-startup-rescue-diagnostic-48856011679`; raw private output was not published.

## Actual observations and FT-B03

| Observation | Result |
| --- | --- |
| Core process | PID 82, exited with code **78**, no signal, before HTTP listener became available |
| `/health/live`, `/health/ready` | Requests failed; no HTTP status obtained |
| Fixture PostgreSQL `SELECT 1` | Successful; this does not prove that Core reached its own DB startup checks |
| Captured public startup codes | Empty filtered list; **not proof of empty stderr** |
| Startup/Mini App smoke | Not reached; `smoke=null`, target exit 101, `live_act_prepare_core_ready` |
| Disposable environment cleanup | Successful |

The exact underlying FT-B03 cause remains **undetermined**. Exit 78 narrows the failure to startup rejection but cannot distinguish config, release/trust verification and other startup branches. Source review confirms that Core emits fixed error codes, while both diagnostic sanitizer allowlists omit real startup codes, including `ARTIFACT_*` and `TRUSTED_CONTEXT_INVALID`. This is a defect in the diagnostic capture: it discarded information needed to identify the Core failure. It is **not evidence that any particular omitted code occurred**. The private in-memory capture was destroyed during cleanup and cannot be reclassified afterward.

The explicit `--listen` argument is the shared health/app listener. There is no evidence for switching readiness to port 8081. Verifier context and release registry being root-owned mode 0600 is required by their contract; weakening their permissions would be unjustified. The child requests the existing DAC-read/search capability. File metadata alone does not establish effective capabilities, read-only mount state, valid file content or an access failure. No runtime defect or safe startup correction was demonstrated. No speculative chmod, timeout increase, guard bypass, authority seed or Core rebuild was performed.

Published read-only source analyses: [Stream 1, 44e4bd4d](https://github.com/Burn2288/Genezis-Platform/commit/44e4bd4d98f7f08a1fd3652e18a1d75390b15f4d), [Stream 4, 9195ebe1](https://github.com/Burn2288/Genezis-Platform/commit/9195ebe1b2455f9f87acc507b04f600b9bd3a088). They are engineering conclusions, not a second independent audit.

## Owner testing and supported prerequisites

Core readiness and Mini App HTTP/asset availability are **not confirmed**. No browser opening, successful login or initial owner setup was observed. The isolated fixture uses disposable credentials, loopback provider mocks and declared initial test inputs; these do not provision real owner authority or Telegram access.

The intended supported pilot path remains configured HTTPS Mini App access with valid Telegram authentication and server-configured owner/bootstrap authority, following the existing provisioning contracts. Real Telegram/provider and configured-owner prerequisites remain outstanding; no SQL authority seed or synthetic session replacement was introduced. The diagnostic runner records the external prerequisite explicitly, not as a tested login result.

**Immediate physical owner testing is unavailable from this result.** The disposable job has been cleaned up, supplies no persistent URL and did not reach the app listener. An existing isolated synthetic preview was not launched or certified by this task; `READY_FOR_ISOLATED_OWNER_PREVIEW` is not claimed.

## Consolidated disposition

The [bounded directive](https://github.com/Burn2288/Genezis-Platform/blob/953d2de66cbf37a031cac0b8591216efa9c29f2c/docs/auditor/OWNER_DIRECTIVES/2026-12-11_FT_STARTUP_RESCUE_01.md) permits one diagnostic and one confirmation after an established correction, and requires stopping if the cause remains undetermined. The confirmation allowance is therefore **not used as a second exploratory diagnostic**. ROOT stops and transfers this report to Chief Auditor 9 for one decision on the next bounded action. If another diagnostic is separately authorized, preserving all fixed startup enum codes through both filters is a prerequisite; it must not expose raw private trace.

All five existing engineering streams are IDLE at handoff. No active rescue process or queued confirmation is intentionally left running. Main remains `a08f7feccaec2b3c4488d136c32d33c7265d33d4`; VDS, Cloudflare, real secrets and frozen D2 were not changed. Historical FAST FUNCTIONAL CLOSURE remains closed at 3/3 full runs; this was its separately authorized successor, not a fourth full run. No STANDARD, HIGH_PRODUCTION or DEV-37 work was started.
