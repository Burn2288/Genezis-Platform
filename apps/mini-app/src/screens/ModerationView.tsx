/**
 * DEV-33 S3 Moderation Workspace (`/app/moderation`).
 *
 * Server-backed workspace wired to all 7 DEV-33 contracts:
 * - `CR-08.moderation.projection.v1`, `CR-08.moderation.signals.read.v1`, `CR-08.moderation.effective.read.v1`
 * - `CR-08.moderation.signal.record.v1`, `CR-08.moderation.external.set.v1`
 * - `CR-08.restriction.apply.v1`, `CR-08.restriction.lift.v1`
 *
 * Enforces honest signal/proof separation, isolated restriction causes, truthful
 * external readback (`UNKNOWN_EXTERNAL` / `raise_rights_deferred`), locale-safe
 * banner reset on `ru <-> en` toggle, and responsive 320px/1280px layout.
 */
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { isApiError, newRequestId } from "../api/client";
import {
  applyModerationRestriction,
  fetchModerationProjection,
  fetchGroupViolations,
  canLiftGroupRestriction,
  readOwnAppealPath,
  type ModerationRestrictionWire,
  type ModerationRestrictionLiftResult,
  liftModerationRestriction,
  readEffectiveSubject,
  recordModerationSignal,
  setExternalRestrictionFact,
  type EffectiveSubjectWire,
  type ModerationProjectionResult,
  type ModerationSignalKind,
  type ModerationRestrictionApplyResult,
  type RestrictionCause,
  type SignalEvidenceBasis,
} from "../api/moderation";
import { recheckLift } from "../api/liftRecheck";
import { readLinkedOperation, type LinkedOperationReadResult } from "../api/accessQueue";
import { routeToPath } from "../router";
import type { ApiError } from "../api/types";
import { useI18n } from "../i18n";
import { MODERATION_COPY, formatCauseLabel, formatEvidenceBasisLabel } from "../i18n/moderationCopy";
import { StatusBadge } from "../components/StatusBadge";
import {
  ErrorState,
  LoadingState,
  OfflineLimitedBanner,
} from "../components/StateViews";
import { useLiveAnnouncer } from "../components/LiveAnnouncer";
import { ModerationSignalsPanel } from "../components/ModerationSignalsPanel";
import { ModerationMeasuresPanel } from "../components/ModerationMeasuresPanel";
import { ModerationEffectivePanel } from "../components/ModerationEffectivePanel";

export interface ModerationViewProps {
  operatorCommunityId?: string;
  locale: "ru" | "en";
  activeTenantId: string;
  subjectId: string;
  permittedActions: readonly string[];
  onGoEntryControl?: () => void;
}

type LoadPhase = "LOADING" | "READY" | "FORBIDDEN" | "OFFLINE_LIMITED" | "ERROR";

function currentUtcRfc3339Z(): string {
  return new Date().toISOString().replace(/\.\d{3}Z$/, "Z");
}

export function ModerationView(props: ModerationViewProps) {
  const { locale, activeTenantId, permittedActions, onGoEntryControl, operatorCommunityId } = props;
  const { translateErrorCode } = useI18n();
  const copy = MODERATION_COPY[locale];
  const { announce } = useLiveAnnouncer();

  const [phase, setPhase] = useState<LoadPhase>("LOADING");
  const [projection, setProjection] = useState<ModerationProjectionResult | null>(null);
  const [selectedResourceId, setSelectedResourceId] = useState<string>("");
  const [selectedSubjectId, setSelectedSubjectId] = useState<string>("");
  const [explicitEffective, setExplicitEffective] = useState<EffectiveSubjectWire | null>(null);
  const [loadError, setLoadError] = useState<ApiError | null>(null);

  const [mutating, setMutating] = useState<boolean>(false);
  const [feedback, setFeedback] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const selectedResourceRef = useRef<string>("");
  const prevTenantRef = useRef<string>(activeTenantId);

  // Reset transient feedback/error banners when locale changes so RU text never leaks into EN.
  useEffect(() => {
    setFeedback(null);
    setError(null);
  }, [locale]);

  useEffect(() => {
    if (prevTenantRef.current !== activeTenantId) {
      prevTenantRef.current = activeTenantId;
      selectedResourceRef.current = "";
      setSelectedResourceId("");
      setSelectedSubjectId("");
      setExplicitEffective(null);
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
      switch (err.code) {
        case "INVALID_SIGNAL_EVIDENCE_BASIS":
          return copy.errors.invalidSignalEvidenceBasis;
        case "INVALID_TELEGRAM_BOT_FLAG":
          return copy.errors.invalidTelegramBotFlag;
        case "BASIC_GROUP_RESTRICTION_UNSUPPORTED":
          return copy.errors.basicGroupUnsupported;
        case "VERSION_CONFLICT":
        case "MODERATION_VERSION_CONFLICT":
          return copy.errors.versionConflict;
        case "INVALID_STATE":
          return copy.errors.invalidState;
        case "FORBIDDEN":
          return copy.errors.forbiddenAction;
        default:
          return translateErrorCode(err.code);
      }
    },
    [copy.errors, translateErrorCode],
  );

  const loadWorkspace = useCallback(
    async (opts?: {
      readonly resourceId?: string;
      readonly preferredSubjectId?: string;
      readonly silent?: boolean;
      readonly signal?: AbortSignal;
    }) => {
      if (!opts?.silent) {
        setPhase("LOADING");
      }
      setLoadError(null);

      const requestedResourceId =
        opts && "resourceId" in opts
          ? (opts.resourceId ?? "")
          : selectedResourceRef.current;

      try {
        const res = await fetchModerationProjection(activeTenantId, {
          resourceId: requestedResourceId || undefined,
          signal: opts?.signal,
        });
        if (opts?.signal?.aborted) {
          return;
        }
        const proj = res.result;
        if (operatorCommunityId !== undefined && (
          !operatorCommunityId || proj.community_id !== operatorCommunityId ||
          proj.tenant_id !== activeTenantId || !proj.resource_id ||
          (requestedResourceId && requestedResourceId !== proj.resource_id) ||
          !proj.resources.some(item => item.resource_id === proj.resource_id)
        )) {
          setProjection(null);
          setSelectedResourceId("");
          selectedResourceRef.current = "";
          setLoadError({ code: "FORBIDDEN", retryable: false });
          setPhase("FORBIDDEN");
          return;
        }
        setProjection(proj);
        selectedResourceRef.current = proj.resource_id;
        setSelectedResourceId(proj.resource_id);
        setExplicitEffective(null);

        setSelectedSubjectId((prev) => {
          const preferred = opts?.preferredSubjectId?.trim();
          if (
            preferred &&
            proj.effective_subjects.some((s) => s.subject_id === preferred)
          ) {
            return preferred;
          }
          if (prev && proj.effective_subjects.some((s) => s.subject_id === prev)) {
            return prev;
          }
          return proj.effective_subjects[0]?.subject_id ?? "";
        });

        setPhase("READY");
        announce(`${copy.announcements.loadedPrefix} ${proj.signals.length}`);
      } catch (err) {
        if (opts?.signal?.aborted) {
          return;
        }
        if (operatorCommunityId !== undefined) {
          setProjection(null);
          setExplicitEffective(null);
        }
        if (isApiError(err)) {
          setLoadError(err);
          if (err.offline || err.code === "NETWORK_OFFLINE") {
            setPhase("OFFLINE_LIMITED");
            return;
          }
          if (err.code === "FORBIDDEN" || err.httpStatus === 403) {
            setPhase("FORBIDDEN");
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
    [activeTenantId, operatorCommunityId, announce, copy.announcements.loadedPrefix],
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

  const canRestrict = operatorCommunityId === undefined
    ? effectivePermitted.has("moderation.restrict")
    : projection?.permitted_actions.includes("moderation.restrict") === true;
  const isOffline = phase === "OFFLINE_LIMITED";

  const activeResourceId =
    selectedResourceId || projection?.resource_id || (operatorCommunityId === undefined ? "res-alpha-1" : "");

  const activeResource = useMemo(() => {
    if (!projection) {
      return null;
    }
    return (
      projection.resources.find((r) => r.resource_id === activeResourceId) ??
      projection.resources[0] ??
      null
    );
  }, [projection, activeResourceId]);

  const selectedEffective = useMemo<EffectiveSubjectWire | null>(() => {
    if (
      explicitEffective &&
      explicitEffective.subject_id === selectedSubjectId &&
      explicitEffective.resource_id === activeResourceId
    ) {
      return explicitEffective;
    }
    if (!projection) {
      return null;
    }
    return (
      projection.effective_subjects.find((s) => s.subject_id === selectedSubjectId) ??
      projection.effective_subjects[0] ??
      null
    );
  }, [explicitEffective, projection, selectedSubjectId, activeResourceId]);

  const handleResourceChange = (nextResourceId: string) => {
    selectedResourceRef.current = nextResourceId;
    setSelectedResourceId(nextResourceId);
    setSelectedSubjectId("");
    setExplicitEffective(null);
    setFeedback(null);
    setError(null);
    void loadWorkspace({ resourceId: nextResourceId, silent: true });
  };

  const handleSelectSubject = (nextSubjectId: string) => {
    setSelectedSubjectId(nextSubjectId);
    setExplicitEffective(null);
  };

  const handleRecordSignal = async (input: {
    subjectId: string;
    kind: ModerationSignalKind;
    evidenceBasis: SignalEvidenceBasis;
    provenance: string;
    sourceEventId: string;
    telegramIsBot: boolean;
    summary: string;
  }): Promise<void> => {
    if (isOffline || mutating) {
      return;
    }
    setMutating(true);
    setFeedback(null);
    setError(null);

    try {
      const nowUtc = currentUtcRfc3339Z();
      const expectedVersion = Math.max(1, projection?.moderation_version ?? 1);
      await recordModerationSignal(activeTenantId, {
        resourceId: activeResourceId,
        subjectId: input.subjectId,
        kind: input.kind,
        provenance: input.provenance.trim() || "moderator.ui.v1",
        evidenceBasis: input.evidenceBasis,
        sourceEventId: input.sourceEventId.trim() || newRequestId("evt-mod"),
        observedAt: nowUtc,
        watermarkAt: nowUtc,
        telegramIsBot: input.telegramIsBot,
        summary: input.summary,
        expectedVersion,
      });
      setFeedback(copy.feedback.signalRecorded);
      announce(copy.announcements.signalRecorded);
      await loadWorkspace({
        resourceId: activeResourceId,
        preferredSubjectId: input.subjectId,
        silent: true,
      });
    } catch (err) {
      if (
        isApiError(err) &&
        (err.code === "VERSION_CONFLICT" || err.code === "MODERATION_VERSION_CONFLICT")
      ) {
        await loadWorkspace({ resourceId: activeResourceId, silent: true });
      }
      setError(mapActionError(err));
    } finally {
      setMutating(false);
    }
  };

  const handleApplyRestriction = async (input: {
    subjectSelector: string;
    cause: RestrictionCause;
    until: string;
    reason: string;
  }): Promise<void> => {
    if (isOffline || mutating) {
      return;
    }
    setMutating(true);
    setFeedback(null);
    setError(null);

    try {
      const expectedVersion = Math.max(
        1,
        activeResource?.policy_version ?? projection?.resource_policy_version ?? 1,
      );
      await applyModerationRestriction(activeTenantId, {
        resourceId: activeResourceId,
        subjectSelector: input.subjectSelector,
        cause: input.cause,
        until: input.until,
        reason: input.reason,
        expectedVersion,
      });
      setFeedback(copy.feedback.restrictionApplied);
      announce(copy.announcements.restrictionApplied);
      await loadWorkspace({
        resourceId: activeResourceId,
        preferredSubjectId: input.subjectSelector,
        silent: true,
      });
    } catch (err) {
      if (isApiError(err) && err.code === "VERSION_CONFLICT") {
        await loadWorkspace({ resourceId: activeResourceId, silent: true });
      }
      setError(mapActionError(err));
    } finally {
      setMutating(false);
    }
  };

  const handleLiftRestriction = async (input: {
    restrictionId: string;
    version: number;
    reason: string;
  }): Promise<void> => {
    if (isOffline || mutating) {
      return;
    }
    setMutating(true);
    setFeedback(null);
    setError(null);

    try {
      const targetRec = projection?.restrictions.find((r) => r.id === input.restrictionId);
      await liftModerationRestriction(activeTenantId, {
        restrictionId: input.restrictionId,
        reason: input.reason,
        expectedVersion: Math.max(1, input.version),
        resourceId: targetRec?.resource_id ?? activeResourceId,
      });
      const message = locale === "ru"
        ? "Мера снята в GENEZIS. Отсутствие ограничения в Telegram пока не подтверждено."
        : "Measure lifted in GENEZIS. Telegram has not confirmed that the restriction is absent.";
      setFeedback(message);
      announce(message);
      await loadWorkspace({
        resourceId: activeResourceId,
        preferredSubjectId: targetRec?.subject_id,
        silent: true,
      });
    } catch (err) {
      if (isApiError(err) && err.code === "VERSION_CONFLICT") {
        await loadWorkspace({ resourceId: activeResourceId, silent: true });
      }
      setError(mapActionError(err));
    } finally {
      setMutating(false);
    }
  };

  const handleRefreshEffective = async (targetSubjectId: string): Promise<void> => {
    if (isOffline || mutating || !targetSubjectId.trim()) {
      return;
    }
    setMutating(true);
    setFeedback(null);
    setError(null);

    try {
      const res = await readEffectiveSubject(activeTenantId, {
        resourceId: activeResourceId,
        subjectId: targetSubjectId,
      });
      setSelectedSubjectId(targetSubjectId);
      setExplicitEffective(res.result);
      setFeedback(copy.feedback.effectiveRefreshed);
    } catch (err) {
      setError(mapActionError(err));
    } finally {
      setMutating(false);
    }
  };

  const handleSetExternalFact = async (input: {
    subjectId: string;
    readbackState: "CONFIRMED" | "ABSENT" | "UNKNOWN";
    reason: string;
  }): Promise<void> => {
    if (isOffline || mutating) {
      return;
    }
    setMutating(true);
    setFeedback(null);
    setError(null);

    try {
      const expectedVersion = Math.max(1, projection?.moderation_version ?? 1);
      await setExternalRestrictionFact(activeTenantId, {
        resourceId: activeResourceId,
        subjectId: input.subjectId,
        readbackState: input.readbackState,
        reason: input.reason,
        expectedVersion,
      });
      setFeedback(copy.feedback.externalFactUpdated);
      announce(copy.announcements.externalFactUpdated);
      await loadWorkspace({
        resourceId: activeResourceId,
        preferredSubjectId: input.subjectId,
        silent: true,
      });
    } catch (err) {
      if (
        isApiError(err) &&
        (err.code === "VERSION_CONFLICT" || err.code === "MODERATION_VERSION_CONFLICT")
      ) {
        await loadWorkspace({ resourceId: activeResourceId, silent: true });
      }
      setError(mapActionError(err));
    } finally {
      setMutating(false);
    }
  };

  return (
    <section
      className="moderation-workspace stack-md"
      data-testid="moderation-view"
      aria-label={copy.title}
      style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
    >
      {/* Header */}
      <header
        className="card moderation-card stack-sm"
        style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
      >
        <div className="row-between row-wrap" style={{ gap: "10px", minWidth: 0 }}>
          <div className="stack-xs" style={{ minWidth: 0 }}>
            <h1 style={{ margin: 0, fontSize: "1.25rem", overflowWrap: "anywhere" }}>
              {copy.title}
            </h1>
            <p className="text-sm text-muted" style={{ margin: 0 }}>
              {copy.subtitle}
            </p>
          </div>

          <div className="row-wrap" style={{ gap: "8px" }}>
            {onGoEntryControl && (
              <button
                type="button"
                className="btn btn-secondary touch-target"
                data-testid="moderation-go-entry-control-btn"
                onClick={onGoEntryControl}
                style={{ minHeight: "44px" }}
              >
                {copy.goEntryControlBtn}
              </button>
            )}
            <button
              type="button"
              className="btn btn-secondary touch-target"
              data-testid="moderation-refresh-btn"
              disabled={phase === "LOADING" || mutating}
              onClick={() => {
                void loadWorkspace({ resourceId: activeResourceId });
              }}
              style={{ minHeight: "44px" }}
            >
              {copy.refreshBtn}
            </button>
          </div>
        </div>

        {/* Resource selector & capability summary */}
        {projection && projection.resources.length > 0 && (
          <div className="stack-xs" style={{ minWidth: 0, maxWidth: "460px" }}>
            <label className="field-label" htmlFor="moderation-resource-select">
              {copy.resourceLabel}
            </label>
            <select
              id="moderation-resource-select"
              className="field-select"
              data-testid="moderation-resource-select"
              value={activeResourceId}
              disabled={mutating}
              onChange={(e) => handleResourceChange(e.target.value)}
              style={{
                width: "100%",
                maxWidth: "100%",
                minHeight: "44px",
                boxSizing: "border-box",
              }}
            >
              {projection.resources.map((res) => (
                <option key={res.resource_id} value={res.resource_id}>
                  {res.name} ({res.resource_type})
                </option>
              ))}
            </select>

            {activeResource && (
              <div className="row-wrap" style={{ gap: "6px", minWidth: 0 }}>
                <StatusBadge
                  tone={activeResource.bot_is_admin ? "ok" : "warn"}
                  label={`${copy.resourceMeta.botAdminLabel}: ${
                    activeResource.bot_is_admin
                      ? copy.resourceMeta.yes
                      : copy.resourceMeta.no
                  }`}
                />
                <StatusBadge
                  tone={activeResource.can_restrict_members ? "ok" : "danger"}
                  label={`${copy.resourceMeta.canRestrictLabel}: ${
                    activeResource.can_restrict_members
                      ? copy.resourceMeta.yes
                      : copy.resourceMeta.no
                  }`}
                />
                <StatusBadge
                  tone="neutral"
                  label={`${copy.resourceMeta.policyVersionLabel}: v${activeResource.policy_version}`}
                />
              </div>
            )}
          </div>
        )}
      </header>

      {/* Offline limited banner */}
      {isOffline && (
        <OfflineLimitedBanner
          scopeLabel={activeResource?.name ?? activeResourceId}
          onRetry={() => {
            void loadWorkspace({ resourceId: activeResourceId });
          }}
          testId="moderation-offline-banner"
        />
      )}

      {/* Loading / Forbidden / Error states */}
      {phase === "LOADING" && (
        <LoadingState
          message={copy.loadingMessage}
          testId="moderation-loading-state"
        />
      )}

      {phase === "FORBIDDEN" && (
        <ErrorState
          code="FORBIDDEN"
          message={copy.forbiddenTitle}
          detail={copy.forbiddenBody}
          correlationId={loadError?.correlation_id ?? null}
          retryable={false}
          testId="moderation-forbidden-state"
        />
      )}

      {phase === "ERROR" && (
        <ErrorState
          code={loadError?.code ?? "INVALID_REQUEST"}
          correlationId={loadError?.correlation_id ?? null}
          retryable={loadError?.retryable ?? true}
          onRetry={() => {
            void loadWorkspace({ resourceId: activeResourceId });
          }}
          testId="moderation-error-state"
        />
      )}

      {/* Feedback & action error banners */}
      {feedback && (
        <div
          className="card state-panel state-panel--ok"
          data-testid="moderation-feedback"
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
          data-testid="moderation-error"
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

      {/* Ready workspace */}
      {(phase === "READY" || (phase === "OFFLINE_LIMITED" && projection !== null)) &&
        projection !== null && (
          <div className="stack-md" style={{ minWidth: 0, maxWidth: "100%" }}>
            {!canRestrict && (
              <div
                className="card card-subtle"
                data-testid="moderation-readonly-notice"
                role="status"
                style={{ minWidth: 0, boxSizing: "border-box" }}
              >
                <p className="text-sm text-muted" style={{ margin: 0 }}>
                  {copy.readOnlyNotice}
                </p>
              </div>
            )}

            <div
              className="moderation-grid"
              style={{
                display: "grid",
                gridTemplateColumns: "repeat(auto-fit, minmax(min(280px, 100%), 1fr))",
                gap: "16px",
                alignItems: "start",
                minWidth: 0,
                maxWidth: "100%",
              }}
            >
              <div className="stack-md" style={{ minWidth: 0 }}>
                <ModerationSignalsPanel
                  locale={locale}
                  resourceId={activeResourceId}
                  signals={projection.signals}
                  canRestrict={canRestrict && !isOffline}
                  busy={mutating}
                  onRecordSignal={handleRecordSignal}
                />

                <p>{locale === "ru"
                  ? "Статусы мер относятся к GENEZIS. Ограничения в Telegram могут сохраняться."
                  : "Measure statuses apply to GENEZIS. Telegram restrictions may still be in effect."}</p>
                <ModerationMeasuresPanel
                  locale={locale}
                  resourceId={activeResourceId}
                  restrictions={projection.restrictions}
                  canRestrict={canRestrict && !isOffline}
                  busy={mutating}
                  onApplyRestriction={handleApplyRestriction}
                  onLiftRestriction={handleLiftRestriction}
                />
              </div>

              <div style={{ minWidth: 0 }}>
                <ModerationEffectivePanel
                  locale={locale}
                  resourceId={activeResourceId}
                  effectiveSubjects={projection.effective_subjects}
                  selectedSubjectId={selectedSubjectId}
                  selectedEffective={selectedEffective}
                  externalFacts={projection.external_facts}
                  auditLog={projection.audit_log}
                  canRestrict={canRestrict && !isOffline}
                  busy={mutating}
                  onSelectSubject={handleSelectSubject}
                  onRefreshEffective={handleRefreshEffective}
                  onSetExternalFact={handleSetExternalFact}
                />
              </div>
            </div>
          </div>
        )}
    </section>
  );
}

export default ModerationView;

interface PersonalModerationProps {
  section?: "violations" | "restrictions" | "history";
  locale: "ru" | "en";
  subjectId: string;
  projectId: string;
  communityId: string;
  resourceId: string;
}

// A change of actor or group must discard both the card and the local choice.
export function PersonalModerationView(props: PersonalModerationProps) {
  const { subjectId, projectId, communityId, resourceId } = props;
  if (!subjectId.trim() || !projectId.trim() || !communityId.trim() || !resourceId.trim()) {
    return <p role="status">{props.locale === "ru" ? "Выберите группу." : "Select a group."}</p>;
  }
  return <GroupViolations key={JSON.stringify([subjectId, projectId, communityId, resourceId])}
    {...props} />;
}

function RestrictionOperation({ tenantId, resourceId, operationId, ru, lift = false, recheck }: {
  recheck?: { expires: number; busy: boolean; run: () => Promise<void> };
  lift?: boolean;
  tenantId: string; resourceId: string; operationId: string; ru: boolean;
}) {
  const [result, show] = useState<LinkedOperationReadResult | "loading" | "unavailable" | null>(null);
  const [revision, reload] = useState(0);
  const labels = {
    QUEUED: ru ? "В очереди" : "Queued",
    RUNNING: ru ? "В работе" : "Running",
    CONFIRMED: ru ? "Операция подтверждена в журнале. Применение ограничения в Telegram не подтверждено."
      : "Operation confirmed in the log. Application of the restriction in Telegram is unverified.",
    FAILED: ru ? "Ошибка операции" : "Operation failed",
    UNKNOWN: ru ? "Исход неизвестен" : "Unknown outcome",
    EXPIRED: ru ? "Срок истёк" : "Expired",
    CANCELLED: ru ? "Отменена" : "Cancelled",
    SUPERSEDED: ru ? "Заменена новым решением" : "Superseded",
  };
  useEffect(() => {
    const controller = new AbortController();
    show("loading");
    void readLinkedOperation({ tenantId, resourceId, operationId, signal: controller.signal })
      .then(({ result: op }) => {
        if (controller.signal.aborted) return;
        if (op.operation_id !== operationId || typeof op.state !== "string" ||
            !Object.prototype.hasOwnProperty.call(labels, op.state) ||
            typeof op.observed_at !== "string" || !Number.isFinite(Date.parse(op.observed_at))) {
          show("unavailable");
        } else show(op);
      })
      .catch(() => { if (!controller.signal.aborted) show("unavailable"); });
    return () => controller.abort();
  }, [tenantId, resourceId, operationId, revision]);

  const noConfirmation = ru
    ? "Отсутствие индивидуального ограничения в Telegram не подтверждено."
    : "Telegram has not confirmed the absence of an individual restriction.";
  function outcome(op: LinkedOperationReadResult) {
    if (lift && op.state === "CONFIRMED") {
      return op.reason_code === "TG_M04_NO_OVERRIDE_OBSERVED"
        ? (ru ? "При проверке Telegram подтвердил отсутствие индивидуального ограничения. Другие ограничения могут действовать."
          : "Telegram confirmed no individual restriction at the time of the check. Other restrictions may apply.")
        : noConfirmation;
    }
    switch (op.state + "/" + op.reason_code) {
      case "CONFIRMED/TG_M04_MUTE_OBSERVED":
        return ru ? "Проверка в Telegram подтвердила ограничение" : "Telegram readback confirmed the restriction";
      case "UNKNOWN/TG_M04_READBACK_PENDING":
        return ru ? "Исход неизвестен. Ожидается проверка в Telegram" : "Unknown outcome. Telegram readback pending";
      case "UNKNOWN/TG_M04_UNVERIFIED":
        return ru ? "Исход неизвестен. Проверка в Telegram не подтвердила результат" : "Unknown outcome. Telegram result unverified";
      case "CANCELLED/RESTRICTION_CANCELLED_UNSENT":
        return ru ? "Отменено до отправки в Telegram" : "Cancelled before sending to Telegram";
      case "QUEUED/RESTRICTION_APPLY_NO_EXECUTOR":
      case "QUEUED/RESTRICTION_LIFT_NO_EXECUTOR":
        return ru ? "Записано локально. Исполнитель не подключён, запрос в Telegram не отправлен"
          : "Recorded locally. No executor connected. No request sent to Telegram";
      default:
        return labels[op.state];
    }
  }
  const manual = recheck && recheck.expires > Date.now();
  return <div className="stack-xs">
    <button type="button" className="btn" disabled={result === "loading" || recheck?.busy}
      onClick={() => { show("loading"); reload(n => n + 1); }}>{result && typeof result !== "string" && result.state === "UNKNOWN" ? (ru ? "Сверить статус операции" : "Recheck status") : (ru ? "Проверить операцию" : "Check operation")}</button>
    {lift && recheck && result && typeof result !== "string" &&
      result.state === "UNKNOWN" && result.reason_code === "TG_M04_UNVERIFIED" && <>
        {manual && <p>{ru
          ? "До истечения срока администратор может снять ограничение вручную в Telegram. Сначала проверьте другие действующие меры."
          : "Before expiry, an admin can lift the restriction manually in Telegram. Check other active measures first."}</p>}
        <button type="button" className="btn" data-testid={manual ? "recheck-manual-lift" : "recheck-lift"}
          disabled={recheck.busy} onClick={recheck.run}>
          {recheck.busy ? (ru ? "Запрашиваем сверку…" : "Requesting check…")
            : manual ? (ru ? "Проверить после ручного снятия" : "Check after manual removal")
            : (ru ? "Сверить с Telegram" : "Recheck with Telegram")}
        </button>
      </>}
    <small role="status">
      {lift && (!result || typeof result === "string" || result.state !== "CONFIRMED") && noConfirmation + " "}
      {result === "loading" ? (ru ? "Проверяем журнал…" : "Checking log…")
        : result === "unavailable" ? (ru ? "Статус операции недоступен." : "Operation status unavailable.")
        : result && <>
          {outcome(result)} · {new Date(result.observed_at).toLocaleString(ru ? "ru-RU" : "en")}
        </>}
    </small>
  </div>;
}

function localDeadline(date: Date) {
  return new Date(date.getTime() - date.getTimezoneOffset() * 60_000)
    .toISOString().slice(0, 19);
}

function GroupViolations({ section, projectId, communityId, resourceId, locale, subjectId }: PersonalModerationProps) {
  const ru = locale === "ru";
  const copy = MODERATION_COPY[locale];
  const [revision, reload] = useState(0);
  const [data, setData] = useState<Awaited<ReturnType<typeof fetchGroupViolations>> | null>(null);
  const [failed, setFailed] = useState<"denied" | "network" | "unknown" | null>(null);
  const [selected, select] = useState("");
  const [reviewId, review] = useState("");
  const [lifted, setLifted] = useState<ModerationRestrictionLiftResult | null>(null);
  const [choice, choose] = useState("");
  const [reason, setReason] = useState("");
  const [until, setUntil] = useState("");
  const [confirming, confirm] = useState(false);
  const [busy, setBusy] = useState(false);
  const [receipt, setReceipt] = useState<ModerationRestrictionApplyResult | null>(null);
  const [issue, setIssue] = useState<"changed" | "unknown" | "rejected" | "unverified" | null>(null);
  const running = useRef<AbortController | null>(null);
  useEffect(() => () => running.current?.abort(), []);
  function resetForm() {
    review(""); setLifted(null);
    setReason(""); setUntil(""); confirm(false); setReceipt(null); setIssue(null);
  }

  useEffect(() => {
    const controller = new AbortController();
    const { signal } = controller;
    void fetchGroupViolations(projectId, communityId, resourceId, signal).then(result => {
      if (!signal.aborted) setData(result);
    }).catch((error: unknown) => {
      if (signal.aborted) return;
      if (isApiError(error) && (error.httpStatus === 403 || error.code === "FORBIDDEN")) {
        setFailed("denied");
      } else if (isApiError(error) && (error.offline || error.httpStatus === 0)) {
        setFailed("network");
      } else {
        setFailed("unknown");
      }
    });
    return () => controller.abort();
  }, [projectId, communityId, resourceId, revision]);

  const card = data?.violations.find(item => item.signal_id === selected);
  const causes: RestrictionCause[] = card && data?.canRestrict
    ? [card.evidence_basis === "CONFIRMED_SPAM_EVENT" ? "SPAM" : "ABUSE", "MANUAL"] : [];
  const cause = causes.find(value => value === choice);
  const validReason = !!reason.trim() && Array.from(reason.trim()).length <= 2048 &&
    !/[<>\x00-\x09\x0b-\x1f\x7f-\x9f]/.test(reason);
  const expiry = new Date(until);
  // Presets retain the exact instant across DST changes and confirmation.
  const preset = until.endsWith("Z");
  function withinMuteWindow() {
    const seconds = expiry.getTime() / 1000 - Math.floor(Date.now() / 1000);
    return seconds >= 60 && seconds <= 30 * 86400;
  }
  const validUntil = withinMuteWindow() && expiry.getUTCFullYear() <= 9999 &&
    expiry.getMilliseconds() === 0 &&
    (preset || localDeadline(expiry) === (until.length === 16 ? until + ":00" : until));
  const deadlineUtc = validUntil ? expiry.toISOString().replace(".000Z", "Z") : "";
  const record = data?.restrictions.find(item => item.id === reviewId);
  const localState = (state: string) => state === "LIFTED"
    ? (ru ? "Снято в GENEZIS" : "Lifted in GENEZIS") : state === "IN_FORCE" ? (ru ? "Действует в GENEZIS" : "Active in GENEZIS") : state;
  const liftId = record?.state === "LIFTED" && record.lift_operation_id !== record.apply_operation_id
    ? record.lift_operation_id : null;
  const effective = data?.effective.find(item => item.subject_id === record?.subject_id);
  const memberHistory = data?.restrictions.filter(item => item.subject_id === record?.subject_id).reverse() ?? [];
  const activeIds = new Set(effective?.active_restriction_ids);
  const locked = busy || !!receipt || !!issue;
  const liftExpiry = Date.parse(record?.expires_at ?? "");
  const canRecheck = projectId.startsWith("ft-project-") && data?.canRestrict && !issue &&
    liftId?.trim() && Number.isFinite(liftExpiry);

  async function requestLiftCheck() {
    if (!canRecheck || !record || !liftId || busy || running.current) return;
    const controller = new AbortController();
    running.current = controller;
    const { signal } = controller;
    setBusy(true);
    try {
      const result = await recheckLift({ projectId, resourceId, restrictionId: record.id,
        operationId: liftId, expectedVersion: record.version, manual: liftExpiry > Date.now(), signal });
      if (signal.aborted) return;
      if (result.restriction_id !== record.id || result.version !== record.version ||
          !result.operation_id?.trim() || result.operation_id === liftId ||
          result.operation_id === record.apply_operation_id) throw Error();
      const fresh = await fetchGroupViolations(projectId, communityId, resourceId, signal);
      if (signal.aborted) return;
      const updated = fresh.restrictions.find(item => item.id === record.id);
      if (!updated || updated.state !== "LIFTED" || updated.version !== record.version ||
          updated.subject_id !== record.subject_id || updated.apply_operation_id !== record.apply_operation_id ||
          updated.lift_operation_id !== result.operation_id) {
        setIssue("unverified");
        return;
      }
      setLifted(null);
      setData(fresh);
    } catch {
      if (!signal.aborted) setIssue("unknown");
    } finally {
      running.current = null;
      if (!signal.aborted) setBusy(false);
    }
  }

  async function lift() {
    if (!record || !data || !canLiftGroupRestriction(data, record) || !validReason ||
        !confirming || locked || running.current || lifted) return;
    const controller = new AbortController();
    running.current = controller;
    const { signal } = controller;
    setBusy(true);
    let sent = false;
    let accepted = false;
    try {
      const fresh = await fetchGroupViolations(projectId, communityId, resourceId, signal);
      if (signal.aborted) return;
      const current = fresh.restrictions.find(item => item.id === record.id);
      if (!current || !canLiftGroupRestriction(fresh, current) ||
          current.version !== record.version || current.subject_id !== record.subject_id ||
          current.cause !== record.cause || current.apply_operation_id !== record.apply_operation_id ||
          current.expires_at !== record.expires_at || current.reason !== record.reason) {
        setIssue("changed");
        return;
      }
      sent = true;
      const { result } = await liftModerationRestriction(projectId, {
        resourceId, restrictionId: current.id, expectedVersion: current.version, reason, signal,
      });
      if (signal.aborted) return;
      if (result.restriction_id !== current.id || result.state !== "LIFTED" ||
          result.version !== current.version + 1 || !Number.isSafeInteger(result.version) ||
          typeof result.operation_id !== "string" || !result.operation_id.trim()) {
        setIssue("unknown");
        return;
      }
      accepted = true;
      setLifted(result);
      const read = await fetchGroupViolations(projectId, communityId, resourceId, signal);
      if (signal.aborted) return;
      const after = read.restrictions.find(item => item.id === current.id);
      const subject = read.effective.find(item => item.subject_id === current.subject_id);
      if (!after || after.version !== result.version || after.state !== result.state ||
          result.operation_id === current.apply_operation_id ||
          after.lift_operation_id !== result.operation_id || after.subject_id !== current.subject_id ||
          after.cause !== current.cause || after.apply_operation_id !== current.apply_operation_id ||
          !Array.isArray(subject?.active_restriction_ids) || subject.active_restriction_ids.includes(current.id)) {
        setIssue("unverified");
        return;
      }
      setData(read);
    } catch (error) {
      if (signal.aborted) return;
      const rejected = isApiError(error) && ["FORBIDDEN", "INVALID_REQUEST", "VERSION_CONFLICT",
        "INVALID_STATE", "NOT_FOUND", "UNAUTHENTICATED"].includes(error.code);
      setIssue(accepted ? "unverified" : !sent ? "changed" : rejected ? "rejected" : "unknown");
    } finally {
      running.current = null;
      if (!signal.aborted) { setBusy(false); confirm(false); }
    }
  }

  async function apply() {
    if (!data || !card || !cause || !validReason || !validUntil ||
        !confirming || locked || running.current) return;
    if (!withinMuteWindow()) { confirm(false); return; }
    const controller = new AbortController();
    running.current = controller;
    const { signal } = controller;
    setBusy(true);
    let sent = false;
    let accepted = false;
    try {
      const fresh = await fetchGroupViolations(projectId, communityId, resourceId, signal);
      if (signal.aborted) return;
      const current = fresh.violations.find(item => item.signal_id === card.signal_id);
      if (!fresh.canRestrict || fresh.group.policy_version !== data.group.policy_version ||
          !current || current.version !== card.version || current.subject_id !== card.subject_id ||
          current.subject_id.trim() !== current.subject_id || current.source_event_id !== card.source_event_id ||
          current.evidence_basis !== card.evidence_basis) {
        setIssue("changed");
        return;
      }
      if (!withinMuteWindow()) { confirm(false); return; }
      sent = true;
      const { result } = await applyModerationRestriction(projectId, {
        resourceId, subjectSelector: current.subject_id, cause, reason: reason.trim(), until: deadlineUtc,
        expectedVersion: fresh.group.policy_version, signal,
      });
      if (signal.aborted) return;
      if (result.state !== "IN_FORCE" || !Number.isSafeInteger(result.version) || result.version < 1 ||
          typeof result.restriction_id !== "string" || !result.restriction_id.trim() ||
          typeof result.operation_id !== "string" || !result.operation_id.trim()) {
        setIssue("unknown");
        return;
      }
      accepted = true;
      setReceipt(result);
      const read = await fetchGroupViolations(projectId, communityId, resourceId, signal);
      if (signal.aborted) return;
      setData(read);
      const effect = read.effective.find(row => row.subject_id === current.subject_id);
      if (!effect?.active_restriction_ids.includes(result.restriction_id) ||
          !read.restrictions.some(item => item.id === result.restriction_id &&
          item.apply_operation_id === result.operation_id && item.version === result.version &&
          item.state === result.state && item.subject_id === current.subject_id && item.cause === cause &&
          item.reason === reason.trim() && item.expires_at && Date.parse(item.expires_at) === expiry.getTime())) {
        setIssue("unverified");
      }
    } catch (error) {
      if (signal.aborted) return;
      const rejected = isApiError(error) && ["FORBIDDEN", "INVALID_REQUEST", "VERSION_CONFLICT",
        "INVALID_STATE", "NOT_FOUND", "UNAUTHENTICATED"].includes(error.code);
      setIssue(accepted ? "unverified" : !sent ? "changed" : rejected ? "rejected" : "unknown");
    } finally {
      running.current = null;
      if (!signal.aborted) { setBusy(false); confirm(false); }
    }
  }

  const [inspecting, inspect] = useState(false);
  const detail = inspecting && !!(card || record || receipt);
  const rows = section === "restrictions" ? data?.restrictions.filter(item =>
    item.state === "IN_FORCE" && data.effective.some(row => row.subject_id === item.subject_id &&
      row.active_restriction_ids.includes(item.id))) ?? [] : data?.restrictions ?? [];
  const localTime = (iso: string) => new Date(iso).toLocaleString(ru ? "ru-RU" : "en");
  return <section className="card stack-md" style={{ minWidth: 0, overflowWrap: "anywhere" }}
    data-r4-level={detail ? confirming ? "confirm" : "violation" : undefined} data-testid="group-violations">
    {detail && <button type="button" data-r4-back className="r4-back btn btn-secondary" disabled={busy}
      onClick={() => { if (confirming) { confirm(false); return; } inspect(false); if (receipt || lifted || issue) {
        resetForm(); select(""); choose(""); setData(null); reload(n => n + 1);
      } }}>{confirming ? (ru ? "← Изменить" : "← Edit") : (ru ? "← К нарушениям" : "← Violations")}</button>}
    {!detail && <>
    <div className="row-wrap">
      <h2>{section === "restrictions" ? (ru ? "Действующие ограничения" : "Active restrictions")
        : section === "history" ? (ru ? "Журнал группы" : "Group history")
        : ru ? "Подтверждённые нарушения" : "Confirmed violations"}</h2>
      <button type="button" className="btn touch-target" disabled={busy || (!data && !failed)}
        data-testid="violations-refresh" onClick={() => {
          resetForm(); select(""); choose(""); setFailed(null); setData(null); reload(n => n + 1);
        }}>{ru ? "Обновить" : "Refresh"}</button>
    </div>
    <details><summary>{ru ? "Как проверяются нарушения" : "About violations"}</summary>
    <p className="text-sm">{ru
      ? "Здесь показаны события для разбора. Совпадение с фильтром само по себе не означает нарушения. После выбора меры проверьте решение в проекте и результат в Telegram отдельно."
      : "Review events here. A filter match alone does not establish a violation. Check the project decision and the Telegram outcome separately."}</p>
    </details></>}
    {failed ? <p role="alert">{failed === "denied"
      ? (ru ? "Доступ к нарушениям не подтверждён. Проверьте выбранную группу, права бота в разделе «Группа и бот» и свои права на чтение нарушений."
        : "Access to violations could not be verified. Check the selected group, bot permissions in Group and bot, and your permission to view violations.")
      : failed === "network"
        ? (ru ? "Нет ответа от сервера. Проверьте соединение и нажмите «Обновить»."
          : "No response from the server. Check your connection and select Refresh.")
        : (ru ? "Не удалось проверить данные о нарушениях этой группы. Обновите список."
          : "Could not verify this group’s violation data. Refresh the list.")}</p>
      : !data ? <p role="status">{ru ? "Загрузка…" : "Loading…"}</p> : <>
        {!detail && data.group.bot_is_admin === null && <p role="status">{ru
          ? "Доступен только просмотр. Права бота для применения мер не подтверждены."
          : "Read only. Bot permissions for enforcement are unverified."}</p>}
        {!detail && (!section || section === "violations") && <>
        <strong>{data.group.name} · {data.violations.length}</strong>
        {!data.violations.length && <p role="status">{ru ? "Нет подтверждённых нарушений."
          : "No confirmed violations."}</p>}
        {data.violations.map(item => <button key={item.signal_id} className="btn btn-secondary touch-target"
          type="button" disabled={locked} aria-pressed={selected === item.signal_id} data-testid="violation-row"
          style={{ whiteSpace: "normal", textAlign: "start", overflowWrap: "anywhere" }}
          onClick={() => { inspect(true); if (selected !== item.signal_id) { resetForm(); select(item.signal_id); choose(""); } }}>
          <strong>{formatEvidenceBasisLabel(item.evidence_basis, copy)}</strong>
          <small>{ru ? "Участник" : "Member"} · {item.subject_id} · <time dateTime={item.observed_at}>{localTime(item.observed_at)}</time></small>
        </button>)}
        </>}
        {detail && card && <article className="r4-card stack-sm" data-testid="violation-card">
          <strong>{data.group.name}</strong>
          <p>{ru ? "Участник" : "Member"} · {card.subject_id}</p>
          <p>{card.summary}</p>
          <h3>{formatEvidenceBasisLabel(card.evidence_basis, copy)}</h3>
          <time dateTime={card.observed_at}>{localTime(card.observed_at)}</time>
          <details><summary>{ru ? "Источник и записи участника" : "Source and member records"}</summary>
          <p>{ru ? "Сигнал" : "Signal"} · {card.signal_id} · v{card.version}</p>
          <p>{ru ? "Источник" : "Source"} · {card.provenance} · {card.source_event_id}</p>
          {data.restrictions.filter(item => item.subject_id === card.subject_id).map(item =>
            <p key={item.id} className="text-xs">
              {ru ? "Запись CR-08" : "CR-08 record"} · {item.id} · {localState(item.state)} · {formatCauseLabel(item.cause, copy)}
              {" · "}{item.expires_at} · {item.apply_operation_id}
            </p>)}
          </details>
          {!receipt && <>
          {causes.length ? <>
            {!confirming && <label className="field-group stack-xs">
              {ru ? "Ограничение участника — основание" : "Member restriction — cause"}
              <select className="select" data-testid="violation-measure" value={choice}
                disabled={locked || confirming} onChange={event => { resetForm(); choose(event.target.value); }}>
                <option value="">{ru ? "Выберите меру" : "Choose a measure"}</option>
                {causes.map(cause => <option key={cause} value={cause}>
                  {formatCauseLabel(cause, copy)}
                </option>)}
              </select>
            </label>}
            {cause && <>
              {!confirming && <>
              <fieldset disabled={locked || confirming}>
                <legend>{ru ? "Срок с момента выбора" : "Duration from selection"}</legend>
                {[15, 60, 1440].map(minutes => (
                  <button key={minutes} type="button" className="btn"
                    onClick={() => setUntil(new Date((Math.floor(Date.now() / 1000) + minutes * 60) * 1000).toISOString())}>
                    {minutes === 15 ? (ru ? "15 минут" : "15 minutes")
                      : minutes === 60 ? (ru ? "1 час" : "1 hour") : (ru ? "24 часа" : "24 hours")}
                  </button>
                ))}
              </fieldset>
              <label className="field-group stack-xs">{ru ? "До (местное время)" : "Until (local time)"}
                <input className="input" required type="datetime-local" step="1" data-testid="measure-until"
                  style={{ minWidth: 0, maxWidth: "100%" }} value={preset ? localDeadline(expiry) : until} disabled={locked || confirming}
                  onChange={e => setUntil(e.target.value)} />
              </label>
              {!validUntil && !locked && <small>{ru ? "Выберите срок от 1 минуты до 30 суток." : "Choose a duration from 1 minute to 30 days."}</small>}
              <label className="field-group stack-xs">{ru ? "Причина ограничения" : "Reason for restriction"}
                <textarea className="input" required data-testid="measure-reason" value={reason}
                  disabled={locked || confirming} onChange={e => setReason(e.target.value)} />
              </label>
              {!validReason && <small>{ru ? "Введите от 1 до 2048 символов без угловых скобок."
                : "Enter 1–2048 characters without angle brackets."}</small>}
              </>}
              {!locked && <p role="status">{ru
                ? "Выбрано ограничение сообщений, медиа и вступления. Мера не применена."
                : "Message, media and join restriction selected. No action taken."}</p>}
              {!locked && (!confirming ?
                <button type="button" className="r4-primary btn btn-primary" data-testid="measure-review"
                  disabled={!validReason || !validUntil} onClick={() => confirm(true)}>
                  {ru ? "Проверить перед применением" : "Review restriction"}
                </button> : <>
                  <strong>{data.group.name} · {card.subject_id} · {formatCauseLabel(cause, copy)} · {ru ? "до" : "until"} {localTime(expiry.toISOString())}
                    {" · "}{Math.max(0, Math.ceil((expiry.getTime() - Date.now()) / 60000))} {ru ? "мин." : "min"}</strong>
                  <strong>{reason}</strong>
                  <button type="button" className="btn btn-danger r4-danger" data-testid="measure-apply"
                    disabled={!validUntil} onClick={() => void apply()}>{ru ? "Подтвердить и применить" : "Confirm and apply"}</button>
                  {!validUntil && <p role="alert">{ru ? "Срок истёк. Измените время." : "Select a later deadline."}</p>}
                </>)}
              {busy && <p role="status">{ru ? "Проверяем…" : "Checking…"}</p>}
            </>}
          </> : <p role="status">{ru ? "Для этой группы или ваших прав ограничение недоступно."
            : "Restriction unavailable for this group or your permissions."}</p>}
          </>}
        </article>}
        {receipt && <div role="status" data-testid="measure-result">
          <strong>{ru ? "Решение в GENEZIS" : "GENEZIS decision"}</strong>
          <details><summary>{ru ? "Данные операции" : "Operation details"}</summary>
          <p>CR-08 · {receipt.state} · {receipt.restriction_id} · v{receipt.version}</p>
          <p>{ru ? "Операция" : "Operation"} · {receipt.operation_id}</p>
          </details>
          {busy || issue ? <p>{ru ? "Проверка записи в GENEZIS не завершена."
            : "GENEZIS record check incomplete."}</p> : <>
            <p>{ru ? "Запись ограничения проверена. Срок до" : "Restriction record verified. Until"}{" "}
              <time dateTime={expiry.toISOString()}>{localTime(expiry.toISOString())}</time>
            </p>
            <strong>{ru ? "Результат в Telegram" : "Telegram outcome"}</strong>
            <RestrictionOperation key={receipt.operation_id}
              tenantId={projectId} resourceId={resourceId} operationId={receipt.operation_id} ru={ru} />
          </>}
        </div>}
        {!detail && section !== "violations" && <>
        {section !== "restrictions" && <h3>{ru ? "История ограничений группы" : "Group restriction history"}</h3>}
        {!rows.length && <p>{ru ? "Записей пока нет." : "No records yet."}</p>}
        {[...rows].reverse().map(item =>
          <button key={item.id} type="button" className="btn btn-secondary touch-target" data-testid="restriction-row"
            style={{ whiteSpace: "normal", textAlign: "start" }}
            aria-pressed={reviewId === item.id} disabled={busy || !!issue}
            onClick={() => { inspect(true); if (reviewId !== item.id) { resetForm(); select(""); choose(""); review(item.id); } }}>
            {item.subject_id} · {formatCauseLabel(item.cause, copy)} · {localState(item.state)} · {localTime(item.created_at)}
          </button>)}
        </>}
        {detail && record && <article className="card-subtle stack-sm" data-testid="restriction-review">
          <h3>{ru ? "Пересмотр ограничения" : "Restriction review"}</h3>
          <strong>{data.group.name} · {record.subject_id} · {localState(record.state)}</strong>
          <p>{formatCauseLabel(record.cause, copy)} · {record.reason}</p>
          <p>{localTime(record.created_at)} — {record.expires_at ? localTime(record.expires_at) : (ru ? "без срока" : "no expiry")}</p>
          <details><summary>{ru ? "Данные ограничения" : "Restriction details"}</summary>
          <p>{record.id} · v{record.version} · {record.resource_id} · {record.cause}</p>
          <p>{ru ? "Операция применения" : "Apply operation"} · {record.apply_operation_id}</p></details>
          <RestrictionOperation key={record.apply_operation_id + record.version}
            tenantId={projectId} resourceId={resourceId} operationId={record.apply_operation_id} ru={ru} />
          {record.state === "LIFTED" && (liftId ? <>
            <p>{ru ? "Проверка после снятия меры" : "Check after local lift"} · {liftId} · {record.updated_at}</p>
            <RestrictionOperation key={liftId} lift
              recheck={canRecheck ? { expires: liftExpiry, busy, run: requestLiftCheck } : undefined}
              tenantId={projectId} resourceId={resourceId} operationId={liftId} ru={ru} />
          </> : <p role="status">{ru ? "Нет данных о проверке в Telegram." : "No Telegram check available."}</p>)}
          <section className="stack-xs" data-testid="member-history">
            <h4>{ru ? "История участника" : "Member history"} · {record.subject_id}</h4>
            <strong data-testid="active-count">{ru ? "Действуют одновременно" : "Active together"} · {effective ? activeIds.size : "—"}</strong>
            {memberHistory.map(item => <button key={item.id} type="button" className="btn btn-secondary touch-target"
              style={{ whiteSpace: "normal", textAlign: "start", overflowWrap: "anywhere" }}
              disabled={busy || !!issue || item.id === reviewId} aria-pressed={item.id === reviewId}
              data-testid="member-measure" onClick={() => { resetForm(); review(item.id); }}>
              {formatCauseLabel(item.cause, copy)} · {
                activeIds.has(item.id) ? (ru ? "Действует" : "Active") :
                item.state === "LIFTED" ? localState(item.state) :
                effective && item.expires_at && Date.parse(item.expires_at) <= Date.parse(effective.evaluated_at)
                  ? (ru ? "Срок истёк" : "Expired") : (ru ? "Статус не подтверждён" : "Status unconfirmed")}
              <br />{item.reason} · {localTime(item.created_at)} — {item.expires_at ? localTime(item.expires_at) : (ru ? "без срока" : "no expiry")}
            </button>)}
          </section>
          {activeIds.has(record.id) && !lifted && !issue && !busy && (
            record.subject_id === subjectId ?
              <OwnAppeal key={record.id} record={record} communityId={communityId} viewer={subjectId} ru={ru} /> :
              <p data-testid="appeal-guidance">{ru
                ? "Обжаловать меру может сам участник. В этом проекте откройте «Поддержка» → «Обжаловать ограничение» и выберите меру, если она доступна."
                : "Only the affected member can appeal. In this project, open Support → Appeal a restriction and select the measure if available."}
                </p>
          )}
          <details><summary>{ru ? "Журнал и данные сверки" : "Audit and reconciliation"}</summary>
          {data.audit.filter(event => event.target_id === record.id && event.subject_id === record.subject_id)
            .map(event => <p className="text-xs" key={event.id}>
              {localTime(event.at)} · {event.actor_id} · {localState(event.outcome_state)}
            </p>)}
          {effective && <>
            <p>{ru ? "Действующие ограничения CR-08" : "Active CR-08 restrictions"} · {effective.active_restriction_ids.join(", ") || "—"}</p>
            <p>{ru ? "Внешнее наблюдение" : "External observation"} · {effective.external_readback_state}</p>
          </>}
          </details>
          {effective && <>
            <p data-testid="moderation-readback">{effective.external_readback_state === "CONFIRMED"
              ? (ru ? "Зафиксирован отдельный внешний запрет." : "A separate external restriction was recorded.")
              : effective.external_readback_state === "ABSENT"
                ? (ru ? "Внешний запрет не обнаружен." : "No external restriction observed.")
                : (ru ? "Нет подтверждённых данных о внешнем запрете." : "No verified external restriction data.")}
              {effective.evaluated_at && <>{" "}{ru ? "Расчёт прав" : "Permissions evaluated"} · {localTime(effective.evaluated_at)}</>}
            </p>
            {effective.raise_rights_deferred && <p>{ru ? "Восстановление прав отложено." : "Restoration of rights deferred."}</p>}
          </>}
          {!effective && <p role="status">{ru ? "Расчёт прав недоступен." : "Permissions unavailable."}</p>}
          <p>{ru ? "Здесь показаны записи GENEZIS. Результат в Telegram проверяется отдельно."
            : "These records are from GENEZIS. The Telegram result is checked separately."}</p>
          {lifted && <p role="status" data-testid="lift-result">
            {!busy && !issue ? localState(lifted.state)
              : (ru ? "Проверка записи в GENEZIS не завершена" : "GENEZIS record check incomplete")}
            {" · "}CR-08 · v{lifted.version} · {lifted.operation_id}
          </p>}
          {canLiftGroupRestriction(data, record) && !lifted && !issue && <>
            <label className="field-group stack-xs">{ru ? "Причина снятия" : "Reason for lifting"}
              <textarea className="input" data-testid="lift-reason" required value={reason}
                disabled={busy || confirming} onChange={event => setReason(event.target.value)} />
            </label>
            {!validReason && <small>{ru ? "Введите от 1 до 2048 символов без угловых скобок."
              : "Enter 1–2048 characters without angle brackets."}</small>}
            {!confirming ? <button className="btn" type="button" data-testid="lift-review"
              disabled={!validReason || busy} onClick={() => confirm(true)}>
              {ru ? "Снять ограничение" : "Lift restriction"}
            </button> : <>
              <strong>{ru ? "Снять только эту меру в GENEZIS? Ограничения в Telegram могут сохраниться."
                : "Lift only this measure in GENEZIS? Telegram restrictions may remain."} · {data.group.name} · {record.subject_id} · {record.id}</strong>
              <button className="btn btn-danger r4-danger" type="button" data-testid="lift-confirm"
                disabled={busy} onClick={() => void lift()}>{ru ? "Подтвердить снятие" : "Confirm lift"}</button>
              <button className="btn" type="button" disabled={busy} onClick={() => confirm(false)}>{ru ? "Отмена" : "Cancel"}</button>
            </>}
          </>}
        </article>}
        {issue && <p role="alert">{({
          changed: ru ? "Не удалось подтвердить актуальность данных. Запрос не отправлен." : "Could not verify current data. Request not sent.",
          rejected: ru ? "Сервер отклонил запрос." : "Server rejected the request.",
          unknown: ru ? "Результат неизвестен. Проверьте ограничения перед повтором." : "Outcome unknown. Check restrictions before retrying.",
          unverified: ru ? "Повторное чтение не подтвердило запись." : "Readback could not confirm the record.",
        })[issue]} {ru ? "Обновите список." : "Refresh the list."}</p>}
      </>}
  </section>;
}

function OwnAppeal({ record, communityId, viewer, ru }: {
  record: ModerationRestrictionWire; communityId: string; viewer: string; ru: boolean;
}) {
  const [path, setPath] = useState<Awaited<ReturnType<typeof readOwnAppealPath>> | "error" | null>(null);
  useEffect(() => {
    const controller = new AbortController();
    const { signal } = controller;
    void readOwnAppealPath(record, communityId, viewer, signal).then(value => {
      if (!signal.aborted) setPath(value);
    }).catch(() => { if (!signal.aborted) setPath("error"); });
    return () => controller.abort();
  }, [record, communityId, viewer]);
  if (!path) return <p role="status">{ru ? "Проверяем возможность обжалования…" : "Checking appeal availability…"}</p>;
  if (path === "error" || path === "unavailable") return <p role="status">{path === "error"
    ? (ru ? "Не удалось проверить доступность апелляции." : "Could not verify appeal availability.")
    : (ru ? "Обжалование этой меры сейчас недоступно." : "Appeal unavailable for this measure.")}</p>;
  return <div className="stack-xs" data-testid="own-appeal">
    <p>{path === "existing" ? (ru ? "Апелляция уже зарегистрирована." : "Appeal already registered.")
      : (ru ? "В поддержке нажмите «Обжаловать ограничение» и выберите меру по дате, виду и группе."
        : "In Support, choose Appeal a restriction and select the date, type and group.")}
      {" "}{record.created_at} · {record.cause} · {record.resource_id}</p>
    <a href={routeToPath({kind: "support"})}>{ru ? "Открыть поддержку" : "Open Support"}</a>
  </div>;
}
