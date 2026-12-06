# DEV-25 Stream 2 (`s2`) — Browser Session Transport, Static Mini App Hosting, API Client, Telegram Bridge & Entry Screens

## Exclusive Owned Files (10)

1. `crates/runtime/src/core_ops/browser_session.rs` (NEW)
2. `crates/runtime/src/core_ops/mod.rs`
3. `crates/runtime/src/core_ops/http_server.rs`
4. `apps/mini-app/src/api/types.ts` (NEW)
5. `apps/mini-app/src/api/client.ts` (NEW)
6. `apps/mini-app/src/bridge/telegram.ts` (NEW)
7. `apps/mini-app/src/state/sessionContext.tsx` (NEW)
8. `apps/mini-app/src/screens/EntryGate.tsx` (NEW)
9. `apps/mini-app/src/screens/ExternalReentryView.tsx` (NEW)
10. `docs/development/DEV-25/stream-2/NOTES.md` (NEW)

Base commit: `e56dcef9199b8246271d456cf570ffc99bd37a4f` (`origin/dev/dev-25-mini-app-shell`).
Zero edits outside S2 ownership; zero subagents; zero `chrono::Utc::now()` / `Local::now()` calls; zero raw secrets in JSON, URLs, logs, or `localStorage`.

---

## 1. Rust Core Backend (`browser_session.rs`, `mod.rs`, `http_server.rs`)

- **`BrowserSessionService` (`crates/runtime/src/core_ops/browser_session.rs`):**
  - Backed by real TLS `verify-full` PostgreSQL (`dev10_identity.*` + `dev11_mfa.{state,audit}`) via `IdentityUnitOfWork::begin_core_ops_functional` and `SecretResolver` (`file:///database?version=1`, `file:///dev10_session_mac?version=1`).
  - Signs & verifies `genezis_session` (`HttpOnly; SameSite=Strict; Path=/`) and pairs `genezis_csrf` (`SameSite=Strict; Path=/`), enforcing matching `Origin` and double-submit `X-CSRF-Token == genezis_csrf` on all browser cookie mutations (`403 FORBIDDEN` on mismatch/missing).
  - Implements frozen D2 session lifecycle contracts (`CR-02.session.establish.v1`, `CR-02.session.read.v1`, `CR-02.session.refresh.v1`, `CR-02.session.revoke.v1`) and server-verified browser reentry contracts (`CR-14.assurance.browser.start.v1` -> `PENDING` -> `CR-14.assurance.browser.complete.v1` -> `CONFIRMED_ADAPTER_RESPONSE` / `CONSUMED`, writing audit receipt to `dev11_mfa.audit` so `CR-02.session.read.v1` observes updated `capability_version`).
  - Connects `home_projection.rs` (`CR-03.home.read.v1`, `CR-03.home.context.v1`, `CR-01.project.{list,read}.v1`, `CR-10.diagnostics.read.v1`, `CR-09.rule.publish.v1`, `CR-01.binding.rotate.v1`) and `preferences.rs` (`CR-02.preferences.{read,update}.v1`) to persisted `MfaState` using server-authenticated `subject_id` (allowing public unauthenticated `CR-03.home.read.v1` with `permitted_actions: []`).
  - Synthetic Functional Test Adapter endpoints (strictly gated on `live_state.session_adapter.is_some()`):
    - `POST /v2/testing/synthetic-entry`: seeds canonical DEV-25 fixtures once (respecting real DEV-12 `authority::policy::current_grant` lineage chains: `owner` without `diagnostics.read`, `owner_with_diag` with `diagnostics.read`, `admin` subset, `moderator` subset, `member` `ticket.self` only, `applicant` zero membership/grants, `foreign_owner` isolated to `proj-beta`) and returns a signed `launch_context` without setting cookies.
    - `POST /v2/testing/seed-home` & `POST /v2/testing/mutate-capability`: strictly require private `X-Functional-Session-Token` (adapter secret only, NEVER browser cookies; `401` otherwise).
  - Unit tests verify HMAC cookie/launch-context roundtrip & tamper rejection, Origin/CSRF fail-closed checks, real `authority::policy::current_grant` lineage validation for all seeded personas, independent `diagnostics.read` separation, and redacted `Debug`.
- **`core_ops/mod.rs`:**
  - Exported `pub mod browser_session; pub mod home_projection; pub mod preferences;`.
  - Constructed `BrowserSessionService` when `params.bootstrap_secrets_dir` is set and attached `.with_dev25_browser_service(...)` without breaking existing DEV-23/24 callers.
- **`core_ops/http_server.rs`:**
  - Serves static Mini App from `release_dir/web` (fallback `release_dir/static/app`).
  - `/app`, `/app/`, and extensionless SPA routes under `/app/*` return `index.html` with `Cache-Control: no-store` and strict CSP (`default-src 'self'; script-src 'self'; style-src 'self'; connect-src 'self'; img-src 'self' data:; frame-ancestors 'self' https://web.telegram.org https://*.telegram.org`).
  - `/app/assets/*` & `/app/vendor/*` serve exact MIME + `Cache-Control: public, max-age=31536000, immutable`; missing files with extension return `404 application/json` `{"error":"ASSET_NOT_FOUND"}` (never HTML fallback).
  - Routes DEV-25 `POST /v2/contracts/{childID}` (`X-Contract-Manifest: 2`, `ProductIngress` readiness) through `BrowserSessionService` with `Set-Cookie` emission, falling back to `Dispatcher` for DEV-23/24 contracts.

---

## 2. Frontend API, Bridge, Session & Entry Screens (`apps/mini-app/src/`)

- **`api/types.ts` & `api/client.ts`:** Closed TypeScript contract types aligned with `homeContext.tsx`, `callContract` (`X-Contract-Manifest: 2`, `credentials: "same-origin"`, `X-CSRF-Token` from `genezis_csrf`, timeout -> `UNKNOWN` without auto-retry, offline -> `NETWORK_OFFLINE`), `syntheticEntry`, `newRequestId`, `isApiError`, `getCsrfToken`.
- **`bridge/telegram.ts`:** Vendored `window.Telegram?.WebApp` adapter binding `--tg-*` theme colors, `--tg-viewport-height`, `--tg-viewport-stable-height`, `--safe-top`/`--safe-bottom`, and `setTelegramBackButton(visible, onClick)`; exposes explicit `TelegramBridgeSource` (`"TELEGRAM_WEBAPP" | "SYNTHETIC_ADAPTER" | "BROWSER_FALLBACK"`), never trusting `initDataUnsafe` as server authority.
- **`state/sessionContext.tsx`:** `SessionProvider` & `useSession()` probing `CR-02.session.read.v1` on mount and driving `establish`, `refresh`, and `revoke` with zero secrets/cookies in storage.
- **`screens/EntryGate.tsx` & `screens/ExternalReentryView.tsx`:** Implement exact `API_SEAMS.md` §3 `data-testid` hooks (`entry-card`, `persona-select` strictly in loopback `SYNTHETIC_ADAPTER` mode, `entry-submit-btn`, `visitor-continue-btn`, `logout-btn`, `reentry-start-btn`, `reentry-complete-btn`, `reentry-status`) using localized `useI18n()` copy and `>= 44px` touch targets.
