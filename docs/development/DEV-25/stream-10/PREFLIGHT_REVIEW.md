# DEV-25 Stream 10 — Pre-CI Static Preflight Review

- **Verdict:** `PREFLIGHT_CLEAN_FOR_WAVE4` (zero concrete defects found across Streams S1–S8 at audited base)
- **Audited Base Commit:** `da92c9fff0ef350f1d3c6786415ff70250aea200` (`origin/dev/dev-25-mini-app-shell`)
- **Audited Base Tree:** `47e70950d2afef020ebdadabc0723c672230cf47`
- **Protected `origin/main`:** `a49fa63274b8dc1f443a1866dadb355177b71dba`
- **CI Execution Status:** `NOT_RUN` (awaiting Wave 4 S9 integration and GitHub Actions `dev25-functional-01` on `--ref main`)
- **Governance Flags:** `FUNCTIONAL_TEST` | `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST` | `production_ready=false` | `achieved_level=NONE` | `external_effects_enabled=false` | `main_unchanged=true`

---

## Actionable Defects Found (Fix Before CI)

**NONE.** Static cross-file inspection across all 56 changed/added files from `a49fa63274b8dc1f443a1866dadb355177b71dba` to `da92c9fff0ef350f1d3c6786415ff70250aea200` (Rust Core backend, React/TypeScript frontend, CSS visual system, vendored Telegram bridge, and pinned Node/npm lockfiles) found **zero** concrete compile, type, import/export, wire-contract, SQL DDL, CSP, CSS, or protected-path defects.

---

## 1. Non-Blocking Observations (Verified Safe)

1. **`telegram-web-app.js` CSP interaction (`S1` / `S2`):** `apps/mini-app/public/vendor/telegram-web-app.js` contains two `document.createElement('style')` calls, both guarded (`isIframe` for iframe bridge mode and `if (initParams.tgWebAppDebug)` for debug bottom bar). In top-level Chromium without `tgWebAppDebug`, neither executes, keeping `Content-Security-Policy: default-src 'self'; script-src 'self'; style-src 'self'; ...` (`http_server.rs:63`) free of CSP console errors. React `style={{ ... }}` objects in `ActionCard.tsx`, `SafeDialog.tsx`, and `StateViews.tsx` apply properties via DOM CSSOM rather than HTML `style` attributes.
2. **Non-secret `sessionStorage` usage (`S2` / `S3`):** `sessionContext.tsx` and `homeContext.tsx` use `window.sessionStorage` strictly for non-secret UX hints (`sessionId` opaque reference, default scope selector, and safe offline summary snapshot) and clear them on sign-out / account switch. Zero session cookies, CSRF secrets, or tokens are ever stored in `localStorage` or `sessionStorage`.
3. **Wave 4 S9 boundary:** `apps/mini-app/e2e/dev25_browser.mjs`, `crates/runtime/tests/dev25_functional.rs`, and `docs/development/DEV-25/run_functional.py` are authored in parallel by S9 in Wave 4 and will be verified together once integrated prior to `dev25-functional-01`.

---

## 2. Static Audit Matrix (`a49fa632..da92c9ff`, 56 Files)

### 2.1 Protected Paths & File Hygiene

| Check | Result | Evidence |
|---|---|---|
| Protected paths untouched (`Cargo.lock`, `Cargo.toml`, `apps/core/Cargo.toml`, `crates/runtime/Cargo.toml`, `vendor/`, `docs/d2/v2/`, `DEV-10`/`DEV-11` SQL, `DEV-01..24`, `docs/auditor/`) | `PASS` | `0` protected-path modifications in `git diff --name-only a49fa632..da92c9ff` (56 files total). |
| Line endings & tabs across all 56 changed files | `PASS` | `0` CR bytes; `0` tab bytes across all `.md`, `.rs`, `.ts`, `.tsx`, `.css`, `.json` files. |
| Vendored Telegram bridge & `vendor-lock.json` | `PASS` | `apps/mini-app/public/vendor/telegram-web-app.js`: exact `127770` bytes, SHA-256 `baa788a6f686f4238db1b82ce8e76470930af7411b18b521ebb95a2c1480a267`, matching `vendor-lock.json` and `API_SEAMS.md`. |
| `package.json` & `package-lock.json` pinning | `PASS` | Exact versions (`node 22.14.0`, `npm 10.9.2`, `react 19.0.0`, `react-dom 19.0.0`, `typescript 5.7.3`, `vite 6.1.0`, `@vitejs/plugin-react 4.3.4`, `@types/react 19.0.10`, `@types/react-dom 19.0.4`); lockfile v3 (`115` packages) includes `@esbuild/linux-x64` and `@rollup/rollup-linux-x64-gnu` for `ubuntu-24.04` `npm ci --engine-strict`. |

### 2.2 Rust Core Backend (`crates/runtime/src/`)

| Check | Result | Evidence |
|---|---|---|
| Undeclared external crates vs `crates/runtime/Cargo.toml` | `PASS` | `0` undeclared crate imports across all 8 modified/added `.rs` files (`hmac`, `sha2`, `base64`, `chrono`, `serde`, `serde_json`, `sqlx`, `ed25519_dalek`, `getrandom`, `genezis_contracts` all declared in locked `Cargo.toml`). |
| Rust 1.85 / edition 2024 & wall-clock/env hazards | `PASS` | `0` runtime `Utc::now()`/`Local::now()`, `0` `set_var`/`remove_var`, `0` bare `extern "C"`, `0` `gen` keyword hits, `0` let-chains, `0` `E0716` temporary borrows. |
| `Action::DiagnosticsRead` & `Action::ALL` (`authority/model.rs`) | `PASS` | `Action::DiagnosticsRead` (`#[serde(rename = "diagnostics.read")]`) added; `Action::ALL` length `21`; `as_str()` exhaustive; zero broken `match` sites across workspace. |
| `MfaState` extensions (`mfa/mod.rs`) | `PASS` | `ux_home: UxHomeState` and `preferences: PreferencesState` both marked `#[serde(default)]`; existing struct literals in `authority_port.rs:907,1161` use `..MfaState::default()`. |
| Cross-module signatures (`mod.rs` <-> `http_server.rs` <-> `browser_session.rs` <-> `home_projection.rs` <-> `preferences.rs`) | `PASS` | All 8 `home_projection::*`, 3 `preferences::*`, and `BrowserSessionService` wiring in `cli_serve` match parameter counts, types, and return envelopes cleanly. |
| DEV-10 SQL DDL parity & `sqlx` `FromRow` | `PASS` | All `INSERT`/`UPDATE`/`SELECT` statements on `dev10_identity.{internal_identity,provider_binding,session,session_refresh_use,session_receipt,session_audit}` match column lists, `CHECK` constraints (`inactivity_seconds IN (900,86400)`, `authority_class IN ('PRIVILEGED','MEMBER','BOOTSTRAP')`, `scope_kind`/`global_owner_id`), and 14-tuple `FromRow` (within `sqlx` 16-tuple bound). |
| HTTP transport security (`http_server.rs`, `browser_session.rs`) | `PASS` | Query string stripped before static path resolution (`http_server.rs:581`); extensionless `/app/*` returns `index.html` (`no-store` + strict CSP); missing `.js`/`.css` returns `404 {"error":"ASSET_NOT_FOUND"}`; `assets/*` and `vendor/*` return `public, max-age=31536000, immutable`; separate `Set-Cookie:` header lines (`HttpOnly; SameSite=Strict`); `Origin` + double-submit `X-CSRF-Token` enforced on all 7 cookie mutations; `/v2/testing/{seed-home,mutate-capability}` strictly require `X-Functional-Session-Token`. |
| Web release packaging (`artifacts.rs`) | `PASS` | `create_signed_test_release_with_web_dist` preserves legacy `create_signed_test_release`, rejects symlinks/`..`/`.map`/`.env`/`node_modules`, requires `index.html`, `assets/*.js`, `assets/*.css`, `vendor/telegram-web-app.js`, verifies `vendor-lock.json` sha256/bytes, places files identically in `web/` and `static/app/`, hashes `frontend_lock_sha256`/`assets_sha256`/`vendor_lock_sha256`, and includes tamper rejection tests. |

### 2.3 Frontend (`apps/mini-app/`)

| Check | Result | Evidence |
|---|---|---|
| `tsconfig.json` & `vite.config.ts` & `index.html` | `PASS` | Strict TS 5.7 (`strict: true`, `noEmit: true`, `isolatedModules: true`, `jsx: "react-jsx"`, `moduleResolution: "bundler"`); Vite `base: "/app/"`, `sourcemap: false`, `envPrefix: "VITE_"`; `index.html` loads `/app/vendor/telegram-web-app.js` and `/src/main.tsx`. |
| TS/TSX imports, exports, extensions (`TS5097`), `isolatedModules` (`TS1205`) | `PASS` | `0` unresolved imports, `0` missing named/default exports, `0` `.ts`/`.tsx` extension imports, `0` value/type re-export errors across all 28 `.ts`/`.tsx` files. |
| JSX component prop types (`AppShell`, `ActionCard`, `ContextSelector`, `SafeDialog`, `StatusBadge`, `StateViews`, all screens) | `PASS` | `0` unknown or missing required JSX props across all screen and component call sites. |
| RU/EN i18n parity (`ru.ts`, `en.ts`, `index.ts`) | `PASS` | `297` nested keys in `ru.ts` == `297` nested keys in `en.ts` (`0` missing keys either way; `0` invalid `t.<path>` references across all `.tsx`/`.ts` files). |
| Frontend <-> Backend wire command parity | `PASS` | All `27` `CR-*` command IDs match identically between `apps/mini-app/src/` and `crates/runtime/src/core_ops/`; all mutations pass `X-Contract-Manifest: 2`, `credentials: "same-origin"`, and `X-CSRF-Token`. |
| Deterministic `data-testid` coverage | `PASS` | All `44` required `data-testid` hooks from `API_SEAMS.md` §3 plus `action-card-<command_id>` prefix are present. |
| Visual system & CSS a11y/motion (`tokens.css`, `global.css`) | `PASS` | `62` CSS custom properties defined (`0` undefined non-`--tg-*` variables); explicit `320px` responsive rules, `overflow-wrap`, `44px` touch targets, `:focus-visible`, `safe-area-inset-bottom`, non-color icon+text `StatusBadge`, and dual `@media (prefers-reduced-motion: reduce)` + `html[data-reduced-motion="true"]`. |
