import "../components/S4R6.css";
import { MembershipCheck } from "./MembershipCheck";
import { useEffect, useState } from "react";
import { isApiError } from "../api/client";
import { ParticipantDetails } from "./ParticipantDetails";
import { readParticipants } from "../api/participants";
import type { Participant } from "../api/participantProjection";

type Props = {
  tenantId: string;
  communityId: string;
  sessionKey: string | null;
  withObservations?: boolean;
  openConnection?: () => void;
  locale: "ru" | "en";
};

export function ParticipantsView({ tenantId, communityId, sessionKey, locale, withObservations, openConnection }: Props) {
  if (!tenantId || !communityId || !sessionKey) return null;
  return <Directory key={JSON.stringify([sessionKey, tenantId, communityId, withObservations])} withObservations={withObservations}
    tenantId={tenantId} communityId={communityId} locale={locale} openConnection={openConnection} />;
}

function Directory({ tenantId, communityId, locale, withObservations, openConnection }: Omit<Props, "sessionKey">) {
  const ru = locale === "ru";
  const [rows, setRows] = useState<Participant[]>();
  const [error, setError] = useState<"denied" | "failed">();
  const [pendingOnly, filterPending] = useState(false);
  const [query, search] = useState("");
  const [tab, selectTab] = useState("access");
  const [expanded, expand] = useState<Participant>();
  const [version, refresh] = useState(0);
  useEffect(() => {
    const controller = new AbortController();
    readParticipants(tenantId, communityId, controller.signal, withObservations).then(result => {
      if (!controller.signal.aborted) setRows(result);
    }).catch(reason => {
      if (!controller.signal.aborted) {
        setError((isApiError(reason) && reason.httpStatus === 403) || reason?.message === "403" ? "denied" : "failed");
      }
    });
    return () => controller.abort();
  }, [tenantId, communityId, version, withObservations]);

  const status = {
    IN_PROGRESS: ru ? "Анкета заполняется" : "Form in progress",
    SUBMITTED: ru ? "Анкета отправлена" : "Form submitted",
    EXPIRED: ru ? "Срок анкеты истёк" : "Form expired",
    UNKNOWN: ru ? "Нет данных об оформлении" : "Form status unknown",
  };
  const decision = {
    PENDING: ru ? "На рассмотрении" : "Pending",
    APPROVED: ru ? "Одобрена" : "Approved",
    DECLINED: ru ? "Отклонена" : "Declined",
    CANCELLED: ru ? "Отменена" : "Cancelled",
    EXPIRED: ru ? "Срок истёк" : "Expired",
  };
  const source = {
    AUTO_ENQUEUE: ru ? "Из анкеты" : "From onboarding form",
    MANUAL_REQUEST: ru ? "Ручная заявка" : "Manual request",
    UNKNOWN: ru ? "Не указан" : "Unknown",
  };
  const presence = {
    PRESENT: ru ? "Присутствие подтверждено" : "Presence confirmed",
    ABSENT: ru ? "Отмечено отсутствие" : "Absence recorded",
    UNKNOWN: ru ? "Нет подтверждения" : "Unconfirmed",
  };
  const resource = (n: number) => (ru ? "Ресурс № " : "Resource #") + n;
  const name = (p: Participant) => p.displayName || (ru ? "Участник № " : "Participant #") + p.number;
  const visible = rows?.map(p => {
    const join = p.history.find(entry => entry.kind === "JOIN");
    const joinLabel = join ? (ru ? "Заявка на вступление" : "Join request") + " · " + decision[join.request] : "";
    const observed = join?.resource == null ? undefined : p.access.get(join.resource);
    return { p, joinLabel, explain: join?.request === "APPROVED" && (observed ?? "UNKNOWN") === "UNKNOWN" };
  }).filter(({ p, joinLabel }) =>
    (!pendingOnly || p.history.some(h => h.request === "PENDING")) &&
    [name(p), p.telegramNumber ?? "", status[p.onboarding], joinLabel, p.history.length ? decision[p.history[0].request] : "",
      ...Array.from(p.access.values(), state => presence[state])].some(value =>
      value.toLowerCase().includes(query.trim().toLowerCase())));
  const loading = !rows && !error;
  return (
    <section data-s4r6="" className="at-box s4-panel" aria-busy={loading}>
      <div hidden={!!expanded}>
      <h2>{ru ? "Известные участники" : "Known participants"}</h2>
      <small>{ru ? "Заявки и участие в Telegram учитываются отдельно. Список может быть неполным."
        : "Requests and Telegram membership are tracked separately. This list may be incomplete."}</small>
      <button className="r4-secondary" type="button" disabled={loading} onClick={() => {
        expand(undefined);
        setRows(undefined);
        setError(undefined);
        refresh(v => v + 1);
      }}>{ru ? "Обновить" : "Refresh"}</button>
      {loading && <p role="status">{ru ? "Загрузка…" : "Loading…"}</p>}
      {error && <p role="alert">{error === "denied"
        ? (ru ? "Нет доступа к списку" : "Access denied")
        : (ru ? "Не удалось загрузить список" : "Could not load participants")}</p>}
      {rows?.length === 0 && <p>{ru ? "Участников пока нет в списке" : "No known participants yet"}</p>}
      {rows && rows.length > 0 && visible && <>
        <label style={{ display: "grid", gap: 6, marginBlock: 12 }}>
          {ru ? "Поиск по имени, номеру или статусу" : "Search by name, number or status"}
          <input type="search" value={query} autoComplete="off" style={{ minWidth: 0 }}
            onChange={e => { expand(undefined); search(e.currentTarget.value); }} />
        </label>
        <details><summary>{ru ? "Фильтры" : "Filters"} · {Number(pendingOnly)}</summary>
        <div className="s4-controls">
          <button type="button" aria-pressed={pendingOnly} onClick={() => { expand(undefined); filterPending(!pendingOnly); }}>
            {ru ? "Ожидают решения" : "Pending requests"}
          </button>
          {(pendingOnly || query) && <button type="button" onClick={() => { expand(undefined); filterPending(false); search(""); }}>
            {ru ? "Сбросить" : "Reset"}
          </button>}
        </div></details>
        <p role="status">{visible.length ? (ru ? "Найдено" : "Found") + " · " + visible.length
          : (ru ? "Ничего не найдено" : "No matches")}</p>
        <div className="s4r6-list r6-list">
        {visible.map(({p, joinLabel}) => (
          <button type="button" className="r6-row s4r6-link" key={p.number} style={{width:"100%",textAlign:"start"}}
            onClick={() => { selectTab("access"); expand(p); }}>
            <strong>{name(p)}</strong>
            <small>{joinLabel || status[p.onboarding]}</small>
          </button>
        ))}
        </div>
      </>}
      </div>
      {visible?.filter(({p}) => p === expanded).map(({p, joinLabel, explain}) => (
        <section className="r4-card stack-sm" data-r4-level="participant" key={p.number}>
          <button type="button" className="r4-back" data-r4-back onClick={() => expand(undefined)}>
            {ru ? "К участникам" : "Back to participants"}
          </button>
          <header>
              <strong>{name(p)}</strong> · {p.history.length ? status[p.onboarding]
                : (ru ? "Нет доступных заявок" : "No accessible requests")}
              {joinLabel && <><br /><strong>{joinLabel}</strong></>}
              {explain && <><br /><small>{ru
                ? "Одобрение заявки не подтверждает вступление в группу Telegram."
                : "Approval does not confirm that the participant joined the Telegram group."}</small></>}
          </header>
          {p.telegramNumber && <details><summary>{ru ? "Идентификатор" : "Identifier"}</summary>
            Telegram № {p.telegramNumber}</details>}
          <div className="r4-tabs row-wrap">
            {Object.entries({access:ru ? "Доступы" : "Access", interests:ru ? "Интересы" : "Interests",
              tickets:ru ? "Обращения" : "Tickets", history:ru ? "История" : "History"}).map(([id,label]) =>
              <button type="button" key={id} aria-pressed={tab === id} onClick={() => selectTab(id)}>{label}</button>)}
          </div>
          <div hidden={tab !== "access"}>
            {expanded === p && withObservations && p.membership && (
              <MembershipCheck
                key={JSON.stringify([p.membership.submission, p.membership.version, p.membership.resource])}
                project_id={tenantId} submission_id={p.membership.submission} version={p.membership.version}
                en={!ru} resource={resource(p.membership.resource)} checked={p.membership.checked}
                openConnection={openConnection}
                onChecked={checked => {
                  if (!p.membership) return;
                  const updated = { ...p, membership: { ...p.membership, checked } };
                  setRows(current => current?.map(row => row === p ? updated : row));
                  expand(current => current === p ? updated : current);
                }} />
            )}
            <details><summary>{ru ? "Автоматические сведения о присутствии" : "Automatic membership observations"}</summary>
            <p>{ru ? "Сведения могут запаздывать. Номера ресурсов действуют в этом списке."
              : "Observations may be delayed. Resource numbers apply to this list only."}</p>
            {!p.access.size && <p>{presence.UNKNOWN}</p>}
            {Array.from(p.access, ([number, state]) => (
              <p key={number}>{resource(number)} · {presence[state]}</p>
            ))}
            </details>
          </div>
            {p.resourceIds.size > 0 ? <ParticipantDetails tab={tab} person={p} tenant={tenantId}
              community={communityId} ru={ru} /> : tab !== "history" &&
              <p>{ru ? "Нет доступных данных" : "No available data"}</p>}
            <div hidden={tab !== "history"}>
            <h3>{ru ? "История заявок" : "Request history"}</h3>
            <p>{ru ? "Всего заявок" : "Total requests"} · {p.history.length}</p>
            <ol className="s4r6-list">
              {p.history.map((entry, index) => (
                <li key={index}>
                  <strong>{entry.kind === "JOIN" ? (ru ? "Вступление" : "Join") :
                    (ru ? "Дополнительный доступ" : "Additional access")} · {decision[entry.request]}</strong>
                  <p>{ru ? "Источник" : "Source"} · {source[entry.source]}</p>
                  {entry.resource && <p>{resource(entry.resource)}</p>}
                  <time dateTime={new Date(entry.created).toISOString()}>
                    {new Date(entry.created).toLocaleString(locale)}
                  </time>
                </li>
              ))}
            </ol>
          </div>
        </section>
      ))}
    </section>
  );
}
