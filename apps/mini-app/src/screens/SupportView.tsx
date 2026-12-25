/**
 * DEV-36 S3 Support Tickets, Appeals & OP Escalation Workspace (`/app/support`).
 *
 * Server-backed workspace wired to:
 * - `CR-19.portal.projection.v1`
 * - `CR-11.ticket.{create,assign,reply,escalate,close,reopen,link_diagnostic}.v1`
 * - `CR-11.appeal.review.v1`
 * - `CR-14.op.case.open.v1`, `CR-14.op.jit.{request,decide,revoke}.v1`
 * - `CR-10.op.case.diagnostics.read.v1`
 *
 * Resets transient banners on locale switch (`ru <-> en`), enforces fail-closed
 * `FORBIDDEN` / `OFFLINE_LIMITED` handling, and stays overflow-safe at 320px.
 */
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { isApiError } from "../api/client";
import {
  assignSupportTicket,
  closeSupportTicket,
  createSupportTicket,
  decideOpJit,
  escalateSupportTicket,
  fetchPortalProjection,
  linkTicketDiagnostic,
  openOpCase,
  readOpCaseDiagnostics,
  reopenSupportTicket,
  replySupportTicket,
  requestOpJit,
  reviewSupportAppeal,
  revokeOpJit,
  type AppealDecision,
  type OpDiagnosticsReadResult,
  type OpJitDecision,
  type PortalProjectionResult,
  type TicketKind,
  type TicketMessageVisibility,
} from "../api/portal";
import type { ApiError } from "../api/types";
import { useLiveAnnouncer } from "../components/LiveAnnouncer";
import {
  ErrorState,
  LoadingState,
  OfflineLimitedBanner,
} from "../components/StateViews";
import { StatusBadge } from "../components/StatusBadge";
import { SupportOpCasePanel } from "../components/SupportOpCasePanel";
import { SupportTicketsPanel } from "../components/SupportTicketsPanel";
import { useI18n } from "../i18n";
import { PORTAL_COPY, mapPortalErrorCode } from "../i18n/portalCopy";

export interface PortalScreenProps {
  readonly locale: "ru" | "en";
  readonly activeTenantId: string;
  readonly subjectId: string;
  readonly permittedActions: readonly string[];
}

type LoadPhase = "LOADING" | "READY" | "FORBIDDEN" | "OFFLINE_LIMITED" | "ERROR";

function isVersionConflictCode(code: string): boolean {
  return (
    code === "VERSION_CONFLICT" ||
    code === "PLAN_VERSION_CONFLICT" ||
    code === "EXPECTED_VERSION_MISMATCH"
  );
}

import { PersonalHelp } from "../components/PersonalHelp";

export function SupportView(props: PortalScreenProps & { openProjects?: () => void }) {
  const { locale, activeTenantId, permittedActions } = props;
  const { translateErrorCode } = useI18n();
  const copy = PORTAL_COPY[locale];
  const { announce } = useLiveAnnouncer();

  const [phase, setPhase] = useState<LoadPhase>("LOADING");
  const [projection, setProjection] = useState<PortalProjectionResult | null>(null);
  const [loadError, setLoadError] = useState<ApiError | null>(null);
  const [selectedTicketId, setSelectedTicketId] = useState<string>("");
  const [lastDiagnostics, setLastDiagnostics] =
    useState<OpDiagnosticsReadResult | null>(null);

  const [busy, setBusy] = useState<boolean>(false);
  const [feedback, setFeedback] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const selectedTicketRef = useRef<string>("");
  const prevTenantRef = useRef<string>(activeTenantId);
  const loadedAnnouncementRef = useRef(copy.announcements.supportLoaded);
  loadedAnnouncementRef.current = copy.announcements.supportLoaded;

  // Clear transient banners on locale switch so RU text never leaks into EN.
  useEffect(() => {
    setFeedback(null);
    setError(null);
  }, [locale]);

  useEffect(() => {
    if (prevTenantRef.current !== activeTenantId) {
      prevTenantRef.current = activeTenantId;
      selectedTicketRef.current = "";
      setSelectedTicketId("");
      setLastDiagnostics(null);
      setFeedback(null);
      setError(null);
    }
  }, [activeTenantId]);

  const mapActionError = useCallback(
    (err: unknown): string => {
      if (!isApiError(err)) {
        return copy.errors.genericActionError;
      }
      if (err.offline || err.code === "NETWORK_OFFLINE") {
        return copy.errors.offlineReadOnly;
      }
      return mapPortalErrorCode(err.code, copy, translateErrorCode);
    },
    [copy, translateErrorCode],
  );

  const loadWorkspace = useCallback(
    async (opts?: {
      readonly preferredTicketId?: string | null;
      readonly silent?: boolean;
      readonly signal?: AbortSignal;
    }) => {
      if (!opts?.silent) {
        setPhase("LOADING");
        setLoadError(null);
      }

      try {
        const env = await fetchPortalProjection(activeTenantId, {
          signal: opts?.signal,
        });
        if (opts?.signal?.aborted) {
          return;
        }
        const data = env.result;
        setProjection(data);

        const candidateId =
          opts?.preferredTicketId ?? selectedTicketRef.current;
        const found = candidateId
          ? data.tickets.find((t) => t.ticket_id === candidateId)
          : undefined;
        const nextTicketId = found
          ? found.ticket_id
          : (data.tickets[0]?.ticket_id ?? "");
        selectedTicketRef.current = nextTicketId;
        setSelectedTicketId(nextTicketId);

        setPhase("READY");
        if (!opts?.silent) {
          announce(loadedAnnouncementRef.current);
        }
      } catch (err) {
        if (opts?.signal?.aborted) {
          return;
        }
        if (isApiError(err)) {
          setLoadError(err);
          if (
            err.httpStatus === 403 ||
            err.httpStatus === 404 ||
            err.code === "FORBIDDEN" ||
            err.code === "UNAUTHORIZED"
          ) {
            setPhase("FORBIDDEN");
            return;
          }
          if (err.offline || err.code === "NETWORK_OFFLINE") {
            setPhase("OFFLINE_LIMITED");
            return;
          }
        } else {
          setLoadError({
            code: "INVALID_REQUEST",
            retryable: true,
          });
        }
        setPhase("ERROR");
      }
    },
    [activeTenantId, announce],
  );

  useEffect(() => {
    const controller = new AbortController();
    void loadWorkspace({ signal: controller.signal });
    return () => {
      controller.abort();
    };
  }, [loadWorkspace]);

  const effectivePermitted = useMemo(() => {
    const set = new Set<string>(permittedActions);
    if (projection) {
      for (const action of projection.permitted_actions) {
        set.add(action);
      }
    }
    return set;
  }, [permittedActions, projection]);

  const isTeam =
    effectivePermitted.has("portal.support.manage") ||
    effectivePermitted.has("support.ticket.manage") ||
    effectivePermitted.has("portal.support.appeal_review") ||
    effectivePermitted.has("moderation.case.act");

  const canAppeal =
    effectivePermitted.has("portal.support.appeal_review") ||
    effectivePermitted.has("support.appeal.review") ||
    isTeam;

  const isOpEligible =
    Boolean(projection?.op_eligible) ||
    effectivePermitted.has("portal.op.read") ||
    effectivePermitted.has("portal.op.case") ||
    effectivePermitted.has("portal.op.jit_authorize");

  const isOffline = phase === "OFFLINE_LIMITED";

  const diagnosticsList = useMemo(() => {
    if (!projection) {
      return [];
    }
    return projection.diagnostic_refs.length > 0
      ? projection.diagnostic_refs
      : projection.redacted_diagnostics;
  }, [projection]);

  const ticketVersionFor = useCallback(
    (ticketId: string): number => {
      const found = projection?.tickets.find((t) => t.ticket_id === ticketId);
      return Math.max(1, found?.version ?? 1);
    },
    [projection],
  );

  const runAction = useCallback(
    async (
      fn: () => Promise<{ preferredTicketId?: string | null; message: string }>,
      opts?: { readonly clearDiagnosticsOnError?: boolean },
    ) => {
      if (isOffline) {
        setError(copy.errors.offlineReadOnly);
        return;
      }
      if (busy) {
        return;
      }
      setBusy(true);
      setFeedback(null);
      setError(null);
      try {
        const outcome = await fn();
        setFeedback(outcome.message);
        await loadWorkspace({
          preferredTicketId: outcome.preferredTicketId,
          silent: true,
        });
      } catch (err) {
        if (opts?.clearDiagnosticsOnError) {
          setLastDiagnostics(null);
        }
        if (isApiError(err) && isVersionConflictCode(err.code)) {
          await loadWorkspace({ silent: true });
        }
        setError(mapActionError(err));
      } finally {
        setBusy(false);
      }
    },
    [busy, copy.errors.offlineReadOnly, isOffline, loadWorkspace, mapActionError],
  );

  const handleSelectTicket = useCallback((ticketId: string) => {
    selectedTicketRef.current = ticketId;
    setSelectedTicketId(ticketId);
  }, []);

  const handleCreateTicket = useCallback(
    (p: {
      communityId: string;
      kind: TicketKind;
      subjectTitle: string;
      body: string;
      restrictionId?: string | null;
    }) => {
      void runAction(async () => {
        const res = await createSupportTicket(activeTenantId, {
          communityId: p.communityId || projection?.community_id || "comm-alpha",
          kind: p.kind,
          subjectTitle: p.subjectTitle,
          body: p.body,
          restrictionId: p.restrictionId,
          expectedVersion: Math.max(1, projection?.state_version ?? 1),
        });
        const newId = res.result.ticket.ticket_id;
        selectedTicketRef.current = newId;
        setSelectedTicketId(newId);
        return {
          preferredTicketId: newId,
          message: copy.support.ticketCreated,
        };
      });
    },
    [activeTenantId, copy.support.ticketCreated, projection, runAction],
  );

  const handleAssignTicket = useCallback(
    (ticketId: string, assigneeId: string, reasonCode: string) => {
      void runAction(async () => {
        await assignSupportTicket(activeTenantId, {
          ticketId,
          assigneeId,
          reasonCode,
          expectedVersion: ticketVersionFor(ticketId),
        });
        return {
          preferredTicketId: ticketId,
          message: copy.support.ticketAssigned,
        };
      });
    },
    [activeTenantId, copy.support.ticketAssigned, runAction, ticketVersionFor],
  );

  const handleReplyTicket = useCallback(
    (ticketId: string, body: string, visibility: TicketMessageVisibility) => {
      void runAction(async () => {
        await replySupportTicket(activeTenantId, {
          ticketId,
          body,
          visibility,
          expectedVersion: ticketVersionFor(ticketId),
        });
        return {
          preferredTicketId: ticketId,
          message: copy.support.ticketReplied,
        };
      });
    },
    [activeTenantId, copy.support.ticketReplied, runAction, ticketVersionFor],
  );

  const handleEscalateTicket = useCallback(
    (ticketId: string, targetQueueId: string, reasonCode: string) => {
      void runAction(async () => {
        await escalateSupportTicket(activeTenantId, {
          ticketId,
          targetQueueId,
          reasonCode,
          expectedVersion: ticketVersionFor(ticketId),
        });
        return {
          preferredTicketId: ticketId,
          message: copy.support.ticketEscalated,
        };
      });
    },
    [activeTenantId, copy.support.ticketEscalated, runAction, ticketVersionFor],
  );

  const handleCloseTicket = useCallback(
    (ticketId: string, resolutionNote: string) => {
      void runAction(async () => {
        await closeSupportTicket(activeTenantId, {
          ticketId,
          resolutionNote,
          expectedVersion: ticketVersionFor(ticketId),
        });
        return {
          preferredTicketId: ticketId,
          message: copy.support.ticketClosed,
        };
      });
    },
    [activeTenantId, copy.support.ticketClosed, runAction, ticketVersionFor],
  );

  const handleReopenTicket = useCallback(
    (ticketId: string, body: string) => {
      void runAction(async () => {
        await reopenSupportTicket(activeTenantId, {
          ticketId,
          body,
          expectedVersion: ticketVersionFor(ticketId),
        });
        return {
          preferredTicketId: ticketId,
          message: copy.support.ticketReopened,
        };
      });
    },
    [activeTenantId, copy.support.ticketReopened, runAction, ticketVersionFor],
  );

  const handleReviewAppeal = useCallback(
    (ticketId: string, decision: AppealDecision, reasonCode: string) => {
      void runAction(async () => {
        await reviewSupportAppeal(activeTenantId, {
          ticketId,
          decision,
          reasonCode,
          expectedVersion: ticketVersionFor(ticketId),
        });
        return {
          preferredTicketId: ticketId,
          message: copy.support.appealReviewed,
        };
      });
    },
    [activeTenantId, copy.support.appealReviewed, runAction, ticketVersionFor],
  );

  const handleLinkDiagnostic = useCallback(
    (ticketId: string, operationId: string) => {
      void runAction(async () => {
        await linkTicketDiagnostic(activeTenantId, {
          ticketId,
          operationId,
          expectedVersion: ticketVersionFor(ticketId),
        });
        return {
          preferredTicketId: ticketId,
          message: copy.support.diagnosticLinked,
        };
      });
    },
    [activeTenantId, copy.support.diagnosticLinked, runAction, ticketVersionFor],
  );

  const handleOpenOpCase = useCallback(
    (
      ticketId: string,
      reason: string,
      targetResourceId: string,
      durationSeconds: number,
    ) => {
      void runAction(async () => {
        await openOpCase(activeTenantId, {
          ticketId,
          reason,
          targetResourceId,
          durationSeconds,
          expectedVersion: Math.max(1, projection?.state_version ?? 1),
        });
        return {
          preferredTicketId: ticketId,
          message: copy.support.opCaseOpened,
        };
      });
    },
    [activeTenantId, copy.support.opCaseOpened, projection, runAction],
  );

  const handleRequestJit = useCallback(
    (
      caseId: string,
      expectedCaseVersion: number,
      actions: readonly string[],
      durationSeconds: number,
    ) => {
      void runAction(async () => {
        await requestOpJit(activeTenantId, {
          caseId,
          expectedCaseVersion: Math.max(1, expectedCaseVersion),
          actions,
          durationSeconds,
        });
        return {
          message: copy.support.opJitRequested,
        };
      });
    },
    [activeTenantId, copy.support.opJitRequested, runAction],
  );

  const handleDecideJit = useCallback(
    (jitId: string, expectedVersion: number, decision: OpJitDecision) => {
      void runAction(async () => {
        await decideOpJit(activeTenantId, {
          jitId,
          expectedVersion: Math.max(1, expectedVersion),
          decision,
        });
        return {
          message: copy.support.opJitDecided,
        };
      });
    },
    [activeTenantId, copy.support.opJitDecided, runAction],
  );

  const handleReadDiagnostics = useCallback(
    (caseId: string, jitGrantId: string, operationId: string) => {
      void runAction(
        async () => {
          const res = await readOpCaseDiagnostics(activeTenantId, {
            operatorCaseId: caseId,
            jitGrantId,
            operationId,
          });
          setLastDiagnostics(res.result);
          return {
            message: copy.support.opDiagnosticsRead,
          };
        },
        { clearDiagnosticsOnError: true },
      );
    },
    [activeTenantId, copy.support.opDiagnosticsRead, runAction],
  );

  const handleRevokeJit = useCallback(
    (
      jitId: string,
      expectedVersion: number,
      closeCase: boolean,
      reason: string,
    ) => {
      void runAction(async () => {
        await revokeOpJit(activeTenantId, {
          jitId,
          expectedVersion: Math.max(1, expectedVersion),
          closeCase,
          reason,
        });
        setLastDiagnostics(null);
        return {
          message: copy.support.opJitRevoked,
        };
      });
    },
    [activeTenantId, copy.support.opJitRevoked, runAction],
  );

  if (props.openProjects && (phase === "FORBIDDEN" || phase === "ERROR")) {
    return <PersonalHelp openProjects={props.openProjects}
      retry={phase === "ERROR" ? () => void loadWorkspace() : undefined} />;
  }
  if (props.openProjects && phase === "LOADING") {
    return <p role="status">Проверяем доступ к обращениям…</p>;
  }
  return (
    <section
      className="portal-workspace stack-md"
      data-testid="support-view"
      aria-label={copy.support.title}
      style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
    >
      {/* Header */}
      <header
        className="card portal-card stack-sm"
        style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
      >
        <div className="row-between row-wrap" style={{ gap: "10px", minWidth: 0 }}>
          <div className="stack-xs" style={{ minWidth: 0 }}>
            <h1 style={{ margin: 0, fontSize: "1.25rem", overflowWrap: "anywhere" }}>
              {copy.support.title}
            </h1>
            <p className="text-sm text-muted" style={{ margin: 0 }}>
              {copy.support.subtitle}
            </p>
          </div>

          <button
            type="button"
            className="btn btn-secondary touch-target"
            data-testid="support-refresh-btn"
            disabled={phase === "LOADING" || busy}
            onClick={() => {
              void loadWorkspace();
            }}
            style={{ minHeight: "44px", minWidth: "44px" }}
          >
            {copy.common.refreshBtn}
          </button>
        </div>

        {/* Support hours banner */}
        {projection && (
          <div
            className="card card-subtle stack-xs"
            data-testid="support-hours-banner"
            style={{ minWidth: 0, boxSizing: "border-box", padding: "12px" }}
          >
            <div className="row-between row-wrap" style={{ gap: "8px", minWidth: 0 }}>
              <strong className="text-sm">{copy.support.hoursHeading}</strong>
              <StatusBadge
                tone={projection.hours.available_now ? "ok" : "warn"}
                label={
                  projection.hours.available_now
                    ? copy.support.availableNow
                    : copy.support.offlineHours
                }
              />
            </div>
            <p className="text-sm text-muted" style={{ margin: 0, overflowWrap: "anywhere" }}>
              {projection.hours.schedule_label} ({projection.hours.timezone}) ·{" "}
              {copy.support.slaPrefix} {projection.hours.response_sla_minutes}{" "}
              {copy.support.slaMinutesSuffix}
            </p>
            {projection.hours.non_urgent_notice && (
              <p className="text-xs text-muted" style={{ margin: 0, overflowWrap: "anywhere" }}>
                {projection.hours.non_urgent_notice}
              </p>
            )}
          </div>
        )}

        {/* Non-claim OBSERVED_ONLY boundary banner */}
        <div
          className="card card-subtle stack-xs"
          data-testid="support-nonclaim-banner"
          role="note"
          style={{ minWidth: 0, boxSizing: "border-box", padding: "12px" }}
        >
          <strong className="text-sm">{copy.common.nonClaimHeading}</strong>
          <p className="text-xs text-muted" style={{ margin: 0, overflowWrap: "anywhere" }}>
            {copy.common.nonClaimNotice}
          </p>
        </div>
      </header>

      {/* Offline limited banner */}
      {isOffline && (
        <OfflineLimitedBanner
          scopeLabel={activeTenantId}
          onRetry={() => {
            void loadWorkspace();
          }}
          testId="support-offline-banner"
        />
      )}

      {/* Loading / Forbidden / Error states */}
      {phase === "LOADING" && (
        <LoadingState
          message={copy.common.loadingMessage}
          testId="support-loading-state"
        />
      )}

      {phase === "FORBIDDEN" && (
        <ErrorState
          code="FORBIDDEN"
          message={copy.common.forbiddenTitle}
          detail={copy.common.forbiddenBody}
          correlationId={loadError?.correlation_id ?? null}
          retryable={false}
          testId="support-forbidden-state"
        />
      )}

      {phase === "ERROR" && (
        <ErrorState
          code={loadError?.code ?? "INVALID_REQUEST"}
          correlationId={loadError?.correlation_id ?? null}
          retryable={loadError?.retryable ?? true}
          onRetry={() => {
            void loadWorkspace();
          }}
          testId="support-error-state"
        />
      )}

      {/* Feedback & error banners */}
      {feedback && (
        <div
          className="card state-panel state-panel--ok"
          data-testid="support-feedback"
          role="status"
          aria-live="polite"
          style={{
            minWidth: 0,
            boxSizing: "border-box",
            border: "1px solid var(--success, #15803D)",
          }}
        >
          <p className="text-sm" style={{ margin: 0, fontWeight: 600 }}>
            {feedback}
          </p>
        </div>
      )}

      {error && (
        <div
          className="card state-panel state-panel--danger"
          data-testid="support-error"
          role="alert"
          aria-live="assertive"
          style={{
            minWidth: 0,
            boxSizing: "border-box",
            border: "1px solid var(--danger, #B91C1C)",
          }}
        >
          <p className="text-sm" style={{ margin: 0, fontWeight: 600 }}>
            {error}
          </p>
        </div>
      )}

      {/* Main Support + OP Panels */}
      {(phase === "READY" || (phase === "OFFLINE_LIMITED" && projection !== null)) &&
        projection !== null && (
          <div className="portal-grid stack-md" style={{ minWidth: 0, maxWidth: "100%" }}>
            <SupportTicketsPanel
              locale={locale}
              busy={busy || isOffline}
              isTeam={isTeam}
              canAppeal={canAppeal}
              hours={projection.hours}
              tickets={projection.tickets}
              restrictions={projection.appealable_restrictions}
              diagnostics={diagnosticsList}
              selectedTicketId={selectedTicketId}
              onSelectTicket={handleSelectTicket}
              onCreateTicket={handleCreateTicket}
              onAssignTicket={handleAssignTicket}
              onReplyTicket={handleReplyTicket}
              onEscalateTicket={handleEscalateTicket}
              onCloseTicket={handleCloseTicket}
              onReopenTicket={handleReopenTicket}
              onReviewAppeal={handleReviewAppeal}
              onLinkDiagnostic={handleLinkDiagnostic}
            />

            <SupportOpCasePanel
              locale={locale}
              busy={busy || isOffline}
              isOpEligible={isOpEligible}
              tickets={projection.tickets}
              diagnostics={diagnosticsList}
              opCases={projection.op_cases}
              jitGrants={projection.jit_grants}
              lastDiagnostics={lastDiagnostics}
              onOpenOpCase={handleOpenOpCase}
              onRequestJit={handleRequestJit}
              onDecideJit={handleDecideJit}
              onReadDiagnostics={handleReadDiagnostics}
              onRevokeJit={handleRevokeJit}
            />
          </div>
        )}
    </section>
  );
}

export default SupportView;
