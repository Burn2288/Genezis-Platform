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
  const time = (utc: string) => new Date(utc).toLocaleString(en ? "en-GB" : "ru-RU", { timeZone: "UTC" });
  return <section className="at-box" style={{overflowWrap:"anywhere"}}>
    <h1>{t("Заявки и источники", "Applications and sources")}</h1>
    <p>{name}</p>
    <label>{t("Период", "Period")}
      <select className="field-select" value={period} onChange={e => refresh(e.target.value as AnalyticsPeriodPreset)}>
        {periods.map(([id, ru, english]) => <option key={id} value={id}>{t(ru, english)}</option>)}
      </select>
    </label>
    <p>{time(window.from)} – {time(window.to)} UTC</p>
    <button disabled={loading} onClick={() => refresh(period)}>{t("Обновить", "Refresh")}</button>
    {loading && <p role="status">{t("Загружаем статистику…", "Loading statistics…")}</p>}
    {failed && <p role="alert">{t("Не удалось проверить данные. Обновите статистику.", "Could not verify data. Refresh statistics.")}</p>}
    {snapshot?.suppressed && <p>{t("Статистика скрыта для защиты малых групп.", "Statistics hidden to protect small groups.")}</p>}
    {data && <>
      {!data.coverage_complete && <p>{t("Данные за период неполные.", "Partial coverage for this period.")}</p>}
      <h2>{t("Новые участники", "New members")} · {count(entries?.new_members)}</h2>
      <p>{t("Учитывается первое подтверждённое вступление за период. Повторные входы исключены.",
        "Counts confirmed first joins during this period, excluding reentries.")}</p>
      <h2>{t("Оформление", "Applications")}</h2>
      <p>{t("По первой попытке оформления за период. Решения по отправленным анкетам на конец периода.",
        "First attempts during the period, with decisions on submitted applications at period end.")}</p>
      <dl>
        <dt>{t("Начали оформление", "Started")}</dt><dd>{count(data.eligible_count)}</dd>
        <dt>{t("Заполненные анкеты", "Completed forms")}</dt><dd>{count(data.answered_count)}</dd>
        <dt>{t("Доля завершивших", "Completion rate")}</dt><dd>{formatRatioPercent(data.answered_count, data.eligible_count) ?? missing}</dd>
        <dt>{t("Одобрено", "Approved")}</dt><dd>{entries?.approved === null ? hidden : count(entries?.approved)}</dd>
        <dt>{t("Отклонено", "Declined")}</dt><dd>{entries?.declined === null ? hidden : count(entries?.declined)}</dd>
      </dl>
      <h2>{t("Источники привлечения", "Acquisition sources")}</h2>
      <p>{t("Неизвестный источник", "Unknown source")} · {data.suppressed_groups_count ? hidden : count(data.unknown_count)}</p>
      <p>{t("Ответы разделены по версиям анкет и кампаниям.", "Answers are separated by form version and campaign.")}</p>
      <ul>{data.source_groups.map((g, index) => <li key={index}>
        {g.suppressed !== false ? hidden : <>
          {g.choice_label || t("Без названия", "Unlabelled")} · {t("Версия", "Version")} {g.form_version}
          {g.campaign_id && <> · {t("Кампания", "Campaign")} {g.campaign_id} ({g.campaign_revision})</>}
          {" — "}{count(g.completed_count)}
        </>}
      </li>)}</ul>
      {data.next_cursor && <button disabled={loading} onClick={() => {
        wait(true);
        page(data.next_cursor ?? undefined);
      }}>{t("Ещё источники", "More sources")}</button>}
    </>}
    {onBack && <button className="at-link" onClick={onBack}>{t("Назад", "Back")}</button>}
  </section>;
}
