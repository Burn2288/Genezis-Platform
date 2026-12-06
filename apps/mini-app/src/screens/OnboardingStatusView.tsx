import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { isApiError } from "../api/client";
import { readCommunityHome, readOnboardingProjection } from "../api/onboarding";
import type {
  ApiError,
  HomeReadResult,
  OnboardingSelfProjection,
  OnboardingStateValue,
  ScopeSelector,
} from "../api/types";
import {
  ErrorState,
  LoadingState,
  OfflineLimitedBanner,
  UnknownOutcomeBanner,
} from "../components/StateViews";
import { StatusBadge, type StatusTone } from "../components/StatusBadge";
import { useI18n } from "../i18n";
import { useHome } from "../state/homeContext";

export interface OnboardingStatusViewProps {
  readonly communityId: string;
  readonly tenantId?: string;
  readonly submissionId?: string | null;
  readonly attributionSlot?: ReactNode;
  readonly onStartOrResume?: () => void;
  readonly onBackToHome?: () => void;
  readonly onProjectionLoaded?: (projection: OnboardingSelfProjection | null) => void;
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
  readonly subNotStartedDesc: string;
  readonly subInProgressDesc: string;
  readonly subSubmittedDesc: string;
  readonly subExpiredDesc: string;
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
      "Раздельные серверные статусы заявки, решения, доступа, наблюдения Telegram и внешних операций.",
    recheckBtn: "Проверить статус повторно",
    recheckingBtn: "Проверка статуса…",
    recheckHint:
      "Повторная проверка только читает текущее серверное состояние и никогда не создаёт дубликат отправки.",
    loadingLabel: "Загрузка актуального статуса онбординга…",
    backToHomeBtn: "На главную сообщества",
    actionStartBtn: "Начать анкету",
    actionResumeBtn: "Продолжить заполнение",
    actionRestartBtn: "Начать новую попытку",
    communityLabel: "Сообщество",
    rowSubmissionTitle: "1. Анкета участника (OnboardingSubmission)",
    rowDecisionTitle: "2. Запрос доступа и решение (AccessRequest / Decision)",
    rowGrantTitle: "3. Выдача доступа (AccessGrant)",
    rowObservationTitle: "4. Наблюдение членства Telegram (TelegramMembershipObservation)",
    rowOperationTitle: "5. Внешние операции (Operation)",
    subNotStartedBadge: "Не начата (NOT_STARTED)",
    subInProgressBadge: "Черновик в работе (IN_PROGRESS)",
    subSubmittedBadge: "Отправлена (SUBMITTED)",
    subExpiredBadge: "Срок истёк (EXPIRED)",
    subNotStartedDesc: "Попытка прохождения анкеты в этом сообществе ещё не создавалась.",
    subInProgressDesc:
      "Черновик сохранён на сервере и привязан к зафиксированным версиям анкеты и правил.",
    subSubmittedDesc:
      "Анкета зафиксирована на сервере в статусе SUBMITTED. Отправка анкеты сама по себе НЕ означает одобрение или выдачу доступа.",
    subExpiredDesc:
      "Предыдущая попытка истекла и больше не редактируется. Вы можете начать новую попытку по актуальным правилам.",
    decisionNotIssuedBadge: "Решение не вынесено (NOT_ISSUED / DEV-28 Queue)",
    decisionNotIssuedDesc:
      "Решение по допуску не принималось: очередь рассмотрения и модерации относится к этапу DEV-28.",
    grantNoneBadge: "Нет выданного доступа (NONE)",
    grantNoneDesc: "Доступ никогда не выдаётся автоматически при отправке анкеты.",
    obsUnknownBadge: "Неизвестно — не наблюдалось (UNKNOWN)",
    obsUnknownDesc:
      "Не наблюдалось / проверка членства в Telegram не входит в область DEV-27.",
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
      "Authoritative server statuses separated across submission, decision, grant, Telegram observation, and external operations.",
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
    rowSubmissionTitle: "1. OnboardingSubmission",
    rowDecisionTitle: "2. AccessRequest / Decision",
    rowGrantTitle: "3. AccessGrant",
    rowObservationTitle: "4. TelegramMembershipObservation",
    rowOperationTitle: "5. Operation",
    subNotStartedBadge: "Not started (NOT_STARTED)",
    subInProgressBadge: "In progress (IN_PROGRESS)",
    subSubmittedBadge: "Submitted (SUBMITTED)",
    subExpiredBadge: "Expired (EXPIRED)",
    subNotStartedDesc: "No onboarding attempt has been started in this community yet.",
    subInProgressDesc:
      "Your server-backed draft is active and bound to its frozen form and rules versions.",
    subSubmittedDesc:
      "Your submission is recorded as SUBMITTED on the server. Submitting the form does NOT approve access or issue a grant.",
    subExpiredDesc:
      "This onboarding attempt has expired and can no longer be edited. Start a fresh attempt against current published rules.",
    decisionNotIssuedBadge: "NOT_ISSUED / DEV-28 Queue",
    decisionNotIssuedDesc:
      "No access decision has been issued. Admission review and approval decisions belong to DEV-28.",
    grantNoneBadge: "NONE",
    grantNoneDesc: "Community access is never auto-granted upon form submission.",
    obsUnknownBadge: "UNKNOWN",
    obsUnknownDesc: "Not observed / Telegram membership check is out of DEV-27 scope.",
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
  state: OnboardingStateValue,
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
 * DEV-27 S7: `ONB-STATUS` Onboarding Status Screen.
 *
 * Strictly separates `OnboardingSubmission`, `AccessRequest / Decision`,
 * `AccessGrant`, `TelegramMembershipObservation`, and `Operation` so a
 * `SUBMITTED` form is NEVER presented as `APPROVED`, granted, or externally
 * confirmed in Telegram. Supports read-only status re-check without duplicating
 * any submission and stores zero form data in browser storage.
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

  const submissionState: OnboardingStateValue =
    selfProjection?.state ?? homeRead?.onboarding.state ?? "NOT_STARTED";
  const subMeta = submissionStatusMeta(submissionState, copy);

  const resolvedSubmissionId =
    selfProjection?.submission_id ?? homeRead?.onboarding.submission_id ?? submissionId ?? null;
  const expiryReasonText = formatExpiryReason(selfProjection?.expiry_reason ?? null, copy);

  const grantState = selfProjection?.grant_state ?? homeRead?.grant.state ?? "NONE";
  const observationState =
    selfProjection?.membership_observation ?? homeRead?.observation ?? "UNKNOWN";
  const operationState = selfProjection?.operation_state ?? "NONE";
  const observedAt = homeRead?.observed_at ?? null;

  const actionButtonLabel =
    submissionState === "IN_PROGRESS"
      ? copy.actionResumeBtn
      : submissionState === "EXPIRED"
        ? copy.actionRestartBtn
        : copy.actionStartBtn;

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

          {/* Row 2: AccessRequest / Decision */}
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

          {/* Optional attribution summary slot (provided by S8/S9) */}
          {attributionSlot && (
            <div className="stack-sm" data-testid="onb-status-attribution-slot">
              {attributionSlot}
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
              {onStartOrResume && submissionState !== "SUBMITTED" && (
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
