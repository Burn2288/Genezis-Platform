import { CommunityAnalytics } from "./CommunityAnalytics";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  buildAnalyticsWindow,
  formatAnalyticsTimestamp,
  formatRatioPercent,
  loadAnalyticsSnapshot,
  normalizeAnalyticsError,
  readAnalytics,
  type AnalyticsPeriodPreset,
  type AnalyticsProjectionPayload,
  type AnalyticsReadResult,
  type AnalyticsSourceGroup,
  type AnalyticsWindow,
} from "../api/analytics";
import type { ApiError } from "../api/types";
import { AnalyticsCharts } from "../components/AnalyticsCharts";
import { useLiveAnnouncer } from "../components/LiveAnnouncer";
import {
  EmptyState,
  ErrorState,
  LoadingState,
  OfflineLimitedBanner,
  ReadyStateBadge,
  UnknownOutcomeBanner,
} from "../components/StateViews";
import { StatusBadge } from "../components/StatusBadge";
import { useI18n, type Locale } from "../i18n";
import { useHome } from "../state/homeContext";
import { usePreferences } from "../state/preferencesContext";
import { useSession } from "../state/sessionContext";

export interface AnalyticsViewProps {
  readonly onBack?: () => void;
}

type AnalyticsLoadPhase =
  | "LOADING"
  | "READY"
  | "FORBIDDEN"
  | "OFFLINE_LIMITED"
  | "UNKNOWN"
  | "ERROR";

const COMMUNITY_OPTIONS: readonly string[] = [
  "",
  "comm-analytics",
  "comm-small",
  "comm-empty",
  "comm-alpha",
  "comm-gamma",
];

const PERIOD_OPTIONS: readonly AnalyticsPeriodPreset[] = [
  "cohort_24h",
  "last_7d",
  "last_30d",
  "empty_past",
];

interface AnalyticsCopy {
  readonly title: string;
  readonly subtitle: string;
  readonly backBtn: string;
  readonly refreshBtn: string;
  readonly tenantLabel: string;
  readonly communityLabel: string;
  readonly allCommunitiesOption: string;
  readonly periodLabel: string;
  readonly periodLabels: Record<AnalyticsPeriodPreset, string>;
  readonly forbiddenTitle: string;
  readonly forbiddenBody: string;
  readonly forbiddenHint: string;
  readonly correlationIdLabel: string;
  readonly conflictTitle: string;
  readonly conflictBody: string;
  readonly conflictReloadBtn: string;
  readonly watermarkTitle: string;
  readonly coverageStartLabel: string;
  readonly asOfLabel: string;
  readonly snapshotWatermarkLabel: string;
  readonly readAtLabel: string;
  readonly coverageCompleteLabel: string;
  readonly coverageCompleteYes: string;
  readonly coverageCompletePartial: string;
  readonly timezonePrefix: string;
  readonly timezoneUtcNote: string;
  readonly recalcReasonLabel: string;
  readonly watermarkEpochLabel: string;
  readonly deletedExcludedLabel: string;
  readonly emptyStateTitle: string;
  readonly emptyStateBody: string;
  readonly suppressedBannerTitle: string;
  readonly suppressedBannerBody: string;
  readonly suppressedPolicyPrefix: string;
  readonly suppressedGroupsCountPrefix: string;
  readonly noData: string;
  readonly suppressedMask: string;
  readonly kpiSectionTitle: string;
  readonly kpiCompletionTitle: string;
  readonly kpiEligibleTitle: string;
  readonly kpiAnsweredTitle: string;
  readonly kpiUnknownTitle: string;
  readonly populationPrefix: string;
  readonly denominatorPrefix: string;
  readonly coverageSectionTitle: string;
  readonly coverageObservedTitle: string;
  readonly coverageCampaignTitle: string;
  readonly coverageDiscrepancyTitle: string;
  readonly coverageReentryTitle: string;
  readonly excludedNonComparablePrefix: string;
  readonly groupsSectionTitle: string;
  readonly groupsSectionSubtitle: string;
  readonly groupsEmptyNotice: string;
  readonly formVersionPrefix: string;
  readonly campaignPrefix: string;
  readonly noCampaignLabel: string;
  readonly revPrefix: string;
  readonly meaningSourcePrefix: string;
  readonly completedCountLabel: string;
  readonly unknownCountLabel: string;
  readonly shareOfAnsweredLabel: string;
  readonly unknownBadge: string;
  readonly otherBadge: string;
  readonly loadMoreBtn: string;
  readonly loadingMoreBtn: string;
  readonly announcedReady: string;
  readonly announcedForbidden: string;
  readonly announcedConflict: string;
}

const COPY: Record<Locale, AnalyticsCopy> = {
  ru: {
    title: "Источники трафика и аналитика",
    subtitle:
      "Серверные агрегированные когорты и метрики атрибуции (CR-05.analytics.read.v1 + ANALYTICS projection) без персональных данных.",
    backBtn: "Назад",
    refreshBtn: "Обновить снимок",
    tenantLabel: "Проект (tenant)",
    communityLabel: "Сообщество",
    allCommunitiesOption: "Все сообщества проекта",
    periodLabel: "Период когорты",
    periodLabels: {
      cohort_24h: "Последние 24 часа",
      last_7d: "Последние 7 дней",
      last_30d: "Последние 30 дней",
      empty_past: "Пустое прошлое окно (2020-01-01)",
    },
    forbiddenTitle: "Доступ к аналитике запрещён сервером (403)",
    forbiddenBody:
      "Для просмотра агрегированной аналитики требуется явное серверное полномочие source.aggregate.read для выбранного проекта или сообщества.",
    forbiddenHint:
      "Метки ролей не выдают доступ автоматически. Данные скрыты полностью без частичной утечки.",
    correlationIdLabel: "Correlation ID",
    conflictTitle: "Снимок аналитики устарел (409 VERSION_CONFLICT)",
    conflictBody:
      "Во время постраничной загрузки изменился watermark аналитики или фильтры запроса. Перезагрузите актуальный снимок с первой страницы.",
    conflictReloadBtn: "Перезагрузить снимок",
    watermarkTitle: "Метаданные и актуальность снимка",
    coverageStartLabel: "Начало окна (coverage_start)",
    asOfLabel: "Срез данных (as_of)",
    snapshotWatermarkLabel: "Watermark снимка",
    readAtLabel: "Время чтения (read_at)",
    coverageCompleteLabel: "Полнота покрытия",
    coverageCompleteYes: "Полное покрытие",
    coverageCompletePartial: "Частичное покрытие",
    timezonePrefix: "Часовой пояс отображения",
    timezoneUtcNote: "Расчётные окна [from, to) и as_of выполняются строго в UTC.",
    recalcReasonLabel: "Причина пересчёта",
    watermarkEpochLabel: "Эпоха watermark",
    deletedExcludedLabel: "Исключено по удалению (privacy)",
    emptyStateTitle: "Нет данных",
    emptyStateBody:
      "Нет данных для выбранного сообщества и окна времени: знаменатель когорты пуст.",
    suppressedBannerTitle: "Применена политика приватности малых групп",
    suppressedBannerBody:
      "Часть агрегатов или групп источников скрыта политикой минимального размера группы и комплементарного подавления. Скрытые значения замаскированы и не отображаются числом.",
    suppressedPolicyPrefix: "Порог min_group_size",
    suppressedGroupsCountPrefix: "Скрыто групп",
    noData: "Нет данных",
    suppressedMask: "Скрыто политикой приватности",
    kpiSectionTitle: "Ключевые показатели когорты",
    kpiCompletionTitle: "Завершение анкеты",
    kpiEligibleTitle: "Подходящих в когорте (eligible)",
    kpiAnsweredTitle: "Завершивших анкету (answered)",
    kpiUnknownTitle: "Ответ UNKNOWN",
    populationPrefix: "Популяция",
    denominatorPrefix: "Знаменатель",
    coverageSectionTitle: "Покрытие атрибуции и качество данных",
    coverageObservedTitle: "Покрытие наблюдаемым маршрутом",
    coverageCampaignTitle: "Покрытие кампаниями",
    coverageDiscrepancyTitle: "Расхождение (наблюдение vs ответ)",
    coverageReentryTitle: "Подтверждённые повторные входы",
    excludedNonComparablePrefix: "Исключено несопоставимых пар",
    groupsSectionTitle: "Группы источников трафика",
    groupsSectionSubtitle:
      "Группировка сохраняет границы (form_id, form_version, choice_id, campaign_id, campaign_revision): версии v1 и v2 никогда не объединяются, UNKNOWN и OTHER разделены.",
    groupsEmptyNotice: "Нет данных: в выбранном окне отсутствуют группы источников.",
    formVersionPrefix: "Форма",
    campaignPrefix: "Кампания",
    noCampaignLabel: "без кампании",
    revPrefix: "рев.",
    meaningSourcePrefix: "Источник семантики",
    completedCountLabel: "Ответов",
    unknownCountLabel: "UNKNOWN",
    shareOfAnsweredLabel: "Доля от ответивших",
    unknownBadge: "UNKNOWN",
    otherBadge: "OTHER",
    loadMoreBtn: "Загрузить следующую страницу",
    loadingMoreBtn: "Загрузка страницы…",
    announcedReady: "Аналитика источников трафика загружена.",
    announcedForbidden: "Доступ к аналитике запрещён сервером.",
    announcedConflict: "Снимок аналитики изменился; требуется перезагрузка.",
  },
  en: {
    title: "Traffic Sources & Analytics",
    subtitle:
      "Server-computed cohort aggregates and attribution coverage (CR-05.analytics.read.v1 + ANALYTICS projection) with zero PII.",
    backBtn: "Back",
    refreshBtn: "Refresh snapshot",
    tenantLabel: "Project (tenant)",
    communityLabel: "Community",
    allCommunitiesOption: "All tenant communities",
    periodLabel: "Cohort period",
    periodLabels: {
      cohort_24h: "Last 24 hours",
      last_7d: "Last 7 days",
      last_30d: "Last 30 days",
      empty_past: "Empty past window (2020-01-01)",
    },
    forbiddenTitle: "Analytics access denied by server (403)",
    forbiddenBody:
      "Viewing aggregate analytics requires an explicit live source.aggregate.read capability grant for the selected project or community.",
    forbiddenHint:
      "Role labels never grant analytics access implicitly. All metrics remain withheld with zero partial leakage.",
    correlationIdLabel: "Correlation ID",
    conflictTitle: "Analytics snapshot changed (409 VERSION_CONFLICT)",
    conflictBody:
      "The analytics watermark or query filter changed while paginating. Reload a fresh live snapshot from page 1.",
    conflictReloadBtn: "Reload snapshot",
    watermarkTitle: "Snapshot Watermarks & Freshness",
    coverageStartLabel: "Window start (coverage_start)",
    asOfLabel: "Snapshot as_of",
    snapshotWatermarkLabel: "Snapshot watermark",
    readAtLabel: "Read timestamp (read_at)",
    coverageCompleteLabel: "Coverage status",
    coverageCompleteYes: "Coverage complete",
    coverageCompletePartial: "Partial coverage",
    timezonePrefix: "Display timezone",
    timezoneUtcNote: "Calculation windows [from, to) and as_of execute strictly in UTC.",
    recalcReasonLabel: "Last recalculation reason",
    watermarkEpochLabel: "Watermark epoch",
    deletedExcludedLabel: "Excluded by privacy deletion",
    emptyStateTitle: "No data",
    emptyStateBody:
      "No data for the selected community and window: the cohort denominator is empty.",
    suppressedBannerTitle: "Small-group privacy suppression active",
    suppressedBannerBody:
      "One or more aggregate slices or source groups are masked by minimum group size and complement suppression. Masked values are withheld rather than displayed numerically.",
    suppressedPolicyPrefix: "min_group_size threshold",
    suppressedGroupsCountPrefix: "Suppressed groups",
    noData: "No data",
    suppressedMask: "Hidden by privacy policy",
    kpiSectionTitle: "Cohort Key Metrics",
    kpiCompletionTitle: "Completion Rate",
    kpiEligibleTitle: "Eligible Cohort",
    kpiAnsweredTitle: "Answered Submissions",
    kpiUnknownTitle: "UNKNOWN Answers",
    populationPrefix: "Population",
    denominatorPrefix: "Denominator",
    coverageSectionTitle: "Attribution Coverage & Data Quality",
    coverageObservedTitle: "Observed Route Coverage",
    coverageCampaignTitle: "Campaign Coverage",
    coverageDiscrepancyTitle: "Discrepancy Rate (Observed vs Self-Report)",
    coverageReentryTitle: "Confirmed Reentry Rate",
    excludedNonComparablePrefix: "Excluded non-comparable pairs",
    groupsSectionTitle: "Traffic Source Groups",
    groupsSectionSubtitle:
      "Grouping preserves (form_id, form_version, choice_id, campaign_id, campaign_revision): v1 and v2 are never collapsed, and UNKNOWN / OTHER stay distinct.",
    groupsEmptyNotice: "No data: no source groups exist in this window.",
    formVersionPrefix: "Form",
    campaignPrefix: "Campaign",
    noCampaignLabel: "no campaign",
    revPrefix: "rev",
    meaningSourcePrefix: "Meaning source",
    completedCountLabel: "Completed",
    unknownCountLabel: "UNKNOWN",
    shareOfAnsweredLabel: "Share of answered",
    unknownBadge: "UNKNOWN",
    otherBadge: "OTHER",
    loadMoreBtn: "Load next page",
    loadingMoreBtn: "Loading next page…",
    announcedReady: "Traffic sources analytics loaded.",
    announcedForbidden: "Analytics access denied by server.",
    announcedConflict: "Analytics snapshot changed; reload required.",
  },
};

function isForbiddenError(err: ApiError): boolean {
  const code = err.code.trim().toUpperCase();
  return err.httpStatus === 403 || code === "FORBIDDEN" || code.endsWith("_FORBIDDEN");
}

function isVersionConflictError(err: ApiError): boolean {
  const code = err.code.trim().toUpperCase();
  return err.httpStatus === 409 || code === "VERSION_CONFLICT";
}

function isUnauthenticatedError(err: ApiError): boolean {
  const code = err.code.trim().toUpperCase();
  return err.httpStatus === 401 || code === "UNAUTHENTICATED" || code === "SESSION_EXPIRED";
}

function classifyGroupChoiceKind(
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

/**
 * DEV-28 Wave 3 (S8): «Источники трафика и аналитика» (`FC-ATTR-METRIC`).
 *
 * Strictly backed by live Core `CR-05.analytics.read.v1` + `CR-04.onboarding.projection.v1`
 * (`view: "ANALYTICS"`). Preserves form version boundaries, small-group + complement
 * privacy suppression, zero-denominator honesty ("Нет данных" / "No data"), and cursor
 * snapshot conflict recovery (`409 VERSION_CONFLICT`).
 */
export function AnalyticsView(props: AnalyticsViewProps) {
  const home = useHome();
  const session = useSession();
  const en = useI18n().locale === "en";
  if (!session.operatorUI) return <LegacyAnalytics {...props} />;
  const project = home.activeProject;
  if (!session.authenticated || !session.subjectId || home.homeContext?.subject_id !== session.subjectId ||
      home.isOffline || home.lastError || home.viewState !== "READY" || project?.state !== "ACTIVE" ||
      !project.project_id || project.project_id !== home.activeProjectId ||
      !project.community_id || project.community_id !== home.activeCommunityId ||
      project.community_id !== home.homeRead?.community_id ||
      !(home.hasPermittedAction("source.aggregate.read") || home.hasPermittedAction("CR-05.analytics.read.v1"))) {
    return <p role="status">{en ? "Analytics unavailable for this community." : "Аналитика сообщества недоступна."}</p>;
  }
  return <CommunityAnalytics key={JSON.stringify([session.sessionKey, project.project_id, project.community_id, en])}
    tenantId={project.project_id} communityId={project.community_id} name={home.homeRead.name}
    en={en} onBack={props.onBack} />;
}

function LegacyAnalytics({ onBack }: AnalyticsViewProps) {
  const home = useHome();
  const session = useSession();
  const preferences = usePreferences();
  const i18n = useI18n();
  const { announce } = useLiveAnnouncer();

  const activeLocale: Locale = i18n.locale;
  const copy = useMemo(() => COPY[activeLocale], [activeLocale]);
  const tenantId =
    home.activeProjectId ??
    home.activeProject?.project_id ??
    session.defaultTenantId ??
    "proj-alpha";

  const [communityId, setCommunityId] = useState<string>("");
  const [period, setPeriod] = useState<AnalyticsPeriodPreset>("cohort_24h");
  const [phase, setPhase] = useState<AnalyticsLoadPhase>(() =>
    home.isOffline ? "OFFLINE_LIMITED" : "LOADING",
  );
  const [readResult, setReadResult] = useState<AnalyticsReadResult | null>(null);
  const [projection, setProjection] = useState<AnalyticsProjectionPayload | null>(null);
  const [sourceGroups, setSourceGroups] = useState<readonly AnalyticsSourceGroup[]>([]);
  const [nextCursor, setNextCursor] = useState<string | null>(null);
  const [pinnedWindow, setPinnedWindow] = useState<AnalyticsWindow | null>(null);
  const [loadingMore, setLoadingMore] = useState<boolean>(false);
  const [conflictError, setConflictError] = useState<ApiError | null>(null);
  const [lastError, setLastError] = useState<ApiError | null>(null);
  const [lastCorrelationId, setLastCorrelationId] = useState<string | null>(null);

  const loadSeqRef = useRef<number>(0);
  const serverReadAtMsRef = useRef<number | null>(null);

  // Keep volatile context callbacks/copy in refs so parent renders never cause spurious reloads.
  const announceRef = useRef(announce);
  announceRef.current = announce;
  const copyRef = useRef(copy);
  copyRef.current = copy;
  const loadingTextRef = useRef(i18n.t.a11y.loadingData);
  loadingTextRef.current = i18n.t.a11y.loadingData;
  const translateErrRef = useRef(i18n.translateErrorCode);
  translateErrRef.current = i18n.translateErrorCode;
  const handleUnauthRef = useRef(session.handleUnauthenticated);
  handleUnauthRef.current = session.handleUnauthenticated;

  const clearAnalyticsData = useCallback(() => {
    setReadResult(null);
    setProjection(null);
    setSourceGroups([]);
    setNextCursor(null);
    setPinnedWindow(null);
    setLoadingMore(false);
    setConflictError(null);
  }, []);

  const loadFreshSnapshot = useCallback(async () => {
    const seq = loadSeqRef.current + 1;
    loadSeqRef.current = seq;

    clearAnalyticsData();
    setLastError(null);
    setLastCorrelationId(null);

    if (
      home.isOffline ||
      (typeof navigator !== "undefined" && navigator.onLine === false)
    ) {
      setPhase("OFFLINE_LIMITED");
      return;
    }

    setPhase("LOADING");
    announceRef.current(loadingTextRef.current, "polite");

    const refNowMs = Math.max(Date.now(), serverReadAtMsRef.current ?? 0);
    const win = buildAnalyticsWindow(period, refNowMs);

    try {
      const bundle = await loadAnalyticsSnapshot({
        tenantId,
        communityId: communityId || undefined,
        from: win.from,
        to: win.to,
        as_of: win.as_of,
      });
      if (loadSeqRef.current !== seq) {
        return;
      }

      const parsedReadAt = Date.parse(bundle.read.read_at ?? bundle.projection.read_at);
      if (Number.isFinite(parsedReadAt)) {
        serverReadAtMsRef.current = parsedReadAt;
      }

      const groups =
        bundle.read.source_groups ?? bundle.projection.source_groups ?? [];
      const cursor =
        bundle.read.next_cursor !== undefined
          ? bundle.read.next_cursor
          : bundle.projection.next_cursor;

      setReadResult(bundle.read);
      setProjection(bundle.projection);
      setSourceGroups(groups);
      setNextCursor(cursor ?? null);
      setPinnedWindow({
        from: win.from,
        to: win.to,
        as_of: bundle.read.as_of ?? bundle.projection.as_of ?? win.as_of,
      });
      setLastCorrelationId(bundle.readCorrelationId || bundle.projectionCorrelationId || null);
      setPhase("READY");
      announceRef.current(copyRef.current.announcedReady, "polite");
    } catch (rawErr: unknown) {
      if (loadSeqRef.current !== seq) {
        return;
      }
      const apiErr = normalizeAnalyticsError(rawErr);
      clearAnalyticsData();
      setLastError(apiErr);
      setLastCorrelationId(apiErr.correlation_id ?? null);

      if (isUnauthenticatedError(apiErr)) {
        setPhase("ERROR");
        handleUnauthRef.current();
        return;
      }
      if (isForbiddenError(apiErr)) {
        setPhase("FORBIDDEN");
        announceRef.current(copyRef.current.announcedForbidden, "assertive");
        return;
      }
      if (apiErr.offline || apiErr.code === "NETWORK_OFFLINE") {
        setPhase("OFFLINE_LIMITED");
        return;
      }
      if (apiErr.unknown || apiErr.code === "UNKNOWN") {
        setPhase("UNKNOWN");
        return;
      }
      setPhase("ERROR");
      announceRef.current(translateErrRef.current(apiErr.code), "assertive");
    }
  }, [clearAnalyticsData, communityId, home.isOffline, period, tenantId]);

  useEffect(() => {
    void loadFreshSnapshot();
  }, [loadFreshSnapshot, activeLocale, session.authenticated]);

  const handleLoadMoreGroups = useCallback(async () => {
    if (!nextCursor || !pinnedWindow || loadingMore) {
      return;
    }
    const seq = loadSeqRef.current;
    setLoadingMore(true);
    setConflictError(null);

    try {
      const nextEnv = await readAnalytics({
        tenantId,
        communityId: communityId || undefined,
        from: pinnedWindow.from,
        to: pinnedWindow.to,
        as_of: pinnedWindow.as_of,
        page: { cursor: nextCursor },
      });
      if (loadSeqRef.current !== seq) {
        return;
      }

      const moreGroups = nextEnv.result.source_groups ?? [];
      setSourceGroups((prev) => [...prev, ...moreGroups]);
      setNextCursor(nextEnv.result.next_cursor ?? null);
      setLastCorrelationId(nextEnv.correlation_id || lastCorrelationId);
    } catch (rawErr: unknown) {
      if (loadSeqRef.current !== seq) {
        return;
      }
      const apiErr = normalizeAnalyticsError(rawErr);
      if (isUnauthenticatedError(apiErr)) {
        handleUnauthRef.current();
        return;
      }
      if (isForbiddenError(apiErr)) {
        clearAnalyticsData();
        setLastError(apiErr);
        setLastCorrelationId(apiErr.correlation_id ?? null);
        setPhase("FORBIDDEN");
        announceRef.current(copyRef.current.announcedForbidden, "assertive");
        return;
      }
      if (isVersionConflictError(apiErr)) {
        setConflictError(apiErr);
        setNextCursor(null);
        announceRef.current(copyRef.current.announcedConflict, "assertive");
        return;
      }
      setLastError(apiErr);
      setLastCorrelationId(apiErr.correlation_id ?? null);
      if (apiErr.offline || apiErr.code === "NETWORK_OFFLINE") {
        setPhase("OFFLINE_LIMITED");
      } else {
        setPhase("ERROR");
      }
    } finally {
      if (loadSeqRef.current === seq) {
        setLoadingMore(false);
      }
    }
  }, [
    clearAnalyticsData,
    communityId,
    lastCorrelationId,
    loadingMore,
    nextCursor,
    pinnedWindow,
    tenantId,
  ]);

  const renderRateCardValue = (
    numerator: number,
    denominator: number,
    suppressed: boolean,
  ) => {
    if (suppressed) {
      return (
        <StatusBadge tone="warn" icon="🔒" label={copy.suppressedMask} />
      );
    }
    const pct = formatRatioPercent(numerator, denominator);
    if (pct === null) {
      return <StatusBadge tone="neutral" icon="—" label={copy.noData} />;
    }
    return (
      <div className="stack-xs" style={{ minWidth: 0 }}>
        <p style={{ margin: 0, fontSize: "1.35rem", fontWeight: 700, lineHeight: 1.2 }}>
          {pct}
        </p>
        <p className="text-xs text-muted" style={{ margin: 0 }}>
          {numerator} / {denominator}
        </p>
      </div>
    );
  };

  const renderCountKpiValue = (
    count: number,
    suppressed: boolean,
    zeroDenominator: boolean,
  ) => {
    if (suppressed) {
      return <StatusBadge tone="warn" icon="🔒" label={copy.suppressedMask} />;
    }
    if (zeroDenominator) {
      return <StatusBadge tone="neutral" icon="—" label={copy.noData} />;
    }
    return (
      <p style={{ margin: 0, fontSize: "1.35rem", fontWeight: 700, lineHeight: 1.2 }}>
        {count}
      </p>
    );
  };

  const displayTimezone = projection?.display_timezone || "UTC";
  const topSuppressed = Boolean(readResult?.suppressed || projection?.suppressed);
  const eligibleCount = readResult?.eligible_count ?? projection?.eligible_count ?? 0;
  const answeredCount = readResult?.answered_count ?? projection?.answered_count ?? 0;
  const unknownCount = readResult?.unknown_count ?? projection?.unknown_count ?? 0;
  const zeroDenominator =
    !topSuppressed &&
    (projection?.zero_denominator === true || (eligibleCount === 0 && answeredCount === 0));

  const anySuppressed =
    topSuppressed ||
    (projection?.suppressed_groups_count ?? 0) > 0 ||
    Boolean(projection?.observed_coverage.suppressed) ||
    Boolean(projection?.campaign_coverage.suppressed) ||
    Boolean(projection?.discrepancy_rate.suppressed) ||
    Boolean(projection?.confirmed_reentry_rate.suppressed) ||
    sourceGroups.some((g) => g.suppressed);

  return (
    <section
      className="stack-md"
      data-testid="analytics-view"
      aria-labelledby="analytics-view-heading"
      style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
    >
      {/* Header & Controls */}
      <header className="card stack-sm" aria-labelledby="analytics-view-heading">
        <div className="row-between">
          <div className="stack-xs" style={{ minWidth: 0 }}>
            <h1
              id="analytics-view-heading"
              data-route-heading="true"
              tabIndex={-1}
              style={{ margin: 0, fontSize: "1.25rem", lineHeight: 1.3 }}
            >
              {copy.title}
            </h1>
            <p className="text-muted text-sm" style={{ margin: 0 }}>
              {copy.subtitle}
            </p>
          </div>
          <div className="row-wrap">
            {phase === "READY" && <ReadyStateBadge />}
            {phase === "FORBIDDEN" && (
              <StatusBadge tone="danger" label="403 FORBIDDEN" />
            )}
          </div>
        </div>

        <dl className="status-dl">
          <div className="status-dl-row">
            <dt>{copy.tenantLabel}</dt>
            <dd>
              <code className="mono-id" data-testid="analytics-tenant-id">
                {tenantId}
              </code>
            </dd>
          </div>
        </dl>

        <div className="action-grid">
          <div className="context-selector-wrap">
            <label htmlFor="analytics-community-select" className="field-label">
              {copy.communityLabel}
            </label>
            <select
              id="analytics-community-select"
              className="field-select touch-target"
              data-testid="analytics-community-select"
              value={communityId}
              disabled={phase === "LOADING"}
              onChange={(ev) => setCommunityId(ev.target.value)}
              style={{ minHeight: "44px" }}
            >
              {COMMUNITY_OPTIONS.map((opt) => (
                <option key={opt || "__all__"} value={opt}>
                  {opt === "" ? copy.allCommunitiesOption : opt}
                </option>
              ))}
            </select>
          </div>

          <div className="context-selector-wrap">
            <label htmlFor="analytics-period-select" className="field-label">
              {copy.periodLabel}
            </label>
            <select
              id="analytics-period-select"
              className="field-select touch-target"
              data-testid="analytics-period-select"
              value={period}
              disabled={phase === "LOADING"}
              onChange={(ev) => setPeriod(ev.target.value as AnalyticsPeriodPreset)}
              style={{ minHeight: "44px" }}
            >
              {PERIOD_OPTIONS.map((preset) => (
                <option key={preset} value={preset}>
                  {copy.periodLabels[preset]}
                </option>
              ))}
            </select>
          </div>
        </div>

        <div className="row-wrap">
          <button
            type="button"
            className="btn btn-secondary touch-target"
            data-testid="analytics-refresh-btn"
            disabled={phase === "LOADING"}
            onClick={() => void loadFreshSnapshot()}
            style={{ minHeight: "44px", minWidth: "44px" }}
          >
            {copy.refreshBtn}
          </button>
          {onBack && (
            <button
              type="button"
              className="btn btn-ghost touch-target"
              data-testid="analytics-back-btn"
              onClick={onBack}
              style={{ minHeight: "44px", minWidth: "44px" }}
            >
              {copy.backBtn}
            </button>
          )}
        </div>
      </header>

      {/* Non-ready View States */}
      {phase === "LOADING" && (
        <LoadingState detail={i18n.t.a11y.loadingData} testId="analytics-loading" />
      )}

      {phase === "OFFLINE_LIMITED" && (
        <div data-testid="analytics-offline-banner" style={{ minWidth: 0 }}>
          <OfflineLimitedBanner
            scopeLabel={communityId ? `${tenantId} / ${communityId}` : tenantId}
            onRetry={() => void loadFreshSnapshot()}
          />
        </div>
      )}

      {phase === "FORBIDDEN" && (
        <section
          className="card state-panel state-panel--danger stack-sm"
          data-testid="analytics-forbidden-state"
          role="alert"
          aria-live="assertive"
          style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
        >
          <div className="row-between">
            <h2 style={{ margin: 0, fontSize: "1.05rem" }}>{copy.forbiddenTitle}</h2>
            <StatusBadge tone="danger" label={lastError?.code ?? "FORBIDDEN"} />
          </div>
          <p style={{ margin: 0, fontWeight: 500 }}>{copy.forbiddenBody}</p>
          <p className="text-muted text-sm" style={{ margin: 0 }}>
            {copy.forbiddenHint}
          </p>
          {lastCorrelationId && (
            <p className="text-xs text-muted" style={{ margin: 0 }}>
              {copy.correlationIdLabel}:{" "}
              <code className="mono-id">{lastCorrelationId}</code>
            </p>
          )}
        </section>
      )}

      {phase === "UNKNOWN" && (
        <div data-testid="analytics-error-state" style={{ minWidth: 0 }}>
          <UnknownOutcomeBanner
            operationLabel={copy.title}
            correlationId={lastCorrelationId}
            onCheckState={() => void loadFreshSnapshot()}
          />
        </div>
      )}

      {phase === "ERROR" && lastError && (
        <div data-testid="analytics-error-state" style={{ minWidth: 0 }}>
          <ErrorState
            code={lastError.code}
            correlationId={lastCorrelationId}
            retryable={true}
            onRetry={() => void loadFreshSnapshot()}
          />
        </div>
      )}

      {/* Ready View */}
      {phase === "READY" && readResult && projection && (
        <>
          {/* Cursor 409 VERSION_CONFLICT Recovery Banner */}
          {conflictError && (
            <section
              className="card state-panel state-panel--warn stack-sm"
              data-testid="analytics-conflict-banner"
              role="alert"
              aria-live="assertive"
            >
              <div className="row-between">
                <h2 style={{ margin: 0, fontSize: "1.05rem" }}>{copy.conflictTitle}</h2>
                <StatusBadge tone="warn" label="409 VERSION_CONFLICT" />
              </div>
              <p className="text-sm" style={{ margin: 0 }}>
                {copy.conflictBody}
              </p>
              {conflictError.correlation_id && (
                <p className="text-xs text-muted" style={{ margin: 0 }}>
                  {copy.correlationIdLabel}:{" "}
                  <code className="mono-id">{conflictError.correlation_id}</code>
                </p>
              )}
              <div>
                <button
                  type="button"
                  className="btn btn-secondary touch-target"
                  data-testid="analytics-conflict-reload-btn"
                  onClick={() => void loadFreshSnapshot()}
                  style={{ minHeight: "44px", minWidth: "44px" }}
                >
                  {copy.conflictReloadBtn}
                </button>
              </div>
            </section>
          )}

          {/* Watermark, Timezone & Recalculation Metadata Bar */}
          <section
            className="card stack-sm"
            data-testid="analytics-watermark-bar"
            aria-labelledby="analytics-watermark-heading"
            style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
          >
            <div className="row-between">
              <h2 id="analytics-watermark-heading" style={{ margin: 0, fontSize: "1.05rem" }}>
                {copy.watermarkTitle}
              </h2>
              <StatusBadge
                tone={readResult.coverage_complete !== false ? "ok" : "warn"}
                label={
                  readResult.coverage_complete !== false
                    ? copy.coverageCompleteYes
                    : copy.coverageCompletePartial
                }
              />
            </div>

            <dl className="status-dl">
              <div className="status-dl-row">
                <dt>{copy.coverageStartLabel}</dt>
                <dd>
                  {formatAnalyticsTimestamp(
                    readResult.coverage_start,
                    displayTimezone,
                    activeLocale,
                  )}
                </dd>
              </div>
              <div className="status-dl-row">
                <dt>{copy.asOfLabel}</dt>
                <dd>
                  {formatAnalyticsTimestamp(
                    readResult.as_of ?? projection.as_of,
                    displayTimezone,
                    activeLocale,
                  )}
                </dd>
              </div>
              <div className="status-dl-row">
                <dt>{copy.snapshotWatermarkLabel}</dt>
                <dd>
                  {formatAnalyticsTimestamp(
                    readResult.snapshot_watermark ?? projection.snapshot_watermark,
                    displayTimezone,
                    activeLocale,
                  )}
                </dd>
              </div>
              <div className="status-dl-row">
                <dt>{copy.readAtLabel}</dt>
                <dd>
                  {formatAnalyticsTimestamp(
                    readResult.read_at ?? projection.read_at,
                    displayTimezone,
                    activeLocale,
                  )}
                </dd>
              </div>
              <div className="status-dl-row">
                <dt>{copy.coverageCompleteLabel}</dt>
                <dd>
                  <code className="mono-id">
                    {String(readResult.coverage_complete ?? projection.coverage_complete)}
                  </code>
                </dd>
              </div>
            </dl>

            <div className="card-subtle stack-xs" style={{ minWidth: 0 }}>
              <p
                className="text-xs text-muted"
                data-testid="analytics-timezone-label"
                style={{ margin: 0 }}
              >
                {copy.timezonePrefix}:{" "}
                <code className="mono-id">{displayTimezone}</code> — {copy.timezoneUtcNote}
              </p>
              <p
                className="text-xs text-muted"
                data-testid="analytics-recalc-reason"
                style={{ margin: 0 }}
              >
                {copy.recalcReasonLabel}:{" "}
                <code className="mono-id">{projection.last_recalc_reason}</code> ·{" "}
                {copy.watermarkEpochLabel}:{" "}
                <code className="mono-id">{projection.analytics_watermark_epoch}</code>
                {projection.deleted_excluded_count > 0
                  ? ` · ${copy.deletedExcludedLabel}: ${projection.deleted_excluded_count}`
                  : ""}
              </p>
            </div>
          </section>

          {/* Small-Group Suppression Notice */}
          {anySuppressed && (
            <section
              className="card state-panel state-panel--warn stack-xs"
              data-testid="analytics-suppressed-banner"
              role="status"
              aria-live="polite"
            >
              <div className="row-between">
                <h2 style={{ margin: 0, fontSize: "1.0rem" }}>
                  {copy.suppressedBannerTitle}
                </h2>
                <StatusBadge tone="warn" icon="🔒" label={copy.suppressedMask} />
              </div>
              <p className="text-sm" style={{ margin: 0 }}>
                {copy.suppressedBannerBody}
              </p>
              <p className="text-xs text-muted" style={{ margin: 0 }}>
                {copy.suppressedPolicyPrefix}:{" "}
                <code className="mono-id">{projection.suppression_policy.min_group_size}</code>
                {projection.suppressed_groups_count > 0
                  ? ` · ${copy.suppressedGroupsCountPrefix}: ${projection.suppressed_groups_count}`
                  : ""}
              </p>
            </section>
          )}

          {/* Zero-Denominator Empty State (Explicit "Нет данных" / "No data", NEVER 0%) */}
          {zeroDenominator && (
            <div data-testid="analytics-empty-state" style={{ minWidth: 0 }}>
              <EmptyState
                title={copy.emptyStateTitle}
                message={copy.emptyStateBody}
                actionLabel={copy.refreshBtn}
                onAction={() => void loadFreshSnapshot()}
              />
            </div>
          )}

          {/* KPI Cards */}
          <section
            className="stack-sm"
            aria-labelledby="analytics-kpi-heading"
            style={{ minWidth: 0 }}
          >
            <h2 id="analytics-kpi-heading" style={{ margin: 0, fontSize: "1.05rem" }}>
              {copy.kpiSectionTitle}
            </h2>
            <div className="action-grid">
              <article
                className="card stack-xs"
                data-testid="analytics-kpi-completion"
              >
                <p className="text-sm text-muted" style={{ margin: 0, fontWeight: 600 }}>
                  {copy.kpiCompletionTitle}
                </p>
                {renderRateCardValue(answeredCount, eligibleCount, topSuppressed)}
                <p className="text-xs text-muted" style={{ margin: 0 }}>
                  {copy.populationPrefix}:{" "}
                  <code className="mono-id">{readResult.population}</code>
                </p>
              </article>

              <article
                className="card stack-xs"
                data-testid="analytics-kpi-eligible"
              >
                <p className="text-sm text-muted" style={{ margin: 0, fontWeight: 600 }}>
                  {copy.kpiEligibleTitle}
                </p>
                {renderCountKpiValue(eligibleCount, topSuppressed, zeroDenominator)}
                <p className="text-xs text-muted" style={{ margin: 0 }}>
                  {copy.denominatorPrefix}:{" "}
                  <code className="mono-id">{readResult.population}</code>
                </p>
              </article>

              <article
                className="card stack-xs"
                data-testid="analytics-kpi-answered"
              >
                <p className="text-sm text-muted" style={{ margin: 0, fontWeight: 600 }}>
                  {copy.kpiAnsweredTitle}
                </p>
                {renderCountKpiValue(answeredCount, topSuppressed, zeroDenominator)}
                <p className="text-xs text-muted" style={{ margin: 0 }}>
                  {copy.populationPrefix}:{" "}
                  <code className="mono-id">{readResult.population}</code>
                </p>
              </article>

              <article
                className="card stack-xs"
                data-testid="analytics-kpi-unknown"
              >
                <p className="text-sm text-muted" style={{ margin: 0, fontWeight: 600 }}>
                  {copy.kpiUnknownTitle}
                </p>
                {renderCountKpiValue(unknownCount, topSuppressed, zeroDenominator)}
                <p className="text-xs text-muted" style={{ margin: 0 }}>
                  {copy.populationPrefix}:{" "}
                  <code className="mono-id">{readResult.population}</code>
                </p>
              </article>
            </div>
          </section>

          {/* Extended Coverage & Data Quality Cards (from ANALYTICS projection) */}
          <section
            className="stack-sm"
            aria-labelledby="analytics-coverage-heading"
            style={{ minWidth: 0 }}
          >
            <h2 id="analytics-coverage-heading" style={{ margin: 0, fontSize: "1.05rem" }}>
              {copy.coverageSectionTitle}
            </h2>
            <div className="action-grid">
              <article
                className="card stack-xs"
                data-testid="analytics-coverage-observed"
              >
                <p className="text-sm text-muted" style={{ margin: 0, fontWeight: 600 }}>
                  {copy.coverageObservedTitle}
                </p>
                {renderRateCardValue(
                  projection.observed_coverage.numerator,
                  projection.observed_coverage.denominator,
                  topSuppressed || projection.observed_coverage.suppressed,
                )}
              </article>

              <article
                className="card stack-xs"
                data-testid="analytics-coverage-campaign"
              >
                <p className="text-sm text-muted" style={{ margin: 0, fontWeight: 600 }}>
                  {copy.coverageCampaignTitle}
                </p>
                {renderRateCardValue(
                  projection.campaign_coverage.numerator,
                  projection.campaign_coverage.denominator,
                  topSuppressed || projection.campaign_coverage.suppressed,
                )}
              </article>

              <article
                className="card stack-xs"
                data-testid="analytics-coverage-discrepancy"
              >
                <p className="text-sm text-muted" style={{ margin: 0, fontWeight: 600 }}>
                  {copy.coverageDiscrepancyTitle}
                </p>
                {renderRateCardValue(
                  projection.discrepancy_rate.numerator,
                  projection.discrepancy_rate.denominator,
                  topSuppressed || projection.discrepancy_rate.suppressed,
                )}
                {!topSuppressed &&
                  !projection.discrepancy_rate.suppressed &&
                  (projection.discrepancy_rate.denominator > 0 ||
                    projection.discrepancy_rate.excluded_non_comparable_count > 0) && (
                    <p className="text-xs text-muted" style={{ margin: 0 }}>
                      {copy.excludedNonComparablePrefix}:{" "}
                      <code className="mono-id">
                        {projection.discrepancy_rate.excluded_non_comparable_count}
                      </code>
                    </p>
                  )}
              </article>

              <article
                className="card stack-xs"
                data-testid="analytics-coverage-reentry"
              >
                <p className="text-sm text-muted" style={{ margin: 0, fontWeight: 600 }}>
                  {copy.coverageReentryTitle}
                </p>
                {renderRateCardValue(
                  projection.confirmed_reentry_rate.numerator,
                  projection.confirmed_reentry_rate.denominator,
                  topSuppressed || projection.confirmed_reentry_rate.suppressed,
                )}
              </article>
            </div>
          </section>

          {/* Accessible Horizontal SVG/CSS Charts */}
          <AnalyticsCharts
            eligibleCount={eligibleCount}
            answeredCount={answeredCount}
            topSuppressed={topSuppressed}
            observedCoverage={projection.observed_coverage}
            campaignCoverage={projection.campaign_coverage}
            discrepancyRate={projection.discrepancy_rate}
            confirmedReentryRate={projection.confirmed_reentry_rate}
            sourceGroups={sourceGroups}
            reducedMotion={preferences.effectiveReducedMotion}
            locale={activeLocale}
          />

          {/* Source Groups List (preserving form_id + form_version & UNKNOWN/OTHER) */}
          <section
            className="card stack-sm"
            data-testid="analytics-source-groups-list"
            aria-labelledby="analytics-groups-heading"
            style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
          >
            <div className="row-between">
              <div className="stack-xs" style={{ minWidth: 0 }}>
                <h2 id="analytics-groups-heading" style={{ margin: 0, fontSize: "1.05rem" }}>
                  {copy.groupsSectionTitle}
                </h2>
                <p className="text-muted text-sm" style={{ margin: 0 }}>
                  {copy.groupsSectionSubtitle}
                </p>
              </div>
              <StatusBadge
                tone={sourceGroups.length > 0 ? "info" : "neutral"}
                label={String(sourceGroups.length)}
              />
            </div>

            {sourceGroups.length === 0 ? (
              <p className="text-muted text-sm" style={{ margin: 0 }}>
                {copy.groupsEmptyNotice}
              </p>
            ) : (
              <ul
                className="stack-sm"
                style={{ listStyle: "none", margin: 0, padding: 0, minWidth: 0 }}
              >
                {sourceGroups.map((group, idx) => {
                  const kind = classifyGroupChoiceKind(group);
                  const choiceTitle =
                    group.choice_label && group.choice_label.trim()
                      ? group.choice_label
                      : group.choice_id ?? "—";
                  const shareText =
                    !group.suppressed && !topSuppressed && answeredCount > 0
                      ? formatRatioPercent(group.completed_count, answeredCount)
                      : null;
                  const rowKey = `${group.form_id}:v${group.form_version}:${group.choice_id ?? "none"}:${group.campaign_id ?? "none"}:${group.campaign_revision ?? 0}:${idx}`;

                  return (
                    <li
                      key={rowKey}
                      className="card-subtle stack-xs"
                      data-testid="analytics-group-row"
                      style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
                    >
                      <div className="row-between" style={{ minWidth: 0 }}>
                        <div className="row-wrap" style={{ minWidth: 0 }}>
                          <span style={{ fontWeight: 700 }} className="text-sm">
                            {choiceTitle}
                          </span>
                          <StatusBadge
                            tone="info"
                            icon="v"
                            label={`${group.form_id} · v${group.form_version}`}
                          />
                          {kind === "UNKNOWN" && (
                            <StatusBadge tone="neutral" icon="?" label={copy.unknownBadge} />
                          )}
                          {kind === "OTHER" && (
                            <StatusBadge tone="warn" icon="+" label={copy.otherBadge} />
                          )}
                        </div>

                        {group.suppressed ? (
                          <StatusBadge
                            tone="warn"
                            icon="🔒"
                            label={copy.suppressedMask}
                          />
                        ) : (
                          <StatusBadge
                            tone="ok"
                            label={
                              shareText
                                ? `${group.completed_count} (${shareText})`
                                : String(group.completed_count)
                            }
                          />
                        )}
                      </div>

                      <dl className="status-dl">
                        <div className="status-dl-row">
                          <dt>{copy.formVersionPrefix}</dt>
                          <dd>
                            <code className="mono-id">
                              {group.form_id} (v{group.form_version})
                            </code>
                          </dd>
                        </div>
                        <div className="status-dl-row">
                          <dt>{copy.campaignPrefix}</dt>
                          <dd>
                            {group.campaign_id ? (
                              <code className="mono-id">
                                {group.campaign_revision !== null
                                  ? `${group.campaign_id} (${copy.revPrefix} ${group.campaign_revision})`
                                  : group.campaign_id}
                              </code>
                            ) : (
                              <span className="text-muted">{copy.noCampaignLabel}</span>
                            )}
                          </dd>
                        </div>
                        {!group.suppressed && (
                          <div className="status-dl-row">
                            <dt>{copy.completedCountLabel}</dt>
                            <dd>
                              {group.completed_count}
                              {shareText ? ` · ${copy.shareOfAnsweredLabel}: ${shareText}` : ""}
                              {group.unknown_count > 0
                                ? ` · ${copy.unknownCountLabel}: ${group.unknown_count}`
                                : ""}
                            </dd>
                          </div>
                        )}
                        <div className="status-dl-row">
                          <dt>{copy.meaningSourcePrefix}</dt>
                          <dd>
                            <code className="mono-id">{group.meaning_source}</code>
                          </dd>
                        </div>
                      </dl>
                    </li>
                  );
                })}
              </ul>
            )}

            {nextCursor && (
              <div>
                <button
                  type="button"
                  className="btn btn-secondary touch-target"
                  data-testid="analytics-load-more-btn"
                  disabled={loadingMore}
                  onClick={() => void handleLoadMoreGroups()}
                  style={{ minHeight: "44px", minWidth: "44px" }}
                >
                  {loadingMore ? copy.loadingMoreBtn : copy.loadMoreBtn}
                </button>
              </div>
            )}
          </section>
        </>
      )}
    </section>
  );
}

export default AnalyticsView;
