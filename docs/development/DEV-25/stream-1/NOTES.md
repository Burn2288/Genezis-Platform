# DEV-25 Stream 1 Notes — Frontend Workspace, Pinned Dependencies, Vendored Bridge & Release Packaging

- **Stream:** `s1` (Wave 1)
- **Base commit:** `7bb7f794d7ea0f3cc284c4b82a9e5a89f07485ff` (`dev/dev-25-mini-app-shell`)
- **Owned files delivered:**
  - `apps/mini-app/package.json`
  - `apps/mini-app/package-lock.json`
  - `apps/mini-app/tsconfig.json`
  - `apps/mini-app/vite.config.ts`
  - `apps/mini-app/index.html`
  - `apps/mini-app/public/vendor/telegram-web-app.js`
  - `apps/mini-app/vendor-lock.json`
  - `crates/runtime/src/core_ops/artifacts.rs`
  - `docs/development/DEV-25/stream-1/NOTES.md`

---

## 1. Frontend Workspace & Pinned Toolchain (`apps/mini-app/`)

- `package.json`: `"name": "@genezis/mini-app"`, `"private": true`, `"type": "module"`, exact pinned `"engines": { "node": "22.14.0", "npm": "10.9.2" }`, exact pinned dependencies (`react@19.0.0`, `react-dom@19.0.0`) and devDependencies (`@types/react@19.0.10`, `@types/react-dom@19.0.4`, `@vitejs/plugin-react@4.3.4`, `typescript@5.7.3`, `vite@6.1.0`), scripts `dev`, `typecheck` (`tsc --noEmit`), and `build` (`tsc --noEmit && vite build`).
- `package-lock.json`: generated using verified official `node-v22.14.0-win-x64.zip` (SHA-256 `55b639295920b219bb2acbcfa00f90393a2789095b7323f79475c9f34795f217`, `node v22.14.0`, `npm 10.9.2`) via `npm install --package-lock-only --engine-strict`. Confirmed 115 resolved lockfile entries including Linux CI platform optional dependencies (`@esbuild/linux-x64` and `@rollup/rollup-linux-x64-gnu`). Zero `node_modules/` left in repository; temporary portable Node archive deleted after lockgen.
- `tsconfig.json`: strict TypeScript `5.7.3` (`strict: true`, `jsx: "react-jsx"`, `noEmit: true`, `moduleResolution: "bundler"`, `isolatedModules: true`, `types: ["vite/client"]`, `include: ["src"]`).
- `vite.config.ts`: `base: "/app/"`, `plugins: [react()]`, `envPrefix: "VITE_"`, `build: { outDir: "dist", emptyOutDir: true, sourcemap: false, assetsDir: "assets" }`.
- `index.html`: `<html lang="ru">`, `viewport-fit=cover`, local vendored `<script src="/app/vendor/telegram-web-app.js"></script>`, `<script type="module" src="/src/main.tsx"></script>`, zero remote scripts or inline JS (compatible with strict `script-src 'self'` CSP).

---

## 2. Vendored Telegram Bridge (`apps/mini-app/public/vendor/telegram-web-app.js` & `vendor-lock.json`)

- Source: `https://telegram.org/js/telegram-web-app.js`
- Verified exact byte length: `127770` bytes
- Verified exact SHA-256: `baa788a6f686f4238db1b82ce8e76470930af7411b18b521ebb95a2c1480a267`
- Inspected API compatibility: `Telegram WebApp 6.0-9.6` (`webAppVersion = '6.0'` base with `versionAtLeast` gates up to `'9.6'`)
- Recorded in `apps/mini-app/vendor-lock.json` with `reviewer: "GENEZIS-S1"`.

---

## 3. Release Packaging & Verification (`crates/runtime/src/core_ops/artifacts.rs`)

- Preserved `create_signed_test_release(...)` intact for DEV-23 and DEV-24 backward compatibility.
- Added `pub fn create_signed_test_release_with_web_dist(...)` matching `API_SEAMS.md` §2.2:
  - Walks `web_dist_dir` rejecting symlinks, `..`, `.map`, `.env` / `.env.*`, `node_modules`, `fixtures`, `credentials`, and non-regular files.
  - Requires `index.html`, `vendor/telegram-web-app.js`, at least one `assets/*.js`, and at least one `assets/*.css`.
  - Validates `vendor-lock.json` (`sha256`/`bytes` against actual `vendor/telegram-web-app.js` bytes when declared) and computes real `vendor_lock_sha256` and `frontend_lock_sha256` (`package-lock.json` SHA-256).
  - Writes every dist file identically into both `web/<rel>` and `static/app/<rel>`, populates `sbom.json` `static_files`, computes real `assets_sha256` over `web/assets/*`, signs `release-authorization.json` with Ed25519, and self-checks via both `verify_release` and `verify_release_bundle`.
- Added unit test `create_with_web_dist_verifies_rejects_sourcemap_and_detects_tamper` covering full packaging, identical `web/` + `static/app/` layout, lockfile hashes, `web/` and `static/app/` tamper rejection (`DigestMismatch`, exit `78`), and `.map` source map rejection (`InvalidManifest`, exit `78`).
- `apps/core/src/main.rs` required no changes (`artifact verify --manifest release.json --authorization ... --release-trust ... --release-root ...` already delegates cleanly to `verify_release_bundle`).
