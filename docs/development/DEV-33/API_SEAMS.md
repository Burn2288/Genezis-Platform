# DEV-33 Authoritative API Seams, RBAC & UI Contracts

All contracts execute via `POST /v2/contracts/{child_id}` inside a single PostgreSQL `MfaStore` UOW (`BROWSER_COOKIE` or functional cookie). All mutating contracts enforce Origin/CSRF checks, `BOOTSTRAP_RESTRICTED -> 403`, `idempotency_key`, and `expected_version >= 1`.

## 1. Reused Frozen D2 Contracts (`entry/flexible.rs` — UNMODIFIED)
1. `CR-08.restriction.apply.v1` (`moderation.restrict`, `SESSION`):
   - `input`: `{ subject_selector: string, resource_id: string, cause: "ONBOARDING"|"SPAM"|"ABUSE"|"MANUAL", until: string (RFC3339 UTC Z), reason: string }`
   - `expected_version`: MUST match `entry.policies[resource_id].version` (always `>= 1`, returned in `CR-08.moderation.projection.v1` as `resource_policy_version`).
   - `result`: `{ restriction_id, version: 1, operation_id, state: "IN_FORCE" }`.
   - Fail-closed: `res-alpha-basic` -> `409 BASIC_GROUP_RESTRICTION_UNSUPPORTED`. Missing capability -> `403 MODERATION_RESTRICT_FORBIDDEN`.
   - `browser_session.rs` hook: on `outcome.mutated`, append audit entry into `state.moderation.audit_log`.
2. `CR-08.restriction.lift.v1` (`moderation.restrict`, `SESSION`):
   - `input`: `{ restriction_id: string, reason: string }`
   - `expected_version`: current `restriction.version` (`>= 1`).
   - `result`: `{ restriction_id, version, operation_id, state: "LIFTED" }`.
   - Invariant: lifts ONLY `restriction_id`, never touching co-existing `SPAM` / `ABUSE` / `MANUAL` / `ONBOARDING` / external deny facts.
   - `browser_session.rs` hook: on `outcome.mutated`, append audit entry into `state.moderation.audit_log`.

## 2. New DEV-33 Moderation Contracts (`core_ops/moderation/`)
3. `CR-08.moderation.projection.v1` (`moderation.read`, read-only session):
   - `input`: `{ resource_id?: string, subject_id?: string }`
   - `result`: `{ tenant_id, community_id, resource_id, resource_policy_version, moderation_version, resources: [{ resource_id, name, resource_type, bot_is_admin, can_restrict_members, policy_version }], signals: ModerationSignalWire[], restrictions: ModerationRestrictionWire[], effective_subjects: EffectiveSubjectWire[], external_facts: ExternalFactWire[], audit_log: ModerationAuditWire[], permitted_actions: string[] }`.
4. `CR-08.moderation.signals.read.v1` (`moderation.signals.read`, read-only session):
   - `input`: `{ resource_id?: string, subject_id?: string, kind?: "TELEGRAM_BOT_FLAG"|"CONFIRMED_VIOLATION"|"SUSPICION"|"UNKNOWN_OBSERVATION" }`
   - `result`: `{ resource_id, signals: ModerationSignalWire[] }`.
   - `ModerationSignalWire`: `{ signal_id, version, resource_id, subject_id, kind, provenance, evidence_basis, source_event_id, observed_at, watermark_at, telegram_is_bot, violation_proved, bot_proved, summary }`.
5. `CR-08.moderation.effective.read.v1` (`moderation.read`, read-only session):
   - `input`: `{ resource_id: string, subject_id: string, at_utc?: string }`
   - `result` (`EffectiveSubjectWire`): `{ subject_id, resource_id, evaluated_at, effective_state: "UNRESTRICTED"|"RESTRICTED"|"UNKNOWN_EXTERNAL", dimensions: { send_messages: bool, send_media: bool, join: bool }, active_causes: string[], blocking_causes: string[], expired_causes: string[], lifted_causes: string[], active_restriction_ids: string[], external_readback_state: "NONE"|"CONFIRMED"|"ABSENT"|"UNKNOWN", external_denies: string[], raise_rights_deferred: bool, explanation: string }`.
6. `CR-08.moderation.signal.record.v1` (`moderation.restrict`, mutation, `idempotency_key`, `expected_version >= 1` matching `moderation.version`):
   - `input`: `{ resource_id, subject_id, kind: "TELEGRAM_BOT_FLAG"|"CONFIRMED_VIOLATION"|"SUSPICION"|"UNKNOWN_OBSERVATION", provenance: string, evidence_basis: "TELEGRAM_IS_BOT_TRUE"|"CONFIRMED_SPAM_EVENT"|"CONFIRMED_ABUSE_EVENT"|"HEURISTIC_PATTERN"|"INCOMPLETE_EVENT_LOG"|"NAME_SCRIPT_ONLY"|"LANGUAGE_ONLY"|"SILENCE_ONLY"|"MISSING_MEMBERSHIP_ROW", source_event_id: string, observed_at: string (UTC Z), watermark_at: string (UTC Z), telegram_is_bot?: bool, summary: string }`.
   - Fail-closed: `NAME_SCRIPT_ONLY | LANGUAGE_ONLY | SILENCE_ONLY | MISSING_MEMBERSHIP_ROW` MUST NEVER pair with `CONFIRMED_VIOLATION` or `TELEGRAM_BOT_FLAG` (`400 INVALID_SIGNAL_EVIDENCE_BASIS`), and non-`TELEGRAM_BOT_FLAG` MUST have `telegram_is_bot=false` (never promotes name/script/language/silence/missing row to bot or proved violation).
   - `result`: `{ signal: ModerationSignalWire, version: number }`.
7. `CR-08.moderation.external.set.v1` (`moderation.restrict`, mutation, `idempotency_key`, `expected_version >= 1` matching `moderation.version`):
   - `input`: `{ resource_id, subject_id, readback_state: "CONFIRMED"|"ABSENT"|"UNKNOWN", reason: string }`.
   - `result`: `{ fact: ExternalFactWire, version: number }`.

## 3. Role-Free Capability Matrix (Seeded in `ensure_synthetic_dev25_fixtures`)
- `proj-alpha`:
  - `subj-dev25-owner`, `subj-dev25-owner-diag`, `subj-dev25-admin`, `subj-dev25-mod` -> `moderation.read`, `moderation.signals.read`, `moderation.restrict`.
  - `subj-dev25-member`, `subj-dev25-applicant`, `subj-dev25-applicant-2` -> NONE (`403 FORBIDDEN`).
- `proj-beta`:
  - `subj-dev25-foreign` -> `moderation.read`, `moderation.signals.read`, `moderation.restrict` on `proj-beta` ONLY (`404 NOT_FOUND` on `proj-alpha` resources/scopes).
- Live `AuthorityState`: `Status::Revoked` fails closed (`403 FORBIDDEN`).

## 4. Seeded Signals & External Facts (ASCII English so EN locale has 0 Cyrillic)
- `sig-dev33-bot-1`: `res-alpha-1`, `subj-dev33-bot-helper`, `kind: "TELEGRAM_BOT_FLAG"`, `evidence_basis: "TELEGRAM_IS_BOT_TRUE"`, `provenance: "telegram.getChatMember.user.is_bot"`, `telegram_is_bot: true`, `bot_proved: true`, `violation_proved: false`, `summary: "Telegram user.is_bot=true flag verified from chat member payload"`.
- `sig-dev33-viol-1`: `res-alpha-1`, `subj-dev33-spammer`, `kind: "CONFIRMED_VIOLATION"`, `evidence_basis: "CONFIRMED_SPAM_EVENT"`, `provenance: "detector.spam.v1"`, `telegram_is_bot: false`, `bot_proved: false`, `violation_proved: true`, `summary: "Confirmed spam flood threshold exceeded across verified events"`.
- `sig-dev33-susp-1`: `res-alpha-1`, `subj-dev33-suspect`, `kind: "SUSPICION"`, `evidence_basis: "HEURISTIC_PATTERN"`, `provenance: "detector.heuristic.v1"`, `telegram_is_bot: false`, `bot_proved: false`, `violation_proved: false`, `summary: "Unconfirmed burst pattern requires moderator review (not proved)"`.
- `sig-dev33-unk-1`: `res-alpha-1`, `subj-dev33-quiet`, `kind: "UNKNOWN_OBSERVATION"`, `evidence_basis: "INCOMPLETE_EVENT_LOG"`, `provenance: "telegram.event_stream.gap"`, `telegram_is_bot: false`, `bot_proved: false`, `violation_proved: false`, `summary: "Observation gap present; silence or missing event is NOT a violation"`.
- `ext-dev33-deny-1`: `res-alpha-1`, `subj-dev33-extdeny`, `readback_state: "CONFIRMED"`, `reason: "Pre-existing Telegram manual restriction observed"`.

## 5. TypeScript UI Prop Contracts (S3 / S6 / S7)
- Route `{ kind: "moderation" }` <-> `/app/moderation`.
- `AppShellProps`: add `onGoModeration?: () => void;` and `moderationPermitted?: boolean;`. Nav button `data-testid="nav-moderation"`.
- `ModerationView.tsx`: MUST include `useEffect(() => { setFeedback(null); setError(null); }, [locale]);` so toggling RU -> EN clears any prior status text.
- Required `data-testid`s:
  - View: `moderation-view`, `moderation-resource-select`, `moderation-refresh-btn`, `moderation-feedback`, `moderation-error`.
  - Signals panel (`ModerationSignalsPanel.tsx`): `moderation-signals-panel`, `signals-filter-select`, `signal-card-<signal_id>`, `signal-record-form`, `signal-subject-input`, `signal-kind-select`, `signal-basis-select`, `signal-record-submit`.
  - Manual measures panel (`ModerationMeasuresPanel.tsx`): `moderation-measures-panel`, `measure-apply-form`, `measure-subject-input`, `measure-cause-select`, `measure-until-input`, `measure-reason-input`, `measure-apply-submit`, `restriction-row-<id>`, `restriction-lift-btn-<id>`.
  - Effective combined panel (`ModerationEffectivePanel.tsx`): `moderation-effective-panel`, `effective-subject-select`, `effective-refresh-btn`, `effective-state-badge`, `effective-dimensions`, `effective-blocking-causes`, `effective-deferred-flag`, `external-state-select`, `external-set-submit`, `moderation-audit-log`.
