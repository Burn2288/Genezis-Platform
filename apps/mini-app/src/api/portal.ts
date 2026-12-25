/**
 * DEV-36 S3 Unified Portal API Client:
 * - Unified projection (`CR-19.portal.projection.v1`)
 * - Support Tickets, Availability, Appeals & Diagnostics (`CR-11.*`)
 * - OP Case, Independent Two-Person JIT & Redacted Diagnostics (`CR-14.op.*`, `CR-10.op.*`)
 * - Voluntary Profile Lifecycle (`CR-15.profile.*`)
 * - Global Handle Registry & Step-Up Reissue (`CR-16.handle.*`)
 * - Freemium Plans, Entitlements & Quotas (`CR-03.entitlements.read.v1`, `CR-19.plan.*`)
 * - Step-Up Proof Minting (`CR-14.assurance.browser.{start,complete}.v1` -> `establish.v1`)
 *
 * Strictly conforms to `#[serde(deny_unknown_fields)]` wire DTOs in
 * `crates/runtime/src/core_ops/portal/{mod,support,op_handoff,profile_handle,plans}.rs`.
 */
import {
  callContract,
  newIdempotencyKey,
  newRequestId,
} from "./client";
import {
  completeBrowserAssurance,
  establishAssurance,
  parseHandoffQueryParams,
  startBrowserAssurance,
} from "./management";
import type { ContractEnvelope, ScopeSelector } from "./types";

export type TicketKind = "GENERAL" | "APPEAL";
export type TicketMessageVisibility = "PUBLIC" | "INTERNAL";
export type AppealDecision = "UPHOLD" | "OVERTURN" | "REDUCE";
export type OpJitDecision = "APPROVE" | "DENY";
export type ProfileVisibility = "PRIVATE" | "COMMUNITY" | "PUBLIC";
export type HandleReissueDecision = "APPROVE" | "DENY";
export type PlanTier = "FREE" | "PRO" | "ENTERPRISE";
export type QuotaKind = "rules" | "resources" | "exports";

export type PortalStepUpCommandId =
  | "CR-16.handle.reissue.review.v1"
  | "CR-19.plan.change.v1";

export interface SupportHoursWire {
  community_id: string;
  timezone: string;
  schedule_label: string;
  available_now: boolean;
  response_sla_minutes: number;
  non_urgent_notice: string;
}

export interface SupportTicketMessageWire {
  message_id: string;
  author_subject_id: string;
  visibility: TicketMessageVisibility | string;
  body: string;
  created_at: string;
}

export interface LinkedDiagnosticRefWire {
  diagnostic_ref_id: string;
  operation_id: string;
  visibility: string;
}

export interface SupportTicketWire {
  ticket_id: string;
  tenant_id: string;
  community_id: string;
  author_subject_id: string;
  kind: TicketKind | string;
  state: string;
  subject_title: string;
  body: string;
  restriction_id: string | null;
  topic_resource_id: string | null;
  assignee_id: string | null;
  escalated_queue_id: string | null;
  resolution_note: string | null;
  appeal_decision: AppealDecision | string | null;
  appeal_reason_code: string | null;
  messages: SupportTicketMessageWire[];
  linked_diagnostics: LinkedDiagnosticRefWire[];
  version: number;
  created_at: string;
  updated_at: string;
}

export interface AppealRestrictionWire {
  restriction_id: string;
  tenant_id: string;
  community_id: string;
  resource_id: string;
  subject_id: string;
  kind: string;
  status: string;
  reason_code: string;
  appeal_ticket_id: string | null;
  version: number;
  created_at: string;
  updated_at: string;
}

export interface RedactedDiagnosticRefWire {
  diagnostic_ref_id: string;
  operation_id: string;
  resource_id: string;
  visibility: string;
}

export interface OpCaseWire {
  case_id: string;
  tenant_id: string;
  ticket_id: string;
  target_resource_id: string;
  requester_id: string;
  reason: string;
  duration_seconds: number;
  state: string;
  version: number;
  created_at: string;
  updated_at: string;
  closed_at: string | null;
}

export interface OpJitGrantWire {
  jit_id: string;
  case_id: string;
  tenant_id: string;
  requester_id: string;
  approver_id: string | null;
  actions: string[];
  duration_seconds: number;
  state: string;
  reason: string | null;
  version: number;
  created_at: string;
  approved_at: string | null;
  expires_at: string | null;
  revoked_at: string | null;
}

export interface OpDiagnosticsReadResult {
  operator_case_id: string;
  jit_grant_id: string;
  diagnostic_ref_id: string;
  operation_id: string;
  resource_id: string;
  visibility: string;
  tenant_redacted: boolean;
  secrets_stripped: boolean;
  reason_codes: string[];
  summary: string;
  created_at: string;
  evaluated_at: string;
}

export interface ProfileWire {
  profile_id: string;
  subject_id: string;
  tenant_id: string;
  notice_version: string;
  opt_in: boolean;
  display_name: string | null;
  bio: string | null;
  preferred_badge: string | null;
  visibility: ProfileVisibility | string;
  published_fields: string[];
  deleted: boolean;
  generation: number;
  version: number;
  created_at: string;
  updated_at: string;
  deleted_at: string | null;
}

export interface ProfileLookupResult {
  profile_id: string;
  visibility: ProfileVisibility | string;
  generation: number;
  version: number;
  published_fields: string[];
  fields: Record<string, string | null>;
  uid_active: boolean;
  state_version: number;
}

export interface HandleRecordWire {
  reservation_id: string;
  normalized_handle: string;
  owner_subject_id: string | null;
  state: string;
  generation: number;
  handle_link_token: string;
  last_reissue_reason: string | null;
  version: number;
  updated_at: string;
}

export interface HandleAvailabilityResult {
  normalized_handle: string;
  available: boolean;
  status_code: "AVAILABLE" | "CLAIMED" | "QUARANTINED" | string;
  lookups_used: number;
  lookups_limit: number;
}

export interface PlanLimitsWire {
  max_rules: number;
  max_resources: number;
  max_exports_per_day: number;
  retention_days: number;
  custom_spaces_enabled: boolean;
}

export interface EntitlementSnapshotWire {
  plan_id: string;
  tenant_id: string;
  plan_tier: PlanTier | string;
  rules_used: number;
  resources_used: number;
  exports_used: number;
  limits: PlanLimitsWire;
  downgrade_preserved_capabilities: string[];
  entitlement_grants_admin_rights: boolean;
  billing_payments_enabled: boolean;
  downgrade_preserved_data: boolean;
  last_change_reason: string | null;
  version: number;
  updated_at: string;
}

export interface QuotaCheckResult {
  plan_id: string;
  tenant_id: string;
  plan_tier: PlanTier | string;
  quota_kind: QuotaKind | string;
  allowed: boolean;
  consumed: boolean;
  used: number;
  limit: number;
  remaining: number;
  entitlement_grants_admin_rights: boolean;
  billing_payments_enabled: boolean;
  version: number;
  state_version?: number;
}

export interface PortalAuditWire {
  id: string;
  at: string;
  tenant_id: string;
  actor_id: string;
  command_id: string;
  target_id: string;
  outcome_state: string;
  is_op_lane: boolean;
  summary: string;
}

export interface PortalProjectionResult {
  support_default_timezone?: string;
  support_contacts?: unknown;
  tenant_id: string;
  community_id: string;
  subject_id: string;
  uid_active: boolean;
  op_eligible: boolean;
  state_version: number;
  deleted_watermark: number;
  cache_ack_generation: number;
  non_claim_notice: string;
  hours: SupportHoursWire;
  tickets: SupportTicketWire[];
  appealable_restrictions: AppealRestrictionWire[];
  diagnostic_refs: RedactedDiagnosticRefWire[];
  redacted_diagnostics: RedactedDiagnosticRefWire[];
  op_cases: OpCaseWire[];
  jit_grants: OpJitGrantWire[];
  own_profile: ProfileWire | null;
  handle_records: HandleRecordWire[];
  entitlements: EntitlementSnapshotWire;
  permitted_actions: string[];
  audit_log: PortalAuditWire[];
}

function buildTenantScope(
  tenantId: string,
  resourceId?: string,
): Record<string, string> {
  const scope: Record<string, string> = {
    kind: "TENANT",
    tenant_id: tenantId,
  };
  if (resourceId && resourceId.trim().length > 0) {
    scope.resource_id = resourceId.trim();
  }
  return scope;
}

function normalizePositiveVersion(version: number): number {
  if (!Number.isFinite(version) || version < 1) {
    return 1;
  }
  return Math.floor(version);
}

function attachStepUpProof(
  body: Record<string, unknown>,
  stepUpProofId: string,
): void {
  const trimmed = stepUpProofId.trim();
  if (trimmed.length > 0) {
    body.security_references = {
      proof_id: trimmed,
    };
  }
}

// ============================================================================
// 1. Unified Portal Projection (`CR-19.portal.projection.v1`)
// ============================================================================

export async function fetchPortalProjection(
  tenantId: string,
  params?: {
    readonly communityId?: string;
    readonly targetSubjectId?: string;
    readonly handleQuery?: string;
    readonly nowSecs?: number;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<PortalProjectionResult>> {
  const input: Record<string, unknown> = {};
  if (params?.communityId && params.communityId.trim().length > 0) {
    input.community_id = params.communityId.trim();
  }
  if (params?.targetSubjectId && params.targetSubjectId.trim().length > 0) {
    input.target_subject_id = params.targetSubjectId.trim();
  }
  if (params?.handleQuery && params.handleQuery.trim().length > 0) {
    input.handle_query = params.handleQuery.trim();
  }
  if (typeof params?.nowSecs === "number" && Number.isFinite(params.nowSecs)) {
    input.now_secs = Math.floor(params.nowSecs);
  }

  return callContract<PortalProjectionResult>(
    "CR-19.portal.projection.v1",
    {
      request_id: newRequestId("req-portal-proj"),
      scope: buildTenantScope(tenantId),
      input,
    },
    { mutation: false, signal: params?.signal },
  );
}

// ============================================================================
// 2. Support Tickets, Availability, Appeals & Diagnostics (`CR-11.*`)
// ============================================================================

export async function getSupportAvailability(
  tenantId: string,
  communityId: string,
  signal?: AbortSignal,
): Promise<ContractEnvelope<SupportHoursWire>> {
  return callContract<SupportHoursWire>(
    "CR-11.ticket.get_availability.v1",
    {
      request_id: newRequestId("req-sup-avail"),
      scope: buildTenantScope(tenantId),
      input: { community_id: communityId.trim() },
    },
    { mutation: false, signal },
  );
}

export async function createSupportTicket(
  tenantId: string,
  params: {
    readonly communityId: string;
    readonly kind: TicketKind;
    readonly subjectTitle: string;
    readonly body: string;
    readonly restrictionId?: string | null;
    readonly topicResourceId?: string | null;
    readonly expectedVersion: number;
    readonly idempotencyKey?: string;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<{ ticket: SupportTicketWire; state_version: number }>> {
  const input: Record<string, unknown> = {
    community_id: params.communityId.trim(),
    kind: params.kind,
    subject_title: params.subjectTitle.trim(),
    body: params.body.trim(),
  };
  if (params.restrictionId && params.restrictionId.trim().length > 0) {
    input.restriction_id = params.restrictionId.trim();
  }
  if (params.topicResourceId && params.topicResourceId.trim().length > 0) {
    input.topic_resource_id = params.topicResourceId.trim();
  }

  return callContract<{ ticket: SupportTicketWire; state_version: number }>(
    "CR-11.ticket.create.v1",
    {
      request_id: newRequestId("req-tkt-create"),
      scope: buildTenantScope(tenantId),
      input,
      idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-tkt-create"),
      expected_version: normalizePositiveVersion(params.expectedVersion),
    },
    { mutation: true, signal: params.signal },
  );
}

export async function listSupportTickets(
  tenantId: string,
  params: {
    readonly view: "MY" | "QUEUE";
    readonly communityId: string;
    readonly stateFilter?: string;
    readonly kind?: TicketKind;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<{ tickets: SupportTicketWire[] }>> {
  const input: Record<string, unknown> = {
    view: params.view,
    community_id: params.communityId.trim(),
  };
  if (params.stateFilter && params.stateFilter.trim().length > 0) {
    input.state_filter = params.stateFilter.trim();
  }
  if (params.kind) {
    input.kind = params.kind;
  }
  return callContract<{ tickets: SupportTicketWire[] }>(
    "CR-11.ticket.list.v1",
    {
      request_id: newRequestId("req-tkt-list"),
      scope: buildTenantScope(tenantId),
      input,
    },
    { mutation: false, signal: params.signal },
  );
}

export async function readSupportTicket(
  tenantId: string,
  ticketId: string,
  signal?: AbortSignal,
): Promise<ContractEnvelope<{ ticket: SupportTicketWire }>> {
  return callContract<{ ticket: SupportTicketWire }>(
    "CR-11.ticket.read.v1",
    {
      request_id: newRequestId("req-tkt-read"),
      scope: buildTenantScope(tenantId),
      input: { ticket_id: ticketId.trim() },
    },
    { mutation: false, signal },
  );
}

export async function assignSupportTicket(
  tenantId: string,
  params: {
    readonly ticketId: string;
    readonly assigneeId: string;
    readonly reasonCode: string;
    readonly expectedVersion: number;
    readonly idempotencyKey?: string;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<{ ticket: SupportTicketWire; state_version: number }>> {
  return callContract<{ ticket: SupportTicketWire; state_version: number }>(
    "CR-11.ticket.assign.v1",
    {
      request_id: newRequestId("req-tkt-assign"),
      scope: buildTenantScope(tenantId),
      input: {
        ticket_id: params.ticketId.trim(),
        assignee_id: params.assigneeId.trim(),
        reason_code: params.reasonCode.trim(),
      },
      idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-tkt-assign"),
      expected_version: normalizePositiveVersion(params.expectedVersion),
    },
    { mutation: true, signal: params.signal },
  );
}

export async function replySupportTicket(
  tenantId: string,
  params: {
    readonly ticketId: string;
    readonly body: string;
    readonly visibility: TicketMessageVisibility;
    readonly expectedVersion: number;
    readonly idempotencyKey?: string;
    readonly signal?: AbortSignal;
  },
): Promise<
  ContractEnvelope<{
    ticket: SupportTicketWire;
    message_id: string;
    state_version: number;
  }>
> {
  return callContract<{
    ticket: SupportTicketWire;
    message_id: string;
    state_version: number;
  }>(
    "CR-11.ticket.reply.v1",
    {
      request_id: newRequestId("req-tkt-reply"),
      scope: buildTenantScope(tenantId),
      input: {
        ticket_id: params.ticketId.trim(),
        body: params.body.trim(),
        visibility: params.visibility,
      },
      idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-tkt-reply"),
      expected_version: normalizePositiveVersion(params.expectedVersion),
    },
    { mutation: true, signal: params.signal },
  );
}

export async function escalateSupportTicket(
  tenantId: string,
  params: {
    readonly ticketId: string;
    readonly targetQueueId: string;
    readonly reasonCode: string;
    readonly expectedVersion: number;
    readonly idempotencyKey?: string;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<{ ticket: SupportTicketWire; state_version: number }>> {
  return callContract<{ ticket: SupportTicketWire; state_version: number }>(
    "CR-11.ticket.escalate.v1",
    {
      request_id: newRequestId("req-tkt-esc"),
      scope: buildTenantScope(tenantId),
      input: {
        ticket_id: params.ticketId.trim(),
        target_queue_id: params.targetQueueId.trim(),
        reason_code: params.reasonCode.trim(),
      },
      idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-tkt-esc"),
      expected_version: normalizePositiveVersion(params.expectedVersion),
    },
    { mutation: true, signal: params.signal },
  );
}

export async function closeSupportTicket(
  tenantId: string,
  params: {
    readonly ticketId: string;
    readonly resolutionNote: string;
    readonly expectedVersion: number;
    readonly idempotencyKey?: string;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<{ ticket: SupportTicketWire; state_version: number }>> {
  return callContract<{ ticket: SupportTicketWire; state_version: number }>(
    "CR-11.ticket.close.v1",
    {
      request_id: newRequestId("req-tkt-close"),
      scope: buildTenantScope(tenantId),
      input: {
        ticket_id: params.ticketId.trim(),
        resolution_note: params.resolutionNote.trim(),
      },
      idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-tkt-close"),
      expected_version: normalizePositiveVersion(params.expectedVersion),
    },
    { mutation: true, signal: params.signal },
  );
}

export async function reopenSupportTicket(
  tenantId: string,
  params: {
    readonly ticketId: string;
    readonly body: string;
    readonly expectedVersion: number;
    readonly idempotencyKey?: string;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<{ ticket: SupportTicketWire; state_version: number }>> {
  return callContract<{ ticket: SupportTicketWire; state_version: number }>(
    "CR-11.ticket.reopen.v1",
    {
      request_id: newRequestId("req-tkt-reopen"),
      scope: buildTenantScope(tenantId),
      input: {
        ticket_id: params.ticketId.trim(),
        body: params.body.trim(),
      },
      idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-tkt-reopen"),
      expected_version: normalizePositiveVersion(params.expectedVersion),
    },
    { mutation: true, signal: params.signal },
  );
}

export async function reviewSupportAppeal(
  tenantId: string,
  params: {
    readonly ticketId: string;
    readonly decision: AppealDecision;
    readonly reasonCode: string;
    readonly expectedVersion: number;
    readonly idempotencyKey?: string;
    readonly signal?: AbortSignal;
  },
): Promise<
  ContractEnvelope<{
    ticket: SupportTicketWire;
    restriction: AppealRestrictionWire;
    state_version: number;
  }>
> {
  return callContract<{
    ticket: SupportTicketWire;
    restriction: AppealRestrictionWire;
    state_version: number;
  }>(
    "CR-11.appeal.review.v1",
    {
      request_id: newRequestId("req-tkt-appeal"),
      scope: buildTenantScope(tenantId),
      input: {
        ticket_id: params.ticketId.trim(),
        decision: params.decision,
        reason_code: params.reasonCode.trim(),
      },
      idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-tkt-appeal"),
      expected_version: normalizePositiveVersion(params.expectedVersion),
    },
    { mutation: true, signal: params.signal },
  );
}

export async function linkTicketDiagnostic(
  tenantId: string,
  params: {
    readonly ticketId: string;
    readonly operationId: string;
    readonly expectedVersion: number;
    readonly idempotencyKey?: string;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<{ ticket: SupportTicketWire; state_version: number }>> {
  return callContract<{ ticket: SupportTicketWire; state_version: number }>(
    "CR-11.ticket.link_diagnostic.v1",
    {
      request_id: newRequestId("req-tkt-diag"),
      scope: buildTenantScope(tenantId),
      input: {
        ticket_id: params.ticketId.trim(),
        operation_id: params.operationId.trim(),
      },
      idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-tkt-diag"),
      expected_version: normalizePositiveVersion(params.expectedVersion),
    },
    { mutation: true, signal: params.signal },
  );
}

// ============================================================================
// 3. OP Case, Independent Two-Person JIT & Redacted Diagnostics
// ============================================================================

export async function openOpCase(
  tenantId: string,
  params: {
    readonly ticketId: string;
    readonly reason: string;
    readonly targetResourceId: string;
    readonly durationSeconds: number;
    readonly expectedVersion: number;
    readonly idempotencyKey?: string;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<{ op_case: OpCaseWire; state_version: number }>> {
  return callContract<{ op_case: OpCaseWire; state_version: number }>(
    "CR-14.op.case.open.v1",
    {
      request_id: newRequestId("req-op-open"),
      scope: buildTenantScope(tenantId),
      input: {
        ticket_id: params.ticketId.trim(),
        reason: params.reason.trim(),
        target_resource_id: params.targetResourceId.trim(),
        duration_seconds: Math.floor(params.durationSeconds),
      },
      idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-op-open"),
      expected_version: normalizePositiveVersion(params.expectedVersion),
    },
    { mutation: true, signal: params.signal },
  );
}

export async function requestOpJit(
  tenantId: string,
  params: {
    readonly caseId: string;
    readonly expectedCaseVersion: number;
    readonly actions: readonly string[];
    readonly durationSeconds: number;
    readonly idempotencyKey?: string;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<{ jit_grant: OpJitGrantWire; state_version: number }>> {
  const ver = normalizePositiveVersion(params.expectedCaseVersion);
  return callContract<{ jit_grant: OpJitGrantWire; state_version: number }>(
    "CR-14.op.jit.request.v1",
    {
      request_id: newRequestId("req-op-jitreq"),
      scope: buildTenantScope(tenantId),
      input: {
        case_id: params.caseId.trim(),
        expected_case_version: ver,
        actions: [...params.actions],
        duration_seconds: Math.floor(params.durationSeconds),
      },
      idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-op-jitreq"),
      expected_version: ver,
    },
    { mutation: true, signal: params.signal },
  );
}

export async function decideOpJit(
  tenantId: string,
  params: {
    readonly jitId: string;
    readonly expectedVersion: number;
    readonly decision: OpJitDecision;
    readonly reason?: string;
    readonly idempotencyKey?: string;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<{ jit_grant: OpJitGrantWire; state_version: number }>> {
  const ver = normalizePositiveVersion(params.expectedVersion);
  const input: Record<string, unknown> = {
    jit_id: params.jitId.trim(),
    expected_version: ver,
    decision: params.decision,
  };
  if (params.reason && params.reason.trim().length > 0) {
    input.reason = params.reason.trim();
  }
  return callContract<{ jit_grant: OpJitGrantWire; state_version: number }>(
    "CR-14.op.jit.decide.v1",
    {
      request_id: newRequestId("req-op-jitdec"),
      scope: buildTenantScope(tenantId),
      input,
      idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-op-jitdec"),
      expected_version: ver,
    },
    { mutation: true, signal: params.signal },
  );
}

export async function revokeOpJit(
  tenantId: string,
  params: {
    readonly jitId: string;
    readonly expectedVersion: number;
    readonly closeCase: boolean;
    readonly reason: string;
    readonly idempotencyKey?: string;
    readonly signal?: AbortSignal;
  },
): Promise<
  ContractEnvelope<{
    jit_grant: OpJitGrantWire;
    op_case?: OpCaseWire | null;
    state_version: number;
  }>
> {
  const ver = normalizePositiveVersion(params.expectedVersion);
  return callContract<{
    jit_grant: OpJitGrantWire;
    op_case?: OpCaseWire | null;
    state_version: number;
  }>(
    "CR-14.op.jit.revoke.v1",
    {
      request_id: newRequestId("req-op-jitrev"),
      scope: buildTenantScope(tenantId),
      input: {
        jit_id: params.jitId.trim(),
        expected_version: ver,
        close_case: params.closeCase,
        reason: params.reason.trim(),
      },
      idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-op-jitrev"),
      expected_version: ver,
    },
    { mutation: true, signal: params.signal },
  );
}

export async function readOpCaseDiagnostics(
  tenantId: string,
  params: {
    readonly operatorCaseId: string;
    readonly jitGrantId: string;
    readonly operationId: string;
    readonly nowSecs?: number;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<OpDiagnosticsReadResult>> {
  const input: Record<string, unknown> = {
    operator_case_id: params.operatorCaseId.trim(),
    jit_grant_id: params.jitGrantId.trim(),
    operation_id: params.operationId.trim(),
  };
  if (typeof params.nowSecs === "number" && Number.isFinite(params.nowSecs)) {
    input.now_secs = Math.floor(params.nowSecs);
  }
  return callContract<OpDiagnosticsReadResult>(
    "CR-10.op.case.diagnostics.read.v1",
    {
      request_id: newRequestId("req-op-diag"),
      scope: buildTenantScope(tenantId),
      input,
    },
    { mutation: false, signal: params.signal },
  );
}

// ============================================================================
// 4. Voluntary Profile & Global Handle Registry (`CR-15.*`, `CR-16.*`)
// ============================================================================

export async function createProfile(
  tenantId: string,
  params: {
    readonly noticeVersion?: string;
    readonly optIn?: boolean;
    readonly displayName?: string;
    readonly bio?: string;
    readonly preferredBadge?: string;
    readonly expectedVersion: number;
    readonly idempotencyKey?: string;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<{ profile: ProfileWire; uid_active: boolean; state_version: number }>> {
  const input: Record<string, unknown> = {
    notice_version: params.noticeVersion ?? "2026-12-08",
    opt_in: params.optIn ?? true,
  };
  if (params.displayName !== undefined) {
    input.display_name = params.displayName.trim();
  }
  if (params.bio !== undefined) {
    input.bio = params.bio.trim();
  }
  if (params.preferredBadge !== undefined) {
    input.preferred_badge = params.preferredBadge.trim();
  }
  return callContract<{ profile: ProfileWire; uid_active: boolean; state_version: number }>(
    "CR-15.profile.create.v1",
    {
      request_id: newRequestId("req-prof-create"),
      scope: buildTenantScope(tenantId),
      input,
      idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-prof-create"),
      expected_version: normalizePositiveVersion(params.expectedVersion),
    },
    { mutation: true, signal: params.signal },
  );
}

export async function readOwnProfile(
  tenantId: string,
  signal?: AbortSignal,
): Promise<
  ContractEnvelope<{
    own_profile: ProfileWire | null;
    uid_active: boolean;
    deleted_watermark: number;
    cache_ack_generation: number;
  }>
> {
  return callContract<{
    own_profile: ProfileWire | null;
    uid_active: boolean;
    deleted_watermark: number;
    cache_ack_generation: number;
  }>(
    "CR-15.profile.read.v1",
    {
      request_id: newRequestId("req-prof-read"),
      scope: buildTenantScope(tenantId),
      input: {},
    },
    { mutation: false, signal },
  );
}

export async function updateProfile(
  tenantId: string,
  params: {
    readonly displayName?: string;
    readonly bio?: string;
    readonly preferredBadge?: string;
    readonly expectedVersion: number;
    readonly idempotencyKey?: string;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<{ profile: ProfileWire; uid_active: boolean; state_version: number }>> {
  const input: Record<string, unknown> = {};
  if (params.displayName !== undefined) {
    input.display_name = params.displayName.trim();
  }
  if (params.bio !== undefined) {
    input.bio = params.bio.trim();
  }
  if (params.preferredBadge !== undefined) {
    input.preferred_badge = params.preferredBadge.trim();
  }
  return callContract<{ profile: ProfileWire; uid_active: boolean; state_version: number }>(
    "CR-15.profile.update.v1",
    {
      request_id: newRequestId("req-prof-upd"),
      scope: buildTenantScope(tenantId),
      input,
      idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-prof-upd"),
      expected_version: normalizePositiveVersion(params.expectedVersion),
    },
    { mutation: true, signal: params.signal },
  );
}

export async function publishProfile(
  tenantId: string,
  params: {
    readonly publishedFields: readonly string[];
    readonly visibility: "COMMUNITY" | "PUBLIC";
    readonly expectedVersion: number;
    readonly idempotencyKey?: string;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<{ profile: ProfileWire; uid_active: boolean; state_version: number }>> {
  return callContract<{ profile: ProfileWire; uid_active: boolean; state_version: number }>(
    "CR-15.profile.publish.v1",
    {
      request_id: newRequestId("req-prof-pub"),
      scope: buildTenantScope(tenantId),
      input: {
        published_fields: [...params.publishedFields],
        visibility: params.visibility,
      },
      idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-prof-pub"),
      expected_version: normalizePositiveVersion(params.expectedVersion),
    },
    { mutation: true, signal: params.signal },
  );
}

export async function lookupProfile(
  tenantId: string,
  params: {
    readonly profileId: string;
    readonly callerAudience?: "COMMUNITY" | "PUBLIC";
    readonly expectedGeneration?: number;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<ProfileLookupResult>> {
  const input: Record<string, unknown> = {
    profile_id: params.profileId.trim(),
  };
  if (params.callerAudience) {
    input.caller_audience = params.callerAudience;
  }
  if (
    typeof params.expectedGeneration === "number" &&
    Number.isFinite(params.expectedGeneration) &&
    params.expectedGeneration >= 1
  ) {
    input.expected_generation = Math.floor(params.expectedGeneration);
  }
  return callContract<ProfileLookupResult>(
    "CR-15.profile.lookup.v1",
    {
      request_id: newRequestId("req-prof-lkp"),
      scope: buildTenantScope(tenantId),
      input,
    },
    { mutation: false, signal: params.signal },
  );
}

export async function withdrawProfile(
  tenantId: string,
  params: {
    readonly expectedVersion: number;
    readonly reasonCode?: string;
    readonly idempotencyKey?: string;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<{ profile: ProfileWire; uid_active: boolean; state_version: number }>> {
  const input: Record<string, unknown> = {};
  if (params.reasonCode && params.reasonCode.trim().length > 0) {
    input.reason_code = params.reasonCode.trim();
  }
  return callContract<{ profile: ProfileWire; uid_active: boolean; state_version: number }>(
    "CR-15.profile.unpublish.v1",
    {
      request_id: newRequestId("req-prof-unpub"),
      scope: buildTenantScope(tenantId),
      input,
      idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-prof-unpub"),
      expected_version: normalizePositiveVersion(params.expectedVersion),
    },
    { mutation: true, signal: params.signal },
  );
}

export async function deleteProfile(
  tenantId: string,
  params: {
    readonly reasonCode: string;
    readonly confirmationRef?: string;
    readonly expectedVersion: number;
    readonly idempotencyKey?: string;
    readonly signal?: AbortSignal;
  },
): Promise<
  ContractEnvelope<{
    deleted: boolean;
    uid_active: boolean;
    deleted_watermark: number;
    cache_ack_generation: number;
    state_version: number;
  }>
> {
  return callContract<{
    deleted: boolean;
    uid_active: boolean;
    deleted_watermark: number;
    cache_ack_generation: number;
    state_version: number;
  }>(
    "CR-15.profile.delete.v1",
    {
      request_id: newRequestId("req-prof-del"),
      scope: buildTenantScope(tenantId),
      input: {
        reason_code: params.reasonCode.trim() || "USER_REQUESTED_DELETE",
        confirmation_ref: params.confirmationRef ?? newRequestId("confirm-prof-del"),
      },
      idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-prof-del"),
      expected_version: normalizePositiveVersion(params.expectedVersion),
    },
    { mutation: true, signal: params.signal },
  );
}

export async function checkHandleAvailability(
  tenantId: string,
  handle: string,
  signal?: AbortSignal,
): Promise<ContractEnvelope<HandleAvailabilityResult>> {
  return callContract<HandleAvailabilityResult>(
    "CR-16.handle.availability.v1",
    {
      request_id: newRequestId("req-hdl-avail"),
      scope: buildTenantScope(tenantId),
      input: { handle: handle.trim() },
    },
    { mutation: false, signal },
  );
}

export async function claimHandle(
  tenantId: string,
  params: {
    readonly handle: string;
    readonly expectedVersion: number;
    readonly idempotencyKey?: string;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<{ handle: HandleRecordWire; state_version: number }>> {
  return callContract<{ handle: HandleRecordWire; state_version: number }>(
    "CR-16.handle.claim.v1",
    {
      request_id: newRequestId("req-hdl-claim"),
      scope: buildTenantScope(tenantId),
      input: { handle: params.handle.trim() },
      idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-hdl-claim"),
      expected_version: normalizePositiveVersion(params.expectedVersion),
    },
    { mutation: true, signal: params.signal },
  );
}

export async function releaseHandle(
  tenantId: string,
  params: {
    readonly handle: string;
    readonly generation: number;
    readonly expectedVersion: number;
    readonly idempotencyKey?: string;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<{ handle: HandleRecordWire; state_version: number }>> {
  return callContract<{ handle: HandleRecordWire; state_version: number }>(
    "CR-16.handle.release.v1",
    {
      request_id: newRequestId("req-hdl-rel"),
      scope: buildTenantScope(tenantId),
      input: {
        handle: params.handle.trim(),
        generation: normalizePositiveVersion(params.generation),
      },
      idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-hdl-rel"),
      expected_version: normalizePositiveVersion(params.expectedVersion),
    },
    { mutation: true, signal: params.signal },
  );
}

export async function reviewHandleReissue(
  tenantId: string,
  params: {
    readonly reservationId: string;
    readonly generation: number;
    readonly decision: HandleReissueDecision;
    readonly reasonCode: string;
    readonly reclaimToSubjectId?: string | null;
    readonly expectedVersion: number;
    readonly stepUpProofId: string;
    readonly idempotencyKey?: string;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<{ handle: HandleRecordWire; state_version: number }>> {
  const input: Record<string, unknown> = {
    reservation_id: params.reservationId.trim(),
    generation: normalizePositiveVersion(params.generation),
    decision: params.decision,
    reason_code: params.reasonCode.trim(),
  };
  if (params.reclaimToSubjectId && params.reclaimToSubjectId.trim().length > 0) {
    input.reclaim_to_subject_id = params.reclaimToSubjectId.trim();
  }
  const body: Record<string, unknown> = {
    request_id: newRequestId("req-hdl-reissue"),
    scope: buildTenantScope(tenantId),
    input,
    idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-hdl-reissue"),
    expected_version: normalizePositiveVersion(params.expectedVersion),
  };
  attachStepUpProof(body, params.stepUpProofId);

  return callContract<{ handle: HandleRecordWire; state_version: number }>(
    "CR-16.handle.reissue.review.v1",
    body,
    { mutation: true, signal: params.signal },
  );
}

// ============================================================================
// 5. Freemium Plans, Entitlements & Quotas (`CR-03.entitlements.read.v1`, `CR-19.plan.*`)
// ============================================================================

export async function readPlanEntitlements(
  tenantId: string,
  signal?: AbortSignal,
): Promise<ContractEnvelope<EntitlementSnapshotWire>> {
  return callContract<EntitlementSnapshotWire>(
    "CR-03.entitlements.read.v1",
    {
      request_id: newRequestId("req-plan-read"),
      scope: buildTenantScope(tenantId),
      input: {},
    },
    { mutation: false, signal },
  );
}

export async function checkPlanQuota(
  tenantId: string,
  params: {
    readonly quotaKind: QuotaKind;
    readonly delta: number;
    readonly consume: boolean;
    readonly expectedVersion: number;
    readonly idempotencyKey?: string;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<QuotaCheckResult>> {
  const body: Record<string, unknown> = {
    request_id: newRequestId("req-plan-quota"),
    scope: buildTenantScope(tenantId),
    input: {
      quota_kind: params.quotaKind,
      delta: Math.max(1, Math.floor(params.delta)),
      consume: params.consume,
    },
  };
  if (params.consume) {
    body.idempotency_key = params.idempotencyKey ?? newIdempotencyKey("idem-plan-quota");
    body.expected_version = normalizePositiveVersion(params.expectedVersion);
  }
  return callContract<QuotaCheckResult>(
    "CR-19.plan.quota.check.v1",
    body,
    { mutation: true, signal: params.signal },
  );
}

export async function changeTenantPlan(
  tenantId: string,
  params: {
    readonly targetPlan: PlanTier;
    readonly reasonCode: string;
    readonly expectedVersion: number;
    readonly stepUpProofId: string;
    readonly idempotencyKey?: string;
    readonly signal?: AbortSignal;
  },
): Promise<
  ContractEnvelope<{
    entitlements: EntitlementSnapshotWire;
    previous_tier: PlanTier | string;
    plan_tier: PlanTier | string;
    version: number;
    state_version: number;
  }>
> {
  const body: Record<string, unknown> = {
    request_id: newRequestId("req-plan-change"),
    scope: buildTenantScope(tenantId),
    input: {
      target_plan: params.targetPlan,
      reason_code: params.reasonCode.trim() || "PLAN_CHANGE_REQUESTED",
    },
    idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-plan-change"),
    expected_version: normalizePositiveVersion(params.expectedVersion),
  };
  attachStepUpProof(body, params.stepUpProofId);

  return callContract<{
    entitlements: EntitlementSnapshotWire;
    previous_tier: PlanTier | string;
    plan_tier: PlanTier | string;
    version: number;
    state_version: number;
  }>(
    "CR-19.plan.change.v1",
    body,
    { mutation: true, signal: params.signal },
  );
}

// ============================================================================
// 6. Step-Up Proof Minting (`CR-14.assurance.browser.*` -> `establish.v1`)
// ============================================================================

export async function mintPortalStepUpProof(
  tenantId: string,
  intentCommandId: PortalStepUpCommandId,
  intentTargetId?: string,
): Promise<string> {
  const scope: ScopeSelector = {
    kind: "TENANT",
    tenant_id: tenantId,
  };
  const intentId = newRequestId("intent-portal");
  const challengeId = newRequestId("chg-portal");

  const startRes = await startBrowserAssurance(
    scope,
    intentId,
    challengeId,
    intentCommandId,
    intentTargetId,
  );
  const handoff = parseHandoffQueryParams(startRes.result.authorization_url);
  if (!handoff) {
    throw {
      code: "INVALID_REQUEST",
      retryable: false,
    };
  }

  const completeRes = await completeBrowserAssurance(
    scope,
    handoff,
    normalizePositiveVersion(startRes.result.version),
  );
  const establishRes = await establishAssurance({
    scope,
    challenge_id: completeRes.result.challenge_id || challengeId,
    factor_receipt_id: completeRes.result.factor_receipt_id,
    intent_command_id: intentCommandId,
    intent_target_id: intentTargetId,
  });

  return establishRes.result.reference_id;
}
