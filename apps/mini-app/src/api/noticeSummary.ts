import type { Target } from "./ftCommands";
import { ftRequest } from "./ftRequest";

export type NoticeSummary = Target & {
  migration_id: string;
  version: number;
  total: number;
  not_requested: number;
  reserved: number;
  sent: number;
  acknowledged?: number;
  unknown: number;
};

const fields = [
  "project_id", "binding_id", "resource_id", "migration_id", "version", "total",
  "not_requested", "reserved", "sent", "unknown",
] as const;

export async function readNoticeSummary(
  target: Target,
  migrationId: string,
  version: number,
  total: number,
  signal: AbortSignal,
): Promise<NoticeSummary> {
  signal.throwIfAborted();
  const { project_id, binding_id, resource_id } = target;
  if (![project_id, binding_id, resource_id, migrationId].every(
    id => typeof id === "string" && id.length > 0 && id.trim() === id,
  ) || !Number.isSafeInteger(version) || version < 1 || !Number.isSafeInteger(total) || total < 0) {
    throw new Error("INVALID_NOTICE_TARGET");
  }

  const result = await ftRequest<NoticeSummary>("commands", {
    op: "notice_summary", project_id, binding_id, resource_id,
    migration_id: migrationId, expected_version: version,
  }, signal);
  signal.throwIfAborted();

  if (!result || typeof result !== "object" || Array.isArray(result) ||
      Object.keys(result).length !== fields.length + Number(Object.hasOwn(result, "acknowledged")) ||
      !fields.every(key => Object.prototype.hasOwnProperty.call(result, key)) ||
      result.project_id !== project_id || result.binding_id !== binding_id ||
      result.resource_id !== resource_id || result.migration_id !== migrationId ||
      result.version !== version || result.total !== total) {
    throw new Error("INVALID_NOTICE_SUMMARY");
  }
  const counts = [result.not_requested, result.reserved, result.sent, result.unknown];
  if ((Object.hasOwn(result, "acknowledged") &&
       (typeof result.acknowledged !== "number" || !Number.isSafeInteger(result.acknowledged) ||
        result.acknowledged < 0 || result.acknowledged > result.sent)) ||
      !counts.every(n => Number.isSafeInteger(n) && n >= 0) ||
      counts.reduce((sum, n) => sum + n, 0) !== total) {
    throw new Error("INVALID_NOTICE_COUNTS");
  }
  return result;
}
