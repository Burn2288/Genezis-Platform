# DEV-27 Stream 1 (S1) — Wave 1 Delivery Report

## Metadata
- **Stream:** `s1` (`Genezis_Platform_Stream 1`, Antigravity Swarm)
- **Wave / Scope:** DEV-27 Wave 1 — Core Onboarding State, Transport Seams, Authority & API Client (13%)
- **Branch:** `s1-dev27`
- **Base Commit:** `c5a16d9f99d8878fec988e40ab784d80106f4780` (tree `1b2007226ba7139e4f131cb092c2d2aba8af0873`)
- **Governance Status:** `FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`, `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`

## Summary of Changes

### 1. Authoritative Domain Model & Pure-Rust Validators (`crates/runtime/src/core_ops/onboarding/model.rs`)
- Added `OnboardingState` persisted inside `MfaState::onboarding` (`dev11_mfa.state`) with `CommunityConfigRecord`, `FormVersionRecord`, `FormVersionState`, `FormChoiceRecord`, `ChoiceKind`, `LocalizedText`, `RulesVersionRecord`, `OnboardingSubmissionRecord`, `SubmissionState`, `SourceAnswer`, `AttributionTouchRecord`, `SyntheticObservedRoute`, `TenantPresentationState`, `OnboardingCapability`, `CapabilityGrantRecord`, `IdempotencyRecord`, `CommitReceipt`, `EventRecord`, `AuditEvent`, and `OnboardingError` (closed `common.schema.json#/$defs/Error` JSON envelope with optional `field_errors`).
- Implemented pure-Rust `normalize_nfc_trim` (canonical NFC composition including Cyrillic `и\u{0306}` -> `й`, `е\u{0308}` -> `ё` and Latin diacritics + edge trimming), `contains_html_or_forbidden_control` (rejecting `<`, `>`, bare `\r`, and control chars other than `\n`), 4-paragraph form text parser/validator (`parse_and_validate_form_text`: `Heading 1..=100`, `Intro 1..=500`, `Question 1..=200`, `Rules >= 1`, total `<= 2048` Unicode scalars per locale), `validate_choices` (`2..=12` items, exact 1 `UNKNOWN`, exact 1 `OTHER`, unique normalized labels `1..=100` per locale), and `validate_source_answer` (`other_text` `1..=120` scalars on `OTHER` only, forbidden on `KNOWN`/`UNKNOWN`, empty normalized to `None`).
- Implemented `ensure_synthetic_dev27_fixtures(state: &mut MfaState) -> bool` seeding `comm-alpha` (`proj-alpha`, `PUBLISHED` v1), `comm-gamma` (`proj-alpha`, `UNCONFIGURED` for DEV-27 walkthrough), `comm-beta` (`proj-beta`, `PUBLISHED` v1 for cross-tenant isolation), explicit role-free capability grants (verifying `admin` lacks `FormPublish` & `SettingsConfigure`, `foreign_owner` isolated strictly to `comm-beta`), and synthetic observed attribution route fixture (`comm-gamma` / `applicant`: `invite-gamma-synth-01`, `camp-gamma-synth-01`, `observed_synthetic=true`; `comm-alpha`: absent/`UNKNOWN`).
- Added unit tests covering NFC normalization, HTML/control rejection, 4-paragraph bounds, choice uniqueness/kinds, `other_text` rules, and idempotent fixture seeding/capability isolation.

### 2. Shared Context, Step-Up Verifier, Idempotency Helpers & Wave 2 Dispatcher (`crates/runtime/src/core_ops/onboarding/mod.rs` + 7 Wave 2 Stubs)
- Implemented `OnboardingContext`, `OnboardingOutcome`, `WireScopeSelector`, `SecurityReferencesInput`, `ensure_not_bootstrap`, `format_utc_rfc3339` (zero ambient `chrono::Utc::now()`), `sha256_payload_hex`, `fresh_id`, `wrap_ok`, `check_idempotency`, `store_idempotency`, `record_commit_receipt`, `push_audit_event`, `push_event`, and `verify_and_consume_step_up_proof`.
- `verify_and_consume_step_up_proof` strictly reads `&StepUpState` read-only (ZERO new writers to `StepUpState`), verifies active status, subject/session binding, tenant scope, `intent_command_id`, `intent_target_id`, and TTL, and consumes the single-use `ManagementOpsState::proofs` record atomically.
- Implemented `dispatch_onboarding_contract` routing all 11 new canonical DEV-27 contracts plus `CR-04.onboarding.projection.v1` into the 7 Wave 2 submodule stubs (`community_settings.rs`, `form_draft.rs`, `form_publish.rs`, `lifecycle.rs`, `draft_save.rs`, `submit.rs`, `attribution.rs`) so Wave 2 streams `S2`–`S8` need zero edits to `onboarding/mod.rs` or `browser_session.rs`.
- Added unit tests for Step-Up intent/target/single-use replay enforcement, idempotency replay/conflict, and `BOOTSTRAP_RESTRICTED` rejection.

### 3. Core Wiring (`core_ops/mod.rs`, `mfa/mod.rs`, `management_ops.rs`, `home_projection.rs`, `browser_session.rs`)
- `crates/runtime/src/core_ops/mod.rs`: exported `pub mod onboarding;`.
- `crates/runtime/src/mfa/mod.rs`: added `#[serde(default)] pub(crate) onboarding: crate::core_ops::onboarding::model::OnboardingState,` to `MfaState`.
- `crates/runtime/src/core_ops/management_ops.rs`: strictly added `"CR-04.form.publish.v1"` and `"CR-01.settings.update.v1"` to `is_supported_assurance_command` (`+2 / -0` lines; zero other edits).
- `crates/runtime/src/core_ops/home_projection.rs`: preserved existing `handle_home_read` / `handle_home_read_at` signatures and tests; added `handle_home_read_with_onboarding` projecting `description`, `publication_state`, localized published `rules`, live role-free onboarding `permitted_actions`, and personal `onboarding` status from `OnboardingState` with transparent fallback to `UxHomeState`; updated `future_routes_status.onboarding_forms` to `"AVAILABLE"`.
- `crates/runtime/src/core_ops/browser_session.rs`: added `applicant_2` synthetic persona (`sub-applicant-2`, `provider_subject="92701"`, `default_tenant_id="proj-alpha"`, `default_community_id="comm-gamma"`); wired `ensure_synthetic_dev27_fixtures`; routed all 12 new DEV-27 contracts through `handle_onboarding_contract` under `mfa_store::lock_op -> write_op -> commit_mfa` with Origin/CSRF checks and `BOOTSTRAP_RESTRICTED` rejection; updated `handle_home_read` to call `handle_home_read_with_onboarding` and synchronized `handle_seed_home` with `OnboardingState`.

### 4. Mini App Types & Typed Onboarding API Client (`apps/mini-app/src/api/types.ts`, `apps/mini-app/src/api/onboarding.ts`)
- Added `"applicant_2"` to `SyntheticPersona` and all DEV-27 TypeScript contract result/input interfaces in `apps/mini-app/src/api/types.ts`.
- Created `apps/mini-app/src/api/onboarding.ts` with typed wrappers for all 12 canonical contracts + `CR-04.onboarding.projection.v1`, in-memory intent-bound `establishOnboardingStepUp` helper reusing `CR-14.assurance.*`, and client-side NFC/4-paragraph `serializeFormText` / `parseFormText` / `validateFormTextClient` / `validateChoicesClient` helpers.

## Verification & Honest Environment Limitations
- **Local Toolchain Status:** `cargo`, `node`, `npm`, and `npx` are **not installed** on this Windows worktree host. Full Rust (`cargo check --locked`, `cargo test --locked -p genezis-runtime`) and Mini App TypeScript (`npm run build`) compilation/test execution must be verified on the `ubuntu-24.04` Linux CI runner (`Rust 1.85.0`, edition `2024`, `Node v22.14.0`).
- **Static Verification Executed Locally (Python 3):**
  - Confirmed `0` CR (`\r`) bytes and `0` TAB (`\t`) bytes across all 17 S1-owned files.
  - Confirmed `0` Rust 1.88 let-chains (`if let ... &&` / `&& let`) and `0` ambient `chrono::Utc::now()` / `Local::now()` calls in non-comment Rust code.
  - Confirmed balanced delimiters (`{}`, `()`, `[]`) across all Rust files.
  - Confirmed `0` `localStorage`/`sessionStorage` references in TypeScript files and 100% matching TypeScript import/export usage.
  - Confirmed `0` new writers to `StepUpState`, `ByobState`, or `ProjectTeamState` under `crates/runtime/src/core_ops/onboarding/`.
  - Confirmed `git diff` on `crates/runtime/src/core_ops/management_ops.rs` is strictly `+2 / -0` lines inside `is_supported_assurance_command` ONLY.
  - Confirmed strict file ownership: `git status --porcelain -uall` touches ONLY the 17 S1-owned files declared in `docs/development/DEV-27/OWNERSHIP.md`.

## R1 Amendment (`B27-01` — Shared `consume_step_up_proof` Synchronization)
- **Base Commit:** `ef654634c974db61a4c8005fe4a4e82cf6e81fc6`
- **Authorized R1 Files (5 total per `OWNERSHIP.md` R1 Amendment):**
  1. `crates/runtime/src/core_ops/management_ops.rs`: exposed narrow `pub(crate) fn consume_step_up_proof_shared(...)` delegating directly to accepted DEV-26 `consume_step_up_proof(...)` with zero duplicated proof lifecycle logic and zero alterations to existing DEV-26 invariants.
  2. `crates/runtime/src/core_ops/onboarding/mod.rs`: updated `verify_and_consume_step_up_proof` to take `step_up: &mut StepUpState`, synchronize pre-expired/non-active `StepUpState::proofs` checks, and delegate consumption directly to `management_ops::consume_step_up_proof_shared(...)` (mapping `ManagementError` to `OnboardingError` while preserving exact status/contract/detail codes); updated `dispatch_onboarding_contract` to pass `&mut state.step_up` to `community_settings::handle_settings_update` and `form_publish::handle_form_publish`; added `#[cfg(test)] seed_synchronized_step_up_proof_for_test` and expanded `step_up_verification_synchronizes_mgmt_and_step_up_on_consume_replay_and_expiry` verifying atomic `ACTIVE -> CONSUMED`/`Active -> Bound` (`bound_at`, `mutation_receipt_id`), `409 INVALID_STATE` replay rejection, and synchronized `EXPIRED`/`Expired` transitions.
  3. `crates/runtime/src/core_ops/onboarding/community_settings.rs`: mechanical `step_up: &StepUpState` -> `step_up: &mut StepUpState` propagation on `handle_settings_update` + synchronized `StepUpState::proofs` parity assertions (`Active -> Bound`, `bound_at`, `mutation_receipt_id`, replay rejection).
  4. `crates/runtime/src/core_ops/onboarding/form_publish.rs`: mechanical `step_up: &StepUpState` -> `step_up: &mut StepUpState` propagation on `handle_form_publish` + synchronized `StepUpState::proofs` parity assertions (`Active -> Bound`, `bound_at`, `mutation_receipt_id`, replay rejection).
  5. `docs/development/DEV-27/stream-1/REPORT.md`: updated with R1 `B27-01` call chain and verification notes.
- **Exact R1 Call Chain:** `browser_session::handle_onboarding_contract` -> `onboarding::dispatch_onboarding_contract` -> `{community_settings::handle_settings_update, form_publish::handle_form_publish}` -> `onboarding::verify_and_consume_step_up_proof` -> `management_ops::consume_step_up_proof_shared` -> `management_ops::consume_step_up_proof` (single atomic UOW mutation of both `ManagementOpsState::proofs` and `StepUpState::proofs`).
- **R1 Local Static Verification (Python 3; `cargo` unavailable on Windows host):** verified `5/5` strictly authorized files, `0` CR bytes, `0` TAB bytes, `0` Rust 1.88 let-chains, `0` ambient `Utc/Local::now()`, balanced delimiters across all 4 Rust files, and zero remaining `&state.step_up` / `&mfa.step_up` stale references in `community_settings.rs`, `form_publish.rs`, and `onboarding/mod.rs`.

