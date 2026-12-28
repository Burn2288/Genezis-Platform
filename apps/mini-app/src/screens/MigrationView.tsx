/**
 * DEV-32 S3 Existing Member Migration Workspace (`/app/migration`).
 *
 * Server-backed workspace wired to all 9 DEV-32 contracts:
 * - `CR-06.migration.projection.v1`, `CR-06.migration.read.v1`
 * - `CR-06.migration.plan.v1` (`PREVIEW` + `COMMIT`)
 * - `CR-06.migration.{start,pause,resume,cancel,finish}.v1`
 * - `CR-06.migration.step.v1`
 *
 * Preserves honest `OBSERVED_SUBSET` coverage, strict exclusion of unverified/exempt
 * candidates, fresh preview token minting before `ACTIVATE`/`RESUME`/`AUTHORIZE_ENFORCEMENT`,
 * and unmasked `UNKNOWN` operation status on completion.
 */
import "../components/S4R6.css";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { isApiError } from "../api/client";
import {
  cancelMigration,
  commitMigrationPlan,
  fetchMigrationProjection,
  finishMigration,
  pauseMigration,
  previewMigrationPlan,
  readMigration,
  resumeMigration,
  startMigration,
  stepMigration,
  type MigrationProjectionResult,
  type MigrationStepOutcome,
} from "../api/migration";
import type { ApiError } from "../api/types";
import { useI18n } from "../i18n";
import {
  MIGRATION_COPY,
  formatMigrationPhaseLabel,
  formatMigrationPlanStateLabel,
  formatMigrationResourceName,
} from "../i18n/migrationCopy";
import { StatusBadge, type StatusTone } from "../components/StatusBadge";
import {
  EmptyState,
  ErrorState,
  LoadingState,
  OfflineLimitedBanner,
} from "../components/StateViews";
import { useLiveAnnouncer } from "../components/LiveAnnouncer";
import {
  MigrationPlannerPanel,
  type MigrationCandidateView,
  type MigrationPreviewSummary,
  type MigrationResourceOption,
} from "../components/MigrationPlannerPanel";
import {
  MigrationLifecyclePanel,
  type MigrationPlanSummary,
} from "../components/MigrationLifecyclePanel";
import {
  MigrationCohortList,
  type MigrationCohortRowView,
} from "../components/MigrationCohortList";

export interface MigrationViewProps {
  locale: "ru" | "en";
  activeTenantId: string;
  subjectId: string;
  permittedActions: readonly string[];
  onGoEntryControl?: () => void;
  onGoSpaces?: () => void;
}

type LoadPhase = "LOADING" | "READY" | "FORBIDDEN" | "OFFLINE_LIMITED" | "ERROR";

function planStateTone(state: string): StatusTone {
  switch (state) {
    case "RUNNING":
      return "info";
    case "COMPLETED":
      return "ok";
    case "PAUSED":
    case "DRAFT":
      return "warn";
    case "CANCELLED":
    case "EXPIRED":
      return "danger";
    default:
      return "neutral";
  }
}

function coverageTone(state: string): StatusTone {
  return state === "UNKNOWN" ? "warn" : "info";
}

export function MigrationView(props: MigrationViewProps) {
  const {
    locale,
    activeTenantId,
    permittedActions,
    onGoEntryControl,
    onGoSpaces,
  } = props;
  const { translateErrorCode } = useI18n();
  const copy = MIGRATION_COPY[locale];
  const { announce } = useLiveAnnouncer();

  const [phase, setPhase] = useState<LoadPhase>("LOADING");
  const [projection, setProjection] = useState<MigrationProjectionResult | null>(null);
  const [selectedMigrationId, setSelectedMigrationId] = useState<string | null>(null);
  const [loadError, setLoadError] = useState<ApiError | null>(null);

  // Planner panel state
  const [preview, setPreview] = useState<MigrationPreviewSummary | null>(null);
  const [plannerBusy, setPlannerBusy] = useState<boolean>(false);
  const [plannerFeedback, setPlannerFeedback] = useState<string | null>(null);
  const [plannerError, setPlannerError] = useState<string | null>(null);

  // Lifecycle & step panel state
  const [lifecycleBusy, setLifecycleBusy] = useState<boolean>(false);
  const [lifecycleFeedback, setLifecycleFeedback] = useState<string | null>(null);
  const [lifecycleError, setLifecycleError] = useState<string | null>(null);

  const selectedMigrationIdRef = useRef<string | null>(null);
  const prevTenantRef = useRef<string>(activeTenantId);

  useEffect(() => {
    if (prevTenantRef.current !== activeTenantId) {
      prevTenantRef.current = activeTenantId;
      selectedMigrationIdRef.current = null;
      setSelectedMigrationId(null);
      setPreview(null);
      setPlannerFeedback(null);
      setPlannerError(null);
      setLifecycleFeedback(null);
      setLifecycleError(null);
    }
  }, [activeTenantId]);

  useEffect(() => {
    setPlannerFeedback(null);
    setPlannerError(null);
    setLifecycleFeedback(null);
    setLifecycleError(null);
  }, [locale]);

  const mapActionError = useCallback(
    (err: unknown): string => {
      if (!isApiError(err)) {
        return copy.errors.genericActionError;
      }
      switch (err.code) {
        case "STEP_UP_REQUIRED":
          return copy.errors.stepUpRequired;
        case "STEP_UP_EXPIRED":
        case "CHALLENGE_EXPIRED":
          return copy.errors.stepUpExpired;
        case "STEP_UP_PROOF_ALREADY_CONSUMED":
          return copy.errors.stepUpAlreadyConsumed;
        case "PREVIEW_REQUIRED":
          return copy.errors.previewRequired;
        case "PREVIEW_EXPIRED":
          return copy.errors.previewExpired;
        case "PREVIEW_MISMATCH":
          return copy.errors.previewMismatch;
        case "ENFORCEMENT_NOT_AUTHORIZED":
          return copy.errors.enforcementNotAuthorized;
        case "GRACE_NOT_ELAPSED":
          return copy.errors.graceNotElapsed;
        case "VERSION_CONFLICT":
          return copy.errors.versionConflict;
        case "INVALID_STATE":
          return copy.errors.invalidState;
        default:
          return translateErrorCode(err.code);
      }
    },
    [copy.errors, translateErrorCode],
  );

  const loadWorkspace = useCallback(
    async (opts?: {
      readonly migrationId?: string | null;
      readonly silent?: boolean;
      readonly signal?: AbortSignal;
    }) => {
      if (!opts?.silent) {
        setPhase("LOADING");
      }
      setLoadError(null);

      const targetMigrationId =
        opts && "migrationId" in opts
          ? (opts.migrationId ?? undefined)
          : (selectedMigrationIdRef.current ?? undefined);

      try {
        const res = await fetchMigrationProjection(activeTenantId, {
          migrationId: targetMigrationId,
          signal: opts?.signal,
        });
        if (opts?.signal?.aborted) {
          return;
        }
        const proj = res.result;
        setProjection(proj);
        const resolvedId = proj.active_plan?.migration_id ?? null;
        selectedMigrationIdRef.current = resolvedId;
        setSelectedMigrationId(resolvedId);
        setPhase("READY");
        announce(`${copy.announcements.loadedPrefix} ${proj.plans.length}`);
      } catch (err) {
        if (opts?.signal?.aborted) {
          return;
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
    [activeTenantId, announce, copy.announcements.loadedPrefix],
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

  const canManage = effectivePermitted.has("migration.manage");
  const isOffline = phase === "OFFLINE_LIMITED";

  const resourceOptions = useMemo<MigrationResourceOption[]>(() => {
    if (!projection) {
      return [];
    }
    return projection.resources.map((r) => ({
      resource_id: r.resource_id,
      name: formatMigrationResourceName(r.resource_id, copy),
    }));
  }, [projection, copy]);

  const candidateViews = useMemo<MigrationCandidateView[]>(() => {
    if (!projection) {
      return [];
    }
    return projection.candidates.map((c) => ({
      subject_id: c.subject_id,
      verification: c.verification,
      eligible: c.eligible,
      excluded_reason: c.excluded_reason ?? c.exempt_reason,
      source_observation_id: c.source_observation_id,
    }));
  }, [projection]);

  const activePlanSummary = useMemo<MigrationPlanSummary | null>(() => {
    const active = projection?.active_plan;
    if (!active || !projection) {
      return null;
    }
    const listMatch = projection.plans.find(
      (p) => p.migration_id === active.migration_id,
    );
    return {
      migration_id: active.migration_id,
      version: active.version,
      state: active.state,
      phase: active.phase,
      resource_id: active.resource_id,
      coverage_kind: active.coverage_kind,
      coverage_state: active.coverage_state,
      known_count: active.known_count,
      unknown_count: active.unknown_count,
      completed_count: active.completed_count,
      pending_count: active.pending_count,
      failed_count: active.failed_count,
      last_committed_ordinal: active.last_committed_ordinal,
      progress_watermark: active.progress_watermark,
      enforcement_authorized: active.enforcement_authorized,
      enforcement_receipt_id: listMatch?.enforcement_receipt_id ?? null,
      next_actions: [...active.next_actions],
    };
  }, [projection]);

  const cohortRows = useMemo<MigrationCohortRowView[]>(() => {
    if (!projection) {
      return [];
    }
    return projection.cohort_items.map((item) => ({
      cohort_id: item.cohort_id,
      snapshot_ordinal: item.snapshot_ordinal,
      subject_id: item.subject_id,
      state: item.state,
      operation_id: item.operation_id,
      external_observation: item.external_observation,
      last_error: item.last_error,
    }));
  }, [projection]);

  const resolvePlanVersion = useCallback(
    (migrationId: string): number => {
      if (activePlanSummary && activePlanSummary.migration_id === migrationId) {
        return Math.max(1, activePlanSummary.version);
      }
      const listed = projection?.plans.find((p) => p.migration_id === migrationId);
      if (listed) {
        return Math.max(1, listed.version);
      }
      return 1;
    },
    [activePlanSummary, projection],
  );

  const handleSelectPlanTab = (migrationId: string) => {
    selectedMigrationIdRef.current = migrationId;
    setSelectedMigrationId(migrationId);
    setLifecycleFeedback(null);
    setLifecycleError(null);
    void loadWorkspace({ migrationId, silent: true });
  };

  const handlePreview = async (input: {
    resourceId: string;
    subjectSelectors: string[];
    noticeAt: string;
    deadlineAt: string;
  }): Promise<void> => {
    if (isOffline || plannerBusy) {
      return;
    }
    setPlannerBusy(true);
    setPlannerFeedback(null);
    setPlannerError(null);

    try {
      const res = await previewMigrationPlan(activeTenantId, {
        resourceId: input.resourceId,
        subjectSelectors: input.subjectSelectors,
        noticeAt: input.noticeAt,
        deadlineAt: input.deadlineAt,
      });
      const r = res.result;
      setPreview({
        preview_token: r.preview_token,
        valid_until: r.valid_until,
        eligibility_watermark: r.eligibility_watermark,
        coverage_state: r.coverage_state,
        eligible_count: r.eligible_count,
        excluded_count: r.excluded_count,
        unverified_count: r.unverified_count,
        unknown_count: r.unknown_count,
        binding_epoch: r.binding_epoch,
        entry_policy_revision: r.entry_policy_revision,
      });
      setPlannerFeedback(copy.feedback.previewReady);
      announce(copy.announcements.previewCreated);
    } catch (err) {
      setPlannerError(mapActionError(err));
    } finally {
      setPlannerBusy(false);
    }
  };

  const handleCommit = async (input: {
    resourceId: string;
    subjectSelectors: string[];
    noticeAt: string;
    deadlineAt: string;
    previewToken: string;
    instructionRu: string;
    instructionEn: string;
    stepUpProofId: string;
  }): Promise<void> => {
    if (isOffline || plannerBusy) {
      return;
    }
    setPlannerBusy(true);
    setPlannerFeedback(null);
    setPlannerError(null);

    try {
      const expectedVersion = Math.max(1, preview?.entry_policy_revision ?? 1);
      const res = await commitMigrationPlan(activeTenantId, {
        resourceId: input.resourceId,
        subjectSelectors: input.subjectSelectors,
        noticeAt: input.noticeAt,
        deadlineAt: input.deadlineAt,
        previewToken: input.previewToken,
        instructionRu: input.instructionRu,
        instructionEn: input.instructionEn,
        expectedVersion,
        stepUpProofId: input.stepUpProofId,
      });
      const createdId = res.result.migration_id;
      setPreview(null);
      selectedMigrationIdRef.current = createdId;
      setSelectedMigrationId(createdId);
      setPlannerFeedback(copy.feedback.planCommitted);
      announce(copy.announcements.planCommitted);
      await loadWorkspace({ migrationId: createdId, silent: true });
    } catch (err) {
      if (isApiError(err) && err.code === "VERSION_CONFLICT") {
        await loadWorkspace({ silent: true });
      }
      setPlannerError(mapActionError(err));
    } finally {
      setPlannerBusy(false);
    }
  };

  const handleStep = async (
    migrationId: string,
    batchSize: number,
    outcome: MigrationStepOutcome,
  ): Promise<void> => {
    if (isOffline || lifecycleBusy) {
      return;
    }
    setLifecycleBusy(true);
    setLifecycleFeedback(null);
    setLifecycleError(null);

    try {
      const res = await stepMigration(activeTenantId, {
        migrationId,
        expectedVersion: resolvePlanVersion(migrationId),
        batchSize,
        simulateOutcome: outcome,
      });
      setLifecycleFeedback(
        `${copy.feedback.stepExecutedPrefix} ${res.result.processed_cohort_ids.length}`,
      );
      announce(copy.announcements.stepExecuted);
      await loadWorkspace({ migrationId, silent: true });
    } catch (err) {
      if (isApiError(err) && err.code === "VERSION_CONFLICT") {
        await loadWorkspace({ migrationId, silent: true });
      }
      setLifecycleError(mapActionError(err));
    } finally {
      setLifecycleBusy(false);
    }
  };

  const handleActivate = async (
    migrationId: string,
    stepUpProofId: string,
  ): Promise<void> => {
    if (isOffline || lifecycleBusy) {
      return;
    }
    setLifecycleBusy(true);
    setLifecycleFeedback(null);
    setLifecycleError(null);

    try {
      const readRes = await readMigration(activeTenantId, migrationId, {
        previewFor: "ACTIVATE",
      });
      const freshToken = readRes.result.preview?.preview_token;
      if (!freshToken) {
        setLifecycleError(copy.errors.previewRequired);
        return;
      }
      await startMigration(activeTenantId, {
        migrationId,
        intent: "ACTIVATE",
        previewToken: freshToken,
        expectedVersion: Math.max(1, readRes.result.version),
        stepUpProofId,
      });
      setLifecycleFeedback(copy.feedback.activated);
      announce(copy.announcements.lifecycleUpdated);
      await loadWorkspace({ migrationId, silent: true });
    } catch (err) {
      if (isApiError(err) && err.code === "VERSION_CONFLICT") {
        await loadWorkspace({ migrationId, silent: true });
      }
      setLifecycleError(mapActionError(err));
    } finally {
      setLifecycleBusy(false);
    }
  };

  const handleAuthorizeEnforcement = async (
    migrationId: string,
    stepUpProofId: string,
  ): Promise<void> => {
    if (isOffline || lifecycleBusy) {
      return;
    }
    setLifecycleBusy(true);
    setLifecycleFeedback(null);
    setLifecycleError(null);

    try {
      const readRes = await readMigration(activeTenantId, migrationId, {
        previewFor: "AUTHORIZE_ENFORCEMENT",
      });
      const freshToken = readRes.result.preview?.preview_token;
      if (!freshToken) {
        setLifecycleError(copy.errors.previewRequired);
        return;
      }
      await startMigration(activeTenantId, {
        migrationId,
        intent: "AUTHORIZE_ENFORCEMENT",
        previewToken: freshToken,
        expectedVersion: Math.max(1, readRes.result.version),
        stepUpProofId,
      });
      setLifecycleFeedback(copy.feedback.enforcementAuthorized);
      announce(copy.announcements.lifecycleUpdated);
      await loadWorkspace({ migrationId, silent: true });
    } catch (err) {
      if (isApiError(err) && err.code === "VERSION_CONFLICT") {
        await loadWorkspace({ migrationId, silent: true });
      }
      setLifecycleError(mapActionError(err));
    } finally {
      setLifecycleBusy(false);
    }
  };

  const handlePause = async (
    migrationId: string,
    stepUpProofId: string,
  ): Promise<void> => {
    if (isOffline || lifecycleBusy) {
      return;
    }
    setLifecycleBusy(true);
    setLifecycleFeedback(null);
    setLifecycleError(null);

    try {
      await pauseMigration(activeTenantId, {
        migrationId,
        expectedVersion: resolvePlanVersion(migrationId),
        stepUpProofId,
      });
      setLifecycleFeedback(copy.feedback.paused);
      announce(copy.announcements.lifecycleUpdated);
      await loadWorkspace({ migrationId, silent: true });
    } catch (err) {
      if (isApiError(err) && err.code === "VERSION_CONFLICT") {
        await loadWorkspace({ migrationId, silent: true });
      }
      setLifecycleError(mapActionError(err));
    } finally {
      setLifecycleBusy(false);
    }
  };

  const handleResume = async (
    migrationId: string,
    stepUpProofId: string,
  ): Promise<void> => {
    if (isOffline || lifecycleBusy) {
      return;
    }
    setLifecycleBusy(true);
    setLifecycleFeedback(null);
    setLifecycleError(null);

    try {
      const readRes = await readMigration(activeTenantId, migrationId, {
        previewFor: "RESUME",
      });
      const freshToken = readRes.result.preview?.preview_token;
      if (!freshToken) {
        setLifecycleError(copy.errors.previewRequired);
        return;
      }
      await resumeMigration(activeTenantId, {
        migrationId,
        previewToken: freshToken,
        expectedVersion: Math.max(1, readRes.result.version),
        stepUpProofId,
      });
      setLifecycleFeedback(copy.feedback.resumed);
      announce(copy.announcements.lifecycleUpdated);
      await loadWorkspace({ migrationId, silent: true });
    } catch (err) {
      if (isApiError(err) && err.code === "VERSION_CONFLICT") {
        await loadWorkspace({ migrationId, silent: true });
      }
      setLifecycleError(mapActionError(err));
    } finally {
      setLifecycleBusy(false);
    }
  };

  const handleFinish = async (
    migrationId: string,
    reasonCode: string,
    stepUpProofId: string,
  ): Promise<void> => {
    if (isOffline || lifecycleBusy) {
      return;
    }
    setLifecycleBusy(true);
    setLifecycleFeedback(null);
    setLifecycleError(null);

    try {
      await finishMigration(activeTenantId, {
        migrationId,
        reasonCode,
        expectedVersion: resolvePlanVersion(migrationId),
        stepUpProofId,
      });
      setLifecycleFeedback(copy.feedback.finished);
      announce(copy.announcements.lifecycleUpdated);
      await loadWorkspace({ migrationId, silent: true });
    } catch (err) {
      if (isApiError(err) && err.code === "VERSION_CONFLICT") {
        await loadWorkspace({ migrationId, silent: true });
      }
      setLifecycleError(mapActionError(err));
    } finally {
      setLifecycleBusy(false);
    }
  };

  const handleCancel = async (
    migrationId: string,
    reasonCode: string,
    stepUpProofId: string,
  ): Promise<void> => {
    if (isOffline || lifecycleBusy) {
      return;
    }
    setLifecycleBusy(true);
    setLifecycleFeedback(null);
    setLifecycleError(null);

    try {
      await cancelMigration(activeTenantId, {
        migrationId,
        reasonCode,
        expectedVersion: resolvePlanVersion(migrationId),
        stepUpProofId,
      });
      setLifecycleFeedback(copy.feedback.cancelled);
      announce(copy.announcements.lifecycleUpdated);
      await loadWorkspace({ migrationId, silent: true });
    } catch (err) {
      if (isApiError(err) && err.code === "VERSION_CONFLICT") {
        await loadWorkspace({ migrationId, silent: true });
      }
      setLifecycleError(mapActionError(err));
    } finally {
      setLifecycleBusy(false);
    }
  };

  const coverage = projection?.coverage_summary;

  return (
    <section data-s4r6=""
      className="migration-workspace stack-md"
      data-testid="migration-view"
      aria-label={copy.title}
      style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
    >
      {/* Header */}
      <header className="card stack-sm" style={{ minWidth: 0, boxSizing: "border-box" }}>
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
                data-testid="migration-go-entry-control-btn"
                onClick={onGoEntryControl}
                style={{ minHeight: "44px" }}
              >
                {copy.goEntryControlBtn}
              </button>
            )}
            {onGoSpaces && (
              <button
                type="button"
                className="btn btn-secondary touch-target"
                data-testid="migration-go-spaces-btn"
                onClick={onGoSpaces}
                style={{ minHeight: "44px" }}
              >
                {copy.goSpacesBtn}
              </button>
            )}
            <button
              type="button"
              className="btn btn-secondary touch-target"
              data-testid="migration-refresh-btn"
              disabled={phase === "LOADING"}
              onClick={() => {
                void loadWorkspace();
              }}
              style={{ minHeight: "44px" }}
            >
              {copy.refreshBtn}
            </button>
          </div>
        </div>
      </header>

      {/* Offline banner */}
      {isOffline && (
        <OfflineLimitedBanner
          scopeLabel={projection?.community_id ?? activeTenantId}
          onRetry={() => {
            void loadWorkspace();
          }}
          testId="migration-offline-banner"
        />
      )}

      {/* Loading / Forbidden / Error */}
      {phase === "LOADING" && (
        <LoadingState
          message={copy.loadingMessage}
          testId="migration-loading-state"
        />
      )}

      {phase === "FORBIDDEN" && (
        <ErrorState
          code="FORBIDDEN"
          message={copy.forbiddenTitle}
          detail={copy.forbiddenBody}
          correlationId={loadError?.correlation_id ?? null}
          retryable={false}
          testId="migration-forbidden-state"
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
          testId="migration-error-state"
        />
      )}

      {/* Main Workspace */}
      {(phase === "READY" || (phase === "OFFLINE_LIMITED" && projection !== null)) &&
        projection !== null && (
          <div className="migration-layout stack-md" style={{ minWidth: 0, maxWidth: "100%" }}>
            {!canManage && (
              <div
                className="card card-subtle"
                data-testid="migration-readonly-notice"
                role="status"
                style={{ minWidth: 0, boxSizing: "border-box" }}
              >
                <p className="text-sm text-muted" style={{ margin: 0 }}>
                  {copy.readOnlyNotice}
                </p>
              </div>
            )}

            {/* Honest Observed Cohort Coverage Summary */}
            {coverage && (
              <section
                className="card migration-coverage-card stack-sm"
                data-testid="migration-coverage-summary"
                aria-label={copy.coverage.heading}
                style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
              >
                <div className="row-between row-wrap" style={{ gap: "8px", minWidth: 0 }}>
                  <h2 style={{ margin: 0, fontSize: "1rem" }}>{copy.coverage.heading}</h2>
                  <StatusBadge
                    tone={coverageTone(coverage.coverage_state)}
                    label={`${copy.coverage.stateLabel}: ${
                      coverage.coverage_state === "UNKNOWN"
                        ? copy.coverage.states.UNKNOWN
                        : copy.coverage.states.PARTIAL
                    }`}
                  />
                </div>
                <p className="text-sm text-muted" style={{ margin: 0 }}>
                  {copy.coverage.honestyNote}
                </p>
                <div className="row-wrap" style={{ gap: "8px", minWidth: 0 }}>
                  <span className="status-badge status-badge--neutral">
                    {copy.coverage.totalCandidatesLabel}: {coverage.total_candidates}
                  </span>
                  <span className="status-badge status-badge--ok">
                    {copy.coverage.verifiedLabel}: {coverage.verified_count}
                  </span>
                  <span className="status-badge status-badge--info">
                    {copy.coverage.excludedLabel}: {coverage.excluded_count}
                  </span>
                  <span className="status-badge status-badge--warn">
                    {copy.coverage.unverifiedLabel}: {coverage.unverified_count}
                  </span>
                </div>
              </section>
            )}

            {/* Plan Switcher Tabs */}
            <section
              className="card migration-plans-card stack-sm"
              aria-label={copy.plans.heading}
              style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
            >
              <h2 style={{ margin: 0, fontSize: "1rem" }}>{copy.plans.heading}</h2>
              {projection.plans.length === 0 ? (
                <EmptyState
                  title={copy.plans.emptyTitle}
                  message={copy.plans.emptyBody}
                  testId="migration-plans-empty"
                />
              ) : (
                <div className="s4r6-list r6-list">
                  {projection.plans.map((p) => {
                    const isActive = selectedMigrationId === p.migration_id;
                    return (
                      <button
                        key={p.migration_id}
                        type="button"
                        className={
                          isActive
                            ? "btn btn-primary touch-target"
                            : "btn btn-secondary touch-target"
                        }
                        data-testid={`migration-plan-tab-${p.migration_id}`}
                        aria-pressed={isActive}
                        onClick={() => handleSelectPlanTab(p.migration_id)}
                        style={{
                          minHeight: "44px",
                          display: "inline-flex",
                          alignItems: "center",
                          gap: "8px",
                          flexWrap: "wrap",
                        }}
                      >
                        <span className="mono-id">{p.migration_id}</span>
                        <StatusBadge
                          tone={planStateTone(p.state)}
                          label={formatMigrationPlanStateLabel(p.state, copy)}
                        />
                        <span className="text-xs">
                          {formatMigrationPhaseLabel(p.phase, copy)} ·{" "}
                          {copy.plans.versionPrefix} v{p.version}
                        </span>
                      </button>
                    );
                  })}
                </div>
              )}
            </section>

            {/* Two-column desktop / single-column 320px grid: Planner + Lifecycle */}
            <div
              className="migration-grid"
              style={{
                display: "grid",
                gridTemplateColumns: "repeat(auto-fit, minmax(min(280px, 100%), 1fr))",
                gap: "16px",
                alignItems: "start",
                minWidth: 0,
                maxWidth: "100%",
              }}
            >
              <div style={{ minWidth: 0 }}>
                <MigrationPlannerPanel
                  locale={locale}
                  resources={resourceOptions}
                  candidates={candidateViews}
                  preview={preview}
                  canManage={canManage && !isOffline}
                  busy={plannerBusy}
                  feedback={plannerFeedback}
                  error={plannerError}
                  onPreview={handlePreview}
                  onCommit={handleCommit}
                />
              </div>

              <div className="stack-md" style={{ minWidth: 0 }}>
                <MigrationLifecyclePanel
                  locale={locale}
                  plan={activePlanSummary}
                  canManage={canManage && !isOffline}
                  busy={lifecycleBusy}
                  feedback={lifecycleFeedback}
                  error={lifecycleError}
                  onStep={handleStep}
                  onActivate={handleActivate}
                  onPause={handlePause}
                  onResume={handleResume}
                  onAuthorizeEnforcement={handleAuthorizeEnforcement}
                  onFinish={handleFinish}
                  onCancel={handleCancel}
                />

                <MigrationCohortList
                  locale={locale}
                  planState={activePlanSummary?.state ?? null}
                  items={cohortRows}
                />
              </div>
            </div>
          </div>
        )}
    </section>
  );
}

export default MigrationView;
