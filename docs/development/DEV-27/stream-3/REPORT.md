# DEV-27 Stream 3 Report — Form Draft Editor & Read-Only Preview (`FC-FORM-CONFIG`)

## Scope & Ownership
- **Stream:** `s3` (DEV-27 Wave 2)
- **Base commit:** `32ebff228251e1fde5bec5ce52e54d31c8bd9041`
- **Branch:** `s3-dev27`
- **Exclusive files modified/created (3):**
  1. `crates/runtime/src/core_ops/onboarding/form_draft.rs`
  2. `apps/mini-app/src/screens/FormEditorPanel.tsx`
  3. `docs/development/DEV-27/stream-3/REPORT.md`
- **Unmodified protected boundaries:** `onboarding/mod.rs`, `onboarding/model.rs`, `form_publish.rs`, `apps/mini-app/src/i18n/*`, `Cargo.toml`, `Cargo.lock`, `package.json`, `docs/d2/v2/*`, and all other streams' files remain untouched.

## Deliverable 1: `crates/runtime/src/core_ops/onboarding/form_draft.rs`

### `handle_form_draft_save` (`CR-04.form.draft.save.v1`)
- Strictly conforms to `docs/d2/v2/schemas/CR-04.form.draft.save.v1.schema.json` (`#[serde(deny_unknown_fields)]`, `scope: TENANT`, `idempotency_key`, `expected_version >= 1`, `write_mode: "CREATE" | "UPDATE"`).
- Rejects `BOOTSTRAP_RESTRICTED` sessions (`403 FORBIDDEN`).
- Enforces foreign tenant/community isolation (`404 COMMUNITY_NOT_FOUND` without revealing unknown/foreign communities) and role-free `OnboardingCapability::FormDraft` (`403 FORM_DRAFT_FORBIDDEN`).
- Checks idempotency via `check_idempotency` BEFORE mutating (identical replay returns original response read-only; divergent payload returns `409 IDEMPOTENCY_CONFLICT`).
- Enforces strict RU + EN bilingual validation:
  - Non-empty RU & EN text required in `rules_i18n` and in every choice's `label_i18n`.
  - Runs `parse_and_validate_form_text(ru, Some(en))` (pure-Rust NFC + trim, HTML `<`/`>` and forbidden control-char rejection, Heading `1..=100`, Intro `1..=500`, Question `1..=200`, Rules `>= 1`, total `<= 2048` scalars per locale).
  - Runs `validate_choices` (`2..=12` items, exact 1 `UNKNOWN`, exact 1 `OTHER`, unique opaque `choice_id`, unique case/NFC-normalized labels per locale, `1..=100` scalars).
- Enforces `CREATE` vs `UPDATE` & immutability invariants:
  - `CREATE`: requires `expected_version == 1` (`409 VERSION_CONFLICT` otherwise) and fails (`409 INVALID_STATE`) if the community already has any form record (draft or published). Generates `form_id = fresh_id(onboarding, "form")` at `version = 1`, `state = DRAFT`.
  - `UPDATE`: requires existing form and CAS `expected_version == latest_version` (`409 INVALID_STATE / CANNOT_EDIT_PUBLISHED_VERSION` if targeting an older `PUBLISHED` version; `409 VERSION_CONFLICT` on stale/mismatched version). Advances active `DRAFT` (`v -> v + 1`, marking superseded draft `RETIRED`) or starts a new working `DRAFT` (`v_pub + 1`) after a `PUBLISHED` version while keeping all `PUBLISHED` versions and community `current_*` pointers 100% immutable.
  - Enforces historical `ChoiceId` immutability across ever-published versions (`409 INVALID_STATE / HISTORICAL_CHOICE_KIND_IMMUTABLE` if a published `choice_id` changes `ChoiceKind`).
- Atomically records `store_idempotency`, `record_commit_receipt`, `push_audit_event(..., "dev27.form.draft.save.v1", ...)`, and `push_event(..., "form.draft.saved", ...)`. Returns `{ form_id, version, state: "DRAFT", write_mode }`.

### `handle_form_preview` (`CR-04.form.preview.v1`)
- Strictly conforms to `docs/d2/v2/schemas/CR-04.form.preview.v1.schema.json` (`#[serde(deny_unknown_fields)]`).
- Takes immutable `&OnboardingState` and returns `OnboardingOutcome::read_only` (zero mutations to forms, pointers, submissions, or outbox).
- Enforces tenant isolation (`404 FORM_VERSION_NOT_FOUND` on unknown or cross-tenant form) and role-free `OnboardingCapability::FormPreview` (`403 FORM_PREVIEW_FORBIDDEN`).
- Returns `{ form_id, version, rules_text, choices, locale, locale_fallback, rules_i18n }` with localized choice labels and schema-compliant `label_i18n`/`rules_i18n` (omitting `en` when absent).

### Rust Unit Tests (`#[cfg(test)] mod tests`)
- `create_and_update_draft_with_cas_and_idempotency`: verifies `CREATE` v1 on `comm-gamma`, untouched `UNCONFIGURED` pointers, idempotent replay, `IDEMPOTENCY_CONFLICT`, second-`CREATE` rejection, `VERSION_CONFLICT`, and `UPDATE` v1 -> v2.
- `post_publish_update_creates_new_draft_while_preserving_published_immutability`: verifies `CREATE` rejection on published `comm-alpha`, `UPDATE` creating v2 `DRAFT` with immutable v1 `PUBLISHED`, `CANNOT_EDIT_PUBLISHED_VERSION` when targeting v1 directly, and `HISTORICAL_CHOICE_KIND_IMMUTABLE`.
- `validation_rejects_missing_en_html_bounds_duplicate_labels_and_missing_kinds`: verifies missing EN rules/choice labels, HTML `<script>`, heading > 100 scalars, duplicate labels, and missing `OTHER`.
- `preview_is_read_only_localized_and_enforces_capability_and_tenant_isolation`: verifies EN/RU preview localization, exact state equality before/after preview, `403 FORBIDDEN` for applicant, and `404 NOT_FOUND` for foreign tenant.

## Deliverable 2: `apps/mini-app/src/screens/FormEditorPanel.tsx`
- Named + default export `FormEditorPanel` and `FormEditorPanelProps` (compatible with `OnboardingPanelContext` + optional `initialFormId`, `initialDraftVersion`, `currentPublishedVersion`, `canDraft`, `canPreview`, `refreshNonce`, `onDraftSaved`).
- Self-contained bilingual `COPY = { ru, en }` via `useI18n()` (no edits to `src/i18n/*`).
- Loads authoritative editor state via `readOnboardingProjection(..., view: "EDITOR")` and `previewFormVersion(...)` (`CR-04.form.preview.v1`) using `{ kind: "TENANT", tenant_id: tenantId }`.
- Structured RU + EN editor for `Heading (1..100)`, `Intro (1..500)`, `Question (1..200)`, `Rules (>=1, combined <=2048)` with live NFC scalar counters.
- Ordered `SourceChoices (2..12)` editor with move up/down, add/remove, stable `choice_id` (locked for published base choices), `kind` (`KNOWN` | `OTHER` | `UNKNOWN`), and RU/EN labels (`1..100`).
- Displays `form_id` (or New Form), active draft/published base version badge, `form-editor-unsaved-badge` whenever local state differs from last server ACK, inline localized validation errors (`form-editor-validation-errors`), `409 VERSION_CONFLICT` reload banner (`form-editor-conflict-banner` + `form-editor-reload-btn`), and Save Draft (`CREATE` / `UPDATE`) emitting `onDraftSaved(res)`.
- All requested `data-testid` hooks present: `form-editor-panel`, `form-editor-heading-ru`, `form-editor-heading-en`, `form-editor-intro-ru`, `form-editor-intro-en`, `form-editor-question-ru`, `form-editor-question-en`, `form-editor-rules-ru`, `form-editor-rules-en`, `form-editor-add-choice`, `form-editor-save-btn`, `form-editor-unsaved-badge`, `form-editor-validation-errors`.

## Verification Summary
- Local host environment has Python 3 (no `cargo`/`rustc` or `node`/`tsc` locally; full Rust `cargo test` + `tsc --noEmit && vite build` + Playwright execute in CI).
- Verified statically via Python script:
  - LF-only (`0` CR) and `0` tabs across all 3 files.
  - Balanced delimiters (`{}`, `()`, `[]`) in both `form_draft.rs` and `FormEditorPanel.tsx`.
  - Rust 1.85.0 hygiene: zero `if let ... &&` let-chains, zero `Utc::now()`/`Local::now()`, zero `#![allow(...)]` suppressions.
  - Security hygiene: zero browser storage / `document.cookie` / `console.log` / `any` / `dangerouslySetInnerHTML` patterns in `FormEditorPanel.tsx`.
  - 100% RU/EN `COPY` key parity and verified all local TS/Rust imports & exports.
  - Strict ownership check: `git diff --name-only 32ebff228251e1fde5bec5ce52e54d31c8bd9041` contains strictly the 3 S3 files.
