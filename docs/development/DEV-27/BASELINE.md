# DEV-27 Baseline & Preflight Verification

- **Repository:** `https://github.com/Burn2288/Genezis-Platform`
- **Working Branch:** `dev/dev-27-community-home-onboarding`
- **Assignment:** **DEV-27 — Community Home & Onboarding Forms** (`Roadmap Task №22`)
- **Active Level:** `FUNCTIONAL_TEST` (`START_DEV_27_AUTHORIZED`, Owner + Chief Auditor №9, `2026-12-06`)
- **Execution Model:** `РОЙ V3.0 — ROOT + S1–S10` (strictly existing swarm, zero new agents/subagents/workers)
- **Merge Policy:** `DEV-27` MUST NOT merge into `main`; next planned product merge cycle completes on `DEV-30`.

## 1. Verified Source & Baseline Hashes

| Artifact / Ref | Commit SHA | Tree SHA | Verification |
|---|---|---|---|
| **Infra `origin/main`** | `c77318d9363f99cfdfb9e25bf8cab41a91197348` | `6bbc5e58a5ef4e035dc5af2d0b6c61071afaf832` | Ancestor of DEV-27 baseline (`merge-base --is-ancestor` = `0`) |
| **DEV-25 Accepted Delivery (`origin/dev/dev-25-mini-app-shell`)** | `f85a3bd5da1c3a73063166e76056558ee930d1c0` | `68d953cbfbd644b31c941bef1aef41b7c8d338f8` | Ancestor of DEV-27 baseline (`0` diffs; `DEV-25=ACCEPTED_PENDING_MERGE`) |
| **DEV-26 Tested Source (`47692722420`)** | `2db3deffcf97c3cfa6582c09bae89e85f3c050e0` | `833e893bbb2ffc4f45c934cf2cacde43f07bac93` | Historical CI reference |
| **DEV-26 Independent Audit** | `9fc63e3738be0e3b131a1d8e30a1315217c29cc6` | — | `docs/auditor/DEV-26-FUNCTIONAL-TEST-2026-12-06/AUDIT_REPORT.md` |
| **DEV-26 Accepted Delivery (`origin/dev/dev-26-project-team-bot-management`)** | `b591ead942b71975e5ad754cad85b52cdeb822f3` | `03336ac7a05e7e4827ca893d70ef4e30d0dd6058` | **Exact Baseline Commit / Tree for DEV-27** |
| **DEV-27 Initial Branch Head (`dev/dev-27-community-home-onboarding`)** | `b591ead942b71975e5ad754cad85b52cdeb822f3` | `03336ac7a05e7e4827ca893d70ef4e30d0dd6058` | Clean branch directly from DEV-26 Accepted Delivery |

## 2. CI & Ancestry Preflight Integrity

- `git diff origin/main..b591ead942b71975e5ad754cad85b52cdeb822f3 -- .github/workflows/functional-test-ci.yml scripts/ci/run_functional_ci.py`: **EMPTY (`0` diff)** — both CI files already match `origin/main` byte-for-byte.
- No synthetic merge or cherry-pick reconciliation was required because both `origin/main` (`c77318d9`) and `origin/dev/dev-25-mini-app-shell` (`f85a3bd5`) are already direct ancestors of `b591ead9`.

## 3. Protected Paths & Preserved Non-Regression Boundaries

The following paths and branches MUST remain 100% unmodified throughout DEV-27:
- Branches: `origin/main`, `origin/dev/dev-25-mini-app-shell`, `origin/dev/dev-26-project-team-bot-management`.
- Frozen specifications: `docs/d2/v2/**`, `docs/d1/v2/**`.
- CI & vendored/locked infra: `.github/**`, `scripts/ci/**`, `Cargo.toml`, `Cargo.lock`, `apps/mini-app/package.json`, `apps/mini-app/package-lock.json`, `vendor/**`, `crates/secret_resolver/**`.
- Historical development artifacts: `docs/development/DEV-01` .. `docs/development/DEV-26`.
- Preserved runtime invariants: single `--release genezis-core` writer per domain state (`ByobState`, `ProjectTeamState`, `StepUpState` must not gain independent writers); `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`, `TELEGRAM_LIVE_GUI_NOT_RUN=true`, and historical DEFERRED items `F14-01`, `F14-02`, `F17-01`, `F17-02`.
