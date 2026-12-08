# DEV-35 Acceptance Criteria & Feature Coverage Matrix (`C01–C10`)

- **Features Covered (`4/4`):** `FC-MOD-ANTI-SPAM`, `FC-MOD-ANTI-PROFANITY`, `FC-MOD-ANTI-FLOOD`, `FC-MOD-NEWCOMER-RAID` (`FUNCTIONAL_TEST`)
- **Required Stdout Tokens (`docs/development/DEV-35/run_functional.py`):**
  - `DEV35_CRITERION_01=PASS` .. `DEV35_CRITERION_10=PASS`
  - `DEV35_DETECTORS_MATRIX_JSON={"features":{"FC-MOD-ANTI-SPAM":"PASS","FC-MOD-ANTI-PROFANITY":"PASS","FC-MOD-ANTI-FLOOD":"PASS","FC-MOD-NEWCOMER-RAID":"PASS"},"anti_spam_exception_verified":true,"anti_profanity_locale_isolated":true,"anti_flood_sliding_verified":true,"rolling_24h_suppression_verified":true,"newcomer_raid_expiry_verified":true,"restart_persisted":true,"scenarios_count":10,"matrix":{...}}`
  - `TELEGRAM_LIVE_GUI_NOT_RUN=true`

| Criterion | Functional & Security Verification Scope | PNG Evidence |
|---|---|---|
| `C01` | Protection workspace `/app/protection` loads; role-free RBAC (`mod` read/eval/review only `403` on policy.update/protection.start/stop, `member` `403`, unjoined `applicant` `404`, foreign `proj-beta` `404`), displays non-claim notice & seeded policies | `01_protection_workspace.png` (`390x844`) |
| `C02` | `FC-MOD-ANTI-SPAM`: Denied link `promo-spam.invalid` -> `MATCH` + `REVIEW` item; explicit text-exception `docs.genezis.example` -> `NO_MATCH`; allowlisted subject & `FALSE_POSITIVE` disposition -> `NO_MATCH`, CAS `409` verified | `02_anti_spam_review.png` (`390x844`) |
| `C03` | `FC-MOD-ANTI-PROFANITY`: Selected `RU` policy token matches RU token while UI is switched RU/EN (raw policy tokens NEVER translated by UI locale); explicit quoted/context-exempt -> `NO_MATCH`; `EN` policy matches EN token | `03_anti_profanity_review.png` (`390x844`) |
| `C04` | `FC-MOD-ANTI-FLOOD`: Distinct `m1..m6` at `0..5s` -> counts `1..6` and 1 episode review; duplicate `m6` & `is_edit=true` -> 0 count increment; identical-text `m7` -> count `7`, 0 new review; `t=10_000` excludes `t=0`; backward clock `409 CLOCK_UNSAFE` | `04_anti_flood_sliding_window.png` (`390x844`) |
| `C05` | Rolling 24h `SuppressionState` (`FLOOD` & `PROTECTION`): accepted flood notice at `23:59Z` blocks notice at `00:01Z` (`notification_eligible=false`); raw message text absent from dedup/window storage | `05_rolling_24h_suppression.png` (`390x844`) |
| `C06` | `FC-MOD-NEWCOMER-RAID`: Missing Step-Up `403`, consumed proof replay `409`, Step-Up start at `12:00Z` for `900s` (`expires_at=12:15:00Z` exclusive); younger verified join -> 1 `NEWCOMER_PROTECTION_REVIEW` (`review` only, no auto-ban); duplicate join -> no extension/dup review; unknown history -> `UNKNOWN_HISTORY` (0 reviews); at `12:15:00Z` -> `MODE_EXPIRED` | `06_newcomer_raid_protection.png` (`390x844`) |
| `C07` | Real `SIGTERM` Core restart + PostgreSQL durability: expired/stopped protection history, flood window counts, suppression timestamps (`FLOOD` & `PROTECTION`), review dispositions & audit log survive restart | `07_post_restart_protection.png` (`390x844`) |
| `C08` | Mobile `320x640` viewport zero horizontal overflow (`scrollWidth <= 320`) & `>= 44px` touch targets | `08_mobile_320px.png` (`320x640`) |
| `C09` | Desktop `1280x800` layout, keyboard `Tab` focus & offline limited banner recovery | `09_desktop_protection.png` (`1280x800`) |
| `C10` | Full English locale (`0` Cyrillic / `0` raw keys with `EN` policy active), clean console/assets, `DEV35_DETECTORS_MATRIX_JSON` verified | `10_english_protection.png` (`390x844`) |
