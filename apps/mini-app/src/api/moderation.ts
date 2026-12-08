/**
 * DEV-33 S3 Moderation Signals, Manual Measures & Effective Permissions API Client.
 *
 * Calls `POST /v2/contracts/{child_id}` via `callContract` (`X-Contract-Manifest: 2`,
 * `credentials: "same-origin"`, `X-CSRF-Token` on mutations).
 *
 * Strictly conforms to `#[serde(deny_unknown_fields)]` wire DTOs in:
 * - `crates/runtime/src/core_ops/moderation/{projection.rs, signals.rs, effective.rs, measures.rs}`
 * - `crates/runtime/src/core_ops/entry/flexible.rs` (`CR-08.restriction.{apply,lift}.v1`)
 */
import {
  callContract,
  newIdempotencyKey,
  newRequestId,
} from "./client";
import type { ContractEnvelope } from "./types";

export type ModerationSignalKind =
  | "TELEGRAM_BOT_FLAG"
  | "CONFIRMED_VIOLATION"
  | "SUSPICION"
  | "UNKNOWN_OBSERVATION";

export type SignalEvidenceBasis =
  | "TELEGRAM_IS_BOT_TRUE"
  | "CONFIRMED_SPAM_EVENT"
  | "CONFIRMED_ABUSE_EVENT"
  | "HEURISTIC_PATTERN"
  | "INCOMPLETE_EVENT_LOG"
  | "NAME_SCRIPT_ONLY"
  | "LANGUAGE_ONLY"
  | "SILENCE_ONLY"
  | "MISSING_MEMBERSHIP_ROW";

export type RestrictionCause = "ONBOARDING" | "SPAM" | "ABUSE" | "MANUAL";

export type ExternalReadbackState = "NONE" | "CONFIRMED" | "ABSENT" | "UNKNOWN";

export type EffectiveState = "UNRESTRICTED" | "RESTRICTED" | "UNKNOWN_EXTERNAL";

export interface ModerationResourceWire {
  readonly resource_id: string;
  readonly name: string;
  readonly resource_type: string;
  readonly bot_is_admin: boolean;
  readonly can_restrict_members: boolean;
  readonly policy_version: number;
}

export interface ModerationSignalWire {
  readonly signal_id: string;
  readonly version: number;
  readonly resource_id: string;
  readonly subject_id: string;
  readonly kind: ModerationSignalKind;
  readonly provenance: string;
  readonly evidence_basis: SignalEvidenceBasis;
  readonly source_event_id: string;
  readonly observed_at: string;
  readonly watermark_at: string;
  readonly telegram_is_bot: boolean;
  readonly violation_proved: boolean;
  readonly bot_proved: boolean;
  readonly summary: string;
}

export interface ModerationDimensionsWire {
  readonly send_messages: boolean;
  readonly send_media: boolean;
  readonly join: boolean;
}

export interface ModerationRestrictionWire {
  readonly id: string;
  readonly version: number;
  readonly tenant_id: string;
  readonly subject_id: string;
  readonly resource_id: string;
  readonly cause: RestrictionCause;
  readonly reason_class: string;
  readonly reason: string;
  readonly dimensions: ModerationDimensionsWire;
  readonly expires_at: string | null;
  readonly state: "IN_FORCE" | "LIFTED" | string;
  readonly apply_operation_id: string;
  readonly lift_operation_id: string | null;
  readonly created_at: string;
  readonly updated_at: string;
}

export interface EffectiveSubjectWire {
  readonly subject_id: string;
  readonly resource_id: string;
  readonly evaluated_at: string;
  readonly effective_state: EffectiveState;
  readonly dimensions: ModerationDimensionsWire;
  readonly active_causes: readonly string[];
  readonly blocking_causes: readonly string[];
  readonly expired_causes: readonly string[];
  readonly lifted_causes: readonly string[];
  readonly active_restriction_ids: readonly string[];
  readonly external_readback_state: ExternalReadbackState;
  readonly external_denies: readonly string[];
  readonly raise_rights_deferred: boolean;
  readonly explanation: string;
}

export interface ExternalFactWire {
  readonly id: string;
  readonly version: number;
  readonly tenant_id: string;
  readonly resource_id: string;
  readonly subject_id: string;
  readonly readback_state: ExternalReadbackState;
  readonly reason: string;
  readonly updated_at: string;
}

export interface ModerationAuditWire {
  readonly id: string;
  readonly at: string;
  readonly tenant_id: string;
  readonly resource_id: string;
  readonly actor_id: string;
  readonly subject_id: string;
  readonly command_id: string;
  readonly target_id: string;
  readonly outcome_state: string;
  readonly summary: string;
}

export interface ModerationProjectionResult {
  readonly tenant_id: string;
  readonly community_id: string;
  readonly resource_id: string;
  readonly resource_policy_version: number;
  readonly moderation_version: number;
  readonly resources: readonly ModerationResourceWire[];
  readonly signals: readonly ModerationSignalWire[];
  readonly restrictions: readonly ModerationRestrictionWire[];
  readonly effective_subjects: readonly EffectiveSubjectWire[];
  readonly external_facts: readonly ExternalFactWire[];
  readonly audit_log: readonly ModerationAuditWire[];
  readonly permitted_actions: readonly string[];
}

export interface ModerationSignalsReadResult {
  readonly resource_id: string;
  readonly signals: readonly ModerationSignalWire[];
}

export interface ModerationSignalRecordResult {
  readonly signal: ModerationSignalWire;
  readonly version: number;
}

export interface ModerationRestrictionApplyResult {
  readonly restriction_id: string;
  readonly version: number;
  readonly operation_id: string;
  readonly state: string;
}

export interface ModerationRestrictionLiftResult {
  readonly restriction_id: string;
  readonly version: number;
  readonly operation_id: string;
  readonly state: string;
}

export interface ExternalFactSetResult {
  readonly fact: ExternalFactWire;
  readonly version: number;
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

function normalizeExpectedVersion(version: number): number {
  if (!Number.isFinite(version) || version < 1) {
    return 1;
  }
  return Math.floor(version);
}

export async function fetchModerationProjection(
  tenantId: string,
  params?: {
    readonly resourceId?: string;
    readonly subjectId?: string;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<ModerationProjectionResult>> {
  const input: Record<string, unknown> = {};
  if (params?.resourceId && params.resourceId.trim().length > 0) {
    input.resource_id = params.resourceId.trim();
  }
  if (params?.subjectId && params.subjectId.trim().length > 0) {
    input.subject_id = params.subjectId.trim();
  }

  return callContract<ModerationProjectionResult>(
    "CR-08.moderation.projection.v1",
    {
      request_id: newRequestId("req-mod-proj"),
      scope: buildTenantScope(tenantId, params?.resourceId),
      input,
    },
    { mutation: false, signal: params?.signal },
  );
}

export async function readModerationSignals(
  tenantId: string,
  params?: {
    readonly resourceId?: string;
    readonly subjectId?: string;
    readonly kind?: ModerationSignalKind;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<ModerationSignalsReadResult>> {
  const input: Record<string, unknown> = {};
  if (params?.resourceId && params.resourceId.trim().length > 0) {
    input.resource_id = params.resourceId.trim();
  }
  if (params?.subjectId && params.subjectId.trim().length > 0) {
    input.subject_id = params.subjectId.trim();
  }
  if (params?.kind) {
    input.kind = params.kind;
  }

  return callContract<ModerationSignalsReadResult>(
    "CR-08.moderation.signals.read.v1",
    {
      request_id: newRequestId("req-mod-sigs"),
      scope: buildTenantScope(tenantId, params?.resourceId),
      input,
    },
    { mutation: false, signal: params?.signal },
  );
}

export async function readEffectiveSubject(
  tenantId: string,
  params: {
    readonly resourceId: string;
    readonly subjectId: string;
    readonly atUtc?: string;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<EffectiveSubjectWire>> {
  const cleanResourceId = params.resourceId.trim();
  const input: Record<string, unknown> = {
    resource_id: cleanResourceId,
    subject_id: params.subjectId.trim(),
  };
  if (params.atUtc && params.atUtc.trim().length > 0) {
    input.at_utc = params.atUtc.trim();
  }

  return callContract<EffectiveSubjectWire>(
    "CR-08.moderation.effective.read.v1",
    {
      request_id: newRequestId("req-mod-eff"),
      scope: buildTenantScope(tenantId, cleanResourceId),
      input,
    },
    { mutation: false, signal: params.signal },
  );
}

export async function recordModerationSignal(
  tenantId: string,
  params: {
    readonly resourceId: string;
    readonly subjectId: string;
    readonly kind: ModerationSignalKind;
    readonly provenance: string;
    readonly evidenceBasis: SignalEvidenceBasis;
    readonly sourceEventId: string;
    readonly observedAt: string;
    readonly watermarkAt: string;
    readonly telegramIsBot?: boolean;
    readonly summary: string;
    readonly expectedVersion: number;
    readonly idempotencyKey?: string;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<ModerationSignalRecordResult>> {
  const cleanResourceId = params.resourceId.trim();
  const input: Record<string, unknown> = {
    resource_id: cleanResourceId,
    subject_id: params.subjectId.trim(),
    kind: params.kind,
    provenance: params.provenance.trim(),
    evidence_basis: params.evidenceBasis,
    source_event_id: params.sourceEventId.trim(),
    observed_at: params.observedAt.trim(),
    watermark_at: params.watermarkAt.trim(),
    summary: params.summary.trim(),
  };
  if (typeof params.telegramIsBot === "boolean") {
    input.telegram_is_bot = params.telegramIsBot;
  }

  return callContract<ModerationSignalRecordResult>(
    "CR-08.moderation.signal.record.v1",
    {
      request_id: newRequestId("req-mod-sigrec"),
      scope: buildTenantScope(tenantId, cleanResourceId),
      input,
      idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-mod-sigrec"),
      expected_version: normalizeExpectedVersion(params.expectedVersion),
    },
    { mutation: true, signal: params.signal },
  );
}

export async function applyModerationRestriction(
  tenantId: string,
  params: {
    readonly resourceId: string;
    readonly subjectSelector: string;
    readonly cause: RestrictionCause;
    readonly until: string;
    readonly reason: string;
    readonly expectedVersion: number;
    readonly idempotencyKey?: string;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<ModerationRestrictionApplyResult>> {
  const cleanResourceId = params.resourceId.trim();
  return callContract<ModerationRestrictionApplyResult>(
    "CR-08.restriction.apply.v1",
    {
      request_id: newRequestId("req-mod-apply"),
      scope: buildTenantScope(tenantId, cleanResourceId),
      input: {
        subject_selector: params.subjectSelector.trim(),
        resource_id: cleanResourceId,
        cause: params.cause,
        until: params.until.trim(),
        reason: params.reason.trim(),
      },
      idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-mod-apply"),
      expected_version: normalizeExpectedVersion(params.expectedVersion),
    },
    { mutation: true, signal: params.signal },
  );
}

export async function liftModerationRestriction(
  tenantId: string,
  params: {
    readonly restrictionId: string;
    readonly reason: string;
    readonly expectedVersion: number;
    readonly resourceId?: string;
    readonly idempotencyKey?: string;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<ModerationRestrictionLiftResult>> {
  return callContract<ModerationRestrictionLiftResult>(
    "CR-08.restriction.lift.v1",
    {
      request_id: newRequestId("req-mod-lift"),
      scope: buildTenantScope(tenantId, params.resourceId),
      input: {
        restriction_id: params.restrictionId.trim(),
        reason: params.reason.trim(),
      },
      idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-mod-lift"),
      expected_version: normalizeExpectedVersion(params.expectedVersion),
    },
    { mutation: true, signal: params.signal },
  );
}

export async function setExternalRestrictionFact(
  tenantId: string,
  params: {
    readonly resourceId: string;
    readonly subjectId: string;
    readonly readbackState: "CONFIRMED" | "ABSENT" | "UNKNOWN";
    readonly reason: string;
    readonly expectedVersion: number;
    readonly idempotencyKey?: string;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<ExternalFactSetResult>> {
  const cleanResourceId = params.resourceId.trim();
  return callContract<ExternalFactSetResult>(
    "CR-08.moderation.external.set.v1",
    {
      request_id: newRequestId("req-mod-ext"),
      scope: buildTenantScope(tenantId, cleanResourceId),
      input: {
        resource_id: cleanResourceId,
        subject_id: params.subjectId.trim(),
        readback_state: params.readbackState,
        reason: params.reason.trim(),
      },
      idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-mod-ext"),
      expected_version: normalizeExpectedVersion(params.expectedVersion),
    },
    { mutation: true, signal: params.signal },
  );
}
