# DEV-26 Workplan — Project, Team & Bot Management Mini App

- **Target Task:** Roadmap #21 (`FC-BYOB-VERIFY-OWNER`, `FC-TEAM-INVITE`, `FC-TEAM-GRANT`, `FC-BYOB-CUSTODY`, `FC-BYOB-BIND`, `FC-BYOB-RESOURCE`, `FC-BYOB-ROTATE`, `FC-BYOB-DISCONNECT`, `FC-BYOB-TRANSFER`, `FC-DIAG-OWNER`)
- **Execution Model:** РОЙ V3.0 (`ROOT + S1–S10` existing streams only; zero subagents or extra sessions; 1 physical file = 1 editor)
- **Active Qualification Level:** `FUNCTIONAL_TEST`

## 1. Stream Weights & Milestones

| Stream | Role & Scope | Weight |
|---|---|---:|
| **S1** | Core contracts (`CR-02.bootstrap`, `CR-01.*`, `CR-12.*`, `CR-10.*`, `CR-14.assurance.*`), server seams, TypeScript typed client & `StepUpPanel` | 10% |
| **S2** | `FC-BYOB-VERIFY-OWNER` — `BootstrapIdentityView` & `ProjectsSetupPanel` (`bootstrap`, `project.create/list/read`) | 10% |
| **S3** | `FC-TEAM-INVITE`, `FC-TEAM-GRANT` — `TeamView` (`team.list`, `capability.invite/accept/revoke`, 2-context acceptance) | 12% |
| **S4** | `FC-BYOB-CUSTODY` — `CustodyPanel` (write-only synthetic token intake, zero client secret persistence, safe custody status) | 10% |
| **S5** | `FC-BYOB-BIND` — `BotBindingPanel` (`STAGED -> ACTIVE`, custody & resource seams, global active uniqueness) | 10% |
| **S6** | `FC-BYOB-RESOURCE` — `ResourcesPanel` (`GROUP`/`CHANNEL`, register/read/verify/update, honest `INSUFFICIENT_RIGHTS`/`UNKNOWN`) | 8% |
| **S7** | `FC-BYOB-ROTATE`, `FC-BYOB-DISCONNECT`, `FC-BYOB-TRANSFER` — `BindingLifecyclePanel` (rotation epoch, approved transfer, disconnect `UNKNOWN`) | 12% |
| **S8** | `FC-DIAG-OWNER` — `DiagnosticsView` (`CR-10.diagnostics.read.v1`, `CR-10.operation.{list,read}.v1`, strict `diagnostics.read` gate) | 6% |
| **S9** | Shell routing, Home action links, RU/EN parity, DEV-25 visual polish, real Chromium E2E (`C01`–`C10` + 16 PNGs) & `dev26_functional.rs` | 7% |
| **S10** | CI runner `run_functional.py`, preflight, confirming `dev26-functional-01`, 16 PNG archival & SHA-256 inventory | 5% |
| **ROOT** | Baseline reconciliation (`10%`), `API_SEAMS.md`, `OWNERSHIP.md`, wave merges, `HANDOFF.md`, `RESULT.json` | 10% |

## 2. Controlled Execution Waves

- **Wave 0 (`10%`):** ROOT reconciles `origin/main` + `f85a3bd5`, pushes `dev/dev-26-project-team-bot-management`, publishes 6 planning documents.
- **Wave 1 (`25%`):** `@s1` (Core handlers + TS types/client + `StepUpPanel`) + `@s10` (`run_functional.py` + preflight) run in parallel. ROOT merges both cleanly.
- **Wave 2 (`65%`):** `@s2`, `@s3`, `@s4`, `@s5`, `@s6`, `@s7`, `@s8` implement all 7 UI views/panels in parallel against `API_SEAMS.md` with strict file ownership. ROOT merges all 7 cleanly.
- **Wave 3 (`85%`):** `@s9` integrates `SetupView`, `router.ts`, `App.tsx`, `AppShell.tsx`, `ContextSelector.tsx`, RU/EN dictionaries, Home links, `dev26_browser.mjs` (`C01`–`C10`, `16` PNGs), and `dev26_functional.rs`. ROOT merges & pushes `Tested Source`.
- **Wave 4 (`100%`):** Confirming GitHub Actions CI `dev26-functional-01` (using `c77318d9` control ref), `@s10` + `@s9` verification & archival of all artifacts and 16 PNGs, ROOT `HANDOFF.md` & `RESULT.json`, all swarm workers IDLE (`waiting`).
