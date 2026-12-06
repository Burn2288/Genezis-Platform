# DEV-27 Wave 2 — Stream 2 (`s2`) Report

- **Stream:** `s2` (Community Home, Description & Rules Settings — `FC-ENTRY-HOME`, 9%)
- **Branch:** `s2-dev27` (rebased cleanly on Wave 1 base `32ebff228251e1fde5bec5ce52e54d31c8bd9041`)
- **Governance Level:** `FUNCTIONAL_TEST` (`production_ready=false`, `achieved_level=NONE`, `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`)
- **Delegation Compliance:** Executed personally by `s2` using non-agent tools only (zero subagents, zero nested swarms).

## 1. Owned Files Modified / Created

Strictly limited to the 3 exclusive files assigned in `docs/development/DEV-27/OWNERSHIP.md` and Board `#305`:

1. `crates/runtime/src/core_ops/onboarding/community_settings.rs` (MODIFIED — replaced Wave 1 stub with full `CR-01.settings.read.v1` and `CR-01.settings.update.v1` implementation + unit tests)
2. `apps/mini-app/src/screens/CommunityHomeView.tsx` (NEW — bilingual `FC-ENTRY-HOME` community home view with structured published rules, strictly separated personal onboarding projection, and Step-Up-guarded inline description editor)
3. `docs/development/DEV-27/stream-2/REPORT.md` (NEW — this report)

Zero out-of-scope files were modified (`onboarding/mod.rs`, `onboarding/model.rs`, `home_projection.rs`, `browser_session.rs`, `i18n/*`, `Cargo.toml`, `Cargo.lock`, `vendor/*`, `docs/d2/v2/*` untouched).

## 2. Backend Implementation (`community_settings.rs`)

### `CR-01.settings.read.v1` (`handle_settings_read`)
- Strictly conforms to Frozen D2 `CR-01.settings.read.v1.schema.json` (`SETTINGS` view, `#[serde(deny_unknown_fields)]`).
- Rejects `BOOTSTRAP_RESTRICTED` sessions (`403 FORBIDDEN`) and unauthenticated contexts (`401 UNAUTHENTICATED`).
- Enforces tenant isolation fail-closed: nonexistent tenants, cross-tenant communities, or callers without access in `tenant_id` receive `404 NOT_FOUND` (`COMMUNITY_NOT_FOUND`) without leaking existence.
- Evaluates explicit role-free capabilities (`OnboardingCapability::HomeRead` / `OnboardingCapability::SettingsConfigure`) on `(tenant_id, community_id)` or tenant scope.
- Returns `{ locale, timezone, version, community: { community_id, version, description } | null, view: "SETTINGS" }` with `OnboardingOutcome::read_only(...)`.

### `CR-01.settings.update.v1` (`handle_settings_update`)
- Strictly conforms to Frozen D2 `CR-01.settings.update.v1.schema.json` (`#[serde(deny_unknown_fields)]`, result `{ locale: "ru" | "en", version: >= 2 }`).
- Supports both DEV-27 intents:
  - `COMMUNITY_HOME`: validates `description` via pure-Rust `contains_html_or_forbidden_control` + `normalize_nfc_trim` + `1..=MAX_DESCRIPTION_LEN` (`1024`), CAS checks `expected_version == community.version` (`409 VERSION_CONFLICT` / `COMMUNITY_VERSION_CONFLICT`), requires explicit `OnboardingCapability::SettingsConfigure` on `(tenant_id, community_id)`, requires fresh single-use intent-bound Step-Up proof for `CR-01.settings.update.v1` bound to `Some(community_id)`. Updates `community.description`, `community.version += 1`, `updated_at_secs = ctx.now_secs`. Zero capability/grant modifications.
  - `TENANT_PRESENTATION`: validates `locale` (`"ru" | "en"`), CAS checks `expected_version == tenant.version` (`409 VERSION_CONFLICT` / `TENANT_PRESENTATION_VERSION_CONFLICT`), requires `has_tenant_capability(..., SettingsConfigure)`, requires fresh single-use intent-bound Step-Up proof bound to `Some(tenant_id)`. Updates `tenant.locale`, `tenant.version += 1`, `updated_at_secs = ctx.now_secs`.
  - Unsupported intents (`DETECTOR_EXCEPTIONS` -> `409 INVALID_STATE`, unknown -> `404 NOT_FOUND`) fail safely.
- Precondition ordering guarantees in-memory & DB atomicity: validation -> tenant isolation -> capability check -> `check_idempotency` (replays identical request without consuming Step-Up proof or mutating; conflicts with `409 IDEMPOTENCY_CONFLICT` on payload mismatch) -> CAS version check (preserves Step-Up proof on stale version conflict) -> `verify_and_consume_step_up_proof` (ZERO new writers to `StepUpState`) -> state mutation -> `store_idempotency` + `record_commit_receipt` + `push_audit_event` + `push_event`.
- Zero ambient `Utc::now()` / `Local::now()` calls (uses `ctx.now_secs` only); Rust 1.85.0 compatible (zero let-chains, explicit turbofish/type annotations).

### Unit Tests (`#[cfg(test)] mod tests`)
1. `settings_read_returns_community_and_hides_foreign_communities` — verifies `SETTINGS` read with/without `community_id` and `404` cross-tenant/foreign-subject isolation.
2. `community_home_update_enforces_step_up_cas_idempotency_and_zero_grant_mutation` — verifies role-free `403` for admin lacking `SettingsConfigure`, missing proof rejection, wrong-target proof rejection, stale CAS `409` without burning proof, NFC Cyrillic normalization + atomic commit + zero `grants` mutation, identical idempotency replay, payload-mismatch `409 IDEMPOTENCY_CONFLICT`, and consumed proof replay `409 INVALID_STATE`.
3. `tenant_presentation_update_and_validation_guards` — verifies HTML rejection (`400`), `DETECTOR_EXCEPTIONS` safe rejection (`409`), and `TENANT_PRESENTATION` locale update with tenant-bound Step-Up proof.

## 3. Frontend Implementation (`CommunityHomeView.tsx`)

- Exports named + default `CommunityHomeView` matching `{ onNavigateForms?, onNavigateOnboarding?, onNavigateSettings?, initialCommunityId? }`.
- Natively bilingual (`COPY = { ru, en }`) using `useI18n()` without touching `i18n/*`.
- Reads live server state via `readCommunityHome`, `readOnboardingProjection` (`EDITOR` and `SELF` views), and `readSettings`.
- Compact mobile-first layout (`320px`-safe, `>= 44px` touch targets, zero raw ID clutter):
  - **Public Community Projection (`community-public-card`):** community selector (`comm-alpha`, `comm-gamma`, tenant-scoped), verbatim name/description (`community-description-text`), publication status badge (`community-publication-badge`), published rules (`community-rules-text`) parsed cleanly into structured sections via `parseFormText` with explicit language label (`RU`/`EN`) and `rules_version` (never hardcoded, never auto-checked consent), or honest `UNCONFIGURED` empty state.
  - **Authorized Inline Description Editor (`community-edit-description-toggle`):** rendered ONLY when server capability `can_configure_settings` is granted; embeds `<StepUpPanel scope={scope} intentCommandId="CR-01.settings.update.v1" intentTargetId={selectedCommunityId} ... />`, explicitly states description edits never change permissions, clears single-use proof immediately after consumption/error, handles `VERSION_CONFLICT` and `UNKNOWN` outcomes honestly.
  - **Personal Onboarding Status Projection (`community-personal-card`):** rendered ONLY when `session.authenticated`, showing caller-only `onboarding.state`, `grant_state`, `membership_observation`, and UTC timestamps (zero other users' data; public visitors see a neutral read-only notice).
  - **Action Bar (`community-start-onboarding-btn`):** honest state-aware CTA disabled when `UNCONFIGURED` or offline.
- Zero `localStorage`, `sessionStorage`, or URL secret persistence.

## 4. Verification Summary

- Host environment lacks local `cargo` and `node`/`tsc`; full compilation, Rust unit tests (`cargo +1.85.0 test --locked`), TypeScript check (`tsc --noEmit`), Vite bundle (`vite build`), and Playwright functional assertions run in Linux CI (`ubuntu-24.04`).
- Local static verification executed via Python across all 3 owned files:
  - LF-only line endings (`0` CR bytes) and `0` tab characters across all 3 files.
  - Balanced braces/brackets/parentheses verified.
  - Zero `Utc::now()`, `Local::now()`, Rust let-chains (`if let ... &&`), `localStorage`, `sessionStorage`, or forbidden paths.
  - Cross-checked all Rust imports/signatures against `onboarding/mod.rs` and `onboarding/model.rs`, and all TypeScript imports/props/required `data-testid` attributes against `onboarding.ts`, `types.ts`, `StepUpPanel.tsx`, `StateViews.tsx`, and `StatusBadge.tsx`.
