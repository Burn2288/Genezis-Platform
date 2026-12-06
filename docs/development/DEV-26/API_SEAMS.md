# DEV-26 Canonical API Seams, Contracts & Shared UI Conventions

All streams (`S1`–`S10`, `ROOT`) MUST conform strictly to these canonical D2-aligned wire schemas, Rust handler seams, TypeScript exports, routes, and `data-testid` hooks so parallel development integrates cleanly with zero schema drift.

---

## 1. Transport, Session & Synthetic Test Contour

- **Endpoint:** `POST /v2/contracts/{childID}` (`X-Contract-Manifest: 2`, `Content-Type: application/json`, `credentials: "same-origin"`).
- **CSRF & Origin:** All mutations require `X-CSRF-Token` matching `genezis_csrf` cookie + loopback `Origin` check.
- **Session Isolation:** Cookies (`genezis_session`, `genezis_csrf`) are `HttpOnly; SameSite=Strict` HMAC-SHA256 authenticated against `dev10_identity.session`. Never stored in `localStorage`/`sessionStorage`/URL.
- **Synthetic Personas (`POST /v2/testing/synthetic-entry`):**
  - Preserved DEV-25 personas: `owner`, `owner_with_diag`, `admin`, `moderator`, `member`, `applicant`, `foreign_owner`.
  - Added DEV-26 personas:
    - `bootstrap_owner` (`subj-dev26-boot-owner`): independent verified synthetic provider identity (distinct from bot tokens) for `CR-02.bootstrap.session.establish.v1`.
    - `invitee` (`subj-dev26-invitee`): independent recipient identity for `CR-12.capability.accept.v1` in a separate browser context.
    - `approver` (`subj-dev26-approver`): independent approver identity for `CR-14.assurance.approve.v1` (transfer dual approval).
- **Synthetic Bot Tokens (`DEV14_TEST:` / `DEV26_TEST:`):**
  - Real Telegram token format (`^\d+:[A-Za-z0-9_-]{20,}$`) is strictly rejected (`400 INVALID_REQUEST`).
  - Accepted deterministic synthetic tokens (cleared immediately from UI inputs, zeroized in Rust):
    - `DEV26_TEST:bot-900001-primary` -> `bot-syn-900001` (`fixture Bot 1`)
    - `DEV26_TEST:bot-900001-rotated` -> `bot-syn-900001` (`replacement credential` for rotation)
    - `DEV26_TEST:bot-900002-secondary` -> `bot-syn-900002` (`fixture Bot 2`)
    - Any unknown `DEV26_TEST:`/`DEV14_TEST:` token -> `403 FORBIDDEN`.
- **Synthetic Chat Verification Rules (`CR-01.resource.control.verify.v1`):**
  - `provider_chat_id` starting with `-100999` (or containing `insufficient`) -> `state: "REJECTED"`, `reason_code: "INSUFFICIENT_BOT_RIGHTS"`, `can_invite_users: false`, `evidence_id: null`.
  - `provider_chat_id` starting with `-100888` (or containing `unknown`) -> `state: "UNKNOWN"`, `reason_code: "OBSERVATION_UNCONFIRMED"`, `can_invite_users: null`, `evidence_id: null`.
  - Other valid `-100...` synthetic chats (e.g. `-1002601001`, `-1002601002`) -> `state: "VERIFIED"`, `reason_code: "VERIFIED_SUFFICIENT"`, `can_invite_users: true`, `is_administrator: true`, `evidence_id: "ev-..."`.

---

## 2. Backend Contract Envelope & Endpoints (`crates/runtime/src/core_ops/management_ops.rs`)

Common request fields: `request_id: string`, `scope: ScopeSelector`, `input: object`, plus for mutations: `idempotency_key: string`, `expected_version: integer >= 1`, `security_references?: { proof_id?: string, approval_ids?: string[] }`.

### 2.1 Bootstrap & Owner Verification (`S1` backend / `S2` UI)
- **`CR-02.bootstrap.session.establish.v1`** (`GLOBAL_OWNER`):
  - Input: `{ provider_assertion_receipt_id, bootstrap_audience, nomination_receipt_id }`.
  - Rejects raw bot token strings as identity proof (`403 BOT_TOKEN_NOT_OWNER_IDENTITY`).
  - Issues `BOOTSTRAP_RESTRICTED` HttpOnly session cookie (only allowed on `CR-01.project.create.v1`, `CR-02.session.{read,revoke}.v1`, `CR-14.assurance.*`, `CR-01.binding.activate.v1{intent:"FIRST_OWNER"}`; rejected `403` on ordinary tenant team/custody/diagnostics contracts).
  - Result: `{ session_id, subject_id, scope_kind: "GLOBAL_OWNER", version: 1, state: "ACTIVE", expires_at, purpose: "BOOTSTRAP_RESTRICTED", bootstrap_nomination_id, telegram_identity_verified: true }`.
- **`CR-01.project.create.v1`** (`GLOBAL_OWNER`, bootstrap or owner session):
  - Input: `{ name }`.
  - Persists `ProjectRecord` (`STAGED`) + `CommunityHomeConfig` + initial `ResourceRecord` (`STAGED`) + server `FirstOwner` permit, and returns:
    `{ id, name, version: 1, state: "STAGED", bootstrap_permit_id, verified_enrollment_id, resource_setup: { community_id, community_version: 1, primary_resource_id, resource_version: 1, state: "STAGED", kind: "UNVERIFIED_TELEGRAM" } }`.
- **`CR-01.binding.activate.v1`** (`intent: "FIRST_OWNER"` on `GLOBAL_OWNER`):
  - Input: `{ intent: "FIRST_OWNER", project_id, bootstrap_permit_id, verified_enrollment_id }` + valid `security_references.proof_id`.
  - Transitions project `STAGED -> ACTIVE`, upgrades bootstrap session to project `OWNER` session granting `{ project.read, team.read, capability.delegate, binding.read, binding.manage, binding.custody.status.read, operation.read, operation.self }` (deliberately WITHOUT `diagnostics.read`), persists across re-login.

### 2.2 Server StepUpProof & Dual Approval (`S1` backend + `StepUpPanel.tsx`)
- **`CR-14.assurance.read.v1`**: `{ reference_id }` -> `{ reference_id, state, expires_at, version, record_kind, binding }`.
- **`CR-14.assurance.establish.v1`**: consumes server `{ challenge_id, factor_receipt_id }` (from `CR-14.assurance.browser.{start,complete}.v1`) + `{ intent_command_id?, intent_target_id? }` -> `{ reference_id /* proof_id */, state: "ACTIVE", expires_at, proof_status: "ACTIVE", approval_status, next_action, challenge_version, version, intent_id, approval_id? }`.
- **`CR-14.assurance.approve.v1`**: `{ intent_id, decision: "APPROVE" | "DECLINE", approval_id }` -> approves pending dual-approval request as independent approver/actor -> `{ reference_id, state: "APPROVED" | "DECLINED", expires_at, version }`.

### 2.3 Team Invitations & Scoped Grants (`S1` backend / `S3` UI)
- **`CR-12.team.list.v1`** (`TENANT`, `team.read`):
  - Result: `{ project_id, members: TeamMemberItem[], invitations: TeamInvitationItem[], available_capabilities: string[], next_cursor: null }`.
- **`CR-12.capability.invite.v1`** (`TENANT`, `capability.delegate` + `proof_id`):
  - Input: `{ recipient_selector, capability?, capabilities?: string[], role_label?, resource_id?, expires_in_secs? }`.
  - Server verifies every requested capability is a subset of delegator's live `AuthorityState` actions; never grants capability before recipient acceptance.
  - Result: `{ id, version: 1, state: "PENDING", recipient_subject_id, role_label, capabilities, expires_at }`.
- **`CR-12.capability.accept.v1`** (`TENANT`, `expected_version` matching invitation):
  - Input: `{ invitation_id }`. Server verifies `actor.subject_id == invitation.recipient_subject_id`; promotes `PENDING -> ACCEPTED` & creates `ACTIVE` `MemberRecord` + `AuthorityState` grant; bumps `capability_version`.
  - Result: `{ id, version: 1, state: "ACTIVE", invitation_version, capabilities, role_label }`.
- **`CR-12.capability.revoke.v1`** (`TENANT`, `capability.delegate` + `proof_id` + `expected_version`):
  - Input: `{ target_kind: "CAPABILITY" | "INVITATION", capability_grant_id?, member_subject_id?, invitation_id?, reason }`.
  - Revokes grant/invitation in `AuthorityState` + `ProjectTeamState`, bumps `capability_version`. Subsequent protected calls by revoked actor fail `403 FORBIDDEN`.
  - Result: `{ id, version, state: "REVOKED", target_kind }`.

### 2.4 Secret Custody (`S1` backend / `S4` UI)
- **`CR-01.custody.intake.v1`** (`TENANT`, `binding.manage` + `proof_id`):
  - Input: `{ resource_id, intent_id, control_evidence_id, expected_binding_version, token, purpose: "STAGE" | "ROTATE", binding_id, expected_credential_epoch }`.
  - Result (ZERO raw token): `{ intake_request_id, intake_version, custody_receipt_id, receipt_version, receipt_state: "STORED", state: "VERIFIED", bot_identity, credential_version, expires_at, receipt_usable: true, readiness: "READY" }`.
- **`CR-01.custody.status.v1`** (`TENANT`, `binding.custody.status.read` / `binding.read`):
  - Input: `{ custody_receipt_id? , original_request_id? }`.
  - Result: `{ receipts: CustodyReceiptStatusItem[], latest: CustodyReceiptStatusItem | null }`.

### 2.5 Resource Registration & Verification (`S1` backend / `S6` UI)
- **`CR-01.resource.register.v1`** (`TENANT`, `binding.manage` + `proof_id`):
  - Input: `{ community_id, name, resource_type?: "GROUP" | "CHANNEL", provider_chat_id? }`.
  - Result: `{ resource_id, version: 1, community_id, community_version, state: "STAGED", kind, resource_type, role }`.
- **`CR-01.resource.control.verify.v1`** (`TENANT`, `binding.manage` + `proof_id`):
  - Input: `{ resource_id, provider_chat_id, source? }`.
  - Result: `{ attempt_id, resource_id, state: "VERIFIED" | "REJECTED" | "UNKNOWN", reason_code, evidence_id, observed_at, can_invite_users, bot_rights, guard_capability, guard_assignment }`.
- **`CR-01.resource.read.v1`** (`TENANT`, `binding.read` or `project.read`):
  - Input: `{ resource_id? }` (omitted -> returns `items` list for tenant).
- **`CR-01.resource.update.v1`** (`TENANT`, `binding.manage` + `proof_id` + `expected_version`):
  - Input: `{ intent: "CONFIGURE", resource_id, name }` -> `{ id, version, state, intent: "CONFIGURE", name }`.

### 2.6 Bot Binding & Lifecycle (`S1` backend / `S5` + `S7` UI)
- **`CR-01.binding.list.v1`** (`TENANT`, `binding.read`): `{}` -> `{ items: BotBindingItem[], next_cursor: null }`.
- **`CR-01.binding.read.v1`** (`TENANT`, `binding.read`): `{ binding_id }` -> `{ binding_id, project_id, bot_id, primary_resource_id, custody_receipt_id, binding_state, binding_epoch, credential_epoch, version, rights, guard_capable, guard_assigned, checked_at, external_state }`.
- **`CR-01.binding.stage.v1`** (`TENANT`, `binding.manage` + `proof_id`): `{ resource_id, custody_receipt_id }` -> `{ binding_id, version: 1, state: "STAGED", bot_id, binding_epoch: 1, credential_epoch: 1, operation_id }`.
- **`CR-01.binding.activate.v1`** (`intent: "BINDING"`, `TENANT`, `binding.manage` + `proof_id` + `expected_version`): `{ binding_id, verification_id, intent: "BINDING" }` -> enforces verified `can_invite_users == true` + global single `ACTIVE` `bot_id` -> `{ binding_id, version, state: "ACTIVE", operation_id, intent: "BINDING" }`.
- **`CR-01.binding.rotate.v1`** (`TENANT`, `binding.manage` + `proof_id` + `expected_version`): `{ binding_id, custody_receipt_id }` -> verifies same `bot_id` & `ROTATE` custody receipt -> `{ binding_id, version, credential_epoch, state: "ACTIVE", operation_id }`.
- **`CR-01.binding.transfer.v1`** (`TENANT`, `binding.manage` on source AND target + `proof_id` + `approval_ids` + `expected_version`): `{ binding_id, target_tenant_id }` -> disables source binding (`epoch += 1`) and exclusively activates binding in target project (`epoch += 1`) -> `{ binding_id, target_binding_id, version, state: "ACTIVE", target_tenant_id, operation_id, source_version, local_state: "TRANSFERRED", external_state: "UNKNOWN" }`.
- **`CR-01.binding.disconnect.v1`** (`TENANT`, `binding.manage` + `proof_id` + `expected_version`): `{ binding_id }` -> `{ binding_id, version, state: "DISABLED", operation_id, external_state: "UNKNOWN" }`.

### 2.7 Scoped Diagnostics & Operations (`S1` backend / `S8` UI)
- **`CR-10.diagnostics.read.v1`** (`TENANT`, `diagnostics.read`): supports both DEV-25 `{}` and DEV-26 `{ operation_id }`.
- **`CR-10.operation.list.v1`** (`TENANT`, `diagnostics.read` or `operation.read`): `{ resource_id? }` -> `{ operation_ids, operations: OperationItem[], next_cursor: null }`.
- **`CR-10.operation.read.v1`** (`TENANT`, `diagnostics.read` or `operation.read`): `{ operation_id }` -> `{ operation_id, command_id, state, local_state, external_state, last_confirmed_observation, scoped_reason, correlation_id, reason_code, observed_at }`.

---

## 3. Shared Frontend Seams (`apps/mini-app/src/`)

- **New Routes (`router.ts`):** `/app/bootstrap`, `/app/setup`, `/app/team`, `/app/diagnostics` (keeping `/app/unavailable/:feature` for DEV-27/28!).
- **API Seam (`apps/mini-app/src/api/management.ts`):** typed wrapper functions for every contract above, exporting shared props contracts (`ManagementPanelContext`: `tenantId`, `communityId`, `locale`, `onAuthorityRefresh`, `onNavigate`).
- **Assurance Seam (`apps/mini-app/src/components/StepUpPanel.tsx`):** `<StepUpPanel scope={...} intentCommandId={...} intentTargetId={...} requireApproval={boolean} onReady={({ proofId, approvalId, intentId }) => ...} />` executing real `CR-14.assurance.browser.{start,complete}.v1` -> `CR-14.assurance.establish.v1` (+ optional `CR-14.assurance.approve.v1` via approver or explicit second-approver handoff).
- **Canonical Screen `data-testid` Hooks:**
  - `BootstrapIdentityView`: `bootstrap-view`, `bootstrap-establish-btn`, `bootstrap-token-reject-btn`, `bootstrap-project-name-input`, `bootstrap-create-project-btn`, `bootstrap-activate-owner-btn`
  - `ProjectsSetupPanel`: `projects-setup-panel`, `projects-list`, `project-item-{id}`, `project-create-input`, `project-create-btn`
  - `TeamView`: `team-view`, `team-members-list`, `team-invitations-list`, `team-invite-recipient`, `team-invite-role`, `team-invite-cap-{cap}`, `team-invite-submit-btn`, `team-accept-btn-{id}`, `team-revoke-btn-{id}`
  - `CustodyPanel`: `custody-panel`, `custody-token-input`, `custody-submit-btn`, `custody-status-list`, `custody-receipt-badge-{id}`
  - `BotBindingPanel`: `binding-panel`, `binding-list`, `binding-stage-btn`, `binding-activate-btn-{id}`, `binding-state-badge-{id}`
  - `ResourcesPanel`: `resources-panel`, `resource-name-input`, `resource-type-select`, `resource-chat-input`, `resource-register-btn`, `resource-verify-btn-{id}`, `resource-state-badge-{id}`
  - `BindingLifecyclePanel`: `lifecycle-panel`, `rotate-receipt-select`, `rotate-submit-btn`, `transfer-target-select`, `transfer-submit-btn`, `disconnect-open-btn`, `disconnect-confirm-btn`, `lifecycle-external-unknown-badge`
  - `DiagnosticsView`: `diagnostics-view`, `diagnostics-denied`, `diagnostics-operations-list`, `diagnostics-op-detail`, `diagnostics-correlation-id`
  - `AppShell` nav: `nav-setup`, `nav-team`, `nav-diagnostics`, `nav-back`, `lang-quick-toggle`, `project-selector`
