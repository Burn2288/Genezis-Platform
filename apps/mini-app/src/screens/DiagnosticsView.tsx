import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { isApiError } from "../api/client";
import { listOperations, readDiagnostics, readOperation } from "../api/management";
import type {
  ApiError,
  DiagnosticEntryItem,
  DiagnosticsReadResult,
  OperationItem,
} from "../api/types";
import { useLiveAnnouncer } from "../components/LiveAnnouncer";
import {
  EmptyState,
  ErrorState,
  LoadingState,
  OfflineLimitedBanner,
  ReadyStateBadge,
  UnknownOutcomeBanner,
} from "../components/StateViews";
import { StatusBadge, type StatusTone } from "../components/StatusBadge";
import {
  formatUtcDateTime,
  translateErrorCode,
  useI18n,
  type Locale,
} from "../i18n";

export interface DiagnosticsViewProps {
  readonly tenantId: string;
  readonly onBackHome?: () => void;
  readonly communityId?: string;
  readonly locale?: Locale;
  readonly onNavigate?: (path: string) => void;
}

type DiagnosticsLoadPhase =
  | "EMPTY_SCOPE"
  | "LOADING"
  | "DENIED"
  | "READY"
  | "ERROR"
  | "OFFLINE_LIMITED"
  | "UNKNOWN";

interface DeniedInfo {
  readonly code: string;
  readonly correlationId: string | null;
}

interface OperationDetailState {
  readonly operationId: string;
  readonly loading: boolean;
  readonly operation: OperationItem | null;
  readonly diagnosticsOperation: OperationItem | null;
  readonly diagnosticsCorrelationId: string | null;
  readonly error: ApiError | null;
}

interface DiagnosticsCopy {
  readonly title: string;
  readonly subtitle: string;
  readonly tenantScopeLabel: string;
  readonly refreshBtn: string;
  readonly backHomeBtn: string;
  readonly statusPermitted: string;
  readonly statusDenied: string;
  readonly correlationIdLabel: string;
  readonly boundaryNoticeTitle: string;
  readonly boundaryNoticeBody: string;
  readonly noTenantTitle: string;
  readonly noTenantBody: string;
  readonly deniedTitle: string;
  readonly deniedBody: string;
  readonly deniedCapabilityHint: string;
  readonly deniedZeroLeakNote: string;
  readonly entriesSectionTitle: string;
  readonly entriesEmpty: string;
  readonly entryCategoryLabel: string;
  readonly entryRecordedAtLabel: string;
  readonly operationsSectionTitle: string;
  readonly operationsHint: string;
  readonly operationsEmptyTitle: string;
  readonly operationsEmptyBody: string;
  readonly inspectBtn: string;
  readonly inspectingBtn: string;
  readonly detailTitle: string;
  readonly detailLoading: string;
  readonly detailCloseBtn: string;
  readonly detailRefreshBtn: string;
  readonly detailOperationIdLabel: string;
  readonly detailCommandIdLabel: string;
  readonly detailStateLabel: string;
  readonly detailLocalStateLabel: string;
  readonly detailExternalStateLabel: string;
  readonly detailLastObservationLabel: string;
  readonly detailScopedReasonLabel: string;
  readonly detailReasonCodeLabel: string;
  readonly detailCorrelationIdLabel: string;
  readonly detailDiagnosticsCorrLabel: string;
  readonly detailObservedAtLabel: string;
  readonly noConfirmedObservation: string;
  readonly unknownExternalHint: string;
  readonly externalUnknownBadge: string;
  readonly localPrefix: string;
  readonly externalPrefix: string;
  readonly announcedReady: string;
  readonly announcedDenied: string;
  readonly announcedDetailReady: string;
}

const COPY: Record<Locale, DiagnosticsCopy> = {
  ru: {
    title: "Безопасная диагностика владельца",
    subtitle:
      "Редактированная диагностика и журнал операций в рамках выбранного проекта (CR-10).",
    tenantScopeLabel: "Проект (tenant)",
    refreshBtn: "Обновить",
    backHomeBtn: "На главную",
    statusPermitted: "diagnostics.read подтверждено",
    statusDenied: "Доступ запрещён (403)",
    correlationIdLabel: "Correlation ID",
    boundaryNoticeTitle: "Граница безопасности проекции",
    boundaryNoticeBody:
      "Отображаются только редактированные поля проекта. Секреты ботов, сырые ответы провайдера, OP JIT-полномочия и кейсы OP_CASE полностью исключены.",
    noTenantTitle: "Проект не выбран",
    noTenantBody:
      "Выберите активный проект, чтобы запросить серверную диагностику и операции.",
    deniedTitle: "Доступ к диагностике запрещён сервером",
    deniedBody:
      "Для чтения диагностики требуется явное серверное полномочие diagnostics.read в активном гранте для этого проекта.",
    deniedCapabilityHint:
      "Метка роли (включая OWNER) не выдаёт доступ к диагностике автоматически. Обратитесь к администратору полномочий или переключите проект.",
    deniedZeroLeakNote:
      "Диагностические записи и операции скрыты полностью: частичные или кешированные данные не отображаются.",
    entriesSectionTitle: "Сводка диагностических записей",
    entriesEmpty: "Редактированных диагностических записей для этого проекта пока нет.",
    entryCategoryLabel: "Категория",
    entryRecordedAtLabel: "Записано",
    operationsSectionTitle: "Операции проекта",
    operationsHint:
      "Нажмите на строку операции, чтобы загрузить подробную редактированную проекцию и серверную диагностику операции.",
    operationsEmptyTitle: "Операций пока нет",
    operationsEmptyBody:
      "В журнале операций выбранного проекта пока нет записей.",
    inspectBtn: "Открыть детали",
    inspectingBtn: "Выбрано",
    detailTitle: "Детали операции (редактированная проекция)",
    detailLoading: "Загрузка сведений об операции и диагностики…",
    detailCloseBtn: "Закрыть",
    detailRefreshBtn: "Перечитать операцию",
    detailOperationIdLabel: "ID операции",
    detailCommandIdLabel: "Команда",
    detailStateLabel: "Состояние",
    detailLocalStateLabel: "Локальное состояние",
    detailExternalStateLabel: "Внешнее состояние",
    detailLastObservationLabel: "Последнее подтверждённое наблюдение",
    detailScopedReasonLabel: "Ограниченная причина",
    detailReasonCodeLabel: "Код причины",
    detailCorrelationIdLabel: "Correlation ID операции",
    detailDiagnosticsCorrLabel: "Correlation ID запроса диагностики",
    detailObservedAtLabel: "Время наблюдения",
    noConfirmedObservation: "Подтверждённое наблюдение отсутствует",
    unknownExternalHint:
      "Внешнее состояние провайдера имеет статус UNKNOWN: результат во внешнем контуре не подтверждён и не имитируется.",
    externalUnknownBadge: "Внешнее: UNKNOWN",
    localPrefix: "Локально",
    externalPrefix: "Внешнее",
    announcedReady: "Диагностика проекта загружена.",
    announcedDenied: "Доступ к диагностике запрещён сервером.",
    announcedDetailReady: "Детали операции загружены.",
  },
  en: {
    title: "Safe Owner Diagnostics",
    subtitle:
      "Redacted tenant-scoped diagnostics and operation records for the active project (CR-10).",
    tenantScopeLabel: "Project (tenant)",
    refreshBtn: "Refresh",
    backHomeBtn: "Back to Home",
    statusPermitted: "diagnostics.read verified",
    statusDenied: "Access denied (403)",
    correlationIdLabel: "Correlation ID",
    boundaryNoticeTitle: "Redacted projection boundary",
    boundaryNoticeBody:
      "Only redacted tenant-scoped fields are shown. Raw bot secrets, raw provider payloads, OP JIT authority, and OP_CASE workflows are strictly excluded.",
    noTenantTitle: "No project selected",
    noTenantBody:
      "Select an active project to request authoritative diagnostics and operations.",
    deniedTitle: "Diagnostics access denied by server",
    deniedBody:
      "Reading diagnostics requires an explicit live diagnostics.read capability grant for this project scope.",
    deniedCapabilityHint:
      "Role labels (including OWNER) never grant diagnostics access implicitly. Request an explicit capability grant or switch project context.",
    deniedZeroLeakNote:
      "Diagnostics entries and operation records are withheld completely with zero partial or cached leakage.",
    entriesSectionTitle: "Redacted diagnostic entries",
    entriesEmpty: "No redacted diagnostic entries are recorded for this project yet.",
    entryCategoryLabel: "Category",
    entryRecordedAtLabel: "Recorded",
    operationsSectionTitle: "Project operations",
    operationsHint:
      "Select any operation row to inspect its redacted operation record and scoped diagnostics projection.",
    operationsEmptyTitle: "No operations recorded yet",
    operationsEmptyBody:
      "There are no operation log entries for the active project scope.",
    inspectBtn: "Inspect",
    inspectingBtn: "Selected",
    detailTitle: "Operation detail (redacted projection)",
    detailLoading: "Loading redacted operation record and diagnostics…",
    detailCloseBtn: "Close",
    detailRefreshBtn: "Reload operation",
    detailOperationIdLabel: "Operation ID",
    detailCommandIdLabel: "Command ID",
    detailStateLabel: "State",
    detailLocalStateLabel: "Local state",
    detailExternalStateLabel: "External state",
    detailLastObservationLabel: "Last confirmed observation",
    detailScopedReasonLabel: "Scoped reason",
    detailReasonCodeLabel: "Reason code",
    detailCorrelationIdLabel: "Operation correlation ID",
    detailDiagnosticsCorrLabel: "Diagnostics request correlation ID",
    detailObservedAtLabel: "Observed at",
    noConfirmedObservation: "No confirmed observation yet",
    unknownExternalHint:
      "External provider state is UNKNOWN: external confirmation is absent and never fabricated.",
    externalUnknownBadge: "External: UNKNOWN",
    localPrefix: "Local",
    externalPrefix: "External",
    announcedReady: "Project diagnostics loaded.",
    announcedDenied: "Diagnostics access denied by server.",
    announcedDetailReady: "Operation details loaded.",
  },
};

function isForbiddenError(err: ApiError): boolean {
  const normalized = err.code.trim().toUpperCase();
  return (
    err.httpStatus === 403 ||
    normalized === "FORBIDDEN" ||
    normalized.endsWith("_FORBIDDEN") ||
    normalized === "DIAGNOSTICS_FORBIDDEN"
  );
}

function toApiError(err: unknown): ApiError {
  if (isApiError(err)) {
    return err;
  }
  return {
    code: "UNKNOWN",
    correlation_id: null,
    retryable: false,
    httpStatus: 0,
    offline: false,
    unknown: true,
  };
}

function stateTone(rawState: string | null | undefined): StatusTone {
  const upper = (rawState ?? "").trim().toUpperCase();
  if (
    upper === "OK" ||
    upper === "ACTIVE" ||
    upper === "COMPLETED" ||
    upper === "SUCCEEDED" ||
    upper === "CONFIRMED" ||
    upper === "VERIFIED" ||
    upper === "DIAGNOSTICS_READY" ||
    upper === "READY"
  ) {
    return "ok";
  }
  if (
    upper === "UNKNOWN" ||
    upper === "UNVERIFIED" ||
    upper === "DEGRADED" ||
    upper === "PENDING" ||
    upper === "STAGED" ||
    upper === "TRANSFERRED" ||
    upper === "DISABLED"
  ) {
    return "warn";
  }
  if (
    upper === "FAILED" ||
    upper === "REJECTED" ||
    upper === "ERROR" ||
    upper === "REVOKED" ||
    upper === "DENIED"
  ) {
    return "danger";
  }
  return "info";
}

function isUnknownExternalState(externalState: string | null | undefined): boolean {
  return (externalState ?? "").trim().toUpperCase() === "UNKNOWN";
}

function externalStateBadgeLabel(
  externalState: string,
  copy: DiagnosticsCopy,
): string {
  if (isUnknownExternalState(externalState)) {
    return copy.externalUnknownBadge;
  }
  return `${copy.externalPrefix}: ${externalState}`;
}

/**
 * DEV-26 S8: Safe Owner Diagnostics screen (`FC-DIAG-OWNER`).
 *
 * Security invariants:
 * - Strictly capability-gated by live server `CR-10.diagnostics.read.v1` and
 *   `CR-10.operation.{list,read}.v1` responses.
 * - Fails closed on `403 FORBIDDEN`: clears all in-memory state and renders ONLY
 *   `data-testid="diagnostics-denied"` with `correlation_id` (zero partial or cached leak).
 * - Renders strictly allowlisted redacted fields with explicit `UNKNOWN` external-state
 *   preservation and zero raw secrets, raw provider payloads, or OP_CASE/JIT mixing.
 */
export function DiagnosticsView({
  tenantId,
  onBackHome,
  locale: localeProp,
}: DiagnosticsViewProps) {
  const i18n = useI18n();
  const activeLocale: Locale = localeProp ?? i18n.locale;
  const copy = useMemo(() => COPY[activeLocale], [activeLocale]);
  const { announce } = useLiveAnnouncer();

  const [phase, setPhase] = useState<DiagnosticsLoadPhase>(() =>
    tenantId.trim() ? "LOADING" : "EMPTY_SCOPE",
  );
  const [diagnostics, setDiagnostics] = useState<DiagnosticsReadResult | null>(null);
  const [diagnosticsCorrelationId, setDiagnosticsCorrelationId] = useState<string | null>(null);
  const [operations, setOperations] = useState<readonly OperationItem[]>([]);
  const [denied, setDenied] = useState<DeniedInfo | null>(null);
  const [lastError, setLastError] = useState<ApiError | null>(null);
  const [detail, setDetail] = useState<OperationDetailState | null>(null);

  const loadSeqRef = useRef(0);
  const detailSeqRef = useRef(0);

  // Keep volatile i18n/announcer references out of fetch effect dependencies so
  // locale switches or parent re-renders never trigger spurious re-fetches or
  // dismiss an open operation detail panel.
  const announceRef = useRef(announce);
  announceRef.current = announce;
  const copyRef = useRef(copy);
  copyRef.current = copy;
  const localeRef = useRef(activeLocale);
  localeRef.current = activeLocale;
  const loadingTextRef = useRef(i18n.t.a11y.loadingData);
  loadingTextRef.current = i18n.t.a11y.loadingData;

  const clearAllProjections = useCallback(() => {
    setDiagnostics(null);
    setDiagnosticsCorrelationId(null);
    setOperations([]);
    setDetail(null);
  }, []);

  const failClosedDenied = useCallback(
    (err: ApiError) => {
      detailSeqRef.current += 1;
      clearAllProjections();
      setLastError(null);
      setDenied({
        code: err.code,
        correlationId: err.correlation_id ?? null,
      });
      setPhase("DENIED");
      announceRef.current(copyRef.current.announcedDenied, "assertive");
    },
    [clearAllProjections],
  );

  const loadDiagnosticsAndOperations = useCallback(async () => {
    const seq = loadSeqRef.current + 1;
    loadSeqRef.current = seq;
    detailSeqRef.current += 1;

    const trimmedTenant = tenantId.trim();
    clearAllProjections();
    setDenied(null);
    setLastError(null);

    if (!trimmedTenant) {
      setPhase("EMPTY_SCOPE");
      return;
    }

    setPhase("LOADING");
    announceRef.current(loadingTextRef.current, "polite");

    try {
      // Strictly gate on live CR-10.diagnostics.read.v1 first so an unauthorized
      // actor never triggers or sees partial operation rows.
      const diagEnv = await readDiagnostics(trimmedTenant);
      if (loadSeqRef.current !== seq) {
        return;
      }

      const opsEnv = await listOperations(trimmedTenant);
      if (loadSeqRef.current !== seq) {
        return;
      }

      setDiagnostics(diagEnv.result);
      setDiagnosticsCorrelationId(diagEnv.correlation_id || opsEnv.correlation_id || null);
      setOperations(opsEnv.result.operations);
      setPhase("READY");
      announceRef.current(copyRef.current.announcedReady, "polite");
    } catch (rawErr: unknown) {
      if (loadSeqRef.current !== seq) {
        return;
      }
      const apiErr = toApiError(rawErr);
      if (isForbiddenError(apiErr)) {
        failClosedDenied(apiErr);
        return;
      }
      clearAllProjections();
      setLastError(apiErr);
      if (apiErr.offline || apiErr.code === "NETWORK_OFFLINE") {
        setPhase("OFFLINE_LIMITED");
      } else if (apiErr.unknown || apiErr.code === "UNKNOWN") {
        setPhase("UNKNOWN");
      } else {
        setPhase("ERROR");
      }
      announceRef.current(translateErrorCode(apiErr.code, localeRef.current), "assertive");
    }
  }, [clearAllProjections, failClosedDenied, tenantId]);

  useEffect(() => {
    void loadDiagnosticsAndOperations();
  }, [loadDiagnosticsAndOperations]);

  const handleInspectOperation = useCallback(
    async (operationId: string) => {
      const trimmedTenant = tenantId.trim();
      if (!trimmedTenant || !operationId.trim()) {
        return;
      }

      const seq = detailSeqRef.current + 1;
      detailSeqRef.current = seq;

      setDetail({
        operationId,
        loading: true,
        operation: null,
        diagnosticsOperation: null,
        diagnosticsCorrelationId: null,
        error: null,
      });

      try {
        const [opEnv, diagOpEnv] = await Promise.all([
          readOperation(trimmedTenant, operationId),
          readDiagnostics(trimmedTenant, operationId),
        ]);
        if (detailSeqRef.current !== seq) {
          return;
        }

        setDetail({
          operationId,
          loading: false,
          operation: opEnv.result,
          diagnosticsOperation: diagOpEnv.result.operation ?? null,
          diagnosticsCorrelationId: diagOpEnv.correlation_id || opEnv.correlation_id || null,
          error: null,
        });
        announceRef.current(copyRef.current.announcedDetailReady, "polite");
      } catch (rawErr: unknown) {
        if (detailSeqRef.current !== seq) {
          return;
        }
        const apiErr = toApiError(rawErr);
        if (isForbiddenError(apiErr)) {
          failClosedDenied(apiErr);
          return;
        }
        setDetail({
          operationId,
          loading: false,
          operation: null,
          diagnosticsOperation: null,
          diagnosticsCorrelationId: null,
          error: apiErr,
        });
        announceRef.current(translateErrorCode(apiErr.code, localeRef.current), "assertive");
      }
    },
    [failClosedDenied, tenantId],
  );

  const handleCloseDetail = useCallback(() => {
    detailSeqRef.current += 1;
    setDetail(null);
  }, []);

  const renderHeader = () => (
    <header className="card stack-sm" aria-labelledby="diagnostics-view-heading">
      <div className="row-between">
        <div className="stack-xs" style={{ minWidth: 0 }}>
          <h1
            id="diagnostics-view-heading"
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
          {phase === "READY" && (
            <>
              <StatusBadge tone="ok" label={copy.statusPermitted} testId="diagnostics-grant-badge" />
              <ReadyStateBadge />
            </>
          )}
          {phase === "DENIED" && (
            <StatusBadge tone="danger" label={copy.statusDenied} testId="diagnostics-denied-badge" />
          )}
        </div>
      </div>

      {tenantId.trim() && (
        <dl className="status-dl">
          <div className="status-dl-row">
            <dt>{copy.tenantScopeLabel}</dt>
            <dd>
              <code className="mono-id" data-testid="diagnostics-tenant-id">
                {tenantId}
              </code>
            </dd>
          </div>
          {phase === "READY" && (
            <div className="status-dl-row">
              <dt>{copy.correlationIdLabel}</dt>
              <dd>
                <code className="mono-id" data-testid="diagnostics-correlation-id">
                  {diagnosticsCorrelationId ?? "—"}
                </code>
              </dd>
            </div>
          )}
        </dl>
      )}

      <div className="row-wrap">
        <button
          type="button"
          className="btn btn-secondary touch-target"
          data-testid="diagnostics-refresh-btn"
          disabled={phase === "LOADING"}
          onClick={() => void loadDiagnosticsAndOperations()}
          style={{ minHeight: "44px", minWidth: "44px" }}
        >
          {copy.refreshBtn}
        </button>
        {onBackHome && (
          <button
            type="button"
            className="btn btn-ghost touch-target"
            data-testid="diagnostics-back-btn"
            onClick={onBackHome}
            style={{ minHeight: "44px", minWidth: "44px" }}
          >
            {copy.backHomeBtn}
          </button>
        )}
      </div>
    </header>
  );

  const renderOperationDetail = () => {
    if (!detail) {
      return null;
    }

    const activeOp: OperationItem | null = detail.operation ?? detail.diagnosticsOperation;

    return (
      <section
        className="card stack-sm"
        data-testid="diagnostics-op-detail"
        aria-labelledby="diagnostics-op-detail-heading"
        style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
      >
        <div className="row-between">
          <h2 id="diagnostics-op-detail-heading" style={{ margin: 0, fontSize: "1.05rem" }}>
            {copy.detailTitle}
          </h2>
          <div className="row-wrap">
            <button
              type="button"
              className="btn btn-secondary touch-target"
              data-testid="diagnostics-op-detail-refresh-btn"
              disabled={detail.loading}
              onClick={() => void handleInspectOperation(detail.operationId)}
              style={{ minHeight: "44px", minWidth: "44px" }}
            >
              {copy.detailRefreshBtn}
            </button>
            <button
              type="button"
              className="btn btn-ghost touch-target"
              data-testid="diagnostics-op-detail-close-btn"
              onClick={handleCloseDetail}
              style={{ minHeight: "44px", minWidth: "44px" }}
            >
              {copy.detailCloseBtn}
            </button>
          </div>
        </div>

        {detail.loading && (
          <LoadingState compact message={copy.detailLoading} testId="diagnostics-op-detail-loading" />
        )}

        {!detail.loading && detail.error && (
          <ErrorState
            code={detail.error.code}
            correlationId={detail.error.correlation_id}
            retryable={detail.error.retryable || detail.error.httpStatus !== 404}
            onRetry={() => void handleInspectOperation(detail.operationId)}
            testId="diagnostics-op-detail-error"
          />
        )}

        {!detail.loading && !detail.error && activeOp && (
          <div className="stack-sm" style={{ minWidth: 0 }}>
            {isUnknownExternalState(activeOp.external_state) && (
              <div
                className="card-subtle state-panel state-panel--warn stack-xs"
                role="status"
                data-testid="diagnostics-op-detail-unknown-warning"
              >
                <div className="row-wrap">
                  <StatusBadge
                    tone="warn"
                    icon="?"
                    label={copy.externalUnknownBadge}
                    testId="diagnostics-op-detail-external-unknown-badge"
                  />
                </div>
                <p className="text-sm" style={{ margin: 0 }}>
                  {copy.unknownExternalHint}
                </p>
              </div>
            )}

            <dl className="status-dl">
              <div className="status-dl-row">
                <dt>{copy.detailOperationIdLabel}</dt>
                <dd>
                  <code className="mono-id" data-testid="diagnostics-op-detail-id">
                    {activeOp.operation_id}
                  </code>
                </dd>
              </div>
              <div className="status-dl-row">
                <dt>{copy.detailCommandIdLabel}</dt>
                <dd>
                  <code className="mono-id" data-testid="diagnostics-op-detail-command">
                    {activeOp.command_id}
                  </code>
                </dd>
              </div>
              <div className="status-dl-row">
                <dt>{copy.detailStateLabel}</dt>
                <dd>
                  <StatusBadge
                    tone={stateTone(activeOp.state)}
                    label={activeOp.state}
                    testId="diagnostics-op-detail-state"
                  />
                </dd>
              </div>
              <div className="status-dl-row">
                <dt>{copy.detailLocalStateLabel}</dt>
                <dd>
                  <StatusBadge
                    tone={stateTone(activeOp.local_state)}
                    label={activeOp.local_state}
                    testId="diagnostics-op-detail-local-state"
                  />
                </dd>
              </div>
              <div className="status-dl-row">
                <dt>{copy.detailExternalStateLabel}</dt>
                <dd>
                  <StatusBadge
                    tone={stateTone(activeOp.external_state)}
                    icon={isUnknownExternalState(activeOp.external_state) ? "?" : undefined}
                    label={activeOp.external_state}
                    testId="diagnostics-op-detail-external-state"
                  />
                </dd>
              </div>
              <div className="status-dl-row">
                <dt>{copy.detailLastObservationLabel}</dt>
                <dd data-testid="diagnostics-op-detail-observation">
                  {activeOp.last_confirmed_observation && activeOp.last_confirmed_observation.trim()
                    ? activeOp.last_confirmed_observation
                    : copy.noConfirmedObservation}
                </dd>
              </div>
              <div className="status-dl-row">
                <dt>{copy.detailScopedReasonLabel}</dt>
                <dd data-testid="diagnostics-op-detail-reason">{activeOp.scoped_reason}</dd>
              </div>
              {activeOp.reason_code && (
                <div className="status-dl-row">
                  <dt>{copy.detailReasonCodeLabel}</dt>
                  <dd>
                    <code className="mono-id" data-testid="diagnostics-op-detail-reason-code">
                      {activeOp.reason_code}
                    </code>
                  </dd>
                </div>
              )}
              <div className="status-dl-row">
                <dt>{copy.detailCorrelationIdLabel}</dt>
                <dd>
                  <code className="mono-id" data-testid="diagnostics-op-detail-correlation-id">
                    {activeOp.correlation_id}
                  </code>
                </dd>
              </div>
              {detail.diagnosticsCorrelationId && (
                <div className="status-dl-row">
                  <dt>{copy.detailDiagnosticsCorrLabel}</dt>
                  <dd>
                    <code className="mono-id" data-testid="diagnostics-op-detail-diag-corr">
                      {detail.diagnosticsCorrelationId}
                    </code>
                  </dd>
                </div>
              )}
              <div className="status-dl-row">
                <dt>{copy.detailObservedAtLabel}</dt>
                <dd data-testid="diagnostics-op-detail-observed-at">
                  {formatUtcDateTime(activeOp.observed_at, activeLocale)}
                </dd>
              </div>
            </dl>
          </div>
        )}
      </section>
    );
  };

  return (
    <section
      className="stack-md"
      data-testid="diagnostics-view"
      aria-labelledby="diagnostics-view-heading"
      style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
    >
      {renderHeader()}

      {phase === "EMPTY_SCOPE" && (
        <EmptyState
          title={copy.noTenantTitle}
          message={copy.noTenantBody}
          testId="diagnostics-empty-scope"
        />
      )}

      {phase === "LOADING" && (
        <LoadingState detail={i18n.t.a11y.loadingData} testId="diagnostics-loading" />
      )}

      {phase === "DENIED" && denied && (
        <section
          className="card state-panel state-panel--danger stack-sm"
          data-testid="diagnostics-denied"
          role="alert"
          aria-live="assertive"
          style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
        >
          <div className="row-between">
            <h2 style={{ margin: 0, fontSize: "1.05rem" }}>{copy.deniedTitle}</h2>
            <StatusBadge tone="danger" label={denied.code || "FORBIDDEN"} />
          </div>
          <p style={{ margin: 0, fontWeight: 500 }}>{copy.deniedBody}</p>
          <p className="text-muted text-sm" style={{ margin: 0 }}>
            {copy.deniedCapabilityHint}
          </p>
          <p className="card-subtle text-xs text-muted" style={{ margin: 0 }}>
            {copy.deniedZeroLeakNote}
          </p>
          <dl className="status-dl">
            <div className="status-dl-row">
              <dt>{copy.correlationIdLabel}</dt>
              <dd>
                <code className="mono-id" data-testid="diagnostics-correlation-id">
                  {denied.correlationId ?? "—"}
                </code>
              </dd>
            </div>
          </dl>
        </section>
      )}

      {phase === "OFFLINE_LIMITED" && (
        <OfflineLimitedBanner
          scopeLabel={tenantId}
          onRetry={() => void loadDiagnosticsAndOperations()}
          testId="diagnostics-offline"
        />
      )}

      {phase === "UNKNOWN" && (
        <UnknownOutcomeBanner
          operationLabel={copy.title}
          correlationId={lastError?.correlation_id}
          onCheckState={() => void loadDiagnosticsAndOperations()}
          testId="diagnostics-unknown"
        />
      )}

      {phase === "ERROR" && lastError && (
        <ErrorState
          code={lastError.code}
          correlationId={lastError.correlation_id}
          retryable={true}
          onRetry={() => void loadDiagnosticsAndOperations()}
          testId="diagnostics-error"
        />
      )}

      {phase === "READY" && diagnostics && (
        <>
          <aside
            className="card-subtle stack-xs"
            data-testid="diagnostics-boundary-note"
            style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
          >
            <p style={{ margin: 0, fontWeight: 600 }} className="text-sm">
              {copy.boundaryNoticeTitle}
            </p>
            <p className="text-muted text-xs" style={{ margin: 0 }}>
              {copy.boundaryNoticeBody}
            </p>
          </aside>

          <section
            className="card stack-sm"
            data-testid="diagnostics-entries-section"
            aria-labelledby="diagnostics-entries-heading"
            style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
          >
            <div className="row-between">
              <h2 id="diagnostics-entries-heading" style={{ margin: 0, fontSize: "1.05rem" }}>
                {copy.entriesSectionTitle}
              </h2>
              <StatusBadge
                tone={stateTone(diagnostics.status)}
                label={diagnostics.status}
                testId="diagnostics-status-badge"
              />
            </div>

            {diagnostics.diagnostic_entries.length === 0 ? (
              <p className="text-muted text-sm" style={{ margin: 0 }}>
                {copy.entriesEmpty}
              </p>
            ) : (
              <ul
                className="stack-sm"
                style={{ listStyle: "none", margin: 0, padding: 0, minWidth: 0 }}
              >
                {diagnostics.diagnostic_entries.map((entry: DiagnosticEntryItem) => (
                  <li
                    key={entry.entry_id}
                    className="card-subtle stack-xs"
                    data-testid={`diagnostics-entry-${entry.entry_id}`}
                    style={{ minWidth: 0 }}
                  >
                    <div className="row-between">
                      <code className="mono-id">{entry.entry_id}</code>
                      <StatusBadge tone={stateTone(entry.state)} label={entry.state} />
                    </div>
                    <p className="text-sm" style={{ margin: 0 }}>
                      {entry.safe_summary}
                    </p>
                    <div className="row-wrap text-xs text-muted">
                      <span>
                        {copy.entryCategoryLabel}: {entry.category}
                      </span>
                      <span>
                        {copy.entryRecordedAtLabel}: {formatUtcDateTime(entry.recorded_at, activeLocale)}
                      </span>
                    </div>
                  </li>
                ))}
              </ul>
            )}
          </section>

          <section
            className="card stack-sm"
            data-testid="diagnostics-operations-list"
            aria-labelledby="diagnostics-operations-heading"
            style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
          >
            <div className="row-between">
              <h2 id="diagnostics-operations-heading" style={{ margin: 0, fontSize: "1.05rem" }}>
                {copy.operationsSectionTitle}
              </h2>
              <StatusBadge
                tone={operations.length > 0 ? "info" : "neutral"}
                label={String(operations.length)}
                testId="diagnostics-operations-count"
              />
            </div>

            {operations.length === 0 ? (
              <EmptyState
                title={copy.operationsEmptyTitle}
                message={copy.operationsEmptyBody}
                actionLabel={copy.refreshBtn}
                onAction={() => void loadDiagnosticsAndOperations()}
                actionTestId="diagnostics-empty-refresh-btn"
                testId="diagnostics-operations-empty"
              />
            ) : (
              <>
                <p className="text-muted text-sm" style={{ margin: 0 }}>
                  {copy.operationsHint}
                </p>

                <ul
                  className="stack-sm"
                  style={{ listStyle: "none", margin: 0, padding: 0, minWidth: 0 }}
                >
                  {operations.map((op: OperationItem) => {
                    const isSelected = detail?.operationId === op.operation_id;
                    const unknownExternal = isUnknownExternalState(op.external_state);
                    return (
                      <li key={op.operation_id} style={{ minWidth: 0 }}>
                        <button
                          type="button"
                          className="card-subtle stack-xs touch-target"
                          data-testid={`diagnostics-op-row-${op.operation_id}`}
                          aria-pressed={isSelected}
                          onClick={() => void handleInspectOperation(op.operation_id)}
                          style={{
                            width: "100%",
                            maxWidth: "100%",
                            minHeight: "44px",
                            minWidth: 0,
                            textAlign: "left",
                            cursor: "pointer",
                            color: "inherit",
                            font: "inherit",
                            borderColor: isSelected
                              ? "var(--accent-primary, #0F766E)"
                              : undefined,
                            borderWidth: isSelected ? "2px" : "1px",
                            boxSizing: "border-box",
                          }}
                        >
                          <div className="row-between" style={{ width: "100%" }}>
                            <code className="mono-id">{op.operation_id}</code>
                            <div className="row-wrap">
                              <StatusBadge tone={stateTone(op.state)} label={op.state} />
                              <StatusBadge
                                tone={stateTone(op.local_state)}
                                label={`${copy.localPrefix}: ${op.local_state}`}
                              />
                              <StatusBadge
                                tone={stateTone(op.external_state)}
                                icon={unknownExternal ? "?" : undefined}
                                label={externalStateBadgeLabel(op.external_state, copy)}
                                testId={`diagnostics-op-external-state-${op.operation_id}`}
                              />
                            </div>
                          </div>

                          <div className="row-between" style={{ width: "100%" }}>
                            <code className="mono-id">{op.command_id}</code>
                            <span className="text-xs text-muted">
                              {isSelected ? copy.inspectingBtn : copy.inspectBtn}
                            </span>
                          </div>

                          <p className="text-sm" style={{ margin: 0 }}>
                            {op.scoped_reason}
                          </p>

                          <div className="row-wrap text-xs text-muted">
                            <span>
                              {copy.detailLastObservationLabel}:{" "}
                              {op.last_confirmed_observation &&
                              op.last_confirmed_observation.trim()
                                ? op.last_confirmed_observation
                                : copy.noConfirmedObservation}
                            </span>
                            <span>
                              {copy.correlationIdLabel}:{" "}
                              <code className="mono-id">{op.correlation_id}</code>
                            </span>
                            <span>
                              {copy.detailObservedAtLabel}:{" "}
                              {formatUtcDateTime(op.observed_at, activeLocale)}
                            </span>
                          </div>
                        </button>
                      </li>
                    );
                  })}
                </ul>
              </>
            )}
          </section>

          {renderOperationDetail()}
        </>
      )}
    </section>
  );
}

export default DiagnosticsView;
