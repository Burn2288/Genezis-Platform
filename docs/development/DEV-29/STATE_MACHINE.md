# DEV-29 Authoritative State Machines (`STATE_MACHINE.md`)

## 1. `EntryPolicy` (`entry_policy.entity.schema.json`)
- States: `DRAFT` -> `PUBLISHED` -> `RETIRED`.
- Mutation via `CR-01.resource.update.v1` + atomic `IP-entry-policy.write.v1`:
  - `FLEXIBLE` <-> `STRICT` (latter requires `Supergroup` + `can_invite_users` + `guard_capable == True` + `guard_assigned == True`).
  - Rejected transitions return typed `409 INVALID_STATE` with **0 partial mutation**.
  - `EntryEpisode` freezes `(frozen_policy_id, frozen_policy_revision, frozen_entry_mode)` at episode creation (`STRICT` or `CR-04.onboarding.start.v1`).

## 2. `GuardConfig` & `GuardQuery` (`FC-ENTRY-GUARD`, `11_TELEGRAM_REGISTRY.md`)
- `guard_capable`: `UNKNOWN | TRUE | FALSE` (updated ONLY from `getMe.supports_join_request_queries`).
- `guard_assigned`: `UNKNOWN | TRUE | FALSE` (updated ONLY from manual appointment / `getChat.guard_bot` read-back; `setMySettings` NEVER mutates `guard_assigned`).
- `GuardQuery`: `ACTIVE` (`webapp_deadline = +10s`, `query_expires_at = +300s`) -> `{ APPROVED | DECLINED | QUEUED | EXPIRED }`.
  - Terminal `APPROVED`/`DECLINED`/`EXPIRED` NEVER re-opens or transfers to another `entry_generation` / `episode_id`.
  - Query expiry leaves linked `OnboardingSubmission` (`SUBMITTED`, 7d TTL) intact.

## 3. `EntryEpisode` & `FallbackDecision` (`FC-ENTRY-STRICT`, `FC-ENTRY-FALLBACK`)
- `local_decision`: `PENDING | APPROVED | DECLINED | FALLBACK_REQUIRED | ENTRY_UNAVAILABLE`.
- `telegram_observation`: strictly independent `PRESENT | ABSENT | UNKNOWN`.
- `recovery_action` (single server-derived enum):
  - `COMPLETE`: bypass/direct add/old link while route permits flexible completion -> completes onboarding without silent admission.
  - `REENTER`: `GUARD_QUERY_EXPIRED` with active form -> directs user to fresh `STRICT` re-entry generation.
  - `SUPPORT`: missing bot rights (`my_chat_member`) or unrecoverable route failure where support path exists.
  - `UNAVAILABLE`: channel read-only or totally blocked resource -> `ENTRY_UNAVAILABLE`, zero silent access.

## 4. `ModerationRestriction` (`moderation_restriction.entity.schema.json`)
- States: `IN_FORCE` -> `LIFTED`.
- Partitioned strictly by `cause`: `ONBOARDING` vs `{ MANUAL, SPAM, ABUSE }`.
- `COMPLETE_FLEXIBLE_ONBOARDING` lifts ONLY `cause == ONBOARDING`; independent sanctions remain `IN_FORCE`.
- `CR-08.restriction.apply.v1` permitted ONLY when `resource_kind == Supergroup && can_restrict_members`.

## 5. `OnboardingReminder` & `ReminderSuppression`
- `OnboardingReminder.state`: `SCHEDULED` -> `{ ADMITTED | CANCELLED | EXPIRED }`.
- Timing: `next_due_at = first_received_at + 3600s`; `deadline = min(episode_expiry, policy_deadline, next_due_at + 86400s)`.
- Gate key: `unique(tenant_id, community_id, subject_id, notice_kind)`.
- Evaluation: `now >= next_eligible_at` -> atomically `last_accepted_at = now`, `next_eligible_at = now + 86400s` (cross-midnight `23:59 -> 00:01` UTC is `< next_eligible_at` => DENIED).
- `UNKNOWN` delivery outcome: `Operation -> UNKNOWN`, `ReminderSuppression.preserved_on_unknown = true` (gate NOT rolled back; no auto-reissue).
- Cap: `<= 100` due reminders admitted per resource per UTC minute bucket.

## 6. `Operation` (`operation.entity.schema.json`)
- States: `QUEUED | RUNNING | CONFIRMED | FAILED | UNKNOWN | EXPIRED | CANCELLED | SUPERSEDED`.
- `CR-10.operation.cancel.v1`: `QUEUED` -> `CANCELLED` (`version + 1`); `RUNNING` / `UNKNOWN` -> `UNKNOWN` (not proven unsent, `version + 1`).
- `CR-10.operation.reconcile.v1`: `UNKNOWN` / `RUNNING` -> `CONFIRMED` | `FAILED` | `UNKNOWN` based strictly on verified `TelegramMembershipObservation` / read-back.
