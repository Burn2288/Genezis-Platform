# DEV-30 Preflight & Baseline (`BASELINE.md`)

- **Assignment:** DEV-30 — Decision Queue & Admission Decisions (`Roadmap Task №25`, `START_DEV_30_AUTHORIZED`)
- **Level:** `FUNCTIONAL_TEST`
- **Working Branch:** `dev/dev-30-decision-queue`

## 1. Exact Git Provenance

| Reference | Commit SHA | Tree SHA | Notes |
|---|---|---|---|
| **DEV-29 Accepted Delivery (DEV-30 Base)** | `fa98139d94c41fc047fe1fdaf97470e10359a3a9` | `28398e2807987af51eef5c342decf6e2deef03ff` | Untouched branch base |
| **DEV-29 Tested Source** | `7a81686c884f85c48ed4ec8833861a3efdcb7551` | `193d26d52954fd1fb3fac0cedbc954f21321480d` | CI Run `47801451914` |
| **DEV-29 Audit (`891646f4...`)** | `891646f4769d10b2e806b7f05137e736a94075d2` | — | `PASS_FOR_DEV_29_FUNCTIONAL_TEST_SCOPE` |
| **Infra `origin/main` (untouched)** | `c77318d9363f99cfdfb9e25bf8cab41a91197348` | `6bbc5e58a5ef4e035dc5af2d0b6c61071afaf832` | Controls `functional-test-ci.yml` |
| **DEV-25..28 Accepted Deliveries** | `f85a3bd5`, `b591ead9`, `185f05f8`, `be0b41ad` | — | Preserved intact |

## 2. Protected Paths (Zero Diff Required)

`docs/d2/v2/**`, `docs/d1/v2/**`, `.github/**`, `scripts/ci/**`, `Cargo.toml`, `Cargo.lock`, `apps/mini-app/package.json`, `apps/mini-app/package-lock.json`, `vendor/**`, `crates/secret_resolver/**`, `docs/development/DEV-01..29/**`.
