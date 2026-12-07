# DEV-31 Coverage & Acceptance Matrix (`FUNCTIONAL_TEST`)

- **Features (`5/5`):** `FC-SPACE-STARTER`, `FC-SPACE-INTEREST`, `FC-SPACE-REQUEST`, `FC-SPACE-GRANT`, `FC-SPACE-RESOURCE-GUARD`
- **Criteria (`C01–C10`):** `DEV31_CRITERION_01..10=PASS`
- **Required PNGs (`10/10` distinct clean PNGs):**
  1. `01_spaces_catalog.png` (`min 320x320` at `390x844`) — Spaces Catalog (`APP_SECTION`, `PRIVATE_CHAT`, `CHANNEL`, navigation-only `FORUM_TOPIC` distinction)
  2. `02_starter_policy_publish.png` (`min 320x320`) — Owner/Admin publishes `InitialSpacePolicy` v2 via Step-Up proof; legacy grant on v1 preserved
  3. `03_interests_and_topic_nav.png` (`min 320x320`) — Member saves interest tags + `FORUM_TOPIC` navigation-only badge (no private ACL)
  4. `04_additional_space_request.png` (`min 320x320`) — Additional private space access request (`CR-06.access.request.v1`) submitted & shown as `PENDING`
  5. `05_grant_issued.png` (`min 320x320`) — Direct `CR-08.grant.grant.v1` -> `GRANTED` v1 + linked operation (`CR-10.operation.read.v1`), `observation_state` independent (`UNKNOWN`, never faked `PRESENT`)
  6. `06_grant_revoked_expired.png` (`min 320x320`) — `CR-08.grant.revoke.v1` & `CR-08.grant.expire.v1` + CAS `409 VERSION_CONFLICT` recovery
  7. `07_onboarding_grant_status.png` (`min 320x320`) — Approved applicant sees pinned starter-space grants in `OnboardingStatusView` Row 3 (`AccessGrant`)
  8. `08_mobile_320px.png` (`min 320x320` at `320x640`) — Narrow mobile layout (`scrollWidth <= innerWidth`, bounded `<select>`/`.card`, touch targets >= 44px)
  9. `09_desktop_spaces.png` (`min 1200x600` at `1280x800`) — Desktop workspace overview + keyboard `Tab` focus traversal + offline banner test
  10. `10_english_spaces.png` (`min 320x320` at `390x844`) — Pure English `/app/spaces` UI (`0` Cyrillic leakage, `0` raw i18n keys)
- **Required Stdout Matrix Marker:** Single-line `DEV31_SPACES_MATRIX_JSON={"features":{"FC-SPACE-STARTER":"PASS","FC-SPACE-INTEREST":"PASS","FC-SPACE-REQUEST":"PASS","FC-SPACE-GRANT":"PASS","FC-SPACE-RESOURCE-GUARD":"PASS"},"restart_persisted":true,"scenarios_count":10,"matrix":{...}}` and `TELEGRAM_LIVE_GUI_NOT_RUN=true`.
