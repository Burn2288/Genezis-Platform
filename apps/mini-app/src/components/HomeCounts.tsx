import { useEffect, useState } from "react";
import { readAccessProjection } from "../api/accessQueue";
import { fetchPortalProjection } from "../api/portal";

type Props = {
  tenant: string;
  community: string;
  subject: string;
  tickets: boolean;
  queue: boolean;
  requests: boolean;
  ru: boolean;
};

// HomeProjectFacts keys this component by session, scope, permissions and home refresh.
export function HomeCounts({ tenant, community, subject, tickets, queue, requests, ru }: Props) {
  const [mine, setMine] = useState<{ total: number; fresh: number } | null>();
  const [teamNew, setTeamNew] = useState<number | null>();
  const [pending, setPending] = useState<number | null>();

  useEffect(() => {
    const controller = new AbortController();
    const { signal } = controller;
    if (tickets || queue) void fetchPortalProjection(tenant, { communityId: community, signal })
      .then(({ result: p }) => {
        if (signal.aborted || p.tenant_id !== tenant || p.community_id !== community ||
            p.subject_id !== subject || !("view" in p) || p.view !== "MY") {
          if (!signal.aborted) { setMine(null); setTeamNew(null); }
          return;
        }

        // A missing or denied team queue has no count, even when MY is readable.
        if (queue && "project_queue_available" in p && p.project_queue_available === true &&
            "project_queue_new_count" in p && typeof p.project_queue_new_count === "number" &&
            Number.isSafeInteger(p.project_queue_new_count) && p.project_queue_new_count >= 0) {
          setTeamNew(p.project_queue_new_count);
        } else setTeamNew(null);
        if (tickets && Array.isArray(p.permitted_actions) && p.permitted_actions.includes("portal.support.self") &&
            Array.isArray(p.tickets) && p.tickets.every(t => t.author_subject_id === subject &&
              t.tenant_id === tenant && t.community_id === community && typeof t.state === "string" &&
              t.state.length > 0 && Number.isSafeInteger(t.version) && t.version > 0)) {
          setMine({
            total: p.tickets.length,
            fresh: p.tickets.filter(t => t.state === "OPEN" && t.version === 1).length,
          });
        } else setMine(null);
      }).catch(() => { if (!signal.aborted) { setMine(null); setTeamNew(null); } });

    if (requests) void readAccessProjection({ tenantId: tenant, view: "QUEUE", signal })
      .then(({ result: q }) => {
        if (!signal.aborted && q.tenant_id === tenant && q.view === "QUEUE" &&
            q.resource_id === null && Array.isArray(q.permitted_actions) &&
            q.permitted_actions.includes("access.read") && Number.isSafeInteger(q.counts?.pending) &&
            q.counts.pending >= 0) setPending(q.counts.pending);
        else if (!signal.aborted) setPending(null);
      }).catch(() => { if (!signal.aborted) setPending(null); });
    return () => controller.abort();
  }, [tenant, community, subject, tickets, queue, requests]);

  const count = (label: string, value: number | null | undefined) => {
    const loading = value === undefined;
    const text = value == null
      ? loading ? (ru ? "Загрузка" : "Loading") : (ru ? "Нет данных" : "Unavailable")
      : String(value);
    return <small aria-busy={loading}>
      {label} <bdi style={{ display: "inline-block", width: "6ch", whiteSpace: "nowrap",
        fontVariantNumeric: "tabular-nums", verticalAlign: "bottom", overflow: "hidden", textOverflow: "ellipsis" }}
        title={text} aria-label={text}>· {value ?? (loading ? "…" : "—")}</bdi>
    </small>;
  };
  return <>
    {tickets && <>
      {count(ru ? "Мои обращения в списке" : "My listed tickets", mine && mine.total)}
      {count(ru ? "Из них новые" : "New among them", mine && mine.fresh)}
    </>}
    {queue && count(ru ? "Новые в очереди проекта" : "New in project queue", teamNew)}
    {requests && count(ru ? "Заявки на рассмотрении" : "Pending requests", pending)}
  </>;
}
