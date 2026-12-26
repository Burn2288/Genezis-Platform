import { readAccessProjection } from "./accessQueue";
import { listSupportTickets, type SupportTicketWire } from "./portal";

export type HomeScope = { tenant: string; community: string; subject: string };
export type TicketCounts = { total: number; fresh: number };

// MY summaries only need the scoped fields and a positive version. The wire
// state is a string; only OPEN at version 1 contributes to the fresh count.
type MineRow = Pick<SupportTicketWire,
  "author_subject_id" | "tenant_id" | "community_id" | "state" | "version">;

export function countMine(rows: readonly MineRow[], scope: HomeScope): TicketCounts | null {
  if (!Array.isArray(rows)) return null;
  let fresh = 0;
  for (const t of rows) {
    if (!t || t.author_subject_id !== scope.subject || t.tenant_id !== scope.tenant ||
        t.community_id !== scope.community || typeof t.state !== "string" || !t.state.trim() ||
        !Number.isSafeInteger(t.version) || t.version < 1) return null;
    if (t.state === "OPEN" && t.version === 1) fresh++;
  }
  return { total: rows.length, fresh };
}

// CR-11 MY is an unpaginated, author-only list. Unlike the portal projection,
// its envelope echoes community and view, with tenant and author on each row.
export async function readMine(scope: HomeScope, signal: AbortSignal) {
  const { result } = await listSupportTickets(scope.tenant, {
    communityId: scope.community, view: "MY", signal,
  });
  if (!("view" in result) || result.view !== "MY" ||
      !("community_id" in result) || result.community_id !== scope.community ||
      ("tenant_id" in result && result.tenant_id !== scope.tenant) ||
      ("subject_id" in result && result.subject_id !== scope.subject)) return null;
  return countMine(result.tickets, scope);
}

export async function readPending(scope: HomeScope, view: "SELF" | "QUEUE", signal: AbortSignal) {
  const { result: q } = await readAccessProjection({
    tenantId: scope.tenant, view, stateFilter: "PENDING", signal,
  });
  if (q.tenant_id !== scope.tenant || q.view !== view || q.resource_id !== null ||
      !Array.isArray(q.permitted_actions) || !(q.permitted_actions.includes("access.read") ||
        (view === "SELF" && q.permitted_actions.includes("access.self"))) ||
      !Number.isSafeInteger(q.counts?.pending) || q.counts.pending < 0) return null;
  if (view === "QUEUE") return q.counts.pending;

  // SELF is tenant-wide. Only a complete pending list can yield a community count.
  if (q.state_filter !== "PENDING" || !Array.isArray(q.items) ||
      q.items.length !== q.counts.pending) return null;
  const seen = new Set<string>();
  let pending = 0;
  for (const item of q.items) {
    if (!item || item.state !== "PENDING" || item.tenant_id !== scope.tenant ||
        item.subject_id !== scope.subject || typeof item.request_id !== "string" ||
        !item.request_id.trim() || seen.has(item.request_id) ||
        typeof item.community_id !== "string" || !item.community_id.trim()) return null;
    seen.add(item.request_id);
    if (item.community_id === scope.community) pending++;
  }
  return pending;
}
