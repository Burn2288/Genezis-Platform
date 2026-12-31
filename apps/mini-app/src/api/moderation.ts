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
import { fetchPortalProjection } from "./portal";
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
  readonly bot_is_admin: boolean | null;
  readonly can_restrict_members: boolean | null;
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

/** A group-bound, read-only subset of the existing CR-08 projection. */
export async function fetchGroupViolations(
  tenantId: string, communityId: string, resourceId: string, signal: AbortSignal,
) {
  if (![tenantId, communityId, resourceId].every(id => id && id === id.trim())) {
    throw new Error("GROUP_REQUIRED");
  }
  const { result } = await fetchModerationProjection(tenantId, { resourceId, signal });
  const groups = result.resources.filter(group => group.resource_id === resourceId);
  if (result.tenant_id !== tenantId || result.community_id !== communityId ||
      result.resource_id !== resourceId || groups.length !== 1 ||
      !Array.isArray(result.permitted_actions) ||
      !result.permitted_actions.includes("moderation.read") ||
      !result.permitted_actions.includes("moderation.signals.read") ||
      result.signals.some(item => item.resource_id !== resourceId)) {
    throw new Error("MODERATION_SCOPE_MISMATCH");
  }
  const group = groups[0];
  const canRestrict = result.permitted_actions.includes("moderation.restrict") &&
    group.resource_type === "SUPERGROUP" && group.bot_is_admin === true &&
    group.can_restrict_members === true && Number.isSafeInteger(group.policy_version) &&
    group.policy_version > 0 && group.policy_version === result.resource_policy_version;
  const violations = result.signals.filter(item => item.kind === "CONFIRMED_VIOLATION" &&
    item.violation_proved === true && (item.evidence_basis === "CONFIRMED_SPAM_EVENT" ||
      item.evidence_basis === "CONFIRMED_ABUSE_EVENT"));
  const ids = new Set<string>();
  for (const item of violations) {
    if (ids.has(item.signal_id) || !Number.isSafeInteger(item.version) || item.version < 1 ||
        ![item.signal_id, item.subject_id, item.source_event_id, item.provenance, item.observed_at,
          item.summary].every(value => typeof value === "string" && value.trim())) {
      throw new Error("INVALID_VIOLATION");
    }
    ids.add(item.signal_id);
  }
  const restrictions = result.restrictions.filter(item =>
    item.tenant_id === tenantId && item.resource_id === resourceId);
  const effective = result.effective_subjects.filter(item => item.resource_id === resourceId);
  const byId = new Map(restrictions.map(r => [r.id, r]));
  if (new Set(effective.map(row => row.subject_id)).size !== effective.length ||
      effective.some(row => !Array.isArray(row.active_restriction_ids) ||
        new Set(row.active_restriction_ids).size !== row.active_restriction_ids.length ||
        row.active_restriction_ids.some(id => {
          const item = byId.get(id);
          return !item || item.subject_id !== row.subject_id || item.state !== "IN_FORCE";
        }))) throw new Error("INVALID_EFFECTIVE_RESTRICTIONS");
  const audit = result.audit_log.filter(item => item.tenant_id === tenantId &&
    item.resource_id === resourceId && (item.command_id === "CR-08.restriction.apply.v1" ||
      item.command_id === "CR-08.restriction.lift.v1"));
  const restrictionIds = new Set<string>();
  for (const item of restrictions) {
    if (!item.id || item.id !== item.id.trim() || restrictionIds.has(item.id) ||
        !item.subject_id || !Number.isSafeInteger(item.version) || item.version < 1) {
      throw new Error("INVALID_RESTRICTION");
    }
    restrictionIds.add(item.id);
  }
  return { group, violations, canRestrict, restrictions, effective, audit };
}

export function canLiftGroupRestriction(
  data: Awaited<ReturnType<typeof fetchGroupViolations>>, item: ModerationRestrictionWire,
) {
  const subject = data.effective.filter(row => row.subject_id === item.subject_id);
  return data.canRestrict && item.state === "IN_FORCE" && !item.lift_operation_id &&
    subject.length === 1 && Array.isArray(subject[0].active_restriction_ids) &&
    subject[0].active_restriction_ids.includes(item.id);
}

// Check only the signed-in user's portal. Never request another member's tickets.
export async function readOwnAppealPath(
  record: ModerationRestrictionWire, communityId: string, viewer: string, signal: AbortSignal,
): Promise<"create" | "existing" | "unavailable"> {
  if (record.subject_id !== viewer || record.state !== "IN_FORCE") return "unavailable";
  const { result } = await fetchPortalProjection(record.tenant_id, { communityId, signal });
  if (result.tenant_id !== record.tenant_id || result.community_id !== communityId ||
      result.subject_id !== viewer || !result.permitted_actions.includes("portal.support.self")) {
    return "unavailable";
  }
  if (result.tickets.some(t => t.author_subject_id === viewer && t.tenant_id === record.tenant_id &&
      t.community_id === communityId && t.kind === "APPEAL" && t.restriction_id === record.id)) return "existing";
  const eligible = result.appealable_restrictions.find(item => item.restriction_id === record.id &&
    item.tenant_id === record.tenant_id && item.community_id === communityId &&
    item.resource_id === record.resource_id && item.subject_id === viewer &&
    item.status === "ACTIVE" && item.version === record.version && item.kind === record.cause);
  if (!eligible) return "unavailable";
  return eligible.appeal_ticket_id ? "existing" : "create";
}
