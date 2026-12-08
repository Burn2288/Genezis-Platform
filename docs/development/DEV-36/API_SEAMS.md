# DEV-36 Authoritative API Seams, Contracts & UI Contracts

All contracts execute via `POST /v2/contracts/{child_id}` inside a single PostgreSQL `MfaStore` UOW (`BROWSER_COOKIE` or functional cookie). Mutating contracts enforce Origin/CSRF checks, `BOOTSTRAP_RESTRICTED -> 403`, `idempotency_key`, and `expected_version >= 1`. Zero `chrono::Utc::now()` / `Local::now()` calls inside domain handlers (caller passes explicit `now_secs`, HTTP layer passes `SystemTime::now()` unix seconds).

## 1. Unified Portal Snapshot Contract
- `CR-19.portal.projection.v1` (`portal.read`, read-only session):
  - `input`: `{}` (uses `scope.tenant_id`, plus optional `target_subject_id`, `handle_query`)
  - `result`: `{ tenant_id, community_id, subject_id, uid_active: true, state_version, hours: SupportHoursWire, tickets: SupportTicketWire[], appealable_restrictions: AppealRestrictionWire[], diagnostic_refs: RedactedDiagnosticRefWire[], op_cases: OpCaseWire[], jit_grants: OpJitGrantWire[], own_profile: ProfileWire | null, handle_records: HandleRecordWire[], entitlements: EntitlementSnapshotWire, permitted_actions: string[], audit_log: PortalAuditWire[] }`
  - Participant isolation: if caller lacks `portal.support.team`, `tickets[].messages` filters out `visibility == "INTERNAL"` and only returns tickets created by caller (`author_subject_id == ctx.subject_id`); OP lane fields (`op_cases`, `jit_grants`, `redacted_diagnostics`) are masked (`[]`) unless caller holds `portal.op.read` or is a valid OP actor (`SUBJECT_OWNER_DIAG` / `SUBJECT_PRIVACY_AGENT` / `SUBJECT_ANALYTICS_ADMIN` in OP role).

## 2. Support & Appeals Contracts (`CR-11.*`)
1. `CR-11.ticket.get_availability.v1` (`portal.support.read`, read-only):
   - `input`: `{ community_id: string }`
   - `result`: `{ community_id, timezone, schedule_label, available_now: bool, response_sla_minutes: u32, non_urgent_notice: string }`
2. `CR-11.ticket.create.v1` (`portal.support.self`, mutation, `idempotency_key`, `expected_version >= 1`):
   - `input`: `{ community_id: string, kind: "GENERAL" | "APPEAL", subject_title: string, body: string, restriction_id?: string | null, topic_resource_id?: string | null }`
   - If `kind == "APPEAL"`, requires non-empty `restriction_id` matching an active/historical appealable restriction (`400` if missing).
   - `result`: `{ ticket: SupportTicketWire, state_version }`
3. `CR-11.ticket.list.v1` & `CR-11.ticket.read.v1` (`portal.support.read`, read-only):
   - `CR-11.ticket.list.v1` `input`: `{ view: "MY" | "QUEUE", community_id: string, state_filter?: string, kind?: string }` (`view == "QUEUE"` requires `portal.support.team` -> `403` for member/applicant).
   - `CR-11.ticket.read.v1` `input`: `{ ticket_id: string }` (`404` if not found or foreign tenant; `403` if neither ticket author nor `portal.support.team`; filters `INTERNAL` messages for author without `portal.support.team`).
4. `CR-11.ticket.assign.v1` (`portal.support.team`, mutation, `CAS expected_version`):
   - `input`: `{ ticket_id: string, assignee_id: string, reason_code: string }`
   - `result`: `{ ticket: SupportTicketWire, state_version }`
5. `CR-11.ticket.reply.v1` (`portal.support.self` for `PUBLIC` on own ticket; `portal.support.team` required for `INTERNAL` or replying to another user's ticket, mutation, `CAS expected_version`):
   - `input`: `{ ticket_id: string, body: string, visibility: "PUBLIC" | "INTERNAL" }`
   - `result`: `{ ticket: SupportTicketWire, message_id, state_version }`
6. `CR-11.ticket.escalate.v1` (`portal.support.team`, mutation, `CAS expected_version`):
   - `input`: `{ ticket_id: string, target_queue_id: string, reason_code: string }` -> transitions state to `ESCALATED` (`escalated_queue_id` set).
7. `CR-11.ticket.close.v1` (`portal.support.team`, mutation, `CAS expected_version`):
   - `input`: `{ ticket_id: string, resolution_note: string }` -> requires non-empty `resolution_note` (`400` if empty); sets `state = "CLOSED"`.
8. `CR-11.ticket.reopen.v1` (`portal.support.self` on own closed ticket or `portal.support.team`, mutation, `CAS expected_version`):
   - `input`: `{ ticket_id: string, body: string }` -> requires `state == "CLOSED"` (`409 INVALID_STATE` otherwise) and exact `expected_version == ticket.version` (`409 VERSION_CONFLICT` on stale version); transitions to `REOPENED`.
9. `CR-11.appeal.review.v1` (`portal.support.appeal`, mutation, `CAS expected_version`):
   - `input`: `{ ticket_id: string, decision: "UPHOLD" | "OVERTURN" | "REDUCE", reason_code: string }`
   - Updates ONLY the target `ticket.restriction_id` (`status = "OVERTURNED" | "UPHELD" | "REDUCED"`), leaving all sibling restrictions untouched! Sets `ticket.appeal_decision`.
10. `CR-11.ticket.link_diagnostic.v1` (`portal.support.team`, mutation, `CAS expected_version`):
    - `input`: `{ ticket_id: string, operation_id: string }` -> attaches existing redacted diagnostic reference `operation_id` without expanding tenant/member visibility (`participant` sees only `{ diagnostic_ref_id, operation_id, visibility: "OP_REDACTED" }`, never raw secrets/redacted payloads).

## 3. OP Case, JIT & Redacted Diagnostics (`CR-14.op.*`, `CR-10.op.*`)
- Strict OP separation: `is_op_eligible(subject_id)` allows ONLY dedicated OP actors (`subj-dev25-owner-diag`, `subj-dev25-privacy`, `subj-dev25-analytics`, NOT regular tenant-only `subj-dev25-member`, `subj-dev25-mod`, `subj-dev25-owner` without OP eligibility). Regular tenant-only sessions attempting any `CR-14.op.*` or `CR-10.op.*` command receive `403 OP_LANE_REQUIRED`!
1. `CR-14.op.case.open.v1` (OP eligible requester, mutation):
   - `input`: `{ ticket_id: string, reason: string, target_resource_id: string, duration_seconds: i64 }` -> requires existing `ticket_id` in same tenant (`404 TICKET_NOT_FOUND` if missing). Sets `case.state = "OPEN"`.
2. `CR-14.op.jit.request.v1` (OP eligible requester, mutation):
   - `input`: `{ case_id: string, expected_case_version: u64, actions: string[], duration_seconds: i64 }` -> `60..=3600`, creates `PENDING` JIT grant (`requester_id = ctx.subject_id`).
3. `CR-14.op.jit.decide.v1` (Independent OP authorizer, mutation):
   - `input`: `{ jit_id: string, expected_version: u64, decision: "APPROVE" | "DENY" }`
   - Fail-closed self-approval check: if `ctx.subject_id == jit.requester_id` -> `403 SELF_APPROVAL_FORBIDDEN`! Independent OP authorizer (`subj-dev25-owner-diag` if requested by `subj-dev25-privacy`, or vice versa) approves -> `ACTIVE` with `expires_at_secs = now_secs + duration_seconds`.
4. `CR-14.op.jit.revoke.v1` (OP requester or authorizer, mutation):
   - `input`: `{ jit_id: string, expected_version: u64, close_case: bool, reason: string }` -> sets JIT `REVOKED` and optionally closes `OpCase`.
5. `CR-10.op.case.diagnostics.read.v1` (OP lane + ACTIVE unexpired non-revoked JIT matching `case_id` & `operation_id`, read-only):
   - `input`: `{ operator_case_id: string, jit_grant_id: string, operation_id: string, now_secs?: i64 }`
   - Rejects `403` if caller lacks OP lane, JIT is not `ACTIVE`, `now_secs >= expires_at_secs`, or `case_id` mismatch. Returns strictly redacted safe diagnostics (`tenant_redacted: true`, `secrets_stripped: true`, `reason_codes`, `summary` — zero expanded tenant content visibility).

## 4. Voluntary Profile & Global Handle Contracts (`CR-15.*`, `CR-16.*`)
- Operational UID & authority (`subj-dev25-*`) always work independently of whether a voluntary Profile exists or is deleted.
1. `CR-15.profile.create.v1` (`portal.profile.self`, mutation):
   - `input`: `{ notice_version: string, opt_in: bool, display_name?: string, bio?: string }` -> requires `opt_in == true` (`400`); creates profile with `visibility = "PRIVATE"`, `published_fields = []` (`FC-PROFILE-CREATE` private default).
2. `CR-15.profile.read.v1` (`portal.profile.self`, read-only): returns caller's own profile (`own_profile` may be `null` if deleted/not created) + `uid_active: true` + `deleted_watermark` + `cache_ack_generation`.
3. `CR-15.profile.update.v1` (`portal.profile.self`, mutation, `CAS expected_version`):
   - `input`: `{ display_name?: string, bio?: string, preferred_badge?: string }` -> `409 VERSION_CONFLICT` on stale `expected_version`.
4. `CR-15.profile.publish.v1` (`portal.profile.self`, mutation, `CAS expected_version`):
   - `input`: `{ published_fields: string[], visibility: "COMMUNITY" | "PUBLIC" }` -> updates visible audience and published field whitelist.
5. `CR-15.profile.lookup.v1` (`portal.profile.visible`, read-only):
   - `input`: `{ profile_id: string, expected_generation?: u64, caller_audience?: "COMMUNITY" | "PUBLIC" }`
   - If profile was withdrawn or deleted -> `404 PROFILE_NOT_VISIBLE` (even though operational UID remains active!). If `visibility == "COMMUNITY"` and `caller_audience == "PUBLIC"` -> `403 AUDIENCE_FORBIDDEN` (`404`/`403` restricted!). Returns ONLY `published_fields`.
6. `CR-15.profile.unpublish.v1` (`portal.profile.self`, mutation, `CAS expected_version`):
   - Withdraws public projection (`visibility = "PRIVATE"`, `published_fields = []`, increments `version`), preserving private profile draft, operational UID, and handle reservation (`withdraw != delete`).
7. `CR-15.profile.delete.v1` (`portal.profile.self`, mutation, `CAS expected_version`):
   - `input`: `{ reason_code: string, confirmation_ref: string }` -> terminates Profile (`deleted = true`, clears projection, increments global `delete_watermark` and `cache_ack_generation`), keeping operational UID active (`uid_active = true`).
8. `CR-16.handle.availability.v1` (`portal.handle.self`, read-only/rate-checked):
   - `input`: `{ handle: string }` -> normalizes (`trim`, strip leading `@`, ASCII lowercase, `^[a-z0-9_]{3,24}$` -> `400 HANDLE_INVALID` on invalid). Returns `{ normalized_handle, available: bool, status_code: "AVAILABLE" | "CLAIMED" | "QUARANTINED" }` — **NEVER reveals owner `subject_id` or `tenant_id`**. Enforces per-caller lookup count limit (`max 25` -> `429 RATE_LIMITED`).
9. `CR-16.handle.claim.v1` (`portal.handle.self`, mutation):
   - `input`: `{ handle: string }` -> normalizes handle; if active (`CLAIMED`) -> `409 HANDLE_ALREADY_CLAIMED`; if released and in cooldown (`QUARANTINED` before reissue review) -> `409 HANDLE_QUARANTINED`. Otherwise claims atomically (`generation = next_gen`, default `1`).
10. `CR-16.handle.release.v1` (`portal.handle.self`, mutation, `CAS expected_version`):
    - `input`: `{ handle: string, generation: u64 }` -> requires matching active owner & `generation`; transitions state to `QUARANTINED` (blocks naive re-claim until reissue review clears/advances generation).
11. `CR-16.handle.reissue.review.v1` (`portal.handle.reissue`, **Step-Up required via `consume_step_up_proof_shared`**, mutation):
    - `input`: `{ reservation_id: string, generation: u64, decision: "APPROVE" | "DENY", reason_code: string, reclaim_to_subject_id?: string | null }`
    - Validates active `QUARANTINED` handle & matching `generation`; on `APPROVE`, advances `generation = generation + 1`, rotates opaque `handle_link_token`, resets state to `AVAILABLE` (or assigns new generation to `reclaim_to_subject_id` if provided). Stale `generation` lookups or old generation cache references fail closed with `409 STALE_HANDLE_GENERATION`!

## 5. Freemium Plans, Entitlements & Quotas (`CR-03.entitlements.read.v1`, `CR-19.plan.*`)
- Plan catalog (NO prices, NO billing/payment provider — `FC-PLAN-PAYMENTS` remains `PROPOSED`):
  - `FREE`: `max_rules = 2`, `max_resources = 2`, `max_exports_per_day = 1`, `retention_days = 7`, `custom_spaces_enabled = false`, `downgrade_preserved_capabilities = ["read", "support", "export", "correction"]`.
  - `PRO`: `max_rules = 20`, `max_resources = 10`, `max_exports_per_day = 20`, `retention_days = 90`, `custom_spaces_enabled = true`.
  - `ENTERPRISE`: `max_rules = 200`, `max_resources = 100`, `max_exports_per_day = 200`, `retention_days = 365`, `custom_spaces_enabled = true`.
1. `CR-03.entitlements.read.v1` (`portal.plan.read`, read-only): returns current plan tier, usage counters (`rules_used`, `resources_used`, `exports_used`), quota limits, `entitlement_grants_admin_rights: false`, `billing_payments_enabled: false`, `downgrade_preserved_data: true`, `version`.
2. `CR-19.plan.quota.check.v1` (`portal.plan.read`, optional synthetic usage probe mutation when `consume == true`):
   - `input`: `{ quota_kind: "rules" | "resources" | "exports", delta: u32, consume?: bool }`
   - If `used + delta > limit` -> rejects fail-closed with `403 QUOTA_EXCEEDED` (`remaining`, `limit`, `used`). When `consume == true` and within limit, increments counter (`plan.used`). **Strictly never checks or grants admin/mod capabilities**.
3. `CR-19.plan.change.v1` (`portal.plan.manage`, **Step-Up required via `consume_step_up_proof_shared`**, `CAS expected_version`):
   - `input`: `{ target_plan: "FREE" | "PRO" | "ENTERPRISE", reason_code: string }`
   - Missing Step-Up -> `403`; consumed proof replay -> `409`; stale `expected_version` -> `409 VERSION_CONFLICT`.
   - Upgrade (`FREE -> PRO`/`ENTERPRISE`) restores quota immediately; Downgrade (`PRO -> FREE`) preserves existing stored counters/tenant records and guarantees `read`/`support`/`export`/`correction` remain accessible (`entitlement_grants_admin_rights: false`).

## 6. Role-Free Capability Matrix (`PortalCapability`)
- `proj-alpha`:
  - `subj-dev25-owner`, `subj-dev25-admin`: all non-OP portal capabilities (`portal.read`, `portal.support.read`, `portal.support.self`, `portal.support.team`, `portal.support.appeal`, `portal.profile.self`, `portal.profile.visible`, `portal.handle.self`, `portal.handle.reissue`, `portal.plan.read`, `portal.plan.manage`) — NO OP lane (`op_eligible = false`).
  - `subj-dev25-owner-diag`, `subj-dev25-privacy`: all portal capabilities + `portal.op.read` + `portal.op.case` + `portal.op.jit_authorize` (independent OP actors; both are OP eligible, so one requests JIT and the other decides JIT!).
  - `subj-dev25-mod`: `portal.read`, `portal.support.read`, `portal.support.self`, `portal.support.team`, `portal.support.appeal`, `portal.profile.self`, `portal.profile.visible`, `portal.handle.self`, `portal.plan.read` (`403` on `plan.manage`, `handle.reissue`, and `403 OP_LANE_REQUIRED` on OP commands).
  - `subj-dev25-member`: `portal.read`, `portal.support.read`, `portal.support.self`, `portal.profile.self`, `portal.profile.visible`, `portal.handle.self`, `portal.plan.read` (`403` on `support.team`, `support.assign/escalate/close`, `appeal.review`, `plan.manage`, `handle.reissue`, OP lane).
  - `subj-dev25-applicant`, `subj-dev25-applicant-2`: `404 TENANT_NOT_VISIBLE` on `proj-alpha` portal endpoints (or `403` if tenant onboarding session without portal grant).
- `proj-beta`: `subj-dev25-foreign` on `proj-beta` ONLY (`404 TENANT_NOT_VISIBLE` on `proj-alpha`).
- `Status::Revoked` in `AuthorityState` -> `403 FORBIDDEN`.

## 7. TypeScript UI Routes & `data-testid` Contracts (`S3` / `S6` / `S7`)
- Routes: `{ kind: "support" }` <-> `/app/support` (`nav-support`), `{ kind: "profile" }` <-> `/app/profile` (`nav-profile`), `{ kind: "plans" }` <-> `/app/plans` (`nav-plans`).
- Each view MUST include `useEffect(() => { setFeedback(null); setError(null); }, [locale]);`.
- Required `data-testid`s:
  - `SupportView.tsx` + panels: `support-view`, `support-refresh-btn`, `support-hours-banner`, `support-nonclaim-banner`, `support-feedback`, `support-error`, `support-offline-banner`, `support-tickets-panel`, `ticket-kind-select`, `ticket-title-input`, `ticket-body-input`, `ticket-restriction-input`, `ticket-create-btn`, `ticket-row-<id>`, `ticket-assign-btn`, `ticket-reply-input`, `ticket-reply-vis-select`, `ticket-reply-btn`, `ticket-escalate-btn`, `ticket-close-btn`, `ticket-reopen-btn`, `ticket-appeal-decision-select`, `ticket-appeal-review-btn`, `ticket-link-diag-btn`, `support-op-panel`, `op-case-open-btn`, `op-jit-request-btn`, `op-jit-decide-btn`, `op-diag-read-btn`, `op-jit-revoke-btn`, `op-diag-output`.
  - `ProfileView.tsx` + panels: `profile-view`, `profile-refresh-btn`, `profile-uid-badge`, `profile-feedback`, `profile-error`, `profile-privacy-panel`, `profile-name-input`, `profile-bio-input`, `profile-create-btn`, `profile-save-btn`, `profile-audience-select`, `profile-publish-btn`, `profile-withdraw-btn`, `profile-delete-btn`, `profile-lookup-result`, `handle-registry-panel`, `handle-query-input`, `handle-check-btn`, `handle-availability-badge`, `handle-claim-btn`, `handle-release-btn`, `handle-reissue-stepup-btn`, `handle-reissue-approve-btn`, `handle-generation-badge`.
  - `PlansView.tsx` + panels: `plans-view`, `plans-refresh-btn`, `plans-feedback`, `plans-error`, `plans-entitlements-panel`, `plans-tier-badge`, `plans-quota-kind-select`, `plans-quota-check-btn`, `plans-quota-status`, `plans-target-tier-select`, `plans-stepup-btn`, `plans-change-btn`, `plans-audit-log`.
