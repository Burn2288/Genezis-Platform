# DEV-25 Stream 7 (`s7`) — RU/EN Localization, Durable Preferences Backend & `SettingsView`

## Exclusive Owned Files

1. `crates/runtime/src/core_ops/preferences.rs`
2. `apps/mini-app/src/i18n/ru.ts`
3. `apps/mini-app/src/i18n/en.ts`
4. `apps/mini-app/src/i18n/index.ts`
5. `apps/mini-app/src/state/preferencesContext.tsx`
6. `apps/mini-app/src/screens/SettingsView.tsx`
7. `docs/development/DEV-25/stream-7/NOTES.md`

Base commit: `7bb7f794d7ea0f3cc284c4b82a9e5a89f07485ff` (`dev/dev-25-mini-app-shell`).
Zero changes outside S7 ownership; zero `chrono::Utc::now()` / `Local::now()` calls; zero raw secrets.

---

## 1. Durable Preferences Backend (`crates/runtime/src/core_ops/preferences.rs`)

- **Persisted State:** `PreferencesState { records: BTreeMap<String, PreferenceRecord>, idempotency: BTreeMap<String, StoredPrefIdempotency> }` stored under `MfaState::preferences` (`#[serde(default)]`).
- **Keying & Authority Isolation:**
  - `TENANT`: `TENANT:{tenant_id}:{subject_id}`
  - `GLOBAL_OWNER`: `GLOBAL_OWNER:{subject_id}:{subject_id}` (`subject_id` always comes from the server-authenticated session; client `scope` with extra fields such as `subject_id` is rejected `400 INVALID_REQUEST / UNKNOWN_FIELD`).
  - Never creates or mutates any authority/grant/role record.
- **`handle_preferences_read(state, subject_id, req_val, default_community_locale)` (`CR-02.preferences.read.v1`):**
  - Strictly validates `CR-02.preferences.read.v1.schema.json` (`additionalProperties: false`, empty `input: {}`).
  - Absent row returns `{ locale: default_community_locale_or_ru, reduced_motion: false, version: 1 }` without writing any row.
- **`handle_preferences_update(state, subject_id, req_val, now_secs)` (`CR-02.preferences.update.v1`):**
  - Strictly validates `CR-02.preferences.update.v1.schema.json` (`input.locale` strictly lowercase `"ru" | "en"`, `input.reduced_motion: bool`, `expected_version >= 1`, non-empty `idempotency_key <= 128`).
  - Same-key + same canonical SHA-256 payload returns original committed `{ locale, reduced_motion, version }` with `mutated = false`.
  - Same-key + different payload returns `409 IDEMPOTENCY_CONFLICT`.
  - Absent row + `expected_version == 1` inserts persisted row at `version = 1` (`mutated = true`); absent row + `expected_version != 1` returns `409 VERSION_CONFLICT`.
  - Existing row requires `expected_version == record.version` and increments to `record.version + 1` (`mutated = true`); mismatch returns `409 VERSION_CONFLICT`.
- **Envelope Helpers:** `PrefError::to_error_envelope(correlation_id)` and `wrap_preferences_result_envelope(request_id, result, correlation_id)` conform strictly to contract manifest 2 closed envelopes.
- **Unit Tests (`#[cfg(test)] mod tests`):**
  1. `absent_row_read_returns_fallback_without_creating_row`
  2. `first_save_creates_version_1_and_subsequent_save_increments_with_cas_and_idempotency`
  3. `global_owner_isolates_distinct_subjects_and_rejects_extra_schema_fields`

---

## 2. RU/EN Localization (`apps/mini-app/src/i18n/{ru.ts,en.ts,index.ts}`)

- Strongly-typed `Translations` interface enforcing 100% key parity across Russian (`ru`) and English (`en`).
- Canonical wire locale is strictly `"ru" | "en"` (UI pills label `"RU"` / `"EN"` without sending uppercase wire values).
- Exports: `Locale`, `SUPPORTED_LOCALES`, `Translations`, `ru`, `en`, `normalizeLocale`, `getTranslations`, `formatUtcDateTime(isoUtc, locale)` (via `Intl.DateTimeFormat` in UTC with safe fallback), `translateErrorCode(code, locale)` (covering all 43 `common.schema.json` error codes plus transport/UI codes `UNKNOWN`, `NETWORK_OFFLINE`, `OFFLINE_LIMITED`, `ASSET_NOT_FOUND`, `UNSUPPORTED_CONTRACT_MANIFEST`, `NOT_READY`, `SHUTTING_DOWN_DRAIN`, `FUTURE_ROUTE_DEV26`), `I18nContext`, `I18nProvider`, and `useI18n()`.
- Enum alignment (`CR-03.home.read.v1.schema.json` & `api/types.ts`): `states.onboarding` includes `IN_PROGRESS` and `EXPIRED`, `states.grant` includes `GRANTED`, and `states.project` includes `DISABLED` with 100% RU/EN key parity.

---

## 3. Preferences State & `SettingsView` (`preferencesContext.tsx`, `SettingsView.tsx`)

- **`PreferencesProvider` & `usePreferences()`:**
  - Automatically loads `CR-02.preferences.read.v1` when authenticated session or scope changes (falls back to community/browser `"ru"` when unauthenticated).
  - `savePreferences({ locale, reduced_motion })` generates unique `request_id` + `idempotency_key`, sends `CR-02.preferences.update.v1` with `X-Contract-Manifest: 2`, `credentials: "same-origin"`, `X-CSRF-Token` from `genezis_csrf` cookie, and `expected_version`.
  - On `VERSION_CONFLICT`, reloads authoritative server state via `CR-02.preferences.read.v1` and surfaces conflict notice without silently overwriting; on `UNKNOWN` network timeout, never auto-retries; on `UNAUTHENTICATED`/`SESSION_EXPIRED`, invokes `onUnauthenticated`.
  - Keeps `document.documentElement.lang = locale` and `document.documentElement.dataset.reducedMotion = String(reducedMotion || osReducedMotion)` synchronized live with both server preference and `prefers-reduced-motion: reduce`.
  - Provides `I18nContext.Provider` directly so every consumer calling `useI18n()` stays reactive with zero circular dependencies.
- **`SettingsView`:**
  - Deterministic `data-testid` hooks: `settings-view`, `locale-ru-btn`, `locale-en-btn`, `reduced-motion-toggle`, `preferences-save-btn`, `preferences-version`, `preferences-status`, plus `state-loading`, `state-offline`, `state-unknown`, `state-error`, `error-correlation-id`, `state-retry-btn`.
  - Uses non-color status badges (icon glyph + localized label + tone class), `>= 44px` touch targets, accessible `<fieldset>` / `role="switch"` / `aria-pressed` / `aria-live="polite"`, zero horizontal overflow at `320px`, and explicit explanation that reduced motion combines OS `prefers-reduced-motion` with server preference and never alters capabilities.
