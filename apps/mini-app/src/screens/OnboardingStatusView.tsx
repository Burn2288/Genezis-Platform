import {
  cloneElement,
  isValidElement,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactElement,
  type ReactNode,
} from "react";
import { isApiError } from "../api/client";
import { readCommunityHome, readOnboardingProjection } from "../api/onboarding";
import type {
  ApiError,
  HomeReadResult,
  OnboardingSelfProjection,
  ScopeSelector,
} from "../api/types";
import {
  AttributionCaptureSummary,
  type AttributionCaptureSummaryProps,
  type TouchHistoryItem,
} from "../components/AttributionCaptureSummary";
import {
  ErrorState,
  LoadingState,
  OfflineLimitedBanner,
  UnknownOutcomeBanner,
} from "../components/StateViews";
import { StatusBadge, type StatusTone } from "../components/StatusBadge";
import { useI18n } from "../i18n";
import { useHome } from "../state/homeContext";
import { SourceCorrectionPanel } from "./SourceCorrectionPanel";

export interface OnboardingStatusViewProps {
  readonly communityId: string;
  readonly tenantId?: string;
  readonly submissionId?: string | null;
  readonly attributionSlot?: ReactNode;
  readonly onStartOrResume?: () => void;
  readonly onBackToHome?: () => void;
  readonly onProjectionLoaded?: (projection: OnboardingSelfProjection | null) => void;
}

interface Dev28SelfProjectionFields {
  readonly touchHistory: readonly TouchHistoryItem[] | null;
  readonly firstTouch: TouchHistoryItem | null;
  readonly lastTouch: TouchHistoryItem | null;
  readonly confirmedEntryGeneration: number | null;
  readonly reusedFromSubmissionId: string | null;
  readonly correctionId: string | null;
  readonly correctionState: string | null;
  readonly deletionState: string | null;
}

function extractDev28Fields(
  projection: OnboardingSelfProjection | null,
): Dev28SelfProjectionFields {
  if (!projection) {
    return {
      touchHistory: null,
      firstTouch: null,
      lastTouch: null,
      confirmedEntryGeneration: null,
      reusedFromSubmissionId: null,
      correctionId: null,
      correctionState: null,
      deletionState: null,
    };
  }
  const raw = projection as unknown as Record<string, unknown>;
  const touchHistory = Array.isArray(raw.touch_history)
    ? (raw.touch_history as readonly TouchHistoryItem[])
    : null;
  const firstTouch =
    raw.first_touch && typeof raw.first_touch === "object"
      ? (raw.first_touch as TouchHistoryItem)
      : null;
  const lastTouch =
    raw.last_touch && typeof raw.last_touch === "object"
      ? (raw.last_touch as TouchHistoryItem)
      : null;
  const confirmedEntryGeneration =
    typeof raw.confirmed_entry_generation === "number"
      ? raw.confirmed_entry_generation
      : null;
  const reusedFromSubmissionId =
    typeof raw.reused_from_submission_id === "string"
      ? raw.reused_from_submission_id
      : null;
  const correctionId =
    typeof raw.correction_id === "string" ? raw.correction_id : null;
  const correctionState =
    typeof raw.correction_state === "string" ? raw.correction_state : null;
  const deletionState =
    typeof raw.deletion_state === "string" ? raw.deletion_state : null;

  return {
    touchHistory,
    firstTouch,
    lastTouch,
    confirmedEntryGeneration,
    reusedFromSubmissionId,
    correctionId,
    correctionState,
    deletionState,
  };
}

interface StatusCopy {
  readonly title: string;
  readonly subtitle: string;
  readonly recheckBtn: string;
  readonly recheckingBtn: string;
  readonly recheckHint: string;
  readonly loadingLabel: string;
  readonly backToHomeBtn: string;
  readonly actionStartBtn: string;
  readonly actionResumeBtn: string;
  readonly actionRestartBtn: string;
  readonly communityLabel: string;
  readonly rowSubmissionTitle: string;
  readonly rowDecisionTitle: string;
  readonly rowGrantTitle: string;
  readonly rowObservationTitle: string;
  readonly rowOperationTitle: string;
  readonly subNotStartedBadge: string;
  readonly subInProgressBadge: string;
  readonly subSubmittedBadge: string;
  readonly subExpiredBadge: string;
  readonly subDeletionPendingBadge: string;
  readonly subDeletedBadge: string;
  readonly subNotStartedDesc: string;
  readonly subInProgressDesc: string;
  readonly subSubmittedDesc: string;
  readonly subExpiredDesc: string;
  readonly subDeletionPendingDesc: string;
  readonly subDeletedDesc: string;
  readonly decisionNotIssuedBadge: string;
  readonly decisionNotIssuedDesc: string;
  readonly grantNoneBadge: string;
  readonly grantNoneDesc: string;
  readonly obsUnknownBadge: string;
  readonly obsUnknownDesc: string;
  readonly opNoneBadge: string;
  readonly opNoneDesc: string;
  readonly submissionIdLabel: string;
  readonly versionLabel: string;
  readonly frozenFormVersionLabel: string;
  readonly frozenRulesVersionLabel: string;
  readonly rulesAcceptedLabel: string;
  readonly submittedAtLabel: string;
  readonly expiresAtLabel: string;
  readonly expiryReasonLabel: string;
  readonly observedAtLabel: string;
  readonly notObservedValue: string;
  readonly yesValue: string;
  readonly noValue: string;
  readonly expiryReasonPolicyReplaced: string;
  readonly expiryReasonTtlExpired: string;
  readonly lastCheckedLabel: string;
}

const COPY: Record<"ru" | "en", StatusCopy> = {
  ru: {
    title: "Статус анкеты и доступа",
    subtitle:
      "Раздельные серверные статусы заявки, решения о допуске, доступа, наблюдения Telegram и внешних операций.",
    recheckBtn: "Проверить статус повторно",
    recheckingBtn: "Проверка статуса…",
    recheckHint:
      "Повторная проверка только читает актуальное состояние сервера и никогда не создаёт дубликат отправки.",
    loadingLabel: "Загрузка актуального статуса…",
    backToHomeBtn: "На главную сообщества",
    actionStartBtn: "Начать анкету",
    actionResumeBtn: "Продолжить заполнение",
    actionRestartBtn: "Начать новую попытку",
    communityLabel: "Сообщество",
    rowSubmissionTitle: "1. Статус анкеты",
    rowDecisionTitle: "2. Запрос и решение о допуске",
    rowGrantTitle: "3. Доступ к сообществу",
    rowObservationTitle: "4. Наблюдение членства Telegram",
    rowOperationTitle: "5. Внешние операции",
    subNotStartedBadge: "Не начата (NOT_STARTED)",
    subInProgressBadge: "Черновик в работе (IN_PROGRESS)",
    subSubmittedBadge: "Отправлена (SUBMITTED)",
    subExpiredBadge: "Срок истёк (EXPIRED)",
    subDeletionPendingBadge: "Ожидает удаления (DELETION_PENDING)",
    subDeletedBadge: "Удалена (DELETED)",
    subNotStartedDesc: "Попытка прохождения анкеты в этом сообществе ещё не создавалась.",
    subInProgressDesc:
      "Черновик сохранён на сервере и привязан к зафиксированным версиям анкеты и правил.",
    subSubmittedDesc:
      "Анкета зафиксирована на сервере в статусе SUBMITTED. Отправка анкеты сама по себе НЕ означает одобрение или выдачу доступа.",
    subExpiredDesc:
      "Предыдущая попытка истекла и больше не редактируется. Вы можете начать новую попытку по актуальным правилам.",
    subDeletionPendingDesc:
      "Ответ скрыт из активного чтения и аналитики и ожидает подтверждения барьера восстановления. Учётная запись и права доступа не затронуты.",
    subDeletedDesc:
      "Ответ удалён и подтверждён по всем контурам приватности. Операционная учётная запись и независимые права доступа сохранены.",
    decisionNotIssuedBadge: "Решение не вынесено (Задача дорожной карты №25)",
    decisionNotIssuedDesc:
      "Решение о допуске не принималось: очередь рассмотрения и одобрения заявок относится к задаче дорожной карты №25.",
    grantNoneBadge: "Нет выданного доступа (NONE)",
    grantNoneDesc: "Доступ никогда не выдаётся автоматически при отправке анкеты.",
    obsUnknownBadge: "Неизвестно — не наблюдалось (UNKNOWN)",
    obsUnknownDesc:
      "Фактическое членство в Telegram ещё не подтверждено отдельной проверкой.",
    opNoneBadge: "Нет операций (NONE)",
    opNoneDesc: "Никаких внешних действий в Telegram не выполнялось.",
    submissionIdLabel: "ID анкеты",
    versionLabel: "Версия",
    frozenFormVersionLabel: "Зафиксированная версия формы",
    frozenRulesVersionLabel: "Зафиксированная версия правил",
    rulesAcceptedLabel: "Правила приняты",
    submittedAtLabel: "Отправлено (UTC)",
    expiresAtLabel: "Действует до (UTC)",
    expiryReasonLabel: "Причина истечения",
    observedAtLabel: "Время наблюдения",
    notObservedValue: "Не наблюдалось",
    yesValue: "Да",
    noValue: "Нет",
    expiryReasonPolicyReplaced: "Правила сообщества были обязательно обновлены (POLICY_REPLACED)",
    expiryReasonTtlExpired: "Истёк срок хранения черновика 7 дней (TTL_EXPIRED)",
    lastCheckedLabel: "Серверная проверка",
  },
  en: {
    title: "Onboarding & Access Status",
    subtitle:
      "Authoritative server statuses separated across submission, admission decision, access grant, Telegram observation, and external operations.",
    recheckBtn: "Re-check status",
    recheckingBtn: "Re-checking…",
    recheckHint:
      "Re-checking performs a read-only server status lookup and never duplicates a submission.",
    loadingLabel: "Loading authoritative onboarding status…",
    backToHomeBtn: "Back to Community Home",
    actionStartBtn: "Start onboarding",
    actionResumeBtn: "Resume form",
    actionRestartBtn: "Start new attempt",
    communityLabel: "Community",
    rowSubmissionTitle: "1. Onboarding Submission",
    rowDecisionTitle: "2. Admission Decision",
    rowGrantTitle: "3. Community Access Grant",
    rowObservationTitle: "4. Telegram Membership Observation",
    rowOperationTitle: "5. External Operations",
    subNotStartedBadge: "Not started (NOT_STARTED)",
    subInProgressBadge: "In progress (IN_PROGRESS)",
    subSubmittedBadge: "Submitted (SUBMITTED)",
    subExpiredBadge: "Expired (EXPIRED)",
    subDeletionPendingBadge: "Deletion pending (DELETION_PENDING)",
    subDeletedBadge: "Deleted (DELETED)",
    subNotStartedDesc: "No onboarding attempt has been started in this community yet.",
    subInProgressDesc:
      "Your server-backed draft is active and bound to its frozen form and rules versions.",
    subSubmittedDesc:
      "Your submission is recorded as SUBMITTED on the server. Submitting the form does NOT approve access or issue a grant.",
    subExpiredDesc:
      "This onboarding attempt has expired and can no longer be edited. Start a fresh attempt against current published rules.",
    subDeletionPendingDesc:
      "Your source answer is hidden from active reads and analytics while awaiting restore-barrier confirmation. Operational identity and grants remain untouched.",
    subDeletedDesc:
      "Your source answer deletion is confirmed across privacy lanes. Operational identity and independent grants remain intact.",
    decisionNotIssuedBadge: "Decision not issued (Roadmap Task №25)",
    decisionNotIssuedDesc:
      "No admission decision has been issued. Application review and approval belong to Roadmap Task №25.",
    grantNoneBadge: "NONE",
    grantNoneDesc: "Community access is never auto-granted upon form submission.",
    obsUnknownBadge: "UNKNOWN",
    obsUnknownDesc:
      "Telegram chat membership has not yet been confirmed by a separate observation check.",
    opNoneBadge: "NONE",
    opNoneDesc: "No live Telegram effect executed.",
    submissionIdLabel: "Submission ID",
    versionLabel: "Version",
    frozenFormVersionLabel: "Frozen form version",
    frozenRulesVersionLabel: "Frozen rules version",
    rulesAcceptedLabel: "Rules accepted",
    submittedAtLabel: "Submitted at (UTC)",
    expiresAtLabel: "Expires at (UTC)",
    expiryReasonLabel: "Expiry reason",
    observedAtLabel: "Observed at",
    notObservedValue: "Not observed",
    yesValue: "Yes",
    noValue: "No",
    expiryReasonPolicyReplaced: "Community rules were mandatorily replaced (POLICY_REPLACED)",
    expiryReasonTtlExpired: "7-day draft TTL expired (TTL_EXPIRED)",
    lastCheckedLabel: "Server check",
  },
};

function submissionStatusMeta(
  state: string,
  copy: StatusCopy,
): { tone: StatusTone; icon: string; label: string; description: string } {
  switch (state) {
    case "IN_PROGRESS":
      return {
        tone: "info",
        icon: "…",
        label: copy.subInProgressBadge,
        description: copy.subInProgressDesc,
      };
    case "SUBMITTED":
      // Deliberately info (never ok/"Approved"): SUBMITTED != APPROVED.
      return {
        tone: "info",
        icon: "i",
        label: copy.subSubmittedBadge,
        description: copy.subSubmittedDesc,
      };
    case "DELETION_PENDING":
      return {
        tone: "warn",
        icon: "!",
        label: copy.subDeletionPendingBadge,
        description: copy.subDeletionPendingDesc,
      };
    case "DELETED":
      return {
        tone: "neutral",
        icon: "•",
        label: copy.subDeletedBadge,
        description: copy.subDeletedDesc,
      };
    case "EXPIRED":
      return {
        tone: "danger",
        icon: "×",
        label: copy.subExpiredBadge,
        description: copy.subExpiredDesc,
      };
    case "NOT_STARTED":
    default:
      return {
        tone: "neutral",
        icon: "○",
        label: copy.subNotStartedBadge,
        description: copy.subNotStartedDesc,
      };
  }
}

function formatExpiryReason(reason: string | null, copy: StatusCopy): string | null {
  if (!reason) {
    return null;
  }
  switch (reason.toUpperCase()) {
    case "POLICY_REPLACED":
      return copy.expiryReasonPolicyReplaced;
    case "TTL_EXPIRED":
      return copy.expiryReasonTtlExpired;
    default:
      return reason;
  }
}

/**
 * DEV-27/DEV-28 `ONB-STATUS` Onboarding Status Screen.
 *
 * Strictly separates submission, admission decision (Roadmap Task №25), access grant,
 * Telegram membership observation, and external operations. Integrates `SourceCorrectionPanel`
 * (`CR-05.source.read.v1`, `CR-13.submission.{correct,delete}.v1`, `CR-13.correction.read.v1`)
 * and passes live DEV-28 touch-history / reentry / deletion fields into `AttributionCaptureSummary`.
 */
export function OnboardingStatusView({
  communityId,
  tenantId,
  submissionId,
  attributionSlot,
  onStartOrResume,
  onBackToHome,
  onProjectionLoaded,
}: OnboardingStatusViewProps) {
  const { locale, formatUtcDateTime } = useI18n();
  const home = useHome();
  const copy = COPY[locale];

  const effectiveTenantId =
    tenantId ?? home.activeProjectId ?? home.homeContext?.active_project_id ?? "proj-alpha";

  const scope = useMemo<ScopeSelector>(
    () => ({ kind: "TENANT", tenant_id: effectiveTenantId }),
    [effectiveTenantId],
  );

  const [selfProjection, setSelfProjection] = useState<OnboardingSelfProjection | null>(null);
  const [homeRead, setHomeRead] = useState<HomeReadResult | null>(null);
  const [loading, setLoading] = useState<boolean>(true);
  const [rechecking, setRechecking] = useState<boolean>(false);
  const [error, setError] = useState<ApiError | null>(null);
  const [lastCorrelationId, setLastCorrelationId] = useState<string | null>(null);

  const onProjectionLoadedRef = useRef(onProjectionLoaded);
  onProjectionLoadedRef.current = onProjectionLoaded;

  const loadStatus = useCallback(
    async (initialLoad: boolean) => {
      if (!communityId) {
        setLoading(false);
        return;
      }
      if (initialLoad) {
        setLoading(true);
      } else {
        setRechecking(true);
      }
      setError(null);
      try {
        const [projEnv, homeEnv] = await Promise.all([
          readOnboardingProjection({
            scope,
            view: "SELF",
            community_id: communityId,
            submission_id: submissionId ?? undefined,
          }),
          readCommunityHome(scope, communityId),
        ]);
        const selfData = projEnv.result.self ?? null;
        setSelfProjection(selfData);
        setHomeRead(homeEnv.result);
        setLastCorrelationId(projEnv.correlation_id || homeEnv.correlation_id || null);
        try {
          onProjectionLoadedRef.current?.(selfData);
        } catch {
          // Ignore parent callback errors so authoritative readback remains visible.
        }
      } catch (err: unknown) {
        if (isApiError(err)) {
          setError(err);
        } else {
          setError({
            code: "UNKNOWN",
            correlation_id: null,
            retryable: false,
            httpStatus: 0,
            offline: false,
            unknown: true,
          });
        }
      } finally {
        setLoading(false);
        setRechecking(false);
      }
    },
    [communityId, scope, submissionId],
  );

  useEffect(() => {
    void loadStatus(true);
  }, [loadStatus]);

  const handleRecheck = useCallback(() => {
    void loadStatus(false);
  }, [loadStatus]);

  const dev28 = useMemo(() => extractDev28Fields(selfProjection), [selfProjection]);

  const rawState: string =
    dev28.deletionState === "DELETION_PENDING" || dev28.deletionState === "DELETED"
      ? dev28.deletionState
      : (selfProjection?.state ?? homeRead?.onboarding.state ?? "NOT_STARTED");
  const subMeta = submissionStatusMeta(rawState, copy);

  const resolvedSubmissionId =
    selfProjection?.submission_id ?? homeRead?.onboarding.submission_id ?? submissionId ?? null;
  const expiryReasonText = formatExpiryReason(selfProjection?.expiry_reason ?? null, copy);

  const grantState = selfProjection?.grant_state ?? homeRead?.grant.state ?? "NONE";
  const observationState =
    selfProjection?.membership_observation ?? homeRead?.observation ?? "UNKNOWN";
  const operationState = selfProjection?.operation_state ?? "NONE";
  const observedAt = homeRead?.observed_at ?? null;

  const isDeletedState = rawState === "DELETION_PENDING" || rawState === "DELETED";

  const actionButtonLabel =
    rawState === "IN_PROGRESS"
      ? copy.actionResumeBtn
      : rawState === "EXPIRED"
        ? copy.actionRestartBtn
        : copy.actionStartBtn;

  const enhancedAttributionNode = useMemo<ReactNode>(() => {
    const injectedProps: Partial<AttributionCaptureSummaryProps> = {
      touchHistory: dev28.touchHistory,
      firstTouch: dev28.firstTouch,
      lastTouch: dev28.lastTouch,
      confirmedEntryGeneration: dev28.confirmedEntryGeneration,
      reusedFromSubmissionId: dev28.reusedFromSubmissionId,
      deletionState: dev28.deletionState,
      state: rawState,
    };

    if (attributionSlot) {
      if (
        isValidElement<AttributionCaptureSummaryProps>(attributionSlot) &&
        attributionSlot.type === AttributionCaptureSummary
      ) {
        const el = attributionSlot as ReactElement<AttributionCaptureSummaryProps>;
        return cloneElement(el, {
          ...injectedProps,
          attribution: el.props.attribution ?? selfProjection?.attribution ?? null,
        });
      }
      return attributionSlot;
    }

    if (
      selfProjection?.attribution ||
      dev28.firstTouch ||
      dev28.lastTouch ||
      (dev28.touchHistory && dev28.touchHistory.length > 0)
    ) {
      return (
        <AttributionCaptureSummary
          attribution={selfProjection?.attribution ?? null}
          locale={locale}
          {...injectedProps}
        />
      );
    }
    return null;
  }, [attributionSlot, dev28, locale, rawState, selfProjection]);

  const monoStyle = {
    fontFamily: "var(--font-mono, ui-monospace, SFMono-Regular, Menlo, monospace)",
    overflowWrap: "anywhere" as const,
  };

  return (
    <section
      className="stack-md"
      data-testid="onb-status-view"
      aria-label={copy.title}
      style={{ minWidth: 0, boxSizing: "border-box" }}
    >
      <div className="card stack-sm" style={{ minWidth: 0, boxSizing: "border-box" }}>
        <div
          style={{
            display: "flex",
            flexWrap: "wrap",
            alignItems: "flex-start",
            justifyContent: "space-between",
            gap: "12px",
            minWidth: 0,
          }}
        >
          <div style={{ minWidth: 0, flex: "1 1 200px" }}>
            <h1 style={{ margin: 0, fontSize: "1.25rem", lineHeight: 1.3 }}>{copy.title}</h1>
            <p className="text-muted" style={{ margin: "4px 0 0", fontSize: "0.875rem" }}>
              {copy.subtitle}
            </p>
            {homeRead && (
              <p className="text-muted" style={{ margin: "6px 0 0", fontSize: "0.8125rem" }}>
                {copy.communityLabel}: <strong>{homeRead.name}</strong> ({homeRead.community_id})
              </p>
            )}
          </div>

          <button
            type="button"
            className="btn btn-secondary touch-target"
            data-testid="onb-status-recheck-btn"
            disabled={loading || rechecking}
            onClick={handleRecheck}
            style={{ minHeight: "44px", minWidth: "44px", flexShrink: 0 }}
          >
            {rechecking ? copy.recheckingBtn : copy.recheckBtn}
          </button>
        </div>

        <p className="text-muted" style={{ margin: 0, fontSize: "0.8125rem" }}>
          {copy.recheckHint}
        </p>
      </div>

      {error &&
        (error.offline || error.code === "NETWORK_OFFLINE" ? (
          <OfflineLimitedBanner
            onRetry={handleRecheck}
            retryLabel={copy.recheckBtn}
            testId="onb-status-offline"
          />
        ) : error.unknown || error.code === "UNKNOWN" ? (
          <UnknownOutcomeBanner
            operationLabel={copy.title}
            correlationId={error.correlation_id}
            onCheckState={handleRecheck}
            checkLabel={copy.recheckBtn}
            testId="onb-status-unknown"
          />
        ) : (
          <ErrorState
            code={error.code}
            correlationId={error.correlation_id}
            retryable={true}
            onRetry={handleRecheck}
            retryLabel={copy.recheckBtn}
            testId="onb-status-error"
          />
        ))}

      {loading ? (
        <LoadingState message={copy.loadingLabel} testId="onb-status-loading" />
      ) : (
        <>
          {/* Row 1: OnboardingSubmission */}
          <div className="card stack-sm" style={{ minWidth: 0, boxSizing: "border-box" }}>
            <div
              style={{
                display: "flex",
                flexWrap: "wrap",
                alignItems: "center",
                justifyContent: "space-between",
                gap: "8px",
                minWidth: 0,
              }}
            >
              <h2 style={{ margin: 0, fontSize: "1rem" }}>{copy.rowSubmissionTitle}</h2>
              <StatusBadge
                tone={subMeta.tone}
                icon={subMeta.icon}
                label={subMeta.label}
                testId="onb-status-submission-badge"
                role="status"
              />
            </div>

            <p className="text-muted" style={{ margin: 0, fontSize: "0.875rem" }}>
              {subMeta.description}
            </p>

            {resolvedSubmissionId && (
              <dl
                style={{
                  margin: 0,
                  display: "grid",
                  gridTemplateColumns: "repeat(auto-fit, minmax(150px, 1fr))",
                  gap: "8px",
                  fontSize: "0.875rem",
                }}
              >
                <div>
                  <dt className="text-muted">{copy.submissionIdLabel}</dt>
                  <dd style={{ margin: 0, ...monoStyle }}>{resolvedSubmissionId}</dd>
                </div>
                {selfProjection?.version !== null && selfProjection?.version !== undefined && (
                  <div>
                    <dt className="text-muted">{copy.versionLabel}</dt>
                    <dd style={{ margin: 0, fontWeight: 600 }}>v{selfProjection.version}</dd>
                  </div>
                )}
                {selfProjection?.form_version !== null &&
                  selfProjection?.form_version !== undefined && (
                    <div>
                      <dt className="text-muted">{copy.frozenFormVersionLabel}</dt>
                      <dd style={{ margin: 0, fontWeight: 600 }}>v{selfProjection.form_version}</dd>
                    </div>
                  )}
                {selfProjection?.rules_version !== null &&
                  selfProjection?.rules_version !== undefined && (
                    <div>
                      <dt className="text-muted">{copy.frozenRulesVersionLabel}</dt>
                      <dd style={{ margin: 0, fontWeight: 600 }}>
                        v{selfProjection.rules_version}
                      </dd>
                    </div>
                  )}
                {selfProjection && (
                  <div>
                    <dt className="text-muted">{copy.rulesAcceptedLabel}</dt>
                    <dd style={{ margin: 0, fontWeight: 600 }}>
                      {selfProjection.accepted_rules ? copy.yesValue : copy.noValue}
                    </dd>
                  </div>
                )}
                {selfProjection?.submitted_at && (
                  <div>
                    <dt className="text-muted">{copy.submittedAtLabel}</dt>
                    <dd style={{ margin: 0 }}>
                      {formatUtcDateTime(selfProjection.submitted_at)}
                    </dd>
                  </div>
                )}
                {!selfProjection?.submitted_at && selfProjection?.expires_at && (
                  <div>
                    <dt className="text-muted">{copy.expiresAtLabel}</dt>
                    <dd style={{ margin: 0 }}>{formatUtcDateTime(selfProjection.expires_at)}</dd>
                  </div>
                )}
                {expiryReasonText && (
                  <div>
                    <dt className="text-muted">{copy.expiryReasonLabel}</dt>
                    <dd style={{ margin: 0, color: "var(--tone-danger-ink, #B91C1C)" }}>
                      {expiryReasonText}
                    </dd>
                  </div>
                )}
              </dl>
            )}
          </div>

          {/* Row 2: Admission Decision (Roadmap Task №25) */}
          <div className="card stack-sm" style={{ minWidth: 0, boxSizing: "border-box" }}>
            <div
              style={{
                display: "flex",
                flexWrap: "wrap",
                alignItems: "center",
                justifyContent: "space-between",
                gap: "8px",
                minWidth: 0,
              }}
            >
              <h2 style={{ margin: 0, fontSize: "1rem" }}>{copy.rowDecisionTitle}</h2>
              <StatusBadge
                tone="neutral"
                icon="•"
                label={copy.decisionNotIssuedBadge}
                testId="onb-status-decision-badge"
                role="status"
              />
            </div>
            <p className="text-muted" style={{ margin: 0, fontSize: "0.875rem" }}>
              {copy.decisionNotIssuedDesc}
            </p>
          </div>

          {/* Row 3: AccessGrant */}
          <div className="card stack-sm" style={{ minWidth: 0, boxSizing: "border-box" }}>
            <div
              style={{
                display: "flex",
                flexWrap: "wrap",
                alignItems: "center",
                justifyContent: "space-between",
                gap: "8px",
                minWidth: 0,
              }}
            >
              <h2 style={{ margin: 0, fontSize: "1rem" }}>{copy.rowGrantTitle}</h2>
              <StatusBadge
                tone="neutral"
                icon="•"
                label={grantState === "NONE" ? copy.grantNoneBadge : grantState}
                testId="onb-status-grant-badge"
                role="status"
              />
            </div>
            <p className="text-muted" style={{ margin: 0, fontSize: "0.875rem" }}>
              {copy.grantNoneDesc}
            </p>
          </div>

          {/* Row 4: TelegramMembershipObservation */}
          <div className="card stack-sm" style={{ minWidth: 0, boxSizing: "border-box" }}>
            <div
              style={{
                display: "flex",
                flexWrap: "wrap",
                alignItems: "center",
                justifyContent: "space-between",
                gap: "8px",
                minWidth: 0,
              }}
            >
              <h2 style={{ margin: 0, fontSize: "1rem" }}>{copy.rowObservationTitle}</h2>
              <StatusBadge
                tone="warn"
                icon="?"
                label={observationState === "UNKNOWN" ? copy.obsUnknownBadge : observationState}
                testId="onb-status-observation-badge"
                role="status"
              />
            </div>
            <p className="text-muted" style={{ margin: 0, fontSize: "0.875rem" }}>
              {copy.obsUnknownDesc}
            </p>
            <p className="text-muted" style={{ margin: 0, fontSize: "0.8125rem" }}>
              {copy.observedAtLabel}:{" "}
              {observedAt ? formatUtcDateTime(observedAt) : copy.notObservedValue}
            </p>
          </div>

          {/* Row 5: Operation */}
          <div className="card stack-sm" style={{ minWidth: 0, boxSizing: "border-box" }}>
            <div
              style={{
                display: "flex",
                flexWrap: "wrap",
                alignItems: "center",
                justifyContent: "space-between",
                gap: "8px",
                minWidth: 0,
              }}
            >
              <h2 style={{ margin: 0, fontSize: "1rem" }}>{copy.rowOperationTitle}</h2>
              <StatusBadge
                tone="neutral"
                icon="•"
                label={operationState === "NONE" ? copy.opNoneBadge : operationState}
                testId="onb-status-operation-badge"
                role="status"
              />
            </div>
            <p className="text-muted" style={{ margin: 0, fontSize: "0.875rem" }}>
              {copy.opNoneDesc}
            </p>
          </div>

          {/* DEV-28 Individual Source Read, Correction & Privacy Deletion */}
          {resolvedSubmissionId && (
            <SourceCorrectionPanel
              tenantId={effectiveTenantId}
              communityId={communityId}
              submissionId={resolvedSubmissionId}
              submissionVersion={selfProjection?.version ?? null}
              formId={selfProjection?.form_id ?? null}
              formVersion={selfProjection?.form_version ?? null}
              state={rawState}
              reusedFromSubmissionId={dev28.reusedFromSubmissionId}
              deletionState={dev28.deletionState}
              correctionId={dev28.correctionId}
              correctionState={dev28.correctionState}
              onMutated={handleRecheck}
            />
          )}

          {/* Attribution & Touch History Summary */}
          {enhancedAttributionNode && (
            <div className="stack-sm" data-testid="onb-status-attribution-slot">
              {enhancedAttributionNode}
            </div>
          )}

          {/* Action footer & correlation readback */}
          <div
            style={{
              display: "flex",
              flexWrap: "wrap",
              alignItems: "center",
              justifyContent: "space-between",
              gap: "8px",
              minWidth: 0,
            }}
          >
            <div style={{ display: "flex", flexWrap: "wrap", gap: "8px" }}>
              {onStartOrResume && rawState !== "SUBMITTED" && !isDeletedState && (
                <button
                  type="button"
                  className="btn btn-primary touch-target"
                  data-testid="onb-status-action-btn"
                  onClick={onStartOrResume}
                  style={{ minHeight: "44px", minWidth: "44px" }}
                >
                  {actionButtonLabel}
                </button>
              )}
              {onBackToHome && (
                <button
                  type="button"
                  className="btn btn-secondary touch-target"
                  data-testid="onb-status-back-btn"
                  onClick={onBackToHome}
                  style={{ minHeight: "44px", minWidth: "44px" }}
                >
                  {copy.backToHomeBtn}
                </button>
              )}
            </div>

            {lastCorrelationId && (
              <span className="text-muted" style={{ fontSize: "0.75rem", ...monoStyle }}>
                {copy.lastCheckedLabel}: {lastCorrelationId}
              </span>
            )}
          </div>
        </>
      )}
    </section>
  );
}

export default OnboardingStatusView;
