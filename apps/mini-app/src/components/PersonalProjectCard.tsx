import { useHome } from "../state/homeContext";
import { useSession } from "../state/sessionContext";
import { readAccessProjection } from "../api/accessQueue";
import { fetchPortalProjection } from "../api/portal";
import { useEffect, useState } from "react";
import type { PersonalProject, ProjectEventKind } from "../api/ftProjects";
import { useI18n } from "../i18n";

export function ProjectDescription({ value, change, busy }: {
  value: string;
  change: (text: string) => void;
  busy: boolean;
}) {
  const ru = useI18n().locale === "ru";
  return (
    <label style={{ display: "grid", gap: 8 }}>
      {ru ? "Описание проекта" : "Project description"}
      <textarea
        rows={3}
        maxLength={2048}
        disabled={busy}
        value={value}
        onChange={(e) => change(e.target.value)}
        style={{ font: "inherit", padding: 12, borderRadius: 12, border: "1px solid var(--border-strong)", resize: "vertical" }}
      />
      <small>{ru
        ? "Необязательно. До 2048 символов. Описание может быть видно участникам сообщества."
        : "Optional. Up to 2048 characters. Community members may see this description."}</small>
    </label>
  );
}

export function PersonalProjectCard({ project, busy, editable, connection, save }: {
  project: PersonalProject;
  busy: boolean;
  editable: boolean;
  connection: () => void;
  save: (name: string, description: string) => void;
}) {
  const ru = useI18n().locale === "ru";
  const [editing, edit] = useState(false);
  const [name, rename] = useState(project.name);
  const [description, describe] = useState(project.description ?? "");
  if (project.description === undefined) return null;
  const problems = project.problem_resources;
  const total = project.resource_count;
  const pending = project.pending_connection_count;
  const resume = editable && project.primary_connection_pending && !project.links_stale &&
    project.connection_assurance === "DEVICE_ED25519_V1" && !project.connection_assurance_unavailable;
  const rights = problems?.filter(r => r.reason === "rights").length;
  const unchanged = name.trim() === project.name && description.trim() === project.description;
  if (!editing || !editable) {
    const card = (
      <>
        {project.state === "ACTIVE" && problems && rights !== undefined && (
          <section data-testid="project-statistics">
            <h3>{ru ? "Статистика проекта" : "Project statistics"}</h3>
            {typeof total === "number" && Number.isSafeInteger(total) && total >= problems.length &&
              <p>{ru ? "Ресурсы (кроме отключённых)" : "Resources excluding disabled ones"} · {total}</p>}
            {pending !== undefined && (
              <div>
                <p>{ru ? "Незавершённые подключения" : "Unfinished connections"} · {pending}</p>
                {pending > 0 && <>
                  <p>{ru ? "Настройка ещё идёт. Доступ не подтверждён." : "Setup is in progress. Access is unconfirmed."}</p>
                  {resume && <button type="button" disabled={busy} onClick={connection}>
                    {ru ? "Продолжить подключение группы" : "Continue group setup"}
                  </button>}
                  {editable && pending > (project.primary_connection_pending ? 1 : 0) &&
                    <p>{ru ? "Завершите проверку дополнительных ресурсов в разделе «Ресурсы проекта»."
                      : "Finish checking additional resources in Project resources."}</p>}
                </>}
              </div>
            )}
            <p>{ru ? "Проблемные ресурсы" : "Resources needing attention"} · {problems.length}</p>
            <ul>
              <li>{ru ? "Недостаточно прав" : "Insufficient permissions"} · {rights}</li>
              <li>{ru ? "Проверка не подтверждена" : "Unconfirmed checks"} · {problems.length - rights}</li>
            </ul>
          </section>
        )}
        <p style={{ whiteSpace: "pre-wrap", overflowWrap: "anywhere" }}>
          {project.description || (ru ? "Описание пока не добавлено." : "No description yet.")}
        </p>
        {project.recent_events && (
          <details>
            <summary>{ru ? "Последние события" : "Recent events"}</summary>
            <ol>
              {project.recent_events.map(({ at, kind }, index) => (
                <li key={index}>
                  {eventLabels[kind][ru ? 0 : 1]} · <time dateTime={new Date(at * 1000).toISOString()}>
                    {new Date(at * 1000).toLocaleString(ru ? "ru-RU" : "en-GB")}
                  </time>
                </li>
              ))}
            </ol>
          </details>
        )}
        {project.problem_resources && project.state === "ACTIVE" && (
          <section>
            <h3>{ru ? "Проблемные ресурсы" : "Resources needing attention"}</h3>
            {!project.problem_resources.length && <p>{ru ? "В списке нет отмеченных проблем." : "No issues flagged."}</p>}
            {project.problem_resources.map(({ name, reason, group }, index) => (
              <details key={index}>
                <summary>{name} · {reason === "rights"
                  ? (ru ? "Недостаточно прав" : "Insufficient permissions")
                  : (ru ? "Проверка не подтверждена" : "Check unconfirmed")}</summary>
                <p>{reason === "unconfirmed"
                  ? (ru ? "Повторите проверку ресурса в подключениях." : "Recheck the resource in connections.")
                  : ru ? "Проверьте, что бот назначен администратором и может приглашать участников."
                  : "Check that the bot is an administrator and can invite members."}</p>
                {group && editable && <>
                  <p>{ru ? "В подключениях выберите группу" : "In connections, select"} «{name}».</p>
                  <button type="button" disabled={busy} onClick={connection}>
                    {ru ? "К подключению группы" : "Go to group connection"}
                  </button>
                </>}
              </details>
            ))}
          </section>
        )}
        {editable && (
          <button className="at-link" type="button" disabled={busy} onClick={() => edit(true)}>
            {ru ? "Редактировать проект" : "Edit project"}
          </button>
        )}
      </>
    );
    if (project.state !== "ACTIVE" || !problems) return card;
    return (
      <details style={{ overflowWrap: "anywhere" }}>
        <summary style={{ cursor: "pointer", fontSize: 14 }}>
          {ru ? "Статистика" : "Statistics and details"}
          {!!pending && (ru ? " · Незавершённых подключений — " : " · Unfinished connections — ") + pending}
          {problems.length > 0 && (ru ? " · Проблемных — " : " · Need attention — ") + problems.length}
        </summary>
        {card}
      </details>
    );
  }
  return (
    <form style={{ display: "grid", gap: 12 }} onSubmit={(e) => {
      e.preventDefault();
      if (!busy && name.trim() && !unchanged) save(name.trim(), description.trim());
    }}>
      <label>
        {ru ? "Название проекта" : "Project name"}
        <input required maxLength={120} value={name} disabled={busy} onChange={(e) => rename(e.target.value)} />
      </label>
      <ProjectDescription value={description} change={describe} busy={busy} />
      <button disabled={busy || !name.trim() || unchanged}>
        {busy ? (ru ? "Сохраняем…" : "Saving…") : (ru ? "Сохранить изменения" : "Save changes")}
      </button>
      <button type="button" className="at-link" disabled={busy} onClick={() => {
        rename(project.name);
        describe(project.description ?? "");
        edit(false);
      }}>
        {ru ? "Отмена" : "Cancel"}
      </button>
    </form>
  );
}

const eventLabels: Record<ProjectEventKind, [string, string]> = {
  created: ["Проект создан", "Project created"],
  edited: ["Карточка обновлена", "Project details updated"],
  activated: ["Проект активирован", "Project activated"],
  registered: ["Ресурс зарегистрирован", "Resource registered"],
  verified: ["Права бота подтверждены", "Bot permissions verified"],
  unconfirmed: ["Права бота не подтверждены", "Bot permissions unconfirmed"],
  staged: ["Привязка подготовлена", "Binding staged"],
  connected: ["Бот подключён", "Bot connected"],
  disconnected: ["Бот отключён", "Bot disconnected"],
};

export function HomeProjectFacts({ project }: { project: PersonalProject }) {
  const ru = useI18n().locale === "ru";
  const home = useHome();
  const { subjectId, sessionKey } = useSession();
  const events = project.recent_events ?? [];
  const latest = events[0];
  const connection = events.find(e => ["connected", "disconnected", "staged", "verified", "unconfirmed"].includes(e.kind));
  const current = subjectId && sessionKey && home.homeContext?.subject_id === subjectId &&
    !home.lastError && !home.isOffline && home.viewState === "READY" &&
    home.activeProject?.state === "ACTIVE" && home.activeProject.project_id === project.project_id &&
    home.activeCommunityId === project.community_id && home.activeProject.community_id === project.community_id;
  const tickets = home.hasPermittedAction("portal.support.self") ||
    home.hasPermittedAction("CR-11.ticket.create.v1");
  const requests = home.hasPermittedAction("access.read");
  const eventLine = (event: typeof latest) => (
    <small>{eventLabels[event.kind][ru ? 0 : 1]} · {new Date(event.at * 1000).toLocaleString(
      ru ? "ru-RU" : "en-GB", { dateStyle: "short", timeStyle: "short" })}</small>
  );
  return <>
    {latest && eventLine(latest)}
    {connection && connection !== latest && eventLine(connection)}
    {!!project.pending_connection_count && (
      <small>{ru ? "Незавершённые подключения" : "Unfinished connections"} · {project.pending_connection_count}</small>
    )}
    {!!project.problem_resources?.length && (
      <small>{ru ? "Проблемные ресурсы" : "Resources needing attention"} · {project.problem_resources.length}</small>
    )}
    {current && (tickets || requests) && <HomeCounts
      key={JSON.stringify([sessionKey, subjectId, project.project_id, project.community_id, tickets, requests, home.lastCorrelationId])}
      tenant={project.project_id} community={project.community_id} subject={subjectId}
      tickets={tickets} requests={requests} ru={ru} />}
  </>;
}

function HomeCounts({ tenant, community, subject, tickets, requests, ru }: {
  tenant: string; community: string; subject: string; tickets: boolean; requests: boolean; ru: boolean;
}) {
  const [mine, setMine] = useState<{ total: number; fresh: number } | null>();
  const [pending, setPending] = useState<number | null>();
  useEffect(() => {
    const controller = new AbortController();
    const { signal } = controller;
    // Optional reads may be denied independently. Never substitute zero on failure.
    if (tickets) void fetchPortalProjection(tenant, { communityId: community, signal })
      .then(({ result: p }) => {
        if (!signal.aborted && p.tenant_id === tenant && p.community_id === community &&
            p.subject_id === subject && Array.isArray(p.permitted_actions) &&
            p.permitted_actions.includes("portal.support.self") && Array.isArray(p.tickets) &&
            p.tickets.every(t => t.author_subject_id === subject && t.tenant_id === tenant &&
              t.community_id === community && typeof t.state === "string" && t.state.length > 0 &&
              Number.isSafeInteger(t.version) && t.version > 0)) {
          // CR-11 also returns OPEN after escalation or reopening, at a later version.
          setMine({
            total: p.tickets.length,
            fresh: p.tickets.filter(t => t.state === "OPEN" && t.version === 1).length,
          });
        } else if (!signal.aborted) setMine(null);
      }).catch(() => { if (!signal.aborted) setMine(null); });
    if (requests) void readAccessProjection({ tenantId: tenant, view: "QUEUE", signal })
      .then(({ result: q }) => {
        if (!signal.aborted && q.tenant_id === tenant && q.view === "QUEUE" &&
            q.resource_id === null && Array.isArray(q.permitted_actions) &&
            q.permitted_actions.includes("access.read") && Number.isSafeInteger(q.counts?.pending) &&
            q.counts.pending >= 0) setPending(q.counts.pending);
        else if (!signal.aborted) setPending(null);
      }).catch(() => { if (!signal.aborted) setPending(null); });
    return () => controller.abort();
  }, [tenant, community, subject, tickets, requests]);
  // Keep the same rows and wrapping while independent reads settle. The
  // label may wrap on narrow screens, but the value always has the same slot.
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
    {requests && count(ru ? "Заявки на рассмотрении" : "Pending requests", pending)}
  </>;
}
