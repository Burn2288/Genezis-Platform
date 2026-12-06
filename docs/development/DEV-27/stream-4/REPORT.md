# DEV-27 Stream 4 (`s4`) Report — Form Versions, Preview & Step-Up Publication (`FC-FORM-CONFIG`)

- **Branch:** `s4-dev27`
- **Base Commit:** `32ebff228251e1fde5bec5ce52e54d31c8bd9041` (`DEV-27 Wave 1`)
- **Exclusive Owned Files (3):**
  1. `crates/runtime/src/core_ops/onboarding/form_publish.rs`
  2. `apps/mini-app/src/screens/FormVersionsPreviewPanel.tsx`
  3. `docs/development/DEV-27/stream-4/REPORT.md`

---

## 1. Rust Backend (`crates/runtime/src/core_ops/onboarding/form_publish.rs`)

### `handle_form_publish` (`CR-04.form.publish.v1`)
- **Authorization (role-free, dual gate):** Requires BOTH explicit `OnboardingCapability::FormPublish` (`has_capability`) AND live DEV-12 `AuthorityState` `Action::FormPublish` (`home_projection::subject_has_action` -> `authority::policy::current_grant`). `subj-dev25-admin` lacks `OnboardingCapability::FormPublish` and fails closed with `403 FORBIDDEN`.
- **Schema & Validation:** Strict `#[serde(deny_unknown_fields)]` request parsing matching `CR-04.form.publish.v1.schema.json`; validates opaque IDs, `expected_version >= 1`, `rules_text`/`rules_i18n` via `parse_and_validate_form_text`, and `choices` via `validate_choices`.
- **Idempotency Ledger:** Checks `check_idempotency` on normalized payload SHA-256 before consuming Step-Up proof or applying CAS, returning stored original receipt (`mutated = false`) on identical replay and `409 IDEMPOTENCY_CONFLICT` on payload mismatch.
- **Draft CAS & Immutable History:** Requires an active `DRAFT` matching `(form_id, expected_version)` as the latest version of `form_id`; enforces historical `ChoiceId` `ChoiceKind` immutability across all published/retired versions (`CHOICE_ID_KIND_IMMUTABLE`). Consumes fresh single-use intent-bound Step-Up proof (`verify_and_consume_step_up_proof(..., "CR-04.form.publish.v1", Some(&form_id), true)`) only after preconditions pass.
- **Atomic Publication & Version Isolation (`C07`):**
  - Retires prior `PUBLISHED` versions and the consumed `DRAFT` without mutating historical fields, storing a new immutable `PUBLISHED` record at `new_version = draft.version + 1` (`>= 2`).
  - Compares normalized `rules_body` (`ru` & `en`) against the community's current `RulesVersionRecord`: unchanged body preserves `current_rules_version` and keeps all existing `IN_PROGRESS` submissions untouched on their frozen `(form_version, rules_version)`; materially changed body on a subsequent publish creates `rules_version + 1` and transitions prior `IN_PROGRESS` submissions (`rules_version < new`) to `SubmissionState::Expired` (`expiry_reason = "POLICY_REPLACED"`). `SUBMITTED` attempts are never altered.
  - Atomically updates `community.{current_form_id, current_form_version, current_rules_version, version, updated_at_secs}` and records idempotency, `CommitReceipt`, audit event (`dev27.form.publish.v1`), and domain event (`dev27.form.published.v1`).

### `handle_form_versions_list` (`CR-04.form.versions.list.v1`)
- Strictly read-only (`OnboardingOutcome::read_only`), requiring `OnboardingCapability::FormConfigure` on `(tenant_id, community_id)` without leaking cross-tenant form existence.
- Sorts versions ascending, filters `version > after_version.unwrap_or(0)`, paginates `limit` (`1..=100`, default `25`), computes `next_after_version`, and serializes `{ version, state, published_at }` strictly matching `CR-04.form.versions.list.v1.schema.json`.

### Unit Tests (`#[cfg(test)] mod tests`)
1. `publish_enforces_step_up_admin_denial_cas_and_updates_pointers_atomically`: verifies `admin` `403`, missing Step-Up `403`, stale CAS `409` preserving Step-Up proof, valid publish (`v1 DRAFT` -> `v2 PUBLISHED`, pointers advanced), and idempotent replay (`mutated = false`).
2. `choice_only_publish_preserves_in_progress_while_rules_change_expires_policy_replaced`: verifies choice/heading-only publish keeps `rules_version = 1` and preserves `IN_PROGRESS` submissions + historical `v2` choices; rules-body change increments `rules_version = 2`, expires `IN_PROGRESS` as `EXPIRED / POLICY_REPLACED`, leaves `SUBMITTED` untouched, and validates cursor pagination in `CR-04.form.versions.list.v1`.
3. `choice_id_kind_immutability_is_enforced_across_published_versions`: verifies repurposing a historical published `choice_id` (`KNOWN` -> `OTHER`) is rejected `409 CHOICE_ID_KIND_IMMUTABLE`.

---

## 2. Frontend (`apps/mini-app/src/screens/FormVersionsPreviewPanel.tsx`)

- Self-contained bilingual `COPY = { ru, en }` via `useI18n()` (zero edits to `src/i18n/*`).
- Lists immutable version history (`CR-04.form.versions.list.v1`) with `DRAFT` / `PUBLISHED` / `RETIRED` `StatusBadge` indicators, UTC `formatUtcDateTime`, current-pointer badge, and cursor pagination.
- Opens read-only preview (`CR-04.form.preview.v1`) inside accessible `SafeDialog` (`data-testid="form-preview-dialog"`) with RU/EN toggle (`form-preview-locale-switch`), structured 4-paragraph display (`parseFormText`), and explicit notice that preview never changes current published pointers or creates submissions.
- Renders Step-Up gated publication section (`form-publish-section`) with role-free capability check (`can_publish`), explicit impact summary (`form-publish-impact-note`), intent-bound `<StepUpPanel scope={{ kind: "TENANT", tenant_id: tenantId }} intentCommandId="CR-04.form.publish.v1" intentTargetId={resolvedFormId} />`, and confirmation button (`form-publish-confirm-btn`) that fetches authoritative saved draft payload if not passed by parent and resets single-use proof cleanly after commit.
- Deterministic `data-testid` hooks: `form-versions-panel`, `form-versions-list`, `form-preview-btn`, `form-preview-dialog`, `form-preview-locale-switch`, `form-publish-section`, `form-publish-confirm-btn`, `form-publish-impact-note`.

---

## 3. Static Verification

- Strictly 3 exclusive S4 files modified/created; zero edits to protected or peer-owned files.
- LF-only (`0` CR), `0` tabs, balanced `{}` / `()` / `[]`, zero Rust 1.85 let-chains, zero `chrono::Utc::now()`/`Local::now()`, zero `localStorage`/`sessionStorage`/URL writes, zero subagents.
