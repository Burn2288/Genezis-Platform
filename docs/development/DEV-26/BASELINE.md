# DEV-26 Baseline & Controlled Main Reconciliation

- **Repository:** `https://github.com/Burn2288/Genezis-Platform`
- **Working Branch:** `dev/dev-26-project-team-bot-management`
- **Active Level:** `FUNCTIONAL_TEST` (`START_DEV_26_AUTHORIZED`, Owner + Chief Auditor №9)
- **Merge Policy:** `DEV-26` MUST NOT merge into `main`; next planned merge milestone is `DEV-30`.

## 1. Verified Source & Baseline Hashes

| Artifact / Ref | Commit SHA | Tree SHA | Verification |
|---|---|---|---|
| **Historical CORE-FIRST (`main` base)** | `a49fa63274b8dc1f443a1866dadb355177b71dba` | `d6849473ba2b269d09859f368edf7c5a3e745874` | `merge-base(origin/main, origin/dev/dev-25-mini-app-shell)` |
| **Current Infra `origin/main`** | `c77318d9363f99cfdfb9e25bf8cab41a91197348` | `6bbc5e58a5ef4e035dc5af2d0b6c61071afaf832` | Verified via `git fetch origin` (strictly 2 CI files added over `a49fa632`) |
| **DEV-25 Accepted Delivery (`origin/dev/dev-25-mini-app-shell`)** | `f85a3bd5da1c3a73063166e76056558ee930d1c0` | `68d953cbfbd644b31c941bef1aef41b7c8d338f8` | Preserved completely unmodified; `DEV-25=ACCEPTED_PENDING_MERGE` |
| **DEV-25 Tested Source (`47674839658`)** | `a5fd383d92999fc2fe4cd7f95e6e0885e3442719` | `f93b1aa5aef1dcd899cefb0a440cba17e7b40531` | Historical reference preserved |
| **DEV-25 Independent Audit** | `8f846657925d1513523f49dfc07c3194b14d5658` | — | `docs/auditor/DEV-25-FUNCTIONAL-TEST-2026-12-06/AUDIT_REPORT.md` |
| **DEV-26 Reconciled Baseline Commit** | `8f50530ce49637d76c61713cffee00a21737b428` | `d3d9e811eb9dbf5b992d75e4affff3d8411b3b85` | Normal `--no-ff -X theirs` merge of `origin/main` onto `f85a3bd5` |

## 2. Diff Integrity Verification

- `git diff --name-only f85a3bd5da1c3a73063166e76056558ee930d1c0..8f50530ce49637d76c61713cffee00a21737b428`:
  - `scripts/ci/run_functional_ci.py` (ONLY file updated to match `origin/main` `c77318d9`)
- `git diff origin/main..8f50530ce49637d76c61713cffee00a21737b428 -- .github/workflows/functional-test-ci.yml scripts/ci/run_functional_ci.py`:
  - **Empty (`0` diff)** — both CI files on DEV-26 match `origin/main` (`c77318d9`) byte-for-byte.
- **Product code delta vs DEV-25 Delivery (`f85a3bd5`) at baseline creation:** `0` files changed.
- Both ancestry lines (`f85a3bd5` DEV-25 Delivery and `c77318d9` Infra `main`) preserved cleanly without `rebase` or `force push`.
