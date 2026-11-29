# DEV-01 workspace ownership and baseline

Source: `13e7d64dd71e5cea91949ea3001ff097cd82b451`, tree `459f0c1f73348ca4a0766b2144a4ce5ec0be3579`.
Frozen normative baseline: D2 `5d1c3262e936c5a2bb3f8cdb1743cee099103842`; approved development scope is [ENGINEER_PROMPT](ENGINEER_PROMPT.txt), cards1–2 of [TASKS](../../roadmap/TASKS.md). This is the target-first path of D2 `decisions/CORE-STRATEGY.md`: a verified legacy checkout is unavailable; historical reported code is not assumed restored or reusable. Frozen D2 bytes are unchanged.

Chief confirmed the root seam and exact serde coordinates. Decision actor: `CHIEF_ENGINEER_UNDER_OWNER_DELEGATION`. Only the current DEV-01 scaffold is admitted; no full Core or FUNCTIONAL_TEST achievement is claimed. `audit_2=UNASSIGNED`; independent review/merge remain required and are not replaced by author tests.

## Actual members and physical writers

| Member/file | Writer | DEV-01 purpose |
| --- | --- | --- |
| Root Cargo.toml, rust-toolchain.toml, Cargo.lock; this map | Stream1 | Exactly three members; Rust1.85.0/edition2024/resolver3, pinned used direct dependencies and one real lockfile. |
| crates/contracts/** | Stream2 | Only actually used contract primitives and their real deserialization constraints. |
| apps/core/** | Stream3 | genezis-core executable; help/version; unsupported command EX_USAGE64. No listeners or readiness. |
| crates/runtime/Cargo.toml, src/lib.rs and composition outside config/** | Stream3 | Runtime/config composition seam only. |
| crates/runtime/src/config/** and own config fixtures | Stream4 | Static config validation; no DB/secret/provider resolution or authority/readiness claim. |
| docs/development/DEV-01/evidence/** and integration checks | Stream5 | Independently reproduce the engineering candidate; not an independent product auditor. |
| Integration branch/readme/roadmap/final report | Chief | Integrate existing five streams, resolve seams and hand off. |

Proposed acyclic package direction is `apps/core → crates/runtime → crates/contracts`, with direct contracts use only when actually needed. No back edge, plugin dispatcher or domain implementation is introduced. Member manifests may inherit workspace version/edition/rust-version/publish. Crate names and config function signature are confirmed by chief/S2–S4; this root map does not override their APIs.

## Dependencies and lock handover

Only `serde = =1.0.218` (derive) and `serde_json = =1.0.139` are currently approved workspace dependencies, from frozen BUILD_RUN_CONFIG §1. Unused network/DB/crypto/UI packages are not pulled into this limited scaffold. Other streams submit exact additional package/version/features/purpose/MSRV needs to the sole lock editor through chief; no wholesale latest upgrade or undocumented transitive override.

Root publication intentionally precedes member manifests. It is not yet a buildable source: no placeholder member package, fake successful target, invented lockfile or build PASS is added. After actual manifests arrive, Stream1 generates Cargo.lock with the selected toolchain, inspects resolved package MSRVs, and performs the real release locked-build against a recorded temporary composition. If composition imports other streams, it stays outside the published S1 diff; exact input SHAs and limitations are reported. Chief/S5 reproduce the integrated source separately.

## Ten-module future map (not Cargo members)

| D2 logical owner | Future component/ports retained | DEV-01 boundary |
| --- | --- | --- |
| MOD01 Tenant Core | tenant_core; scoped Tenant/Entitlement/Resource coordination | Deferred domain implementation. |
| MOD02 Identity/Auth | identity_auth; subject/session/PDP/proof/JIT | Deferred security authority; primitives are not grants. |
| MOD03 Telegram adapter/custody | telegram_adapter; verified ingress and fenced single-attempt dispatch | No provider I/O or secret access. |
| MOD04 Community/tickets | community_management; onboarding/access/tickets | Deferred domain implementation. |
| MOD05 Rule Engine | rule_engine; bounded evaluation/complete plan | Deferred evaluator and moderation. |
| MOD06 Event Processing | event_processing; UOW/inbox/outbox/Registry/effect gate | No DB/bootstrap/migrations/handlers/dispatch. |
| MOD07 Redacted Audit | redacted_audit; transactional minimal audit/scoped reads | Deferred audit store. |
| MOD08 API DTO | api_contracts; transport/descriptor/admission | Only used primitives now; no146-operation generation. |
| MOD09 UI | mini_app; Core DTO interface | Mini App outside DEV-01, follows accepted Core. |
| MOD10 locale | locale; pure text/template lookup | Deferred RU/EN catalogs. |

`crates/modules/*`, `migrations/`, signed release packaging and the full install/serve/health/readiness/upgrade/restore path remain future layout/obligations. They are not nonexistent workspace members or successful migration stubs. PostgreSQL, live Telegram, deployment, purchases and main push/merge are outside DEV-01.

## Current handover checkpoint

Root/toolchain/map prepared; member manifests and actual lock/build are pending. Initial environment inspection found rustup/cargo/rustc absent from PATH and checked standard installation directories. Official `https://static.rust-lang.org/dist/channel-rust-1.85.0.toml` HEAD returned HTTP200 through the available network route. This proves that metadata URL was accessible, not that the toolchain is installed or dependencies compile. Isolated toolchain installation and actual version/build results follow after this root publication. No environment override file or tool binary is committed.


## Verified isolated Rust installation

Official HTTPS rustup-init and its published SHA256 were downloaded; actual installer SHA256 matched `b1c8cb14e30889e7e2999e6b69e62d9e9b9ffc0f4df8180564d306d9680e6c55`. Installer completed with exit0 using `--no-modify-path --default-toolchain 1.85.0 --profile minimal`, `RUSTUP_HOME=/tmp/dev01-toolchain/rustup`, `CARGO_HOME=/tmp/dev01-toolchain/cargo`. No global PATH/profile or repository tool binaries changed.

Actual commands (exit0):

```sh
RUSTUP_HOME=/tmp/dev01-toolchain/rustup CARGO_HOME=/tmp/dev01-toolchain/cargo /tmp/dev01-toolchain/cargo/bin/rustc +1.85.0 --version --verbose
RUSTUP_HOME=/tmp/dev01-toolchain/rustup CARGO_HOME=/tmp/dev01-toolchain/cargo /tmp/dev01-toolchain/cargo/bin/cargo +1.85.0 --version
```

Observed: rustc1.85.0 (`4d91de4e48198da2e33413efdcd9cd2cc0c46688`,2025-02-17), cargo1.85.0 (`d73d2caf9`,2024-12-31), host x86_64-unknown-linux-gnu, LLVM19.1.7. Host reports glibc2.41 and `/usr/bin/cc`. This is installed toolchain evidence, not yet a Cargo build or dependency MSRV claim.

Read actual S3 manifests at `2d813cf7a93f2a346f79d7bf73835512ba9f177e`: core→runtime; runtime→contracts plus workspace serde/serde_json, no additional package request. No S3 files were copied into the published S1 branch. Still required before lock generation: actual contracts member manifest and config implementation/dependency requests from their owners, followed by temporary composition and real locked release build. No fake members or fabricated lock. Source-tree byte hashes/build result will be recorded when that composition exists.

Publication review: root TOML, toolchain pin and structure/installation facts only; no actual credentials, personal/tenant data or downloaded executable included. Pending S1 completion is explicit; no overall READY, independent PASS or achieved product level assigned.
