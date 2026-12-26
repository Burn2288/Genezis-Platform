import { useEffect, useRef, useState } from "react";
import { ftRequest } from "../api/ftRequest";

type Props = { projectId: string; communityId: string; locale: "ru" | "en" };
const labels = {
  AVAILABLE: { ru: "Можно подать заявку", en: "Open for requests" },
  PENDING: { ru: "Заявка на рассмотрении", en: "Request pending" },
  GRANTED: { ru: "Доступ открыт", en: "Access granted" },
  REVOKED: { ru: "Доступ отозван", en: "Access revoked" },
};
type Space = { resource_id: string; name: string; state: keyof typeof labels };

export function MemberSpaces({ projectId, communityId, locale }: Props) {
  return <Catalog key={JSON.stringify([projectId, communityId])} projectId={projectId} locale={locale} />;
}

function Catalog({ projectId, locale }: Pick<Props, "projectId" | "locale">) {
  const ru = locale === "ru";
  const [spaces, setSpaces] = useState<Space[]>();
  const [busy, setBusy] = useState(true);
  const [error, setError] = useState<"denied" | "read" | "request">();
  const [sent, setSent] = useState(false);
  const flight = useRef<AbortController | null>(null);

  async function refresh(resourceId?: string) {
    if (flight.current) return;
    const controller = new AbortController();
    flight.current = controller;
    const { signal } = controller;
    setBusy(true);
    setError(undefined);
    setSent(false);
    let requesting = resourceId !== undefined;
    try {
      if (requesting) {
        const result = await ftRequest<{ requested: boolean }>("projects", {
          op: "request_space", project_id: projectId, resource_id: resourceId,
          operation_id: crypto.randomUUID(),
        }, signal);
        if (signal.aborted) return;
        if (result.requested !== true) throw new Error();
        requesting = false;
        setSent(true);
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

  return (
    <section className="card-subtle stack-sm" style={{ overflowWrap: "anywhere" }}>
      <h3>{ru ? "Дополнительные разделы" : "Additional spaces"}</h3>
      <button type="button" disabled={busy} onClick={() => void refresh()}>
        {busy ? (ru ? "Подождите…" : "Please wait…") : (ru ? "Обновить" : "Refresh")}
      </button>
      {sent && <p role="status">{ru ? "Заявка отправлена." : "Request submitted."}</p>}
      {error && <p role="alert">{error === "denied"
        ? (ru ? "Попросите владельца проекта включить каталог." : "Ask the project owner to enable the catalog.")
        : error === "request"
          ? (ru ? "Статус заявки неизвестен. Обновите каталог перед повторной попыткой." : "Request status unknown. Refresh before retrying.")
          : (ru ? "Не удалось загрузить каталог. Попробуйте обновить." : "Could not load the catalog. Try refreshing.")}</p>}
      {spaces?.length === 0 && <p>{ru ? "Дополнительных разделов пока нет." : "No additional spaces yet."}</p>}
      {spaces?.map(space => (
        <div key={space.resource_id} className="stack-xs">
          <strong><bdi>{space.name}</bdi></strong>
          <small>{labels[space.state][locale]}</small>
          {space.state === "AVAILABLE" && (
            <button type="button" disabled={busy} onClick={() => void refresh(space.resource_id)}>
              {ru ? "Запросить доступ" : "Request access"}
            </button>
          )}
        </div>
      ))}
    </section>
  );
}
