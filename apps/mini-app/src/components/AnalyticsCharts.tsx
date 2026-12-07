import { useMemo } from "react";
import {
  formatRatioPercent,
  type AnalyticsDiscrepancyMetric,
  type AnalyticsRateMetric,
  type AnalyticsSourceGroup,
} from "../api/analytics";
import { useI18n, type Locale } from "../i18n";
import { StatusBadge, type StatusTone } from "./StatusBadge";

export interface AnalyticsChartsProps {
  readonly eligibleCount: number;
  readonly answeredCount: number;
  readonly topSuppressed: boolean;
  readonly observedCoverage: AnalyticsRateMetric;
  readonly campaignCoverage: AnalyticsRateMetric;
  readonly discrepancyRate: AnalyticsDiscrepancyMetric;
  readonly confirmedReentryRate: AnalyticsRateMetric;
  readonly sourceGroups: readonly AnalyticsSourceGroup[];
  readonly reducedMotion?: boolean;
  readonly locale?: Locale;
}

interface ChartCopy {
  readonly ratesTitle: string;
  readonly ratesSubtitle: string;
  readonly groupsTitle: string;
  readonly groupsSubtitle: string;
  readonly completionLabel: string;
  readonly observedLabel: string;
  readonly campaignLabel: string;
  readonly discrepancyLabel: string;
  readonly reentryLabel: string;
  readonly noData: string;
  readonly suppressedMask: string;
  readonly suppressedGroupShort: string;
  readonly groupsEmpty: string;
  readonly noCampaignTag: string;
  readonly unknownKindTag: string;
  readonly otherKindTag: string;
  readonly revPrefix: string;
  readonly shareOfAnsweredPrefix: string;
  readonly barAriaSuppressed: string;
  readonly barAriaNoData: string;
}

const COPY: Record<Locale, ChartCopy> = {
  ru: {
    ratesTitle: "Визуализация долей и покрытия",
    ratesSubtitle:
      "Каждая метрика показана со своим явным знаменателем; скрытые и пустые срезы не подменяются нулями.",
    groupsTitle: "Распределение по группам источников",
    groupsSubtitle:
      "Версии форм (v1/v2) и категории UNKNOWN / OTHER отображаются строго раздельно.",
    completionLabel: "Завершение анкеты",
    observedLabel: "Покрытие наблюдаемым маршрутом",
    campaignLabel: "Покрытие кампаниями",
    discrepancyLabel: "Расхождение (наблюдение vs ответ)",
    reentryLabel: "Подтверждённые повторные входы",
    noData: "Нет данных",
    suppressedMask: "Скрыто политикой приватности",
    suppressedGroupShort: "Скрыто",
    groupsEmpty: "Нет групп источников для визуализации в выбранном окне.",
    noCampaignTag: "без кампании",
    unknownKindTag: "UNKNOWN",
    otherKindTag: "OTHER",
    revPrefix: "рев.",
    shareOfAnsweredPrefix: "от ответивших",
    barAriaSuppressed: "Скрыто политикой приватности",
    barAriaNoData: "Нет данных для расчёта доли",
  },
  en: {
    ratesTitle: "Rates & Coverage Visualization",
    ratesSubtitle:
      "Each metric displays its explicit denominator; suppressed and empty slices are never masked as zero.",
    groupsTitle: "Source Groups Distribution",
    groupsSubtitle:
      "Form versions (v1/v2) and UNKNOWN / OTHER categories remain strictly separated.",
    completionLabel: "Completion rate",
    observedLabel: "Observed route coverage",
    campaignLabel: "Campaign coverage",
    discrepancyLabel: "Discrepancy (observed vs self-report)",
    reentryLabel: "Confirmed reentry rate",
    noData: "No data",
    suppressedMask: "Hidden by privacy policy",
    suppressedGroupShort: "Suppressed",
    groupsEmpty: "No source groups available to visualize for this window.",
    noCampaignTag: "no campaign",
    unknownKindTag: "UNKNOWN",
    otherKindTag: "OTHER",
    revPrefix: "rev",
    shareOfAnsweredPrefix: "of answered",
    barAriaSuppressed: "Hidden by privacy policy",
    barAriaNoData: "No data to compute percentage",
  },
};

interface RateBarRow {
  readonly id: string;
  readonly label: string;
  readonly tone: StatusTone;
  readonly icon: string;
  readonly numerator: number;
  readonly denominator: number;
  readonly suppressed: boolean;
}

function barFillForTone(tone: StatusTone): string {
  switch (tone) {
    case "ok":
      return "var(--tone-ok-ink, #15803D)";
    case "info":
      return "var(--accent-primary, #0F766E)";
    case "warn":
      return "var(--tone-warn-ink, #B45309)";
    case "danger":
      return "var(--tone-danger-ink, #B91C1C)";
    case "neutral":
      return "var(--ink-secondary, #475569)";
  }
}

function classifyChoiceTag(
  group: AnalyticsSourceGroup,
): "UNKNOWN" | "OTHER" | "KNOWN" {
  const cid = (group.choice_id ?? "").toLowerCase();
  if (group.unknown_count > 0 || cid === "ch-unknown" || cid.endsWith("-unknown")) {
    return "UNKNOWN";
  }
  if (cid === "ch-other" || cid.endsWith("-other")) {
    return "OTHER";
  }
  return "KNOWN";
}

function clampPercent(value: number): number {
  if (!Number.isFinite(value) || value <= 0) {
    return 0;
  }
  if (value >= 100) {
    return 100;
  }
  return value;
}

/**
 * DEV-28 Wave 3 (S8): Accessible horizontal SVG/CSS analytics bar visualization.
 * Responsive down to 320px with zero horizontal overflow and strict privacy masking.
 */
export function AnalyticsCharts({
  eligibleCount,
  answeredCount,
  topSuppressed,
  observedCoverage,
  campaignCoverage,
  discrepancyRate,
  confirmedReentryRate,
  sourceGroups,
  reducedMotion = false,
  locale: localeProp,
}: AnalyticsChartsProps) {
  const i18n = useI18n();
  const activeLocale: Locale = localeProp ?? i18n.locale;
  const copy = useMemo(() => COPY[activeLocale], [activeLocale]);

  const rateRows: readonly RateBarRow[] = useMemo(
    () => [
      {
        id: "completion",
        label: copy.completionLabel,
        tone: "ok",
        icon: "✓",
        numerator: answeredCount,
        denominator: eligibleCount,
        suppressed: topSuppressed,
      },
      {
        id: "observed",
        label: copy.observedLabel,
        tone: "info",
        icon: "i",
        numerator: observedCoverage.numerator,
        denominator: observedCoverage.denominator,
        suppressed: topSuppressed || observedCoverage.suppressed,
      },
      {
        id: "campaign",
        label: copy.campaignLabel,
        tone: "info",
        icon: "#",
        numerator: campaignCoverage.numerator,
        denominator: campaignCoverage.denominator,
        suppressed: topSuppressed || campaignCoverage.suppressed,
      },
      {
        id: "discrepancy",
        label: copy.discrepancyLabel,
        tone: "warn",
        icon: "!",
        numerator: discrepancyRate.numerator,
        denominator: discrepancyRate.denominator,
        suppressed: topSuppressed || discrepancyRate.suppressed,
      },
      {
        id: "reentry",
        label: copy.reentryLabel,
        tone: "neutral",
        icon: "↺",
        numerator: confirmedReentryRate.numerator,
        denominator: confirmedReentryRate.denominator,
        suppressed: topSuppressed || confirmedReentryRate.suppressed,
      },
    ],
    [
      answeredCount,
      campaignCoverage.denominator,
      campaignCoverage.numerator,
      campaignCoverage.suppressed,
      confirmedReentryRate.denominator,
      confirmedReentryRate.numerator,
      confirmedReentryRate.suppressed,
      copy.campaignLabel,
      copy.completionLabel,
      copy.discrepancyLabel,
      copy.observedLabel,
      copy.reentryLabel,
      discrepancyRate.denominator,
      discrepancyRate.numerator,
      discrepancyRate.suppressed,
      eligibleCount,
      observedCoverage.denominator,
      observedCoverage.numerator,
      observedCoverage.suppressed,
      topSuppressed,
    ],
  );

  const maxVisibleGroupCount = useMemo(() => {
    let maxVal = 0;
    for (const g of sourceGroups) {
      if (!g.suppressed && g.completed_count > maxVal) {
        maxVal = g.completed_count;
      }
    }
    return maxVal;
  }, [sourceGroups]);

  const barTransitionStyle = reducedMotion ? undefined : { transition: "width 180ms ease" };

  return (
    <div
      className="stack-md"
      data-testid="analytics-charts"
      style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
    >
      {/* 1. Coverage & Completion Rate Bars */}
      <section
        className="card stack-sm"
        data-testid="analytics-rates-chart"
        aria-labelledby="analytics-rates-chart-heading"
        style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
      >
        <div className="stack-xs" style={{ minWidth: 0 }}>
          <h2 id="analytics-rates-chart-heading" style={{ margin: 0, fontSize: "1.05rem" }}>
            {copy.ratesTitle}
          </h2>
          <p className="text-muted text-sm" style={{ margin: 0 }}>
            {copy.ratesSubtitle}
          </p>
        </div>

        <ul
          className="stack-sm"
          style={{ listStyle: "none", margin: 0, padding: 0, minWidth: 0 }}
        >
          {rateRows.map((row) => {
            const pctText =
              !row.suppressed && row.denominator > 0
                ? formatRatioPercent(row.numerator, row.denominator)
                : null;
            const pctNum =
              !row.suppressed && row.denominator > 0
                ? clampPercent((row.numerator / row.denominator) * 100)
                : 0;

            const ariaDescription = row.suppressed
              ? `${row.label}: ${copy.barAriaSuppressed}`
              : pctText !== null
                ? `${row.label}: ${pctText} (${row.numerator} / ${row.denominator})`
                : `${row.label}: ${copy.barAriaNoData}`;

            return (
              <li
                key={row.id}
                className="card-subtle stack-xs"
                data-testid={`analytics-chart-rate-${row.id}`}
                style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
              >
                <div className="row-between" style={{ minWidth: 0 }}>
                  <span className="text-sm" style={{ fontWeight: 600 }}>
                    {row.label}
                  </span>
                  {row.suppressed ? (
                    <StatusBadge
                      tone="warn"
                      icon="🔒"
                      label={copy.suppressedMask}
                    />
                  ) : pctText !== null ? (
                    <StatusBadge
                      tone={row.tone}
                      icon={row.icon}
                      label={`${pctText} (${row.numerator} / ${row.denominator})`}
                    />
                  ) : (
                    <StatusBadge tone="neutral" icon="—" label={copy.noData} />
                  )}
                </div>

                <div
                  role="img"
                  aria-label={ariaDescription}
                  style={{ width: "100%", minWidth: 0 }}
                >
                  <svg
                    width="100%"
                    height="12"
                    viewBox="0 0 100 12"
                    preserveAspectRatio="none"
                    aria-hidden="true"
                    style={{ display: "block", borderRadius: "999px", overflow: "hidden" }}
                  >
                    <rect
                      x="0"
                      y="0"
                      width="100"
                      height="12"
                      rx="6"
                      fill="var(--border-hairline, #E2E8F0)"
                    />
                    {row.suppressed ? (
                      <rect
                        x="0"
                        y="0"
                        width="100"
                        height="12"
                        rx="6"
                        fill="var(--tone-warn-border, #F59E0B)"
                        opacity="0.35"
                      />
                    ) : pctText !== null ? (
                      <rect
                        x="0"
                        y="0"
                        width={pctNum}
                        height="12"
                        rx="6"
                        fill={barFillForTone(row.tone)}
                        style={barTransitionStyle}
                      />
                    ) : null}
                  </svg>
                </div>
              </li>
            );
          })}
        </ul>
      </section>

      {/* 2. Source Groups Horizontal Bars (preserving form_version & UNKNOWN/OTHER) */}
      <section
        className="card stack-sm"
        data-testid="analytics-groups-chart"
        aria-labelledby="analytics-groups-chart-heading"
        style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
      >
        <div className="stack-xs" style={{ minWidth: 0 }}>
          <h2 id="analytics-groups-chart-heading" style={{ margin: 0, fontSize: "1.05rem" }}>
            {copy.groupsTitle}
          </h2>
          <p className="text-muted text-sm" style={{ margin: 0 }}>
            {copy.groupsSubtitle}
          </p>
        </div>

        {sourceGroups.length === 0 ? (
          <p className="text-muted text-sm" style={{ margin: 0 }}>
            {copy.groupsEmpty}
          </p>
        ) : (
          <ul
            className="stack-sm"
            style={{ listStyle: "none", margin: 0, padding: 0, minWidth: 0 }}
          >
            {sourceGroups.map((group, index) => {
              const kind = classifyChoiceTag(group);
              const choiceTitle =
                group.choice_label && group.choice_label.trim()
                  ? group.choice_label
                  : group.choice_id ?? "—";
              const campaignTag = group.campaign_id
                ? group.campaign_revision !== null
                  ? `${group.campaign_id} (${copy.revPrefix} ${group.campaign_revision})`
                  : group.campaign_id
                : copy.noCampaignTag;
              const shareText =
                !group.suppressed && !topSuppressed && answeredCount > 0
                  ? formatRatioPercent(group.completed_count, answeredCount)
                  : null;
              const barWidthPct =
                !group.suppressed && maxVisibleGroupCount > 0
                  ? clampPercent((group.completed_count / maxVisibleGroupCount) * 100)
                  : 0;
              const tone: StatusTone =
                group.suppressed
                  ? "warn"
                  : kind === "UNKNOWN"
                    ? "neutral"
                    : kind === "OTHER"
                      ? "warn"
                      : "info";

              const rowKey = `${group.form_id}:v${group.form_version}:${group.choice_id ?? "none"}:${group.campaign_id ?? "none"}:${group.campaign_revision ?? 0}:${index}`;
              const ariaLabel = group.suppressed
                ? `${choiceTitle} (${group.form_id} v${group.form_version}): ${copy.barAriaSuppressed}`
                : `${choiceTitle} (${group.form_id} v${group.form_version}): ${group.completed_count}${shareText ? ` (${shareText})` : ""}`;

              return (
                <li
                  key={rowKey}
                  className="card-subtle stack-xs"
                  data-testid="analytics-chart-group-bar"
                  style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
                >
                  <div className="row-between" style={{ minWidth: 0 }}>
                    <div className="row-wrap" style={{ minWidth: 0 }}>
                      <span className="text-sm" style={{ fontWeight: 600 }}>
                        {choiceTitle}
                      </span>
                      <StatusBadge
                        tone="neutral"
                        icon="v"
                        label={`${group.form_id} · v${group.form_version}`}
                      />
                      {kind === "UNKNOWN" && (
                        <StatusBadge tone="neutral" icon="?" label={copy.unknownKindTag} />
                      )}
                      {kind === "OTHER" && (
                        <StatusBadge tone="warn" icon="+" label={copy.otherKindTag} />
                      )}
                    </div>

                    {group.suppressed ? (
                      <StatusBadge
                        tone="warn"
                        icon="🔒"
                        label={copy.suppressedGroupShort}
                      />
                    ) : (
                      <StatusBadge
                        tone={tone}
                        label={
                          shareText
                            ? `${group.completed_count} (${shareText} ${copy.shareOfAnsweredPrefix})`
                            : String(group.completed_count)
                        }
                      />
                    )}
                  </div>

                  <p className="text-xs text-muted" style={{ margin: 0 }}>
                    {campaignTag}
                  </p>

                  <div
                    role="img"
                    aria-label={ariaLabel}
                    style={{ width: "100%", minWidth: 0 }}
                  >
                    <svg
                      width="100%"
                      height="10"
                      viewBox="0 0 100 10"
                      preserveAspectRatio="none"
                      aria-hidden="true"
                      style={{ display: "block", borderRadius: "999px", overflow: "hidden" }}
                    >
                      <rect
                        x="0"
                        y="0"
                        width="100"
                        height="10"
                        rx="5"
                        fill="var(--border-hairline, #E2E8F0)"
                      />
                      {group.suppressed ? (
                        <rect
                          x="0"
                          y="0"
                          width="100"
                          height="10"
                          rx="5"
                          fill="var(--tone-warn-border, #F59E0B)"
                          opacity="0.35"
                        />
                      ) : (
                        <rect
                          x="0"
                          y="0"
                          width={barWidthPct}
                          height="10"
                          rx="5"
                          fill={barFillForTone(tone)}
                          style={barTransitionStyle}
                        />
                      )}
                    </svg>
                  </div>
                </li>
              );
            })}
          </ul>
        )}
      </section>
    </div>
  );
}

export default AnalyticsCharts;
