import "../components/S4R6.css";
import { EntryModeSettings } from "./EntryModeSettings";
import { personalProjects, type PersonalProject, type Workspace } from "../api/ftProjects";
import { ProjectConnection } from "../components/ProjectConnection";
import { useEffect, useRef, useState } from "react";
import { readEntryProjection, type EntryProjectionResult } from "../api/entry";
import { readResources } from "../api/management";
import { useI18n } from "../i18n";
import { routeToPath } from "../router";
import { useSession } from "../state/sessionContext";

type Scope = { project: string; community: string };
type Group = { resource_id: string; name: string; state: string; role: string };
type EntryScope = Scope & { owner: boolean };

export function CommunityEntryPolicy(props: EntryScope) {
  const { subjectId, sessionId } = useSession();
  const en = useI18n().locale === "en";
  const [revision, refresh] = useState(0);
  const [open, toggle] = useState(false);
  return (
    <details onToggle={e => toggle(e.currentTarget.open)} data-testid="community-entry">
      <summary style={{ cursor: "pointer", paddingBlock: 12 }}>
        {en ? "Entry mode and application deadline" : "Режим вступления и срок оформления"}
      </summary>
      {open && <Groups key={JSON.stringify([props.project, props.community, subjectId, sessionId, props.owner, revision])}
        {...props} retry={() => refresh(n => n + 1)} />}
    </details>
  );
}

function Connection({ project, community }: Scope) {
  const en = useI18n().locale === "en";
  const [card, setCard] = useState<PersonalProject>();
  const [opening, wait] = useState(false);
  const [failed, fail] = useState(false);
  const pending = useRef<AbortController | null>(null);
  useEffect(() => () => pending.current?.abort(), []);

  // Resume only the selected active project. Never switch projects or promote a draft.
  function selected(w: Workspace) {
    return w.selected_project_id === project && w.projects.find(p =>
      p.project_id === project && p.community_id === community && p.state === "ACTIVE" &&
      !p.links_stale && p.connection_assurance === "DEVICE_ED25519_V1");
  }
  async function resume() {
    if (pending.current) return;
    const controller = new AbortController();
    pending.current = controller;
    const { signal } = controller;
    wait(true);
    fail(false);
    try {
      const before = await personalProjects({ op: "list" }, signal);
      if (signal.aborted) return;
      if (!selected(before)) throw Error();
      const after = await personalProjects({
        op: "activate", project_id: project, expected_version: before.version,
      }, signal);
      if (signal.aborted) return;
      const current = selected(after);
      if (!current || after.version !== before.version) throw Error();
      setCard(current);
    } catch {
      if (!signal.aborted) fail(true);
    } finally {
      pending.current = null;
      if (!signal.aborted) wait(false);
    }
  }

  if (card) return <ProjectConnection project={card} />;
  return <>
    <button type="button" disabled={opening} onClick={() => void resume()}>
      {opening ? (en ? "Checking project…" : "Проверяем проект…")
        : (en ? "Continue setup" : "Продолжить подключение")}
    </button>
    {failed && <p role="alert">{en ? "Reopen this project in My projects and try again."
      : "Откройте этот проект заново в разделе «Мои проекты» и повторите попытку."}</p>}
  </>;
}

function Groups({ project, community, owner, retry }: EntryScope & { retry: () => void }) {
  const en = useI18n().locale === "en";
  const [registered, setGroups] = useState<Group[]>();
  const [chosen, choose] = useState("");
  const [failed, fail] = useState(false);
  useEffect(() => {
    let live = true;
    readResources(project).then(({ result }) => {
      if (!live) return;
      const eligible = result.items.filter(g => g.community_id === community && g.resource_type === "GROUP");
      if (eligible.some(g => !g.resource_id.trim() || !g.name.trim()) ||
          new Set(eligible.map(g => g.resource_id)).size !== eligible.length) throw Error();
      setGroups(eligible);
    }).catch(() => { if (live) fail(true); });
    return () => { live = false; };
  }, [project, community]);
  if (failed) return <div role="alert">
    <p>{en ? "Cannot load groups." : "Не удалось загрузить группы."}</p>
    <button type="button" onClick={retry}>{en ? "Retry" : "Повторить"}</button>
  </div>;
  if (!registered) return <p role="status">{en ? "Loading groups…" : "Загружаем группы…"}</p>;
  const groups = registered.filter(g => g.state === "ACTIVE" || g.state === "VERIFIED");
  if (!groups.length) {
    const primary = registered.find(g => g.role === "PRIMARY");
    return <div data-s4r6="" className="stack-sm">
      <p role="status">{registered.length
        ? (en ? "Group registered. Verification is incomplete. Entry settings will be available after confirmation."
          : "Группа зарегистрирована. Проверка ещё не завершена. Настройки вступления откроются после подтверждения.")
        : (en ? "Connect and verify a group to open entry settings."
          : "Чтобы открыть настройки вступления, подключите и подтвердите группу.")}</p>
      {primary && <strong style={{ overflowWrap: "anywhere" }}><bdi>{primary.name}</bdi></strong>}
      {owner ? <Connection project={project} community={community} />
        : <p>{en ? "Ask the project owner to complete the connection."
          : "Попросите владельца проекта завершить подключение."}</p>}
      <button type="button" onClick={retry}>{en ? "Refresh group status" : "Обновить статус группы"}</button>
    </div>;
  }
  const group = groups.find(g => g.resource_id === chosen) ?? groups[0];
  return <>
    <label>{en ? "Group" : "Группа"}
      <select className="field-input" value={group.resource_id} onChange={e => choose(e.target.value)}>
        {groups.map(g => <option key={g.resource_id} value={g.resource_id}>{g.name}</option>)}
      </select>
    </label>
    <Policy key={group.resource_id} project={project} community={community} resource={group.resource_id} />
  </>;
}

// A published policy describes the selected mode, not current guard availability.
// Never infer an assignment from administrator or invitation rights.
function confirmedStrict(data: EntryProjectionResult) {
  const r = data.resource;
  const verified = r.guard_last_verified_at;
  return data.entry_settings?.strict_available === true &&
    r.resource_kind === "SUPERGROUP" && r.degraded === false &&
    r.bot_is_admin === true && r.can_invite_users === true &&
    r.guard_capable === "TRUE" && r.guard_assigned === "TRUE" &&
    typeof r.guard_bot_id === "string" && !!r.guard_bot_id.trim() &&
    typeof verified === "string" && Date.parse(verified) <= Date.parse(data.metadata.as_of);
}

function Policy({ project, community, resource }: Scope & { resource: string }) {
  const { locale, formatUtcDateTime } = useI18n();
  const en = locale === "en";
  const { subjectId, sessionId } = useSession();
  const [revision, reload] = useState(0);
  const [data, set] = useState<EntryProjectionResult | null>();
  useEffect(() => {
    set(undefined);
    const controller = new AbortController();
    const { signal } = controller;
    readEntryProjection({ tenantId: project, resourceId: resource, view: "ADMIN", signal })
      .then(({ result: p }) => {
        if (signal.aborted) return;
        if (p.view !== "ADMIN" || !Array.isArray(p.permitted_actions) ||
            ![p.metadata, p.resource].every(r => r.tenant_id === project &&
              r.community_id === community && r.resource_id === resource) ||
            (p.policy !== null && (p.policy.community_id !== community ||
              !["STRICT", "FLEXIBLE"].includes(p.policy.mode) ||
              !Number.isSafeInteger(p.policy.policy_revision) || p.policy.policy_revision < 1))) throw Error();
        if (p.entry_settings && !confirmedStrict(p)) {
          set({ ...p, entry_settings: { ...p.entry_settings, strict_available: false } });
        } else {
          set(p);
        }
      }).catch(() => { if (!signal.aborted) set(null); });
    return () => controller.abort();
  }, [project, community, resource, revision, subjectId, sessionId]);
  function refresh() {
    set(undefined);
    reload(n => n + 1);
  }
  if (data === undefined) return <p role="status">{en ? "Checking entry mode…" : "Проверяем режим…"}</p>;
  if (!data) return <div><p role="alert">{en ? "Cannot verify this group’s policy. Refresh the page."
    : "Не удалось проверить правила вступления этой группы. Обновите страницу."}</p>
    <button type="button" onClick={refresh}>{en ? "Retry" : "Повторить"}</button></div>;
  const policy = data.policy;
  const active = policy?.state === "PUBLISHED";
  const manage = data.permitted_actions.includes("entry.manage");
  const episode = data.local_decision;
  const deadline = episode?.submission_ttl_expires_at;
  const timed = episode?.community_id === community && episode.resource_id === resource &&
    episode.submission_state === "IN_PROGRESS" && episode.submission_id && typeof deadline === "string" &&
    Number.isFinite(Date.parse(deadline));
  return <div data-s4r6="" className="stack-sm">
    <strong>{!active ? (en ? "No published entry mode" : "Нет опубликованного режима вступления")
      : policy.mode === "STRICT" ? (en ? "Strict mode" : "Строгий режим")
      : (en ? "Flexible mode" : "Гибкий режим")}</strong>
    <details><summary>{en ? "How entry works" : "Как работает вступление"}</summary><p>{en ? "Strict mode checks admission before joining. Flexible mode permits direct entry with possible restrictions until completion."
      : "В строгом режиме допуск проверяется до вступления. В гибком возможен прямой вход с ограничениями до завершения оформления."}</p></details>
    {data.resource.degraded && <p role="alert">{en ? "Enforcement is not confirmed." : "Применение ограничений не подтверждено."}</p>}
    <p>{timed ? (en ? "Latest application deadline" : "Срок оформления последней попытки") + " · " + formatUtcDateTime(deadline)
      : (en ? "No confirmed deadline for the latest attempt." : "Срок последней попытки не подтверждён.")}</p>
    {timed && <p>{Date.parse(deadline) <= Date.parse(data.metadata.as_of)
      ? (en ? "Deadline passed." : "Срок истёк.")
      : (en ? "Application in progress." : "Оформление продолжается.")}</p>}
    {data.entry_settings && <div data-s4r6="" className="stack-sm" data-testid="strict-guard">
      <p role="status">{confirmedStrict(data)
        ? (en ? "Guard assignment verified at" : "Назначение защитного бота проверено") +
          " · " + formatUtcDateTime(data.resource.guard_last_verified_at!)
        : (en ? "Strict entry is not confirmed for this group." : "Доступность строгого входа для этой группы не подтверждена.")}</p>
      <button type="button" onClick={refresh}>
        {en ? "Recheck guard assignment" : "Проверить назначение бота повторно"}
      </button>
    </div>}
    {data.entry_settings ? <EntryModeSettings data={data} refresh={refresh} />
      : !manage ? <p>{en ? "View only" : "Доступен только просмотр"}</p>
      : !subjectId || subjectId.startsWith("subj-tg-") ?
        <p>{en ? "This session cannot verify a mode change." : "В этой сессии недоступно подтверждение смены режима."}</p>
      : active && <a className="btn btn-secondary" href={routeToPath({ kind: "entryControl" })}>
        {en ? "Select this group in Access control to confirm a change"
          : "Для смены режима выберите эту группу в разделе «Контроль доступа» и подтвердите действие"}
      </a>}
  </div>;
}
