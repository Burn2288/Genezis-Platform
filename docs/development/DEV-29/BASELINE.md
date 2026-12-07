# DEV-29 Preflight & Baseline (`BASELINE.md`)

- **Assignment:** DEV-29 — Strict & Flexible Entry, Guard & Fallback (`Roadmap Task №24`, `START_DEV_29_AUTHORIZED`)
- **Level:** `FUNCTIONAL_TEST`
- **Working Branch:** `dev/dev-29-strict-flexible-entry`

## 1. Exact Git Provenance & Verified Ancestry

| Reference | Commit SHA | Tree SHA | Notes |
|---|---|---|---|
| **DEV-28 Accepted Delivery (DEV-29 Base)** | `be0b41ad0e5d97e67dee2089b2689781110cf0b8` | `29eeffe3652bc15d57a45b138f4405a2df58cbd8` | Untouched branch base |
| **DEV-28 Audit (`f7118499...`)** | `f7118499bcc424db5e9e709ae5da93fd2a2a1944` | — | `origin/audit/dev-28-functional-test-2026-12-07` (`PASS_FOR_DEV_28_FUNCTIONAL_TEST_SCOPE`, `10/10`) |
| **DEV-27 Accepted Delivery** | `185f05f8203b2475bfd767fdeb16ead39491028f` | `94f2fbc47d5dd702476af852b27a0d40722bd3d7` | Ancestor (`untouched`) |
| **DEV-26 Accepted Delivery** | `b591ead942b71975e5ad754cad85b52cdeb822f3` | `03336ac7a05e7e4827ca893d70ef4e30d0dd6058` | Ancestor (`untouched`) |
| **DEV-25 Accepted Delivery** | `f85a3bd5da1c3a73063166e76056558ee930d1c0` | `68d953cbfbd644b31c941bef1aef41b7c8d338f8` | Ancestor (`untouched`) |
| **Infra `origin/main` (untouched)** | `c77318d9363f99cfdfb9e25bf8cab41a91197348` | `6bbc5e58a5ef4e035dc5af2d0b6c61071afaf832` | Controls `functional-test-ci.yml` |

## 2. Protected Paths & Invariance Rules

Zero diff MUST be maintained against base across:
- `docs/d2/v2/**`, `docs/d1/v2/**`, `.github/**`, `scripts/ci/**`, `Cargo.toml`, `Cargo.lock`, `apps/mini-app/package.json`, `apps/mini-app/package-lock.json`, `vendor/**`, `crates/secret_resolver/**`, `docs/development/DEV-01..28/**`.

## 3. Core Seams Inherited at DEV-29 Start

- `MfaState` (`crates/runtime/src/mfa/mod.rs`) holds `management_ops`, `onboarding`, `step_up`, `authority`, `privacy`, `ux_home`, `preferences` inside a single PostgreSQL `uow` (`dev11_mfa.state`).
- `management_ops::consume_step_up_proof_shared` (`crates/runtime/src/core_ops/management_ops.rs`) is the single shared Step-Up consumption path (`B26-01`, `B27-01`).
- `CR-01.resource.update.v1` and `CR-10.operation.{list,read}.v1` exist in `management_ops.rs` and `browser_session.rs` — DEV-29 extends them in a strictly backward-compatible manner without breaking DEV-26/27/28 behavior.
- Non-blocking observations `V27-01` & `V28-01` carried forward: compact 320px header height, concise human-readable RU/EN labels, zero raw internal IDs as primary headings, explicit visual distinction between System Decision, Operation State, and Telegram Observation.
