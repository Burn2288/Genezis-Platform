/**
 * DEV-35 S3 Detectors (Anti-Spam, Anti-Profanity, Anti-Flood) & Newcomer/Raid
 * Protection API Client (`CR-18.*` + `CR-14` Step-Up proof minting).
 *
 * Calls `POST /v2/contracts/{child_id}` via `callContract` (`X-Contract-Manifest: 2`,
 * `credentials: "same-origin"`, `X-CSRF-Token` on mutations).
 *
 * Strictly conforms to `#[serde(deny_unknown_fields)]` wire DTOs in
 * `crates/runtime/src/core_ops/detectors/{projection,spam_profanity,flood,protection}.rs`.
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

export type DetectorPolicyKind = "ANTI_SPAM" | "ANTI_PROFANITY";

export type DetectorPolicyLocale = "RU" | "EN";

export type DetectorEvalState = "MATCH" | "NO_MATCH" | "STOPPED";

export type DetectorReviewDecision = "PENDING" | "CONFIRMED" | "FALSE_POSITIVE";

export type ProtectionReasonCode = "MANUAL_RAID" | "NEWCOMER_REVIEW";

export type ProtectionModeState = "INACTIVE" | "ACTIVE" | "STOPPED" | "EXPIRED";

export type ProtectionCoverage = "OBSERVED_ONLY" | "LIMITED";

export type ProtectionStepUpCommandId =
  | "CR-18.protection.start.v1"
  | "CR-18.protection.stop.v1";

export interface DetectorResourceWire {
  resource_id: string;
  name: string;
  resource_type: string;
}

export interface AntiSpamPolicyWire {
  policy_id: string;
  version: number;
  tenant_id: string;
  community_id: string;
  resource_id: string;
  denied_links: string[];
  text_exceptions: string[];
  subject_allowlist: string[];
  action_intent: string;
  updated_at: string;
}

export interface AntiProfanityPolicyWire {
  policy_id: string;
  version: number;
  tenant_id: string;
  community_id: string;
  resource_id: string;
  policy_locale: DetectorPolicyLocale | string;
  prohibited_tokens: string[];
  quoted_context_exempt: boolean;
  action_intent: string;
  updated_at: string;
}

export interface AntiFloodPolicyWire {
  policy_id: string;
  version: number;
  tenant_id: string;
  community_id: string;
  resource_id: string;
  window_ms: number;
  threshold: number;
  max_items: number;
  notice_cooldown_seconds: number;
  updated_at: string;
}

export interface ProtectionPolicyWire {
  policy_id: string;
  version: number;
  tenant_id: string;
  community_id: string;
  resource_id: string;
  default_duration_seconds: number;
  min_duration_seconds: number;
  max_duration_seconds: number;
  max_facts_per_minute: number;
  max_facts_total: number;
  updated_at: string;
}

export interface ProtectionModeWire {
  mode_id: string | null;
  version: number;
  generation: number;
  tenant_id: string;
  community_id: string;
  resource_id: string;
  state: ProtectionModeState | string;
  reason_code: ProtectionReasonCode | string | null;
  coverage: ProtectionCoverage | string;
  activated_at_ms: number | null;
  activated_at: string | null;
  expires_at_ms: number | null;
  expires_at: string | null;
  stopped_at_ms: number | null;
  stopped_at: string | null;
  facts_emitted_total: number;
  facts_emitted_in_minute: number;
  activated_by: string | null;
  stopped_by: string | null;
  effective_expired: boolean;
}

export interface FloodWindowItemWire {
  provider_message_key: string;
  message_text_hash: string;
  first_received_at_ms: number;
  first_received_at: string;
}

export interface FloodWindowWire {
  window_key: string;
  tenant_id: string;
  community_id: string;
  resource_id: string;
  subject_id: string;
  binding_epoch: number;
  watermark_at_ms: number;
  watermark_at: string;
  threshold_active: boolean;
  episode_version: number;
  count: number;
  items: FloodWindowItemWire[];
}

export interface SuppressionStateWire {
  suppression_key: string;
  tenant_id: string;
  community_id: string;
  subject_id: string;
  notice_kind: string;
  last_accepted_at_ms: number | null;
  last_accepted_at: string | null;
  next_eligible_at_ms: number;
  next_eligible_at: string;
  suppressed_count: number;
}

export interface NewcomerEpisodeWire {
  episode_key: string;
  tenant_id: string;
  community_id: string;
  resource_id: string;
  subject_id: string;
  history_known: boolean;
  first_provider_join_event_key: string | null;
  observed_join_at_ms: number | null;
  observed_join_at: string | null;
  newcomer_until_ms: number | null;
  newcomer_until: string | null;
  seen_join_events_count: number;
  last_review_mode_id: string | null;
  last_review_item_id: string | null;
  updated_at_ms: number;
  updated_at: string;
}

export interface DetectorReviewItemWire {
  review_item_id: string;
  version: number;
  tenant_id: string;
  community_id: string;
  resource_id: string;
  subject_id: string;
  source_kind: string;
  policy_id: string;
  policy_locale: DetectorPolicyLocale | string | null;
  matched_token_or_domain: string | null;
  action_intent: string;
  decision: DetectorReviewDecision | string;
  decision_reason: string | null;
  decided_by: string | null;
  created_at_ms: number;
  created_at: string;
  updated_at_ms: number;
  updated_at: string;
}

export interface DetectorAuditWire {
  id: string;
  at_secs: number;
  at: string;
  tenant_id: string;
  resource_id: string;
  actor_id: string;
  command_id: string;
  target_id: string;
  outcome_state: string;
  summary: string;
}

export interface DetectorsPoliciesBundleWire {
  anti_spam: AntiSpamPolicyWire;
  anti_profanity_ru: AntiProfanityPolicyWire;
  anti_profanity_en: AntiProfanityPolicyWire;
  anti_flood: AntiFloodPolicyWire;
  protection: ProtectionPolicyWire;
}

export interface DetectorsProjectionResult {
  tenant_id: string;
  community_id: string;
  resource_id: string;
  state_version: number;
  resources: DetectorResourceWire[];
  policies: DetectorsPoliciesBundleWire;
  protection_mode: ProtectionModeWire;
  protection_history: ProtectionModeWire[];
  flood_windows: FloodWindowWire[];
  suppression_states: SuppressionStateWire[];
  newcomer_episodes: NewcomerEpisodeWire[];
  review_items: DetectorReviewItemWire[];
  audit_log: DetectorAuditWire[];
  permitted_actions: string[];
  non_claim_notice: string;
}

export interface DetectorEvaluateResult {
  evaluation_id: string;
  state: DetectorEvalState | string;
  policy_kind: DetectorPolicyKind | string;
  policy_locale: DetectorPolicyLocale | string | null;
  exemption_reason: string | null;
  matched_rule_id: string;
  matched_token_or_domain: string | null;
  action_intent: string | null;
  review_item_id: string | null;
  state_version: number;
}

export interface FloodObserveResult {
  fact_id: string;
  fact_kind: string;
  count: number;
  threshold: number;
  window_ms: number;
  window_start_exclusive_ms: number;
  watermark_at_ms: number;
  episode_version: number;
  dedup_hit: boolean;
  notification_eligible: boolean;
  next_eligible_at_ms: number | null;
  review_item_id: string | null;
  review_created: boolean;
  state_version: number;
}

export interface ProtectionStartResult {
  mode_id: string;
  version: number;
  generation: number;
  state: ProtectionModeState | string;
  reason_code: ProtectionReasonCode | string;
  coverage: ProtectionCoverage | string;
  activated_at_ms: number;
  expires_at_ms: number;
  state_version: number;
}

export interface ProtectionStopResult {
  mode_id: string;
  version: number;
  generation: number;
  state: ProtectionModeState | string;
  stopped_at_ms: number;
  already_terminal: boolean;
  state_version: number;
}

export interface ProtectionObserveJoinResult {
  outcome: string;
  mode_id: string | null;
  mode_state: ProtectionModeState | string;
  mode_coverage: ProtectionCoverage | string;
  observed_join_at_ms: number | null;
  newcomer_until_ms: number | null;
  notification_eligible: boolean;
  next_eligible_at_ms: number | null;
  review_item_id: string | null;
  review_created: boolean;
  state_version: number;
}

export interface DetectorPolicyUpdateResult {
  policy_id: string;
  policy_kind: DetectorPolicyKind | string;
  version: number;
  state_version: number;
}

export interface DetectorReviewDecideResult {
  review_item_id: string;
  decision: "CONFIRMED" | "FALSE_POSITIVE" | string;
  version: number;
  subject_allowlisted: boolean;
  state_version: number;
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

export async function fetchDetectorsProjection(
  tenantId: string,
  params?: {
    readonly resourceId?: string;
    readonly subjectId?: string;
    readonly nowMs?: number;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<DetectorsProjectionResult>> {
  const input: Record<string, unknown> = {};
  if (params?.resourceId && params.resourceId.trim().length > 0) {
    input.resource_id = params.resourceId.trim();
  }
  if (params?.subjectId && params.subjectId.trim().length > 0) {
    input.subject_id = params.subjectId.trim();
  }
  if (typeof params?.nowMs === "number" && Number.isFinite(params.nowMs)) {
    input.now_ms = Math.floor(params.nowMs);
  }

  return callContract<DetectorsProjectionResult>(
    "CR-18.detectors.projection.v1",
    {
      request_id: newRequestId("req-det-proj"),
      scope: buildTenantScope(tenantId, params?.resourceId),
      input,
    },
    { mutation: false, signal: params?.signal },
  );
}

export async function evaluateDetectorRule(
  tenantId: string,
  params: {
    readonly policyKind: DetectorPolicyKind;
    readonly policyLocale?: DetectorPolicyLocale;
    readonly resourceId: string;
    readonly subjectId: string;
    readonly eventId: string;
    readonly messageText: string;
    readonly hasLink?: boolean;
    readonly contextExempt?: boolean;
    readonly nowMs: number;
    readonly expectedVersion: number;
    readonly idempotencyKey?: string;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<DetectorEvaluateResult>> {
  const cleanResourceId = params.resourceId.trim();
  const input: Record<string, unknown> = {
    policy_kind: params.policyKind,
    resource_id: cleanResourceId,
    subject_id: params.subjectId.trim(),
    event_id: params.eventId.trim(),
    message_text: params.messageText,
    now_ms: Math.floor(params.nowMs),
  };
  if (params.policyKind === "ANTI_PROFANITY" && params.policyLocale) {
    input.policy_locale = params.policyLocale;
  }
  if (typeof params.hasLink === "boolean") {
    input.has_link = params.hasLink;
  }
  if (typeof params.contextExempt === "boolean") {
    input.context_exempt = params.contextExempt;
  }

  return callContract<DetectorEvaluateResult>(
    "CR-18.rule.evaluate.v1",
    {
      request_id: newRequestId("req-det-eval"),
      scope: buildTenantScope(tenantId, cleanResourceId),
      input,
      idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-det-eval"),
      expected_version: normalizePositiveVersion(params.expectedVersion),
    },
    { mutation: true, signal: params.signal },
  );
}

export async function observeFloodMessage(
  tenantId: string,
  params: {
    readonly resourceId: string;
    readonly subjectId: string;
    readonly providerMessageKey: string;
    readonly messageText: string;
    readonly isEdit: boolean;
    readonly observedAtMs: number;
    readonly expectedVersion: number;
    readonly idempotencyKey?: string;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<FloodObserveResult>> {
  const cleanResourceId = params.resourceId.trim();
  return callContract<FloodObserveResult>(
    "CR-18.flood.observe.v1",
    {
      request_id: newRequestId("req-det-flood"),
      scope: buildTenantScope(tenantId, cleanResourceId),
      input: {
        resource_id: cleanResourceId,
        subject_id: params.subjectId.trim(),
        provider_message_key: params.providerMessageKey.trim(),
        message_text: params.messageText,
        is_edit: params.isEdit,
        observed_at_ms: Math.floor(params.observedAtMs),
      },
      idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-det-flood"),
      expected_version: normalizePositiveVersion(params.expectedVersion),
    },
    { mutation: true, signal: params.signal },
  );
}

export async function startProtectionMode(
  tenantId: string,
  params: {
    readonly resourceId: string;
    readonly durationSeconds: number;
    readonly reasonCode: ProtectionReasonCode;
    readonly activatedAtMs: number;
    readonly expectedVersion: number;
    readonly stepUpProofId: string;
    readonly idempotencyKey?: string;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<ProtectionStartResult>> {
  const cleanResourceId = params.resourceId.trim();
  const body: Record<string, unknown> = {
    request_id: newRequestId("req-prot-start"),
    scope: buildTenantScope(tenantId, cleanResourceId),
    input: {
      resource_id: cleanResourceId,
      duration_seconds: Math.floor(params.durationSeconds),
      reason_code: params.reasonCode,
      activated_at_ms: Math.floor(params.activatedAtMs),
    },
    idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-prot-start"),
    expected_version: normalizePositiveVersion(params.expectedVersion),
  };
  attachStepUpProof(body, params.stepUpProofId);

  return callContract<ProtectionStartResult>(
    "CR-18.protection.start.v1",
    body,
    { mutation: true, signal: params.signal },
  );
}

export async function stopProtectionMode(
  tenantId: string,
  params: {
    readonly resourceId: string;
    readonly modeId: string;
    readonly stoppedAtMs: number;
    readonly expectedVersion: number;
    readonly stepUpProofId: string;
    readonly idempotencyKey?: string;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<ProtectionStopResult>> {
  const cleanResourceId = params.resourceId.trim();
  const body: Record<string, unknown> = {
    request_id: newRequestId("req-prot-stop"),
    scope: buildTenantScope(tenantId, cleanResourceId),
    input: {
      resource_id: cleanResourceId,
      mode_id: params.modeId.trim(),
      stopped_at_ms: Math.floor(params.stoppedAtMs),
    },
    idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-prot-stop"),
    expected_version: normalizePositiveVersion(params.expectedVersion),
  };
  attachStepUpProof(body, params.stepUpProofId);

  return callContract<ProtectionStopResult>(
    "CR-18.protection.stop.v1",
    body,
    { mutation: true, signal: params.signal },
  );
}

export async function observeProtectionJoin(
  tenantId: string,
  params: {
    readonly resourceId: string;
    readonly subjectId: string;
    readonly providerJoinEventKey?: string | null;
    readonly historyKnown: boolean;
    readonly observedJoinAtMs?: number | null;
    readonly nowMs: number;
    readonly expectedVersion: number;
    readonly idempotencyKey?: string;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<ProtectionObserveJoinResult>> {
  const cleanResourceId = params.resourceId.trim();
  const input: Record<string, unknown> = {
    resource_id: cleanResourceId,
    subject_id: params.subjectId.trim(),
    history_known: params.historyKnown,
    now_ms: Math.floor(params.nowMs),
  };
  if (params.providerJoinEventKey && params.providerJoinEventKey.trim().length > 0) {
    input.provider_join_event_key = params.providerJoinEventKey.trim();
  }
  if (
    params.historyKnown &&
    typeof params.observedJoinAtMs === "number" &&
    Number.isFinite(params.observedJoinAtMs)
  ) {
    input.observed_join_at_ms = Math.floor(params.observedJoinAtMs);
  }

  return callContract<ProtectionObserveJoinResult>(
    "CR-18.protection.observe_join.v1",
    {
      request_id: newRequestId("req-prot-join"),
      scope: buildTenantScope(tenantId, cleanResourceId),
      input,
      idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-prot-join"),
      expected_version: normalizePositiveVersion(params.expectedVersion),
    },
    { mutation: true, signal: params.signal },
  );
}

export async function updateDetectorPolicy(
  tenantId: string,
  params: {
    readonly resourceId: string;
    readonly policyKind: DetectorPolicyKind;
    readonly policyLocale?: DetectorPolicyLocale;
    readonly addAllowlistSubject?: string;
    readonly addTextException?: string;
    readonly addDeniedToken?: string;
    readonly quotedContextExempt?: boolean;
    readonly expectedVersion: number;
    readonly idempotencyKey?: string;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<DetectorPolicyUpdateResult>> {
  const cleanResourceId = params.resourceId.trim();
  const input: Record<string, unknown> = {
    resource_id: cleanResourceId,
    policy_kind: params.policyKind,
  };
  if (params.policyKind === "ANTI_PROFANITY" && params.policyLocale) {
    input.policy_locale = params.policyLocale;
  }
  if (params.addAllowlistSubject && params.addAllowlistSubject.trim().length > 0) {
    input.add_allowlist_subject = params.addAllowlistSubject.trim();
  }
  if (params.addTextException && params.addTextException.trim().length > 0) {
    input.add_text_exception = params.addTextException.trim();
  }
  if (params.addDeniedToken && params.addDeniedToken.trim().length > 0) {
    input.add_denied_token = params.addDeniedToken.trim();
  }
  if (typeof params.quotedContextExempt === "boolean") {
    input.quoted_context_exempt = params.quotedContextExempt;
  }

  return callContract<DetectorPolicyUpdateResult>(
    "CR-18.detectors.policy.update.v1",
    {
      request_id: newRequestId("req-det-pol"),
      scope: buildTenantScope(tenantId, cleanResourceId),
      input,
      idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-det-pol"),
      expected_version: normalizePositiveVersion(params.expectedVersion),
    },
    { mutation: true, signal: params.signal },
  );
}

export async function decideDetectorReview(
  tenantId: string,
  params: {
    readonly reviewItemId: string;
    readonly decision: "CONFIRMED" | "FALSE_POSITIVE";
    readonly reason: string;
    readonly addSubjectException?: boolean;
    readonly expectedVersion: number;
    readonly resourceId?: string;
    readonly idempotencyKey?: string;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<DetectorReviewDecideResult>> {
  const input: Record<string, unknown> = {
    review_item_id: params.reviewItemId.trim(),
    decision: params.decision,
    reason: params.reason.trim(),
  };
  if (typeof params.addSubjectException === "boolean") {
    input.add_subject_exception = params.addSubjectException;
  }

  return callContract<DetectorReviewDecideResult>(
    "CR-18.detectors.review.decide.v1",
    {
      request_id: newRequestId("req-det-rev"),
      scope: buildTenantScope(tenantId, params.resourceId),
      input,
      idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-det-rev"),
      expected_version: normalizePositiveVersion(params.expectedVersion),
    },
    { mutation: true, signal: params.signal },
  );
}

/**
 * Executes the in-memory `CR-14.assurance.browser.start.v1` -> `complete.v1` ->
 * `CR-14.assurance.establish.v1` flow and returns a fresh single-use `reference_id`.
 */
export async function mintProtectionStepUpProof(
  tenantId: string,
  intentCommandId: ProtectionStepUpCommandId,
  intentTargetId?: string,
): Promise<string> {
  const scope: ScopeSelector = {
    kind: "TENANT",
    tenant_id: tenantId,
  };
  const intentId = newRequestId("intent-prot");
  const challengeId = newRequestId("chg-prot");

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
