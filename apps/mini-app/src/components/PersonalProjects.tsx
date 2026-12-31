import { ArchivedProjects, LifecycleAction } from "./ProjectArchive";
import { DraftManagement } from "./DraftManagement";
import { OwnerWorkspace } from "./OwnerWorkspace";
import "./PersonalProjects.css";
import "./R82Projects.css";
import { R7Hint } from "./R7Support";
import { ResourceConnectionContext } from "./ResourceConnectionContext";
import { useHome } from "../state/homeContext";
import { FtProjectQuota } from "./FtProjectQuota";
import { useSession } from "../state/sessionContext";
import { useI18n } from "../i18n";
import { CommandGroups } from "./CommandGroups";
import { useDraft } from "./sessionDraft";
import { useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { newIdempotencyKey } from "../api/client";
import {
  personalProjects,
  steps as projectSteps,
  type Command,
  type Step,
  type Workspace,
} from "../api/ftProjects";
import { R3Title } from "./R3";
import { ProjectListRow, PersonalProjectCard, ProjectDescription } from "./PersonalProjectCard";
import { PersonalRulePreparation } from "../screens/RulesView";
import { ProjectConnection } from "./ProjectConnection";

const messages = {
  ru: {
    steps: { ...projectSteps, resource: "Группа" },
    status: { ACTIVE: "Активен", STAGED: "Черновик", DISABLED: "Отключён" },
    step: (n: number) => `Шаг ${n} из 4`,
    expired: "Срок входа истёк. Откройте приложение снова.",
    denied: "Нет доступа к этому проекту. Обновите список доступных проектов.",
    conflict:
      "Проекты изменились в другом окне. Обновите список перед продолжением.",
    invalid: "Проверьте название и выбранный проект.",
    unconfirmed:
      "Не удалось подтвердить изменение. Проверьте список перед повторной попыткой.",
    loadFailed: "Не удалось загрузить проекты. Попробуйте ещё раз.",
    check: "Проверьте подключения",
    groupBot: "Группа и бот",
    unavailable: "Недоступен",
    lastOpened: "Последний открытый проект",
    resume: "Продолжить",
    resumeConnection: "Продолжить подключение",
    selected: "Выбран",
    open: "Открыть",
    review: "Проверить список",
    projects: "Ваши проекты",
    community: "Ваше сообщество",
    intro: "Настройте группы и ботов Telegram для своих проектов.",
    welcome:
      "В GENEZIS можно подключить группу Telegram, настроить ответы бота и управлять доступом участников.",
    create: "Создать проект",
    loading: "Загружаем проекты…",
    all: "Все проекты",
    name: "Название проекта",
    example: "Например, Книжный клуб",
    hint: "До 120 символов. Откройте созданный черновик и активируйте проект, чтобы подключить группу и бота.",
    creating: "Создаём…",
    progress: "Текущий шаг настройки",
    inactive:
      "Проект ещё не активирован. После активации можно подключить группу и бота.",
    opening: "Открываем проект…",
    activate: "Активировать проект",
    openProject: "Открыть проект",
    next: "Следующий шаг",
    previous: "Предыдущий шаг",
    personal: "Личные проекты",
    empty: "Личных проектов пока нет.",
    refresh: "Обновить список",
  },
  en: {
    steps: {
      project: "Project",
      resource: "Group",
      bot: "Bot",
      commands: "Commands",
    },
    status: { ACTIVE: "Active", STAGED: "Draft", DISABLED: "Disabled" },
    step: (n: number) => `Step ${n} of 4`,
    expired: "Your session expired. Reopen the app.",
    denied: "You don’t have access to this project. Refresh your project list.",
    conflict:
      "Your projects changed in another window. Refresh the list to continue.",
    invalid: "Check the project name and selection.",
    unconfirmed:
      "We couldn’t confirm the change. Check the list before trying again.",
    loadFailed: "Couldn’t load projects. Try again.",
    check: "Check connections",
    groupBot: "Group and bot",
    unavailable: "Unavailable",
    lastOpened: "Last opened project",
    resume: "Continue",
    resumeConnection: "Continue setup",
    selected: "Selected",
    open: "Open",
    review: "Check list",
    projects: "Your projects",
    community: "Your community",
    intro: "Set up Telegram groups and bots for your projects.",
    welcome:
      "With GENEZIS, you can connect a Telegram group, set up bot replies and manage member access.",
    create: "Create project",
    loading: "Loading projects…",
    all: "All projects",
    name: "Project name",
    example: "For example, Book Club",
    hint: "Up to 120 characters. Open the draft and activate the project to connect your group and bot.",
    creating: "Creating…",
    progress: "Current setup step",
    inactive:
      "This project isn’t active yet. Activate it to connect your group and bot.",
    opening: "Opening project…",
    activate: "Activate project",
    openProject: "Open project",
    next: "Next step",
    previous: "Previous step",
    personal: "Personal projects",
    empty: "You don’t have any personal projects yet.",
    refresh: "Refresh list",
  },
};

function errorKey(e: unknown, write: boolean) {
  switch (e instanceof Error ? e.message : "") {
    case "401":
      return "expired";
    case "403":
      return "denied";
    case "409":
      return "conflict";
    case "400":
      return "invalid";
    default:
      return write ? "unconfirmed" : "loadFailed";
  }
}
function selectedDraftName(workspace: Workspace) {
  return workspace.projects.find((p) =>
    p.project_id === workspace.selected_project_id && p.state === "STAGED")?.name ?? null;
}

export type ProjectEntry = {
  kind: "projects" | "create";
  workspace: Workspace;
  details: boolean;
  opened?: string;
};

function AvailableRoles({ compact = false }: { compact?: boolean }) {
  const { homeContext, lastError } = useHome();
  const { subjectId } = useSession();
  const { locale, t } = useI18n();
  if (!subjectId || homeContext?.subject_id !== subjectId || lastError) return null;
  const active = homeContext.projects.filter(p => p.state === "ACTIVE");
  const title = locale === "ru" ? "Доступные роли" : "Available roles";
  const roles = (
    <section className="at-box" data-testid="personal-roles">
      {!compact && <h2>{title}</h2>}
      {active.length ? active.map(p => (
        <div className="s3-heading" key={JSON.stringify([p.project_id, p.community_id])}>
          <bdi>{p.name}</bdi><small className="r6-meta">{t.roles[p.presentation_role]?.title}</small>
        </div>
      )) : <p>{locale === "ru"
        ? "В активных проектах пока нет ролей. Создайте проект или попросите владельца пригласить вас."
        : "You have no roles in active projects yet. Create a project or ask an owner to invite you."}</p>}
    </section>
  );
  return compact ? <details className="r5-roles"><summary>{title}</summary>{roles}</details> : roles;
}

// Keep search terms in memory only, scoped to the originating session and history entry.
let listReturn: { session: string; marker: string; query: string; y: number } | undefined;

export function PersonalProjects({
  onRouteBack,
  managementLink,
  resumeWizard,
  home,
  onDraftSelection,
  onDraftDeleted,
  setup,
  resumeProfile,
  onActivated,
  initial,
  create,
  open,
  list,
  shared,
}: {
  onRouteBack?: () => void;
  onDraftDeleted?: (id: string) => void;
  onDraftSelection?: (name: string | null) => void;
  managementLink?: (projectId: string, communityId: string) => ReactNode;
  resumeWizard?: { id: string; community: string } | null;
  onActivated?: (projectId: string, communityId: string) => void;
  resumeProfile?: { project: string; community: string; destination?: "support" };
  setup?: { section?: "bots"|"groups"|"commands"|"journal"; resources?: () => void; ownership?: boolean; onBackOwnership?: () => void; links?: boolean; project: string; community: string; heading: string; advanced: string; resume: boolean };
  home?: (workspace: Workspace, invitations: ReactNode) => ReactNode;
  initial?: ProjectEntry | null;
  create: boolean;
  open: () => void;
  list: () => void;
  shared: ReactNode;
}) {
  const { locale } = useI18n();
  const copy = messages[locale];
  const { status, steps } = copy;
  const [data, set] = useState<Workspace | null>(initial?.workspace ?? null);
  const [busy, wait] = useState(!initial),
    [error, fail] = useState<ReturnType<typeof errorKey> | null>(null),
    [name, rename] = useDraft("projectName");
  const [description, describe] = useState("");
  const [archive, showArchive] = useState(false);
  const [restored, setRestored] = useState(false);
  const [deleted, setDeleted] = useState(false);
  const [cardSaved, setCardSaved] = useState(false);
  const [details, show] = useState(initial?.details ?? false);
  const [opened, setOpened] = useState<string | null>(initial?.opened ?? null);
  const [activating, setActivating] = useState(false);
  const { sessionKey, subjectId } = useSession();
  const [saved] = useState(() => !home && !setup && !resumeProfile && !create &&
    listReturn && listReturn.session === sessionKey &&
    listReturn.marker === window.history.state?.ftProjectList ? listReturn : undefined);
  const [query, setQuery] = useState(saved?.query ?? "");
  const offset = useRef(saved?.y);
  function rememberList() {
    offset.current = window.scrollY;
    if (!sessionKey) return;
    try {
      const marker = crypto.randomUUID();
      window.history.replaceState({...window.history.state, ftProjectList: marker}, "");
      listReturn = {session: sessionKey, marker, query, y: window.scrollY};
    } catch { /* The mounted list still retains its own position. */ }
  }
  useLayoutEffect(() => {
    if (home || create || setup || resumeProfile || !data || error) return;
    if (details) {
      window.scrollTo({top: 0, behavior: "instant"});
    } else if (offset.current !== undefined) {
      const y = offset.current;
      const frame = requestAnimationFrame(() => {
        window.scrollTo({top: y, behavior: "instant"});
        offset.current = undefined;
      });
      return () => cancelAnimationFrame(frame);
    }
  }, [details, !!data, error]);
  const [returned, returnFromConnection] = useState(false);
  const [inspect, inspectProject] = useState<string>();
  const [ownership, setOwnership] = useState<string>();
  const context = useHome();
  const [advancedOpened, setAdvancedOpened] = useState(!!setup?.links);
  const connectionPanel = useRef<HTMLElement>(null);
  const inFlight = useRef<AbortController | null>(null);
  async function run(cmd: Command, restore = false) {
    if (inFlight.current) return;
    const controller = new AbortController();
    inFlight.current = controller;
    wait(true);
    fail(null);
    setActivating(cmd.op === "activate");
    setCardSaved(false);
    setDeleted(false);
    setRestored(false);
    if (cmd.op !== "save" && cmd.op !== "edit") setOpened(null);
    try {
      let next = await personalProjects(cmd, controller.signal);
      if (controller.signal.aborted) return;
      if (cmd.op === "switch" || cmd.op === "activate") {
        const before = data?.projects.find(
          (p) => p.project_id === cmd.project_id,
        );
        if (!before) throw Error();
        const guided = before.connection_assurance === "DEVICE_ED25519_V1";
        let expected = cmd.expected_version;
        if (cmd.op === "switch") {
          const after = next.projects.find(
            (p) => p.project_id === cmd.project_id,
          );
          if (
            !after ||
            after.state === "DISABLED" ||
            after.community_id !== before.community_id ||
            ((home || guided) && next.version !== expected + 1)
          )
            throw Error();
          // Only reopen an existing device session on the user's Continue click.
          // First activation always requires its own explicit action.
          if (guided) {
            if (
              after.state !== "ACTIVE" ||
              after.connection_assurance !== before.connection_assurance
            )
              throw Error();
            expected = next.version;
            next = await personalProjects(
              {
                op: "activate",
                project_id: after.project_id,
                expected_version: expected,
              },
              controller.signal,
            );
            if (controller.signal.aborted) return;
          }
        }
        if (cmd.op === "activate" || guided) {
          const active = next.projects.find(
            (p) => p.project_id === cmd.project_id,
          );
          if (
            !active ||
            (resumeProfile?.destination === "support" && active.project_session_linked === false) ||
            active.state !== "ACTIVE" ||
            active.community_id !== before.community_id ||
            (guided &&
              active.connection_assurance !== before.connection_assurance) ||
            next.version !== expected + (before.state === "STAGED" ? 1 : 0)
          )
            throw Error();
          setOpened(active.project_id);
          if (active.connection_assurance === "DEVICE_ED25519_V1")
            onActivated?.(active.project_id, active.community_id);
        }
        show(true);
      }
      onDraftSelection?.(selectedDraftName(next));
      if (cmd.op === "edit") {
        const updated = next.projects.find((p) => p.project_id === cmd.project_id);
        if (!updated || !selected || updated.community_id !== selected.community_id || updated.state !== selected.state)
          throw Error();
        setCardSaved(true);
      }
      set(next);
      if (cmd.op === "archive" || cmd.op === "restore") {
        inspectProject(undefined);
        listReturn = undefined;
        offset.current = 0;
        setQuery("");
        show(false);
        showArchive(false);
        if (cmd.op === "archive") {
          context.afterDraftDeleted(cmd.project_id);
          list();
        } else {
          setRestored(true);
          void context.refreshHome();
        }
      }
      if (cmd.op === "delete_draft") {
        inspectProject(undefined);
        listReturn = undefined;
        offset.current = 0;
        setQuery("");
        show(false);
        setDeleted(true);
        onDraftDeleted?.(cmd.project_id);
      }
      if (cmd.op === "create") {
        describe("");
        rename("");
        list();
      }
      if (cmd.op === "list") {
        const current = restore && resumeWizard && next.projects.find((p) =>
          p.project_id === next.selected_project_id && p.project_id === resumeWizard.id &&
          p.community_id === resumeWizard.community && p.state === "ACTIVE" &&
          p.connection_assurance === "DEVICE_ED25519_V1");
        if (current) setOpened(current.project_id);
        show(Boolean(current));
      }
    } catch (e) {
      if (!controller.signal.aborted) {
        set(null);
        show(false);
        fail(errorKey(e, cmd.op !== "list"));
      }
    } finally {
      if (inFlight.current === controller) {
        inFlight.current = null;
        setActivating(false);
        wait(false);
      }
    }
  }
  useLayoutEffect(() => {
    // StrictMode may mount and dispose a subtree before its first read.
    let live = true;
    if (!initial)
      queueMicrotask(() => {
        if (live) void run({ op: "list" }, true);
      });
    return () => {
      live = false;
      inFlight.current?.abort();
      inFlight.current = null;
    };
  }, []);
  const selected = data?.projects.find(
    (p) => p.project_id === data.selected_project_id,
  );
  const ready = selected?.state === "ACTIVE" && selected.project_id === opened;
  const problem = error && (
    <section className="at-box" role="alert">
      <p>{copy[error]}</p>
      <button onClick={() => (create ? list() : void run({ op: "list" }))}>
        {error === "loadFailed" ? (locale === "ru" ? "Повторить загрузку" : "Retry loading") : copy.review}
      </button>
    </section>
  );
  if (setup) {
    if (error) return problem;
    if (!data) return <p role="status">{copy.loading}</p>;
    const target = data.projects.find((p) =>
      p.project_id === setup.project && p.community_id === setup.community && p.state === "ACTIVE");
    if (!target || (target.connection_assurance === "DEVICE_ED25519_V1" && target !== selected))
      return (
        <section className="at-box" role="status">
          <p>{locale === "ru" ? "Выберите этот проект в списке, чтобы открыть его настройки." :
            "Select this project in the list to open its settings."}</p>
          <button onClick={list}>{copy.all}</button>
        </section>
      );
    const canOwn = subjectId && !context.lastError && context.homeContext?.subject_id === subjectId &&
      context.activeProject?.project_id === target.project_id &&
      context.activeProject.community_id === target.community_id && context.activeProject.state === "ACTIVE";
    const ownerLabel = locale === "ru" ? "Владение" : "Ownership";
    if (canOwn && (setup.section==="commands" || setup.section==="journal"))
      return <section className="r4-section s3-scope" data-r4-level="commands">
        <h1>{setup.section==="journal" ? (locale==="ru"?"Журнал команд":"Command history") : (locale==="ru"?"Команды бота":"Bot commands")}</h1>
        <strong><bdi>{target.name}</bdi></strong>
        <CommandGroups key={target.project_id+setup.section} project={target} history={setup.section==="journal"}
          onCheckRights={setup.resources} />
      </section>;
    if (canOwn && setup.section==="bots" && target.connection_assurance==="DEVICE_ED25519_V1")
      return <section className="r4-section s3-scope"><h1>{locale==="ru"?"Боты":"Bots"} · <bdi>{target.name}</bdi></h1>
        <ProjectConnection key={target.project_id} project={target} /></section>;
    if (setup.ownership || ownership === target.project_id) return <section data-r4-level="ownership" className="r4-section">
      <div className="r71-heading">
        <button type="button" data-r4-back className="r4-back r7-back"
          aria-label={locale === "ru" ? "Назад" : "Back"}
          title={setup.heading}
          onClick={() => {
            setOwnership(undefined);
            if (setup.ownership) (setup.onBackOwnership ?? list)();
          }}>
          <span aria-hidden="true">‹</span>
        </button>
        <h1>{ownerLabel}</h1>
      </div>
      <strong>{target.name}</strong>
      {canOwn && subjectId ? <OwnerWorkspace key={JSON.stringify([target.project_id,subjectId])}
        tenant={target.project_id} actor={subjectId} name={target.name} en={locale === "en"} embedded
        onChanged={async () => { await context.refreshHome(); }} /> :
        <p role="alert">{locale === "ru" ? "Проверьте доступ к активному проекту." : "Check active project access."}</p>}
    </section>;
    const ownerButton = canOwn && <button className="r4-secondary" data-testid="setup-ownership"
      onClick={() => setOwnership(target.project_id)}>{ownerLabel}</button>;
    const archiveAction = canOwn && target === selected && <LifecycleAction name={target.name} ru={locale==="ru"} busy={busy}
          commit={()=>void run({op:"archive",project_id:target.project_id,expected_version:data.version})}/>;
    if (target.connection_assurance !== "DEVICE_ED25519_V1") return <>{shared}{!setup.links && ownerButton}{!setup.links && archiveAction}</>;
    const resume = setup.resume && !returned;
    const connect = () => {
      returnFromConnection(false);
      if (!setup.resume) void run({op: "activate", project_id: target.project_id, expected_version: data.version});
    };
    const advanced = <ResourceConnectionContext.Provider value={{
      project:target.project_id, community:target.community_id, open:connect,
    }}>{shared}</ResourceConnectionContext.Provider>;
    if (setup.links && !resume) return advanced;
    if (resume) return <section data-r4-level="connection" className="r4-section s3-scope">
      <div className="r71-heading">
        <button type="button" data-r4-back className="r4-back r7-back"
          aria-label={locale === "ru" ? "Назад" : "Back"}
          title={setup.links ? (locale === "ru" ? "Боты и группы" : "Bots and groups") : setup.heading}
          onClick={() => returnFromConnection(true)}>
          <span aria-hidden="true">‹</span>
        </button>
        <h1><bdi>{target.name}</bdi></h1>
      </div>
      <ProjectConnection key={target.project_id} project={target} />
    </section>;
    return (
      <div className="r6-stack s3-scope">
        <h1>{setup.heading}</h1>
        <strong style={{overflowWrap: "anywhere"}}>{target.name}</strong>
          <section className="r4-card">
            <p>{locale === "ru" ? "Проверьте подключение или продолжите с последнего шага." :
              "Check the connection or pick up where you left off."}</p>
            <button className="r4-primary" data-testid="setup-open-connection" disabled={busy}
              onClick={connect}>
              {busy ? copy.opening : copy.groupBot}
            </button>
          </section>
        {ownerButton}
        {archiveAction}
        {canOwn && <details className="at-box">
          <summary>{locale === "ru" ? "Управление подключениями" : "Manage connections"}</summary>
          <p>{locale === "ru"
            ? "Архивирование обратимо. Удаление активного проекта недоступно. Можно отдельно отключить привязку бота. Бот и группы в Telegram сохранятся. Команда и анкеты останутся в проекте. Автоматизация через отключённую привязку перестанет работать."
            : "Archiving is reversible. Active projects cannot be deleted. You can disconnect an individual bot binding. Telegram bots and groups are preserved. The team and forms stay in the project. Automation through the disconnected binding will stop."}</p>
          {setup.resources && <button type="button" className="r4-secondary" disabled={busy}
            onClick={setup.resources}>{locale === "ru" ? "Боты и группы" : "Bots and groups"}</button>}
        </details>}
        <details className="at-box" onToggle={(event) => {
          if (event.currentTarget.open) setAdvancedOpened(true);
        }}>
          <summary style={{cursor: "pointer", paddingBlock: 12}}>{setup.advanced}</summary>
          {advancedOpened && advanced}
        </details>
      </div>
    );
  }
  if (resumeProfile) {
    if (error) return problem;
    const support = resumeProfile.destination === "support";
    if (support && !data) return <p role="status">{copy.loading}</p>;
    // Only resume the already selected, active personal project on explicit input.
    // The destination still checks access using the refreshed server context.
    if (!data || !selected || selected.project_id !== resumeProfile.project ||
        selected.community_id !== resumeProfile.community || selected.state !== "ACTIVE" ||
        selected.connection_assurance !== "DEVICE_ED25519_V1")
      return support ? <button className="at-link" onClick={list}>{copy.projects}</button> : null;
    if (support && selected.project_session_linked !== false) return <>{shared}</>;
    return (
      <button className="at-link" data-testid={support ? "support-resume-project" : "profile-resume-project"}
        disabled={busy || (ready && !support)}
        onClick={() => void run({op: "activate", project_id: selected.project_id, expected_version: data.version})}>
        <span className="ft-project-name">
          {support ? (locale === "ru" ? "Открыть обращения проекта" : "Open project tickets")
            : (locale === "ru" ? "Открыть данные проекта" : "Open project details")}
          <small>{busy || (ready && !support) ? (locale === "ru" ? "Проверяем доступ…" : "Checking access…") : selected.name}</small>
        </span>
        <span aria-hidden="true">›</span>
      </button>
    );
  }
  // Route back is distinct from the local project-detail back action.
  const routeBack = onRouteBack && !create && !home ? (
    <button type="button" className="r7-back r71-route-back"
      aria-label={locale === "ru" ? "Назад" : "Back"}
      onClick={onRouteBack}>
      <span aria-hidden="true">‹</span>
    </button>
  ) : null;
  const pendingHeading = routeBack ? (
    <div className="r71-heading">
      {routeBack}
      <h1>{locale === "ru" ? "Проекты" : "Projects"}</h1>
    </div>
  ) : null;
  if (problem) return <>{pendingHeading}{problem}{home && shared}</>;
  if (!data) return <>{pendingHeading}<p role="status">{copy.loading}</p></>;
  if (home) return home(data, shared);
  const atLimit = data.quota?.max_projects != null &&
    data.quota.projects_used >= data.quota.max_projects;
  if (create)
    return (
      <form
        className="r4-card r4-form r3-project-create s3-scope"
        onSubmit={(e) => {
          e.preventDefault();
          if (!name.trim() || busy || atLimit) return;
          void run({
            op: "create",
            name: name.trim(),
            ...(description.trim() ? { description: description.trim() } : {}),
            expected_version: data.version,
            idempotency_key: newIdempotencyKey("project"),
          });
        }}
      >
        <label>
          {copy.name}
          <input
            name="name"
            required
            maxLength={120}
            value={name}
            onChange={(e) => rename(e.target.value)}
            aria-describedby="name-hint"
            placeholder={copy.example}
          />
        </label>
        <small id="name-hint" className="r6-meta">{copy.hint}</small>
        {name.length > 0 && !name.trim() && <p role="alert">{locale === "ru" ? "В названии не могут быть только пробелы." : "Enter a name containing more than spaces."}</p>}
        <ProjectDescription value={description} change={describe} busy={busy} />
        <FtProjectQuota quota={data.quota} locale={locale} />
        <button className="r4-primary" disabled={busy || !name.trim() || atLimit}>
          {busy ? copy.creating : copy.create}
        </button>
      </form>
    );
  if (selected && details) {
    const guided = selected.connection_assurance === "DEVICE_ED25519_V1";
    const complete = guided && ready && selected.primary_connection_pending === false &&
      !selected.links_stale && !selected.connection_assurance_unavailable && !!selected.resource_count;
    const order = Object.keys(projectSteps) as Step[];
    const index = order.indexOf(selected.step);
    const jump = (step: Step) =>
      void run({
        op: "save",
        expected_version: data.version,
        project_id: selected.project_id,
        step,
        resource_id: selected.resource_id,
        binding_id: selected.binding_id,
      });
    return (
      <section data-r4-level="project" className="r4-section s3-scope">
        <div className="r5-overview">
          <button type="button" data-r4-back
            aria-label={locale === "ru" ? "Назад" : "Back"}
            title={copy.all}
            className="r4-back r7-back"
            disabled={busy}
            onClick={() => {
              inspectProject(undefined);
              setOpened(null);
              show(false);
            }}
          >
            <span aria-hidden="true">‹</span>
          </button>
          <R3Title title={locale === "ru" ? "Обзор проекта" : "Project overview"}
            help={locale === "ru" ? "Здесь можно проверить настройки проекта. Разделы управления доступны в зависимости от роли и состояния проекта."
              : "Review project settings here. Management options depend on your role and the project state."} />
        </div>
        <section className={ready && guided ? "at-box ft-open-project" : "at-box"}>
          <div className="s3-heading">
            <h2><bdi>{selected.name}</bdi></h2>
            <span className="s3-status" data-state={selected.state}>{status[selected.state]}</span>
          </div>
          {ready && guided && managementLink && (
            <div className="r5-manage" aria-busy={busy}>
              {!busy && managementLink(selected.project_id, selected.community_id)}
            </div>
          )}
          {selected.recheck_required && <p role="status">{locale==="ru"
            ?"После восстановления проверьте права бота в подключениях. Автоматизация приостановлена."
            :"Verify bot permissions in connections after restoration. Automation is paused."}</p>}
          <PersonalProjectCard
            key={JSON.stringify([selected.project_id, data.version])}
            project={selected}
            busy={busy}
            connection={() => {
              if (complete) inspectProject(selected.project_id);
              if (connectionPanel.current) {
                connectionPanel.current.focus();
                connectionPanel.current.scrollIntoView({ block: "start" });
              } else if (ready && !guided && selected.step === "commands") {
                jump("resource");
              }
            }}
            editable={selected.state === "STAGED" || ready}
            save={(name, description) => void run({
              op: "edit",
              project_id: selected.project_id,
              expected_version: data.version,
              name,
              description,
            })}
          />
          {cardSaved && <p role="status">{locale === "ru" ? "Изменения сохранены." : "Changes saved."}</p>}
          {!guided && selected.state === "ACTIVE" && (
            <>
              <p role="status">
                {copy.step(index + 1)} ·{" "}
                {steps[selected.step]}
              </p>
              <progress aria-label={copy.progress} max={4} value={index + 1} />
            </>
          )}
          {selected.state === "STAGED" && <p role="status">{copy.inactive}</p>}
          {selected.state !== "DISABLED" && !ready && (
            <button className="r4-primary"
              disabled={busy}
              onClick={() =>
                void run({
                  op: "activate",
                  project_id: selected.project_id,
                  expected_version: data.version,
                })
              }
            >
              {activating
                ? copy.opening
                : selected.state === "STAGED"
                  ? copy.activate
                  : copy.openProject}
            </button>
          )}
        </section>

        {selected.state === "STAGED" && selected.can_delete_draft === true &&
          <DraftManagement key={selected.project_id} name={selected.name} busy={busy} ru={locale === "ru"}
            discard={() => void run({op:"delete_draft", project_id:selected.project_id,
              expected_version:data.version})} />}
        {complete && inspect !== selected.project_id && <section className="r4-card">
          <h3>{locale === "ru" ? "Задачи проекта" : "Project tasks"}</h3>
          <p>{locale === "ru" ? "Основное подключение настроено" : "Primary connection configured"}</p>
          <button className="r4-secondary" onClick={() => inspectProject(selected.project_id)}>
            {locale === "ru" ? "Проверить бота и команды" : "Review bot and commands"}</button>
        </section>}
        {ready && (!complete || inspect === selected.project_id) && (guided || selected.step !== "commands") && (
          <ProjectConnection key={selected.project_id} project={selected} panelRef={connectionPanel} />
        )}
        {ready && guided && selected.primary_connection_pending && !selected.links_stale && (
          <details className="r4-card">
            <summary>{locale === "ru" ? "Подготовить правила" : "Prepare rules"}</summary>
            <PersonalRulePreparation projectId={selected.project_id} projectName={selected.name} />
          </details>
        )}
        {ready && !guided && selected.step === "commands" && (
          <CommandGroups key={selected.project_id} project={selected} />
        )}
        {!guided && selected.state === "ACTIVE" && index < 3 && (
          <button disabled={busy} onClick={() => jump(order[index + 1])}>
            {copy.next} · {steps[order[index + 1]]}
          </button>
        )}
        {!guided && selected.state === "ACTIVE" && index > 0 && (
          <button
            className="at-link"
            style={{ justifyContent: "center" }}
            disabled={busy}
            onClick={() => jump(order[index - 1])}
          >
            {copy.previous}
          </button>
        )}
      </section>
    );
  }
  const filtered = data.projects.filter(p => p.name.toLocaleLowerCase(locale).includes(query.trim().toLocaleLowerCase(locale)));
  const search = locale === "ru" ? "Найти проект по названию" : "Find a project by name";
  return (
    <div className="r51 r51-projects r82-projects">
      <div className="r7-project-head r71-heading r82-project-heading"
        data-route-back={routeBack ? "true" : "false"}>
        {routeBack}
        <h1>{locale === "ru" ? "Проекты" : "Projects"}</h1>
        <button type="button" className="r82-project-create"
          disabled={busy} aria-label={copy.create} title={copy.create}
          onClick={() => { rememberList(); open(); }}>
          <span aria-hidden="true" className="r82-project-plus">+</span>
          <span className="r82-project-create-full">{copy.create}</span>
          <span className="r82-project-create-short">{locale === "ru" ? "Создать" : "Create"}</span>
        </button>
        <div className="r82-project-tools">
          <button className="r7-icon-action" type="button" disabled={busy} aria-label={copy.refresh}
            title={copy.refresh} onClick={()=>void run({op:"list"})}>↻</button>
          <R7Hint ru={locale === "ru"} title={locale === "ru" ? "Проекты" : "Projects"}
            detail={locale === "ru"
              ? "Выберите проект, чтобы открыть обзор и управление. Ниже — ваши роли и переходы к сообществам."
              : "Select a project for its overview and management. Roles and community links are below."} />
        </div>
      </div>
      {deleted && <p role="status">{locale === "ru" ? "Черновик удалён." : "Draft deleted."}</p>}
      <div className="at-tabs r4-tabs">
        <button type="button" aria-pressed={!archive} disabled={busy} onClick={()=>showArchive(false)}>{locale==="ru"?"Действующие":"Active"}</button>
        <button type="button" aria-pressed={archive} disabled={busy} onClick={()=>showArchive(true)}>{locale==="ru"?"Архив":"Archive"}</button>
      </div>
      {restored && !archive && <p role="status">{locale==="ru"?"Проект восстановлен. Проверьте подключения.":"Project restored. Check connections."}</p>}
      {archive ? <ArchivedProjects items={data.archived_projects??[]} ru={locale==="ru"} busy={busy}
        restore={id=>void run({op:"restore",project_id:id,expected_version:data.version})}/> : <>
      <section className="r5-projects" aria-busy={busy}>
        {!!data.projects.length && <input type="search" aria-label={search}
          placeholder={locale === "ru" ? "Название проекта" : "Project name"}
          value={query} onChange={e => setQuery(e.target.value)} />}
        <AvailableRoles compact />
        {busy && <p role="status">{activating ? copy.opening : copy.loading}</p>}
        {!data.projects.length && <p>{copy.empty}</p>}
        {!!data.projects.length && !filtered.length && <p role="status">{locale === "ru" ? "Проекты не найдены" : "No projects found"}</p>}
        {!!filtered.length && <div className="r51-list">
          {filtered.map(p => <ProjectListRow key={p.project_id} project={p} busy={busy} status={status[p.state]}
            last={p === selected && p.state === "ACTIVE" && !p.links_stale && p.project_session_linked === true
              ? copy.lastOpened : undefined}
            open={() => {
              rememberList();
              void run({op: p === selected && p.connection_assurance ? "activate" : "switch",
                project_id: p.project_id, expected_version: data.version});
            }} />)}
        </div>}
      </section>
      {shared && <section className="r5-communities" onClickCapture={rememberList}>{shared}</section>}
      </>}
    </div>
  );
}
