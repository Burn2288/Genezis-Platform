/**
 * DEV-30 S3 Decision Queue & Access Request API Client (`POST /v2/contracts/{childID}`).
 *
 * Strictly conforms to Frozen D2 `deny_unknown_fields` schemas and DEV-30 Wave 1/2
 * backend handlers in `crates/runtime/src/core_ops/access_queue/*.rs` and
 * `crates/runtime/src/core_ops/entry/operations.rs`.
 */
import {
  callContract,
  newIdempotencyKey,
  newRequestId,
} from "./client";
import type { ContractEnvelope } from "./types";

export type AccessRequestKind = "JOIN" | "ADDITIONAL";

export type AccessRequestState =
  | "PENDING"
  | "APPROVED"
  | "DECLINED"
  | "EXPIRED"
  | "CANCELLED";

export type AccessDecision = "APPROVE" | "DECLINE";

export type AccessProjectionView = "QUEUE" | "DETAIL" | "SELF";

export type AccessQueueStateFilter =
  | "ALL"
  | "PENDING"
  | "PROCESSED"
  | "APPROVED"
  | "DECLINED"
  | "CANCELLED"
  | "EXPIRED";

export type DecisionActionKind =
  | "AUTO_ENQUEUE"
  | "MANUAL_REQUEST"
  | "INITIAL_DECIDE"
  | "OWNER_OVERRIDE"
  | "CANCEL";

export type LinkedOperationState =
  | "QUEUED"
  | "RUNNING"
  | "CONFIRMED"
  | "FAILED"
  | "UNKNOWN"
  | "EXPIRED"
  | "CANCELLED"
  | "SUPERSEDED";

export type TelegramObservationState = "PRESENT" | "ABSENT" | "UNKNOWN";

export type AccessNextStepCode =
  | "AWAITING_REVIEWER_DECISION"
  | "TELEGRAM_MEMBERSHIP_OBSERVED"
  | "APPROVED_AWAITING_STRICT_GUARD_JOIN_SYNC"
  | "APPROVED_AWAITING_FLEXIBLE_ENTRY_SYNC"
  | "APPROVED_AWAITING_TELEGRAM_ENTRY_SYNC"
  | "DECLINED_REVIEW_REASON_OR_REAPPLY"
  | "CANCELLED_BY_APPLICANT_SUBMIT_NEW_REQUEST"
  | "EXPIRED_SUBMIT_NEW_ONBOARDING_REQUEST";

export interface LinkedOperationSummary {
  readonly operation_id: string;
  readonly state: LinkedOperationState;
  readonly reason_code: string | null;
  readonly observed_at: string;
}

export interface DecisionHistoryEntry {
  readonly seq: number;
  readonly version_after: number;
  readonly action: DecisionActionKind;
  readonly from_state: AccessRequestState | null;
  readonly to_state: AccessRequestState;
  readonly actor_subject_id: string;
  readonly actor_role_label: string;
  readonly reason: string;
  readonly operation_id: string | null;
  readonly created_at: string;
  readonly created_at_secs: number;
}

export interface AccessRequestProjectionItem {
  readonly request_id: string;
  readonly version: number;
  readonly tenant_id: string;
  readonly community_id: string;
  readonly resource_id: string;
  readonly subject_id: string;
  readonly applicant_label: string;
  readonly kind: AccessRequestKind;
  readonly state: AccessRequestState;
  readonly decision_reason: string | null;
  readonly overridden: boolean;
  readonly submission_id: string | null;
  readonly onboarding_state: string | null;
  readonly entry_mode: string | null;
  readonly episode_id: string | null;
  readonly guard_query_id: string | null;
  readonly source_summary: string | null;
  readonly decided_by: string | null;
  readonly decided_at: string | null;
  readonly created_at: string;
  readonly updated_at: string;
  readonly allowed_actions: readonly string[];
  readonly operation: LinkedOperationSummary | null;
  readonly telegram_observation: TelegramObservationState;
  readonly next_step: AccessNextStepCode | string;
  readonly history: readonly DecisionHistoryEntry[];
}

export interface AccessQueueCounts {
  readonly total: number;
  readonly pending: number;
  readonly approved: number;
  readonly declined: number;
  readonly cancelled: number;
  readonly expired: number;
  readonly processed: number;
}

export interface AccessProjectionMetadata {
  readonly TELEGRAM_LIVE_GUI_NOT_RUN: boolean;
  readonly external_effects_enabled: boolean;
  readonly observed_at: string;
}

export interface AccessProjectionResult {
  readonly view: AccessProjectionView;
  readonly tenant_id: string;
  readonly resource_id: string | null;
  readonly state_filter: AccessQueueStateFilter;
  readonly items: readonly AccessRequestProjectionItem[];
  readonly counts: AccessQueueCounts;
  readonly selected: AccessRequestProjectionItem | null;
  readonly permitted_actions: readonly string[];
  readonly metadata: AccessProjectionMetadata;
}

export interface AccessListItem {
  readonly request_id: string;
  readonly resource_id: string;
  readonly version: number;
  readonly state: AccessRequestState;
  readonly allowed_actions: readonly string[];
}

export interface AccessListResult {
  readonly items: readonly AccessListItem[];
  readonly next_cursor: string | null;
}

export interface AccessRequestCreateResult {
  readonly id: string;
  readonly version: number;
  readonly state: AccessRequestState;
}

export interface AccessRequestCancelResult {
  readonly id: string;
  readonly version: number;
  readonly state: AccessRequestState;
}

export interface AccessDecisionMutationResult {
  readonly request_id: string;
  readonly version: number;
  readonly decision: AccessDecision;
  readonly operation_id: string;
}

export interface LinkedOperationReadResult {
  readonly operation_id: string;
  readonly state: LinkedOperationState;
  readonly reason_code: string;
  readonly observed_at: string;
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

export async function readAccessProjection(params: {
  readonly tenantId: string;
  readonly view?: AccessProjectionView;
  readonly resourceId?: string;
  readonly accessRequestId?: string;
  readonly stateFilter?: AccessQueueStateFilter;
  readonly signal?: AbortSignal;
}): Promise<ContractEnvelope<AccessProjectionResult>> {
  const input: Record<string, unknown> = {};
  if (params.view) {
    input.view = params.view;
  }
  if (params.resourceId && params.resourceId.trim().length > 0) {
    input.resource_id = params.resourceId.trim();
  }
  if (params.accessRequestId && params.accessRequestId.trim().length > 0) {
    input.access_request_id = params.accessRequestId.trim();
  }
  if (params.stateFilter) {
    input.state_filter = params.stateFilter;
  }

  return callContract<AccessProjectionResult>(
    "CR-06.access.projection.v1",
    {
      request_id: newRequestId("req-aq-proj"),
      scope: buildTenantScope(params.tenantId, params.resourceId),
      input,
    },
    { mutation: false, signal: params.signal },
  );
}

export async function listAccessRequests(params: {
  readonly tenantId: string;
  readonly resourceId?: string;
  readonly limit?: number;
  readonly cursor?: string;
  readonly signal?: AbortSignal;
}): Promise<ContractEnvelope<AccessListResult>> {
  const page: Record<string, unknown> = {};
  if (typeof params.limit === "number") {
    page.limit = params.limit;
  }
  if (params.cursor && params.cursor.trim().length > 0) {
    page.cursor = params.cursor.trim();
  }

  return callContract<AccessListResult>(
    "CR-06.access.list.v1",
    {
      request_id: newRequestId("req-aq-list"),
      scope: buildTenantScope(params.tenantId, params.resourceId),
      input: { page },
    },
    { mutation: false, signal: params.signal },
  );
}

export async function createAccessRequest(params: {
  readonly tenantId: string;
  readonly resourceId: string;
  readonly kind: AccessRequestKind;
  readonly expectedVersion?: number;
  readonly idempotencyKey?: string;
  readonly signal?: AbortSignal;
}): Promise<ContractEnvelope<AccessRequestCreateResult>> {
  return callContract<AccessRequestCreateResult>(
    "CR-06.access.request.v1",
    {
      request_id: newRequestId("req-aq-create"),
      scope: buildTenantScope(params.tenantId, params.resourceId),
      input: {
        resource_id: params.resourceId,
        kind: params.kind,
      },
      idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-aq-create"),
      expected_version: params.expectedVersion ?? 0,
    },
    { mutation: true, signal: params.signal },
  );
}

export async function cancelAccessRequest(params: {
  readonly tenantId: string;
  readonly requestId: string;
  readonly expectedVersion: number;
  readonly resourceId?: string;
  readonly idempotencyKey?: string;
  readonly signal?: AbortSignal;
}): Promise<ContractEnvelope<AccessRequestCancelResult>> {
  return callContract<AccessRequestCancelResult>(
    "CR-06.access.cancel.v1",
    {
      request_id: newRequestId("req-aq-cancel"),
      scope: buildTenantScope(params.tenantId, params.resourceId),
      input: {
        request_id: params.requestId,
      },
      idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-aq-cancel"),
      expected_version: params.expectedVersion,
    },
    { mutation: true, signal: params.signal },
  );
}

export async function decideAccessRequest(params: {
  readonly tenantId: string;
  readonly requestId: string;
  readonly decision: AccessDecision;
  readonly reason: string;
  readonly expectedVersion: number;
  readonly resourceId?: string;
  readonly idempotencyKey?: string;
  readonly signal?: AbortSignal;
}): Promise<ContractEnvelope<AccessDecisionMutationResult>> {
  return callContract<AccessDecisionMutationResult>(
    "CR-07.request.decide.v1",
    {
      request_id: newRequestId("req-aq-decide"),
      scope: buildTenantScope(params.tenantId, params.resourceId),
      input: {
        request_id: params.requestId,
        decision: params.decision,
        reason: params.reason,
      },
      idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-aq-decide"),
      expected_version: params.expectedVersion,
    },
    { mutation: true, signal: params.signal },
  );
}

export async function overrideAccessRequest(params: {
  readonly tenantId: string;
  readonly requestId: string;
  readonly decision: AccessDecision;
  readonly reason: string;
  readonly expectedVersion: number;
  readonly resourceId?: string;
  readonly idempotencyKey?: string;
  readonly signal?: AbortSignal;
}): Promise<ContractEnvelope<AccessDecisionMutationResult>> {
  return callContract<AccessDecisionMutationResult>(
    "CR-07.request.override.v1",
    {
      request_id: newRequestId("req-aq-override"),
      scope: buildTenantScope(params.tenantId, params.resourceId),
      input: {
        request_id: params.requestId,
        decision: params.decision,
        reason: params.reason,
      },
      idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-aq-override"),
      expected_version: params.expectedVersion,
    },
    { mutation: true, signal: params.signal },
  );
}

export async function readLinkedOperation(params: {
  readonly tenantId: string;
  readonly operationId: string;
  readonly resourceId?: string;
  readonly signal?: AbortSignal;
}): Promise<ContractEnvelope<LinkedOperationReadResult>> {
  return callContract<LinkedOperationReadResult>(
    "CR-10.operation.read.v1",
    {
      request_id: newRequestId("req-aq-op"),
      scope: buildTenantScope(params.tenantId, params.resourceId),
      input: {
        operation_id: params.operationId,
      },
    },
    { mutation: false, signal: params.signal },
  );
}
