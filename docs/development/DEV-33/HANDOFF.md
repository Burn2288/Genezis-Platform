# DEV-33 Engineering Handoff (`FUNCTIONAL_TEST`)

- **Status:** `READY_FOR_DEV_33_INDEPENDENT_AUDIT`
- **Feature Package:** Manual Moderation, Effective Combined Measures & Observable Signals (`Task №28`: `FC-MOD-MANUAL`, `FC-MOD-EFFECTIVE`, `FC-MOD-SIGNALS`)
- **Level:** `FUNCTIONAL_TEST` (demonstration testbed; NOT production-hardened)
- **Swarm:** `РОЙ V3.0 — ROOT + S1–S10`
- **Working Branch:** `dev/dev-33-manual-moderation`
- **Base (DEV-32 Accepted Delivery):** `150dd02c90753445087271f5826d81b169d23b79` (tree `af3e13162ec0f75f6b8d50bb0873126528f70f7b`)
- **Untouched Main (`origin/main`):** `1d9090ed98b37630329c80ed2a1b2d8ae56e9062`
- **Tested Source:** `b86d10116ac8f26909840e8b225e68ecb2fa81d4` (tree `ecb3f49daa6692f4c7c2208e9a87959bc5e51b44`)
- **Linux CI (`dev33-functional-02`):** https://github.com/Burn2288/Genezis-Platform/actions/runs/48013130023 (`status=RUNNER_PASSED`, `build_exit=0`, `test_exit=0`, `10/10` criteria `PASS`, `3/3` features `PASS`)
- **Archived CI Bundle:** `docs/development/DEV-33/ci/dev33-functional-02/` (`Artifact IDs`: `16146337987`, `16147105841`; `10` distinct PNG screenshots verified visually)
- **Read-Only Final Audit:** `docs/development/DEV-33/stream-9/FINAL_AUDIT.md`

## Delivered Capabilities
1. **Manual Moderation (`FC-MOD-MANUAL`):** Role-free `ModerationCapability` (`moderation.read`, `moderation.signals.read`, `moderation.restrict`), live `AuthorityState` `Status::Revoked` fail-closed checks, reused Frozen D2 `CR-08.restriction.{apply,lift}.v1` in untouched `entry/flexible.rs` with atomic UOW `ModerationState::audit_log` hook, BasicGroup `409` fail-closed rejection, member `403` / foreign tenant `404`.
2. **Combined Effective Measures (`FC-MOD-EFFECTIVE`):** `CR-08.moderation.effective.read.v1` and `evaluate_effective_subject` across co-existing independent causes (`ONBOARDING`, `SPAM`, `ABUSE`, `MANUAL`) + `ExternalRestrictionFact` (`CR-08.moderation.external.set.v1`). Lifting one cause never removes co-existing sanctions; `UNKNOWN` external readback preserves `effective_state="UNKNOWN_EXTERNAL"` and `raise_rights_deferred=true`.
3. **Observable Signals (`FC-MOD-SIGNALS`):** `CR-08.moderation.signals.read.v1` and `CR-08.moderation.signal.record.v1` strictly separate `TELEGRAM_BOT_FLAG` (`telegram_is_bot=true`), `CONFIRMED_VIOLATION`, `SUSPICION`, and `UNKNOWN_OBSERVATION` with provenance & timestamps, rejecting `NAME_SCRIPT_ONLY`, `LANGUAGE_ONLY`, `SILENCE_ONLY`, or `MISSING_MEMBERSHIP_ROW` as proved bot or violation (`400 INVALID_SIGNAL_EVIDENCE_BASIS`).
4. **Mini App Workspace (`/app/moderation`):** Bilingual RU/EN `ModerationView.tsx`, 3 dedicated panels, zero horizontal overflow on `320x640`, desktop 2-column layout on `1280x800`, keyboard `Tab` focus, offline limited banner recovery, `SIGTERM` Core restart + PostgreSQL durability verified.

## Non-Claims & Governance Flags
- `engineering_progress=100`
- `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`
- `production_ready=false`
- `achieved_level=NONE`
- `GUI_NOT_RUN=false`
- `TELEGRAM_LIVE_GUI_NOT_RUN=true`
- `DEFERRED={F14-01,F14-02,F17-01,F17-02}`
- `0` protected path modifications; `DEV-34` not started; `origin/main` untouched.
