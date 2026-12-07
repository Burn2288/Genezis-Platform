# DEV-29 API & Transport Seams (`API_SEAMS.md`)

All browser contracts run over `POST /v2/contracts/{childID}` (`X-Contract-Manifest: 2`, `HttpOnly` HMAC cookie, double-submit `X-CSRF-Token`, `Origin` validation). Synthetic adapter events run strictly on loopback `POST /v2/testing/entry-event` gated on `X-Functional-Session-Token` (NEVER accepting browser cookies).

## 1. Closed Contract Endpoints (`S1` routes -> `S2..S8` execute)

### A. `CR-01.resource.update.v1` (`S2` in `entry/policy.rs`)
- Preserves DEV-26 `{ request_id, scope, input: { intent: "CONFIGURE", resource_id, name }, idempotency_key, expected_version, security_references? }` backward compatibility.
- When Frozen D2 DEV-29 policy fields are present in `input` (`entry_mode: "STRICT"|"FLEXIBLE"`, `initial_space_ids: string[]`, `expected_policy_revision: u64`):
  - Enforces capability (`BindingManage` / `entry.manage`), CAS (`expected_version` & `expected_policy_revision`), idempotency, and `StepUpProof` via `management_ops::consume_step_up_proof_shared` (intent `"CR-01.resource.update.v1"`).
  - Validates `STRICT` prerequisites (`Supergroup`, `can_invite_users == true`, `guard_capable == True`, `guard_assigned == True`). Rejects unsupported `BasicGroup` or unverified guard with `409 INVALID_STATE` (`STRICT_ENTRY_UNSUPPORTED`) without partial write.
  - Atomically executes `IP-entry-policy.write.v1` updating `ManagementOpsState::resources`, `EntryControlState::policies`, `EntryControlState::resource_meta`, and `OnboardingState::communities`, returning exact `CR-01.resource.update.v1.schema.json` fields `{ id, version, state, initial_space_policy_id, initial_space_policy_revision, entry_policy_revision, protection_mode, intent: "CONFIGURE" }`.

### B. `CR-08.restriction.apply.v1` & `CR-08.restriction.lift.v1` (`S4` in `entry/flexible.rs`)
- Strictly conforms to Frozen D2 `CR-08.restriction.apply.v1.schema.json` & `CR-08.restriction.lift.v1.schema.json` (`deny_unknown_fields`).
- Enforces `moderation.restrict` capability, tenant/resource isolation, CAS `expected_version`, idempotency.
- `apply`: checks `ResourceEntryMeta.can_restrict_members && resource_kind == Supergroup` (rejects `BasicGroup` `setChatPermissions` with `409 INVALID_STATE` `BASIC_GROUP_RESTRICTION_UNSUPPORTED`), creates `ModerationRestrictionRecord` (`IN_FORCE`) + durable `EntryOperationRecord`.
- `lift`: transitions `IN_FORCE -> LIFTED` (`version >= 2`), emits durable `EntryOperationRecord`. Never deletes or modifies independent `MANUAL`/`SPAM`/`ABUSE` restrictions on the same `(tenant_id, resource_id, subject_id)`.

### C. `CR-10.operation.{list,read,reconcile,cancel}.v1` (`S8` in `entry/operations.rs`)
- Unified view merging `ManagementOpsState::operations` and `EntryControlState::operations`.
- `list`: requires `operation.read` or `diagnostics.read`; returns `{ operation_ids, operations, next_cursor }` preserving DEV-26 `operations` array AND schema-compliant `operation_ids` + `next_cursor`.
- `read`: requires `operation.read` or `operation.self` or `diagnostics.read`; returns `{ operation_id, state, reason_code, observed_at, ... }` compliant with `CR-10.operation.read.v1.schema.json`.
- `reconcile`: requires `operation.manage`, CAS `expected_version`, idempotency; reconciles `UNKNOWN`/`RUNNING` against verified `TelegramMembershipObservation` or explicit resolution, never issuing a blind auto-retry.
- `cancel`: requires `operation.manage`, CAS `expected_version`, idempotency; cancels ONLY proven-unsent `QUEUED` operations -> `{ state: "CANCELLED", version }`; if already dispatched (`RUNNING`/`UNKNOWN`), returns `{ state: "UNKNOWN", reason_code: "DISPATCHED_CANNOT_PROVE_UNSENT", version }` per `CR-10.operation.cancel.v1.schema.json`.

### D. `CR-04.entry.projection.v1` (Read-Only Projection -> `S1` + `S8`)
- Input: `{ request_id, scope: { kind: "TENANT", tenant_id, resource_id? }, input: { resource_id, view?: "ADMIN"|"SELF", subject_id?: string } }`.
- Returns authoritative snapshot explicitly separating:
  - `policy`: `{ policy_id, mode, rules_version, policy_revision, version, initial_space_ids, state }`
  - `resource`: `{ resource_id, resource_kind, can_invite_users, can_restrict_members, bot_is_admin, guard_capable, guard_assigned, guard_bot_id, degraded, degraded_reason, linked_discussion_resource_id }`
  - `local_decision`: `{ episode_id, entry_generation, frozen_entry_mode, frozen_policy_revision, route_classification, local_decision, recovery_action, submission_id, submission_state, submission_ttl_expires_at }`
  - `guard_query`: nullable `{ query_id, state, webapp_deadline_at, query_expires_at, entry_generation }`
  - `telegram_observation`: `{ member_presence, channel_read_observed, discussion_member_observed, observed_at }`
  - `restrictions`: active & lifted restrictions scoped to subject/resource showing `cause` (`ONBOARDING` vs `MANUAL`/`SPAM`/`ABUSE`)
  - `reminders`: `{ active_reminders, suppression_gate: { next_eligible_at, preserved_on_unknown, suppressed_now } }`
  - `operations`: list of entry operations cleanly separated from `local_decision` and `telegram_observation`

### E. `CR-04.entry.action.v1` (Typed Action Dispatch -> `S1` -> `S3..S7`)
Strictly `deny_unknown_fields` with `input.intent`:
- `VERIFY_GUARD_CONFIG` (`S5`): `{ intent, resource_id, bot_id? }` -> verifies `getMe.supports_join_request_queries` vs `getChat.guard_bot` (`entry.manage`).
- `ANSWER_GUARD_QUERY` (`S5`): `{ intent, resource_id, query_id, action: "APPROVE"|"DECLINE"|"QUEUE", reason? }` -> checks expiry, rejects late answer / cross-episode repurpose, creates `TG-M02` `Operation`.
- `COMPLETE_FLEXIBLE_ONBOARDING` (`S4`): `{ intent, resource_id, community_id, subject_id? }` -> confirms onboarding completion for `FLEXIBLE` / degraded-`COMPLETE` route, lifts ONLY `cause == ONBOARDING` restrictions on `subject_id` while leaving `MANUAL`/`SPAM`/`ABUSE` untouched, cancels unsent `SCHEDULED` reminders (`S7`), records `Operation`.
- `REQUEST_FALLBACK_RECOVERY` (`S6`): `{ intent, resource_id, episode_id? }` -> recomputes single recovery action (`COMPLETE` | `REENTER` | `SUPPORT` | `UNAVAILABLE`) and records support escalation / re-entry guidance without silent access.
- `SCHEDULE_REMINDER` (`S7`): `{ intent, resource_id, community_id, subject_id, notice_kind, episode_id? }` -> schedules `OnboardingReminder` (`due = first_received_at + 3600s`, `expires_at = min(episode_expiry, policy_deadline, due + 24h)`).
- `EVALUATE_REMINDERS` (`S7`): `{ intent, resource_id, subject_id?, at_utc_secs? }` -> evaluates due reminders against cap (100/resource/min) & rolling 24h suppression (`now >= next_eligible_at`, `23:59 -> 00:01` UTC denied); emits DM or `FallbackInstruction` `Operation`.
- `CANCEL_REMINDER` (`S7`): `{ intent, reminder_id, reason }` -> cancels `SCHEDULED` reminder (`CANCELLED`) without altering already-sent `ADMITTED` history.

## 2. Loopback Testing Adapter (`POST /v2/testing/entry-event`)
Requires `X-Functional-Session-Token`. Strictly `kind`:
- `GUARD_CAPABILITY_UPDATE` (`S5`): `{ kind, resource_id, guard_capable: "TRUE"|"FALSE"|"UNKNOWN", via_set_my_settings?: bool }` (`via_set_my_settings=true` cannot flip `guard_assigned`!)
- `GUARD_ASSIGNMENT_UPDATE` (`S5`): `{ kind, resource_id, guard_assigned: "TRUE"|"FALSE"|"UNKNOWN", guard_bot_id? }`
- `CHAT_JOIN_REQUEST` (`S3`): `{ kind, resource_id, community_id, subject_id, via_managed_route: bool, submission_id?, now_secs? }`
- `GUARD_QUERY_EXPIRE` (`S5`): `{ kind, query_id, now_secs? }`
- `CHAT_MEMBER_JOIN_DIRECT` (`S6`): `{ kind, resource_id, community_id, subject_id, route_source: "DIRECT_ADD"|"OLD_INVITE_LINK"|"ANOTHER_ADMIN"|"FLEXIBLE_DIRECT", dm_available?: bool }`
- `MY_CHAT_MEMBER_RIGHTS_CHANGE` (`S5`): `{ kind, resource_id, bot_is_admin: bool, can_invite_users: bool, can_restrict_members: bool }`
- `CHANNEL_DISCUSSION_EVENT` (`S6`): `{ kind, channel_resource_id, discussion_resource_id, subject_id, channel_read_observed: bool, discussion_presence: "PRESENT"|"ABSENT"|"UNKNOWN" }`
- `REMINDER_TICK` (`S7`): `{ kind, resource_id, subject_id, now_secs, simulate_unknown_delivery?: bool, dm_available?: bool }`
- `OPERATION_OUTCOME_REPORT` (`S8`): `{ kind, operation_id, operation_state: "CONFIRMED"|"FAILED"|"UNKNOWN"|"EXPIRED", telegram_observation?: "PRESENT"|"ABSENT"|"UNKNOWN", reason_code? }`
