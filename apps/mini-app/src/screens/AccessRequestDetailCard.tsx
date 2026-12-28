import "../components/S4R6.css";
import { SafeDialog } from "../components/SafeDialog";
import "../components/s4.css";
/**
 * DEV-30 S3 Access Request Detail Card (`AccessRequestDetailCard.tsx`).
 *
 * Displays applicant context, strict 3-axis status separation
 * (System Decision vs Linked Operation State vs Telegram Observation),
 * reviewer Approve/Decline confirmation dialogs, Owner-only Override panel,
 * stale VERSION_CONFLICT recovery, and immutable Decision History.
 */
import { MemberCatalogControl } from "../components/MemberCatalogControl";
import { useEffect, useRef, useState } from "react";
import { isApiError } from "../api/client";
import {
  decideAccessRequest,
  overrideAccessRequest,
  readLinkedOperation,
  type AccessDecision,
  type AccessRequestProjectionItem,
  type AccessRequestState,
  type DecisionActionKind,
  type LinkedOperationState,
  type LinkedOperationSummary,
  type TelegramObservationState,
} from "../api/accessQueue";
import { useI18n } from "../i18n";
import {
  QUEUE_COPY,
  formatEntryModeLabel,
  formatNextStepLabel,
  formatOnboardingStateLabel,
  formatApplicantLabel,
  formatResourceLabel,
  formatRoleLabel,
} from "../i18n/queueCopy";
import { StatusBadge, type StatusTone } from "../components/StatusBadge";
import { useLiveAnnouncer } from "../components/LiveAnnouncer";

type SectionRequest = AccessRequestProjectionItem & { readonly app_section_name?: string };

export function appSectionName(item: SectionRequest) {
  return item.kind === "ADDITIONAL" && typeof item.app_section_name === "string"
    ? item.app_section_name.trim() : "";
}

export interface AccessRequestDetailCardProps {
  readonly tenantId: string;
  readonly item: AccessRequestProjectionItem;
  readonly checkedAt?: string;
  readonly loadingDetail?: boolean;
  readonly offline?: boolean;
  readonly onMutated: (requestId: string) => Promise<void> | void;
  readonly onReloadLatest: (requestId: string) => Promise<void> | void;
  readonly onOpenEntryControl?: () => void;
}

type ActiveConfirmDialog = "APPROVE" | "DECLINE" | null;

function hasForbiddenReasonChars(raw: string): boolean {
  for (let i = 0; i < raw.length; i += 1) {
    const code = raw.charCodeAt(i);
    if (code < 0x20 || code === 0x7f || raw[i] === "<" || raw[i] === ">") {
      return true;
    }
  }
  return false;
}

export function requestStateTone(state: AccessRequestState): StatusTone {
  switch (state) {
    case "APPROVED":
      return "ok";
    case "DECLINED":
      return "danger";
    case "PENDING":
      return "warn";
    case "CANCELLED":
    case "EXPIRED":
      return "neutral";
  }
}

export function linkedOperationTone(state: LinkedOperationState): StatusTone {
  switch (state) {
    case "CONFIRMED":
      return "ok";
    case "FAILED":
      return "danger";
    case "UNKNOWN":
    case "EXPIRED":
      return "warn";
    case "CANCELLED":
    case "SUPERSEDED":
      return "neutral";
    case "QUEUED":
    case "RUNNING":
      return "info";
  }
}

export function telegramObservationTone(obs: TelegramObservationState): StatusTone {
  switch (obs) {
    case "PRESENT":
      return "ok";
    case "ABSENT":
      return "danger";
    case "UNKNOWN":
      return "warn";
  }
}

function historyActionTone(action: DecisionActionKind): StatusTone {
  switch (action) {
    case "OWNER_OVERRIDE":
      return "warn";
    case "INITIAL_DECIDE":
      return "info";
    case "CANCEL":
      return "neutral";
    case "AUTO_ENQUEUE":
    case "MANUAL_REQUEST":
      return "neutral";
  }
}

function defaultOppositeDecision(state: AccessRequestState): AccessDecision {
  return state === "APPROVED" ? "DECLINE" : "APPROVE";
}

export function AccessRequestDetailCard({
  tenantId,
  item,
  checkedAt,
  loadingDetail = false,
  offline = false,
  onMutated,
  onReloadLatest,
  onOpenEntryControl,
}: AccessRequestDetailCardProps) {
  const { locale, translateErrorCode, formatUtcDateTime } = useI18n();
  const copy = QUEUE_COPY[locale];
  const sectionName = appSectionName(item);
  const spaceRequest = !!sectionName || (item.kind === "ADDITIONAL" && tenantId.startsWith("ft-project-"));
  const spaceHint = locale === "ru"
    ? "После одобрения проверьте доступ в разделе «Пространства»."
    : "After approval, check access in Spaces.";
  const { announce } = useLiveAnnouncer();

  const [activeDialog, setActiveDialog] = useState<ActiveConfirmDialog>(null);
  const [approveReason, setApproveReason] = useState<string>("");
  const [declineReason, setDeclineReason] = useState<string>("");
  const [overrideTarget, setOverrideTarget] = useState<AccessDecision>(() =>
    defaultOppositeDecision(item.state),
  );
  const [overrideReason, setOverrideReason] = useState<string>("");

  const sending = useRef(false);
  const [submitting, setSubmitting] = useState<boolean>(false);
  const [actionError, setActionError] = useState<string | null>(null);
  const [actionSuccess, setActionSuccess] = useState<string | null>(null);
  const [conflictDetected, setConflictDetected] = useState<boolean>(false);

  const [liveOperation, setLiveOperation] = useState<LinkedOperationSummary | null>(null);
  const [refreshingOp, setRefreshingOp] = useState<boolean>(false);
  const [opRefreshError, setOpRefreshError] = useState<string | null>(null);

  const previousVersion = useRef(item.version);
  const prevRequestIdRef = useRef<string>(item.request_id);
  const prevOperationIdRef = useRef<string | null>(item.operation?.operation_id ?? null);

  useEffect(() => {
    if (prevRequestIdRef.current !== item.request_id) {
      prevRequestIdRef.current = item.request_id;
      setActiveDialog(null);
      setApproveReason("");
      setDeclineReason("");
      setOverrideReason("");
      setActionError(null);
      setActionSuccess(null);
      setConflictDetected(false);
      setLiveOperation(null);
      setOpRefreshError(null);
    }
    if (previousVersion.current !== item.version) {
      previousVersion.current = item.version;
      setActiveDialog(null);
      setApproveReason("");
      setDeclineReason("");
      setOverrideReason("");
    }
    setOverrideTarget(defaultOppositeDecision(item.state));
  }, [item.request_id, item.state, item.version]);

  useEffect(() => {
    const nextOpId = item.operation?.operation_id ?? null;
    if (prevOperationIdRef.current !== nextOpId) {
      prevOperationIdRef.current = nextOpId;
      setLiveOperation(null);
      setOpRefreshError(null);
    }
  }, [item.operation?.operation_id]);

  const effectiveOperation = liveOperation && liveOperation.operation_id === item.operation?.operation_id
    ? liveOperation : item.operation;

  const canDecide =
    item.state === "PENDING" &&
    item.allowed_actions.includes("CR-07.request.decide.v1");

  const canOverride =
    (item.state === "APPROVED" || item.state === "DECLINED") &&
    item.allowed_actions.includes("CR-07.request.override.v1");

  const formatMutationError = (err: unknown): string => {
    if (isApiError(err)) {
      return translateErrorCode(err.code);
    }
    return translateErrorCode("INVALID_REQUEST");
  };

  const handleOpenDialog = (dialog: ActiveConfirmDialog) => {
    setActiveDialog(dialog);
    setActionError(null);
    setActionSuccess(null);
    setConflictDetected(false);
  };

  const handleConfirmDecision = async (decision: AccessDecision) => {
    if (!canDecide || offline || submitting || activeDialog !== decision) {
      return;
    }

    const rawReason = decision === "APPROVE" ? approveReason : declineReason;
    const trimmed = rawReason.trim();

    if (decision === "DECLINE" && trimmed.length === 0) {
      setActionError(copy.decide.reasonRequiredError);
      return;
    }
    if (hasForbiddenReasonChars(trimmed)) {
      setActionError(copy.decide.reasonInvalidCharsError);
      return;
    }

    if (sending.current) return;
    sending.current = true;
    setSubmitting(true);
    setActionError(null);
    setActionSuccess(null);
    setConflictDetected(false);

    try {
      const { result } = await decideAccessRequest({
        tenantId,
        resourceId: item.resource_id,
        requestId: item.request_id,
        decision,
        reason: trimmed,
        expectedVersion: item.version,
      });
      if (result.request_id !== item.request_id || result.version !== item.version + 1 ||
          result.decision !== decision || !result.operation_id) {
        setActionError(locale === "ru" ? "Решение не подтверждено." : "Decision not confirmed.");
        await onReloadLatest(item.request_id);
        return;
      }

      setActiveDialog(null);
      setApproveReason("");
      setDeclineReason("");
      const successText =
        decision === "APPROVE"
          ? (spaceRequest ? copy.announcements.approved : copy.decide.approvedSuccessBanner)
          : copy.decide.declinedSuccessBanner;
      setActionSuccess(successText);
      announce(
        decision === "APPROVE"
          ? copy.announcements.approved
          : copy.announcements.declined,
      );
      await onMutated(item.request_id);
    } catch (err) {
      if (isApiError(err) && err.code === "VERSION_CONFLICT") {
        setActiveDialog(null);
        setConflictDetected(true);
        setActionError(null);
        announce(copy.announcements.conflictReloaded);
        await onReloadLatest(item.request_id);
      } else {
        setActionError(formatMutationError(err));
      }
    } finally {
      sending.current = false;
      setSubmitting(false);
    }
  };

  const handleConfirmOverride = async () => {
    if (!canOverride || offline || submitting) {
      return;
    }

    const expectedOpposite = defaultOppositeDecision(item.state);
    if (overrideTarget !== expectedOpposite) {
      setActionError(copy.override.sameStateError);
      return;
    }

    const trimmed = overrideReason.trim();
    if (trimmed.length === 0) {
      setActionError(copy.override.reasonRequiredError);
      return;
    }
    if (hasForbiddenReasonChars(trimmed)) {
      setActionError(copy.override.reasonInvalidCharsError);
      return;
    }

    if (sending.current) return;
    sending.current = true;
    setSubmitting(true);
    setActionError(null);
    setActionSuccess(null);
    setConflictDetected(false);

    try {
      const { result } = await overrideAccessRequest({
        tenantId,
        resourceId: item.resource_id,
        requestId: item.request_id,
        decision: overrideTarget,
        reason: trimmed,
        expectedVersion: item.version,
      });
      if (result.request_id !== item.request_id || result.version !== item.version + 1 ||
          result.decision !== overrideTarget || !result.operation_id) {
        setActionError(locale === "ru" ? "Решение не подтверждено." : "Decision not confirmed.");
        await onReloadLatest(item.request_id);
        return;
      }

      setOverrideReason("");
      setActionSuccess(copy.override.successBanner);
      announce(copy.announcements.overridden);
      await onMutated(item.request_id);
    } catch (err) {
      if (isApiError(err) && err.code === "VERSION_CONFLICT") {
        setConflictDetected(true);
        setActionError(null);
        announce(copy.announcements.conflictReloaded);
        await onReloadLatest(item.request_id);
      } else {
        setActionError(formatMutationError(err));
      }
    } finally {
      sending.current = false;
      setSubmitting(false);
    }
  };

  const handleRefreshOperation = async () => {
    if (!effectiveOperation || refreshingOp || offline) {
      return;
    }
    setRefreshingOp(true);
    setOpRefreshError(null);
    try {
      const res = await readLinkedOperation({
        tenantId,
        resourceId: item.resource_id,
        operationId: effectiveOperation.operation_id,
      });
      if (res.result.operation_id !== effectiveOperation.operation_id) throw Error();
      setLiveOperation({
        operation_id: res.result.operation_id,
        state: res.result.state,
        reason_code: res.result.reason_code,
        observed_at: res.result.observed_at,
      });
    } catch (err) {
      setOpRefreshError(
        isApiError(err)
          ? translateErrorCode(err.code)
          : copy.detail.operationRefreshError,
      );
    } finally {
      setRefreshingOp(false);
    }
  };

  const summary = item.source_summary?.replace(/^Source:\s*/i, "").trim();
  const answer = item.kind === "ADDITIONAL" && /^Manual ADDITIONAL access request[.]?$/i.test(summary ?? "")
    ? undefined : summary;
  const sortedHistory = [...item.history].sort((a, b) => a.seq - b.seq);

  return (
    <article data-s4r6=""
      className="card queue-card stack-sm"
      data-testid="queue-detail-card"
      aria-label={copy.detail.sectionTitle}
      style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
    >
      {/* Header */}
      <div className="row-between row-wrap" style={{ gap: "10px", minWidth: 0 }}>
        <div className="stack-xs" style={{ minWidth: 0 }}>
          <span className="text-xs text-muted">{copy.detail.sectionTitle}</span>
          <h2
            style={{
              margin: 0,
              fontSize: "1.125rem",
              overflowWrap: "anywhere",
            }}
          >
            {formatApplicantLabel(item.applicant_label, locale)}
          </h2>
          <p className="text-sm text-muted" style={{ margin: 0, overflowWrap: "anywhere" }}>
            {sectionName || formatResourceLabel(item.resource_id, copy)} · {copy.kinds[item.kind]}
          </p>
        </div>

        {item.overridden && (
            <StatusBadge
              tone="warn"
              label={copy.states.overriddenBadge}
              testId="queue-detail-overridden-badge"
            />
        )}
      </div>

      {answer && <div className="card-subtle stack-xs" style={{ padding: 10, overflowWrap: "anywhere" }}>
        <small>{locale === "ru" ? "Ответ участника" : "Applicant’s answer"}</small>
        <strong style={{ whiteSpace: "pre-wrap" }}>{answer}</strong>
      </div>}

      {loadingDetail && (
        <p className="text-xs text-muted" role="status" style={{ margin: 0 }}>
          {copy.detail.loadingDetail}
        </p>
      )}

      {/* Stale VERSION_CONFLICT recovery banner */}
      {conflictDetected && (
        <div
          className="state-panel state-panel--warn stack-xs"
          data-testid="queue-version-conflict"
          role="alert"
          aria-live="assertive"
          style={{
            padding: "12px",
            borderRadius: "10px",
            border: "1px solid var(--warning, #B45309)",
            minWidth: 0,
          }}
        >
          <p style={{ margin: 0, fontWeight: 700 }}>{copy.decide.versionConflictTitle}</p>
          <p className="text-sm" style={{ margin: 0 }}>
            {copy.decide.versionConflictBody}
          </p>
          <div>
            <button
              type="button"
              className="btn btn-secondary touch-target"
              data-testid="queue-conflict-reload-btn"
              onClick={() => {
                void onReloadLatest(item.request_id);
              }}
              style={{ minHeight: "44px" }}
            >
              {copy.decide.reloadLatestBtn}
            </button>
          </div>
        </div>
      )}

      {/* Action success / error feedback */}
      {actionSuccess && (
        <div
          className="state-panel state-panel--ok"
          data-testid="queue-action-success"
          role="status"
          aria-live="polite"
          style={{
            padding: "12px",
            borderRadius: "10px",
            border: "1px solid var(--success, #15803D)",
            minWidth: 0,
          }}
        >
          <p style={{ margin: 0, fontWeight: 600 }}>{actionSuccess}</p>
        </div>
      )}

      {actionError && (
        <div
          className="state-panel state-panel--danger"
          data-testid="queue-action-error"
          role="alert"
          aria-live="assertive"
          style={{
            padding: "12px",
            borderRadius: "10px",
            border: "1px solid var(--danger, #B91C1C)",
            minWidth: 0,
          }}
        >
          <p style={{ margin: 0, fontWeight: 600 }}>{actionError}</p>
        </div>
      )}

      {/* Three independent axes: System Decision vs Linked Operation vs Telegram Observation */}
      <section
        className="r3-card s4-panel stack-sm"
        aria-label={copy.detail.axesHeading}
        style={{ padding: "12px", borderRadius: "10px", minWidth: 0 }}
      >
        <div className="stack-xs">
          {/* Axis 1: System Decision */}
          <div className="row-between row-wrap" style={{ minWidth: 0, gap: 4, alignItems: "center" }}>
            <span className="text-xs text-muted">{copy.detail.axisSystemDecision}</span>
            <div data-testid="queue-detail-state-badge">
              <StatusBadge
                tone={requestStateTone(item.state)}
                label={copy.states[item.state]}
                testId="queue-axis-decision"
              />
            </div>
            {item.decision_reason && (
              <p className="text-xs" style={{ margin: 0, overflowWrap: "anywhere" }}>
                <strong>{copy.detail.decisionReasonLabel}:</strong> {item.decision_reason}
              </p>
            )}
          </div>

          {/* Axis 2: Linked Operation State */}
          <div className="row-between row-wrap" style={{ minWidth: 0, gap: 4, alignItems: "center" }}>
            <span className="text-xs text-muted">{copy.detail.axisLinkedOperation}</span>
            <div>
              <StatusBadge
                tone={
                  effectiveOperation
                    ? linkedOperationTone(effectiveOperation.state)
                    : "neutral"
                }
                label={
                  effectiveOperation
                    ? copy.operationStates[effectiveOperation.state]
                    : copy.operationStates.NONE
                }
                testId="queue-axis-operation"
              />
            </div>
            {effectiveOperation && (
              <div className="stack-xs text-xs text-muted" style={{ minWidth: 0 }}>
                <span>
                  {copy.detail.operationObservedLabel}:{" "}
                  {formatUtcDateTime(effectiveOperation.observed_at)}
                </span>
                <div>
                  <button
                    type="button"
                    className="btn btn-ghost touch-target"
                    data-testid="queue-refresh-operation-btn"
                    disabled={refreshingOp || offline}
                    onClick={() => {
                      void handleRefreshOperation();
                    }}
                    style={{ minHeight: "44px", paddingInline: "10px" }}
                  >
                    {refreshingOp
                      ? copy.detail.refreshingOperationBtn
                      : copy.detail.refreshOperationBtn}
                  </button>
                </div>
                {opRefreshError && (
                  <span style={{ color: "var(--danger, #B91C1C)" }}>{opRefreshError}</span>
                )}
              </div>
            )}
          </div>

          {!sectionName && <div className="row-between row-wrap" style={{ minWidth: 0, gap: 4, alignItems: "center" }}>
            <span className="text-xs text-muted">{copy.detail.axisTelegramObservation}</span>
            <div>
              <StatusBadge
                tone={telegramObservationTone(item.telegram_observation)}
                label={copy.telegramObservations[item.telegram_observation]}
                testId="queue-axis-telegram"
              />
            </div>
            {!spaceRequest && item.state === "APPROVED" && item.telegram_observation !== "PRESENT" && (
              <p
                className="text-xs text-muted"
                data-testid="queue-approved-not-present-note"
                style={{ margin: 0, overflowWrap: "anywhere" }}
              >
                {copy.detail.approvedNotPresentNote}
              </p>
            )}
          </div>}
        </div>
      </section>

      {!offline && !loadingDetail && !submitting && item.kind === "JOIN" && item.state === "APPROVED" &&
        tenantId.startsWith("ft-project-") && item.tenant_id === tenantId && (
          <MemberCatalogControl projectId={tenantId} joinId={item.request_id} locale={locale} />
        )}

      {/* Reviewer Initial Decision Actions (PENDING + CR-07.request.decide.v1) */}
      {(canDecide || canOverride) && <small>{locale === "ru"
        ? "Решение по заявке и фактическое участие проверяются отдельно."
        : "The request decision and actual membership are checked separately."}</small>}
      {canDecide && (
        <section
          className="stack-sm"
          data-testid="queue-decide-section"
          aria-label={copy.decide.actionsHeading}
          style={{ minWidth: 0 }}
        >
          <h3 style={{ margin: 0, fontSize: "0.95rem" }}>{copy.decide.actionsHeading}</h3>

          {offline && (
            <p className="text-xs text-muted" style={{ margin: 0 }}>
              {copy.decide.offlineDisabledNote}
            </p>
          )}

          {activeDialog === null && (
            <div className="row-wrap" style={{ gap: "10px" }}>
              <button
                type="button"
                className="btn btn-primary btn-ok touch-target"
                data-testid="queue-approve-open"
                disabled={submitting || offline}
                onClick={() => handleOpenDialog("APPROVE")}
                style={{ minHeight: "44px", minWidth: "120px" }}
              >
                {copy.decide.approveOpenBtn}
              </button>
              <button
                type="button"
                className="btn btn-danger touch-target"
                data-testid="queue-decline-open"
                disabled={submitting || offline}
                onClick={() => handleOpenDialog("DECLINE")}
                style={{ minHeight: "44px", minWidth: "120px" }}
              >
                {copy.decide.declineOpenBtn}
              </button>
            </div>
          )}

          {activeDialog === "APPROVE" && (
            <SafeDialog open title={copy.decide.approveConfirmTitle}
              description={formatApplicantLabel(item.applicant_label, locale)}
              onClose={() => { if (!submitting) handleOpenDialog(null); }}>
              <div className="r4-form stack-sm" data-testid="queue-approve-dialog">
              {actionError && <p role="alert">{actionError}</p>}
              <p className="text-sm text-muted" style={{ margin: 0 }}>
                {spaceRequest ? spaceHint : copy.decide.approveConfirmBody}
              </p>
              <div className="stack-xs" style={{ minWidth: 0 }}>
                <label className="field-label" htmlFor="queue-approve-reason-input">
                  {copy.decide.approveReasonLabel}
                </label>
                <textarea
                  id="queue-approve-reason-input"
                  className="field-input"
                  data-testid="queue-approve-reason"
                  rows={2}
                  maxLength={2048}
                  value={approveReason}
                  placeholder={copy.decide.approveReasonPlaceholder}
                  disabled={submitting}
                  onChange={(e) => setApproveReason(e.target.value)}
                  style={{
                    width: "100%",
                    maxWidth: "100%",
                    minHeight: "64px",
                    boxSizing: "border-box",
                  }}
                />
              </div>
              <div className="row-wrap" style={{ gap: "8px" }}>
                <button
                  type="button"
                  className="btn btn-primary btn-ok touch-target"
                  data-testid="queue-approve-confirm"
                  disabled={submitting || offline}
                  onClick={() => {
                    void handleConfirmDecision("APPROVE");
                  }}
                  style={{ minHeight: "44px" }}
                >
                  {submitting ? copy.decide.submittingBtn : copy.decide.approveConfirmBtn}
                </button>
                <button
                  type="button"
                  className="btn btn-secondary touch-target"
                  data-testid="queue-approve-cancel"
                  disabled={submitting}
                  onClick={() => handleOpenDialog(null)}
                  style={{ minHeight: "44px" }}
                >
                  {copy.decide.cancelBtn}
                </button>
              </div>
              </div>
            </SafeDialog>
          )}

          {activeDialog === "DECLINE" && (
            <SafeDialog open title={copy.decide.declineConfirmTitle}
              description={formatApplicantLabel(item.applicant_label, locale)}
              onClose={() => { if (!submitting) handleOpenDialog(null); }}>
              <div className="r4-form stack-sm" data-testid="queue-decline-dialog">
              {actionError && <p role="alert">{actionError}</p>}
              <p className="text-sm text-muted" style={{ margin: 0 }}>
                {copy.decide.declineConfirmBody}
              </p>
              <div className="stack-xs" style={{ minWidth: 0 }}>
                <label className="field-label" htmlFor="queue-decline-reason-input">
                  {copy.decide.declineReasonLabel}
                </label>
                <textarea
                  id="queue-decline-reason-input"
                  className="field-input"
                  data-testid="queue-decline-reason"
                  rows={3}
                  maxLength={2048}
                  required
                  value={declineReason}
                  placeholder={copy.decide.declineReasonPlaceholder}
                  disabled={submitting}
                  onChange={(e) => setDeclineReason(e.target.value)}
                  style={{
                    width: "100%",
                    maxWidth: "100%",
                    minHeight: "76px",
                    boxSizing: "border-box",
                  }}
                />
              </div>
              <div className="row-wrap" style={{ gap: "8px" }}>
                <button
                  type="button"
                  className="btn btn-danger touch-target"
                  data-testid="queue-decline-confirm"
                  disabled={submitting || offline || !declineReason.trim() || hasForbiddenReasonChars(declineReason.trim())}
                  onClick={() => {
                    void handleConfirmDecision("DECLINE");
                  }}
                  style={{ minHeight: "44px" }}
                >
                  {submitting ? copy.decide.submittingBtn : copy.decide.declineConfirmBtn}
                </button>
                <button
                  type="button"
                  className="btn btn-secondary touch-target"
                  data-testid="queue-decline-cancel"
                  disabled={submitting}
                  onClick={() => handleOpenDialog(null)}
                  style={{ minHeight: "44px" }}
                >
                  {copy.decide.cancelBtn}
                </button>
              </div>
              </div>
            </SafeDialog>
          )}
        </section>
      )}

      {/* Read-only hint when request is PENDING but caller lacks decide capability */}
      {item.state === "PENDING" && !canDecide && (
        <p className="text-sm text-muted" data-testid="queue-readonly-hint" style={{ margin: 0 }}>
          {copy.detail.readOnlyHint}
        </p>
      )}

      {/* Owner-only Override Panel (strictly gated on CR-07.request.override.v1) */}
      {canOverride && (
        <section
          className="queue-confirm-box card-subtle stack-sm"
          data-testid="queue-override-panel"
          aria-label={copy.override.heading}
          style={{
            padding: "12px",
            borderRadius: "10px",
            border: "1px solid var(--warning, #B45309)",
            minWidth: 0,
          }}
        >
          <div className="stack-xs">
            <h3 style={{ margin: 0, fontSize: "0.95rem" }}>{copy.override.heading}</h3>
            <p className="text-xs text-muted" style={{ margin: 0 }}>
              {copy.override.subtitle}
            </p>
          </div>

          {offline && (
            <p className="text-xs text-muted" style={{ margin: 0 }}>
              {copy.decide.offlineDisabledNote}
            </p>
          )}

          <div className="stack-xs" style={{ minWidth: 0 }}>
            <span className="field-label">{copy.override.targetDecisionLabel}</span>
            <div className="row-wrap" style={{ gap: "8px" }}>
              <button
                type="button"
                className={
                  overrideTarget === "APPROVE"
                    ? "btn btn-primary btn-ok touch-target"
                    : "btn btn-secondary touch-target"
                }
                data-testid="queue-override-target-approve"
                aria-pressed={overrideTarget === "APPROVE"}
                disabled={item.state === "APPROVED" || submitting || offline}
                onClick={() => {
                  setOverrideTarget("APPROVE");
                  setActionError(null);
                }}
                style={{ minHeight: "44px" }}
              >
                {copy.override.optionApprove}
              </button>
              <button
                type="button"
                className={
                  overrideTarget === "DECLINE"
                    ? "btn btn-danger touch-target"
                    : "btn btn-secondary touch-target"
                }
                data-testid="queue-override-target-decline"
                aria-pressed={overrideTarget === "DECLINE"}
                disabled={item.state === "DECLINED" || submitting || offline}
                onClick={() => {
                  setOverrideTarget("DECLINE");
                  setActionError(null);
                }}
                style={{ minHeight: "44px" }}
              >
                {copy.override.optionDecline}
              </button>
            </div>
          </div>

          <div className="stack-xs" style={{ minWidth: 0 }}>
            <label className="field-label" htmlFor="queue-override-reason-input">
              {copy.override.reasonLabel}
            </label>
            <textarea
              id="queue-override-reason-input"
              className="field-input"
              data-testid="queue-override-reason"
              rows={3}
              maxLength={2048}
              required
              value={overrideReason}
              placeholder={copy.override.reasonPlaceholder}
              disabled={submitting || offline}
              onChange={(e) => setOverrideReason(e.target.value)}
              style={{
                width: "100%",
                maxWidth: "100%",
                minHeight: "76px",
                boxSizing: "border-box",
              }}
            />
          </div>

          <div>
            <button
              type="button"
              className="btn btn-primary touch-target"
              data-testid="queue-override-confirm"
              disabled={submitting || offline || !overrideReason.trim() || overrideTarget !== defaultOppositeDecision(item.state)}
              onClick={() => {
                const target = overrideTarget === "APPROVE" ? copy.override.optionApprove : copy.override.optionDecline;
                if (window.confirm([copy.override.heading, item.applicant_label, target, overrideReason.trim()].join("\n"))) {
                  void handleConfirmOverride();
                }
              }}
              style={{ minHeight: "44px" }}
            >
              {submitting ? copy.override.submittingBtn : copy.override.confirmBtn}
            </button>
          </div>
        </section>
      )}

      <section className="card-subtle stack-xs" data-testid="admission-result">
        {checkedAt && <small>{locale === "ru" ? "Данные запрошены" : "Status checked"} · {formatUtcDateTime(checkedAt)}</small>}
        <button type="button" className="btn touch-target" disabled={offline || submitting || loadingDetail}
          onClick={() => { setLiveOperation(null); void onReloadLatest(item.request_id); }}>
          {locale === "ru" ? "Проверить результат допуска" : "Check admission result"}
        </button>
      </section>

      {/* Next step guidance */}
      <section
        className="card-subtle stack-xs"
        data-testid="queue-next-step"
        style={{ padding: "12px", borderRadius: "10px", minWidth: 0 }}
      >
        <h3 style={{ margin: 0, fontSize: "0.9rem" }}>{copy.detail.nextStepHeading}</h3>
        <p className="text-sm" style={{ margin: 0, overflowWrap: "anywhere" }}>
          {spaceRequest ? spaceHint : formatNextStepLabel(item.next_step, copy)}
        </p>
        {onOpenEntryControl && (
          <div>
            <button
              type="button"
              className="btn btn-secondary touch-target"
              data-testid="queue-open-entry-control-btn"
              onClick={onOpenEntryControl}
              style={{ minHeight: "44px" }}
            >
              {copy.openEntryControlBtn}
            </button>
          </div>
        )}
      </section>

      <details style={{ overflowWrap: "anywhere" }}>
        <summary>{locale === "ru" ? "Сведения о заявке" : "Request details"}</summary>
        <p>{copy.detail.spaceLabel} · {item.resource_id}</p>
        {effectiveOperation && <div className="stack-xs">
          <span className="mono-id" style={{ overflowWrap: "anywhere" }}>
            {copy.detail.operationIdLabel}: {effectiveOperation.operation_id}
          </span>
          {effectiveOperation.reason_code && (
            <span style={{ overflowWrap: "anywhere" }}>
              {copy.detail.operationReasonLabel}: {effectiveOperation.reason_code}
            </span>
          )}
        </div>}
        <dl className="status-dl" style={{ margin: 0 }}>
          <div className="status-dl-row">
            <dt>{copy.detail.onboardingLabel}</dt>
            <dd>{formatOnboardingStateLabel(item.onboarding_state, copy)}</dd>
          </div>
          <div className="status-dl-row">
            <dt>{copy.detail.entryModeLabel}</dt>
            <dd>{formatEntryModeLabel(item.entry_mode, copy)}</dd>
          </div>
          <div className="status-dl-row">
            <dt>{copy.detail.versionLabel}</dt>
            <dd>v{item.version}</dd>
          </div>
          <div className="status-dl-row">
            <dt>{copy.detail.createdAtLabel}</dt>
            <dd>{formatUtcDateTime(item.created_at)}</dd>
          </div>
          <div className="status-dl-row">
            <dt>{copy.detail.updatedAtLabel}</dt>
            <dd>{formatUtcDateTime(item.updated_at)}</dd>
          </div>
          {item.decided_at && (
            <div className="status-dl-row">
              <dt>{copy.detail.decidedAtLabel}</dt>
              <dd>{formatUtcDateTime(item.decided_at)}</dd>
            </div>
          )}
        </dl>
      </details>

      {/* Immutable Decision History */}
      <section
        className="stack-sm"
        aria-label={copy.history.heading}
        style={{ minWidth: 0 }}
      >
        <h3 style={{ margin: 0, fontSize: "0.95rem" }}>{copy.history.heading}</h3>

        {sortedHistory.length === 0 ? (
          <p className="text-sm text-muted" style={{ margin: 0 }}>
            {copy.history.emptyBody}
          </p>
        ) : (
          <ol
            className="queue-history s4r6-list"
            data-testid="queue-history-list"
            style={{
              listStyle: "none",
              margin: 0,
              padding: 0,
              minWidth: 0,
            }}
          >
            {sortedHistory.map((entry) => (
              <li
                key={`${entry.seq}-${entry.version_after}`}
                className="card-subtle stack-xs"
                data-testid={`queue-history-entry-${entry.seq}`}
                style={{
                  padding: "10px 12px",
                  borderRadius: "8px",
                  border: "1px solid var(--border-subtle, #E2E8F0)",
                  minWidth: 0,
                }}
              >
                <div className="row-between row-wrap" style={{ gap: "6px", minWidth: 0 }}>
                  <div className="row-wrap" style={{ gap: "6px", alignItems: "center" }}>
                    <StatusBadge
                      tone={historyActionTone(entry.action)}
                      label={copy.historyActions[entry.action]}
                    />
                    <span className="text-xs text-muted">
                      {entry.from_state
                        ? `${copy.states[entry.from_state]} → ${copy.states[entry.to_state]}`
                        : copy.states[entry.to_state]}
                    </span>
                  </div>
                  <span className="text-xs text-muted">
                    {formatUtcDateTime(entry.created_at)}
                  </span>
                </div>

                <div className="row-wrap text-xs text-muted" style={{ gap: "10px" }}>
                  <span>
                    {copy.history.actorLabel}: {formatRoleLabel(entry.actor_role_label, copy)}
                  </span>
                  <span>
                    {copy.history.versionPrefix} v{entry.version_after}
                  </span>
                </div>

                {entry.reason && (
                  <p className="text-sm" style={{ margin: 0, overflowWrap: "anywhere" }}>
                    <strong>{copy.history.reasonLabel}:</strong> {entry.action === "AUTO_ENQUEUE" &&
                      /^Enqueued from onboarding submission\.?$/i.test(entry.reason.trim())
                      ? (locale === "ru" ? "Участник отправил анкету" : "Application submitted")
                      : entry.reason}
                  </p>
                )}

                {entry.operation_id && (
                  <details className="text-xs text-muted" style={{ overflowWrap: "anywhere" }}>
                    <summary>{copy.history.operationLabel}</summary>
                    {entry.operation_id}
                  </details>
                )}
              </li>
            ))}
          </ol>
        )}
      </section>
    </article>
  );
}

export default AccessRequestDetailCard;
