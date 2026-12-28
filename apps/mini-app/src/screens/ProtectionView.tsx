/**
 * DEV-35 S3 Detectors & Newcomer/Raid Protection Workspace (`/app/protection`).
 *
 * Server-backed workspace wired to all 8 DEV-35 `CR-18.*` contracts + `CR-14` Step-Up:
 * - `CR-18.detectors.projection.v1`, `CR-18.rule.evaluate.v1`, `CR-18.detectors.policy.update.v1`
 * - `CR-18.detectors.review.decide.v1`, `CR-18.flood.observe.v1`
 * - `CR-18.protection.{start,stop,observe_join}.v1`
 *
 * Keeps `policyLocale` independent from UI `locale` so raw profanity tokens are never
 * translated when toggling `ru <-> en`, clears transient feedback/error banners on
 * `locale` change, and remains 320px/1280px responsive with zero horizontal overflow.
 */
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { isApiError, newRequestId } from "../api/client";
import {
  decideDetectorReview,
  evaluateDetectorRule,
  fetchDetectorsProjection,
  mintProtectionStepUpProof,
  observeFloodMessage,
  observeProtectionJoin,
  startProtectionMode,
  stopProtectionMode,
  updateDetectorPolicy,
  type DetectorEvaluateResult,
  type DetectorPolicyKind,
  type DetectorPolicyLocale,
  type DetectorsProjectionResult,
  type FloodObserveResult,
  type ProtectionObserveJoinResult,
  type ProtectionReasonCode,
  type ProtectionStepUpCommandId,
} from "../api/detectors";
import type { ApiError } from "../api/types";
import { useI18n } from "../i18n";
import {
  DETECTORS_COPY,
  formatDetectorOutcomeLabel,
  formatDetectorStateLabel,
} from "../i18n/detectorsCopy";
import {
  ErrorState,
  LoadingState,
  OfflineLimitedBanner,
} from "../components/StateViews";
import { useLiveAnnouncer } from "../components/LiveAnnouncer";
import { AntiSpamProfanityPanel } from "../components/AntiSpamProfanityPanel";
import { AntiFloodPanel } from "../components/AntiFloodPanel";
import { NewcomerRaidPanel } from "../components/NewcomerRaidPanel";

export interface ProtectionViewProps {
  locale: "ru" | "en";
  activeTenantId: string;
  subjectId: string;
  permittedActions: readonly string[];
  onGoModeration?: () => void;
  onGoRules?: () => void;
}

type LoadPhase = "LOADING" | "READY" | "FORBIDDEN" | "OFFLINE_LIMITED" | "ERROR";

const DEFAULT_SYNTH_FLOOD_TS_MS = 1_797_200_000_000;
const DEFAULT_SYNTH_PROT_TS_MS = 1_797_201_000_000;
const DEFAULT_SYNTH_JOIN_TS_MS = 1_797_201_060_000;
const DEFAULT_SYNTH_NOW_TS_MS = 1_797_201_120_000;

function parseTimeMsInput(raw: string, fallbackMs: number): number {
  const trimmed = raw.trim();
  if (trimmed.length === 0) {
    return fallbackMs;
  }
  if (/^-?\d+$/.test(trimmed)) {
    const parsedInt = Number.parseInt(trimmed, 10);
    if (Number.isFinite(parsedInt)) {
      return parsedInt;
    }
  }
  const parsedDate = Date.parse(trimmed);
  if (Number.isFinite(parsedDate)) {
    return Math.floor(parsedDate);
  }
  return fallbackMs;
}

export function ProtectionView(props: ProtectionViewProps) {
  const {
    locale,
    activeTenantId,
    permittedActions,
    onGoModeration,
    onGoRules,
  } = props;
  const { translateErrorCode } = useI18n();
  const copy = DETECTORS_COPY[locale];
  const { announce } = useLiveAnnouncer();

  const [phase, setPhase] = useState<LoadPhase>("LOADING");
  const [projection, setProjection] = useState<DetectorsProjectionResult | null>(null);
  const [selectedResourceId, setSelectedResourceId] = useState<string>("");
  const [loadError, setLoadError] = useState<ApiError | null>(null);

  // Panel 1: Anti-Spam & Anti-Profanity state (policyLocale stays independent of UI locale!)
  const [policyKind, setPolicyKind] = useState<DetectorPolicyKind>("ANTI_SPAM");
  const [policyLocale, setPolicyLocale] = useState<DetectorPolicyLocale>("RU");
  const [subjectInput, setSubjectInput] = useState<string>("subj-dev35-sender");
  const [eventIdInput, setEventIdInput] = useState<string>("evt-dev35-1");
  const [messageInput, setMessageInput] = useState<string>(
    "Check promo-spam.invalid offer now",
  );
  const [contextExempt, setContextExempt] = useState<boolean>(false);
  const [allowlistSubjectInput, setAllowlistSubjectInput] = useState<string>("");
  const [textExceptionInput, setTextExceptionInput] = useState<string>("");
  const [lastEvalResult, setLastEvalResult] = useState<DetectorEvaluateResult | null>(
    null,
  );

  // Panel 2: Anti-Flood state
  const [floodSubjectInput, setFloodSubjectInput] = useState<string>("subj-dev35-flood");
  const [floodMsgKeyInput, setFloodMsgKeyInput] = useState<string>("msg-flood-1");
  const [floodTextInput, setFloodTextInput] = useState<string>("hello flood check");
  const [floodTimestampMsInput, setFloodTimestampMsInput] = useState<string>(
    String(DEFAULT_SYNTH_FLOOD_TS_MS),
  );
  const [floodIsEdit, setFloodIsEdit] = useState<boolean>(false);
  const [lastFloodResult, setLastFloodResult] = useState<FloodObserveResult | null>(null);

  // Panel 3: Newcomer & Raid Protection state
  const [durationInput, setDurationInput] = useState<string>("900");
  const [reasonCode, setReasonCode] = useState<ProtectionReasonCode>("MANUAL_RAID");
  const [timeMsInput, setTimeMsInput] = useState<string>(
    String(DEFAULT_SYNTH_PROT_TS_MS),
  );
  const [stepUpProofId, setStepUpProofId] = useState<string>("");
  const [joinSubjectInput, setJoinSubjectInput] = useState<string>("subj-dev35-newcomer");
  const [joinKeyInput, setJoinKeyInput] = useState<string>("join-evt-1");
  const [historyKnown, setHistoryKnown] = useState<boolean>(true);
  const [joinTimeMsInput, setJoinTimeMsInput] = useState<string>(
    String(DEFAULT_SYNTH_JOIN_TS_MS),
  );
  const [observeNowMsInput, setObserveNowMsInput] = useState<string>(
    String(DEFAULT_SYNTH_NOW_TS_MS),
  );
  const [lastJoinResult, setLastJoinResult] =
    useState<ProtectionObserveJoinResult | null>(null);

  // Shared mutation feedback & error banners
  const [busy, setBusy] = useState<boolean>(false);
  const [feedback, setFeedback] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const selectedResourceRef = useRef<string>("");
  const prevTenantRef = useRef<string>(activeTenantId);

  // Reset transient feedback/error banners when UI locale toggles so RU text never leaks into EN.
  // NOTE: `policyLocale` is intentionally NOT reset here!
  useEffect(() => {
    setFeedback(null);
    setError(null);
  }, [locale]);

  useEffect(() => {
    if (prevTenantRef.current !== activeTenantId) {
      prevTenantRef.current = activeTenantId;
      selectedResourceRef.current = "";
      setSelectedResourceId("");
      setLastEvalResult(null);
      setLastFloodResult(null);
      setLastJoinResult(null);
      setStepUpProofId("");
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
        case "CLOCK_UNSAFE":
          return copy.errors.clockUnsafe;
        case "ALREADY_ACTIVE":
          return copy.errors.alreadyActive;
        case "STEP_UP_REQUIRED":
          return copy.errors.stepUpRequired;
        case "STEP_UP_EXPIRED":
        case "CHALLENGE_EXPIRED":
          return copy.errors.stepUpExpired;
        case "STEP_UP_PROOF_ALREADY_CONSUMED":
          return copy.errors.stepUpConsumed;
        case "VERSION_CONFLICT":
          return copy.errors.versionConflict;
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
      readonly nowMs?: number;
      readonly silent?: boolean;
      readonly signal?: AbortSignal;
    }) => {
      if (!opts?.silent) {
        setPhase("LOADING");
      }
      setLoadError(null);

      const reqResourceId =
        opts && "resourceId" in opts
          ? (opts.resourceId ?? "")
          : selectedResourceRef.current;

      try {
        const res = await fetchDetectorsProjection(activeTenantId, {
          resourceId: reqResourceId || undefined,
          nowMs: opts?.nowMs,
          signal: opts?.signal,
        });
        if (opts?.signal?.aborted) {
          return;
        }
        const proj = res.result;
        setProjection(proj);
        selectedResourceRef.current = proj.resource_id;
        setSelectedResourceId(proj.resource_id);
        setPhase("READY");
        announce(`${copy.announcements.loadedPrefix} ${proj.review_items.length}`);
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

  const canEvaluate = effectivePermitted.has("detectors.evaluate");
  const canDecideReview = effectivePermitted.has("detectors.review");
  const canManagePolicy = effectivePermitted.has("detectors.policy.manage");
  const canManageProtection = effectivePermitted.has("detectors.protection.manage");
  const isOffline = phase === "OFFLINE_LIMITED";

  const activeResourceId =
    selectedResourceId || projection?.resource_id || "res-alpha-1";

  const handleSelectResource = (nextResourceId: string) => {
    selectedResourceRef.current = nextResourceId;
    setSelectedResourceId(nextResourceId);
    setLastEvalResult(null);
    setLastFloodResult(null);
    setLastJoinResult(null);
    setFeedback(null);
    setError(null);
    void loadWorkspace({ resourceId: nextResourceId, silent: true });
  };

  const handleEvaluate = async () => {
    if (isOffline || busy || !canEvaluate) {
      return;
    }
    setBusy(true);
    setFeedback(null);
    setError(null);

    try {
      const expectedVersion = Math.max(1, projection?.state_version ?? 1);
      const hasLink =
        messageInput.includes("http://") ||
        messageInput.includes("https://") ||
        messageInput.includes(".invalid") ||
        messageInput.includes(".example");
      const res = await evaluateDetectorRule(activeTenantId, {
        policyKind,
        policyLocale: policyKind === "ANTI_PROFANITY" ? policyLocale : undefined,
        resourceId: activeResourceId,
        subjectId: subjectInput.trim() || "subj-dev35-sender",
        eventId: eventIdInput.trim() || newRequestId("evt-det"),
        messageText: messageInput,
        hasLink,
        contextExempt,
        nowMs: Date.now(),
        expectedVersion,
      });
      setLastEvalResult(res.result);
      setFeedback(
        `${copy.feedback.evaluationDonePrefix} ${formatDetectorStateLabel(res.result.state, copy)}`,
      );
      announce(copy.announcements.evaluated);
      await loadWorkspace({ resourceId: activeResourceId, silent: true });
    } catch (err) {
      if (isApiError(err) && err.code === "VERSION_CONFLICT") {
        await loadWorkspace({ resourceId: activeResourceId, silent: true });
      }
      setError(mapActionError(err));
    } finally {
      setBusy(false);
    }
  };

  const handleUpdatePolicy = async () => {
    if (isOffline || busy || !canManagePolicy) {
      return;
    }
    setBusy(true);
    setFeedback(null);
    setError(null);

    try {
      const expectedVersion = Math.max(1, projection?.state_version ?? 1);
      await updateDetectorPolicy(activeTenantId, {
        resourceId: activeResourceId,
        policyKind,
        policyLocale: policyKind === "ANTI_PROFANITY" ? policyLocale : undefined,
        addAllowlistSubject: allowlistSubjectInput.trim() || undefined,
        addTextException: textExceptionInput.trim() || undefined,
        expectedVersion,
      });
      setAllowlistSubjectInput("");
      setTextExceptionInput("");
      setFeedback(copy.feedback.policyUpdated);
      await loadWorkspace({ resourceId: activeResourceId, silent: true });
    } catch (err) {
      if (isApiError(err) && err.code === "VERSION_CONFLICT") {
        await loadWorkspace({ resourceId: activeResourceId, silent: true });
      }
      setError(mapActionError(err));
    } finally {
      setBusy(false);
    }
  };

  const handleDecideReview = async (
    reviewItemId: string,
    decision: "CONFIRMED" | "FALSE_POSITIVE",
    addSubjectException?: boolean,
  ) => {
    if (isOffline || busy || !canDecideReview) {
      return;
    }
    setBusy(true);
    setFeedback(null);
    setError(null);

    try {
      const expectedVersion = Math.max(1, projection?.state_version ?? 1);
      const reason =
        decision === "CONFIRMED"
          ? "Confirmed by moderator review"
          : "Marked false positive by review";
      await decideDetectorReview(activeTenantId, {
        reviewItemId,
        decision,
        reason,
        addSubjectException,
        expectedVersion,
        resourceId: activeResourceId,
      });
      setFeedback(`${copy.feedback.reviewDecidedPrefix} ${decision}`);
      await loadWorkspace({ resourceId: activeResourceId, silent: true });
    } catch (err) {
      if (isApiError(err) && err.code === "VERSION_CONFLICT") {
        await loadWorkspace({ resourceId: activeResourceId, silent: true });
      }
      setError(mapActionError(err));
    } finally {
      setBusy(false);
    }
  };

  const handleObserveFlood = async () => {
    if (isOffline || busy || !canEvaluate) {
      return;
    }
    setBusy(true);
    setFeedback(null);
    setError(null);

    try {
      const expectedVersion = Math.max(1, projection?.state_version ?? 1);
      const observedAtMs = parseTimeMsInput(
        floodTimestampMsInput,
        DEFAULT_SYNTH_FLOOD_TS_MS,
      );
      const res = await observeFloodMessage(activeTenantId, {
        resourceId: activeResourceId,
        subjectId: floodSubjectInput.trim() || "subj-dev35-flood",
        providerMessageKey: floodMsgKeyInput.trim() || newRequestId("msg-flood"),
        messageText: floodTextInput,
        isEdit: floodIsEdit,
        observedAtMs,
        expectedVersion,
      });
      setLastFloodResult(res.result);
      setFeedback(
        `${copy.feedback.floodObservedPrefix} ${formatDetectorOutcomeLabel(res.result.fact_kind, copy)}`,
      );
      announce(copy.announcements.floodObserved);
      await loadWorkspace({ resourceId: activeResourceId, silent: true });
    } catch (err) {
      if (isApiError(err) && err.code === "VERSION_CONFLICT") {
        await loadWorkspace({ resourceId: activeResourceId, silent: true });
      }
      setError(mapActionError(err));
    } finally {
      setBusy(false);
    }
  };

  const handleMintStepUp = async (commandId?: ProtectionStepUpCommandId) => {
    if (isOffline || busy || !canManageProtection) {
      return;
    }
    setBusy(true);
    setFeedback(null);
    setError(null);

    try {
      const resolvedCmd: ProtectionStepUpCommandId =
        commandId ??
        (projection?.protection_mode.state === "ACTIVE"
          ? "CR-18.protection.stop.v1"
          : "CR-18.protection.start.v1");
      const proofId = await mintProtectionStepUpProof(
        activeTenantId,
        resolvedCmd,
        activeResourceId,
      );
      setStepUpProofId(proofId);
      setFeedback(copy.feedback.stepUpMinted);
    } catch (err) {
      setError(mapActionError(err));
    } finally {
      setBusy(false);
    }
  };

  const handleStartProtection = async () => {
    if (isOffline || busy || !canManageProtection) {
      return;
    }
    const parsedDuration = Number.parseInt(durationInput.trim(), 10);
    if (!Number.isFinite(parsedDuration)) {
      setError(copy.errors.invalidDuration);
      return;
    }

    setBusy(true);
    setFeedback(null);
    setError(null);

    try {
      const expectedVersion = Math.max(1, projection?.state_version ?? 1);
      const activatedAtMs = parseTimeMsInput(timeMsInput, DEFAULT_SYNTH_PROT_TS_MS);
      const res = await startProtectionMode(activeTenantId, {
        resourceId: activeResourceId,
        durationSeconds: parsedDuration,
        reasonCode,
        activatedAtMs,
        expectedVersion,
        stepUpProofId,
      });
      setStepUpProofId("");
      setFeedback(
        `${copy.feedback.protectionStartedPrefix} ${formatDetectorStateLabel(res.result.state, copy)}`,
      );
      announce(copy.announcements.protectionUpdated);
      await loadWorkspace({
        resourceId: activeResourceId,
        nowMs: activatedAtMs,
        silent: true,
      });
    } catch (err) {
      if (isApiError(err) && err.code === "VERSION_CONFLICT") {
        await loadWorkspace({ resourceId: activeResourceId, silent: true });
      }
      setError(mapActionError(err));
    } finally {
      setBusy(false);
    }
  };

  const handleStopProtection = async () => {
    if (isOffline || busy || !canManageProtection) {
      return;
    }
    const modeId = projection?.protection_mode.mode_id;
    if (!modeId) {
      setError(copy.errors.noActiveModeToStop);
      return;
    }

    setBusy(true);
    setFeedback(null);
    setError(null);

    try {
      const expectedVersion = Math.max(1, projection?.state_version ?? 1);
      const stoppedAtMs = parseTimeMsInput(timeMsInput, DEFAULT_SYNTH_PROT_TS_MS + 60_000);
      await stopProtectionMode(activeTenantId, {
        resourceId: activeResourceId,
        modeId,
        stoppedAtMs,
        expectedVersion,
        stepUpProofId,
      });
      setStepUpProofId("");
      setFeedback(copy.feedback.protectionStopped);
      announce(copy.announcements.protectionUpdated);
      await loadWorkspace({
        resourceId: activeResourceId,
        nowMs: stoppedAtMs,
        silent: true,
      });
    } catch (err) {
      if (isApiError(err) && err.code === "VERSION_CONFLICT") {
        await loadWorkspace({ resourceId: activeResourceId, silent: true });
      }
      setError(mapActionError(err));
    } finally {
      setBusy(false);
    }
  };

  const handleObserveJoin = async () => {
    if (isOffline || busy || !canEvaluate) {
      return;
    }
    setBusy(true);
    setFeedback(null);
    setError(null);

    try {
      const expectedVersion = Math.max(1, projection?.state_version ?? 1);
      const nowMs = parseTimeMsInput(observeNowMsInput, DEFAULT_SYNTH_NOW_TS_MS);
      const observedJoinAtMs = historyKnown
        ? parseTimeMsInput(joinTimeMsInput, DEFAULT_SYNTH_JOIN_TS_MS)
        : null;
      const res = await observeProtectionJoin(activeTenantId, {
        resourceId: activeResourceId,
        subjectId: joinSubjectInput.trim() || "subj-dev35-newcomer",
        providerJoinEventKey: joinKeyInput.trim() || undefined,
        historyKnown,
        observedJoinAtMs,
        nowMs,
        expectedVersion,
      });
      setLastJoinResult(res.result);
      setFeedback(
        `${copy.feedback.joinObservedPrefix} ${formatDetectorOutcomeLabel(res.result.outcome, copy)}`,
      );
      announce(copy.announcements.protectionUpdated);
      await loadWorkspace({
        resourceId: activeResourceId,
        nowMs,
        silent: true,
      });
    } catch (err) {
      if (isApiError(err) && err.code === "VERSION_CONFLICT") {
        await loadWorkspace({ resourceId: activeResourceId, silent: true });
      }
      setError(mapActionError(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <section
      className="protection-workspace stack-md"
      data-testid="protection-view"
      aria-label={copy.title}
      style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
    >
      {/* Header */}
      <header
        className="card protection-card stack-sm"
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
            {onGoModeration && (
              <button
                type="button"
                className="btn btn-secondary touch-target"
                data-testid="protection-go-moderation-btn"
                onClick={onGoModeration}
                style={{ minHeight: "44px" }}
              >
                {copy.goModerationBtn}
              </button>
            )}
            {onGoRules && (
              <button
                type="button"
                className="btn btn-secondary touch-target"
                data-testid="protection-go-rules-btn"
                onClick={onGoRules}
                style={{ minHeight: "44px" }}
              >
                {copy.goRulesBtn}
              </button>
            )}
            <button
              type="button"
              className="btn btn-secondary touch-target"
              data-testid="protection-refresh-btn"
              disabled={phase === "LOADING" || busy}
              onClick={() => {
                void loadWorkspace({ resourceId: activeResourceId });
              }}
              style={{ minHeight: "44px" }}
            >
              {copy.refreshBtn}
            </button>
          </div>
        </div>

        {/* Resource selector */}
        {projection && projection.resources.length > 0 && (
          <div className="stack-xs" style={{ minWidth: 0, maxWidth: "460px" }}>
            <label className="field-label" htmlFor="protection-resource-select">
              {copy.resourceLabel}
            </label>
            <select
              id="protection-resource-select"
              className="field-select"
              data-testid="protection-resource-select"
              value={activeResourceId}
              disabled={busy}
              onChange={(e) => handleSelectResource(e.target.value)}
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
          </div>
        )}
      </header>

      {/* Non-claim observability banner */}
      <div
        className="card card-subtle stack-xs"
        data-testid="protection-nonclaim-banner"
        role="note"
        style={{
          minWidth: 0,
          maxWidth: "100%",
          boxSizing: "border-box",
          border: "1px solid var(--border-subtle, #CBD5E1)",
        }}
      >
        <strong className="text-sm">{copy.nonClaimHeading}</strong>
        <p className="text-sm text-muted" style={{ margin: 0, overflowWrap: "anywhere" }}>
          {copy.nonClaimNotice}
        </p>
      </div>

      {/* Offline limited banner */}
      {isOffline && (
        <OfflineLimitedBanner
          scopeLabel={activeResourceId}
          onRetry={() => {
            void loadWorkspace({ resourceId: activeResourceId });
          }}
          testId="protection-offline-banner"
        />
      )}

      {/* Loading / Forbidden / Error states */}
      {phase === "LOADING" && (
        <LoadingState
          message={copy.loadingMessage}
          testId="protection-loading-state"
        />
      )}

      {phase === "FORBIDDEN" && (
        <ErrorState
          code="FORBIDDEN"
          message={copy.forbiddenTitle}
          detail={copy.forbiddenBody}
          correlationId={loadError?.correlation_id ?? null}
          retryable={false}
          testId="protection-forbidden-state"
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
          testId="protection-error-state"
        />
      )}

      {/* Feedback & action error banners */}
      {feedback && (
        <div
          className="card state-panel state-panel--ok"
          data-testid="protection-feedback"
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
          data-testid="protection-error"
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

      {/* Main 3 Detector & Protection Panels */}
      {(phase === "READY" || (phase === "OFFLINE_LIMITED" && projection !== null)) &&
        projection !== null && (
          <div className="stack-md" style={{ minWidth: 0, maxWidth: "100%" }}>
            {(!canManagePolicy || !canManageProtection) && (
              <div
                className="card card-subtle"
                data-testid="protection-readonly-notice"
                role="status"
                style={{ minWidth: 0, boxSizing: "border-box" }}
              >
                <p className="text-sm text-muted" style={{ margin: 0 }}>
                  {copy.readOnlyNotice}
                </p>
              </div>
            )}

            <div className="r6-actions s5-jump">
              {["anti-spam-profanity-panel", "anti-flood-panel", "newcomer-raid-panel"].map((id, i) =>
                <button key={id} type="button" className="btn" onClick={e => {
                  const target = e.currentTarget.closest(".protection-workspace")?.querySelector<HTMLElement>('[data-testid="'+id+'"] h2');
                  if (target) { target.tabIndex = -1; target.focus(); target.scrollIntoView({block:"start"}); }
                }}>{(locale === "ru" ? ["Спам", "Флуд", "Новички"] : ["Spam", "Flood", "Newcomers"])[i]}</button>)}
            </div>
            <div
              className="protection-grid"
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
                <AntiSpamProfanityPanel
                  locale={locale}
                  busy={busy}
                  canEvaluate={canEvaluate && !isOffline}
                  canManagePolicy={canManagePolicy && !isOffline}
                  canDecideReview={canDecideReview && !isOffline}
                  antiSpamPolicy={projection.policies.anti_spam}
                  antiProfanityRu={projection.policies.anti_profanity_ru}
                  antiProfanityEn={projection.policies.anti_profanity_en}
                  reviewItems={[...projection.review_items]}
                  policyKind={policyKind}
                  policyLocale={policyLocale}
                  subjectInput={subjectInput}
                  eventIdInput={eventIdInput}
                  messageInput={messageInput}
                  contextExempt={contextExempt}
                  allowlistSubjectInput={allowlistSubjectInput}
                  textExceptionInput={textExceptionInput}
                  lastEvalResult={lastEvalResult}
                  onPolicyKindChange={setPolicyKind}
                  onPolicyLocaleChange={setPolicyLocale}
                  onSubjectInputChange={setSubjectInput}
                  onEventIdInputChange={setEventIdInput}
                  onMessageInputChange={setMessageInput}
                  onContextExemptChange={setContextExempt}
                  onAllowlistSubjectInputChange={setAllowlistSubjectInput}
                  onTextExceptionInputChange={setTextExceptionInput}
                  onEvaluate={handleEvaluate}
                  onUpdatePolicy={handleUpdatePolicy}
                  onDecideReview={handleDecideReview}
                />

                <AntiFloodPanel
                  locale={locale}
                  busy={busy}
                  canEvaluate={canEvaluate && !isOffline}
                  floodPolicy={projection.policies.anti_flood}
                  floodWindows={[...projection.flood_windows]}
                  suppressionStates={[...projection.suppression_states]}
                  subjectInput={floodSubjectInput}
                  msgKeyInput={floodMsgKeyInput}
                  textInput={floodTextInput}
                  timestampMsInput={floodTimestampMsInput}
                  isEdit={floodIsEdit}
                  lastFloodResult={lastFloodResult}
                  onSubjectInputChange={setFloodSubjectInput}
                  onMsgKeyInputChange={setFloodMsgKeyInput}
                  onTextInputChange={setFloodTextInput}
                  onTimestampMsInputChange={setFloodTimestampMsInput}
                  onIsEditChange={setFloodIsEdit}
                  onObserveFlood={handleObserveFlood}
                />
              </div>

              <div style={{ minWidth: 0 }}>
                <NewcomerRaidPanel
                  locale={locale}
                  busy={busy}
                  canManageProtection={canManageProtection && !isOffline}
                  canEvaluate={canEvaluate && !isOffline}
                  protectionPolicy={projection.policies.protection}
                  protectionMode={projection.protection_mode}
                  protectionHistory={[...projection.protection_history]}
                  newcomerEpisodes={[...projection.newcomer_episodes]}
                  auditLog={[...projection.audit_log]}
                  durationInput={durationInput}
                  reasonCode={reasonCode}
                  timeMsInput={timeMsInput}
                  stepUpProofId={stepUpProofId}
                  joinSubjectInput={joinSubjectInput}
                  joinKeyInput={joinKeyInput}
                  historyKnown={historyKnown}
                  joinTimeMsInput={joinTimeMsInput}
                  observeNowMsInput={observeNowMsInput}
                  lastJoinResult={lastJoinResult}
                  onDurationInputChange={setDurationInput}
                  onReasonCodeChange={setReasonCode}
                  onTimeMsInputChange={setTimeMsInput}
                  onMintStepUp={handleMintStepUp}
                  onStartProtection={handleStartProtection}
                  onStopProtection={handleStopProtection}
                  onJoinSubjectInputChange={setJoinSubjectInput}
                  onJoinKeyInputChange={setJoinKeyInput}
                  onHistoryKnownChange={setHistoryKnown}
                  onJoinTimeMsInputChange={setJoinTimeMsInput}
                  onObserveNowMsInputChange={setObserveNowMsInput}
                  onObserveJoin={handleObserveJoin}
                />
              </div>
            </div>
          </div>
        )}
    </section>
  );
}

export default ProtectionView;
