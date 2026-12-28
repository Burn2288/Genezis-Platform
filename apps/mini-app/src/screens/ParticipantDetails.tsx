import "../components/S4R6.css";
import { useEffect, useState } from "react";
import { isApiError } from "../api/client";
import type { Participant } from "../api/participantProjection";
import { participantSpaces, restriction, tickets, type Restrictions, type TicketSummary } from "../api/participantDetails";

type Props = { tab?: string; person: Participant; tenant: string; community: string; ru: boolean };

export function ParticipantDetails({ tab, person, tenant, community, ru }: Props) {
  const [catalog, setCatalog] = useState<Awaited<ReturnType<typeof participantSpaces>> | null>();
  const [limits, setLimits] = useState<Restrictions>(new Map());
  const [denied, setDenied] = useState(false);
  const [cases, setCases] = useState<TicketSummary[] | null>();
  useEffect(() => {
    const controller = new AbortController();
    const signal = controller.signal;
    const subject = person.subjectId;
    setCatalog(undefined);
    setLimits(new Map());
    setDenied(false);
    participantSpaces(tenant, community, subject, signal).catch(() => null).then(data => {
      if (!signal.aborted) setCatalog(data);
    });
    tickets(tenant, community, subject, signal).catch(() => null).then(data => {
      if (!signal.aborted) setCases(data);
    });
    // Read only requested resources, one at a time. Closing the card cancels further reads.
    void (async () => {
      for (const [number, id] of person.resourceIds) {
        if (signal.aborted) return;
        const value = await restriction(tenant, id, subject, signal).catch(error => {
          if (!signal.aborted && isApiError(error) && error.httpStatus === 403) {
            setDenied(true);
            return "denied" as const;
          }
          return null;
        });
        if (value === "denied") break;
        if (!signal.aborted) setLimits(previous => new Map(previous).set(number, value));
      }
    })();
    return () => controller.abort();
  }, [person, tenant, community]);

  const unavailable = ru ? "Данные недоступны" : "Data unavailable";
  const loading = ru ? "Загрузка…" : "Loading…";
  const state = {
    OPEN: ru ? "Открыто" : "Open", ASSIGNED: ru ? "Назначено" : "Assigned",
    CLOSED: ru ? "Закрыто" : "Closed", REOPENED: ru ? "Открыто повторно" : "Reopened",
    ESCALATED: ru ? "Передано на рассмотрение" : "Escalated",
  };
  const effective = {
    RESTRICTED: ru ? "Есть ограничения" : "Restricted",
    UNRESTRICTED: ru ? "Ограничений нет" : "Unrestricted",
    UNKNOWN_EXTERNAL: ru ? "Внешний статус неизвестен" : "External status unknown",
  };
  return <div data-s4r6="" style={{ overflowWrap: "anywhere" }}>
    <div hidden={!!tab && tab !== "access"}>
    <h3>{ru ? "Выданные доступы" : "Assigned access"}</h3>
    <p>{catalog === undefined ? loading : !catalog?.assigned
      ? (ru ? "Не удалось получить назначения" : "Assignments unavailable")
      : catalog.assigned.join(" · ") || (ru ? "Нет назначений в каталоге" : "No catalog assignments")}</p>
    </div>
    <div hidden={!!tab && tab !== "interests"}>
    <h3>{ru ? "Интересы" : "Interests"}</h3>
    <p>{catalog === undefined ? loading : catalog === null ? unavailable :
      catalog.tags.join(" · ") || (ru ? "Интересы не выбраны" : "No interests selected")}</p>
    </div>
    <div hidden={!!tab && tab !== "access"}>
    <h3>{ru ? "Ограничения" : "Restrictions"}</h3>
    {!person.resourceIds.size && <p>{unavailable}</p>}
    {denied ? <p>{ru ? "Нет доступа к ограничениям. Нужны права на просмотр модерации."
      : "Restrictions are unavailable. Moderation read access is required."}</p> : Array.from(person.resourceIds, ([n, id]) => {
      const value = limits.get(n);
      const name = catalog?.names?.get(id);
      return <p key={n}>{ru ? "Ресурс № " : "Resource #"}{n}{name && <> · <bdi>{name}</bdi></>} · {
        value === undefined ? loading : value === null ? unavailable : effective[value]}</p>;
    })}
    </div>
    <div hidden={!!tab && tab !== "tickets"}>
    <h3>{ru ? "Обращения" : "Support tickets"}</h3>
    {!cases?.length && <p>{cases === undefined ? loading : cases === null ? unavailable :
      (ru ? "Нет доступных обращений" : "No visible tickets")}</p>}
    <div className="s4r6-list">{cases?.map((item, i) => <p key={i}>
      {item.appeal ? (ru ? "Апелляция" : "Appeal") : (ru ? "Обращение" : "Ticket")} · {state[item.state]} · {" "}
      <time dateTime={new Date(item.created).toISOString()}>{new Date(item.created).toLocaleDateString(ru ? "ru" : "en")}</time>
    </p>)}</div>
    </div>
  </div>;
}
