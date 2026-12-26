import { newIdempotencyKey } from "./client";
import { ftRequest } from "./ftRequest";

type LiftRecheck = {
  operation_id: string;
  restriction_id: string;
  version: number;
};

const validId = (id: unknown): id is string =>
  typeof id === "string" && id.trim().length > 0 && Array.from(id).length <= 128 && !/[<>\p{Cc}]/u.test(id);

// This receipt only identifies the new read. It does not resolve UNKNOWN.
export async function recheckLift({
  projectId, resourceId, restrictionId, operationId, expectedVersion, manual = false, signal,
}: {
  projectId: string;
  resourceId: string;
  restrictionId: string;
  operationId: string;
  expectedVersion: number;
  manual?: boolean;
  signal?: AbortSignal;
}): Promise<LiftRecheck> {
  signal?.throwIfAborted();
  if (![projectId, resourceId, restrictionId, operationId].every(validId) ||
      !Number.isSafeInteger(expectedVersion) || expectedVersion < 1) {
    throw new Error("INVALID_LIFT_RECHECK_TARGET");
  }

  const result = await ftRequest<LiftRecheck>("commands", {
    op: manual ? "recheck_manual_lift" : "recheck_lift",
    project_id: projectId,
    resource_id: resourceId,
    restriction_id: restrictionId,
    operation_id: operationId,
    expected_version: expectedVersion,
    idempotency_key: newIdempotencyKey("recheck-lift"),
  }, signal);
  signal?.throwIfAborted();
  if (!result || typeof result !== "object" || Array.isArray(result) ||
      Object.keys(result).length !== 3 || !validId(result.operation_id) ||
      result.operation_id === operationId || result.restriction_id !== restrictionId ||
      result.version !== expectedVersion) {
    throw new Error("INVALID_LIFT_RECHECK_RECEIPT");
  }
  return result;
}
