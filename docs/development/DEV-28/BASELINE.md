# DEV-28 Preflight & Baseline (`BASELINE.md`)

- **Assignment:** DEV-28 — Traffic Attribution & Analytics (`Roadmap Task №23`, `START_DEV_28_AUTHORIZED`)
- **Level:** `FUNCTIONAL_TEST`
- **Working Branch:** `dev/dev-28-traffic-attribution-analytics`

## 1. Exact Git Provenance & Verified Ancestry

| Reference | Commit SHA | Tree SHA | Ancestry Verified (`merge-base --is-ancestor` into DEV-28 base) |
|---|---|---|---|
| **DEV-27 Accepted Delivery (DEV-28 Base)** | `185f05f8203b2475bfd767fdeb16ead39491028f` | `94f2fbc47d5dd702476af852b27a0d40722bd3d7` | HEAD of `dev/dev-28-traffic-attribution-analytics` at creation |
| **DEV-27 Tested Source** | `a61869219d3a9cb49ec0196721714850142c321d` | `66020030b692d0114d7a239620f47b5d03c67b96` | Ancestor of `185f05f8` (`0` code delta CI -> Delivery) |
| **DEV-27 Audit (`be8f66b5...`)** | `be8f66b598af4c4da8a6ef20c84962144426077a` | — | `origin/audit/dev-27-functional-test-2026-12-07` (`PASS_FOR_DEV_27_FUNCTIONAL_TEST_SCOPE`) |
| **DEV-26 Accepted Delivery** | `b591ead942b71975e5ad754cad85b52cdeb822f3` | `03336ac7a05e7e4827ca893d70ef4e30d0dd6058` | `rc=0` |
| **DEV-25 Accepted Delivery** | `f85a3bd5da1c3a73063166e76056558ee930d1c0` | `68d953cbfbd644b31c941bef1aef41b7c8d338f8` | `rc=0` |
| **Infra `origin/main` (untouched)** | `c77318d9363f99cfdfb9e25bf8cab41a91197348` | `6bbc5e58a5ef4e035dc5af2d0b6c61071afaf832` | `rc=0` |
| **CORE-FIRST Baseline** | `a49fa63274b8dc1f443a1866dadb355177b71dba` | — | `rc=0` |

## 2. CI Infrastructure & Protected Path Invariance

- `.github/workflows/functional-test-ci.yml` and `scripts/ci/run_functional_ci.py` verified **0 diff** between `origin/main` (`c77318d9363f99cfdfb9e25bf8cab41a91197348`) and DEV-27 Accepted Delivery (`185f05f8203b2475bfd767fdeb16ead39491028f`).
- Protected paths that MUST retain 0 diff across DEV-28:
  - `docs/d2/v2/**`, `docs/d1/v2/**`, `.github/**`, `scripts/ci/**`, `Cargo.toml`, `Cargo.lock`, `apps/mini-app/package.json`, `apps/mini-app/package-lock.json`, `vendor/**`, `crates/secret_resolver/**`, `docs/development/DEV-01..27/**`.

## 3. Baseline Core Domains Snapshot (Inherited at DEV-28 Start)

- `MfaState::onboarding: OnboardingState` (`crates/runtime/src/core_ops/onboarding/model.rs`): authoritative submissions, `AttributionTouchRecord`, frozen `FormVersionRecord`/`RulesVersionRecord`, `CommunityConfigRecord` (`initial_space_policy_id`/`revision`), capabilities (`HomeRead..SubmissionSelf`), idempotency, receipts, events, audit events.
- `MfaState::privacy: PrivacyState` (`crates/runtime/src/privacy/model.rs` & `correction.rs`, `register.rs`): DEV-22 canonical `DataCategory::{AnswerSubmission, Attribution, PrivacyLedger}`, 5-lane `ConsumerLane::{Source, Projection, Jobs, Cache, Restore}`, sealed `PrivacyWatermark` (`>=37d`), `TombstoneMarker`, `CorrectionJob`.
- `MfaState::{management_ops, step_up}` (`crates/runtime/src/core_ops/management_ops.rs:1071-1175` + `onboarding/mod.rs:344-418`): synchronized `StepUpProof` consumption (`B26-01`, `B27-01`).
- `MfaState::authority` & `ux_home`: Action enums (including `Action::SubmissionPrivacy => "submission.self_or_privacy_agent"`), real `AuthorityState` + `OnboardingCapability` checks.

## 4. Non-Blocking Audit Observations Carried Into DEV-28 Design

From `DEV-27` Audit (`be8f66b598af4c4da8a6ef20c84962144426077a`):
1. Preserve consistency across Core views (single source in `OnboardingState` + `PrivacyState`, no forked submissions store).
2. Keep mobile header height compact on narrow viewports (`320px`/`390px`) in touched/new UI surfaces.
3. Reduce raw internal IDs and technical jargon in user-facing UI text; fix erroneous `"DEV-28 Queue"` wording to reference **Roadmap Task №25** (without building Task №25 queue).
4. Ensure all 18 DEV-28 screenshots frame distinct target content cleanly below the sticky header.
5. `REUSED_FORM` branch in `CR-04.onboarding.start.v1` is unlocked in `S4` via the declared synthetic trusted reentry producer under explicit `FUNCTIONAL_TEST` bounds.
