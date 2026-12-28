import type { ReactNode } from "react";
import { useI18n } from "../i18n";

export interface LoadingStateProps {
  message?: string;
  detail?: string;
  compact?: boolean;
  testId?: string;
}

/**
 * Accessible loading state that communicates progress via visible localized
 * text and static non-color glyph, working cleanly under reduced motion.
 */
export function LoadingState({
  message,
  detail,
  compact = false,
  testId = "state-loading",
}: LoadingStateProps) {
  const { t } = useI18n();
  const label = message ?? t.states.ui.loading;

  return (
    <div
      className="card state-panel"
      data-testid={testId}
      role="status"
      aria-live="polite"
      aria-busy="true"
      style={{
        minWidth: 0,
        boxSizing: "border-box",
        padding: compact ? "8px 12px" : "12px",
        border: "1px solid var(--border-subtle, #E2E8F0)",
        borderRadius: "12px",
        backgroundColor: "var(--surface-elevated, #FFFFFF)",
      }}
    >
      <div
        style={{
          display: "flex",
          alignItems: "center",
          gap: "10px",
          minWidth: 0,
        }}
      >
        <span
          aria-hidden="true"
          className="status-badge status-badge--info"
          style={{
            display: "inline-flex",
            alignItems: "center",
            justifyContent: "center",
            minWidth: "28px",
            minHeight: "28px",
            fontWeight: 600,
            flexShrink: 0,
          }}
        >
          …
        </span>
        <div style={{ minWidth: 0, overflowWrap: "anywhere" }}>
          <p style={{ margin: 0, fontWeight: 600 }}>{label}</p>
          {detail && (
            <p className="text-muted" style={{ margin: "4px 0 0", fontSize: "0.875rem" }}>
              {detail}
            </p>
          )}
        </div>
      </div>
    </div>
  );
}

export interface EmptyStateProps {
  title?: string;
  message?: string;
  actionLabel?: string;
  onAction?: () => void;
  actionTestId?: string;
  children?: ReactNode;
  testId?: string;
}

/**
 * Neutral empty state clearly visually and semantically distinct from ErrorState.
 */
export function EmptyState({
  title,
  message,
  actionLabel,
  onAction,
  actionTestId,
  children,
  testId = "state-empty",
}: EmptyStateProps) {
  const { t } = useI18n();
  const body = message ?? t.states.ui.empty;

  return (
    <div
      className="card state-panel stack-sm"
      data-testid={testId}
      role="status"
      aria-live="polite"
      style={{
        minWidth: 0,
        boxSizing: "border-box",
        padding: "16px",
        border: "1px dashed var(--border-subtle, #CBD5E1)",
        borderRadius: "12px",
        backgroundColor: "var(--surface-elevated, #FFFFFF)",
      }}
    >
      <div style={{ display: "flex", alignItems: "flex-start", gap: "10px", minWidth: 0 }}>
        <span
          aria-hidden="true"
          className="status-badge status-badge--neutral"
          style={{
            display: "inline-flex",
            alignItems: "center",
            justifyContent: "center",
            minWidth: "28px",
            minHeight: "28px",
            fontWeight: 600,
            flexShrink: 0,
          }}
        >
          ○
        </span>
        <div style={{ minWidth: 0, overflowWrap: "anywhere" }}>
          {title && <p style={{ margin: "0 0 4px", fontWeight: 600 }}>{title}</p>}
          <p className="text-muted" style={{ margin: 0 }}>
            {body}
          </p>
        </div>
      </div>
      {children}
      {actionLabel && onAction && (
        <div>
          <button
            type="button"
            className="btn btn-secondary touch-target"
            data-testid={actionTestId}
            onClick={onAction}
            style={{ minHeight: "44px", minWidth: "44px" }}
          >
            {actionLabel}
          </button>
        </div>
      )}
    </div>
  );
}

export interface ReadyStateBadgeProps {
  label?: string;
  testId?: string;
}

export function ReadyStateBadge({ label, testId = "state-ready" }: ReadyStateBadgeProps) {
  const { t } = useI18n();
  return (
    <span
      className="status-badge status-badge--ok"
      data-testid={testId}
      role="status"
      aria-live="polite"
    >
      <span aria-hidden="true" style={{ marginRight: "6px", fontWeight: 600 }}>
        ✓
      </span>
      {label ?? t.states.ui.ready}
    </span>
  );
}

export interface ErrorStateProps {
  code?: string | null;
  message?: string;
  detail?: string;
  correlationId?: string | null;
  retryable?: boolean;
  onRetry?: () => void;
  retryLabel?: string;
  testId?: string;
}

/**
 * Accessible error panel displaying localized error copy (via translateErrorCode),
 * safe correlation_id (never secrets/stack traces), and an explicit retry button.
 */
export function ErrorState({
  code,
  message,
  detail,
  correlationId,
  retryable = true,
  onRetry,
  retryLabel,
  testId = "state-error",
}: ErrorStateProps) {
  const { t, translateErrorCode } = useI18n();
  const resolvedMessage = message ?? (code ? translateErrorCode(code) : t.states.ui.error);

  return (
    <div
      className="card state-panel state-panel--danger stack-sm"
      data-testid={testId}
      role="alert"
      aria-live="assertive"
      style={{
        minWidth: 0,
        boxSizing: "border-box",
        padding: "16px",
        border: "1px solid var(--danger, #B91C1C)",
        borderRadius: "12px",
        backgroundColor: "var(--surface-elevated, #FFFFFF)",
      }}
    >
      <div style={{ display: "flex", alignItems: "flex-start", gap: "10px", minWidth: 0 }}>
        <span
          aria-hidden="true"
          className="status-badge status-badge--danger"
          style={{
            display: "inline-flex",
            alignItems: "center",
            justifyContent: "center",
            minWidth: "28px",
            minHeight: "28px",
            fontWeight: 600,
            flexShrink: 0,
          }}
        >
          ×
        </span>
        <div style={{ minWidth: 0, overflowWrap: "anywhere" }}>
          <p style={{ margin: 0, fontWeight: 600, color: "var(--danger, #B91C1C)" }}>
            {t.states.ui.error}
          </p>
          <p style={{ margin: "4px 0 0", fontWeight: 500 }}>{resolvedMessage}</p>
          {detail && (
            <p className="text-muted" style={{ margin: "4px 0 0", fontSize: "0.875rem" }}>
              {detail}
            </p>
          )}
        </div>
      </div>

      {correlationId && (
        <details><summary>{t.dialog.detailsTitle}</summary>
        <p
          className="text-muted"
          data-testid="error-correlation-id"
          style={{
            margin: 0,
            fontSize: "0.8125rem",
            fontFamily: "ui-monospace, SFMono-Regular, Menlo, monospace",
            overflowWrap: "anywhere",
          }}
        >
          {t.states.ui.correlationId}: {correlationId}
        </p></details>
      )}

      {onRetry && retryable && (
        <div>
          <button
            type="button"
            className="btn btn-secondary touch-target"
            data-testid="state-retry-btn"
            onClick={onRetry}
            style={{ minHeight: "44px", minWidth: "44px" }}
          >
            {retryLabel ?? t.states.ui.retry}
          </button>
        </div>
      )}
    </div>
  );
}

export interface OfflineLimitedBannerProps {
  cachedAt?: string | null;
  scopeLabel?: string;
  onRetry?: () => void;
  retryLabel?: string;
  testId?: string;
}

/**
 * Read-only OFFLINE_LIMITED banner showing cached snapshot timestamp,
 * scoped read-only notice, and explicit explanation that mutations require
 * active server authority.
 */
export function OfflineLimitedBanner({
  cachedAt,
  scopeLabel,
  onRetry,
  retryLabel,
  testId = "state-offline",
}: OfflineLimitedBannerProps) {
  const { locale, t, formatUtcDateTime } = useI18n();
  const cachedLabel =
    locale === "ru" ? "Последняя сохранённая проекция (только чтение)" : "Cached read-only snapshot";
  const scopePrefix = locale === "ru" ? "Область кеша" : "Cached scope";
  const authorityNotice =
    locale === "ru"
      ? "Изменяющие действия требуют активной проверки прав на сервере и заблокированы до восстановления сети."
      : "State-changing actions require live server authority and stay disabled until connectivity returns.";

  return (
    <div
      className="card state-panel state-panel--warn stack-sm"
      data-testid={testId}
      role="status"
      aria-live="polite"
      style={{
        minWidth: 0,
        boxSizing: "border-box",
        padding: "16px",
        border: "1px solid var(--warning, #B45309)",
        borderRadius: "12px",
        backgroundColor: "var(--surface-elevated, #FFFFFF)",
      }}
    >
      <div style={{ display: "flex", alignItems: "flex-start", gap: "10px", minWidth: 0 }}>
        <span
          aria-hidden="true"
          className="status-badge status-badge--warn"
          style={{
            display: "inline-flex",
            alignItems: "center",
            justifyContent: "center",
            minWidth: "28px",
            minHeight: "28px",
            fontWeight: 600,
            flexShrink: 0,
          }}
        >
          !
        </span>
        <div style={{ minWidth: 0, overflowWrap: "anywhere" }}>
          <p style={{ margin: 0, fontWeight: 600, color: "var(--warning, #B45309)" }}>
            {t.states.ui.offlineLimited}
          </p>
          <p className="text-muted" style={{ margin: "4px 0 0", fontSize: "0.875rem" }}>
            {authorityNotice}
          </p>
          {cachedAt && (
            <p
              className="text-muted"
              data-testid="offline-cached-at"
              style={{ margin: "6px 0 0", fontSize: "0.8125rem", overflowWrap: "anywhere" }}
            >
              {cachedLabel}: {formatUtcDateTime(cachedAt)}
            </p>
          )}
          {scopeLabel && (
            <p
              className="text-muted"
              data-testid="offline-scope-label"
              style={{ margin: "4px 0 0", fontSize: "0.8125rem", overflowWrap: "anywhere" }}
            >
              {scopePrefix}: {scopeLabel}
            </p>
          )}
        </div>
      </div>

      {onRetry && (
        <div>
          <button
            type="button"
            className="btn btn-secondary touch-target"
            data-testid="state-offline-retry-btn"
            onClick={onRetry}
            style={{ minHeight: "44px", minWidth: "44px" }}
          >
            {retryLabel ?? t.states.ui.retry}
          </button>
        </div>
      )}
    </div>
  );
}

export interface UnknownOutcomeBannerProps {
  operationLabel?: string;
  correlationId?: string | null;
  onCheckState?: () => void;
  checkLabel?: string;
  testId?: string;
}

/**
 * Honest UNKNOWN outcome banner: never fakes success or failure and NEVER
 * auto-resends mutations; provides only an explicit manual read-back check.
 */
export function UnknownOutcomeBanner({
  operationLabel,
  correlationId,
  onCheckState,
  checkLabel,
  testId = "state-unknown",
}: UnknownOutcomeBannerProps) {
  const { t } = useI18n();

  return (
    <div
      className="card state-panel state-panel--warn stack-sm"
      data-testid={testId}
      role="alert"
      aria-live="assertive"
      style={{
        minWidth: 0,
        boxSizing: "border-box",
        padding: "16px",
        border: "1px solid var(--warning, #B45309)",
        borderRadius: "12px",
        backgroundColor: "var(--surface-elevated, #FFFFFF)",
      }}
    >
      <div style={{ display: "flex", alignItems: "flex-start", gap: "10px", minWidth: 0 }}>
        <span
          aria-hidden="true"
          className="status-badge status-badge--warn"
          style={{
            display: "inline-flex",
            alignItems: "center",
            justifyContent: "center",
            minWidth: "28px",
            minHeight: "28px",
            fontWeight: 600,
            flexShrink: 0,
          }}
        >
          ?
        </span>
        <div style={{ minWidth: 0, overflowWrap: "anywhere" }}>
          {operationLabel && (
            <p style={{ margin: "0 0 4px", fontWeight: 600 }}>{operationLabel}</p>
          )}
          <p style={{ margin: 0, fontWeight: 600, color: "var(--warning, #B45309)" }}>
            {t.states.ui.unknown}
          </p>
          <p className="text-muted" style={{ margin: "4px 0 0", fontSize: "0.875rem" }}>
            {t.states.ui.noRetryOnUnknown}
          </p>
        </div>
      </div>

      {correlationId && (
        <p
          className="text-muted"
          data-testid="unknown-correlation-id"
          style={{
            margin: 0,
            fontSize: "0.8125rem",
            fontFamily: "ui-monospace, SFMono-Regular, Menlo, monospace",
            overflowWrap: "anywhere",
          }}
        >
          {t.states.ui.correlationId}: {correlationId}
        </p>
      )}

      {onCheckState && (
        <div>
          <button
            type="button"
            className="btn btn-secondary touch-target"
            data-testid="state-unknown-check-btn"
            onClick={onCheckState}
            style={{ minHeight: "44px", minWidth: "44px" }}
          >
            {checkLabel ?? t.settings.refreshBtn}
          </button>
        </div>
      )}
    </div>
  );
}
