import { useEffect, useState } from "react";
import { readAccessProjection } from "../api/accessQueue";
import { fetchPortalProjection } from "../api/portal";

type Props = {
  tenant: string;
  community: string;
  subject: string;
  tickets: boolean;
  requests: boolean;
  ru: boolean;
};

// HomeProjectFacts keys this component by session, scope, permissions and home refresh.
export function HomeCounts({ tenant, community, subject, tickets, requests, ru }: Props) {
  const [mine, setMine] = useState<{ total: number; fresh: number }>();
  const [teamNew, setTeamNew] = useState<number>();
  const [pending, setPending] = useState<number>();

  useEffect(() => {
    const controller = new AbortController();
    const { signal } = controller;
    if (tickets) void fetchPortalProjection(tenant, { communityId: community, signal })
      .then(({ result: p }) => {
        if (signal.aborted || p.tenant_id !== tenant || p.community_id !== community ||
            p.subject_id !== subject || !("view" in p) || p.view !== "MY") return;

        // A missing or denied team queue has no count, even when MY is readable.
        if ("project_queue_available" in p && p.project_queue_available === true &&
            "project_queue_new_count" in p && typeof p.project_queue_new_count === "number" &&
            Number.isSafeInteger(p.project_queue_new_count) && p.project_queue_new_count >= 0) {
          setTeamNew(p.project_queue_new_count);
        }
        if (Array.isArray(p.permitted_actions) && p.permitted_actions.includes("portal.support.self") &&
            Array.isArray(p.tickets) && p.tickets.every(t => t.author_subject_id === subject &&
              t.tenant_id === tenant && t.community_id === community && typeof t.state === "string" &&
              t.state.length > 0 && Number.isSafeInteger(t.version) && t.version > 0)) {
          setMine({
            total: p.tickets.length,
            fresh: p.tickets.filter(t => t.state === "OPEN" && t.version === 1).length,
          });
        }
      }).catch(() => {});

    if (requests) void readAccessProjection({ tenantId: tenant, view: "QUEUE", signal })
      .then(({ result: q }) => {
        if (!signal.aborted && q.tenant_id === tenant && q.view === "QUEUE" &&
            q.resource_id === null && Array.isArray(q.permitted_actions) &&
            q.permitted_actions.includes("access.read") && Number.isSafeInteger(q.counts?.pending) &&
            q.counts.pending >= 0) setPending(q.counts.pending);
      }).catch(() => {});
    return () => controller.abort();
  }, [tenant, community, subject, tickets, requests]);

  return <>
    {mine && <>
      <small>{ru ? "Мои обращения в списке" : "My listed tickets"} · {mine.total}</small>
      <small>{ru ? "Из них новые" : "New among them"} · {mine.fresh}</small>
    </>}
    {teamNew !== undefined && (
      <small>{ru ? "Новые обращения в очереди проекта" : "New tickets in the project queue"} · {teamNew}</small>
    )}
    {pending !== undefined && (
      <small>{ru ? "Ожидающие заявки на доступ" : "Pending access requests"} · {pending}</small>
    )}
  </>;
}
