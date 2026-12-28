import { useEffect, useState, type ReactNode } from "react";
import { useI18n } from "../i18n";
import { useHome } from "../state/homeContext";
import { useSession } from "../state/sessionContext";
import type { Workspace, ProjectEventKind } from "../api/ftProjects";
import { buildAnalyticsWindow, readAnalyticsProjection, type AnalyticsPeriodPreset, type AnalyticsProjectionPayload } from "../api/analytics";
import { readPending } from "../api/homeCounts";
import { fetchPortalProjection } from "../api/portal";
import { listBindings, readResources } from "../api/management";
import { R3Icon, R3Title } from "./R3";
import { HomeCounts } from "./HomeCounts";
import { SafeDialog } from "./SafeDialog";
import "./R5Home.css";

export type R5HomeProps = {
  workspace: Workspace;
  actions: Partial<Record<"rules" | "analytics" | "setup" | "support" | "queue" | "entryControl", () => void>>;
  children?: ReactNode;
};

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

type Scope = { tenant: string; community: string };
type Period = Exclude<AnalyticsPeriodPreset, "empty_past">;
type Metric = "new_members" | "approved" | "declined";
function useCopy() {
  const ru = useI18n().locale === "ru";
  return (r: string, e: string) => ru ? r : e;
}

function Admissions({ tenant, community, period, metric }: Scope & { period: AnalyticsPeriodPreset; metric: Metric }) {
  const t = useCopy();
  const [range] = useState(() => buildAnalyticsWindow(period));
  const [data, set] = useState<AnalyticsProjectionPayload | null>();
  useEffect(() => {
    let live = true;
    readAnalyticsProjection({ tenantId: tenant, communityId: community, ...range, page: { limit: 25 } })
      .then(({ result }) => {
        if (!live) return;
        const a = result.analytics;
        set(result.view === "ANALYTICS" && !result.self && !result.editor && a &&
          a.tenant_id === tenant && a.community_id === community && a.coverage_start === range.from &&
          a.coverage_end === range.to && a.as_of === range.as_of && a.suppressed === false &&
          Array.isArray(a.source_groups) ? a : null);
      }).catch(() => { if (live) set(null); });
    return () => { live = false; };
  }, [tenant, community, range]);
  const n = data?.admissions?.[metric];
  const date = (s: string) => new Date(s).toLocaleString(t("ru-RU", "en-GB"),
    { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });
  return <div aria-live="polite" className="r5-value">
    <strong>{typeof n === "number" && Number.isSafeInteger(n) && n >= 0 ? n :
      data === undefined ? t("Загрузка…", "Loading…") : t("Нет данных", "Unavailable")}</strong>
    <small>{date(range.from)} – {date(range.to)}</small>
    {data && data.coverage_complete !== true && <small>{t("Неполное покрытие периода", "Partial coverage")}</small>}
    <small>{t("Движение, прирост и активность по дням недоступны.", "No daily movement, growth or activity series.")}</small>
  </div>;
}

function Signals({ tenant, community, subject, support, queue }: Scope & {
  subject: string; support: (() => void) | undefined; queue: (() => void) | undefined;
}) {
  const t = useCopy();
  const [fresh, tickets] = useState<number | null>();
  const [pending, requests] = useState<number | null>();
  const team = !!support;
  const access = !!queue;
  useEffect(() => {
    const ctrl = new AbortController();
    const signal = ctrl.signal;
    if (access) void readPending({ tenant, community, subject }, "QUEUE", signal)
      .catch(() => null).then(n => { if (!signal.aborted) requests(n); });
    if (team) void fetchPortalProjection(tenant, { communityId: community, signal })
      .then(({ result: p }) => {
        if (signal.aborted) return;
        const n = p.tenant_id === tenant && p.community_id === community && p.subject_id === subject &&
          "view" in p && p.view === "MY" && "project_queue_available" in p && p.project_queue_available === true &&
          "project_queue_new_count" in p ? p.project_queue_new_count : null;
        tickets(typeof n === "number" && Number.isSafeInteger(n) && n >= 0 ? n : null);
      }).catch(() => { if (!signal.aborted) tickets(null); });
    return () => ctrl.abort();
  }, [tenant, community, subject, team, access]);
  const row = (click: (() => void) | undefined, label: string, n?: number | null) =>
    click && n !== 0 && <button type="button" className="r5-row" onClick={click}>
      {label}<b>{n === undefined ? "…" : n ?? t("Нет данных", "Unavailable")}</b><R3Icon name="go" />
    </button>;
  return <>
    {row(support, t("Новые обращения", "New tickets"), fresh)}
    {row(queue, t("Заявки на рассмотрении", "Pending requests"), pending)}
  </>;
}

function Totals({ tenant, community, projects, connections }: Scope & { projects: number; connections: boolean }) {
  const t = useCopy();
  const [counts, set] = useState<{ bots: number; groups: number } | null>();
  useEffect(() => {
    if (!connections) return;
    let live = true;
    Promise.all([readResources(tenant), listBindings(tenant)]).then(([resources, bindings]) => {
      if (!live) return;
      const groups = resources.result.items.filter(r => r.community_id === community && r.resource_type === "GROUP");
      const bots = new Set(bindings.result.items.filter(b => b.project_id === tenant &&
        b.binding_state === "ACTIVE" && b.bot_id).map(b => b.bot_id));
      set({ groups: groups.length, bots: bots.size });
    }).catch(() => { if (live) set(null); });
    return () => { live = false; };
  }, [tenant, community, connections]);
  function plural(n: number, one: string, few: string, many: string, en: string) {
    const form = new Intl.PluralRules("ru").select(n);
    return n + " " + t(form === "one" ? one : form === "few" ? few : many, en + (n === 1 ? "" : "s"));
  }
  return <small>{t("Доступно", "Available")} · {plural(projects, "проект", "проекта", "проектов", "project")}
    {connections && <><br />{t("В выбранном проекте", "Selected project")} · {counts ? <>
      {plural(counts.bots, "бот", "бота", "ботов", "bot")} · {plural(counts.groups, "группа", "группы", "групп", "group")}
      <br />{t("Боты с активной привязкой. Доступность не проверялась.", "Active bot bindings. Availability unchecked.")}
    </> : counts === null ? t("Нет данных", "Unavailable") : "…"}</>}
  </small>;
}

export function R5Home({ workspace, actions, children }: R5HomeProps) {
  const home = useHome();
  const { subjectId, sessionKey } = useSession();
  const t = useCopy();
  const [open, settings] = useState(false);
  const [period, choosePeriod] = useState<Period>("last_7d");
  const [metric, chooseMetric] = useState<Metric>("new_members");
  const [totals, showTotals] = useState(false);
  const ready = !!subjectId && !!sessionKey && home.homeContext?.subject_id === subjectId &&
    !home.lastError && !home.isOffline && home.viewState === "READY";
  const sources = ready ? home.homeContext?.projects.filter(p => p.state === "ACTIVE") ?? [] : [];
  const source = sources.find(p => p.project_id === home.activeProjectId && p.community_id === home.activeCommunityId &&
    p.project_id === home.activeProject?.project_id && p.community_id === home.activeProject.community_id);
  const project = source && workspace.projects.find(p => p.project_id === source.project_id && p.community_id === source.community_id);
  const linked = project?.project_session_linked !== false;
  const analytics = linked && !!actions.analytics && (home.hasPermittedAction("source.aggregate.read") ||
    home.hasPermittedAction("CR-05.analytics.read.v1"));
  const queue = linked && home.hasPermittedAction("access.read") ? actions.queue : undefined;
  const support = linked && home.hasPermittedAction("CR-11.ticket.list.v1") ? actions.support : undefined;
  const connections = linked && !!actions.setup && (source?.presentation_role === "OWNER" || source?.presentation_role === "ADMIN");
  const key = JSON.stringify([sessionKey, subjectId, source?.project_id, source?.community_id, source?.version,
    home.lastCorrelationId, !!queue, !!support, connections]);
  const periods = { cohort_24h: t("24 часа", "24 hours"), last_7d: t("7 дней", "7 days"), last_30d: t("30 дней", "30 days") };
  const metrics = { new_members: t("Новые участники", "New members"), approved: t("Одобрено заявок", "Approved applications"),
    declined: t("Отклонено заявок", "Declined applications") };
  const title = t("Настройки сводки", "Summary settings");
  const issue = project && (project.links_stale || project.primary_connection_pending ||
    !!project.pending_connection_count || !!project.problem_resources?.length);
  const quick: [string, string, (() => void) | undefined][] = [
    ["bolt", t("Команды и правила", "Commands & rules"), actions.rules],
    ["graph", t("Аналитика", "Analytics"), actions.analytics],
    ["shield", t("Контроль доступа", "Access control"), actions.entryControl],
  ];
  const events = project?.recent_events;
  return <section className="r5-home">
    <R3Title title={t("Здравствуйте!", "Welcome!")} help={t(
      "Шестерёнка открывает выбор сообщества, периода и показателя. График требует данных по дням. Быстрые действия относятся к выбранному сообществу.",
      "Use the gear to choose a community, period and metric. Charts require daily data. Quick actions apply to your selected community.")} />
    {source && subjectId ? <>
      <section className="r5-summary" key={key}>
        <div className="r5-head">
          <h2>{source.name}</h2>
          <button type="button" aria-label={title} aria-haspopup="dialog" onClick={() => settings(true)}><R3Icon name="set" /></button>
        </div>
        {analytics ? <>
          <span>{metrics[metric]} · {periods[period]}</span>
          <Admissions key={period} tenant={source.project_id} community={source.community_id} period={period} metric={metric} />
        </> : <small>{t("Аналитика для этого источника недоступна", "Analytics unavailable for this source")}</small>}
        {totals && <Totals tenant={source.project_id} community={source.community_id} connections={connections}
          projects={new Set(sources.map(p => p.project_id)).size} />}
        {issue && (actions.setup ? <button type="button" className="r5-row" onClick={actions.setup}>
          {t("Проверить подключение", "Check connection")}<R3Icon name="go" /></button> :
          <small>{t("Подключение требует проверки", "Connection needs attention")}</small>)}
        {totals && linked && <div className="r5-personal"><HomeCounts
          tenant={source.project_id} community={source.community_id} subject={subjectId}
          tickets={home.hasPermittedAction("portal.support.self") || home.hasPermittedAction("CR-11.ticket.create.v1")}
          queue={false} requests={false} ru={t("ru", "en") === "ru"} /></div>}
        <Signals tenant={source.project_id} community={source.community_id} subject={subjectId} support={support} queue={queue} />
      </section>
      {quick.some(([, , click]) => click) && <div className="r5-quick" role="group" aria-label={source.name}>
        {quick.map(([icon, label, click]) => click && <button key={icon} type="button" onClick={click}
          aria-label={label + " · " + source.name}><R3Icon name={icon} />{label}</button>)}
      </div>}
      {children}
      <section className="r5-events">
        <h2>{t("Последние события", "Recent events")}</h2>
        {events?.length ? events.slice(0, 5).map(({ kind, at }, i) => {
          const date = new Date(at * 1000);
          return <div key={[kind, at, i].join("-")}>
            <span>{t(...eventLabels[kind])}</span>
            <time dateTime={date.toISOString()}>{date.toLocaleString(t("ru-RU", "en-GB"),
              { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" })}</time>
          </div>;
        }) : <small>{events ? t("Событий пока нет", "No events yet") :
          t("Лента недоступна", "Feed unavailable")}</small>}
      </section>
    </> : <div className="r5-summary" role="status">
      {!ready ? home.isOffline || home.lastError ? t("Сводка недоступна", "Summary unavailable") :
        t("Проверяем доступ…", "Checking access…") : t("Сообщество не выбрано", "No community selected")}
      {sources.length ? <button type="button" onClick={() => settings(true)}>{t("Выбрать сообщество", "Choose community")}</button> :
        ready && <small>{t("Начните во вкладке «Проекты» внизу.", "Start in the Projects tab below.")}</small>}
    </div>}
    {!source && children}
    <SafeDialog open={open && ready} title={title} onClose={() => settings(false)}>
      <div className="r5-widget-options">
        {(sources.length > 1 || !source) && <label>{t("Сообщество", "Community")}
          <select className="field-select" value={source ? sources.indexOf(source) : -1} onChange={e => {
            const next = sources[Number(e.target.value)];
            if (!next) return;
            settings(false);
            void home.selectProject(next.project_id, next.community_id);
          }}>
            {!source && <option value={-1} disabled>{t("Выберите источник", "Select source")}</option>}
            {sources.map((p, i) => <option key={i} value={i}>{p.name}</option>)}
          </select>
        </label>}
        {source && analytics && <>
          <label>{t("Период", "Period")}
            <select className="field-select" value={period} onChange={e => choosePeriod(e.target.value as Period)}>
              {Object.entries(periods).map(([id, label]) => <option key={id} value={id}>{label}</option>)}
            </select>
          </label>
          <label>{t("Показатель", "Metric")}
            <select className="field-select" value={metric} onChange={e => chooseMetric(e.target.value as Metric)}>
              {Object.entries(metrics).map(([id, label]) => <option key={id} value={id}>{label}</option>)}
            </select>
          </label>
        </>}
        {source && <label><input type="checkbox" checked={totals} onChange={e => showTotals(e.target.checked)} />
          {t("Показать счётчики", "Show totals")}</label>}
        <button className="r4-secondary" type="button" onClick={() => settings(false)}>{t("Готово", "Done")}</button>
      </div>
    </SafeDialog>
  </section>;
}
