/**
 * DEV-29 S9 Entry Control API Client (`POST /v2/contracts/{childID}`).
 *
 * Strictly conforms to Frozen D2 `deny_unknown_fields` schemas and Wave 2 backend
 * contracts in `crates/runtime/src/core_ops/entry/*.rs`.
 */
import {
  callContract,
  newIdempotencyKey,
  newRequestId,
} from "./client";
import type { ContractEnvelope } from "./types";

export type EntryMode = "STRICT" | "FLEXIBLE";
export type TriState = "TRUE" | "FALSE" | "UNKNOWN";
export type ResourceKind = "SUPERGROUP" | "BASIC_GROUP" | "CHANNEL" | "DISCUSSION_GROUP";
export type ObservationPresence = "PRESENT" | "ABSENT" | "UNKNOWN";
export type RecoveryAction = "COMPLETE" | "REENTER" | "SUPPORT" | "UNAVAILABLE";
export type RestrictionCause = "ONBOARDING" | "SPAM" | "ABUSE" | "MANUAL";
export type RestrictionState = "IN_FORCE" | "LIFTED" | "EXPIRED";
export type GuardAnswerAction = "APPROVE" | "DECLINE" | "QUEUE";
export type GuardQueryState = "ACTIVE" | "APPROVED" | "DECLINED" | "QUEUED" | "EXPIRED";
export type EntryOperationState =
  | "QUEUED"
  | "RUNNING"
  | "CONFIRMED"
  | "FAILED"
  | "UNKNOWN"
  | "EXPIRED"
  | "CANCELLED"
  | "SUPERSEDED";
export type ReminderState = "SCHEDULED" | "ADMITTED" | "CANCELLED" | "EXPIRED";
export type ReminderDeliveryChannel = "DM" | "FALLBACK_INSTRUCTION";

export interface EntryPolicyProjection {
  readonly policy_id: string;
  readonly id: string;
  readonly version: number;
  readonly mode: EntryMode;
  readonly rules_version: number;
  readonly policy_revision: number;
  readonly initial_space_ids: readonly string[];
  readonly state: string;
  readonly community_id: string;
  readonly updated_at: string;
}

export interface EntryResourceMetaProjection {
  readonly resource_id: string;
  readonly tenant_id: string;
  readonly community_id: string | null;
  readonly resource_kind: ResourceKind;
  readonly linked_discussion_resource_id: string | null;
  readonly can_invite_users: boolean;
  readonly can_restrict_members: boolean;
  readonly bot_is_admin: boolean;
  readonly guard_capable: TriState;
  readonly guard_assigned: TriState;
  readonly guard_bot_id: string | null;
  readonly guard_last_verified_at: string | null;
  readonly degraded: boolean;
  readonly degraded_reason: string | null;
}

export interface EntryEpisodeProjection {
  readonly episode_id: string;
  readonly subject_id: string;
  readonly community_id: string;
  readonly resource_id: string;
  readonly entry_generation: number;
  readonly frozen_policy_id: string;
  readonly frozen_policy_revision: number;
  readonly frozen_entry_mode: EntryMode;
  readonly route_classification: string;
  readonly local_decision: string;
  readonly recovery_action: RecoveryAction | null;
  readonly submission_id: string | null;
  readonly submission_state: string | null;
  readonly reminder_due_at?: string;
  readonly reminder_window_end?: string;
  readonly submission_ttl_expires_at: string | null;
  readonly created_at: string;
  readonly updated_at: string;
}

export interface EntryGuardQueryProjection {
  readonly query_id: string;
  readonly episode_id: string;
  readonly subject_id: string;
  readonly resource_id: string;
  readonly state: GuardQueryState;
  readonly entry_generation: number;
  readonly webapp_deadline_at: string;
  readonly query_expires_at: string;
  readonly answered_at: string | null;
  readonly answer_action: string | null;
  readonly operation_id: string | null;
}

export interface EntryTelegramObservation {
  readonly member_presence: ObservationPresence;
  readonly channel_read_observed: boolean;
  readonly discussion_member_observed: ObservationPresence;
  readonly observed_at: string | null;
}

export interface EntryRestrictionProjection {
  readonly id: string;
  readonly version: number;
  readonly tenant_id: string;
  readonly subject_id: string;
  readonly resource_id: string;
  readonly rule_version_id: string;
  readonly cause: RestrictionCause;
  readonly reason_class: string;
  readonly reason: string;
  readonly dimensions: {
    readonly send_messages: boolean;
    readonly send_media: boolean;
    readonly join: boolean;
  };
  readonly expires_at: string | null;
  readonly state: RestrictionState;
  readonly apply_operation_id: string | null;
  readonly lift_operation_id: string | null;
  readonly created_at: string;
  readonly updated_at: string;
}

export interface EntryReminderProjection {
  readonly id: string;
  readonly version: number;
  readonly community_id: string;
  readonly resource_id: string;
  readonly subject_id: string;
  readonly episode_id: string | null;
  readonly entry_generation: number;
  readonly policy_revision: number;
  readonly notice_kind: string;
  readonly first_received_at: string;
  readonly next_due_at: string;
  readonly deadline: string;
  readonly last_admitted_at: string | null;
  readonly operation_id: string | null;
  readonly delivery_channel: ReminderDeliveryChannel;
  readonly dm_available: boolean;
  readonly state: ReminderState;
  readonly cancel_reason: string | null;
}

export interface EntrySuppressionGateProjection {
  readonly id: string | null;
  readonly notice_kind: string | null;
  readonly subject_id: string | null;
  readonly last_accepted_at: string | null;
  readonly next_eligible_at: string | null;
  readonly preserved_on_unknown: boolean;
  readonly suppressed_now: boolean;
  readonly operation_id: string | null;
}

export interface EntryOperationProjection {
  readonly operation_id: string;
  readonly version: number;
  readonly state: EntryOperationState;
  readonly command_id: string;
  readonly intent_id: string;
  readonly binding_epoch: number;
  readonly telegram_observation: ObservationPresence;
  readonly reason_code: string;
  readonly observed_at: string;
  readonly summary: string;
  readonly local_decision_ref: string | null;
  readonly dispatched: boolean;
  readonly actor_id: string;
}

export interface EntryProjectionResult {
  readonly entry_settings?: {
    readonly draft_ttl_seconds: number;
    readonly strict_available: boolean;
    readonly strict_blockers?: readonly string[];
    readonly observation?: {
      readonly resource_id: string;
      readonly observed_at: number;
      readonly expires_at: number;
      readonly server_time: number;
    };
    readonly blocked?: string;
    readonly configure?: {
      readonly name: string;
      readonly resource_version: number;
      readonly expected_policy_revision: number;
      readonly initial_space_ids: readonly string[];
    };
  };
  readonly view: "ADMIN" | "SELF";
  readonly policy: EntryPolicyProjection | null;
  readonly resource: EntryResourceMetaProjection;
  readonly local_decision: EntryEpisodeProjection | null;
  readonly recent_episodes: readonly EntryEpisodeProjection[];
  readonly guard_query: EntryGuardQueryProjection | null;
  readonly telegram_observation: EntryTelegramObservation;
  readonly restrictions: readonly EntryRestrictionProjection[];
  readonly reminders: {
    readonly items: readonly EntryReminderProjection[];
    readonly active_reminders: readonly EntryReminderProjection[];
    readonly suppression_gate: EntrySuppressionGateProjection;
  };
  readonly operations: readonly EntryOperationProjection[];
  readonly permitted_actions: readonly string[];
  readonly metadata: {
    readonly TELEGRAM_LIVE_GUI_NOT_RUN: boolean;
    readonly external_effects_enabled: boolean;
    readonly tenant_id: string;
    readonly resource_id: string;
    readonly community_id: string | null;
    readonly as_of: string;
  };
}

export interface UpdateEntryPolicyResult {
  readonly id: string;
  readonly version: number;
  readonly state: string;
  readonly initial_space_policy_id: string;
  readonly initial_space_policy_revision: number;
  readonly entry_policy_revision: number;
  readonly protection_mode: string | null;
  readonly intent: "CONFIGURE";
}

export interface RestrictionApplyResult {
  readonly restriction_id: string;
  readonly version: number;
  readonly state: RestrictionState;
  readonly operation_id: string;
}

export interface RestrictionLiftResult {
  readonly restriction_id: string;
  readonly version: number;
  readonly state: RestrictionState;
  readonly operation_id: string;
}

export interface OperationReconcileResult {
  readonly operation_id: string;
  readonly version?: number;
  readonly state: EntryOperationState;
  readonly reason_code: string;
  readonly observed_at: string;
}

export interface OperationCancelResult {
  readonly operation_id: string;
  readonly version: number;
  readonly state: EntryOperationState;
  readonly reason_code: string;
}

export async function readEntryProjection(params: {
  readonly tenantId: string;
  readonly resourceId: string;
  readonly view?: "ADMIN" | "SELF";
  readonly subjectId?: string;
  readonly episodeId?: string;
  readonly signal?: AbortSignal;
}): Promise<ContractEnvelope<EntryProjectionResult>> {
  const input: Record<string, unknown> = {
    resource_id: params.resourceId,
  };
  if (params.view) {
    input.view = params.view;
  }
  if (params.subjectId && params.subjectId.trim().length > 0) {
    input.subject_id = params.subjectId.trim();
  }
  if (params.episodeId && params.episodeId.trim().length > 0) {
    input.episode_id = params.episodeId.trim();
  }
  return callContract<EntryProjectionResult>(
    "CR-04.entry.projection.v1",
    {
      request_id: newRequestId("entry-proj"),
      scope: { kind: "TENANT", tenant_id: params.tenantId, resource_id: params.resourceId },
      input,
    },
    { mutation: false, signal: params.signal },
  );
}

export async function updateEntryPolicy(params: {
  readonly tenantId: string;
  readonly resourceId: string;
  readonly name: string;
  readonly entryMode: EntryMode;
  readonly initialSpaceIds: readonly string[];
  readonly expectedVersion: number;
  readonly expectedPolicyRevision: number;
  readonly proofId?: string | null;
}): Promise<ContractEnvelope<UpdateEntryPolicyResult>> {
  const body: Record<string, unknown> = {
    request_id: newRequestId("entry-pol"),
    idempotency_key: newIdempotencyKey("entry-pol"),
    expected_version: params.expectedVersion,
    scope: { kind: "TENANT", tenant_id: params.tenantId, resource_id: params.resourceId },
    input: {
      intent: "CONFIGURE",
      resource_id: params.resourceId,
      name: params.name,
      entry_mode: params.entryMode,
      initial_space_ids: [...params.initialSpaceIds],
      expected_policy_revision: params.expectedPolicyRevision,
    },
  };
  if (params.proofId) {
    body.security_references = { proof_id: params.proofId };
  }
  return callContract<UpdateEntryPolicyResult>(
    "CR-01.resource.update.v1",
    body,
    { mutation: true },
  );
}

export async function verifyGuardConfig(params: {
  readonly tenantId: string;
  readonly resourceId: string;
  readonly botId?: string | null;
}): Promise<ContractEnvelope<Record<string, unknown>>> {
  const input: Record<string, unknown> = {
    intent: "VERIFY_GUARD_CONFIG",
    resource_id: params.resourceId,
  };
  if (params.botId) {
    input.bot_id = params.botId;
  }
  return callContract<Record<string, unknown>>(
    "CR-04.entry.action.v1",
    {
      request_id: newRequestId("guard-ver"),
      idempotency_key: newIdempotencyKey("guard-ver"),
      scope: { kind: "TENANT", tenant_id: params.tenantId, resource_id: params.resourceId },
      input,
    },
    { mutation: true },
  );
}

export async function answerGuardQuery(params: {
  readonly tenantId: string;
  readonly resourceId: string;
  readonly queryId: string;
  readonly action: GuardAnswerAction;
  readonly reason?: string;
}): Promise<ContractEnvelope<Record<string, unknown>>> {
  const input: Record<string, unknown> = {
    intent: "ANSWER_GUARD_QUERY",
    resource_id: params.resourceId,
    query_id: params.queryId,
    action: params.action,
  };
  if (params.reason && params.reason.trim().length > 0) {
    input.reason = params.reason.trim();
  }
  return callContract<Record<string, unknown>>(
    "CR-04.entry.action.v1",
    {
      request_id: newRequestId("guard-ans"),
      idempotency_key: newIdempotencyKey("guard-ans"),
      scope: { kind: "TENANT", tenant_id: params.tenantId, resource_id: params.resourceId },
      input,
    },
    { mutation: true },
  );
}

export async function applyRestriction(params: {
  readonly tenantId: string;
  readonly resourceId: string;
  readonly subjectSelector: string;
  readonly cause: RestrictionCause;
  readonly until: string;
  readonly reason: string;
  readonly expectedVersion?: number;
}): Promise<ContractEnvelope<RestrictionApplyResult>> {
  return callContract<RestrictionApplyResult>(
    "CR-08.restriction.apply.v1",
    {
      request_id: newRequestId("rest-app"),
      idempotency_key: newIdempotencyKey("rest-app"),
      expected_version: params.expectedVersion ?? 1,
      scope: { kind: "TENANT", tenant_id: params.tenantId, resource_id: params.resourceId },
      input: {
        subject_selector: params.subjectSelector,
        resource_id: params.resourceId,
        cause: params.cause,
        until: params.until,
        reason: params.reason,
      },
    },
    { mutation: true },
  );
}

export async function liftRestriction(params: {
  readonly tenantId: string;
  readonly resourceId: string;
  readonly restrictionId: string;
  readonly reason: string;
  readonly expectedVersion: number;
}): Promise<ContractEnvelope<RestrictionLiftResult>> {
  return callContract<RestrictionLiftResult>(
    "CR-08.restriction.lift.v1",
    {
      request_id: newRequestId("rest-lift"),
      idempotency_key: newIdempotencyKey("rest-lift"),
      expected_version: params.expectedVersion,
      scope: { kind: "TENANT", tenant_id: params.tenantId, resource_id: params.resourceId },
      input: {
        restriction_id: params.restrictionId,
        reason: params.reason,
      },
    },
    { mutation: true },
  );
}

export async function completeFlexibleOnboarding(params: {
  readonly tenantId: string;
  readonly resourceId: string;
  readonly communityId: string;
  readonly subjectId?: string;
}): Promise<ContractEnvelope<Record<string, unknown>>> {
  const input: Record<string, unknown> = {
    intent: "COMPLETE_FLEXIBLE_ONBOARDING",
    resource_id: params.resourceId,
    community_id: params.communityId,
  };
  if (params.subjectId && params.subjectId.trim().length > 0) {
    input.subject_id = params.subjectId.trim();
  }
  return callContract<Record<string, unknown>>(
    "CR-04.entry.action.v1",
    {
      request_id: newRequestId("flex-done"),
      idempotency_key: newIdempotencyKey("flex-done"),
      scope: { kind: "TENANT", tenant_id: params.tenantId, resource_id: params.resourceId },
      input,
    },
    { mutation: true },
  );
}

export async function requestFallbackRecovery(params: {
  readonly tenantId: string;
  readonly resourceId: string;
  readonly episodeId?: string;
  readonly subjectId?: string;
}): Promise<ContractEnvelope<Record<string, unknown>>> {
  const input: Record<string, unknown> = {
    intent: "REQUEST_FALLBACK_RECOVERY",
    resource_id: params.resourceId,
  };
  if (params.episodeId) {
    input.episode_id = params.episodeId;
  }
  if (params.subjectId && params.subjectId.trim().length > 0) {
    input.subject_id = params.subjectId.trim();
  }
  return callContract<Record<string, unknown>>(
    "CR-04.entry.action.v1",
    {
      request_id: newRequestId("fb-rec"),
      idempotency_key: newIdempotencyKey("fb-rec"),
      scope: { kind: "TENANT", tenant_id: params.tenantId, resource_id: params.resourceId },
      input,
    },
    { mutation: true },
  );
}

export async function scheduleReminder(params: {
  readonly tenantId: string;
  readonly resourceId: string;
  readonly communityId: string;
  readonly subjectId: string;
  readonly expectedVersion?: number;
  readonly noticeKind?: string;
  readonly episodeId?: string;
}): Promise<ContractEnvelope<Record<string, unknown>>> {
  const input: Record<string, unknown> = {
    intent: "SCHEDULE_REMINDER",
    resource_id: params.resourceId,
    community_id: params.communityId,
    subject_id: params.subjectId,
    notice_kind: params.noticeKind ?? "ONB_REM",
  };
  if (params.episodeId) {
    input.episode_id = params.episodeId;
  }
  return callContract<Record<string, unknown>>(
    "CR-04.entry.action.v1",
    {
      request_id: newRequestId("rem-sched"),
      idempotency_key: newIdempotencyKey("rem-sched"),
      expected_version: params.expectedVersion ?? 1,
      scope: { kind: "TENANT", tenant_id: params.tenantId, resource_id: params.resourceId },
      input,
    },
    { mutation: true },
  );
}

export async function evaluateReminders(params: {
  readonly tenantId: string;
  readonly resourceId: string;
  readonly subjectId?: string;
  readonly atUtcSecs?: number;
  readonly simulateUnknownDelivery?: boolean;
  readonly dmAvailable?: boolean;
}): Promise<ContractEnvelope<Record<string, unknown>>> {
  const input: Record<string, unknown> = {
    intent: "EVALUATE_REMINDERS",
    resource_id: params.resourceId,
  };
  if (params.subjectId && params.subjectId.trim().length > 0) {
    input.subject_id = params.subjectId.trim();
  }
  if (typeof params.atUtcSecs === "number") {
    input.at_utc_secs = params.atUtcSecs;
  }
  if (typeof params.simulateUnknownDelivery === "boolean") {
    input.simulate_unknown_delivery = params.simulateUnknownDelivery;
  }
  if (typeof params.dmAvailable === "boolean") {
    input.dm_available = params.dmAvailable;
  }
  return callContract<Record<string, unknown>>(
    "CR-04.entry.action.v1",
    {
      request_id: newRequestId("rem-eval"),
      idempotency_key: newIdempotencyKey("rem-eval"),
      scope: { kind: "TENANT", tenant_id: params.tenantId, resource_id: params.resourceId },
      input,
    },
    { mutation: true },
  );
}

export async function cancelReminder(params: {
  readonly tenantId: string;
  readonly resourceId: string;
  readonly reminderId: string;
  readonly expectedVersion?: number;
  readonly reason: string;
}): Promise<ContractEnvelope<Record<string, unknown>>> {
  return callContract<Record<string, unknown>>(
    "CR-04.entry.action.v1",
    {
      request_id: newRequestId("rem-canc"),
      idempotency_key: newIdempotencyKey("rem-canc"),
      scope: { kind: "TENANT", tenant_id: params.tenantId, resource_id: params.resourceId },
      input: {
        intent: "CANCEL_REMINDER",
        reminder_id: params.reminderId,
        reason: params.reason,
      },
    },
    { mutation: true },
  );
}

export async function reconcileOperation(params: {
  readonly tenantId: string;
  readonly resourceId: string;
  readonly operationId: string;
  readonly expectedVersion: number;
  readonly telegramObservation?: ObservationPresence;
}): Promise<ContractEnvelope<OperationReconcileResult>> {
  const input: Record<string, unknown> = {
    operation_id: params.operationId,
  };
  if (params.telegramObservation) {
    input.telegram_observation = params.telegramObservation;
  }
  return callContract<OperationReconcileResult>(
    "CR-10.operation.reconcile.v1",
    {
      request_id: newRequestId("op-rec"),
      idempotency_key: newIdempotencyKey("op-rec"),
      expected_version: params.expectedVersion,
      scope: { kind: "TENANT", tenant_id: params.tenantId, resource_id: params.resourceId },
      input,
    },
    { mutation: true },
  );
}

export async function cancelOperation(params: {
  readonly tenantId: string;
  readonly resourceId: string;
  readonly operationId: string;
  readonly expectedVersion: number;
}): Promise<ContractEnvelope<OperationCancelResult>> {
  return callContract<OperationCancelResult>(
    "CR-10.operation.cancel.v1",
    {
      request_id: newRequestId("op-canc"),
      idempotency_key: newIdempotencyKey("op-canc"),
      expected_version: params.expectedVersion,
      scope: { kind: "TENANT", tenant_id: params.tenantId, resource_id: params.resourceId },
      input: {
        operation_id: params.operationId,
      },
    },
    { mutation: true },
  );
}
