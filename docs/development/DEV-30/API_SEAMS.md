# DEV-30 API & Transport Seams (`API_SEAMS.md`)

All contracts run over `POST /v2/contracts/{childID}` (`X-Contract-Manifest: 2`, HttpOnly HMAC cookie, double-submit CSRF, Origin check). No real Telegram network calls (`TELEGRAM_LIVE_GUI_NOT_RUN=true`).

## 1. Closed Frozen D2 Contracts (`access_queue::is_dev30_access_contract`)

1. **`CR-06.access.request.v1`** (`S2` `queue.rs`, cap `access.self`):
   - Request (`deny_unknown_fields`): `{ request_id, scope: TENANT, input: { resource_id, kind: "JOIN"|"ADDITIONAL" }, idempotency_key, expected_version, security_references? }`
   - Result: `{ id, version: 1, state: "PENDING" }`
2. **`CR-06.access.cancel.v1`** (`S2` `queue.rs`, cap `access.self`):
   - Request: `{ request_id, scope: TENANT, input: { request_id: string }, idempotency_key, expected_version, security_references? }`
   - Result: `{ id, version, state: "CANCELLED" }` (`version >= 2`)
3. **`CR-06.access.list.v1`** (`S2` `queue.rs`, cap `access.read`):
   - Request: `{ request_id, scope: TENANT, input: { page: { limit?, cursor? } }, security_references? }`
   - Result: `{ items: [{ request_id, resource_id, version, state, allowed_actions }], next_cursor }` (`allowed_actions`: subset of `"CR-07.request.decide.v1"`, `"CR-07.request.override.v1"`, `"CR-06.access.cancel.v1"`)
4. **`CR-07.request.decide.v1`** (`S4` `decide.rs`, cap `request.decide`):
   - Request: `{ request_id, scope: TENANT, input: { request_id, decision: "APPROVE"|"DECLINE", reason }, idempotency_key, expected_version, security_references? }`
   - Result: `{ request_id, version, decision, operation_id }` (`version >= 2`)
   - Enforces `PENDING` state, CAS (`409 VERSION_CONFLICT`), non-empty reason on `DECLINE`.
5. **`CR-07.request.override.v1`** (`S5` `override_flow.rs`, cap `request.override`):
   - Request: `{ request_id, scope: TENANT, input: { request_id, decision: "APPROVE"|"DECLINE", reason }, idempotency_key, expected_version, security_references? }`
   - Result: `{ request_id, version, decision, operation_id }` (`version >= 2`)
   - Strictly Owner-capable (`request.override`); Admin/Moderator without `request.override` receives `403 FORBIDDEN`. Appends immutable `DecisionHistoryEntry` keeping full prior decision trail.
6. **`CR-10.operation.read.v1`** (already unified in `entry/operations.rs` — reads linked decide/override `EntryOperationRecord`).

## 2. Read-Only Queue & Applicant Projection Extensions (`S6` `status_projection.rs`)

7. **`CR-06.access.projection.v1`** (mutation=`false`):
   - Request (`deny_unknown_fields`): `{ request_id, scope: TENANT, input: { view: "QUEUE"|"DETAIL"|"SELF", resource_id?, access_request_id?, state_filter?: "ALL"|"PENDING"|"PROCESSED"|"APPROVED"|"DECLINED"|"CANCELLED" } }`
   - Returns filtered queue items with permitted applicant label, onboarding status, entry mode, `decision_reason`, `overridden`, `history` (`Vec<DecisionHistoryEntry>`), `allowed_actions`, linked `operation` summary (`operation_id`, `state`, `observed_at`), separate `telegram_observation` (`PRESENT|ABSENT|UNKNOWN`), `next_step`, and `permitted_actions`.
8. **`CR-04.onboarding.projection.v1` (`SELF`) enrichment + `CR-05.source.submit.v1` hook (`browser_session.rs`):**
   - When `CR-05.source.submit.v1` commits, calls `access_queue::queue::enqueue_from_onboarding_submission(...)` in the same PostgreSQL `uow` so the submitted applicant appears in the real Decision Queue immediately.
   - When `CR-04.onboarding.projection.v1` (`SELF`) runs, calls `access_queue::status_projection::attach_decision_status_to_self_projection(...)` to populate `decision_state`, `decision_request_id`, `decision_reason`, `decision_overridden`, `decision_next_step`, `decision_operation_id`, `decision_operation_state`, `decision_updated_at` without touching `telegram_observation`.
