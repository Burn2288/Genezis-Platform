# DEV-25 Stream 3 Notes — Core Home Projection, `Action::DiagnosticsRead` & `homeContext.tsx`

Scope: Wave 1 backend Home projection, independent `Action::DiagnosticsRead` capability, `MfaState` UX persistence fields, and React 19 `HomeProvider`/`useHome` state context.

---

## 1. Rust Backend Deliverables (`s3`)

1. **`crates/runtime/src/authority/model.rs`:**
   - Added `#[serde(rename = "diagnostics.read")] DiagnosticsRead` to `enum Action`.
   - Updated `Action::ALL` (`[Self; 21]`) and `Action::as_str()` (`"diagnostics.read"`).
   - Preserved `Role::default_actions()` strictly empty (`&[]`); `DiagnosticsRead` requires neither step-up nor independent approval (`requires_step_up == false`, `requires_independent_approval == false`).

2. **`crates/runtime/src/mfa/mod.rs`:**
   - Added two `#[serde(default)]` fields on `MfaState`:
     - `pub(crate) ux_home: crate::core_ops::home_projection::UxHomeState`
     - `pub(crate) preferences: crate::core_ops::preferences::PreferencesState`
   - Existing `#[serde(deny_unknown_fields)]` and release-mode pass-through fields remain intact.

3. **`crates/runtime/src/core_ops/home_projection.rs` (NEW — exported by `s2` in `core_ops/mod.rs` in Wave 2):**
   - Persisted models: `UxHomeState`, `HomeProjectRecord`, `HomeProjectState`, `ResourceSetupRecord`, `CommunityHomeConfig`, `PublicationState`, `CommunityRulesConfig`, `MemberHomeObservation`, `OnboardingState`, `GrantState`, `ObservationState`, `DiagnosticEntry`, `PermittedActionDescriptor`.
   - Authoritative DEV-12 capability evaluation (zero role-label shortcuts):
     - `subject_has_action(authority, subject_id, target_scope, action, now_secs)` and `compute_permitted_actions(authority, subject_id, tenant_id, resource_id, now_secs)` evaluate live `authority::policy::current_grant` lineage chains (active status, unexpired against `now_secs`, active project/resource/membership, matching epochs, valid parent chain).
     - `CR-10.diagnostics.read.v1` is emitted in `permitted_actions` and authorized ONLY when `Action::DiagnosticsRead` is explicitly held.
   - Contract handlers (all returning closed D2 envelopes or `HomeProjectionError` with `to_error_envelope(correlation_id)`):
     - `handle_home_read(home_state, authority, subject_id, req_val)` + deterministic `handle_home_read_at(..., now_secs)` — `CR-03.home.read.v1` strictly conforming to `CR-03.home.read.v1.schema.json` (`PUBLISHED` vs `UNCONFIGURED` `oneOf` branches, safe public visitor defaults when `subject_id == None`).
     - `handle_home_context(home_state, authority, subject_id, audience_bot_id, req_val, now_secs)` — `CR-03.home.context.v1` returning accessible projects only, presentation-only `presentation_role` (`OWNER|ADMIN|MODERATOR|MEMBER|APPLICANT`), `diagnostics_permitted`, and `future_routes_status`.
     - `handle_project_list(home_state, authority, subject_id, req_val, now_secs)` — `CR-01.project.list.v1` strictly matching `CR-01.project.list.v1.schema.json`.
     - `handle_project_read(home_state, authority, subject_id, req_val, now_secs)` — `CR-01.project.read.v1` strictly matching `CR-01.project.read.v1.schema.json` (requires active membership AND `Action::ProjectRead`).
     - `handle_diagnostics_read(home_state, authority, subject_id, req_val, now_secs)` — `CR-10.diagnostics.read.v1` (returns `403 FORBIDDEN` unless `Action::DiagnosticsRead` is explicitly held, even for Owner/Admin labels; otherwise safe redacted `{ scope, diagnostic_entries, status: "DIAGNOSTICS_READY" }`).
     - `handle_guarded_action_preflight(command_id, authority, subject_id, req_val, now_secs)` — checks `Action::FormPublish` (`CR-09.rule.publish.v1`) / `Action::BindingManage` (`CR-01.binding.rotate.v1`); returns `403 FORBIDDEN` if revoked/missing, or honest `409 INVALID_STATE` (`FUTURE_ROUTE_DEV26`) if permitted (never faking mutation success).
   - Unit tests cover public visitor safety, zero implicit role-label capability, independent `diagnostics.read` gating, live revocation updating `permitted_actions` & denying direct preflight, separate `UNCONFIGURED`/`NOT_STARTED`/`SUBMITTED`/`GRANTED`/`PRESENT`/`UNKNOWN` projections, and foreign-subject isolation + unknown-field rejection.

---

## 2. Frontend Seam Contract (`apps/mini-app/src/state/homeContext.tsx`)

### Expected Imports from Wave 2 (`s2`: `../api/types` & `../api/client`)
- `../api/client`:
  - `callContract<TResult>(childId: string, body: Record<string, unknown>, options?: { mutation?: boolean; signal?: AbortSignal }): Promise<ContractEnvelope<TResult>>`
  - `newRequestId(prefix?: string): string`
  - `isApiError(err: unknown): err is ApiError`
- `../api/types`:
  - `ApiError` (`code`, optional `correlation_id`, `retryable`, optional `httpStatus`, `offline`, `unknown`, `field_errors`)
  - `ContractEnvelope<T>` (`request_id`, `result`, `correlation_id`)
  - `ScopeSelector`, `PresentationRole`, `PermittedAction`, `HomeProjectSummary`, `HomeContextResult`, `HomeReadResult`, `ProjectListResult`, `ProjectReadResult`, `DiagnosticsReadResult`, `UiViewState`.

### Exported Consumer Interface (for `s4`, `s5`, `s6`)
- `<HomeProvider authenticated sessionSubjectId sessionKey defaultTenantId? defaultCommunityId? onUnauthenticated?>`
- `useHome(): HomeContextValue` exposing `viewState`, `isOffline`, `homeContext`, `homeRead`, `offlineSnapshot`, `projectList`, `projectRead`, `diagnostics`, `diagnosticsError`, `diagnosticsLoading`, `activeProjectId`, `activeCommunityId`, `activeProject`, `permittedActions`, `lastError`, `lastCorrelationId`, `hasPermittedAction(commandId)`, `selectProject`, `selectPublicCommunity`, `refreshHome`, `loadProjectList`, `loadProjectDetail`, `loadDiagnostics`, `preflightGuardedAction`, `clearHomeCache`.
- Offline cache stores ONLY non-secret read-only presentation fields keyed by `(actor, tenantId, communityId)`, forces `permittedActions = []` in `OFFLINE_LIMITED` mode, and clears immediately on account/session/project switch or `UNAUTHENTICATED`/`SESSION_EXPIRED`.
