import { useR7Return } from "./R7Registry";
import { SafeDialog } from "./SafeDialog";
import "./R82Stats.css";
import { R81Chart } from "./R81Chart";
import { overviewPeriod, matchesPeriod, statsParams, periodLabel, utc, type StatsPeriod, type StatsReply } from "./R81Series";
import { useEffect, useState } from "react";
import "./R81Overview.css";
import { R3Icon, R3Title } from "./R3";
import type { R7OverviewDependencies } from "./Platform";

type TextKey = Parameters<ReturnType<R7OverviewDependencies["usePlatformText"]>["t"]>[0];

export function createOverview({ usePlatformText, request }: R7OverviewDependencies) {
const metrics = {
  verified_users: "Подтверждённые пользователи",
  active_admins: "Активные администраторы",
  suspended_admins: "Приостановленные назначения",
  revoked_admins: "Отозванные назначения",
  active_projects: "Активные проекты",
  staged_projects: "Черновики проектов",
  resources: "Ресурсы",
  operations: "Операции",
} as const;
type Counts = Record<keyof typeof metrics, number>;
const countKeys = Object.keys(metrics) as (keyof Counts)[];
type OverviewCounts = Counts & StatsReply & {
  known_members?: number | null;
  active_rules?: number | null;
  problem_bindings?: number | null;
  open_tickets?: number | null;
  bots?: number;
  bot_bindings?: number;
  groups?: number;
  channels?: number;
  new_users?: number | null;
  active_users?: number | null;
};

type Detail = "known_members" | "active_rules" | "problem_bindings";
type Row = {name?: string | null; projects?: number; id?: string; project?: string; version?: number};
type Page = {metric:Detail; offset:number; total:number; next_offset:number|null; items:Row[]};

function MetricList({kind,title,close}:{kind:Detail;title:string;close:()=>void}) {
  const {t,locale} = usePlatformText();
  const ru = locale === "ru";
  const [offset, move] = useState(0);
  const [revision,retry] = useState(0);
  const [page,setPage] = useState<Page>();
  const [failed,fail] = useState(false);
  useEffect(() => {
    let current = true;
    request<Page>("overview",{metric:kind,offset}).then(data => {
      if (!current) return;
      if (data.metric !== kind || data.offset !== offset ||
          !Number.isSafeInteger(data.total) || data.total < 0 ||
          data.next_offset !== (offset+25 < data.total ? offset+25 : null) ||
          !Array.isArray(data.items) ||
          data.items.length !== Math.min(25,Math.max(0,data.total-offset)) ||
          !data.items.every(row => row && (kind === "known_members"
            ? (row.name === null || typeof row.name === "string") &&
              typeof row.projects === "number" && Number.isSafeInteger(row.projects) && row.projects > 0
            : typeof row.id === "string" && !!row.id && typeof row.project === "string" && !!row.project &&
              (kind !== "active_rules" || Number.isSafeInteger(row.version))))) throw Error();
      if (offset > 0 && !data.items.length) { move(0); return; }
      setPage(data);
    }).catch(() => { if (current) fail(true); });
    return () => {current=false;};
  },[kind,offset,revision]);
  function go(next:number) {
    setPage(undefined);
    fail(false);
    if (next === offset) retry(n=>n+1);
    else move(next);
  }
  useEffect(() => { window.scrollTo({top:0,behavior:"instant"}); }, [offset]);
  return <section className="r4-section" data-r4-level="metric-list">
    <div className="s2-head">
      <button type="button" className="r4-back r7-back" data-r4-back aria-label={t("Назад")} onClick={close}>‹</button>
      <h1>{title}</h1>
    </div>
    {failed ? <p role="alert">{ru ? "Список недоступен. Проверьте права и обновите данные."
      : "List unavailable. Check your access and refresh."}</p>
      : !page ? <p role="status">{t("Загружаем…")}</p> : <>
        <small role="status">{page.total
          ? (offset+1)+"–"+(offset+page.items.length)+" / "+page.total
          : t("Записей нет")}</small>
        <div className="r6-list s6-list">{page.items.map((row,i) =>
          <article className="at-box stack-xs" key={offset+i} style={{overflowWrap:"anywhere"}}>
            {kind === "known_members" ? <>
              <strong>{row.name ? <bdi>{row.name}</bdi> :
                (ru ? "Участник №" : "Member #")+(offset+i+1)}</strong>
              <small>{ru ? "Действующих проектов" : "Active projects"} · {row.projects}</small>
            </> : <>
              <strong>{kind === "active_rules" ? (ru ? "Правило" : "Rule") :
                (ru ? "Привязка" : "Binding")} · <bdi>{row.id}</bdi></strong>
              <small>{ru ? "Проект" : "Project"} · <bdi>{row.project}</bdi></small>
              <small>{kind === "active_rules"
                ? (ru ? "Опубликованная версия" : "Published version")+" · "+row.version
                : (ru ? "Данные привязки расходятся" : "Binding records disagree")}</small>
            </>}
          </article>)}</div>
        {offset > 0 && <button type="button" onClick={()=>go(offset-25)}>{t("Предыдущая страница")}</button>}
        {page.next_offset !== null && <button type="button" onClick={()=>go(offset+25)}>{t("Следующая страница")}</button>}
      </>}
    {(page || failed) && <button type="button" className="r4-secondary" onClick={()=>go(offset)}>{t("Обновить")}</button>}
  </section>;
}

return function Overview({ searching, audit, days, setDays, totals, showTotals, openBots, openResources, users, projects, staff, operations }: {
  searching: boolean;
  totals: boolean;
  showTotals: (next: boolean) => void;
  users: (period?: "active" | "new") => void;
  projects: (status: "ACTIVE" | "STAGED") => void;
  staff: (status: string) => void;
  operations: () => void;
  support?: () => void;
  audit: boolean;
  days: StatsPeriod;
  setDays: (days: StatsPeriod) => void;
  openBots: () => void;
  openResources: (kind: "" | "GROUP" | "CHANNEL") => void;
}) {
  const { t, locale } = usePlatformText();
  const [calendar, showCalendar] = useState<Date>();
  const [revision, bump] = useState(0);
  const [snapshot, set] = useState<{ counts: OverviewCounts; received: Date }>();
  const [error, fail] = useState<TextKey | "">("");
  useEffect(() => {
    let current = true;
    request<OverviewCounts>("overview", statsParams(days))
      .then((counts) => {
        if (
          !matchesPeriod(counts,days) || !countKeys.every(
            (k) => Number.isSafeInteger(counts[k]) && counts[k] >= 0,
          )
        )
          throw Error();
        if (!current) return;
        const received = new Date();
        set({ counts, received });
      })
      .catch(() => {
        if (current) fail("Не удалось загрузить обзор.");
      });
    return () => {
      current = false;
    };
  }, [revision, days]);
  function registryCount(key: "known_members" | "active_rules" | "problem_bindings" | "open_tickets" | "bots" | "bot_bindings" | "groups" | "channels") {
    const count = snapshot?.counts[key];
    return typeof count === "number" && Number.isSafeInteger(count) && count >= 0
      ? count.toLocaleString(locale === "en" ? "en-US" : "ru-RU")
      : t("нет данных");
  }
  const [selected, select] = useState<"new" | "members">("new");
  const ru = locale === "ru";
  const missing = t("нет данных");
  const [detail, setDetail] = useState<Detail>();
  const rememberMetric = useR7Return(!!detail, !detail);
  function openList(kind?: Detail) {
    if (kind) rememberMetric();
    setDetail(kind);
  }
  const list = detail && <MetricList kind={detail} close={()=>openList(undefined)}
    title={detail === "known_members" ? (ru ? "Участники проектов" : "Project members") :
      detail === "active_rules" ? t("Активные правила") : t("Проблемные подключения")} />;
  function metric(title: string, value: string, open?: () => void) {
    const content = <>
      <span style={{flex:1,minWidth:0,textAlign:"start",overflowWrap:"anywhere"}}>
        {title}
      </span>
      <strong style={{fontVariantNumeric:"tabular-nums"}}>{value}</strong>
    </>;
    const style = {
      display:"flex", alignItems:"center", gap:12, width:"100%",
      minHeight:42, boxSizing:"border-box" as const,
    };
    return open && value !== missing
      ? <button key={title} type="button" className="r51-row r6-row"
          style={style} onClick={() => open()}>
          {content}<R3Icon name="go" size={16} />
        </button>
      : <div key={title} className="r51-row r6-row" style={style}>
          {content}
        </div>;
  }
  const period = periodLabel(days,ru);
  if (list) return list;
  if (searching && !totals) return null;
  const stats = overviewPeriod(snapshot?.counts, days);
  const chart = snapshot && <R81Chart buckets={stats.buckets} data={snapshot.counts} ru={ru} />;
  const active = stats.active?.toLocaleString(locale) ?? missing;
  const signedUp = stats.newUsers?.toLocaleString(locale) ?? missing;
  const members = registryCount("known_members");
  const label = selected === "new"
    ? t("Новые пользователи")
    : (ru ? "Участники проектов" : "Project members");
  const value = selected === "new" ? signedUp : members;
  const verified = snapshot?.counts.verified_users;
  const total = verified === undefined ? missing : verified.toLocaleString(locale);
  const newCount = snapshot?.counts.new_users;
  const share = signedUp !== missing &&
    typeof newCount === "number" && verified !== undefined && verified > 0
    ? newCount / verified : undefined;
  if (!totals) {
    const nextDays = days === 7 ? 30 : days === 30 ? 1 : 7;
    const nextPeriod = nextDays === 1
      ? (ru ? "24 часа" : "24 hours")
      : nextDays + (ru ? " дней" : " days");
    const isNew = selected === "new";
    const activeContent = <>
      <span>{ru ? "Активные" : "Active users"}</span>
      <strong>{active}</strong>
    </>;
    const selectedContent = <>
      <span>{isNew
        ? (ru ? "Новые пользователи" : "New users")
        : (ru ? "Участники проектов" : "Project members")}</span>
      <strong>{value}</strong>
      {!isNew && value !== missing
          ? <small>{ru ? "Текущий состав" : "Current membership"}</small>
          : null}
    </>;
    return <section className="s2-box s2-overview r6-panel r81-overview"
      aria-label={ru ? "Статистика платформы" : "Platform statistics"}>
      <div className="r81-top">
        <button type="button" className="r81-title"
          onClick={() => showTotals(true)}>
          <span>{ru ? "Статистика платформы" : "Platform statistics"}</span>
          <span aria-hidden="true">→</span>
        </button>
        <button type="button" className="r81-switch"
          aria-label={isNew
            ? (ru ? "Показать участников проектов" : "Show project members")
            : (ru ? "Показать новых пользователей" : "Show new users")}
          onClick={() => select(isNew ? "members" : "new")}>
          {isNew ? (ru ? "Участники" : "Members")
            : (ru ? "Новые" : "New users")} <span aria-hidden="true">↻</span>
        </button>
      </div>
      {snapshot ? <>
        <div className="r81-metrics" aria-live="polite">
          {active !== missing
            ? <button type="button" className="r81-value r81-active"
                aria-label={t("Активные пользователи") + " · " + active + " · " + period}
                onClick={() => users("active")}>{activeContent}</button>
            : <div className="r81-value r81-active">{activeContent}</div>}
          {value !== missing
            ? <button type="button" className="r81-value r81-selected"
                aria-label={label + " · " + value + (isNew ? " · " + period : "")}
                onClick={() => isNew ? users("new") : openList("known_members")}>{selectedContent}</button>
            : <div className="r81-value r81-selected">{selectedContent}</div>}
        </div>
        {chart}
        <div className="r81-bottom">
          <button type="button" className="r81-period"
            aria-label={t("Период") + " · " + period +
              (ru ? ". Переключить на " : ". Switch to ") + nextPeriod}
            onClick={() => { set(undefined); fail(""); setDays(nextDays); }}>
            <R3Icon name="history" size={15} />
            {typeof days==="number" ? period : (ru?"Свой период":"Custom range")}
          </button>
          <button type="button" className="r81-users"
            onClick={() => users()}>
            <span>{ru ? "Пользователи" : "Users"}</span>
            <strong>{total}</strong>
            <R3Icon name="go" size={15} />
          </button>
        </div>
      </> : error
        ? <div className="r81-bottom">
            <span role="alert">{t(error)}</span>
            <button type="button" className="r81-period"
              onClick={() => { fail(""); bump(n => n+1); }}>
              {t("Обновить обзор")}
            </button>
          </div>
        : <p role="status">{t("Загружаем обзор…")}</p>}
    </section>;
  }
  return <section className="s2-box s2-overview r6-panel"
      data-r4-level="statistics">
    <>
      <div className="s2-head">
        <button type="button" data-r4-back className="r4-back r7-back" aria-label={t("Назад")}
          onClick={() => showTotals(false)}>‹</button>
        <button type="button" className="r7-icon-action r82-refresh" disabled={!snapshot && !error}
          aria-label={t("Обновить обзор")}
          onClick={() => { set(undefined); fail(""); bump(n => n+1); }}>↻</button>
        <R3Title title={ru ? "Статистика" : "Statistics"} help={ru
          ? "Доля новых рассчитана от всех подтверждённых пользователей. Активность учитывается по сохранённым сессиям. Новые пользователи зарегистрировались за выбранный период. Каждый участник действующих проектов учитывается один раз."
          : "New users are shown as a share of all verified users. Activity comes from retained sessions. New users registered during the selected period. Each active member of active projects is counted once."} />
      </div>
      <div role="group" aria-label={t("Период")}
        style={{display:"grid",gridTemplateColumns:"repeat(3,minmax(0,1fr)) 42px",gap:2}}>
        {[7,30,1].map(n => <button type="button" key={n}
          className={days === n ? "r6-primary" : "r4-secondary"}
          aria-pressed={days === n}
          onClick={() => {
            if (days === n) return;
            set(undefined); fail(""); setDays(n);
          }}>
          {n === 1 ? (ru ? "24 часа" : "24 hours")
            : n + (ru ? " дней" : " days")}
        </button>)}
        <button type="button" className="r82-calendar" aria-haspopup="dialog"
          aria-label={ru ? "Календарь · выбрать период" : "Calendar · select range"}
          onClick={() => showCalendar(new Date())}>
          <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" aria-hidden="true">
            <rect x="3" y="5" width="18" height="16" rx="3"/><path d="M7 3v4m10-4v4M3 10h18M8 15h2m4 0h2"/>
          </svg>
        </button>
      </div>
      {calendar && <RangeDialog days={days} ru={ru} close={() => showCalendar(undefined)}
        apply={next => {set(undefined); fail(""); setDays(next); bump(v => v+1);}} />}
    </>
    {snapshot ? <>
      <div className="r82-summary">
        <span>{ru ? "Итоги за период" : "Period totals"}</span>
        <small>{period}</small>
      </div>
      {chart}
        <div className="r6-list">
          {metric(t("Активные пользователи"),active,() => users("active"))}
          {metric(t("Новые пользователи"),share === undefined ? signedUp :
            signedUp + " · " + share.toLocaleString(locale,{style:"percent",maximumFractionDigits:2}),() => users("new"))}
        </div>
        <h3>{ru ? "Сейчас" : "Now"}</h3>
        <div className="r6-list">
          {metric(ru ? "Пользователи" : "Users",total,() => users())}
          {metric(ru ? "Участники проектов" : "Project members",members,()=>openList("known_members"))}
          {countKeys.filter(k => k !== "verified_users").map(k =>
            metric(t(metrics[k]),snapshot.counts[k].toLocaleString(locale),
              k.endsWith("_admins") ? () => staff(k.split("_")[0]) :
              k === "resources" ? () => openResources("") :
              k === "operations" ? (audit ? operations : undefined) :
              () => projects(k === "active_projects" ? "ACTIVE" : "STAGED")))}
          {metric(t("Боты"),registryCount("bots"),openBots)}
          {metric(t("Привязки"),registryCount("bot_bindings"),openBots)}
          {metric(t("Группы"),registryCount("groups"),() => openResources("GROUP"))}
          {metric(t("Каналы"),registryCount("channels"),() => openResources("CHANNEL"))}
          {metric(t("Проблемные подключения"),registryCount("problem_bindings"),()=>openList("problem_bindings"))}
          {metric(t("Активные правила"),registryCount("active_rules"),()=>openList("active_rules"))}
        </div>
        <small>{ru ? "Обновлено" : "Updated"} · {snapshot.received.toLocaleString(locale, {
          day:"numeric", month:"short", hour:"2-digit", minute:"2-digit", timeZoneName:"short"
        })}</small>
    </> : error ? <p role="alert">{t(error)}</p> : <p role="status">{t("Загружаем обзор…")}</p>}
  </section>;
};
}

function RangeDialog({days,ru,close,apply}:{
  days:StatsPeriod;ru:boolean;close:()=>void;apply:(value:StatsPeriod)=>void;
}) {
  const now=Math.floor(Date.now()/60000)*60;
  const [a,start]=useState(utc(typeof days==="number"?now-days*86400:days.from_secs));
  const [b,end]=useState(utc(typeof days==="number"?now:days.until_secs));
  function parse(v:string) {
    if (!/^\d{4}-\d\d-\d\dT\d\d:\d\d$/.test(v)) return NaN;
    const n=Date.parse(v+"Z")/1000;
    return Number.isSafeInteger(n) && n>=0 && utc(n)===v ? n : NaN;
  }
  const from_secs=parse(a),until_secs=parse(b);
  const valid=from_secs<until_secs && until_secs<=now;
  const style={width:"100%",minWidth:0,boxSizing:"border-box" as const};
  return <SafeDialog open title={ru?"Период статистики":"Statistics period"} onClose={close}>
    <div className="stack-sm">
      <div className="r82-ranges">
        {[1,7,30].map(n=><button type="button" key={n} aria-pressed={days===n}
          onClick={()=>{apply(n);close();}}><strong>{periodLabel(n,ru)}</strong>
          <small>{utc(now-n*86400).replace("T"," ")} — {utc(now).replace("T"," ")} UTC</small>
        </button>)}
      </div>
      <label>{ru?"Начало (UTC)":"From (UTC)"}
        <input style={style} type="datetime-local" value={a} min={utc(0)}
          max={utc(now)} onChange={e=>start(e.target.value)}/></label>
      <label>{ru?"Конец, не включая (UTC)":"Until, exclusive (UTC)"}
        <input style={style} type="datetime-local" value={b} min={utc(0)}
          max={utc(now)} onChange={e=>end(e.target.value)}/></label>
      {!valid && <small role="alert">{ru?"Конец должен быть позже начала и не в будущем."
        :"End must be after start and cannot be in the future."}</small>}
      <button type="button" className="r6-primary" disabled={!valid}
        onClick={()=>{ if(valid) apply({from_secs,until_secs}); close(); }}>
        {ru?"Применить":"Apply"}
      </button>
    </div>
  </SafeDialog>;
}
