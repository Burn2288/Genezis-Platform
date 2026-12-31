/**
 * DEV-28 Wave 3 (S8): Typed Traffic Sources & Cohort Analytics API client.
 *
 * Calls BOTH:
 * - `CR-05.analytics.read.v1` (strictly closed Frozen D2 schema request/response)
 * - `CR-04.onboarding.projection.v1` (`view: "ANALYTICS"`, extended coverage,
 *   discrepancy, reentry, suppression policy, and watermark metadata)
 *
 * Security invariants:
 * - Strictly read-only (`mutation: false`) via `callContract`.
 * - Zero secrets, cookies, or personal answers persisted in client storage.
 */
import { callContract, isApiError, newRequestId } from "./client";
import type { ApiError, ContractEnvelope, ScopeSelector } from "./types";

export type AnalyticsPeriodPreset =
  | "cohort_24h"
  | "last_7d"
  | "last_30d"
  | "empty_past";

export interface AnalyticsPageInput {
  readonly limit?: number;
  readonly cursor?: string;
}

export interface AnalyticsWindow {
  readonly from: string;
  readonly to: string;
  readonly as_of: string;
}

export interface AnalyticsSourceGroup {
  readonly form_id: string;
  readonly form_version: number;
  readonly choice_id: string | null;
  readonly choice_label: string | null;
  readonly campaign_id: string | null;
  readonly campaign_revision: number | null;
  readonly completed_count: number;
  readonly unknown_count: number;
  readonly suppressed: boolean;
  readonly meaning_source: string;
}

export interface AnalyticsReadResult {
  readonly eligible_count: number;
  readonly answered_count: number;
  readonly unknown_count: number;
  readonly suppressed: boolean;
  readonly coverage_start: string;
  readonly as_of?: string;
  readonly population: string;
  readonly snapshot_watermark?: string;
  readonly source_groups?: readonly AnalyticsSourceGroup[];
  readonly next_cursor?: string | null;
  readonly coverage_complete?: boolean;
  readonly read_at?: string;
}

export interface AnalyticsRateMetric {
  readonly numerator: number;
  readonly denominator: number;
  readonly suppressed: boolean;
}

export interface AnalyticsDiscrepancyMetric {
  readonly numerator: number;
  readonly denominator: number;
  readonly excluded_non_comparable_count: number;
  readonly suppressed: boolean;
}

export interface AnalyticsSuppressionPolicy {
  readonly enabled: boolean;
  readonly min_group_size: number;
  readonly synthetic_policy: boolean;
}

export interface AnalyticsProjectionPayload {
  readonly campaign_touches?: {
    readonly suppressed: boolean;
    readonly rows: readonly {
      readonly kind: "FIRST" | "REENTRY";
      readonly campaign_id: string | null;
      readonly revision: number | null;
      readonly people: number;
    }[];
  } | null;
  readonly admissions?: {
    readonly submitted?: number | null;
    readonly new_members: number | null;
    readonly approved: number | null;
    readonly declined: number | null;
  } | null;
  readonly tenant_id: string;
  readonly community_id: string | null;
  readonly population: string;
  readonly coverage_start: string;
  readonly coverage_end: string;
  readonly as_of: string;
  readonly snapshot_watermark: string;
  readonly read_at: string;
  readonly coverage_complete: boolean;
  readonly eligible_count: number;
  readonly answered_count: number;
  readonly unknown_count: number;
  readonly suppressed: boolean;
  readonly source_groups: readonly AnalyticsSourceGroup[];
  readonly next_cursor: string | null;
  readonly observed_coverage: AnalyticsRateMetric;
  readonly campaign_coverage: AnalyticsRateMetric;
  readonly discrepancy_rate: AnalyticsDiscrepancyMetric;
  readonly confirmed_reentry_rate: AnalyticsRateMetric;
  readonly suppressed_groups_count: number;
  readonly zero_denominator: boolean;
  readonly suppression_policy: AnalyticsSuppressionPolicy;
  readonly suppression_policy_active: boolean;
  readonly deleted_excluded_count: number;
  readonly analytics_watermark_epoch: number;
  readonly correction_watermark_epoch: number;
  readonly last_recalc_reason: string;
  readonly display_timezone: string;
}

export interface AnalyticsProjectionResult {
  readonly view: "ANALYTICS" | string;
  readonly self?: unknown;
  readonly editor?: unknown;
  readonly analytics?: AnalyticsProjectionPayload | null;
}

export interface ReadAnalyticsParams {
  readonly tenantId: string;
  readonly communityId?: string;
  readonly from: string;
  readonly to: string;
  readonly as_of?: string;
  readonly page?: AnalyticsPageInput;
}

export interface AnalyticsSnapshotBundle {
  readonly read: AnalyticsReadResult;
  readonly projection: AnalyticsProjectionPayload;
  readonly readCorrelationId: string;
  readonly projectionCorrelationId: string;
}

const HOUR_MS = 60 * 60 * 1000;
const DAY_MS = 24 * HOUR_MS;

/**
 * Formats a Unix epoch millisecond timestamp as canonical UTC RFC3339 seconds
 * ending with `Z` (`YYYY-MM-DDTHH:MM:SSZ`), matching server `parse_utc_rfc3339_z`.
 */
export function formatUtcIsoSeconds(epochMs: number): string {
  const safeMs = Number.isFinite(epochMs) ? epochMs : Date.now();
  return new Date(safeMs).toISOString().replace(/\.\d{3}Z$/, "Z");
}

/**
 * Computes a closed half-open UTC `[from, to)` window with explicit `as_of`
 * (`from < to <= as_of`) for the selected UI period preset.
 */
export function buildAnalyticsWindow(
  preset: AnalyticsPeriodPreset,
  referenceNowMs?: number,
): AnalyticsWindow {
  if (preset === "empty_past") {
    return {
      from: "2020-01-01T00:00:00Z",
      to: "2020-01-02T00:00:00Z",
      as_of: "2020-01-02T00:00:00Z",
    };
  }

  const nowMs =
    typeof referenceNowMs === "number" && Number.isFinite(referenceNowMs)
      ? referenceNowMs
      : Date.now();

  let spanMs = DAY_MS;
  if (preset === "last_7d") {
    spanMs = 7 * DAY_MS;
  } else if (preset === "last_30d") {
    spanMs = 30 * DAY_MS;
  }

  const toIso = formatUtcIsoSeconds(nowMs);
  const fromIso = formatUtcIsoSeconds(nowMs - spanMs);
  return {
    from: fromIso,
    to: toIso,
    as_of: toIso,
  };
}

function buildTenantScope(tenantId: string, communityId?: string): ScopeSelector {
  const trimmedComm = communityId?.trim();
  if (trimmedComm) {
    return {
      kind: "TENANT",
      tenant_id: tenantId,
      resource_id: trimmedComm,
    };
  }
  return {
    kind: "TENANT",
    tenant_id: tenantId,
  };
}

function buildPageObject(page?: AnalyticsPageInput): Record<string, unknown> | undefined {
  if (!page) {
    return undefined;
  }
  const out: Record<string, unknown> = {};
  if (typeof page.limit === "number" && Number.isFinite(page.limit) && page.limit >= 1) {
    out.limit = Math.floor(page.limit);
  }
  if (typeof page.cursor === "string" && page.cursor.trim().length > 0) {
    out.cursor = page.cursor.trim();
  }
  return Object.keys(out).length > 0 ? out : undefined;
}

/**
 * Calls the closed Frozen D2 `CR-05.analytics.read.v1` contract.
 * Never sends undeclared fields (strict `additionalProperties: false`).
 */
export async function readAnalytics(
  params: ReadAnalyticsParams,
): Promise<ContractEnvelope<AnalyticsReadResult>> {
  const input: Record<string, unknown> = {
    from: params.from,
    to: params.to,
  };
  if (params.as_of) {
    input.as_of = params.as_of;
  }
  const pageObj = buildPageObject(params.page);
  if (pageObj) {
    input.page = pageObj;
  }

  return callContract<AnalyticsReadResult>(
    "CR-05.analytics.read.v1",
    {
      request_id: newRequestId("anl-read"),
      scope: buildTenantScope(params.tenantId, params.communityId),
      input,
    },
    { mutation: false },
  );
}

/**
 * Calls the declared read-only `CR-04.onboarding.projection.v1` (`view: "ANALYTICS"`)
 * projection for extended coverage, discrepancy, reentry, and suppression metadata.
 */
export async function readAnalyticsProjection(
  params: ReadAnalyticsParams,
): Promise<ContractEnvelope<AnalyticsProjectionResult>> {
  const input: Record<string, unknown> = {
    view: "ANALYTICS",
    from: params.from,
    to: params.to,
  };
  const trimmedComm = params.communityId?.trim();
  if (trimmedComm) {
    input.community_id = trimmedComm;
  }
  if (params.as_of) {
    input.as_of = params.as_of;
  }
  const pageObj = buildPageObject(params.page);
  if (pageObj) {
    input.page = pageObj;
  }

  return callContract<AnalyticsProjectionResult>(
    "CR-04.onboarding.projection.v1",
    {
      request_id: newRequestId("anl-proj"),
      scope: buildTenantScope(params.tenantId, params.communityId),
      input,
    },
    { mutation: false },
  );
}

/**
 * Loads both canonical `CR-05.analytics.read.v1` and companion `ANALYTICS`
 * projection against the exact same `[from, to)` window and pinned `as_of`.
 */
export async function loadAnalyticsSnapshot(
  params: ReadAnalyticsParams,
): Promise<AnalyticsSnapshotBundle> {
  const [readEnv, projEnv] = await Promise.all([
    readAnalytics(params),
    readAnalyticsProjection(params),
  ]);

  const projection = projEnv.result.analytics;
  if (!projection) {
    const err: ApiError = {
      code: "INVALID_STATE",
      correlation_id: projEnv.correlation_id || readEnv.correlation_id || null,
      retryable: true,
      httpStatus: 500,
    };
    throw err;
  }

  return {
    read: readEnv.result,
    projection,
    readCorrelationId: readEnv.correlation_id,
    projectionCorrelationId: projEnv.correlation_id,
  };
}

/**
 * Formats a ratio percentage cleanly (`70%`, `33.33%`) or returns `null` when
 * the denominator is zero (caller MUST display localized "No data", never `0%`).
 */
export function formatRatioPercent(numerator: number, denominator: number): string | null {
  if (!Number.isFinite(numerator) || !Number.isFinite(denominator) || denominator <= 0) {
    return null;
  }
  const pct = (numerator / denominator) * 100;
  const rounded = Math.round(pct * 100) / 100;
  if (Number.isInteger(rounded)) {
    return `${rounded}%`;
  }
  return `${rounded.toFixed(2).replace(/\.?0+$/, "")}%`;
}

/**
 * Formats an ISO UTC timestamp in the tenant's display timezone with graceful
 * fallback to UTC when an environment lacks ICU data for a custom timezone.
 */
export function formatAnalyticsTimestamp(
  isoUtc: string | null | undefined,
  timeZone: string | null | undefined,
  locale: "ru" | "en",
): string {
  if (!isoUtc || !isoUtc.trim()) {
    return "—";
  }
  const date = new Date(isoUtc);
  if (Number.isNaN(date.getTime())) {
    return isoUtc;
  }
  const tz = timeZone && timeZone.trim() ? timeZone.trim() : "UTC";
  const intlLocale = locale === "ru" ? "ru-RU" : "en-US";
  try {
    const formatted = new Intl.DateTimeFormat(intlLocale, {
      dateStyle: "medium",
      timeStyle: "short",
      timeZone: tz,
    }).format(date);
    return `${formatted} (${tz})`;
  } catch {
    return `${date.toISOString().slice(0, 16).replace("T", " ")} (UTC)`;
  }
}

export function normalizeAnalyticsError(err: unknown): ApiError {
  if (isApiError(err)) {
    return err;
  }
  return {
    code: "UNKNOWN",
    correlation_id: null,
    retryable: false,
    httpStatus: 0,
    offline: false,
    unknown: true,
  };
}
