# DEV-35 Authoritative API Seams, D2 Detector Contracts & UI Contracts

All contracts execute via `POST /v2/contracts/{child_id}` inside a single PostgreSQL `MfaStore` UOW (`BROWSER_COOKIE` or functional cookie). Mutating contracts enforce Origin/CSRF checks, `BOOTSTRAP_RESTRICTED -> 403`, `idempotency_key`, and `expected_version >= 1`.

## 1. Detector & Protection Contracts (`CR-18.*`)
1. `CR-18.detectors.projection.v1` (`detectors.read`, read-only session):
   - `input`: `{ resource_id?: string, subject_id?: string }`
   - `result`: `{ tenant_id, community_id, resource_id, state_version, resources: [{ resource_id, name, resource_type }], policies: { anti_spam: AntiSpamPolicyWire, anti_profanity_ru: AntiProfanityPolicyWire, anti_profanity_en: AntiProfanityPolicyWire, anti_flood: AntiFloodPolicyWire, protection: ProtectionPolicyWire }, protection_mode: ProtectionModeWire, protection_history: ProtectionModeWire[], flood_windows: FloodWindowWire[], suppression_states: SuppressionStateWire[], newcomer_episodes: NewcomerEpisodeWire[], review_items: DetectorReviewItemWire[], audit_log: DetectorAuditWire[], permitted_actions: string[], non_claim_notice: string }`.
2. `CR-18.rule.evaluate.v1` (`detectors.evaluate`, mutation, `idempotency_key`, `expected_version >= 1`):
   - `input`: `{ policy_kind: "ANTI_SPAM" | "ANTI_PROFANITY", policy_locale?: "RU" | "EN", resource_id: string, subject_id: string, event_id: string, message_text: string, has_link?: bool, context_exempt?: bool, now_ms: i64 }`
   - Evaluates against exact scoped policy without translating raw profanity tokens when UI locale switches!
   - `ANTI_SPAM`: allowlisted `subject_id` -> `NO_MATCH` (`exemption_reason="SUBJECT_ALLOWLIST"`); text containing any `text_exceptions` (e.g., `docs.genezis.example`) -> `NO_MATCH` (`exemption_reason="TEXT_EXCEPTION"`); text containing any `denied_links` (e.g., `promo-spam.invalid`) -> `MATCH` + emits ONE `REVIEW` item (`action_intent="REVIEW"`).
   - `ANTI_PROFANITY`: uses selected `policy_locale` (`"RU"` or `"EN"`); if `context_exempt == true` or text matches quoted exemption `"..."` -> `NO_MATCH` (`exemption_reason="QUOTED_CONTEXT_EXEMPT"`); if text contains raw prohibited token from that exact policy -> `MATCH` + emits ONE `REVIEW` item.
   - `result`: `{ evaluation_id, state: "MATCH" | "NO_MATCH" | "STOPPED", policy_kind, policy_locale, exemption_reason: string | null, matched_rule_id: string, matched_token_or_domain: string | null, action_intent: "REVIEW" | null, review_item_id: string | null, state_version }`.
3. `CR-18.flood.observe.v1` (`detectors.evaluate`, mutation, `idempotency_key`, `expected_version >= 1`):
   - `input`: `{ resource_id: string, subject_id: string, provider_message_key: string, message_text: string, is_edit: bool, observed_at_ms: i64 }`
   - Server hashes `message_text` (SHA-256 hex digest) into `MessageDedup` & never persists raw `message_text` in `MessageDedup`/`FloodWindow`.
   - Dedup by `(tenant_id, resource_id, binding_epoch, provider_message_key)`: duplicate `provider_message_key` returns cached outcome with `dedup_hit=true` and `0` increment; `is_edit=true` returns `"EDIT_IGNORED"` without incrementing count.
   - Backward clock skew on a new key (`observed_at_ms < window.watermark_at_ms`) rejects with `409 CLOCK_UNSAFE`.
   - Evicts `WindowItem`s with `first_received_at_ms <= observed_at_ms - 10_000`; retains up to `max_items=128` in `(T - 10_000, T]`.
   - Distinct `provider_message_key` with identical text counts normally (`m1..m6` -> `1..6`, `m7` -> `7`).
   - Crossing `5 -> 6` sets `threshold_active=true`, increments `episode_version`, emits `FLOOD_THRESHOLD_EXCEEDED`, creates ONE `REVIEW` item for `(window_key, episode_version)`, and checks rolling `86_400s` `SuppressionState(tenant, community_id, subject_id, "FLOOD")`: `notification_eligible = now_ms >= next_eligible_at_ms` (if eligible, advances `last_accepted_at_ms = now_ms`, `next_eligible_at_ms = now_ms + 86_400_000`, so `23:59:00Z -> 00:01:00Z` yields `notification_eligible=false`). Continuing above `5` (`m7`) stays `FLOOD_THRESHOLD_EXCEEDED` in the same `episode_version` without emitting a second review (`review_created=false`).
   - `result`: `{ fact_id, fact_kind, count, threshold: 5, window_ms: 10000, window_start_exclusive_ms, watermark_at_ms, episode_version, dedup_hit, notification_eligible, next_eligible_at_ms: number | null, review_item_id: string | null, review_created: bool, state_version }`.
4. `CR-18.protection.start.v1` (`detectors.protection.manage`, **Step-Up required via `consume_step_up_proof_shared`**, `expected_version == state.version`):
   - `input`: `{ resource_id: string, duration_seconds: i64 (60..=3600), reason_code: "MANUAL_RAID" | "NEWCOMER_REVIEW", activated_at_ms: i64 }`
   - Missing Step-Up -> `403`, consumed proof replay -> `409`, out-of-range duration -> `400`, unexpired active mode -> `409 ALREADY_ACTIVE`.
   - Computes `expires_at_ms = activated_at_ms + duration_seconds * 1000` (`12:00 + 900s => 12:15:00.000Z`).
   - `result`: `{ mode_id, version, generation, state: "ACTIVE", reason_code, coverage: "OBSERVED_ONLY", activated_at_ms, expires_at_ms, state_version }`.
5. `CR-18.protection.stop.v1` (`detectors.protection.manage`, **Step-Up required via `consume_step_up_proof_shared`**, `expected_version == state.version` when transition happens):
   - `input`: `{ resource_id: string, mode_id: string, stopped_at_ms: i64 }`
   - Transitions `ACTIVE -> STOPPED`; terminal mode returns `already_terminal=true`.
   - `result`: `{ mode_id, version, generation, state, stopped_at_ms, already_terminal, state_version }`.
6. `CR-18.protection.observe_join.v1` (`detectors.evaluate`, mutation, `idempotency_key`, `expected_version >= 1`):
   - `input`: `{ resource_id: string, subject_id: string, provider_join_event_key?: string | null, history_known: bool, observed_join_at_ms?: i64 | null, now_ms: i64 }`
   - First auto-expires active mode if `now_ms >= mode.expires_at_ms` (`ACTIVE -> EXPIRED`, returning `outcome="MODE_EXPIRED"`, `mode_state="EXPIRED"`, `review_created=false`).
   - If `!history_known` -> `outcome="UNKNOWN_HISTORY"`, `review_created=false` (never claims unknown history is a newcomer or bot).
   - Dedup `NewcomerObservation` per `(tenant_id, resource_id, subject_id)`: duplicate `provider_join_event_key` never extends `newcomer_until_ms` (`observed_join_at_ms + 86_400_000`) and never produces a duplicate review (`outcome="DUPLICATE_JOIN_DEDUP"`).
   - Active mode (`now_ms < mode.expires_at_ms`) + known younger episode (`now_ms < newcomer_until_ms`): enforces quota (`100/min`, `1000` total; sets `coverage="LIMITED"` on limit), creates ONE `NEWCOMER_PROTECTION_REVIEW` item (`review` only, never ban/mute), updates independent `PROTECTION` rolling `86_400s` `SuppressionState`.
   - `result`: `{ outcome, mode_id, mode_state, mode_coverage, observed_join_at_ms, newcomer_until_ms, notification_eligible, next_eligible_at_ms, review_item_id, review_created, state_version }`.
7. `CR-18.detectors.policy.update.v1` (`detectors.policy.manage`, CAS `expected_version == state.version`):
   - `input`: `{ resource_id: string, policy_kind: "ANTI_SPAM" | "ANTI_PROFANITY", policy_locale?: "RU" | "EN", add_allowlist_subject?: string, add_text_exception?: string, add_denied_token?: string, quoted_context_exempt?: bool }`
   - `result`: `{ policy_id, policy_kind, version, state_version }`.
8. `CR-18.detectors.review.decide.v1` (`detectors.review`, CAS `expected_version == state.version`):
   - `input`: `{ review_item_id: string, decision: "CONFIRMED" | "FALSE_POSITIVE", reason: string, add_subject_exception?: bool }`
   - `add_subject_exception == true` requires `detectors.policy.manage` (`403` for mod).
   - `result`: `{ review_item_id, decision, version, subject_allowlisted: bool, state_version }`.

## 2. Role-Free Capability Matrix (`DetectorCapability`)
- `proj-alpha`:
  - `subj-dev25-owner`, `subj-dev25-owner-diag`, `subj-dev25-admin` -> `detectors.read`, `detectors.evaluate`, `detectors.review`, `detectors.policy.manage`, `detectors.protection.manage`.
  - `subj-dev25-mod` -> `detectors.read`, `detectors.evaluate`, `detectors.review` ONLY (`403` on `policy.update`, `protection.start`, `protection.stop`, and `add_subject_exception`).
  - `subj-dev25-member` -> NONE (`403 FORBIDDEN`).
  - `subj-dev25-applicant`, `subj-dev25-applicant-2` -> NONE (`404 TENANT_NOT_VISIBLE`).
- `proj-beta`: `subj-dev25-foreign` -> caps on `proj-beta` ONLY (`404` on `proj-alpha`).
- `Status::Revoked` in `AuthorityState` -> `403 FORBIDDEN`.

## 3. Seeded Synthetic Policies & Initial Fixtures
- `proj-alpha` / `res-alpha-1` (`community_id = "comm-alpha"`):
  - `pol-alpha-spam`: `denied_links=["promo-spam.invalid"]`, `text_exceptions=["docs.genezis.example"]`, `subject_allowlist=["subj-alpha-trusted"]`.
  - `pol-alpha-profanity-ru` (`policy_locale="RU"`): `prohibited_tokens=["плохослово_синтетик"]`, `quoted_context_exempt=true`.
  - `pol-alpha-profanity-en` (`policy_locale="EN"`): `prohibited_tokens=["badword_synth"]`, `quoted_context_exempt=true`.
  - `pol-alpha-flood`: `window_ms=10000`, `threshold=5`, `max_items=128`, `notice_cooldown_seconds=86400`.
  - `pol-alpha-protection`: `default_duration_seconds=900`, `min_duration_seconds=60`, `max_duration_seconds=3600`, `max_facts_per_minute=100`, `max_facts_total=1000`.

## 4. TypeScript UI Prop & `data-testid` Contracts (`S3` / `S6` / `S7`)
- Route `{ kind: "protection" }` <-> `/app/protection`. Nav button `data-testid="nav-protection"` (RU `"Защита"` / EN `"Protection"`).
- `ProtectionView.tsx` MUST include `useEffect(() => { setFeedback(null); setError(null); }, [locale]);`.
- Required `data-testid`s:
  - View: `protection-view`, `protection-refresh-btn`, `protection-nonclaim-banner`, `protection-feedback`, `protection-error`, `protection-offline-banner`, `protection-forbidden-state`.
  - `AntiSpamProfanityPanel.tsx`: `anti-spam-profanity-panel`, `detector-policy-kind-select`, `detector-profanity-locale-select`, `detector-raw-token-preview`, `detector-subject-input`, `detector-event-id-input`, `detector-message-input`, `detector-context-exempt-checkbox`, `detector-evaluate-btn`, `detector-eval-result-badge`, `detector-allowlist-subject-input`, `detector-text-exception-input`, `detector-policy-save-btn`, `detector-review-row-<id>`, `detector-review-confirm-btn-<id>`, `detector-review-falsepos-btn-<id>`.
  - `AntiFloodPanel.tsx`: `anti-flood-panel`, `flood-subject-input`, `flood-msg-key-input`, `flood-text-input`, `flood-timestamp-input`, `flood-edit-checkbox`, `flood-observe-btn`, `flood-count-badge`, `flood-episode-badge`, `flood-notice-badge`, `flood-suppression-table`.
  - `NewcomerRaidPanel.tsx`: `newcomer-raid-panel`, `protection-duration-input`, `protection-reason-select`, `protection-time-input`, `protection-stepup-btn`, `protection-start-btn`, `protection-stop-btn`, `protection-mode-badge`, `protection-join-subject-input`, `protection-join-key-input`, `protection-history-known-checkbox`, `protection-join-time-input`, `protection-now-input`, `protection-observe-join-btn`, `protection-join-outcome-badge`, `protection-audit-log`.
