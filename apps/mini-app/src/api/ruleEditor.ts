/**
 * DEV-34 S3 Rule Editor, Dry-Run Preview, Publish, Rollback & Disable API Client.
 *
 * Calls `POST /v2/contracts/{child_id}` via `callContract` (`X-Contract-Manifest: 2`,
 * `credentials: "same-origin"`, `X-CSRF-Token` on mutations).
 *
 * Strictly conforms to Frozen D2 `#[serde(deny_unknown_fields)]` schemas in
 * `crates/runtime/src/core_ops/rule_editor/{projection.rs, draft.rs, preview.rs, lifecycle.rs}`
 * and reuses `CR-14.assurance.browser.{start,complete}.v1` + `CR-14.assurance.establish.v1`.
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

export type RuleTrigger = "MESSAGE" | "JOIN_OBSERVED" | "MODERATION_FACT";

export type RuleLifecycleState = "DRAFT" | "PUBLISHED" | "DISABLED";

export type PreviewEvaluationState =
  | "NOT_EVALUATED"
  | "MATCH"
  | "NO_MATCH"
  | "STOPPED";

export type RuleWriteMode = "CREATE" | "UPDATE";

export type RuleStepUpCommandId =
  | "CR-09.rule.publish.v1"
  | "CR-09.rule.rollback.v1"
  | "CR-09.rule.disable.v1";

export interface RulePredicate {
  op: string;
  field?: string;
  value?: string | number | boolean | string[];
  args?: RulePredicate[];
  arg?: RulePredicate;
}

export interface RuleActionSpec {
  type: "warn" | "review" | "restrict" | string;
  durationSeconds?: number;
  dimension?: "sendMessages" | string;
}

export interface RuleSpec {
  ruleId: string;
  tenantId: string;
  resourceId: string;
  version: number;
  enabled: boolean;
  trigger: RuleTrigger | string;
  predicate: RulePredicate;
  actions: RuleActionSpec[];
  limitsVersion: 2;
  priority: number;
}

export interface RuleResourceWire {
  readonly resource_id: string;
  readonly name: string;
  readonly resource_type: string;
}

export interface RuleVersionWire {
  readonly rule_id: string;
  readonly version: number;
  readonly state: RuleLifecycleState | string;
  readonly saved_at: string;
  readonly updated_by: string;
  readonly rolled_back_from_version: number | null;
  readonly spec: RuleSpec;
}

export interface RuleDetailWire {
  /** Latest scoped EXECUTE matches, absent on older projections. */
  readonly matches?: readonly {
    readonly version: number;
    readonly at: string;
    readonly planned_actions: number;
    /** One local operation per warn action. Null means the outbox link could not be verified. */
    readonly warning_operations?: readonly (string | null)[];
    readonly warning_blockers?: readonly ("WARN_DELIVERY_INTENT_MISSING" | null)[];
    readonly fact_kind?: "TELEGRAM_MEMBERSHIP_PRESENT" | "TELEGRAM_MEMBERSHIP_ABSENT";
  }[];
  readonly rule_id: string;
  readonly resource_id: string;
  readonly current_version: number;
  readonly latest_state: RuleLifecycleState | string;
  readonly published_version: number | null;
  readonly versions: readonly RuleVersionWire[];
}

export interface RuleSampleEventWire {
  readonly id: string;
  readonly tenant_id: string;
  readonly resource_id: string;
  readonly trigger: string;
  readonly event_type: string;
  readonly event_text: string | null;
  readonly content_type: string | null;
  readonly fact_kind: string | null;
  readonly fact_count: number | null;
  readonly notification_eligible: boolean | null;
  readonly is_newcomer: boolean;
  readonly is_bot: boolean;
}

export interface RuleAuditWire {
  readonly id: string;
  readonly at: string;
  readonly tenant_id: string;
  readonly resource_id: string;
  readonly actor_id: string;
  readonly command_id: string;
  readonly rule_id: string;
  readonly version: number;
  readonly outcome_state: string;
  readonly summary: string;
}

export interface RuleProjectionResult {
  readonly tenant_id: string;
  readonly community_id: string;
  readonly resource_id: string;
  readonly state_version: number;
  readonly resources: readonly RuleResourceWire[];
  readonly rules: readonly RuleDetailWire[];
  readonly sample_events: readonly RuleSampleEventWire[];
  readonly durable_quota_used: number;
  readonly effects_emitted_count: number;
  readonly audit_log: readonly RuleAuditWire[];
  readonly permitted_actions: readonly string[];
}

export interface RuleListItemWire {
  readonly rule_id: string;
  readonly version: number;
  readonly state: RuleLifecycleState | string;
}

export interface RuleListResult {
  readonly items: readonly RuleListItemWire[];
  readonly next_cursor: string | null;
}

export interface RuleOutcomeResult {
  readonly rule_id: string;
  readonly version: number;
  readonly state: RuleLifecycleState | string;
  readonly evaluation: PreviewEvaluationState | string;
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

export async function fetchRuleProjection(
  tenantId: string,
  params?: {
    readonly resourceId?: string;
    readonly ruleId?: string;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<RuleProjectionResult>> {
  const input: Record<string, unknown> = {};
  if (params?.resourceId && params.resourceId.trim().length > 0) {
    input.resource_id = params.resourceId.trim();
  }
  if (params?.ruleId && params.ruleId.trim().length > 0) {
    input.rule_id = params.ruleId.trim();
  }

  return callContract<RuleProjectionResult>(
    "CR-09.rule.projection.v1",
    {
      request_id: newRequestId("req-rule-proj"),
      scope: buildTenantScope(tenantId, params?.resourceId),
      input,
    },
    { mutation: false, signal: params?.signal },
  );
}

export async function listRules(
  tenantId: string,
  params?: {
    readonly resourceId?: string;
    readonly limit?: number;
    readonly cursor?: string | null;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<RuleListResult>> {
  const page: Record<string, unknown> = {
    limit: typeof params?.limit === "number" ? Math.max(1, Math.floor(params.limit)) : 50,
  };
  if (params?.cursor && params.cursor.trim().length > 0) {
    page.cursor = params.cursor.trim();
  }

  return callContract<RuleListResult>(
    "CR-09.rule.list.v1",
    {
      request_id: newRequestId("req-rule-list"),
      scope: buildTenantScope(tenantId, params?.resourceId),
      input: { page },
    },
    { mutation: false, signal: params?.signal },
  );
}

export async function saveRuleDraft(
  tenantId: string,
  params: {
    readonly ruleId: string;
    readonly ruleVersion: number;
    readonly rule: RuleSpec;
    readonly writeMode: RuleWriteMode;
    readonly expectedVersion: number;
    readonly resourceId?: string;
    readonly idempotencyKey?: string;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<RuleOutcomeResult>> {
  const resolvedResourceId = params.resourceId ?? params.rule.resourceId;
  if (params.rule.tenantId !== tenantId || params.rule.resourceId !== resolvedResourceId ||
      params.rule.ruleId !== params.ruleId || params.rule.version !== params.ruleVersion) {
    throw new Error("RULE_DRAFT_SCOPE_MISMATCH");
  }
  const result = await callContract<RuleOutcomeResult>(
    "CR-09.rule.draft.save.v1",
    {
      request_id: newRequestId("req-rule-save"),
      scope: buildTenantScope(tenantId, resolvedResourceId),
      input: {
        rule_id: params.ruleId.trim(),
        rule_version: normalizePositiveVersion(params.ruleVersion),
        rule: params.rule,
        write_mode: params.writeMode,
      },
      idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-rule-save"),
      expected_version: normalizePositiveVersion(params.expectedVersion),
    },
    { mutation: true, signal: params.signal },
  );
  if (result.result.rule_id !== params.ruleId || result.result.version !== params.ruleVersion ||
      result.result.state !== "DRAFT") throw new Error("RULE_DRAFT_RESULT_MISMATCH");
  return result;
}

export async function previewRuleDryRun(
  tenantId: string,
  params: {
    readonly ruleId: string;
    readonly ruleVersion: number;
    readonly sampleEventIds: readonly string[];
    readonly resourceId?: string;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<RuleOutcomeResult>> {
  return callContract<RuleOutcomeResult>(
    "CR-09.rule.preview.v1",
    {
      request_id: newRequestId("req-rule-prev"),
      scope: buildTenantScope(tenantId, params.resourceId),
      input: {
        rule_id: params.ruleId.trim(),
        rule_version: normalizePositiveVersion(params.ruleVersion),
        sample_event_ids: [...params.sampleEventIds],
      },
    },
    { mutation: false, signal: params.signal },
  );
}

export function personalRuleRequest(tenant: string, resource: string, rule: string,
  current: number, source: number) {
  if (!Number.isSafeInteger(current) || current < 1 || !Number.isSafeInteger(source) ||
      source < 1 || source > current || !resource || !rule) throw Error();
  return {
    request_id: newRequestId("req-rule"),
    scope: buildTenantScope(tenant, resource),
    input: { rule_id: rule, rule_version: source },
    idempotency_key: newIdempotencyKey("idem-rule"),
    expected_version: current,
  };
}

export function sendPersonalRule(command: RuleStepUpCommandId,
  request: ReturnType<typeof personalRuleRequest>, proof: string) {
  if (!proof.startsWith("ftc-")) throw Error();
  return callContract<RuleOutcomeResult>(command,
    { ...request, security_references: { proof_id: proof } }, { mutation: true });
}

export async function publishRuleVersion(
  tenantId: string,
  params: {
    readonly ruleId: string;
    readonly ruleVersion: number;
    readonly expectedVersion: number;
    readonly stepUpProofId: string;
    readonly resourceId?: string;
    readonly idempotencyKey?: string;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<RuleOutcomeResult>> {
  const body: Record<string, unknown> = {
    request_id: newRequestId("req-rule-pub"),
    scope: buildTenantScope(tenantId, params.resourceId),
    input: {
      rule_id: params.ruleId.trim(),
      rule_version: normalizePositiveVersion(params.ruleVersion),
    },
    idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-rule-pub"),
    expected_version: normalizePositiveVersion(params.expectedVersion),
  };
  attachStepUpProof(body, params.stepUpProofId);

  return callContract<RuleOutcomeResult>(
    "CR-09.rule.publish.v1",
    body,
    { mutation: true, signal: params.signal },
  );
}

export async function rollbackRuleVersion(
  tenantId: string,
  params: {
    readonly ruleId: string;
    readonly targetVersion: number;
    readonly expectedVersion: number;
    readonly stepUpProofId: string;
    readonly resourceId?: string;
    readonly idempotencyKey?: string;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<RuleOutcomeResult>> {
  const body: Record<string, unknown> = {
    request_id: newRequestId("req-rule-rb"),
    scope: buildTenantScope(tenantId, params.resourceId),
    input: {
      rule_id: params.ruleId.trim(),
      rule_version: normalizePositiveVersion(params.targetVersion),
    },
    idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-rule-rb"),
    expected_version: normalizePositiveVersion(params.expectedVersion),
  };
  attachStepUpProof(body, params.stepUpProofId);

  return callContract<RuleOutcomeResult>(
    "CR-09.rule.rollback.v1",
    body,
    { mutation: true, signal: params.signal },
  );
}

export async function disableRuleVersion(
  tenantId: string,
  params: {
    readonly ruleId: string;
    readonly ruleVersion: number;
    readonly expectedVersion: number;
    readonly stepUpProofId: string;
    readonly resourceId?: string;
    readonly idempotencyKey?: string;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<RuleOutcomeResult>> {
  const body: Record<string, unknown> = {
    request_id: newRequestId("req-rule-dis"),
    scope: buildTenantScope(tenantId, params.resourceId),
    input: {
      rule_id: params.ruleId.trim(),
      rule_version: normalizePositiveVersion(params.ruleVersion),
    },
    idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-rule-dis"),
    expected_version: normalizePositiveVersion(params.expectedVersion),
  };
  attachStepUpProof(body, params.stepUpProofId);

  return callContract<RuleOutcomeResult>(
    "CR-09.rule.disable.v1",
    body,
    { mutation: true, signal: params.signal },
  );
}

/**
 * Executes the full `CR-14.assurance.browser.start.v1` -> `complete.v1` ->
 * `CR-14.assurance.establish.v1` flow in memory and returns the fresh single-use
 * Step-Up `reference_id` (`proof_id`).
 */
export async function mintRuleStepUpProof(
  tenantId: string,
  intentCommandId: RuleStepUpCommandId,
  intentTargetId?: string,
): Promise<string> {
  const scope: ScopeSelector = {
    kind: "TENANT",
    tenant_id: tenantId,
  };
  const intentId = newRequestId("intent-rule");
  const challengeId = newRequestId("chg-rule");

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
