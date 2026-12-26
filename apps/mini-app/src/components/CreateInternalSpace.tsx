import { useEffect, useRef, useState } from "react";
import { personalProjects } from "../api/ftProjects";
import { ftRequest } from "../api/ftRequest";

export function CreateInternalSpace({ project, community, ru, reload }: {
  project: string;
  community: string;
  ru: boolean;
  reload: (id: string, signal: AbortSignal) => Promise<boolean>;
}) {
  const [owned, setOwned] = useState(false);
  const [busy, wait] = useState(false);
  const [status, report] = useState("");
  const flight = useRef<AbortController | null>(null);
  const attempt = useRef<{ key: string; id: string } | null>(null);
  useEffect(() => {
    const controller = new AbortController();
    void personalProjects({ op: "list" }, controller.signal).then(({ projects }) => {
      if (!controller.signal.aborted) setOwned(projects.some(p =>
        p.project_id === project && p.community_id === community &&
        p.state === "ACTIVE" && !p.links_stale));
    }).catch(() => setOwned(false));
    return () => {
      controller.abort();
      flight.current?.abort();
    };
  }, [project, community]);

  if (!owned) return null;
  return <details className="card stack-sm">
    <summary>{ru ? "Добавить пространство приложения" : "Add app space"}</summary>
    <form className="stack-sm" onSubmit={async e => {
      e.preventDefault();
      if (flight.current) return;
      const form = e.currentTarget;
      const fields = new FormData(form);
      const name = String(fields.get("name") ?? "").trim();
      const interest_tags = [...new Set(String(fields.get("tags") ?? "")
        .split(",").map(tag => tag.trim()).filter(Boolean))];
      if (!name) return report(ru ? "Введите название." : "Enter a name.");
      const controller = new AbortController();
      flight.current = controller;
      wait(true);
      report("");
      try {
        const key = JSON.stringify([name, interest_tags]);
        if (attempt.current?.key !== key) attempt.current = { key, id: crypto.randomUUID() };
        const result = await ftRequest<{ resource_id: string; name: string }>("projects", {
          op: "create_space", project_id: project, name, interest_tags, operation_id: attempt.current.id,
        }, controller.signal);
        if (controller.signal.aborted) return;
        if (!result.resource_id?.trim() || !result.name?.trim()) throw Error();
        attempt.current = null;
        form.reset();
        const visible = await reload(result.resource_id, controller.signal);
        report(visible ? (ru ? "Пространство добавлено." : "Space added.")
          : (ru ? "Пространство создано. Обновите каталог." : "Space created. Refresh the catalog."));
      } catch {
        if (!controller.signal.aborted) report(ru
          ? "Создание не подтверждено. Проверьте каталог перед повтором."
          : "Creation unconfirmed. Check the catalog before retrying.");
      } finally {
        flight.current = null;
        wait(false);
      }
    }}>
      <small>{ru ? "Доступ участникам выдаётся отдельно. Чат Telegram не создаётся."
        : "Member access is granted separately. No Telegram chat is created."}</small>
      <label>{ru ? "Название" : "Name"}<input name="name" required disabled={busy} /></label>
      <label>{ru ? "Теги интересов через запятую" : "Interest tags, comma-separated"}
        <input name="tags" disabled={busy} /></label>
      <button disabled={busy}>{ru ? "Создать пространство" : "Create space"}</button>
      <span role="status">{status}</span>
    </form>
  </details>;
}
