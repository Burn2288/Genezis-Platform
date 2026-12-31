import { useEffect, useState } from "react";
import { callContract, newRequestId } from "../api/client";

type Source = "ticket_history" | "failed_operations";
export type NoticeLink = (source: Source, project: string, id: string) => React.ReactNode;
type Notice = { source: Source; id: string; project: string; at: number };
type Page = { items: Record<string, unknown>[]; offset: number; limit: number; total: number };

// Use only the first authorized page of each history. Never filter the history itself.
async function recent(source: Source): Promise<Notice[]> {
  const tickets = source === "ticket_history";
  const limit = tickets ? 20 : 25;
  const { result } = await callContract<Page>("FT.platform.admin.v1", {
    request_id: newRequestId("platform-notices"), operation: source, offset: 0,
  }, { mutation: true });
  if (result.offset !== 0 || result.limit !== limit || !Number.isSafeInteger(result.total) ||
      result.total < 0 || !Array.isArray(result.items) ||
      result.items.length !== Math.min(limit, result.total)) throw Error();
  return result.items.flatMap(row => {
    const id = tickets ? row.id : row.event_id;
    const project = tickets ? row.project : row.project_id;
    const at = tickets ? row.created : row.created_at;
    if (typeof id !== "string" || !id.trim() || typeof project !== "string" || !project.trim() ||
        typeof at !== "number" || !Number.isSafeInteger(at) || at < 1 || at > 253402300799 ||
        (tickets ? typeof row.status !== "string" : row.state !== "FAILED")) throw Error();
    if (tickets && row.status !== "OPEN") return [];
    return [{ source, id, project, at }];
  });
}

export function PlatformNotifications({ ru, tickets, failures, related, group, topic }: {
  group?: string;
  topic?: string;
  related?: NoticeLink;
  ru: boolean; tickets: boolean; failures: boolean;
}) {
  const [feed, set] = useState<{ rows: Notice[]; errors: Source[] }>();
  useEffect(() => {
    let current = true;
    const sources: Source[] = [];
    if (tickets) sources.push("ticket_history");
    if (failures) sources.push("failed_operations");
    set(undefined);
    void Promise.allSettled(sources.map(recent)).then(results => {
      if (!current) return;
      const rows: Notice[] = [];
      const errors: Source[] = [];
      results.forEach((result, i) => {
        if (result.status === "fulfilled") rows.push(...result.value);
        else errors.push(sources[i]);
      });
      set({ rows: rows.sort((a, b) => b.at - a.at).slice(0, 10), errors });
    });
    return () => { current = false; };
  }, [tickets, failures]);
  if (!tickets && !failures) return null;
  const label = (s: Source) => s === "ticket_history"
    ? (ru ? "Новое обращение" : "New ticket") : (ru ? "Ошибка операции" : "Operation failure");
  return <section className="r6-stack" data-testid="platform-notifications" aria-label={ru ? "События платформы" : "Platform events"}>
    {!feed && <p role="status">{ru ? "Загрузка…" : "Loading…"}</p>}
    {feed?.errors.map(s => <p role="alert" key={s}>{label(s)} · {ru ? "Не удалось загрузить" : "Could not load"}</p>)}
    {feed && !feed.errors.length && !feed.rows.length && <p>{ru ? "Нет уведомлений" : "No notifications"}</p>}
    {!!feed?.rows.length && <div className="r6-list r6-feed">
      {feed.rows.map(row => <article className="r6-row" key={JSON.stringify([row.source, row.project, row.id])}>
        <div className="r6-copy">
          <strong>{label(row.source)}</strong>
          <small className="r6-meta">{ru ? "Проект · " : "Project · "}<bdi>{row.project}</bdi></small>
          <small className="r6-meta"><bdi>{row.id}</bdi></small>
          <time dateTime={new Date(row.at * 1000).toISOString()} className="r6-meta">
            {new Date(row.at * 1000).toLocaleString(ru ? "ru-RU" : "en-GB", { dateStyle: "short", timeStyle: "short" })}
          </time>
        </div>
        {group && <details>
          <summary>{ru ? "Копия в Telegram · предпросмотр" : "Telegram copy · preview"}</summary>
          <p>{ru ? "Группа" : "Group"} <bdi>{group}</bdi>
            {topic && <> · {ru ? "Тема" : "Topic"} <bdi>{topic}</bdi></>}</p>
          <p>GENEZIS · {label(row.source)} · {new Date(row.at * 1000).toISOString()}</p>
          <small>{ru ? "Без отправки" : "Not sent"}</small>
        </details>}
        {related?.(row.source, row.project, row.id)}
      </article>)}
    </div>}
    {!!feed?.rows.length && <small className="r6-meta">{ru ? "До 10 последних событий из доступной истории." : "Up to 10 recent events from available history."}</small>}
  </section>;
}
