import { useSession } from "../state/sessionContext";
import {
  useCallback,
  useEffect,
  useMemo,
  useState,
  type FormEvent,
} from "react";
import { isApiError, newRequestId } from "../api/client";
import {
  intakeCustody,
  readCustodyStatus,
  readResources,
} from "../api/management";
import type {
  ApiError,
  CustodyIntakeResult,
  CustodyReceiptStatusItem,
  ManagedResourceItem,
} from "../api/types";
import { useI18n } from "../i18n";
import { StatusBadge, type StatusTone } from "../components/StatusBadge";
import { StepUpPanel, type StepUpReadyPayload } from "../components/StepUpPanel";
import {
  EmptyState,
  ErrorState,
  LoadingState,
  OfflineLimitedBanner,
  UnknownOutcomeBanner,
} from "../components/StateViews";
import { useLiveAnnouncer } from "../components/LiveAnnouncer";

export interface CustodyPanelProps {
  readonly openConnection?: () => void;
  readonly tenantId: string;
  readonly resourceId?: string | null;
  readonly controlEvidenceId?: string | null;
  readonly bindingId?: string | null;
  readonly expectedBindingVersion?: number;
  readonly expectedCredentialEpoch?: number;
  readonly onReceiptStored?: (receipt: CustodyReceiptStatusItem) => void;
  readonly onAuthorityRefresh?: () => Promise<void> | void;
}

type CustodyPurpose = "STAGE" | "ROTATE";
type LoadPhase = "LOADING" | "READY" | "ERROR" | "OFFLINE_LIMITED" | "UNKNOWN";

interface CustodyCopy {
  readonly title: string;
  readonly subtitle: string;
  readonly boundaryBadge: string;
  readonly boundaryTitle: string;
  readonly boundaryBody: string;
  readonly writeOnlyNotice: string;
  readonly formTitle: string;
  readonly resourceLabel: string;
  readonly noResourceNotice: string;
  readonly purposeLabel: string;
  readonly purposeStage: string;
  readonly purposeRotate: string;
  readonly tokenLabel: string;
  readonly tokenPlaceholder: string;
  readonly tokenHint: string;
  readonly submitBtn: string;
  readonly submittingBtn: string;
  readonly stepUpRequiredHint: string;
  readonly storedSuccessTitle: string;
  readonly storedSuccessBody: string;
  readonly readbackTitle: string;
  readonly readbackSubtitle: string;
  readonly refreshBtn: string;
  readonly emptyTitle: string;
  readonly emptyMessage: string;
  readonly receiptIdLabel: string;
  readonly botIdentityLabel: string;
  readonly botIdLabel: string;
  readonly purposeFieldLabel: string;
  readonly receiptStateLabel: string;
  readonly credentialVersionLabel: string;
  readonly expiresAtLabel: string;
  readonly readinessLabel: string;
  readonly usableYes: string;
  readonly usableNo: string;
  readonly statusStored: string;
  readonly statusVerified: string;
  readonly statusReady: string;
  readonly intakeOperationLabel: string;
}

const COPY: Record<"ru" | "en", CustodyCopy> = {
  ru: {
    title: "Хранение токена бота",
    subtitle:
      "Тестовый токен передаётся в защищённое хранилище и не возвращается в ответах.",
    boundaryBadge: "Тестовый режим",
    boundaryTitle: "Реальные токены Telegram строго запрещены",
    boundaryBody:
      "Используйте только учебное значение из тестового набора. Оно не подтверждает права владельца.",
    writeOnlyNotice:
      "Не отправляйте токены в чат или поддержку.",
    formTitle: "Передать тестовый токен",
    resourceLabel: "Целевой ресурс проекта",
    noResourceNotice:
      "Сначала зарегистрируйте ресурс проекта, чтобы привязать квитанцию хранения к ресурсу.",
    purposeLabel: "Назначение учётных данных",
    purposeStage: "Подготовка привязки",
    purposeRotate: "Замена токена активного бота",
    tokenLabel: "Тестовый токен",
    tokenPlaceholder: "synthetic-test-credential",
    tokenHint:
      "Поле маскировано и автоматически очищается при отправке независимо от результата.",
    submitBtn: "Сохранить в защищённом хранилище",
    submittingBtn: "Сохранение в хранилище…",
    stepUpRequiredHint:
      "Сначала подтвердите действие.",
    storedSuccessTitle: "Квитанция хранения создана на сервере",
    storedSuccessBody:
      "Секрет запечатан на стороне сервера; поле ввода очищено. Ниже отображается только безопасная метаинформация квитанции.",
    readbackTitle: "Квитанции",
    readbackSubtitle:
      "Квитанция подтверждает сохранение токена. Права бота проверяются отдельно.",
    refreshBtn: "Обновить статус",
    emptyTitle: "Квитанций хранения пока нет",
    emptyMessage:
      "Для этого проекта ещё не создано ни одной квитанции хранения учётных данных.",
    receiptIdLabel: "ID квитанции",
    botIdentityLabel: "Идентичность бота",
    botIdLabel: "ID бота",
    purposeFieldLabel: "Назначение",
    receiptStateLabel: "Состояние",
    credentialVersionLabel: "Версия учётных данных",
    expiresAtLabel: "Действует до",
    readinessLabel: "Готовность",
    usableYes: "Пригодна к использованию",
    usableNo: "Непригодна",
    statusStored: "СОХРАНЕНО",
    statusVerified: "ПРОВЕРЕНО",
    statusReady: "ГОТОВО",
    intakeOperationLabel: "Передача учётных данных в Custody",
  },
  en: {
    title: "Credential Intake & Secret Custody (BYOB Custody)",
    subtitle:
      "Submit a synthetic test bot credential into server-side sealed custody. Raw credentials are write-only and never returned in readback responses.",
    boundaryBadge: "SYNTHETIC CONTOUR ONLY",
    boundaryTitle: "Real Telegram bot tokens are strictly forbidden",
    boundaryBody:
      "This functional test contour accepts only synthetic DEV26 / DEV14 test fixtures. Real Telegram bot token formats are rejected by the server. Bot token possession never establishes owner identity.",
    writeOnlyNotice:
      "The raw token input is cleared immediately on submission and is never stored or echoed in DOM, localStorage, sessionStorage, URLs, error payloads, custody status DTOs, or verified-resource readbacks.",
    formTitle: "Submit Synthetic Credential to Custody",
    resourceLabel: "Target Project Resource",
    noResourceNotice:
      "Register a project resource first before sealing a custody receipt.",
    purposeLabel: "Credential Purpose",
    purposeStage: "STAGE — initial bot binding preparation",
    purposeRotate: "ROTATE — replacement credential for active bot",
    tokenLabel: "Synthetic Credential (write-only)",
    tokenPlaceholder: "synthetic-test-credential",
    tokenHint:
      "Masked write-only input; cleared immediately on submit regardless of success or error.",
    submitBtn: "Store in Sealed Custody",
    submittingBtn: "Sealing in Custody…",
    stepUpRequiredHint:
      "Complete server Step-Up verification above before submitting credentials.",
    storedSuccessTitle: "Custody receipt stored on server",
    storedSuccessBody:
      "Credential sealed server-side and input cleared. Only safe redacted receipt metadata is displayed below.",
    readbackTitle: "Sealed Custody Receipts (Redacted Readback)",
    readbackSubtitle:
      "Raw tokens are strictly write-only and are never returned by custody status DTOs or verified-resource readbacks.",
    refreshBtn: "Refresh Status",
    emptyTitle: "No custody receipts yet",
    emptyMessage:
      "No sealed credential custody receipts have been recorded for this project yet.",
    receiptIdLabel: "Receipt ID",
    botIdentityLabel: "Bot Identity",
    botIdLabel: "Bot ID",
    purposeFieldLabel: "Purpose",
    receiptStateLabel: "State",
    credentialVersionLabel: "Credential Version",
    expiresAtLabel: "Expires At",
    readinessLabel: "Readiness",
    usableYes: "Usable",
    usableNo: "Not usable",
    statusStored: "STORED",
    statusVerified: "VERIFIED",
    statusReady: "READY",
    intakeOperationLabel: "Custody Credential Intake",
  },
};

function receiptTone(receipt: CustodyReceiptStatusItem): StatusTone {
  const st = receipt.receipt_state.toUpperCase();
  if (receipt.receipt_usable && (st === "STORED" || receipt.readiness.toUpperCase() === "READY")) {
    return "ok";
  }
  if (st === "EXPIRED" || st === "REVOKED" || st === "FAILED") {
    return "danger";
  }
  return "warn";
}

function receiptBadgeLabel(receipt: CustodyReceiptStatusItem, copy: CustodyCopy): string {
  const rs =
    receipt.receipt_state.toUpperCase() === "STORED"
      ? copy.statusStored
      : receipt.receipt_state;
  const st =
    receipt.state.toUpperCase() === "VERIFIED"
      ? copy.statusVerified
      : receipt.state;
  const rd =
    receipt.readiness.toUpperCase() === "READY"
      ? copy.statusReady
      : receipt.readiness;
  return `${rs} / ${st} (${rd})`;
}

function shouldResetStepUp(code: string): boolean {
  const upper = code.toUpperCase();
  return (
    upper === "STEP_UP_REQUIRED" ||
    upper === "STEP_UP_EXPIRED" ||
    upper === "PROOF_BOUND_TO_OTHER_OPERATION" ||
    upper === "CHALLENGE_EXPIRED"
  );
}

/**
 * DEV-26 Stream 4: Credential Intake & Secret Custody panel (`FC-BYOB-CUSTODY`).
 *
 * Security invariants:
 * - Write-only `<input type="password" autoComplete="off" />` cleared immediately
 *   on submit regardless of outcome.
 * - Zero raw tokens ever retained in React state, DOM, errors, URLs,
 *   `localStorage`, `sessionStorage`, or `console.*`.
 * - Readback renders strictly safe redacted receipt metadata from
 *   `CR-01.custody.status.v1`.
 */
export function CustodyPanel({
  openConnection,
  tenantId,
  resourceId = null,
  controlEvidenceId = null,
  bindingId = null,
  expectedBindingVersion = 1,
  expectedCredentialEpoch = 1,
  onReceiptStored,
  onAuthorityRefresh,
}: CustodyPanelProps) {
  const { locale, formatUtcDateTime, translateErrorCode } = useI18n();
  const { announce } = useLiveAnnouncer();
  const copy = COPY[locale];
  const { runtimeEnvironment } = useSession();
  const synthetic = runtimeEnvironment === "synthetic";
  const pilot = runtimeEnvironment === "pilot";
  const ru = locale === "ru";

  const [loadPhase, setLoadPhase] = useState<LoadPhase>("LOADING");
  const [receipts, setReceipts] = useState<readonly CustodyReceiptStatusItem[]>([]);
  const [resources, setResources] = useState<readonly ManagedResourceItem[]>([]);
  const [selectedResourceId, setSelectedResourceId] = useState<string>(resourceId ?? "");
  const [loadError, setLoadError] = useState<ApiError | null>(null);

  const [purpose, setPurpose] = useState<CustodyPurpose>("STAGE");
  const [token, setToken] = useState<string>("");
  const [stepUp, setStepUp] = useState<StepUpReadyPayload | null>(null);
  const [stepUpKey, setStepUpKey] = useState<number>(0);

  const [submitting, setSubmitting] = useState<boolean>(false);
  const [submitError, setSubmitError] = useState<ApiError | null>(null);
  const [submitUnknownCorrId, setSubmitUnknownCorrId] = useState<string | null>(null);
  const [submitOffline, setSubmitOffline] = useState<boolean>(false);
  const [lastStored, setLastStored] = useState<CustodyIntakeResult | null>(null);

  // Keep selected resource synchronized if parent provides an explicit resourceId.
  useEffect(() => {
    if (resourceId && resourceId.trim().length > 0) {
      setSelectedResourceId(resourceId.trim());
    }
  }, [resourceId]);

  const loadStatus = useCallback(async () => {
    setLoadPhase("LOADING");
    setLoadError(null);
    try {
      const [statusEnv, resEnv] = await Promise.all([
        readCustodyStatus(tenantId),
        readResources(tenantId).catch(() => null),
      ]);
      setReceipts(statusEnv.result.receipts);
      if (resEnv && resEnv.result.items.length > 0) {
        setResources(resEnv.result.items);
        setSelectedResourceId((prev) => {
          if (prev && resEnv.result.items.some((item) => item.resource_id === prev)) {
            return prev;
          }
          if (resourceId && resEnv.result.items.some((item) => item.resource_id === resourceId)) {
            return resourceId;
          }
          const verified = resEnv.result.items.find((item) => item.state === "VERIFIED");
          return verified?.resource_id ?? resEnv.result.items[0].resource_id;
        });
      } else {
        setResources([]);
      }
      setLoadPhase("READY");
    } catch (rawErr: unknown) {
      if (isApiError(rawErr)) {
        setLoadError(rawErr);
        if (rawErr.unknown) {
          setLoadPhase("UNKNOWN");
        } else if (rawErr.offline) {
          setLoadPhase("OFFLINE_LIMITED");
        } else {
          setLoadPhase("ERROR");
        }
      } else {
        setLoadError({ code: "TEMPORARILY_UNAVAILABLE", retryable: true });
        setLoadPhase("ERROR");
      }
    }
  }, [resourceId, tenantId]);

  useEffect(() => {
    setStepUp(null);
    setStepUpKey((k) => k + 1);
    setLastStored(null);
    setSubmitError(null);
    setSubmitUnknownCorrId(null);
    setSubmitOffline(false);
    setToken("");
  }, [tenantId]);

  useEffect(() => {
    void loadStatus();
  }, [loadStatus]);

  const resolvedResource = useMemo(() => {
    const id = selectedResourceId || resourceId || "";
    if (!id) {
      return resources[0] ?? null;
    }
    return resources.find((r) => r.resource_id === id) ?? null;
  }, [resourceId, resources, selectedResourceId]);

  const resolvedResourceId =
    selectedResourceId.trim() ||
    (resourceId ?? "").trim() ||
    resolvedResource?.resource_id ||
    "";

  const handleStepUpReady = useCallback((payload: StepUpReadyPayload) => {
    setStepUp(payload);
    setSubmitError(null);
    setSubmitUnknownCorrId(null);
    setSubmitOffline(false);
  }, []);

  const handleSubmit = async (ev: FormEvent<HTMLFormElement>) => {
    ev.preventDefault();
    const rawToken = token.trim();
    // CRITICAL SECURITY INVARIANT: Clear React token input state IMMEDIATELY
    // on submit regardless of validation, network, success, or error path.
    setToken("");

    if (!synthetic || submitting || !stepUp || rawToken.length === 0 || !resolvedResourceId) {
      return;
    }

    setSubmitting(true);
    setSubmitError(null);
    setSubmitUnknownCorrId(null);
    setSubmitOffline(false);
    setLastStored(null);

    const resolvedEvidenceId =
      (controlEvidenceId && controlEvidenceId.trim()) ||
      resolvedResource?.evidence_id ||
      "ev-pending-stage";
    const resolvedBindingId =
      (bindingId && bindingId.trim()) ||
      (purpose === "ROTATE" ? "bind-rotate-target" : "bind-pending-stage");
    const safeBindingVersion =
      Number.isFinite(expectedBindingVersion) && expectedBindingVersion >= 1
        ? Math.floor(expectedBindingVersion)
        : 1;
    const safeCredentialEpoch =
      Number.isFinite(expectedCredentialEpoch) && expectedCredentialEpoch >= 1
        ? Math.floor(expectedCredentialEpoch)
        : 1;

    try {
      const env = await intakeCustody({
        tenant_id: tenantId,
        resource_id: resolvedResourceId,
        intent_id: stepUp.intentId || newRequestId("cust-intent"),
        control_evidence_id: resolvedEvidenceId,
        expected_binding_version: safeBindingVersion,
        token: rawToken,
        purpose,
        binding_id: resolvedBindingId,
        expected_credential_epoch: safeCredentialEpoch,
        proof_id: stepUp.proofId,
      });

      const outcome = env.result;
      setLastStored(outcome);
      // Single-use proof was consumed by the server; reset Step-Up cleanly for next intake.
      setStepUp(null);
      setStepUpKey((k) => k + 1);
      announce(copy.storedSuccessTitle, "polite");

      let storedItem: CustodyReceiptStatusItem = {
        custody_receipt_id: outcome.custody_receipt_id,
        intake_request_id: outcome.intake_request_id,
        resource_id: resolvedResourceId,
        binding_id: resolvedBindingId,
        purpose,
        bot_id: outcome.bot_id,
        bot_identity: outcome.bot_identity,
        credential_version: outcome.credential_version,
        receipt_version: outcome.receipt_version,
        receipt_state: outcome.receipt_state,
        state: outcome.state,
        readiness: outcome.readiness,
        receipt_usable: outcome.receipt_usable,
        expires_at: outcome.expires_at,
      };

      try {
        const refreshed = await readCustodyStatus(tenantId);
        setReceipts(refreshed.result.receipts);
        setLoadPhase("READY");
        const matched = refreshed.result.receipts.find(
          (item) => item.custody_receipt_id === outcome.custody_receipt_id,
        );
        if (matched) {
          storedItem = matched;
        }
      } catch {
        setReceipts((prev) => [storedItem, ...prev]);
      }

      onReceiptStored?.(storedItem);
      await onAuthorityRefresh?.();
    } catch (rawErr: unknown) {
      if (isApiError(rawErr)) {
        if (rawErr.unknown) {
          setSubmitUnknownCorrId(rawErr.correlation_id ?? null);
          setStepUp(null);
          setStepUpKey((k) => k + 1);
        } else if (rawErr.offline) {
          setSubmitOffline(true);
        } else {
          setSubmitError(rawErr);
          if (shouldResetStepUp(rawErr.code)) {
            setStepUp(null);
            setStepUpKey((k) => k + 1);
          }
        }
      } else {
        setSubmitError({ code: "TEMPORARILY_UNAVAILABLE", retryable: true });
      }
    } finally {
      setToken("");
      setSubmitting(false);
    }
  };

  return (
    <section
      className="stack-md"
      data-testid="custody-panel"
      data-s3-surface=""
      aria-labelledby="custody-panel-heading"
    >
      {!synthetic ? (
        <div className="card stack-sm" data-testid="custody-mode">
          <h2 id="custody-panel-heading">
            {pilot ? (ru ? "Подключение через Telegram" : "Telegram connection")
              : (ru ? "Режим подключения не определён" : "Connection mode unavailable")}
          </h2>
          <p role="note">
            {pilot ? (ru ? "В этом режиме бот подключается к Telegram. Передавайте токен только в мастере подключения. Не отправляйте его в чат или поддержку."
              : "This mode connects to Telegram. Use only the connection wizard for your token. Never send it in chat or support.")
              : (ru ? "Не вводите токен. Обновите данные проекта." : "Do not enter a token. Refresh the project.")}
          </p>
          {pilot && (openConnection
            ? <button className="btn btn-primary" type="button" onClick={openConnection}>
                {ru ? "Перейти к подключению" : "Open connection wizard"}
              </button>
            : <p>{ru ? "Откройте «Боты и группы» с правами владельца проекта." : "Open Bots and groups as the project owner."}</p>)}
        </div>
      ) : <>
      <div className="card stack-sm">
        <div className="row-between">
          <h2 id="custody-panel-heading" style={{ margin: 0, fontSize: "1.125rem" }}>
            {copy.title}
          </h2>
          <StatusBadge
            tone="warn"
            icon="!"
            label={copy.boundaryBadge}
            testId="custody-synthetic-badge"
          />
        </div>
        <p className="text-muted text-sm" style={{ margin: 0 }}>
          {copy.subtitle}
        </p>

        <div
          className="card-subtle state-panel--warn stack-xs"
          role="note"
          data-testid="custody-synthetic-boundary"
        >
          <strong className="text-sm">{copy.boundaryTitle}</strong>
          <p className="text-xs text-muted" style={{ margin: 0 }}>
            {copy.boundaryBody}
          </p>
          <p className="text-xs text-muted" style={{ margin: 0 }}>
            {copy.writeOnlyNotice}
          </p>
        </div>
      </div>

      <form
        className="card stack-sm"
        autoComplete="off"
        onSubmit={(ev) => void handleSubmit(ev)}
        noValidate
      >
        <h3 style={{ margin: 0, fontSize: "1rem" }}>{copy.formTitle}</h3>

        {resources.length > 0 ? (
          <div>
            <label htmlFor="custody-resource-select" className="field-label">
              {copy.resourceLabel}
            </label>
            <select
              id="custody-resource-select"
              className="field-select"
              data-testid="custody-resource-select"
              value={resolvedResourceId}
              disabled={submitting}
              onChange={(ev) => setSelectedResourceId(ev.target.value)}
            >
              {resources.map((res) => (
                <option key={res.resource_id} value={res.resource_id}>
                  {res.name} ({res.resource_id})
                </option>
              ))}
            </select>
          </div>
        ) : !resolvedResourceId ? (
          <div className="card-subtle state-panel--warn text-xs" role="status">
            {copy.noResourceNotice}
          </div>
        ) : null}

        <div>
          <label htmlFor="custody-purpose-select" className="field-label">
            {copy.purposeLabel}
          </label>
          <select
            id="custody-purpose-select"
            className="field-select"
            data-testid="custody-purpose-select"
            value={purpose}
            disabled={submitting}
            onChange={(ev) =>
              setPurpose(ev.target.value === "ROTATE" ? "ROTATE" : "STAGE")
            }
          >
            <option value="STAGE">{copy.purposeStage}</option>
            <option value="ROTATE">{copy.purposeRotate}</option>
          </select>
        </div>

        <div>
          <label htmlFor="custody-token-input" className="field-label">
            {copy.tokenLabel}
          </label>
          <input
            id="custody-token-input"
            type="password"
            name="synthetic_custody_credential"
            autoComplete="off"
            autoCapitalize="none"
            autoCorrect="off"
            spellCheck={false}
            className="field-input"
            data-testid="custody-token-input"
            placeholder={copy.tokenPlaceholder}
            value={token}
            disabled={submitting}
            onChange={(ev) => setToken(ev.target.value)}
          />
          <p className="text-xs text-muted" style={{ margin: "4px 0 0" }}>
            {copy.tokenHint}
          </p>
        </div>

        <StepUpPanel
          key={stepUpKey}
          scope={{ kind: "TENANT", tenant_id: tenantId }}
          intentCommandId="CR-01.custody.intake.v1"
          intentTargetId={resolvedResourceId || undefined}
          testIdPrefix="custody-stepup"
          disabled={submitting}
          onReady={handleStepUpReady}
        />

        {!stepUp && (
          <p className="text-xs text-muted" style={{ margin: 0 }}>
            {copy.stepUpRequiredHint}
          </p>
        )}

        <div className="row-wrap">
          <button
            type="submit"
            className="btn btn-primary touch-target"
            data-testid="custody-submit-btn"
            disabled={
              submitting ||
              !stepUp ||
              token.trim().length === 0 ||
              resolvedResourceId.length === 0
            }
          >
            {submitting ? copy.submittingBtn : copy.submitBtn}
          </button>
        </div>

        {lastStored && (
          <div
            className="card-subtle state-panel--ok stack-xs"
            role="status"
            aria-live="polite"
            data-testid="custody-intake-success"
          >
            <strong className="text-sm">{copy.storedSuccessTitle}</strong>
            <p className="text-xs text-muted" style={{ margin: 0 }}>
              {copy.storedSuccessBody}
            </p>
            <div className="row-wrap text-xs">
              <span className="text-muted">{copy.receiptIdLabel}:</span>
              <code className="mono-id">{lastStored.custody_receipt_id}</code>
              <span className="text-muted">{copy.botIdentityLabel}:</span>
              <code className="mono-id">{lastStored.bot_identity}</code>
            </div>
          </div>
        )}

        {submitOffline && (
          <OfflineLimitedBanner
            onRetry={() => void loadStatus()}
            testId="custody-submit-offline"
          />
        )}

        {submitUnknownCorrId !== null && (
          <UnknownOutcomeBanner
            operationLabel={copy.intakeOperationLabel}
            correlationId={submitUnknownCorrId || null}
            onCheckState={() => void loadStatus()}
            checkLabel={copy.refreshBtn}
            testId="custody-submit-unknown"
          />
        )}

        {submitError && (
          <ErrorState
            code={submitError.code}
            message={translateErrorCode(submitError.code)}
            correlationId={submitError.correlation_id ?? null}
            retryable={false}
            testId="custody-submit-error"
          />
        )}
      </form>
      </>}

      <div className="card stack-sm">
        <div className="row-between">
          <div className="stack-xs">
            <h3 style={{ margin: 0, fontSize: "1rem" }}>{copy.readbackTitle}</h3>
            <p className="text-xs text-muted" style={{ margin: 0 }}>
              {copy.readbackSubtitle}
            </p>
          </div>
          <button
            type="button"
            className="btn btn-secondary touch-target"
            data-testid="custody-refresh-btn"
            disabled={loadPhase === "LOADING"}
            onClick={() => void loadStatus()}
          >
            {copy.refreshBtn}
          </button>
        </div>

        {loadPhase === "LOADING" && <LoadingState compact />}

        {loadPhase === "OFFLINE_LIMITED" && (
          <OfflineLimitedBanner onRetry={() => void loadStatus()} />
        )}

        {loadPhase === "UNKNOWN" && (
          <UnknownOutcomeBanner
            correlationId={loadError?.correlation_id ?? null}
            onCheckState={() => void loadStatus()}
            checkLabel={copy.refreshBtn}
          />
        )}

        {loadPhase === "ERROR" && (
          <ErrorState
            code={loadError?.code ?? "TEMPORARILY_UNAVAILABLE"}
            correlationId={loadError?.correlation_id ?? null}
            onRetry={() => void loadStatus()}
          />
        )}

        {loadPhase === "READY" && (
          <div className="s3-register" data-testid="custody-status-list">
            {receipts.length === 0 ? (
              <EmptyState
                title={copy.emptyTitle}
                message={copy.emptyMessage}
                testId="custody-empty"
              />
            ) : (
              receipts.map((receipt) => (
                <article
                  key={receipt.custody_receipt_id}
                  className="card-subtle stack-xs"
                  data-testid={`custody-receipt-item-${receipt.custody_receipt_id}`}
                >
                  <div className="row-between">
                    <strong>{receipt.bot_identity}</strong>
                    <StatusBadge
                      tone={receiptTone(receipt)}
                      label={receiptBadgeLabel(receipt, copy)}
                      testId={`custody-receipt-badge-${receipt.custody_receipt_id}`}
                    />
                  </div>

                  <p className="r6-meta">{receipt.receipt_usable ? copy.usableYes : copy.usableNo} · {copy.expiresAtLabel} {formatUtcDateTime(receipt.expires_at)}</p>
                  <details>
                    <summary>{ru ? "Технические подробности" : "Technical details"}</summary>
                    <code className="mono-id">{receipt.custody_receipt_id}</code>
                  <dl className="status-dl">
                    <div className="status-dl-row">
                      <dt>{copy.botIdentityLabel}</dt>
                      <dd>{receipt.bot_identity}</dd>
                    </div>
                    <div className="status-dl-row">
                      <dt>{copy.botIdLabel}</dt>
                      <dd>
                        <code className="mono-id">{receipt.bot_id}</code>
                      </dd>
                    </div>
                    <div className="status-dl-row">
                      <dt>{copy.purposeFieldLabel}</dt>
                      <dd>{receipt.purpose}</dd>
                    </div>
                    <div className="status-dl-row">
                      <dt>{copy.receiptStateLabel}</dt>
                      <dd>
                        {receipt.receipt_state} ({receipt.state})
                      </dd>
                    </div>
                    <div className="status-dl-row">
                      <dt>{copy.credentialVersionLabel}</dt>
                      <dd>v{receipt.credential_version}</dd>
                    </div>
                    <div className="status-dl-row">
                      <dt>{copy.readinessLabel}</dt>
                      <dd>
                        {receipt.readiness} —{" "}
                        {receipt.receipt_usable ? copy.usableYes : copy.usableNo}
                      </dd>
                    </div>
                    <div className="status-dl-row">
                      <dt>{copy.expiresAtLabel}</dt>
                      <dd>{formatUtcDateTime(receipt.expires_at)}</dd>
                    </div>
                  </dl>
                  </details>
                </article>
              ))
            )}
          </div>
        )}
      </div>
    </section>
  );
}

export default CustodyPanel;
