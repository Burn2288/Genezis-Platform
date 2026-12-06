# DEV-25 Canonical API Seams, Schemas & Shared Visual System

All ten streams MUST conform strictly to the interfaces and visual system below so independent modules integrate without schema drift or visual fragmentation.

---

## 1. Pinned Toolchain, Dependencies & Vendor Digest

- **Node.js:** `22.14.0`
  - Linux CI archive `node-v22.14.0-linux-x64.tar.xz` SHA-256: `69b09dba5c8dcb05c4e4273a4340db1005abeafe3927efda2bc5b249e80437ec`
  - Windows lockgen archive `node-v22.14.0-win-x64.zip` SHA-256: `55b639295920b219bb2acbcfa00f90393a2789095b7323f79475c9f34795f217`
- **npm:** `10.9.2`
- **Pinned `apps/mini-app/package.json`:**
  - `dependencies`: `"react": "19.0.0"`, `"react-dom": "19.0.0"`
  - `devDependencies`: `"typescript": "5.7.3"`, `"vite": "6.1.0"`, `"@vitejs/plugin-react": "4.3.4"`, `"@types/react": "19.0.10"`, `"@types/react-dom": "19.0.4"`
  - `engines`: `"node": "22.14.0"`, `"npm": "10.9.2"`
  - `scripts`: `"build": "tsc --noEmit && vite build"`, `"typecheck": "tsc --noEmit"`
- **Vite config:** `base: "/app/"`, `build.outDir: "dist"`, `build.sourcemap: false`, `envPrefix: "VITE_"` (ONLY public `VITE_API_BASE` = `"/v2/contracts"` — ZERO secrets in Vite env).
- **Vendored Telegram Bridge:**
  - Source URL: `https://telegram.org/js/telegram-web-app.js`
  - Local file: `apps/mini-app/public/vendor/telegram-web-app.js` -> bundled to `dist/vendor/telegram-web-app.js` -> served at `/app/vendor/telegram-web-app.js`
  - Verified exact byte size: `127770` bytes
  - Verified SHA-256: `baa788a6f686f4238db1b82ce8e76470930af7411b18b521ebb95a2c1480a267`
  - Metadata lockfile: `apps/mini-app/vendor-lock.json` (`source_url`, `acquired_at`, `sha256`, `bytes`, `api_compatibility`, `reviewer`).

---

## 2. Core Rust Backend Seams (`crates/runtime/src/`)

### 2.1 `authority/model.rs` & `mfa/mod.rs` (S3)
- Add `Action::DiagnosticsRead` (`#[serde(rename = "diagnostics.read")]`) to `crates/runtime/src/authority/model.rs`, extending `Action::ALL` (`[Self; 21]`) and `Action::as_str`.
- Extend `MfaState` in `crates/runtime/src/mfa/mod.rs` (both `#[serde(default)]` fields):
  - `pub(crate) ux_home: crate::core_ops::home_projection::UxHomeState`
  - `pub(crate) preferences: crate::core_ops::preferences::PreferencesState`

### 2.2 `core_ops/artifacts.rs` (S1)
Preserve `create_signed_test_release(...)` intact for DEV-23/24. Add:
```rust
#[allow(clippy::too_many_arguments)]
pub fn create_signed_test_release_with_web_dist(
    release_root: &Path,
    binary_source: &Path,
    web_dist_dir: &Path,
    vendor_lock_path: &Path,
    frontend_lock_path: &Path,
    release_id: &str,
    deployment_id: &str,
    channel: &str,
    schema_version: u64,
    compatible_rollback_from: &[&str],
    compat_min_schema: u64,
    compat_max_schema: u64,
    signing_seed: [u8; 32],
    now_utc: &str,
) -> Result<CreatedReleaseBundle, ArtifactOpsError>
```
Rules:
- Reject symlinks, `..`, `.map`, `.env`, `node_modules`, and non-regular files anywhere under `web_dist_dir`.
- Require `index.html`, at least one `assets/*.js`, at least one `assets/*.css`, and `vendor/telegram-web-app.js` inside `web_dist_dir`.
- Copy every dist file identically to `web/<rel>` AND `static/app/<rel>`, list all `static/app/<rel>` files in `sbom.json` (`static_files`), compute real `assets_sha256`, copy `vendor-lock.json` and hash it (`vendor_lock_sha256`), and set `frontend_lock_sha256` to the actual SHA-256 of `frontend_lock_path` (`package-lock.json`).
- `verify_release_bundle` must succeed cleanly on the resulting bundle and fail (`EXIT_CONFIG = 78`) if any web file is tampered.

### 2.3 `core_ops/preferences.rs` (S7)
Implements durable preferences storage inside `MfaState::preferences` persisted in `dev11_mfa.state` + `dev11_mfa.audit` via `IdentityUnitOfWork::begin_core_ops_functional`:
```rust
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreferencesState {
    #[serde(default)]
    pub records: BTreeMap<String, PreferenceRecord>,
    #[serde(default)]
    pub idempotency: BTreeMap<String, StoredPrefIdempotency>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreferenceRecord {
    pub scope_kind: String, // "TENANT" | "GLOBAL_OWNER"
    pub scope_owner: String, // tenant_id for TENANT; server subject_id for GLOBAL_OWNER
    pub subject_id: String,
    pub locale: String, // "ru" | "en"
    pub reduced_motion: bool,
    pub version: u64,
    pub updated_at_secs: i64,
}
```
Contracts (`X-Contract-Manifest: 2`):
- **`CR-02.preferences.read.v1`** (`Read`):
  - Strictly conforms to `CR-02.preferences.read.v1.schema.json`.
  - Unique key `(scope_kind, scope_owner, authenticated_subject_id)` — for `GLOBAL_OWNER`, `scope_owner` is derived STRICTLY from `session.subject_id` (NEVER client-supplied UID).
  - If row missing: does NOT mutate DB; returns `{ locale: community_default_locale.unwrap_or("ru"), reduced_motion: false, version: 1 }`.
- **`CR-02.preferences.update.v1`** (`ProtectedMutation` without extra step-up; requires active session):
  - Strictly conforms to `CR-02.preferences.update.v1.schema.json` (`locale` in `["ru","en"]`, `reduced_motion: bool`, `expected_version >= 1`, non-empty `idempotency_key`).
  - First save when row absent: requires `expected_version == 1`; inserts persisted row with `version = 1` (NOT `2`).
  - Subsequent save when row exists: requires `expected_version == existing.version`; updates persisted row with `version = existing.version + 1`.
  - Same-key + same-canonical-payload replay returns original committed `{ locale, reduced_motion, version }` without advancing version; same-key + different-payload returns `409 IDEMPOTENCY_CONFLICT`; stale/mismatched `expected_version` returns `409 VERSION_CONFLICT`.
  - Never grants or alters any capability or authority record.

### 2.4 `core_ops/home_projection.rs` (S3)
Implements `UxHomeState` (inside `MfaState::ux_home`) + handlers strictly aligned with Frozen D2 schemas and `AuthorityState`:
```rust
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UxHomeState {
    #[serde(default)]
    pub projects: BTreeMap<String, HomeProjectRecord>,
    #[serde(default)]
    pub communities: BTreeMap<String, CommunityHomeConfig>,
    #[serde(default)]
    pub observations: BTreeMap<String, MemberHomeObservation>, // key: "{community_id}:{subject_id}"
}
```
Contracts (`X-Contract-Manifest: 2`):
- **`CR-03.home.read.v1`** (Public or Authenticated):
  - Strictly matches `CR-03.home.read.v1.schema.json` (no extra properties on `result`!):
    - Fields: `community_id`, `name`, `description`, `rules_version` (`integer` if `PUBLISHED`, `null` if `UNCONFIGURED`), `onboarding: { state, submission_id }`, `grant: { state, version }`, `observation` (`PRESENT|ABSENT|UNKNOWN`), `observed_at` (`RFC3339 Z` or `null`), `actions`, `permitted_actions: [{ command_id, resource_id }]`, `publication_state` (`PUBLISHED|UNCONFIGURED`), `rules` (object or `null`).
  - Public/unauthenticated visitor: receives ONLY public community summary, empty `permitted_actions: []`, safe onboarding/grant/observation defaults (`NOT_STARTED`, `NONE`, `ABSENT`, `null`), NEVER private tenant/member/diagnostics data.
  - Authenticated session: `permitted_actions` is computed dynamically from live `AuthorityState` + active grant check (`authority.has_action(...)` -> mapped command descriptors):
    - `project.read` -> `CR-01.project.read.v1`, `CR-01.project.list.v1`
    - `binding.manage` -> `CR-01.binding.stage.v1`, `CR-01.binding.activate.v1`, `CR-01.binding.rotate.v1`
    - `team.read` -> `CR-12.team.list.v1`
    - `capability.delegate` -> `CR-12.capability.invite.v1`, `CR-12.capability.revoke.v1`
    - `form.publish` -> `CR-09.rule.publish.v1`, `CR-04.form.publish.v1`
    - `access.manage` -> `CR-08.grant.grant.v1`, `CR-07.request.decide.v1`
    - `moderation.restrict` -> `CR-08.restriction.apply.v1`
    - `ticket.read` -> `CR-11.ticket.list.v1`, `ticket.self` -> `CR-11.ticket.create.v1`, `appeal.review` -> `CR-11.appeal.review.v1`
    - `diagnostics.read` -> `CR-10.diagnostics.read.v1` (ONLY when independently granted; NEVER inferred from Owner/Admin/Moderator role label!)
  - Role labels (`Owner`, `Admin`, `Moderator`, `Member`, `Applicant`) NEVER grant capabilities by themselves; empty grants yield `permitted_actions = []` regardless of role label.
- **`CR-03.home.context.v1`** (Minimal schema-compatible presentation context seam — `scope: ScopeSelector`, `input: {}`):
  - Returns safe presentation context for authenticated session:
    `{ subject_id, audience_bot_id, projects: [{ project_id, name, version, state, community_id, presentation_role, default_locale }], active_project_id, active_community_id, diagnostics_permitted: bool, future_routes_status: { project_setup: "DEV26_PENDING", team_management: "DEV26_PENDING", onboarding_forms: "DEV27_PENDING", moderation_console: "DEV28_PENDING" } }`.
  - Unauthenticated call returns `401 UNAUTHENTICATED`.
- **`CR-01.project.list.v1`** (`scope: { kind: "GLOBAL_OWNER" }`, `input: { page }`) -> `{ items: [{ project_id, name, version }], next_cursor }` strictly listing ONLY projects where the authenticated actor holds an active role/grant.
- **`CR-01.project.read.v1`** (`scope: { kind: "TENANT", tenant_id }`, `input: {}`) -> `{ project_id, name, version, state, resource_setup }` checked against `project.read` authority.
- **`CR-10.diagnostics.read.v1`** -> requires BOTH active session AND `Action::DiagnosticsRead` on the target scope; otherwise returns `403 FORBIDDEN`.
- **`CR-09.rule.publish.v1` / `CR-01.binding.rotate.v1`** (Preflight-protected target commands):
  - Enforces server-side `form.publish` / `binding.manage` capability + returns `403 FORBIDDEN` if revoked/missing, or honest `501/409` / `STEP_UP_REQUIRED` (`403`) or `NOT_IMPLEMENTED_IN_DEV25` guarded error envelope (`INVALID_STATE` when capability passes but full management UI is scheduled for DEV-26, never faking mutation success!). Specifically: if capability check fails -> `403 FORBIDDEN`; if capability passes -> `409 INVALID_STATE` (`STEP_UP_REQUIRED` / `FUTURE_ROUTE_DEV26`).

### 2.5 `core_ops/browser_session.rs` & `core_ops/http_server.rs` (S2)
- `BrowserSessionService`:
  - Uses `IdentityUnitOfWork::begin_core_ops_functional` + `dev10_identity.*` tables + `dev10_session_mac/1` (`PreparedSessionMac`) to issue, verify, refresh (generation-rotated), and revoke real server sessions!
  - Private cookie transport on `HttpResponse`:
    - `genezis_session=<v1_mac_cookie>; HttpOnly; SameSite=Strict; Path=/`
    - `genezis_csrf=<csrf_token>; SameSite=Strict; Path=/`
    - Zero secrets returned in JSON response bodies or stored in `localStorage`.
  - Origin & CSRF checks: all `POST /v2/*` browser mutations (`CR-02.preferences.update.v1`, `CR-02.session.refresh.v1`, `CR-02.session.revoke.v1`, `CR-14.assurance.browser.start.v1`, `CR-14.assurance.browser.complete.v1`, etc.) when using browser cookies MUST check matching `Origin` (loopback HTTP origin of `listen_addr` in synthetic mode) AND matching `X-CSRF-Token` header == `genezis_csrf` cookie!
  - Synthetic Functional Test Adapter Endpoints (strictly gated when `session_adapter` is configured AND request supplies valid `X-Functional-Session-Token` or explicitly flagged synthetic entry in loopback mode):
    - `POST /v2/testing/synthetic-entry`: issues a short-lived signed `launch_context` token (and seeds synthetic community/project context if not yet seeded) for a requested fixture persona (`owner`, `admin`, `moderator`, `member`, `applicant`, `owner_with_diag`, `revoked_check`) without mutating browser cookies; caller then passes `launch_context` into standard `POST /v2/contracts/CR-02.session.establish.v1` (`X-Contract-Manifest: 2`), which persists the real `dev10_identity.session` row and sets `HttpOnly; SameSite=Strict` cookies! (Also returns the CSRF token cleanly for non-browser tests, while real browser scripts read `genezis_csrf` or header/meta). Notice `applicant` can either stay unauthenticated (`visitor`) or establish a zero-grant identity (`MEMBER` role with `[]` capabilities) — NEVER granting privilege from selector!
    - `POST /v2/testing/seed-home`: strictly requires `X-Functional-Session-Token` (adapter secret only, NEVER accepts browser cookies!); seeds `UxHomeState` projects/communities/observations and `AuthorityState` explicit grants (`Role` + `BTreeSet<Action>`) in `dev11_mfa.state`.
    - `POST /v2/testing/mutate-capability`: strictly requires `X-Functional-Session-Token` (adapter secret only, NEVER accepts browser cookies!); grants or revokes an explicit capability on `AuthorityState` for Criterion 06 server-side authority change & stale-action verification!
  - `CR-14.assurance.browser.start.v1` & `CR-14.assurance.browser.complete.v1`:
    - Explicit external browser reentry flow: `start` returns `{ challenge_id, reentry_url, state: "PENDING" }` (never auto-succeeds!); `complete` requires valid server `challenge_id` + server verification -> returns `{ verified: true, state: "COMPLETED" }` only after real server acknowledgment, after which UI calls `CR-02.session.read.v1` to confirm updated server state.
- Static Hosting in `http_server.rs`:
  - Resolve static root `release_dir.join("web")` (fallback `release_dir.join("static").join("app")` if `web/` absent).
  - `GET/HEAD /app` and `GET/HEAD /app/` -> `web/index.html` (`200`, `text/html; charset=utf-8`, `Cache-Control: no-store`, strict CSP).
  - `GET/HEAD /app/<rel>` where `<rel>` is extensionless and contains no `..`, `\`, `\0`, or percent-encoded traversal -> `web/index.html` (`200`, `Cache-Control: no-store`, strict CSP) for SPA route reloads!
  - `GET/HEAD /app/<rel>` where `<rel>` has a file extension (e.g. `.js`, `.css`, `.png`, `.svg`, `.json`):
    - If exists under `web/` -> `200`, exact MIME type, `Cache-Control: public, max-age=31536000, immutable` for `assets/*` and `vendor/*`.
    - If missing -> `404 application/json` `{"error":"ASSET_NOT_FOUND"}` (NEVER HTML fallback!).
  - `/v2/*` unknown route or method/dispatch error -> ALWAYS `application/json` (NEVER HTML fallback!).

---

## 3. Shared Frontend Visual System & Structure (`apps/mini-app/`)

- **Aesthetic Direction:** "GENEZIS Editorial Slate & Teal" — crisp mobile-first Telegram WebView interface with clear visual hierarchy, dark slate ink (`#0F172A`), warm alabaster canvas (`#F7F8FA`), elevated white cards (`#FFFFFF`), deep ocean teal primary accent (`#0F766E`), amber warning (`#B45309`), crimson danger (`#B91C1C`), emerald success (`#047857`), and hairline slate borders (`#E2E8F0`), adapting cleanly when Telegram `themeParams` are present without sacrificing contrast (`>= 4.5:1`).
- **Layout & Accessibility Rules:**
  - Single-column mobile container (`max-width: 720px` centered on desktop, responsive padding `16px` down to `12px` at `320px`).
  - Zero horizontal scroll at `320px` CSS width (`min-width: 0`, `overflow-wrap: anywhere` on IDs/labels).
  - Minimum `44px × 44px` interactive touch targets on all buttons, nav links, selects, and checkboxes/switches.
  - Visible focus ring (`2px solid var(--focus-ring); outline-offset: 2px`) via `:focus-visible`.
  - Safe-area insets: `padding-bottom: calc(16px + env(safe-area-inset-bottom, 0px))` and Telegram viewport `--tg-viewport-stable-height` binding.
  - Dual Reduced Motion: `@media (prefers-reduced-motion: reduce)` AND `html[data-reduced-motion="true"]` disable transitions/animations cleanly without hiding loading text, timestamps, or status indicators.
  - Non-color status indicators: every `StatusBadge` combines distinct icon/glyph + localized text + semantic color.
- **Routes (`router.ts`):**
  - `/app/` or `/app/entry` — `EntryGate`
  - `/app/owner` — `OwnerHome`
  - `/app/admin` — `AdminHome`
  - `/app/moderator` — `ModeratorHome`
  - `/app/member` — `MemberApplicantHome` (member mode)
  - `/app/applicant` — `MemberApplicantHome` (public visitor / applicant mode)
  - `/app/settings` — `SettingsView` (RU/EN + Reduced Motion)
  - `/app/reentry` — `ExternalReentryView`
  - `/app/unavailable/:feature` — `UnavailableView` (honest DEV-26/27/28 unavailable notice)
  - Unknown `/app/*` path -> localized `UnknownRouteView` with Back / Home button.
- **Deterministic `data-testid` Hooks (for S9 Chromium CDP E2E):**
  - Header/Nav: `app-header`, `nav-home`, `nav-settings`, `nav-back`, `lang-quick-toggle`, `tg-adapter-badge`, `context-selector`
  - EntryGate: `entry-card`, `persona-select` (ONLY visible when `/app/` detects loopback `SYNTHETIC_ADAPTER` mode and clearly badged `SYNTHETIC TEST ADAPTER`), `entry-submit-btn`, `visitor-continue-btn`, `logout-btn`
  - Home views: `home-owner`, `home-admin`, `home-moderator`, `home-member`, `home-applicant`, `permitted-actions-list`, `action-card-<command_id>`, `diagnostics-panel`, `community-status-card`, `onboarding-state-badge`, `grant-state-badge`, `observation-state-badge`, `observed-at-text`, `publication-state-badge`
  - Settings: `locale-ru-btn`, `locale-en-btn`, `reduced-motion-toggle`, `preferences-save-btn`, `preferences-version`, `preferences-status`
  - Reentry: `reentry-start-btn`, `reentry-complete-btn`, `reentry-status`
  - States & Dialogs: `state-loading`, `state-empty`, `state-error`, `error-correlation-id`, `state-retry-btn`, `state-offline`, `state-unknown`, `safe-dialog`, `dialog-close-btn`, `live-announcer`

---

## 4. Contract Envelope Error Mapping (`apps/mini-app/src/api/types.ts` & `client.ts`)

Every `POST /v2/contracts/{childID}` request sends `X-Contract-Manifest: 2`, `Content-Type: application/json`, `credentials: "same-origin"`, and `X-CSRF-Token` on mutations.
Response either conforms to closed `result` schema (`{ request_id, result, correlation_id }`) or error (`{ code, correlation_id, retryable, field_errors? }` or HTTP transport JSON `{ error, correlation_id? }`). Client maps `UNAUTHENTICATED` / `SESSION_EXPIRED` -> session cleared & prompt Entry; `VERSION_CONFLICT` -> reload authoritative readback + ask fresh user intent; network timeout -> `UNKNOWN` (no auto-retry); navigator offline -> `OFFLINE_LIMITED`.
