import { R81Chart } from "./R81Chart";
import { overviewPeriod } from "./R81Series";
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
type OverviewCounts = Counts & {
  known_members?: number | null;
  active_rules?: number | null;
  problem_bindings?: number | null;
  open_tickets?: number | null;
  bots?: number;
  bot_bindings?: number;
  groups?: number;
  channels?: number;
  period_days?: number;
  new_users?: number | null;
  active_users?: number | null;
};

return function Overview({ reportTickets, searching, audit, days, setDays, totals, showTotals, openBots, openResources, users, projects, staff, operations }: {
  reportTickets: (value: number | undefined) => void;
  searching: boolean;
  totals: boolean;
  showTotals: (next: boolean) => void;
  users: (period?: "active" | "new") => void;
  projects: () => void;
  staff: (status: string) => void;
  operations: () => void;
  support?: () => void;
  audit: boolean;
  days: number;
  setDays: (days: number) => void;
  openBots: () => void;
  openResources: (kind: "" | "GROUP" | "CHANNEL") => void;
}) {
  const { t, locale } = usePlatformText();
  const [revision, bump] = useState(0);
  const [snapshot, set] = useState<{ counts: OverviewCounts; received: Date }>();
  const [error, fail] = useState<TextKey | "">("");
  useEffect(() => {
    let current = true;
    request<OverviewCounts>("overview", days === 7 ? {} : { period_days: days })
      .then((counts) => {
        if (
          !countKeys.every(
            (k) => Number.isSafeInteger(counts[k]) && counts[k] >= 0,
          )
        )
          throw Error();
        if (!current) return;
        const received = new Date();
        set({ counts, received });
        const tickets = counts.open_tickets;
        reportTickets(typeof tickets === "number" && Number.isSafeInteger(tickets) && tickets > 0 ? tickets : undefined);
      })
      .catch(() => {
        if (current) fail("Не удалось загрузить обзор.");
      });
    return () => {
      current = false;
      reportTickets(undefined);
    };
  }, [revision, days, reportTickets]);
  function registryCount(key: "known_members" | "active_rules" | "problem_bindings" | "open_tickets" | "bots" | "bot_bindings" | "groups" | "channels") {
    const count = snapshot?.counts[key];
    return typeof count === "number" && Number.isSafeInteger(count) && count >= 0
      ? count.toLocaleString(locale === "en" ? "en-US" : "ru-RU")
      : t("нет данных");
  }
  const [selected, select] = useState<"new" | "members">("new");
  const ru = locale === "ru";
  const missing = t("нет данных");
  function metric(title: string, value: string, open?: () => void) {
    const content = <>
      <span style={{flex:1,minWidth:0,textAlign:"start",overflowWrap:"anywhere"}}>
        {title}
      </span>
      <strong style={{fontVariantNumeric:"tabular-nums"}}>{value}</strong>
    </>;
    const style = {
      display:"flex", alignItems:"center", gap:12, width:"100%",
      minHeight:48, boxSizing:"border-box" as const,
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
  const period = days === 1 ? (ru ? "24 часа" : "24 hours") : days + (ru ? " дней" : " days");
  if (searching && !totals) return null;
  const stats = overviewPeriod(snapshot?.counts, days);
  const active = stats.active?.toLocaleString(locale) ?? missing;
  const signedUp = stats.newUsers?.toLocaleString(locale) ?? missing;
  const members = registryCount("known_members");
  const label = selected === "new"
    ? t("Новые пользователи")
    : (ru ? "Участники проектов" : "Project members");
  const value = selected === "new" ? signedUp : members;
  const scope = selected === "new"
    ? (ru ? "За период" : "During period")
    : (ru ? "Сейчас" : "Now");
  const verified = snapshot?.counts.verified_users;
  const total = verified === undefined ? missing : verified.toLocaleString(locale);
  const newCount = snapshot?.counts.new_users;
  const share = selected === "new" && signedUp !== missing &&
    typeof newCount === "number" && verified !== undefined && verified > 0
    ? newCount / verified : undefined;
  if (!totals) {
    const nextDays = days === 7 ? 30 : days === 30 ? 1 : 7;
    const nextPeriod = nextDays === 1
      ? (ru ? "24 часа" : "24 hours")
      : nextDays + (ru ? " дней" : " days");
    const isNew = selected === "new";
    const fraction = share === undefined ? undefined
      : share.toLocaleString(locale,{style:"percent",maximumFractionDigits:2});
    const activeContent = <>
      <span>{ru ? "Активные" : "Active users"}</span>
      <strong>{active}</strong>
    </>;
    const selectedContent = <>
      <span>{isNew
        ? (ru ? "Новые пользователи" : "New users")
        : (ru ? "Участники проектов" : "Project members")}</span>
      <strong>{value}</strong>
      {isNew && fraction !== undefined
        ? <small>{ru ? "из " : "of "}{total}
            {ru ? " подтверждённых" : " verified"} · {fraction}</small>
        : !isNew && value !== missing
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
          {isNew && signedUp !== missing
            ? <button type="button" className="r81-value r81-selected"
                aria-label={label + " · " + value + " · " + period +
                  (fraction === undefined ? "" : (ru ? " из " : " of ") +
                    total + (ru ? " подтверждённых" : " verified") + " · " + fraction)}
                onClick={() => users("new")}>{selectedContent}</button>
            : <div className="r81-value r81-selected">{selectedContent}</div>}
        </div>
        <R81Chart points={stats.activeHistory} days={days} ru={ru} />
        <div className="r81-bottom">
          <button type="button" className="r81-period"
            aria-label={t("Период") + " · " + period +
              (ru ? ". Переключить на " : ". Switch to ") + nextPeriod}
            onClick={() => { set(undefined); fail(""); setDays(nextDays); }}>
            <R3Icon name="history" size={15} />
            {period} <span aria-hidden="true">↻</span>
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
      data-r4-level={totals ? "statistics" : undefined}>
    <>
      <div className="s2-head">
        <button type="button" data-r4-back className="r4-back r7-back" aria-label={t("Назад")}
          onClick={() => showTotals(false)}>‹</button>
        <R3Title title={ru ? "Статистика" : "Statistics"} help={ru
          ? "Активность учитывается по сохранённым сессиям. Новые пользователи зарегистрировались за выбранный период. Каждый участник действующих проектов учитывается один раз."
          : "Activity comes from retained sessions. New users registered during the selected period. Each active member of active projects is counted once."} />
      </div>
      <div role="group" aria-label={t("Период")}
        style={{display:"grid",gridTemplateColumns:"repeat(3,minmax(0,1fr))",gap:6}}>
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
      </div>
    </>
    {snapshot ? <>
      <div className="s6-hero" aria-live="polite">
        {active !== missing
          ? <button type="button" className="s2-stat"
              onClick={() => users("active")}>
              <small>{t("Активные пользователи")}</small>
              <strong>{active}</strong>
            </button>
          : <div className="s2-stat">
              <small>{t("Активные пользователи")}</small>
              <strong>{active}</strong>
            </div>}
      </div>
      <div className="at-box stack-sm r7-stat">
        <div style={{display:"grid",gridTemplateColumns:"minmax(0,1fr) auto",
          alignItems:"center",gap:10}}>
          {selected === "new" && signedUp !== missing
            ? <button type="button" onClick={() => users("new")}
                style={{display:"flex",alignItems:"center",gap:6,
                  minWidth:0,minHeight:48,width:"100%",padding:0,
                  background:"transparent",border:0,color:"inherit",
                  textAlign:"start",justifyContent:"space-between"}}>
                <span style={{display:"grid",gap:4,minWidth:0}}>
                  <small className="r6-meta">{scope}</small>
                  <strong style={{fontSize:15,overflowWrap:"anywhere"}}>
                    {label}
                  </strong>
                  <span style={{fontVariantNumeric:"tabular-nums",
                    fontSize:15,overflowWrap:"anywhere"}}>
                    {share === undefined ? value : <>
                      {value}{ru ? " из " : " of "}{total}
                      {ru ? " подтверждённых" : " verified users"}
                      {" · "}{share.toLocaleString(locale,{
                        style:"percent",maximumFractionDigits:2
                      })}
                    </>}
                  </span>
                </span>
                <R3Icon name="go" size={16} />
              </button>
            : <div aria-live="polite" style={{minWidth:0}}>
                <small className="r6-meta">{scope}</small>
                <h3 style={{margin:"4px 0"}}>{label}</h3>
                <strong style={{fontSize:20,fontVariantNumeric:"tabular-nums"}}>
                  {value}
                </strong>
              </div>}
          <button type="button" className="r4-secondary"
            style={{width:"auto",minWidth:0,padding:"6px 10px"}}
            onClick={() => select(selected === "new" ? "members" : "new")}
            aria-label={selected === "new"
              ? (ru ? "Показать участников проектов" : "Show project members")
              : (ru ? "Показать новых пользователей" : "Show new users")}>
            {selected === "new"
              ? (ru ? "Участники" : "Members")
              : (ru ? "Новые" : "New users")} ↻
          </button>
        </div>
        {selected === "members" && <small className="r6-meta">
          {ru ? "Уникальные участники действующих проектов."
            : "Unique members of active projects."}
        </small>}
      </div>
      {totals && <>
        <small className="r6-meta">{ru ? "Показаны итоги. История по дням недоступна." : "Totals only. Daily history is unavailable."}</small>
        <h3>{ru ? "За период" : "During period"}</h3>
        <div className="r6-list">
          {metric(t("Активные пользователи"),active,() => users("active"))}
          {metric(t("Новые пользователи"),signedUp,() => users("new"))}
        </div>
        <h3>{ru ? "Сейчас" : "Now"}</h3>
        <div className="r6-list">
          {metric(ru ? "Пользователи" : "Users",total,() => users())}
          {metric(ru ? "Участники проектов" : "Project members",members)}
          {countKeys.filter(k => k !== "verified_users").map(k =>
            metric(t(metrics[k]),snapshot.counts[k].toLocaleString(locale),
              k.endsWith("_admins") ? () => staff(k.split("_")[0]) :
              k === "resources" ? () => openResources("") :
              k === "operations" ? (audit ? operations : undefined) : projects))}
          {metric(t("Боты"),registryCount("bots"),openBots)}
          {metric(t("Привязки"),registryCount("bot_bindings"),openBots)}
          {metric(t("Группы"),registryCount("groups"),() => openResources("GROUP"))}
          {metric(t("Каналы"),registryCount("channels"),() => openResources("CHANNEL"))}
          {metric(t("Проблемные подключения"),registryCount("problem_bindings"))}
          {metric(t("Активные правила"),registryCount("active_rules"))}
        </div>
        <small>{ru ? "Обновлено" : "Updated"} · {snapshot.received.toLocaleString(locale, {
          day:"numeric", month:"short", hour:"2-digit", minute:"2-digit", timeZoneName:"short"
        })}</small>
      </>}
    </> : error ? <p role="alert">{t(error)}</p> : <p role="status">{t("Загружаем обзор…")}</p>}
    {totals && <button className="r4-secondary" disabled={!snapshot && !error}
      onClick={() => { set(undefined); fail(""); bump(n => n+1); }}>{t("Обновить обзор")}</button>}
  </section>;
};
}
