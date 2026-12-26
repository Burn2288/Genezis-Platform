/**
 * DEV-32 S3 Existing Member Migration (`FC-ENTRY-MIGRATION`) API Client.
 *
 * Calls `POST /v2/contracts/{child_id}` via `callContract` (`X-Contract-Manifest: 2`,
 * `credentials: "same-origin"`, `X-CSRF-Token` on mutation contracts).
 *
 * Strictly conforms to Frozen D2 `#[serde(deny_unknown_fields)]` schemas in
 * `crates/runtime/src/core_ops/migration/{mod.rs, planner.rs, reader.rs, lifecycle.rs, executor.rs}`:
 * - `CR-06.migration.plan.v1` (`PREVIEW` omits `idempotency_key`/`expected_version`/`security_references`,
 *   while still sending `mutation: true` for CSRF because `is_dev32_mutation_contract` includes `plan.v1`;
 *   `COMMIT` requires `idempotency_key`, `expected_version >= 1`, and `security_references.proof_id`).
 * - `CR-06.migration.{start,pause,resume,cancel,finish}.v1` require `idempotency_key`,
 *   `expected_version >= 1`, and `security_references.proof_id`.
 * - `CR-06.migration.step.v1` requires `idempotency_key` and `expected_version >= 1` (no Step-Up).
 * - `CR-06.migration.{read,projection}.v1` are read contracts (`mutation: false`).
 */
import {
  callContract,
  newIdempotencyKey,
  newRequestId,
} from "./client";
import { prepareDevice, bindDevice, confirmDevice, proveDevice } from "./ftConnection";
import type { ContractEnvelope } from "./types";

export type MigrationPlanState =
  | "DRAFT"
  | "RUNNING"
  | "PAUSED"
  | "COMPLETED"
  | "CANCELLED"
  | "EXPIRED";

export type MigrationPhase = "NOTICE" | "GRACE" | "ENFORCING" | "CLEANUP";

export type MigrationCoverageKind = "OBSERVED_SUBSET" | "DECLARED_COHORT";

export type MigrationCoverageState = "PARTIAL" | "UNKNOWN";

export type CandidateVerificationState =
  | "VERIFIED_ELIGIBLE"
  | "EXCLUDED_OR_EXEMPT"
  | "UNVERIFIED_UNKNOWN";

export type MigrationStartIntent = "ACTIVATE" | "AUTHORIZE_ENFORCEMENT";

export type MigrationPreviewForIntent =
  | "ACTIVATE"
  | "AUTHORIZE_ENFORCEMENT"
  | "RESUME";

export type MigrationStepOutcome = "UNKNOWN" | "CONFIRMED" | "FAILED";

export interface MigrationPlanPreviewResult {
  readonly intent: "PREVIEW";
  readonly preview_token: string;
  readonly valid_until: string;
  readonly eligibility_watermark: string;
  readonly coverage_state: MigrationCoverageState | string;
  readonly eligible_count: number;
  readonly excluded_count: number;
  readonly unverified_count: number;
  readonly unknown_count: number | null;
  readonly binding_epoch: number;
  readonly entry_policy_revision: number;
}

export interface MigrationPlanCommitResult {
  readonly intent: "COMMIT";
  readonly migration_id: string;
  readonly version: number;
  readonly state: MigrationPlanState | string;
  readonly cohort_snapshot_id: string;
  readonly known_count: number;
  readonly unknown_count: number | null;
}

export interface MigrationStartResult {
  readonly migration_id: string;
  readonly version: number;
  readonly state: MigrationPlanState | string;
  readonly enforcement_authorized: boolean;
  readonly enforcement_receipt_id: string | null;
}

export interface MigrationPauseResult {
  readonly migration_id: string;
  readonly version: number;
  readonly state: MigrationPlanState | string;
}

export interface MigrationResumeResult {
  readonly migration_id: string;
  readonly version: number;
  readonly state: MigrationPlanState | string;
  readonly enforcement_authorized: boolean;
  readonly enforcement_receipt_id: string | null;
}

export interface MigrationTerminalResult {
  readonly migration_id: string;
  readonly version: number;
  readonly state: MigrationPlanState | string;
}

export interface MigrationStepResult {
  readonly migration_id: string;
  readonly version: number;
  readonly phase: MigrationPhase | string | null;
  readonly last_committed_ordinal: number;
  readonly processed_cohort_ids: readonly string[];
  readonly created_operation_ids: readonly string[];
  readonly completed_count: number;
  readonly pending_count: number;
  readonly failed_count: number;
  readonly unknown_operations_count: number;
}

export interface MigrationReadPreviewToken {
  readonly intent: MigrationPreviewForIntent | string;
  readonly preview_token: string;
  readonly valid_until: string;
  readonly plan_version: number;
  readonly eligibility_watermark: string;
}

export interface MigrationReadCohortItem {
  readonly cohort_id: string;
  readonly state: string;
  readonly operation_id: string | null;
}

export interface MigrationReadResult {
  readonly migration_id: string;
  readonly version: number;
  readonly state: MigrationPlanState | string;
  readonly coverage_kind: MigrationCoverageKind | string;
  readonly known_count: number;
  readonly unknown_count: number | null;
  readonly notice_at: string;
  readonly grace_until: string;
  readonly completed_count: number;
  readonly pending_count: number;
  readonly failed_count: number;
  readonly last_committed_ordinal: number;
  readonly items: readonly MigrationReadCohortItem[];
  readonly next_cursor: string | null;
  readonly resource_id: string;
  readonly phase: MigrationPhase | string | null;
  readonly coverage_state: MigrationCoverageState | string;
  readonly observed_as_of: string;
  readonly deadline_at: string;
  readonly progress_watermark: number;
  readonly enforcement_authorized: boolean;
  readonly next_actions: readonly string[];
  readonly preview: MigrationReadPreviewToken | null;
}

export interface MigrationResourceProjection {
  readonly resource_id: string;
  readonly tenant_id: string;
  readonly community_id: string;
  readonly resource_kind: string;
  readonly candidate_count: number;
  readonly verified_count: number;
  readonly excluded_count: number;
  readonly unverified_count: number;
}

export interface MigrationCandidateProjection {
  readonly candidate_id: string;
  readonly tenant_id: string;
  readonly community_id: string;
  readonly resource_id: string;
  readonly subject_id: string;
  readonly display_label: string;
  readonly verification: CandidateVerificationState | string;
  readonly excluded_reason: string | null;
  readonly exempt_reason: string | null;
  readonly source_observation_id: string | null;
  readonly eligible: boolean;
  readonly observed_at: string;
}

export interface MigrationPlanListItem {
  readonly migration_id: string;
  readonly version: number;
  readonly tenant_id: string;
  readonly community_id: string;
  readonly resource_id: string;
  readonly state: MigrationPlanState | string;
  readonly phase: MigrationPhase | string | null;
  readonly coverage_kind: MigrationCoverageKind | string;
  readonly coverage_state: MigrationCoverageState | string;
  readonly known_count: number;
  readonly unknown_count: number | null;
  readonly completed_count: number;
  readonly pending_count: number;
  readonly failed_count: number;
  readonly last_committed_ordinal: number;
  readonly progress_watermark: number;
  readonly enforcement_authorized: boolean;
  readonly enforcement_receipt_id: string | null;
  readonly notice_at: string;
  readonly grace_until: string;
  readonly deadline_at: string;
  readonly observed_as_of: string;
  readonly instruction_ru: string;
  readonly instruction_en: string;
  readonly finish_reason: string | null;
  readonly next_actions: readonly string[];
  readonly created_at: string;
  readonly updated_at: string;
}

export interface MigrationCohortDetailItem {
  readonly cohort_id: string;
  readonly snapshot_ordinal: number;
  readonly subject_id: string;
  readonly source_observation_id: string | null;
  readonly state: string;
  readonly operation_id: string | null;
  readonly operation_state: string | null;
  readonly external_observation: string;
  readonly last_error: string | null;
  readonly updated_at: string;
}

export interface MigrationCoverageSummary {
  readonly total_candidates: number;
  readonly verified_count: number;
  readonly excluded_count: number;
  readonly unverified_count: number;
  readonly coverage_state: MigrationCoverageState | string;
}

export interface MigrationProjectionResult {
  readonly tenant_id: string;
  readonly community_id: string;
  readonly resources: readonly MigrationResourceProjection[];
  readonly candidates: readonly MigrationCandidateProjection[];
  readonly plans: readonly MigrationPlanListItem[];
  readonly active_plan: MigrationReadResult | null;
  readonly cohort_items: readonly MigrationCohortDetailItem[];
  readonly coverage_summary: MigrationCoverageSummary;
  readonly permitted_actions: readonly string[];
  readonly metadata: {
    readonly TELEGRAM_LIVE_GUI_NOT_RUN: boolean;
  };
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
  stepUpProofId?: string,
): void {
  const trimmed = stepUpProofId?.trim() ?? "";
  if (trimmed.length > 0) {
    body.security_references = {
      proof_id: trimmed,
    };
  }
}

export async function fetchMigrationProjection(
  tenantId: string,
  opts?: {
    readonly communityId?: string;
    readonly migrationId?: string;
    readonly resourceId?: string;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<MigrationProjectionResult>> {
  const input: Record<string, unknown> = {};
  if (opts?.communityId && opts.communityId.trim().length > 0) {
    input.community_id = opts.communityId.trim();
  }
  if (opts?.migrationId && opts.migrationId.trim().length > 0) {
    input.migration_id = opts.migrationId.trim();
  }
  if (opts?.resourceId && opts.resourceId.trim().length > 0) {
    input.resource_id = opts.resourceId.trim();
  }

  return callContract<MigrationProjectionResult>(
    "CR-06.migration.projection.v1",
    {
      request_id: newRequestId("req-mig-proj"),
      scope: buildTenantScope(tenantId, opts?.resourceId),
      input,
    },
    { mutation: false, signal: opts?.signal },
  );
}

export async function readMigration(
  tenantId: string,
  migrationId: string,
  opts?: {
    readonly previewFor?: MigrationPreviewForIntent;
    readonly limit?: number;
    readonly cursor?: string;
    readonly resourceId?: string;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<MigrationReadResult>> {
  const input: Record<string, unknown> = {
    migration_id: migrationId.trim(),
  };
  const page: Record<string, unknown> = {};
  if (typeof opts?.limit === "number") {
    page.limit = opts.limit;
  }
  if (opts?.cursor && opts.cursor.trim().length > 0) {
    page.cursor = opts.cursor.trim();
  }
  if (Object.keys(page).length > 0) {
    input.page = page;
  }
  if (opts?.previewFor) {
    input.preview_for = opts.previewFor;
  }

  return callContract<MigrationReadResult>(
    "CR-06.migration.read.v1",
    {
      request_id: newRequestId("req-mig-read"),
      scope: buildTenantScope(tenantId, opts?.resourceId),
      input,
    },
    { mutation: false, signal: opts?.signal },
  );
}

/**
 * `CR-06.migration.plan.v1` (`PREVIEW`).
 * Strictly omits `idempotency_key`, `expected_version`, and `security_references`
 * from the JSON payload per Frozen D2 `deny_unknown_fields`, while setting
 * `mutation: true` so `X-CSRF-Token` is sent (`is_dev32_mutation_contract`).
 */
export async function previewMigrationPlan(
  tenantId: string,
  params: {
    readonly resourceId: string;
    readonly subjectSelectors: readonly string[];
    readonly noticeAt: string;
    readonly deadlineAt: string;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<MigrationPlanPreviewResult>> {
  return callContract<MigrationPlanPreviewResult>(
    "CR-06.migration.plan.v1",
    {
      request_id: newRequestId("req-mig-prev"),
      scope: buildTenantScope(tenantId),
      input: {
        intent: "PREVIEW",
        resource_id: params.resourceId.trim(),
        subject_selectors: [...params.subjectSelectors],
        notice_at: params.noticeAt.trim(),
        deadline_at: params.deadlineAt.trim(),
      },
    },
    { mutation: true, signal: params.signal },
  );
}

export type MigrationDevice = { subjectId: string; confirmEnrollment: () => boolean };

// Freeze the request once, including request_id and idempotency_key. Only
// security_references is added between the signed challenge and submission.
async function authorizeMigration(
  tenant: string, command: string, body: Record<string, unknown>,
  source: string | MigrationDevice, signal?: AbortSignal,
) {
  if (typeof source === "string") {
    attachStepUpProof(body, source);
    return;
  }
  const device = await prepareDevice(source.subjectId, tenant);
  signal?.throwIfAborted();
  const { challenge, expires, enrolling } = await confirmDevice(device, command, body);
  signal?.throwIfAborted();
  if (enrolling) {
    if (!source.confirmEnrollment() || Date.now() >= expires) throw new Error("DEVICE_NOT_BOUND");
    await bindDevice(device);
    signal?.throwIfAborted();
  }
  const proof = await proveDevice(device, command, body, challenge, expires, () => !signal?.aborted);
  signal?.throwIfAborted();
  if (!proof.startsWith("ftc-") || Date.now() >= expires) throw new Error("INVALID_DEVICE_PROOF");
  attachStepUpProof(body, proof);
}

export async function commitMigrationPlan(
  tenantId: string,
  params: {
    readonly resourceId: string;
    readonly subjectSelectors: readonly string[];
    readonly noticeAt: string;
    readonly deadlineAt: string;
    readonly previewToken: string;
    readonly instructionRu: string;
    readonly instructionEn: string;
    readonly expectedVersion: number;
    readonly stepUpProofId: string | MigrationDevice;
    readonly idempotencyKey?: string;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<MigrationPlanCommitResult>> {
  const body: Record<string, unknown> = {
    request_id: newRequestId("req-mig-commit"),
    scope: buildTenantScope(tenantId),
    input: {
      intent: "COMMIT",
      resource_id: params.resourceId.trim(),
      subject_selectors: [...params.subjectSelectors],
      notice_at: params.noticeAt.trim(),
      deadline_at: params.deadlineAt.trim(),
      preview_token: params.previewToken.trim(),
      instruction: {
        ru: params.instructionRu.trim(),
        en: params.instructionEn.trim(),
      },
    },
    idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-mig-commit"),
    expected_version: normalizePositiveVersion(params.expectedVersion),
  };
  await authorizeMigration(tenantId, "CR-06.migration.plan.v1", body, params.stepUpProofId, params.signal);

  return callContract<MigrationPlanCommitResult>(
    "CR-06.migration.plan.v1",
    body,
    { mutation: true, signal: params.signal },
  );
}

export async function startMigration(
  tenantId: string,
  params: {
    readonly migrationId: string;
    readonly intent: MigrationStartIntent;
    readonly previewToken: string;
    readonly expectedVersion: number;
    readonly stepUpProofId: string | MigrationDevice;
    readonly idempotencyKey?: string;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<MigrationStartResult>> {
  const body: Record<string, unknown> = {
    request_id: newRequestId("req-mig-start"),
    scope: buildTenantScope(tenantId),
    input: {
      intent: params.intent,
      migration_id: params.migrationId.trim(),
      preview_token: params.previewToken.trim(),
    },
    idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-mig-start"),
    expected_version: normalizePositiveVersion(params.expectedVersion),
  };
  await authorizeMigration(tenantId, "CR-06.migration.start.v1", body, params.stepUpProofId, params.signal);

  return callContract<MigrationStartResult>(
    "CR-06.migration.start.v1",
    body,
    { mutation: true, signal: params.signal },
  );
}

export async function pauseMigration(
  tenantId: string,
  params: {
    readonly migrationId: string;
    readonly expectedVersion: number;
    readonly stepUpProofId: string | MigrationDevice;
    readonly idempotencyKey?: string;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<MigrationPauseResult>> {
  const body: Record<string, unknown> = {
    request_id: newRequestId("req-mig-pause"),
    scope: buildTenantScope(tenantId),
    input: {
      migration_id: params.migrationId.trim(),
    },
    idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-mig-pause"),
    expected_version: normalizePositiveVersion(params.expectedVersion),
  };
  await authorizeMigration(tenantId, "CR-06.migration.pause.v1", body, params.stepUpProofId, params.signal);

  return callContract<MigrationPauseResult>(
    "CR-06.migration.pause.v1",
    body,
    { mutation: true, signal: params.signal },
  );
}

export async function resumeMigration(
  tenantId: string,
  params: {
    readonly migrationId: string;
    readonly previewToken: string;
    readonly expectedVersion: number;
    readonly stepUpProofId: string | MigrationDevice;
    readonly idempotencyKey?: string;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<MigrationResumeResult>> {
  const body: Record<string, unknown> = {
    request_id: newRequestId("req-mig-resume"),
    scope: buildTenantScope(tenantId),
    input: {
      migration_id: params.migrationId.trim(),
      preview_token: params.previewToken.trim(),
    },
    idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-mig-resume"),
    expected_version: normalizePositiveVersion(params.expectedVersion),
  };
  await authorizeMigration(tenantId, "CR-06.migration.resume.v1", body, params.stepUpProofId, params.signal);

  return callContract<MigrationResumeResult>(
    "CR-06.migration.resume.v1",
    body,
    { mutation: true, signal: params.signal },
  );
}

export async function cancelMigration(
  tenantId: string,
  params: {
    readonly migrationId: string;
    readonly reasonCode: string;
    readonly expectedVersion: number;
    readonly stepUpProofId: string | MigrationDevice;
    readonly idempotencyKey?: string;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<MigrationTerminalResult>> {
  const body: Record<string, unknown> = {
    request_id: newRequestId("req-mig-cancel"),
    scope: buildTenantScope(tenantId),
    input: {
      migration_id: params.migrationId.trim(),
      reason_code: params.reasonCode.trim(),
    },
    idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-mig-cancel"),
    expected_version: normalizePositiveVersion(params.expectedVersion),
  };
  await authorizeMigration(tenantId, "CR-06.migration.cancel.v1", body, params.stepUpProofId, params.signal);

  return callContract<MigrationTerminalResult>(
    "CR-06.migration.cancel.v1",
    body,
    { mutation: true, signal: params.signal },
  );
}

export async function finishMigration(
  tenantId: string,
  params: {
    readonly migrationId: string;
    readonly reasonCode: string;
    readonly expectedVersion: number;
    readonly stepUpProofId: string | MigrationDevice;
    readonly idempotencyKey?: string;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<MigrationTerminalResult>> {
  const body: Record<string, unknown> = {
    request_id: newRequestId("req-mig-finish"),
    scope: buildTenantScope(tenantId),
    input: {
      migration_id: params.migrationId.trim(),
      reason_code: params.reasonCode.trim(),
    },
    idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-mig-finish"),
    expected_version: normalizePositiveVersion(params.expectedVersion),
  };
  await authorizeMigration(tenantId, "CR-06.migration.finish.v1", body, params.stepUpProofId, params.signal);

  return callContract<MigrationTerminalResult>(
    "CR-06.migration.finish.v1",
    body,
    { mutation: true, signal: params.signal },
  );
}

export async function stepMigration(
  tenantId: string,
  params: {
    readonly migrationId: string;
    readonly expectedVersion: number;
    readonly batchSize?: number;
    readonly advancePhase?: MigrationPhase;
    readonly simulateOutcome?: MigrationStepOutcome;
    readonly idempotencyKey?: string;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<MigrationStepResult>> {
  const input: Record<string, unknown> = {
    migration_id: params.migrationId.trim(),
  };
  if (typeof params.batchSize === "number" && params.batchSize >= 1) {
    input.batch_size = Math.floor(params.batchSize);
  }
  if (params.advancePhase) {
    input.advance_phase = params.advancePhase;
  }
  if (params.simulateOutcome) {
    input.simulate_outcome = params.simulateOutcome;
  }

  return callContract<MigrationStepResult>(
    "CR-06.migration.step.v1",
    {
      request_id: newRequestId("req-mig-step"),
      scope: buildTenantScope(tenantId),
      input,
      idempotency_key: params.idempotencyKey ?? newIdempotencyKey("idem-mig-step"),
      expected_version: normalizePositiveVersion(params.expectedVersion),
    },
    { mutation: true, signal: params.signal },
  );
}

/** Bind activation/resumption to the exact plan the operator reviewed. */
export async function transitionMigration(
  tenant: string, plan: MigrationPlanListItem, action: "ACTIVATE" | "PAUSE" | "RESUME" | "CANCEL" | "FINISH",
  stepUpProofId: MigrationDevice, signal: AbortSignal,
) {
  const params = { migrationId: plan.migration_id, expectedVersion: plan.version, stepUpProofId, signal };
  if (!stepUpProofId.subjectId.trim() || !plan.next_actions.includes(action) || tenant !== plan.tenant_id)
    throw new Error("INVALID_ACTION");
  if (action === "PAUSE") return pauseMigration(tenant, params);
  if (action === "FINISH") return finishMigration(tenant, { ...params, reasonCode: "COHORT_REVIEW_COMPLETE" });
  if (action === "CANCEL") return cancelMigration(tenant, { ...params, reasonCode: "OPERATOR_ABORT" });
  const { result } = await readMigration(tenant, plan.migration_id, {
    resourceId: plan.resource_id, previewFor: action, signal,
  });
  const preview = result.preview;
  if (result.migration_id !== plan.migration_id || result.resource_id !== plan.resource_id ||
      result.version !== plan.version || result.state !== plan.state || !result.next_actions.includes(action) ||
      preview?.intent !== action || preview.plan_version !== plan.version || !preview.preview_token.trim() ||
      !(Date.parse(preview.valid_until) > Date.now())) throw new Error("STALE_MIGRATION");
  const fresh = { ...params, previewToken: preview.preview_token };
  return action === "ACTIVATE" ? startMigration(tenant, { ...fresh, intent: action }) : resumeMigration(tenant, fresh);
}
