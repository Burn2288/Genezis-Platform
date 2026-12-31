import "./AnalyticsMetrics.css";
import { useEffect, useState } from "react";
import {
  buildAnalyticsWindow, readAnalyticsProjection, formatRatioPercent,
  type AnalyticsProjectionPayload, type AnalyticsPeriodPreset,
} from "../api/analytics";

type Props = {
  tenantId: string;
  communityId: string;
  name: string;
  en: boolean;
  onBack?: () => void;
};

const periods = [
  ["cohort_24h", "24 часа", "24 hours"],
  ["last_7d", "7 дней", "7 days"],
  ["last_30d", "30 дней", "30 days"],
] as const;

export function CommunityAnalytics({ tenantId, communityId, name, en, onBack }: Props) {
  const [period, select] = useState<AnalyticsPeriodPreset>("last_7d");
  const [window, pin] = useState(() => buildAnalyticsWindow(period));
  const [cursor, page] = useState<string>();
  const [snapshot, show] = useState<AnalyticsProjectionPayload>();
  const [failed, fail] = useState(false);
  const [loading, wait] = useState(true);

  function refresh(preset: AnalyticsPeriodPreset) {
    select(preset);
    show(undefined);
    fail(false);
    wait(true);
    page(undefined);
    pin(buildAnalyticsWindow(preset));
  }

  useEffect(() => {
    let live = true;
    readAnalyticsProjection({ tenantId, communityId, ...window, page: { limit: 25, cursor } })
      .then(({ result }) => {
        if (!live) return;
        const data = result.analytics;
        if (result.view !== "ANALYTICS" || !data || result.self || result.editor ||
            data.tenant_id !== tenantId || data.community_id !== communityId ||
            data.coverage_start !== window.from || data.coverage_end !== window.to ||
            data.as_of !== window.as_of || typeof data.suppressed !== "boolean" ||
            !Array.isArray(data.source_groups) || (cursor && data.next_cursor === cursor)) throw Error();
        show(previous => cursor && previous && !data.suppressed
          ? { ...data, source_groups: [...previous.source_groups, ...data.source_groups] } : data);
        wait(false);
      }).catch(() => {
        if (live) {
          show(undefined);
          fail(true);
          wait(false);
        }
      });
    return () => { live = false; };
  }, [tenantId, communityId, window, cursor]);

  const t = (ru: string, english: string) => en ? english : ru;
  const missing = t("Нет данных", "No data");
  const hidden = t("Скрыто", "Hidden");
  const count = (n?: number | null) => typeof n === "number" && Number.isSafeInteger(n) && n >= 0 ? n : missing;
  const data = snapshot && !snapshot.suppressed ? snapshot : undefined;
  const entries = data?.admissions;
  const touches = data?.campaign_touches;
  const floor = Math.max(3, data?.suppression_policy?.min_group_size ?? 3);
  const verified = touches && typeof touches.suppressed === "boolean" &&
    Array.isArray(touches.rows) && touches.rows.every(row =>
      (row.kind === "FIRST" || row.kind === "REENTRY") &&
      Number.isSafeInteger(row.people) && row.people >= floor &&
      ((row.campaign_id === null && row.revision === null) ||
       (typeof row.campaign_id === "string" && /^[a-zA-Z0-9._-]+$/.test(row.campaign_id) &&
        typeof row.revision === "number" && Number.isSafeInteger(row.revision) && row.revision > 0))) ? touches : null;
  const shortDate = (value: string) => new Date(value).toLocaleDateString(en ? "en-GB" : "ru-RU",
    { day: "numeric", month: "short", year: "numeric" });
  const time = (utc: string) => new Date(utc).toLocaleString(en ? "en-GB" : "ru-RU", { timeZone: "UTC" });
  const periodName = periods.find(([id]) => id === period)![en ? 2 : 1];
  const metric = (label: string, value: string | number) => (
    <div style={{ display: "flex", flexWrap: "wrap", justifyContent: "space-between", gap: 8,
      paddingBlock: 9, borderBottom: "1px solid var(--border-subtle)" }}>
      <dt>{label}</dt>
      <dd style={{ margin: 0, fontWeight: 700, fontVariantNumeric: "tabular-nums" }}>{value}</dd>
    </div>
  );
  return <section className="at-box s5-analytics" style={{ overflowWrap: "anywhere", gridTemplateColumns: "minmax(0, 1fr)" }}>
    <div className="r5-overview">
      {onBack && <button type="button" className="r4-back r7-back" aria-label={t("Назад","Back")} onClick={onBack}>‹</button>}
      <h1 data-route-heading="true" tabIndex={-1} style={{margin:0}}>{t("Аналитика проекта","Project analytics")}</h1>
    </div>
    <strong>{t("Проект","Project")} · <bdi>{name}</bdi></strong>
    <div className="stack-xs">
      <label htmlFor="analytics-period">{t("Период", "Period")}</label>
      <div style={{ display: "grid", gridTemplateColumns: "minmax(0, 1fr) auto", gap: 8 }}>
        <select id="analytics-period" className="field-select" style={{ minWidth: 0, minHeight: 48, width: "100%" }}
          value={period} onChange={e => refresh(e.target.value as AnalyticsPeriodPreset)}>
          {periods.map(([id, ru, english]) => <option key={id} value={id}>{t(ru, english)}</option>)}
        </select>
        <button className="r4-secondary" disabled={loading} onClick={() => refresh(period)}>{t("Обновить", "Refresh")}</button>
      </div>
    </div>
    <details data-testid="analytics-range" className="r4-hint">
      <summary>{shortDate(window.from)} — {shortDate(window.to)}</summary>
      <strong>{t("Точные границы", "Exact times")} · UTC</strong>
      <dl style={{ margin: 0 }}>
        {metric(t("С", "From"), time(window.from))}
        {metric(t("До", "Until"), time(window.to))}
      </dl>
    </details>
    {loading && <p role="status">{t("Загружаем статистику…", "Loading statistics…")}</p>}
    {failed && <p role="alert">{t("Не удалось проверить данные. Обновите статистику.", "Could not verify data. Refresh statistics.")}</p>}
    {snapshot?.suppressed && <p>{t("Статистика скрыта для защиты малых групп.", "Statistics hidden to protect small groups.")}</p>}
    {data && <>
      <section data-testid="analytics-results" className="stack-sm">
        <h2 style={{ margin: 0 }}>{t("Результаты за", "Results for")} {periodName}</h2>
        {!data.coverage_complete && <p>{t("Данные за период неполные.", "Partial coverage for this period.")}</p>}
        <strong>{t("Новые участники", "New members")} · {count(entries?.new_members)}</strong>
        <small>{t("Только первые подтверждённые вступления. Повторные входы исключены.",
          "Only confirmed first joins. Reentries are excluded.")}</small>
        <dl className="r3-analytics-metrics">
          {metric(t("Начали регистрацию", "Started"), count(data.eligible_count))}
          {metric(t("Заполненные анкеты", "Completed forms"), count(data.answered_count))}
          {metric(t("Доля завершивших", "Completion rate"), formatRatioPercent(data.answered_count, data.eligible_count) ?? missing)}
          {Number.isSafeInteger(data.answered_count) && Number.isSafeInteger(data.eligible_count) &&
            data.eligible_count > 0 && data.answered_count >= 0 && data.answered_count <= data.eligible_count &&
            <div><dt className="sr-only">{t("Доля завершивших", "Completion rate")}</dt>
              <dd style={{margin:0,width:"100%"}}><progress aria-label={t("Доля завершивших", "Completion rate")} value={data.answered_count} max={data.eligible_count} /></dd></div>}
          {metric(t("Отправлено заявок", "Applications submitted"), entries?.submitted === null ? hidden : count(entries?.submitted))}
          {metric(t("Одобрено", "Approved"), entries?.approved === null ? hidden : count(entries?.approved))}
          {metric(t("Отклонено", "Declined"), entries?.declined === null ? hidden : count(entries?.declined))}
        </dl>
        <small>{t("Считаем регистрации, начатые за период. Повторные попытки одного вступления объединены. Заявки учитываются только при подтверждённой связи с анкетой. Решения показаны на конец периода.",
          "Completion is measured against first attempts in this period. Decisions are shown as of the period end.")}</small>
      </section>
      <h2>{t("Источники привлечения", "Acquisition sources")}</h2>
      <p>{t("Неизвестный источник", "Unknown source")} · {data.suppressed_groups_count ? hidden : count(data.unknown_count)}</p>
      <small>{t("Доля от всех заполненных анкет за период. Версии анкет и кампании учитываются отдельно.",
        "Share of completed forms in this period. Versions and campaigns are counted separately.")}</small>
      {!data.source_groups.length && !data.next_cursor && <p>{data.suppressed_groups_count
        ? t("Источники малых групп скрыты.", "Sources for small groups are hidden.")
        : data.answered_count === 0 && data.coverage_complete
          ? t("За этот период анкеты не заполняли. Выберите другой период.", "No forms completed. Try another period.")
          : t("За этот период нет доступных сведений об источниках.", "No source information available for this period.")}</p>}
      <ul className="r3-analytics-sources">{data.source_groups.map((g, index) => <li key={index}>
        {g.suppressed !== false ? hidden : <>
          <strong>{g.choice_label || t("Без названия", "Unlabelled")}</strong> · {t("Версия", "Version")} {g.form_version}
          {g.campaign_id && verified?.rows.some(row =>
            row.campaign_id === g.campaign_id && row.revision === g.campaign_revision) &&
            <> · {t("Кампания", "Campaign")} {g.campaign_id} ({g.campaign_revision})</>}
          {typeof count(g.completed_count) === "number" && typeof count(data.answered_count) === "number" &&
            data.answered_count > 0 && g.completed_count <= data.answered_count ? <div className="stack-xs">
              <b>{g.completed_count} {t("из", "of")} {data.answered_count} · {en
                ? formatRatioPercent(g.completed_count, data.answered_count)
                : formatRatioPercent(g.completed_count, data.answered_count)?.replace(".", ",")}</b>
              <progress max={data.answered_count} value={g.completed_count} style={{width:"100%",accentColor:"var(--r3-accent)"}}
                aria-label={g.choice_label || t("Без названия", "Unlabelled")} />
            </div> : <> — {count(g.completed_count)}</>}
        </>}
      </li>)}</ul>
      {data.next_cursor && <button disabled={loading} onClick={() => {
        wait(true);
        page(data.next_cursor ?? undefined);
      }}>{t("Ещё источники", "More sources")}</button>}
      <section data-testid="campaign-touches">
        <h2>{t("Связанные рекламные кампании", "Linked campaigns")}</h2>
        <details><summary>{t("Как считаются переходы?", "How are touches counted?")}</summary>
        <p>{t("Первое известное касание сохраняется при смене кампании. Повторный вход учитывается, только если подтверждены выход из группы и новое вступление. Открытие приложения не считается. Без подтверждённой связи кампания неизвестна.",
          "A campaign change preserves the first known touch. Reentry requires confirmation that the person left the group and then rejoined. Opening the app does not count. Without a verified link, the campaign is unknown.")}</p>
        <p>{t("В каждой строке человек учитывается один раз. Один человек может входить в несколько строк.",
          "Each row counts distinct people. The same person may appear in multiple rows.")}</p></details>
        {verified?.suppressed && <p>{t("Часть статистики скрыта для защиты малых групп.",
          "Some statistics are hidden to protect small groups.")}</p>}
        {!verified || (!verified.rows.length && !verified.suppressed)
          ? <p>{t("Нет подтверждённых данных за период.", "No confirmed data for this period.")}</p>
          : (["FIRST", "REENTRY"] as const).map(kind => {
            const rows = verified.rows.filter(row => row.kind === kind);
            return rows.length > 0 && <section key={kind}>
              <h3>{kind === "FIRST" ? t("Первичное касание", "First touch") : t("Повторный вход", "Reentry")}</h3>
              <ul>{rows.map(row => <li key={JSON.stringify([row.campaign_id, row.revision])}>
                {row.campaign_id ? <>{row.campaign_id} · {t("Версия", "Version")} {row.revision}</>
                  : t("Кампания не подтверждена", "Unconfirmed campaign")}
                {" — "}{row.people}
              </li>)}</ul>
            </section>;
          })}
      </section>
    </>}

  </section>;
}
