import { useEffect, useState } from "react";
import { isApiError, newRequestId } from "../api/client";
import {
  completeBrowserAssurance,
  establishAssurance,
  parseHandoffQueryParams,
  readAssurance,
  startBrowserAssurance,
} from "../api/management";
import type { ScopeSelector } from "../api/types";
import { useI18n } from "../i18n";
import { StatusBadge } from "./StatusBadge";

export interface StepUpReadyPayload {
  readonly proofId: string;
  readonly approvalId?: string | null;
  readonly intentId: string;
  readonly expiresAt: string;
}

export interface StepUpPanelProps {
  readonly scope: ScopeSelector;
  readonly intentCommandId: string;
  readonly intentTargetId?: string;
  readonly requireApproval?: boolean;
  readonly onReady: (payload: StepUpReadyPayload) => void;
  readonly disabled?: boolean;
  readonly testIdPrefix?: string;
}

interface StepUpCopy {
  readonly title: string;
  readonly subtitle: string;
  readonly subtitleDual: string;
  readonly startButton: string;
  readonly busy: string;
  readonly statusIdle: string;
  readonly statusPendingApproval: string;
  readonly statusReady: string;
  readonly proofLabel: string;
  readonly approvalLabel: string;
  readonly intentLabel: string;
  readonly expiresLabel: string;
  readonly dualHint: string;
  readonly checkApprovalBtn: string;
  readonly manualApprovalLabel: string;
  readonly manualApprovalPlaceholder: string;
  readonly manualApprovalBtn: string;
  readonly handoffParseError: string;
  readonly approvalNotYetApproved: string;
  readonly approvalDeclined: string;
  readonly resetButton: string;
}

const COPY: Record<"ru" | "en", StepUpCopy> = {
  ru: {
    title: "Подтверждение действия (Step-Up)",
    subtitle:
      "Выполните серверное подтверждение браузера для получения одноразового доказательства (proof).",
    subtitleDual:
      "Для этой операции требуются серверное доказательство Step-Up и независимое второе подтверждение (dual approval).",
    startButton: "Пройти подтверждение Step-Up",
    busy: "Выполняется проверка…",
    statusIdle: "Требуется подтверждение",
    statusPendingApproval: "Ожидает второго подтверждения",
    statusReady: "Подтверждение активно",
    proofLabel: "ID доказательства",
    approvalLabel: "ID запроса подтверждения",
    intentLabel: "ID намерения",
    expiresLabel: "Действует до",
    dualHint:
      "Передайте ID подтверждения и ID намерения независимому утверждающему (другая учётная запись), затем нажмите проверку статуса.",
    checkApprovalBtn: "Проверить статус подтверждения",
    manualApprovalLabel: "Или введите подтверждённый Approval ID",
    manualApprovalPlaceholder: "appr-dev26-...",
    manualApprovalBtn: "Проверить Approval ID",
    handoffParseError: "Сервер вернул некорректный URL handoff.",
    approvalNotYetApproved: "Запрос ещё ожидает независимого утверждения.",
    approvalDeclined: "Запрос отклонён утверждающим.",
    resetButton: "Получить новое подтверждение",
  },
  en: {
    title: "Action Verification (Step-Up)",
    subtitle:
      "Complete server-backed browser assurance to mint a single-use Step-Up proof.",
    subtitleDual:
      "This action requires both a single-use Step-Up proof and an independent second approver (dual approval).",
    startButton: "Complete Step-Up Verification",
    busy: "Verifying…",
    statusIdle: "Verification required",
    statusPendingApproval: "Awaiting second approver",
    statusReady: "Verification ready",
    proofLabel: "Proof ID",
    approvalLabel: "Approval ID",
    intentLabel: "Intent ID",
    expiresLabel: "Expires at",
    dualHint:
      "Share the Approval ID and Intent ID with an independent approver session, then check approval status.",
    checkApprovalBtn: "Check Approval Status",
    manualApprovalLabel: "Or verify an approved Approval ID",
    manualApprovalPlaceholder: "appr-dev26-...",
    manualApprovalBtn: "Verify Approval ID",
    handoffParseError: "Server returned an invalid assurance handoff URL.",
    approvalNotYetApproved: "Approval request is still pending independent sign-off.",
    approvalDeclined: "Approval request was declined by the approver.",
    resetButton: "Mint fresh proof",
  },
};

type StepUpPhase = "IDLE" | "WORKING" | "AWAITING_APPROVAL" | "READY";

/**
 * Shared DEV-26 Step-Up & Dual-Approval panel.
 * Runs the real server chain:
 * `CR-14.assurance.browser.start.v1` -> `CR-14.assurance.browser.complete.v1`
 * -> `CR-14.assurance.establish.v1` (+ `CR-14.assurance.read.v1` when `requireApproval=true`).
 * Never persists proofs, receipts, or nonces to browser storage or URLs.
 */
export function StepUpPanel({
  scope,
  intentCommandId,
  intentTargetId,
  requireApproval = false,
  onReady,
  disabled = false,
  testIdPrefix = "stepup",
}: StepUpPanelProps) {
  const { locale, translateErrorCode } = useI18n();
  const copy = COPY[locale];

  const [phase, setPhase] = useState<StepUpPhase>("IDLE");
  const [proofId, setProofId] = useState<string | null>(null);
  const [approvalId, setApprovalId] = useState<string | null>(null);
  const [intentId, setIntentId] = useState<string | null>(null);
  const [expiresAt, setExpiresAt] = useState<string | null>(null);
  const [manualApprovalId, setManualApprovalId] = useState<string>("");
  const [errorText, setErrorText] = useState<string | null>(null);
  const [noticeText, setNoticeText] = useState<string | null>(null);

  useEffect(() => {
    setPhase("IDLE");
    setProofId(null);
    setApprovalId(null);
    setIntentId(null);
    setExpiresAt(null);
    setManualApprovalId("");
    setErrorText(null);
    setNoticeText(null);
  }, [intentCommandId, intentTargetId]);

  const handleStart = async () => {
    setPhase("WORKING");
    setErrorText(null);
    setNoticeText(null);
    try {
      const nextIntentId = newRequestId("intent");
      const nextChallengeId = newRequestId("ch");

      const startEnv = await startBrowserAssurance(
        scope,
        nextIntentId,
        nextChallengeId,
        intentCommandId,
        intentTargetId,
      );
      const handoffParams = parseHandoffQueryParams(startEnv.result.authorization_url);
      if (!handoffParams) {
        setErrorText(copy.handoffParseError);
        setPhase("IDLE");
        return;
      }

      const compEnv = await completeBrowserAssurance(
        scope,
        handoffParams,
        startEnv.result.version,
      );

      const estEnv = await establishAssurance({
        scope,
        challenge_id: compEnv.result.challenge_id,
        factor_receipt_id: compEnv.result.factor_receipt_id,
        intent_command_id: intentCommandId,
        intent_target_id: intentTargetId,
        require_approval: requireApproval,
      });

      const mintedProofId = estEnv.result.reference_id;
      const mintedApprovalId = estEnv.result.approval_id;
      const mintedIntentId = estEnv.result.intent_id || nextIntentId;
      const mintedExpiresAt = estEnv.result.expires_at;

      setProofId(mintedProofId);
      setApprovalId(mintedApprovalId);
      setIntentId(mintedIntentId);
      setExpiresAt(mintedExpiresAt);

      if (requireApproval || estEnv.result.approval_status === "PENDING") {
        setPhase("AWAITING_APPROVAL");
      } else {
        setPhase("READY");
        onReady({
          proofId: mintedProofId,
          approvalId: mintedApprovalId,
          intentId: mintedIntentId,
          expiresAt: mintedExpiresAt,
        });
      }
    } catch (err: unknown) {
      if (isApiError(err)) {
        setErrorText(translateErrorCode(err.code));
      } else {
        setErrorText(translateErrorCode("UNKNOWN"));
      }
      setPhase("IDLE");
    }
  };

  const handleVerifyApproval = async (candidateId: string | null) => {
    const targetId = candidateId?.trim();
    if (!targetId || !proofId || !intentId || !expiresAt) {
      return;
    }
    setErrorText(null);
    setNoticeText(null);
    try {
      const readEnv = await readAssurance(scope, targetId);
      if (readEnv.result.state === "APPROVED") {
        setApprovalId(targetId);
        setPhase("READY");
        onReady({
          proofId,
          approvalId: targetId,
          intentId,
          expiresAt,
        });
      } else if (readEnv.result.state === "DECLINED") {
        setErrorText(copy.approvalDeclined);
      } else {
        setNoticeText(copy.approvalNotYetApproved);
      }
    } catch (err: unknown) {
      if (isApiError(err)) {
        setErrorText(translateErrorCode(err.code));
      } else {
        setErrorText(translateErrorCode("UNKNOWN"));
      }
    }
  };

  const handleReset = () => {
    setPhase("IDLE");
    setProofId(null);
    setApprovalId(null);
    setIntentId(null);
    setExpiresAt(null);
    setManualApprovalId("");
    setErrorText(null);
    setNoticeText(null);
  };

  const badgeTone =
    phase === "READY" ? "ok" : phase === "AWAITING_APPROVAL" ? "warn" : "info";
  const badgeLabel =
    phase === "READY"
      ? copy.statusReady
      : phase === "AWAITING_APPROVAL"
        ? copy.statusPendingApproval
        : copy.statusIdle;

  return (
    <section
      className="card-subtle stack-sm"
      data-testid={`${testIdPrefix}-panel`}
      aria-label={copy.title}
    >
      <div className="row-between">
        <strong className="text-sm">{copy.title}</strong>
        <StatusBadge
          tone={badgeTone}
          label={badgeLabel}
          testId={`${testIdPrefix}-status-badge`}
        />
      </div>

      <p className="text-xs text-muted" style={{ margin: 0 }}>
        {requireApproval ? copy.subtitleDual : copy.subtitle}
      </p>

      {errorText && (
        <div
          className="card-subtle state-panel--danger text-xs"
          role="alert"
          data-testid={`${testIdPrefix}-error`}
        >
          {errorText}
        </div>
      )}

      {noticeText && (
        <div
          className="card-subtle state-panel--warn text-xs"
          role="status"
          data-testid={`${testIdPrefix}-notice`}
        >
          {noticeText}
        </div>
      )}

      {phase === "IDLE" || phase === "WORKING" ? (
        <div className="row-wrap">
          <button
            type="button"
            className="btn btn-primary"
            disabled={disabled || phase === "WORKING"}
            onClick={() => void handleStart()}
            data-testid={`${testIdPrefix}-start-btn`}
          >
            {phase === "WORKING" ? copy.busy : copy.startButton}
          </button>
        </div>
      ) : (
        <div className="stack-xs text-xs">
          {proofId && (
            <div>
              <span className="text-muted">{copy.proofLabel}: </span>
              <code className="mono-id" data-testid={`${testIdPrefix}-proof-id`}>
                {proofId}
              </code>
            </div>
          )}
          {intentId && (
            <div>
              <span className="text-muted">{copy.intentLabel}: </span>
              <code className="mono-id" data-testid={`${testIdPrefix}-intent-id`}>
                {intentId}
              </code>
            </div>
          )}
          {approvalId && (
            <div>
              <span className="text-muted">{copy.approvalLabel}: </span>
              <code className="mono-id" data-testid={`${testIdPrefix}-approval-id`}>
                {approvalId}
              </code>
            </div>
          )}
          {expiresAt && (
            <div className="text-muted">
              {copy.expiresLabel}: <span className="mono-id">{expiresAt}</span>
            </div>
          )}

          {phase === "AWAITING_APPROVAL" && (
            <div className="stack-xs" style={{ marginTop: "6px" }}>
              <p className="text-xs text-muted" style={{ margin: 0 }}>
                {copy.dualHint}
              </p>
              <div className="row-wrap">
                <button
                  type="button"
                  className="btn btn-primary"
                  disabled={disabled}
                  onClick={() => void handleVerifyApproval(approvalId)}
                  data-testid={`${testIdPrefix}-check-approval-btn`}
                >
                  {copy.checkApprovalBtn}
                </button>
              </div>
              <label className="stack-xs">
                <span className="text-muted">{copy.manualApprovalLabel}</span>
                <div className="row-wrap">
                  <input
                    type="text"
                    value={manualApprovalId}
                    onChange={(e) => setManualApprovalId(e.target.value)}
                    placeholder={copy.manualApprovalPlaceholder}
                    data-testid={`${testIdPrefix}-manual-approval-input`}
                  />
                  <button
                    type="button"
                    className="btn btn-secondary"
                    disabled={disabled || manualApprovalId.trim().length === 0}
                    onClick={() => void handleVerifyApproval(manualApprovalId)}
                    data-testid={`${testIdPrefix}-manual-approval-btn`}
                  >
                    {copy.manualApprovalBtn}
                  </button>
                </div>
              </label>
            </div>
          )}

          <div className="row-wrap" style={{ marginTop: "4px" }}>
            <button
              type="button"
              className="btn btn-secondary"
              disabled={disabled}
              onClick={handleReset}
              data-testid={`${testIdPrefix}-reset-btn`}
            >
              {copy.resetButton}
            </button>
          </div>
        </div>
      )}
    </section>
  );
}

export default StepUpPanel;
