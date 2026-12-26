import { readAccessProjection } from "./accessQueue";
import { projectParticipants, type DirectorySnapshot } from "./participantProjection";
import { ftRequest } from "./ftRequest";

export async function readParticipants(tenantId: string, communityId: string, signal: AbortSignal, withObservations = false) {
  const { result } = await readAccessProjection({ tenantId, view: "QUEUE", stateFilter: "ALL", signal });
  if (!withObservations || signal.aborted) return projectParticipants(result, tenantId, communityId);
  const snapshot = await ftRequest<DirectorySnapshot>("projects", {
    op: "known_participants", project_id: tenantId, community_id: communityId,
  }, signal);
  return projectParticipants(result, tenantId, communityId, snapshot);
}
