import { useEffect, useState } from "react";
import { countMine, readMine, readPending, type TicketCounts } from "../api/homeCounts";
import { useHome } from "../state/homeContext";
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
  const home = useHome();
  const selfRequests = requests || home.hasPermittedAction("access.self");
  const [mine, setMine] = useState<TicketCounts | null>();
  const [teamNew, setTeamNew] = useState<number | "hidden" | null>();
  const [pending, setPending] = useState<number | null>();
  const [ownPending, setOwnPending] = useState<number | null>();

  useEffect(() => {
    const controller = new AbortController();
    const { signal } = controller;
    const scope = { tenant, community, subject };
    function load<T>(source: Promise<T | null>, update: (value: T | null) => void) {
      void source.catch(() => null).then(value => {
        if (!signal.aborted) update(value);
      });
    }

    // Keep personal reads independent of team queue visibility. Reuse the MY
    // projection when available, without fetching the team's ticket bodies.
    async function support() {
      const p = await fetchPortalProjection(tenant, { communityId: community, signal })
        .then(({ result }) => result).catch(() => null);
      if (signal.aborted) return null;
      if (p && ((p.tenant_id != null && p.tenant_id !== tenant) ||
          (p.community_id != null && p.community_id !== community) ||
          (p.subject_id != null && p.subject_id !== subject))) {
        setTeamNew(null);
        return null;
      }
      if (p && p.tenant_id === tenant && p.community_id === community &&
          p.subject_id === subject && "view" in p && p.view === "MY") {
        const n = "project_queue_new_count" in p ? p.project_queue_new_count : null;
        const available = "project_queue_available" in p ? p.project_queue_available : undefined;
        if (available === false) setTeamNew("hidden");
        else if (available === true && typeof n === "number" && Number.isSafeInteger(n) && n >= 0) {
          setTeamNew(n);
        } else setTeamNew(null);
        if (tickets && Array.isArray(p.permitted_actions) &&
            p.permitted_actions.includes("portal.support.self") && Array.isArray(p.tickets)) {
          return countMine(p.tickets, scope);
        }
      } else setTeamNew(null);
      return tickets ? readMine(scope, signal) : null;
    }
    if (tickets || queue) load(support(), setMine);
    if (requests) load(readPending(scope, "QUEUE", signal), setPending);
    if (selfRequests) load(readPending(scope, "SELF", signal), setOwnPending);
    return () => controller.abort();
  }, [tenant, community, subject, tickets, queue, requests, selfRequests]);

  const count = (label: string, value: number | null | undefined) => {
    const loading = value === undefined;
    const text = value == null
      ? loading ? (ru ? "Загрузка" : "Loading") : (ru ? "Нет данных" : "Unavailable")
      : String(value);
    return <small aria-busy={loading}>
      <span style={{ display: "inline-flex", maxWidth: "100%", alignItems: "baseline", gap: "0.35em", fontSize: "inherit", color: "inherit" }}>
        <span style={{ minWidth: 0, overflowWrap: "anywhere", fontSize: "inherit", color: "inherit" }}>{label}</span>
        <bdi style={{ flex: "none", whiteSpace: "nowrap", fontVariantNumeric: "tabular-nums" }}
          title={text} aria-label={text}>· {value ?? (loading ? "…" : "—")}</bdi>
      </span>
    </small>;
  };
  return <>
    {tickets && (mine === null ? <small>{ru
      ? "Обращения не загрузились. Откройте проект и перейдите в поддержку."
      : "Tickets unavailable. Open the project and go to Support."}</small> : <>
      {count(ru ? "Мои обращения" : "My tickets", mine && mine.total)}
      {count(ru ? "Из них новые" : "New among them", mine && mine.fresh)}
    </>)}
    {queue && !(tickets && mine === null && teamNew === null) && teamNew !== "hidden" && (teamNew === null
      ? <small>{ru ? "Новые в очереди проекта · Нет данных" : "New in project queue · Unavailable"}</small>
      : count(ru ? "Новые в очереди проекта" : "New in project queue", teamNew))}
    {selfRequests && count(ru ? "Мои заявки на рассмотрении" : "My pending requests", ownPending)}
    {requests && count(ru ? "Заявки в очереди проекта" : "Pending project requests", pending)}
  </>;
}
