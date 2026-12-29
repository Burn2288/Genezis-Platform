import { HomeCounts } from "./HomeCounts";
import { useState } from "react";
import { useHome } from "../state/homeContext";
import { useSession } from "../state/sessionContext";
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
        placeholder={ru ? "Например, встречи и обсуждения книг" : "For example, book meetups and discussions"}
        maxLength={2048}
        disabled={busy}
        value={value}
        onChange={(e) => change(e.target.value)}
        style={{ font: "inherit", padding: 12, borderRadius: 12, border: "1px solid var(--border-strong)", resize: "vertical" }}
      />
      <small className="r6-meta">{value.length} / 2048 · {ru
        ? "Необязательно. Описание может быть видно участникам сообщества."
        : "Optional. Community members may see this description."}</small>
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
    <form className="r4-form" data-r4-level="edit-project" style={{ display: "grid", gap: 12 }} onSubmit={(e) => {
      e.preventDefault();
      if (!busy && name.trim() && !unchanged) save(name.trim(), description.trim());
    }}>
      <label>
        {ru ? "Название проекта" : "Project name"}
        <input required maxLength={120} value={name} disabled={busy} onChange={(e) => rename(e.target.value)} />
      </label>
      <ProjectDescription value={description} change={describe} busy={busy} />
      <button className="r4-primary" disabled={busy || !name.trim() || unchanged}>
        {busy ? (ru ? "Сохраняем…" : "Saving…") : (ru ? "Сохранить изменения" : "Save changes")}
      </button>
      <button data-r4-back type="button" className="r4-back" disabled={busy} onClick={() => {
        rename(project.name);
        describe(project.description ?? "");
        edit(false);
      }}>
        {ru ? "Отмена" : "Cancel"}
      </button>
    </form>
  );
}

export const eventLabels: Record<ProjectEventKind|"archived"|"restored", [string, string]> = {
  archived: ["В архиве","Archived"],
  restored: ["Проект восстановлен","Project restored"],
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
  const canSeeTickets = home.hasPermittedAction("portal.support.self") ||
    home.hasPermittedAction("CR-11.ticket.create.v1");
  const canSeeQueue = home.hasPermittedAction("CR-11.ticket.list.v1");
  const linked = project.project_session_linked !== false;
  const tickets = linked && canSeeTickets;
  const queue = linked && canSeeQueue;
  const requests = home.hasPermittedAction("access.read");
  const selfRequests = home.hasPermittedAction("access.self");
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
    {current && !linked && (canSeeTickets || canSeeQueue) &&
      <small>{ru ? "Откройте проект, чтобы увидеть обращения" : "Open the project to see tickets"}</small>}
    {current && (tickets || queue || requests || selfRequests) && <HomeCounts
      key={JSON.stringify([sessionKey, subjectId, project.project_id, project.community_id, tickets, queue, requests, selfRequests, home.lastCorrelationId])}
      tenant={project.project_id} community={project.community_id} subject={subjectId}
      tickets={tickets} queue={queue} requests={requests} ru={ru} />}
  </>;
}

export function ProjectListRow({ project, status, last, busy, open }: {
  project: PersonalProject;
  status: string;
  last?: string;
  busy: boolean;
  open: () => void;
}) {
  const { locale, t } = useI18n();
  const ru = locale === "ru";
  const { subjectId } = useSession();
  const { homeContext, lastError } = useHome();
  const role = subjectId && !lastError && homeContext?.subject_id === subjectId
    ? homeContext.projects.find(item => item.project_id === project.project_id &&
        item.community_id === project.community_id && item.state === "ACTIVE")?.presentation_role
    : undefined;
  const facts = [role && t.roles[role]?.title];
  if (project.state === "ACTIVE") {
    if (project.links_stale || project.connection_assurance_unavailable) {
      facts.push(ru ? "Проверьте подключения" : "Review connections");
    } else {
      if (project.binding_id) facts.push(ru ? "Бот привязан" : "Bot linked");
      if (project.resource_id) facts.push(ru ? "Группа добавлена" : "Group added");
      if (project.primary_connection_pending) facts.push(ru ? "Идёт настройка" : "Setup pending");
    }
  }
  return <button type="button" className="r51-row r3-project-row" data-last-opened={last ? "true" : undefined}
    disabled={busy || project.state === "DISABLED"} onClick={open}>
    <span className="ft-project-name">
      <span className="r5-project-heading">
        <bdi className="r51-title" title={project.name}>{project.name}</bdi>
        <small className="r51-chip" data-project-state={project.state}>{status}</small>
      </span>
      {facts.some(Boolean) && <small className="r51-meta">{facts.filter(Boolean).join(" · ")}</small>}
      {last && <small className="r51-meta" data-testid="last-opened-project">{last}</small>}
    </span>
    {project.state !== "DISABLED" && <span aria-hidden="true">›</span>}
  </button>;
}
