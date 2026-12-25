import { readAccessProjection } from "./accessQueue";
import { projectParticipants } from "./participantProjection";

export async function readParticipants(tenantId: string, communityId: string, signal: AbortSignal) {
  const { result } = await readAccessProjection({ tenantId, view: "QUEUE", stateFilter: "ALL", signal });
  return projectParticipants(result, tenantId, communityId);
}
