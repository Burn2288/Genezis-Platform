import { useEffect, useRef, useState } from "react";
import { personalProjects } from "../api/ftProjects";
import { ftRequest } from "../api/ftRequest";

export function CreateInternalSpace({ project, community, ru, reload }: {
  project: string;
  community: string;
  ru: boolean;
  reload: (id: string, signal: AbortSignal) => Promise<boolean>;
}) {
  const [access, setAccess] = useState<"checking" | "ready" | "reopen" | "denied" | "error">("checking");
  const [retry, setRetry] = useState(0);
  const [busy, wait] = useState(false);
  const [status, report] = useState("");
  const flight = useRef<AbortController | null>(null);
  const attempt = useRef<{ key: string; id: string } | null>(null);
  useEffect(() => {
    const controller = new AbortController();
    void personalProjects({ op: "list" }, controller.signal).then(({ projects, selected_project_id }) => {
      if (controller.signal.aborted) return;
      const match = projects.find(p => p.project_id === project && p.community_id === community);
      if (!match || match.state !== "ACTIVE") return setAccess("denied");
      setAccess(selected_project_id === project && match.project_session_linked === true && !match.links_stale
        ? "ready" : "reopen");
    }).catch(error => {
      if (!controller.signal.aborted) setAccess(error instanceof Error && error.message === "403" ? "denied" : "error");
    });
    return () => {
      controller.abort();
      flight.current?.abort();
    };
  }, [project, community, retry]);

  const title = ru ? "Добавить пространство приложения" : "Add app space";
  if (access !== "ready") {
    const message = {
      checking: ru ? "Проверяем доступ…" : "Checking access…",
      denied: ru ? "Создавать пространства может владелец активного проекта с правом управления доступом."
        : "Only the active project owner with access management rights can add spaces.",
      reopen: ru ? "Откройте этот проект заново в списке проектов и вернитесь в каталог."
        : "Reopen this project from the project list, then return to the catalog.",
      error: ru ? "Не удалось проверить доступ к проекту." : "Could not check project access.",
    }[access];
    return <section className="stack-sm">
      <h3>{title}</h3>
      <p role="status">{message}</p>
      {access !== "checking" && <button type="button" className="btn btn-secondary touch-target"
        onClick={() => { setAccess("checking"); setRetry(n => n + 1); }}>
        {ru ? "Проверить снова" : "Check again"}
      </button>}
    </section>;
  }
  return <section className="stack-sm">
    <h3>{title}</h3>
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
      } catch (error) {
        if (controller.signal.aborted) return;
        if (error instanceof Error && error.message === "403") return setAccess("denied");
        if (error instanceof Error && error.message === "400") return report(ru
          ? "Проверьте название и теги. Используйте до 16 тегов по 64 символа без угловых скобок."
          : "Check the name and tags. Use up to 16 tags of 64 characters each without angle brackets.");
        report(ru
          ? "Создание не подтверждено. Проверьте каталог перед повтором."
          : "Creation unconfirmed. Check the catalog before retrying.");
      } finally {
        flight.current = null;
        wait(false);
      }
    }}>
      <small>{ru ? "Доступ участникам выдаётся отдельно. Чат Telegram не создаётся."
        : "Member access is granted separately. No Telegram chat is created."}</small>
      <label>{ru ? "Название" : "Name"}<input name="name" maxLength={120} required disabled={busy} /></label>
      <label>{ru ? "Теги интересов через запятую" : "Interest tags, comma-separated"}
        <input name="tags" disabled={busy} /></label>
      <button className="btn btn-primary touch-target" disabled={busy}>{ru ? "Создать пространство" : "Create space"}</button>
      <span role="status">{status}</span>
    </form>
  </section>;
}
