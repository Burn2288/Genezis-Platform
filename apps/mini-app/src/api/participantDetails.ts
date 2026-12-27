import { readEffectiveSubject, type EffectiveState } from "./moderation";
import { listSupportTickets } from "./portal";
import { fetchSpacesProjection } from "./spaces";

export async function participantSpaces(tenant: string, community: string, subject: string, signal: AbortSignal) {
  const { result } = await fetchSpacesProjection(tenant, { communityId: community, subjectId: subject, signal });
  if (result.tenant_id !== tenant || result.community_id !== community || result.target_subject_id !== subject ||
      !Array.isArray(result.selected_interests) || result.selected_interests.some(tag => typeof tag !== "string")) {
    throw Error("Invalid interest projection");
  }
  const tags = [...new Set(result.selected_interests.map(tag => tag.trim()).filter(Boolean))];
  if (!Array.isArray(result.spaces) || !Array.isArray(result.grants)) return { tags, assigned: null };
  const assigned: string[] = [];
  const names = new Map<string, string>();
  for (const space of result.spaces) {
    if (space.tenant_id !== tenant || space.community_id !== community) return { tags, assigned: null };
    if (space.navigation_only || space.effective_grant_state !== "GRANTED") continue;
    const confirmed = space.effective_grant_id && result.grants.some(grant =>
      grant.grant_id === space.effective_grant_id && grant.resource_id === space.resource_id &&
      grant.tenant_id === tenant && grant.community_id === community &&
      grant.subject_id === subject && grant.state === "GRANTED");
    if (!confirmed || !space.name?.trim()) return { tags, assigned: null };
    assigned.push(space.name.trim());
    names.set(space.resource_id, space.name.trim());
  }
  return { tags, assigned, names };
}

export async function restriction(tenant: string, resource: string, subject: string, signal: AbortSignal) {
  const { result } = await readEffectiveSubject(tenant, { resourceId: resource, subjectId: subject, signal });
  if (result.subject_id !== subject || result.resource_id !== resource ||
      !["RESTRICTED", "UNRESTRICTED", "UNKNOWN_EXTERNAL"].includes(result.effective_state)) {
    throw Error("Invalid restriction projection");
  }
  return result.effective_state;
}

const states = ["OPEN", "ASSIGNED", "ESCALATED", "CLOSED", "REOPENED"] as const;
export type TicketSummary = { appeal: boolean; state: typeof states[number]; created: number };
export type Restrictions = Map<number, EffectiveState | null>;

export async function tickets(tenant: string, community: string, subject: string, signal: AbortSignal) {
  const { result } = await listSupportTickets(tenant, { view: "QUEUE", communityId: community, signal });
  // The shared client only types tickets. The server also echoes the queue scope.
  const scope = result as typeof result & { view?: string; tenant_id?: string; community_id?: string };
  if (scope.view !== "QUEUE" || scope.tenant_id !== tenant || scope.community_id !== community ||
      !Array.isArray(result.tickets)) throw Error("Invalid support queue");
  const rows: TicketSummary[] = [];
  for (const t of result.tickets) {
    if (t.tenant_id !== tenant || t.community_id !== community || t.author_subject_id !== subject) continue;
    const state = states.find(value => value === t.state);
    const created = Date.parse(t.created_at);
    if (!state || !Number.isFinite(created) || (t.kind !== "GENERAL" && t.kind !== "APPEAL")) {
      throw Error("Invalid support ticket");
    }
    rows.push({ appeal: t.kind === "APPEAL", created, state });
  }
  return rows.sort((a, b) => b.created - a.created);
}
