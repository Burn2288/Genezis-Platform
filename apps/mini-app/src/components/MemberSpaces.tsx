import "../components/s4.css";
import { useEffect, useRef, useState } from "react";
import { ftRequest } from "../api/ftRequest";

type Props = { projectId: string; communityId: string; locale: "ru" | "en" };
const labels = {
  AVAILABLE: { ru: "Можно подать заявку", en: "Open for requests" },
  PENDING: { ru: "Заявка на рассмотрении", en: "Request pending" },
  GRANTED: { ru: "Доступ открыт", en: "Access granted" },
  REVOKED: { ru: "Доступ отозван", en: "Access revoked" },
};
type Space = {
  resource_id: string;
  name: string;
  state: keyof typeof labels;
  pending_request_id?: string;
  pending_version?: number;
};

function canCancel(space: Space) {
  return space.state === "PENDING" && typeof space.pending_request_id === "string" &&
    space.pending_request_id.trim().length > 0 && typeof space.pending_version === "number" &&
    Number.isSafeInteger(space.pending_version) && space.pending_version > 0;
}

export function MemberSpaces({ projectId, communityId, locale }: Props) {
  return <Catalog key={JSON.stringify([projectId, communityId])} projectId={projectId} locale={locale} />;
}

function Catalog({ projectId, locale }: Pick<Props, "projectId" | "locale">) {
  const ru = locale === "ru";
  const [filter, setFilter] = useState<Space["state"]>();
  const [spaces, setSpaces] = useState<Space[]>();
  const [busy, setBusy] = useState(true);
  const [error, setError] = useState<"denied" | "read" | "request">();
  const [confirming, setConfirming] = useState<Space>();
  const [notice, setNotice] = useState<"submitted" | "cancelled">();
  const flight = useRef<AbortController | null>(null);

  async function refresh(space?: Space) {
    if (flight.current) return;
    if (space && space.state !== "AVAILABLE" && (space !== confirming || !canCancel(space))) return;
    setConfirming(undefined);
    const controller = new AbortController();
    flight.current = controller;
    const { signal } = controller;
    setBusy(true);
    setError(undefined);
    setNotice(undefined);
    let requesting = space !== undefined;
    try {
      if (space?.state === "PENDING") {
        const result = await ftRequest<{ cancelled: boolean }>("projects", {
          op: "cancel_space_request", project_id: projectId, resource_id: space.resource_id,
          request_id: space.pending_request_id, expected_version: space.pending_version,
          operation_id: crypto.randomUUID(),
        }, signal);
        if (signal.aborted) return;
        if (result.cancelled !== true) throw new Error();
        requesting = false;
        setNotice("cancelled");
      } else if (space) {
        const result = await ftRequest<{ requested: boolean }>("projects", {
          op: "request_space", project_id: projectId, resource_id: space.resource_id,
          operation_id: crypto.randomUUID(),
        }, signal);
        if (signal.aborted) return;
        if (result.requested !== true) throw new Error();
        requesting = false;
        setNotice("submitted");
      }
      const result = await ftRequest<{ spaces: Space[] }>("projects", {
        op: "member_spaces", project_id: projectId,
      }, signal);
      if (!Array.isArray(result.spaces) || !result.spaces.every(s =>
        typeof s?.resource_id === "string" && s.resource_id.trim() &&
        typeof s.name === "string" && Object.hasOwn(labels, s.state)
      )) throw new Error();
      if (!signal.aborted) setSpaces(result.spaces);
    } catch (e) {
      if (signal.aborted) return;
      setSpaces(undefined);
      setError(e instanceof Error && e.message === "403" ? "denied" : requesting ? "request" : "read");
    } finally {
      if (flight.current === controller) {
        flight.current = null;
        setBusy(false);
      }
    }
  }

  useEffect(() => {
    void refresh();
    return () => {
      flight.current?.abort();
      flight.current = null;
    };
  }, []);

  const visible = spaces?.filter(space => !filter || filter === space.state);
  return (
    <section className="r3-card s4-panel stack-sm s3-scope" style={{ overflowWrap: "anywhere" }}>
      <button type="button" disabled={busy} onClick={() => void refresh()}>
        {busy ? (ru ? "Подождите…" : "Please wait…") : (ru ? "Обновить" : "Refresh")}
      </button>
      {notice === "cancelled" && <p role="status">{ru ? "Заявка отменена." : "Request cancelled."}</p>}
      {notice === "submitted" && <p role="status">{ru ? "Заявка отправлена." : "Request submitted."}</p>}
      {error && <p role="alert">{error === "denied"
        ? (ru ? "Попросите владельца проекта включить каталог." : "Ask the project owner to enable the catalog.")
        : error === "request"
          ? (ru ? "Статус заявки неизвестен. Обновите каталог перед повторной попыткой." : "Request status unknown. Refresh before retrying.")
          : (ru ? "Не удалось загрузить каталог. Попробуйте обновить." : "Could not load the catalog. Try refreshing.")}</p>}
      {spaces?.length === 0 && <p>{ru ? "Дополнительных разделов пока нет." : "No additional spaces yet."}</p>}
      {!!spaces?.length && <div className="s4-controls">
        {(["AVAILABLE","PENDING","GRANTED","REVOKED"] as const).map(state => {
          const count = spaces.filter(s => s.state === state).length;
          return count || state === filter ? <button type="button" key={state} disabled={busy || !!confirming}
            aria-pressed={filter === state} onClick={() => setFilter(state === filter ? undefined : state)}>
            {labels[state][locale]} · {count}
          </button> : null;
        })}
        {filter && <button type="button" disabled={busy || !!confirming} onClick={() => setFilter(undefined)}>
          {ru ? "Показать все" : "Show all"}
        </button>}
      </div>}
      {filter && !visible?.length && spaces && !error && !busy && <p role="status">{ru ? "По этому фильтру ничего нет" : "No spaces match this filter"}</p>}
      <div className="s3-register">{visible?.map(space => (
        <div key={space.resource_id} className="s4-item stack-xs">
          <strong><bdi>{space.name}</bdi></strong>
          <small>{labels[space.state][locale]}</small>
          {canCancel(space) && (confirming === space ? (
            <div className="stack-xs">
              <p>{ru ? "Отменить заявку на доступ к этому разделу?" : "Cancel your access request for this section?"}</p>
              <button type="button" disabled={busy} onClick={() => void refresh(space)}>
                {ru ? "Подтвердить отмену" : "Confirm cancellation"}
              </button>
              <button type="button" disabled={busy} onClick={() => setConfirming(undefined)}>
                {ru ? "Оставить заявку" : "Keep request"}
              </button>
            </div>
          ) : (
            <button type="button" disabled={busy} onClick={() => setConfirming(space)}>
              {ru ? "Отменить заявку" : "Cancel request"}
            </button>
          ))}
          {space.state === "AVAILABLE" && (
            <button type="button" disabled={busy} onClick={() => void refresh(space)}>
              {ru ? "Запросить доступ" : "Request access"}
            </button>
          )}
        </div>
      ))}</div>
    </section>
  );
}
