/**
 * DEV-25 S2: External Browser Verification & Re-entry View (`/app/reentry`).
 *
 * - Executes explicit server-verified `CR-14.assurance.browser.start.v1` ->
 *   `PENDING` -> `CR-14.assurance.browser.complete.v1` -> server `CONSUMED` ACK.
 * - Never auto-succeeds on client side; after server ACK, verifies updated
 *   server state via `CR-02.session.read.v1`.
 */
import { useState } from "react";
import { callContract, isApiError, newRequestId } from "../api/client";
import type {
  ApiError,
  BrowserAssuranceCompleteResult,
  BrowserAssuranceStartResult,
} from "../api/types";
import { useI18n } from "../i18n";
import { useSession } from "../state/sessionContext";

export interface ExternalReentryViewProps {
  readonly onBack?: () => void;
  readonly onVerified?: () => void;
}

type ReentryStage = "IDLE" | "PENDING" | "COMPLETED";

interface PendingHandoffParams {
  readonly handoffId: string;
  readonly browserReceiptId: string;
  readonly stateNonce: string;
  readonly expiresAt: string;
  readonly version: number;
}

function parseHandoffFromUrl(authUrl: string, fallbackRefId: string): PendingHandoffParams | null {
  try {
    const parsed = new URL(authUrl);
    const handoffId = parsed.searchParams.get("handoff_id") ?? fallbackRefId;
    const stateNonce = parsed.searchParams.get("state_nonce") ?? "";
    const browserReceiptId = parsed.searchParams.get("browser_receipt_id") ?? "";
    if (!handoffId || !stateNonce || !browserReceiptId) {
      return null;
    }
    return {
      handoffId,
      browserReceiptId,
      stateNonce,
      expiresAt: "",
      version: 1,
    };
  } catch {
    return null;
  }
}

export function ExternalReentryView({ onBack, onVerified }: ExternalReentryViewProps) {
  const { t, formatUtcDateTime, translateErrorCode } = useI18n();
  const { authenticated, subjectId, capabilityVersion, readSession, handleUnauthenticated } =
    useSession();

  const [stage, setStage] = useState<ReentryStage>("IDLE");
  const [busy, setBusy] = useState<boolean>(false);
  const [pending, setPending] = useState<PendingHandoffParams | null>(null);
  const [completedReceipt, setCompletedReceipt] = useState<BrowserAssuranceCompleteResult | null>(
    null,
  );
  const [sessionConfirmed, setSessionConfirmed] = useState<boolean>(false);
  const [error, setError] = useState<ApiError | null>(null);

  const handleStart = async () => {
    if (busy || !authenticated) {
      return;
    }
    setBusy(true);
    setError(null);
    setSessionConfirmed(false);
    try {
      const env = await callContract<BrowserAssuranceStartResult>(
        "CR-14.assurance.browser.start.v1",
        {
          request_id: newRequestId("reentry-start"),
          scope: { kind: "GLOBAL_OWNER" },
          input: {
            intent_id: newRequestId("intent"),
            challenge_id: newRequestId("chal"),
          },
          idempotency_key: newRequestId("idem-reentry-start"),
          expected_version: 1,
        },
        { mutation: true },
      );

      const extracted = parseHandoffFromUrl(env.result.authorization_url, env.result.reference_id);
      if (!extracted) {
        setError({
          code: "INVALID_STATE",
          correlation_id: env.correlation_id,
          retryable: false,
        });
        return;
      }
      setPending({
        ...extracted,
        expiresAt: env.result.expires_at,
        version: env.result.version,
      });
      setCompletedReceipt(null);
      setStage("PENDING");
    } catch (rawErr) {
      const err: ApiError = isApiError(rawErr)
        ? rawErr
        : { code: "TEMPORARILY_UNAVAILABLE", retryable: true };
      setError(err);
      if (err.code === "UNAUTHENTICATED" || err.code === "SESSION_EXPIRED") {
        handleUnauthenticated();
      }
    } finally {
      setBusy(false);
    }
  };

  const handleComplete = async () => {
    if (busy || stage !== "PENDING" || !pending) {
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const env = await callContract<BrowserAssuranceCompleteResult>(
        "CR-14.assurance.browser.complete.v1",
        {
          request_id: newRequestId("reentry-complete"),
          scope: { kind: "GLOBAL_OWNER" },
          input: {
            handoff_id: pending.handoffId,
            browser_receipt_id: pending.browserReceiptId,
            state_nonce: pending.stateNonce,
          },
          idempotency_key: newRequestId("idem-reentry-complete"),
          expected_version: pending.version,
        },
        { mutation: true },
      );
      setCompletedReceipt(env.result);
      setStage("COMPLETED");
      const ok = await readSession();
      if (ok) {
        setSessionConfirmed(true);
      }
    } catch (rawErr) {
      const err: ApiError = isApiError(rawErr)
        ? rawErr
        : { code: "TEMPORARILY_UNAVAILABLE", retryable: true };
      setError(err);
      if (err.code === "UNAUTHENTICATED" || err.code === "SESSION_EXPIRED") {
        handleUnauthenticated();
      }
    } finally {
      setBusy(false);
    }
  };

  const handleVerifySession = async () => {
    if (busy) {
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const ok = await readSession();
      if (ok) {
        setSessionConfirmed(true);
        onVerified?.();
      }
    } finally {
      setBusy(false);
    }
  };

  const statusMeta =
    stage === "COMPLETED"
      ? { tone: "status-badge--ok", icon: "✓", text: t.reentry.completedNotice }
      : stage === "PENDING"
        ? { tone: "status-badge--warn", icon: "…", text: t.reentry.pendingNotice }
        : { tone: "status-badge--neutral", icon: "•", text: t.reentry.idleNotice };

  return (
    <section className="stack-md r6-entry" aria-labelledby="reentry-heading">
      <div className="card stack-sm">
        <div
          style={{
            display: "flex",
            flexWrap: "wrap",
            alignItems: "center",
            justifyContent: "space-between",
            gap: "8px",
          }}
        >
          <div>
            <h1 id="reentry-heading" style={{ margin: 0, fontSize: "1.25rem" }}>
              {t.reentry.title}
            </h1>
            <p className="text-muted" style={{ margin: "4px 0 0" }}>
              {t.reentry.subtitle}
            </p>
          </div>
          {onBack && (
            <button
              type="button"
              className="btn btn-secondary touch-target"
              style={{ minHeight: "44px", minWidth: "44px" }}
              onClick={onBack}
            >
              {t.reentry.backToHome}
            </button>
          )}
        </div>

        <div>
          <span
            className={`status-badge ${statusMeta.tone}`}
            data-testid="reentry-status"
            role="status"
            aria-live="polite"
          >
            <span aria-hidden="true" style={{ marginRight: "6px", fontWeight: 700 }}>
              {statusMeta.icon}
            </span>
            {statusMeta.text}
          </span>
        </div>
      </div>

      {error?.offline && (
        <div className="card state-panel state-panel--warn" data-testid="state-offline" role="alert">
          <p style={{ margin: 0 }}>{t.states.ui.offlineLimited}</p>
        </div>
      )}

      {error?.unknown && (
        <div className="card state-panel state-panel--warn" data-testid="state-unknown" role="alert">
          <p style={{ margin: "0 0 6px" }}>{t.states.ui.unknown}</p>
          <p className="text-muted" style={{ margin: 0 }}>
            {t.states.ui.noRetryOnUnknown}
          </p>
        </div>
      )}

      {error && !error.offline && !error.unknown && (
        <div className="card state-panel state-panel--danger" data-testid="state-error" role="alert">
          <p style={{ margin: "0 0 6px", fontWeight: 600 }}>
            {translateErrorCode(error.code)}
          </p>
          {error.correlation_id && (
            <p
              className="text-muted"
              style={{ margin: 0, overflowWrap: "anywhere" }}
              data-testid="error-correlation-id"
            >
              {t.states.ui.correlationId}: {error.correlation_id}
            </p>
          )}
        </div>
      )}

      <div className="card stack-sm">
        {pending && stage === "PENDING" && (
          <>
            {pending.expiresAt && <time className="r6-meta">{formatUtcDateTime(pending.expiresAt)}</time>}
            <details><summary>{t.dialog.detailsTitle}</summary><bdi>{pending.handoffId}</bdi></details>
          </>
        )}

        {completedReceipt && stage === "COMPLETED" && (
          <details><summary>{t.dialog.detailsTitle}</summary>
            <p style={{ margin: 0, overflowWrap: "anywhere" }}>
              <strong>{completedReceipt.handoff_state}</strong> · {completedReceipt.factor_receipt_id}
            </p>
            {sessionConfirmed && subjectId && (
              <p className="text-muted" style={{ margin: 0, overflowWrap: "anywhere" }}>
                {subjectId} · v{capabilityVersion}
              </p>
            )}
          </details>
        )}

        <div style={{ display: "flex", flexWrap: "wrap", gap: "8px" }}>
          <button
            type="button"
            data-testid="reentry-start-btn"
            className="btn btn-primary touch-target"
            style={{ minHeight: "44px", minWidth: "160px", flex: "1 1 160px" }}
            disabled={busy || !authenticated}
            onClick={() => void handleStart()}
          >
            {busy && stage === "IDLE" ? t.states.ui.loading : t.reentry.startBtn}
          </button>

          <button
            type="button"
            data-testid="reentry-complete-btn"
            className="btn btn-secondary touch-target"
            style={{ minHeight: "44px", minWidth: "160px", flex: "1 1 160px" }}
            disabled={busy || stage !== "PENDING" || !pending}
            onClick={() => void handleComplete()}
          >
            {t.reentry.completeBtn}
          </button>

          {stage === "COMPLETED" && (
            <button
              type="button"
              className="btn btn-primary touch-target"
              style={{ minHeight: "44px", minWidth: "160px", flex: "1 1 160px" }}
              disabled={busy}
              onClick={() => void handleVerifySession()}
            >
              {t.reentry.verifySessionBtn}
            </button>
          )}
        </div>
      </div>
    </section>
  );
}

export default ExternalReentryView;
