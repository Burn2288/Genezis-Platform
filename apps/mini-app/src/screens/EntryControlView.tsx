import { EntryModeSettings } from "./EntryModeSettings";
/**
 * DEV-29 S9 Entry Control Workspace (`/app/entry-control`).
 *
 * Exposes 6 interactive server-backed panels (`policy`, `guard`, `flexible`,
 * `fallback`, `reminders`, `operations`) using real contracts
 * (`CR-04.entry.projection.v1`, `CR-01.resource.update.v1`, `CR-08.restriction.{apply,lift}.v1`,
 * `CR-10.operation.{reconcile,cancel}.v1`, `CR-04.entry.action.v1`) with strict
 * System Decision vs Operation State vs Telegram Observation separation.
 */
import { useCallback, useEffect, useRef, useState } from "react";
import { isApiError } from "../api/client";
import { readResource } from "../api/management";
import {
  answerGuardQuery,
  applyRestriction,
  cancelOperation,
  cancelReminder,
  completeFlexibleOnboarding,
  evaluateReminders,
  liftRestriction,
  readEntryProjection,
  reconcileOperation,
  requestFallbackRecovery,
  scheduleReminder,
  updateEntryPolicy,
  verifyGuardConfig,
  type EntryMode,
  type EntryOperationState,
  type EntryProjectionResult,
  type GuardAnswerAction,
  type RestrictionCause,
  type TriState,
} from "../api/entry";
import type { ApiError } from "../api/types";
import { useI18n } from "../i18n";
import { ENTRY_COPY } from "../i18n/entryCopy";
import { useHome } from "../state/homeContext";
import { useSession } from "../state/sessionContext";
import { StatusBadge, type StatusTone } from "../components/StatusBadge";
import { StepUpPanel, type StepUpReadyPayload } from "../components/StepUpPanel";
import {
  ErrorState,
  LoadingState,
  OfflineLimitedBanner,
} from "../components/StateViews";
import { useLiveAnnouncer } from "../components/LiveAnnouncer";
import { EntryFallbackBanner } from "./EntryFallbackBanner";

export interface EntryControlViewProps {
  readonly managed?: {
    tenantId: string;
    communityId: string;
    resource: import("../api/types").ManagedResourceItem;
  };
  readonly onBack?: () => void;
}

type EntryTabKey =
  | "policy"
  | "guard"
  | "flexible"
  | "fallback"
  | "reminders"
  | "operations";

type LoadPhase = "LOADING" | "READY" | "FORBIDDEN" | "OFFLINE_LIMITED" | "ERROR";

const RESOURCE_IDS = [
  "res-alpha-1",
  "res-alpha-basic",
  "res-alpha-channel",
  "res-alpha-discussion",
] as const;

function triStateTone(state: TriState): StatusTone {
  if (state === "TRUE") return "ok";
  if (state === "FALSE") return "danger";
  return "warn";
}

function opStateTone(state: EntryOperationState): StatusTone {
  if (state === "CONFIRMED") return "ok";
  if (state === "FAILED") return "danger";
  if (state === "UNKNOWN" || state === "EXPIRED") return "warn";
  if (state === "CANCELLED" || state === "SUPERSEDED") return "neutral";
  return "info";
}

function causeTone(cause: RestrictionCause): StatusTone {
  return cause === "ONBOARDING" ? "info" : "danger";
}

function defaultResourceName(resourceId: string): string {
  switch (resourceId) {
    case "res-alpha-basic":
      return "Alpha Basic Group";
    case "res-alpha-channel":
      return "Alpha Broadcast Channel";
    case "res-alpha-discussion":
      return "Alpha Discussion Group";
    default:
      return "Alpha Primary Group";
  }
}

function LegacyEntryControl({ onBack }: EntryControlViewProps) {
  const { locale, translateErrorCode, formatUtcDateTime } = useI18n();
  const copy = ENTRY_COPY[locale];
  const home = useHome();
  const session = useSession();
  const { announce } = useLiveAnnouncer();

  const tenantId =
    home.activeProjectId ??
    home.homeContext?.active_project_id ??
    session.defaultTenantId ??
    "proj-alpha";

  const [selectedResourceId, setSelectedResourceId] = useState<string>("res-alpha-1");
  const [selectedSubjectId, setSelectedSubjectId] = useState<string>("subj-dev25-applicant");
  const [activeTab, setActiveTab] = useState<EntryTabKey>("policy");

  const [phase, setPhase] = useState<LoadPhase>("LOADING");
  const [projection, setProjection] = useState<EntryProjectionResult | null>(null);
  const [resourceVersion, setResourceVersion] = useState<number>(1);
  const [resourceName, setResourceName] = useState<string>(defaultResourceName("res-alpha-1"));
  const [loadError, setLoadError] = useState<ApiError | null>(null);

  // Policy panel state
  const [targetMode, setTargetMode] = useState<EntryMode>("STRICT");
  const [stepUp, setStepUp] = useState<StepUpReadyPayload | null>(null);
  const [stepUpKey, setStepUpKey] = useState<number>(0);
  const [savingPolicy, setSavingPolicy] = useState<boolean>(false);
  const [policySaved, setPolicySaved] = useState<boolean>(false);
  const [policyError, setPolicyError] = useState<string | null>(null);

  // Guard panel state
  const [guardBusy, setGuardBusy] = useState<boolean>(false);
  const [guardNotice, setGuardNotice] = useState<string | null>(null);
  const [guardError, setGuardError] = useState<string | null>(null);

  // Flexible & restrictions state
  const [restrictionCause, setRestrictionCause] = useState<RestrictionCause>("ONBOARDING");
  const [restrictionReason, setRestrictionReason] = useState<string>(
    "Onboarding pending completion",
  );
  const [flexBusy, setFlexBusy] = useState<boolean>(false);
  const [flexNotice, setFlexNotice] = useState<string | null>(null);
  const [flexError, setFlexError] = useState<string | null>(null);

  // Fallback state
  const [fallbackBusy, setFallbackBusy] = useState<boolean>(false);
  const [fallbackNotice, setFallbackNotice] = useState<string | null>(null);

  // Reminders state
  const [reminderBusy, setReminderBusy] = useState<boolean>(false);
  const [reminderNotice, setReminderNotice] = useState<string | null>(null);
  const [reminderError, setReminderError] = useState<string | null>(null);

  // Operations state
  const [opBusyId, setOpBusyId] = useState<string | null>(null);
  const [opNotice, setOpNotice] = useState<string | null>(null);
  const [opError, setOpError] = useState<string | null>(null);

  const formatErr = useCallback(
    (rawErr: unknown): string => {
      if (isApiError(rawErr)) {
        const detail = copy.errorDetails[rawErr.code];
        return detail ? `${detail} (${rawErr.code})` : translateErrorCode(rawErr.code);
      }
      return translateErrorCode("TEMPORARILY_UNAVAILABLE");
    },
    [copy.errorDetails, translateErrorCode],
  );

  const loadSnapshot = useCallback(
    async (resId: string, subjId: string) => {
      setPhase("LOADING");
      setLoadError(null);
      try {
        const projEnv = await readEntryProjection({
          tenantId,
          resourceId: resId,
          view: "ADMIN",
          subjectId: subjId || undefined,
        });
        const data = projEnv.result;
        setProjection(data);
        if (data.policy) {
          setTargetMode(data.policy.mode);
        }
        try {
          const resEnv = await readResource(tenantId, resId);
          setResourceVersion(Number(resEnv.result.version || 1));
          setResourceName(resEnv.result.name || defaultResourceName(resId));
        } catch {
          setResourceVersion(data.policy?.version ?? 1);
          setResourceName(defaultResourceName(resId));
        }
        setPhase("READY");
      } catch (rawErr: unknown) {
        if (isApiError(rawErr)) {
          if (rawErr.offline) {
            setPhase("OFFLINE_LIMITED");
          } else if (rawErr.httpStatus === 403 || rawErr.code === "FORBIDDEN") {
            setPhase("FORBIDDEN");
          } else {
            setLoadError(rawErr);
            setPhase("ERROR");
          }
        } else {
          setLoadError({ code: "TEMPORARILY_UNAVAILABLE", retryable: true });
          setPhase("ERROR");
        }
      }
    },
    [tenantId],
  );

  useEffect(() => {
    setPolicySaved(false);
    setPolicyError(null);
    setStepUp(null);
    setStepUpKey((k) => k + 1);
    setGuardNotice(null);
    setGuardError(null);
    setFlexNotice(null);
    setFlexError(null);
    setFallbackNotice(null);
    setReminderNotice(null);
    setReminderError(null);
    setOpNotice(null);
    setOpError(null);
    void loadSnapshot(selectedResourceId, selectedSubjectId);
  }, [loadSnapshot, selectedResourceId, selectedSubjectId]);

  const handleSavePolicy = async () => {
    if (!projection?.policy) return;
    setSavingPolicy(true);
    setPolicySaved(false);
    setPolicyError(null);
    try {
      const res = await updateEntryPolicy({
        tenantId,
        resourceId: selectedResourceId,
        name: resourceName,
        entryMode: targetMode,
        initialSpaceIds: projection.policy.initial_space_ids.length > 0
          ? projection.policy.initial_space_ids
          : [selectedResourceId],
        expectedVersion: resourceVersion,
        expectedPolicyRevision: projection.policy.policy_revision,
        proofId: stepUp?.proofId ?? null,
      });
      setResourceVersion(res.result.version);
      setStepUp(null);
      setStepUpKey((k) => k + 1);
      setPolicySaved(true);
      announce(copy.policy.savedBanner, "polite");
      await loadSnapshot(selectedResourceId, selectedSubjectId);
    } catch (err: unknown) {
      setPolicyError(formatErr(err));
      if (isApiError(err) && err.code !== "INVALID_STATE") {
        setStepUp(null);
        setStepUpKey((k) => k + 1);
      }
    } finally {
      setSavingPolicy(false);
    }
  };

  const handleVerifyGuard = async () => {
    setGuardBusy(true);
    setGuardNotice(null);
    setGuardError(null);
    try {
      await verifyGuardConfig({
        tenantId,
        resourceId: selectedResourceId,
        botId: projection?.resource.guard_bot_id ?? undefined,
      });
      setGuardNotice(copy.guard.verifiedBanner);
      await loadSnapshot(selectedResourceId, selectedSubjectId);
    } catch (err: unknown) {
      setGuardError(formatErr(err));
    } finally {
      setGuardBusy(false);
    }
  };

  const handleAnswerQuery = async (action: GuardAnswerAction) => {
    if (!projection?.guard_query) return;
    setGuardBusy(true);
    setGuardNotice(null);
    setGuardError(null);
    try {
      await answerGuardQuery({
        tenantId,
        resourceId: selectedResourceId,
        queryId: projection.guard_query.query_id,
        action,
      });
      setGuardNotice(copy.guard.answeredBanner);
      await loadSnapshot(selectedResourceId, selectedSubjectId);
    } catch (err: unknown) {
      setGuardError(formatErr(err));
    } finally {
      setGuardBusy(false);
    }
  };

  const handleApplyRestriction = async () => {
    setFlexBusy(true);
    setFlexNotice(null);
    setFlexError(null);
    try {
      const targetSubj = selectedSubjectId || "subj-dev25-applicant";
      await applyRestriction({
        tenantId,
        resourceId: selectedResourceId,
        subjectSelector: targetSubj,
        cause: restrictionCause,
        until: "2027-12-31T23:59:59Z",
        reason: restrictionReason.trim() || "Onboarding restriction",
        expectedVersion: projection?.policy?.version ?? 1,
      });
      await loadSnapshot(selectedResourceId, selectedSubjectId);
    } catch (err: unknown) {
      setFlexError(formatErr(err));
    } finally {
      setFlexBusy(false);
    }
  };

  const handleLiftRestriction = async (restrictionId: string, version: number) => {
    setFlexBusy(true);
    setFlexNotice(null);
    setFlexError(null);
    try {
      await liftRestriction({
        tenantId,
        resourceId: selectedResourceId,
        restrictionId,
        reason: "Operator lifted restriction",
        expectedVersion: version,
      });
      await loadSnapshot(selectedResourceId, selectedSubjectId);
    } catch (err: unknown) {
      setFlexError(formatErr(err));
    } finally {
      setFlexBusy(false);
    }
  };

  const handleCompleteFlexible = async () => {
    setFlexBusy(true);
    setFlexNotice(null);
    setFlexError(null);
    try {
      await completeFlexibleOnboarding({
        tenantId,
        resourceId: selectedResourceId,
        communityId: projection?.metadata.community_id ?? "comm-alpha",
        subjectId: selectedSubjectId || "subj-dev25-applicant",
      });
      setFlexNotice(copy.flexible.completeBanner);
      await loadSnapshot(selectedResourceId, selectedSubjectId);
    } catch (err: unknown) {
      setFlexError(formatErr(err));
    } finally {
      setFlexBusy(false);
    }
  };

  const handleRequestRecovery = async () => {
    setFallbackBusy(true);
    setFallbackNotice(null);
    try {
      await requestFallbackRecovery({
        tenantId,
        resourceId: selectedResourceId,
        episodeId: projection?.local_decision?.episode_id,
        subjectId: selectedSubjectId || undefined,
      });
      setFallbackNotice(copy.fallback.requestedBanner);
      await loadSnapshot(selectedResourceId, selectedSubjectId);
    } catch (err: unknown) {
      setFallbackNotice(formatErr(err));
    } finally {
      setFallbackBusy(false);
    }
  };

  const handleScheduleReminder = async () => {
    setReminderBusy(true);
    setReminderNotice(null);
    setReminderError(null);
    try {
      await scheduleReminder({
        tenantId,
        resourceId: selectedResourceId,
        communityId: projection?.metadata.community_id ?? "comm-alpha",
        subjectId: selectedSubjectId || "subj-dev25-applicant",
        expectedVersion: projection?.policy?.version ?? 1,
        noticeKind: "ONB_REM",
        episodeId: projection?.local_decision?.episode_id,
      });
      setReminderNotice(copy.reminders.actionDoneBanner);
      await loadSnapshot(selectedResourceId, selectedSubjectId);
    } catch (err: unknown) {
      setReminderError(formatErr(err));
    } finally {
      setReminderBusy(false);
    }
  };

  const handleEvaluateReminders = async () => {
    setReminderBusy(true);
    setReminderNotice(null);
    setReminderError(null);
    try {
      await evaluateReminders({
        tenantId,
        resourceId: selectedResourceId,
        subjectId: selectedSubjectId || undefined,
      });
      setReminderNotice(copy.reminders.actionDoneBanner);
      await loadSnapshot(selectedResourceId, selectedSubjectId);
    } catch (err: unknown) {
      setReminderError(formatErr(err));
    } finally {
      setReminderBusy(false);
    }
  };

  const handleCancelReminder = async (reminderId: string) => {
    setReminderBusy(true);
    setReminderNotice(null);
    setReminderError(null);
    try {
      await cancelReminder({
        tenantId,
        resourceId: selectedResourceId,
        reminderId,
        reason: "OPERATOR_CANCELLED",
      });
      setReminderNotice(copy.reminders.actionDoneBanner);
      await loadSnapshot(selectedResourceId, selectedSubjectId);
    } catch (err: unknown) {
      setReminderError(formatErr(err));
    } finally {
      setReminderBusy(false);
    }
  };

  const handleReconcileOp = async (operationId: string, version: number) => {
    setOpBusyId(operationId);
    setOpNotice(null);
    setOpError(null);
    try {
      const res = await reconcileOperation({
        tenantId,
        resourceId: selectedResourceId,
        operationId,
        expectedVersion: version,
      });
      setOpNotice(
        `${copy.operations.actionResultPrefix}: ${copy.opStates[res.result.state]} (${res.result.reason_code})`,
      );
      await loadSnapshot(selectedResourceId, selectedSubjectId);
    } catch (err: unknown) {
      setOpError(formatErr(err));
    } finally {
      setOpBusyId(null);
    }
  };

  const handleCancelOp = async (operationId: string, version: number) => {
    setOpBusyId(operationId);
    setOpNotice(null);
    setOpError(null);
    try {
      const res = await cancelOperation({
        tenantId,
        resourceId: selectedResourceId,
        operationId,
        expectedVersion: version,
      });
      const detail = copy.errorDetails[res.result.reason_code] ?? res.result.reason_code;
      setOpNotice(
        `${copy.operations.actionResultPrefix}: ${copy.opStates[res.result.state]} — ${detail}`,
      );
      await loadSnapshot(selectedResourceId, selectedSubjectId);
    } catch (err: unknown) {
      setOpError(formatErr(err));
    } finally {
      setOpBusyId(null);
    }
  };

  const resourceLabelFor = (rid: string): string => {
    switch (rid) {
      case "res-alpha-basic":
        return copy.resources.basicGroup;
      case "res-alpha-channel":
        return copy.resources.broadcastChannel;
      case "res-alpha-discussion":
        return copy.resources.discussionGroup;
      default:
        return copy.resources.primarySupergroup;
    }
  };

  const causeLabelFor = (cause: RestrictionCause): string => {
    switch (cause) {
      case "ONBOARDING":
        return copy.flexible.onboardingCauseBadge;
      case "MANUAL":
        return copy.flexible.manualCauseBadge;
      case "SPAM":
        return copy.flexible.spamCauseBadge;
      case "ABUSE":
        return copy.flexible.abuseCauseBadge;
    }
  };

  const canManageEntry = Boolean(
    projection?.permitted_actions.includes("entry.manage"),
  );
  const canRestrict = Boolean(
    projection?.permitted_actions.includes("moderation.restrict"),
  );
  const canManageOps = Boolean(
    projection?.permitted_actions.includes("operation.manage"),
  );

  const allowBasicStrictProbe =
    targetMode === "STRICT" && projection?.resource.resource_kind === "BASIC_GROUP";
  const latestOp = projection?.operations[0] ?? null;

  return (
    <section
      className="stack-md entry-control-workspace r6-entry"
      data-testid="entry-control-view"
      aria-labelledby="entry-control-heading"
    >
      <header className="card stack-sm">
        <div className="row-between">
          <div className="stack-xs">
            <h1
              id="entry-control-heading"
              data-route-heading="true"
              tabIndex={-1}
              style={{ margin: 0, fontSize: "1.2rem" }}
            >
              {copy.title}
            </h1>
            <p className="text-muted text-sm" style={{ margin: 0 }}>
              {copy.subtitle}
            </p>
          </div>
          <div className="row-wrap">
            <button
              type="button"
              className="btn btn-secondary touch-target"
              data-testid="entry-refresh-btn"
              disabled={phase === "LOADING"}
              onClick={() => void loadSnapshot(selectedResourceId, selectedSubjectId)}
            >
              {copy.refreshBtn}
            </button>
            {onBack && (
              <button
                type="button"
                className="btn btn-ghost touch-target"
                data-testid="entry-back-btn"
                onClick={onBack}
              >
                {copy.backBtn}
              </button>
            )}
          </div>
        </div>

        <div className="entry-filter-grid">
          <div className="field-group">
            <label htmlFor="entry-resource-select" className="field-label">
              {copy.resourceLabel}
            </label>
            <select
              id="entry-resource-select"
              className="select touch-target"
              data-testid="entry-resource-select"
              value={selectedResourceId}
              disabled={phase === "LOADING"}
              onChange={(ev) => setSelectedResourceId(ev.target.value)}
            >
              {RESOURCE_IDS.map((rid) => (
                <option key={rid} value={rid}>
                  {resourceLabelFor(rid)}
                </option>
              ))}
            </select>
          </div>

          <div className="field-group">
            <label htmlFor="entry-subject-select" className="field-label">
              {copy.subjectFilterLabel}
            </label>
            <select
              id="entry-subject-select"
              className="select touch-target"
              data-testid="entry-subject-select"
              value={selectedSubjectId}
              disabled={phase === "LOADING"}
              onChange={(ev) => setSelectedSubjectId(ev.target.value)}
            >
              <option value="">{copy.subjectAll}</option>
              <option value="subj-dev25-applicant">{copy.subjectApplicant1}</option>
              <option value="sub-applicant-2">{copy.subjectApplicant2}</option>
            </select>
          </div>
        </div>

        <div className="entry-tabs" role="tablist" aria-label={copy.title}>
          {(
            [
              ["policy", copy.tabs.policy],
              ["guard", copy.tabs.guard],
              ["flexible", copy.tabs.flexible],
              ["fallback", copy.tabs.fallback],
              ["reminders", copy.tabs.reminders],
              ["operations", copy.tabs.operations],
            ] as const
          ).map(([key, label]) => (
            <button
              key={key}
              type="button"
              role="tab"
              aria-selected={activeTab === key}
              className={`btn touch-target ${activeTab === key ? "btn-primary" : "btn-secondary"}`}
              data-testid={`entry-tab-${key}`}
              onClick={() => setActiveTab(key)}
            >
              {label}
            </button>
          ))}
        </div>
      </header>

      {phase === "LOADING" && <LoadingState testId="entry-loading" />}

      {phase === "OFFLINE_LIMITED" && (
        <div data-testid="entry-offline-banner">
          <OfflineLimitedBanner
            onRetry={() => void loadSnapshot(selectedResourceId, selectedSubjectId)}
          />
        </div>
      )}

      {phase === "FORBIDDEN" && (
        <div
          className="card state-panel--danger stack-xs"
          role="alert"
          data-testid="entry-forbidden-state"
        >
          <strong className="text-sm">{copy.forbiddenTitle}</strong>
          <p className="text-xs text-muted" style={{ margin: 0 }}>
            {copy.forbiddenBody}
          </p>
        </div>
      )}

      {phase === "ERROR" && (
        <div data-testid="entry-error-state">
          <ErrorState
            code={loadError?.code ?? "TEMPORARILY_UNAVAILABLE"}
            correlationId={loadError?.correlation_id ?? null}
            onRetry={() => void loadSnapshot(selectedResourceId, selectedSubjectId)}
          />
        </div>
      )}

      {phase === "READY" && projection && (
        <>
          {/* TAB 1: POLICY & MODE */}
          {activeTab === "policy" && (
            <section
              className="card stack-md"
              data-testid="entry-panel-policy"
              aria-labelledby="entry-policy-heading"
            >
              <h2 id="entry-policy-heading" style={{ margin: 0, fontSize: "1.1rem" }}>
                {copy.policy.heading}
              </h2>

              <div className="row-wrap">
                <StatusBadge
                  tone={projection.policy?.mode === "STRICT" ? "ok" : "info"}
                  label={`${copy.policy.currentModeLabel}: ${projection.policy?.mode ?? "UNKNOWN"}`}
                  testId="entry-policy-mode-badge"
                />
                <StatusBadge
                  tone="neutral"
                  label={`${copy.policy.revisionLabel}: r${projection.policy?.policy_revision ?? 0}`}
                  testId="entry-policy-revision-badge"
                />
                <StatusBadge
                  tone={projection.resource.resource_kind === "BASIC_GROUP" ? "warn" : "info"}
                  label={`${copy.policy.resourceKindLabel}: ${copy.resourceKinds[projection.resource.resource_kind]}`}
                  testId="entry-resource-kind-badge"
                />
              </div>

              <div className="field-group">
                <label htmlFor="entry-mode-select" className="field-label">
                  {copy.policy.targetModeLabel}
                </label>
                <select
                  id="entry-mode-select"
                  className="select touch-target"
                  data-testid="entry-mode-select"
                  value={targetMode}
                  disabled={!canManageEntry || savingPolicy}
                  onChange={(ev) => setTargetMode(ev.target.value as EntryMode)}
                >
                  <option value="STRICT">{copy.policy.modeStrict}</option>
                  <option value="FLEXIBLE">{copy.policy.modeFlexible}</option>
                </select>
              </div>

              {allowBasicStrictProbe && (
                <p className="text-xs text-muted" style={{ margin: 0 }}>
                  {copy.policy.basicGroupStrictHint}
                </p>
              )}

              {canManageEntry && (
                <>
                  <StepUpPanel
                    key={`${selectedResourceId}-${stepUpKey}`}
                    scope={{ kind: "TENANT", tenant_id: tenantId }}
                    intentCommandId="CR-01.resource.update.v1"
                    intentTargetId={selectedResourceId}
                    testIdPrefix="entry-policy-stepup"
                    disabled={savingPolicy}
                    onReady={(payload) => setStepUp(payload)}
                  />
                  {!stepUp && !allowBasicStrictProbe && (
                    <p className="text-xs text-muted" style={{ margin: 0 }}>
                      {copy.policy.stepUpHint}
                    </p>
                  )}
                  <div className="row-wrap">
                    <button
                      type="button"
                      className="btn btn-primary touch-target"
                      data-testid="entry-policy-save-btn"
                      disabled={savingPolicy || (!stepUp && !allowBasicStrictProbe)}
                      onClick={() => void handleSavePolicy()}
                    >
                      {savingPolicy ? copy.policy.savingBtn : copy.policy.saveBtn}
                    </button>
                  </div>
                </>
              )}

              {policySaved && (
                <div
                  className="card-subtle state-panel--ok text-xs"
                  role="status"
                  aria-live="polite"
                  data-testid="entry-policy-saved-banner"
                >
                  {copy.policy.savedBanner}
                </div>
              )}

              {policyError && (
                <div
                  className="card-subtle state-panel--danger text-xs"
                  role="alert"
                  data-testid="entry-policy-error-banner"
                >
                  {policyError}
                </div>
              )}

              <div className="card-subtle stack-xs" data-testid="entry-frozen-policy-card">
                <strong className="text-sm">{copy.policy.frozenHeading}</strong>
                {projection.local_decision ? (
                  <div className="row-wrap">
                    <StatusBadge
                      tone="info"
                      label={`${copy.policy.frozenModeLabel}: ${projection.local_decision.frozen_entry_mode}`}
                      testId="entry-frozen-mode-badge"
                    />
                    <StatusBadge
                      tone="neutral"
                      label={`${copy.policy.frozenRevLabel}: r${projection.local_decision.frozen_policy_revision}`}
                      testId="entry-frozen-rev-badge"
                    />
                    <StatusBadge
                      tone="neutral"
                      label={`${copy.policy.generationLabel}: #${projection.local_decision.entry_generation}`}
                    />
                  </div>
                ) : (
                  <p className="text-xs text-muted" style={{ margin: 0 }}>
                    {copy.policy.frozenEmpty}
                  </p>
                )}
              </div>
            </section>
          )}

          {/* TAB 2: GUARD & QUERY */}
          {activeTab === "guard" && (
            <section
              className="card stack-md"
              data-testid="entry-panel-guard"
              aria-labelledby="entry-guard-heading"
            >
              <div className="row-between">
                <h2 id="entry-guard-heading" style={{ margin: 0, fontSize: "1.1rem" }}>
                  {copy.guard.heading}
                </h2>
                {canManageEntry && (
                  <button
                    type="button"
                    className="btn btn-secondary touch-target"
                    data-testid="guard-verify-btn"
                    disabled={guardBusy}
                    onClick={() => void handleVerifyGuard()}
                  >
                    {guardBusy ? copy.guard.verifyingBtn : copy.guard.verifyBtn}
                  </button>
                )}
              </div>

              <div className="entry-split-grid">
                <div className="card-subtle stack-xs" data-testid="guard-capable-card">
                  <span className="text-xs text-muted">{copy.guard.capableLabel}</span>
                  <StatusBadge
                    tone={triStateTone(projection.resource.guard_capable)}
                    label={copy.triState[projection.resource.guard_capable]}
                    testId="guard-capable-badge"
                  />
                </div>
                <div className="card-subtle stack-xs" data-testid="guard-assigned-card">
                  <span className="text-xs text-muted">{copy.guard.assignedLabel}</span>
                  <StatusBadge
                    tone={triStateTone(projection.resource.guard_assigned)}
                    label={copy.triState[projection.resource.guard_assigned]}
                    testId="guard-assigned-badge"
                  />
                </div>
                <div className="card-subtle stack-xs" data-testid="guard-bot-card">
                  <span className="text-xs text-muted">{copy.guard.botIdLabel}</span>
                  <strong className="text-sm" data-testid="guard-bot-id-value">
                    {projection.resource.guard_bot_id ?? copy.guard.notAssigned}
                  </strong>
                </div>
              </div>

              {projection.resource.degraded && (
                <div
                  className="card-subtle state-panel--danger stack-xs"
                  role="alert"
                  data-testid="guard-degraded-alert"
                >
                  <strong className="text-sm">{copy.guard.degradedTitle}</strong>
                  <p className="text-xs" style={{ margin: 0 }}>
                    {projection.resource.degraded_reason
                      ? copy.errorDetails[projection.resource.degraded_reason] ??
                        projection.resource.degraded_reason
                      : copy.errorDetails.BOT_RIGHTS_LOST}
                  </p>
                </div>
              )}

              {guardNotice && (
                <div
                  className="card-subtle state-panel--ok text-xs"
                  role="status"
                  data-testid="guard-notice-banner"
                >
                  {guardNotice}
                </div>
              )}

              {guardError && (
                <div
                  className="card-subtle state-panel--danger text-xs"
                  role="alert"
                  data-testid="guard-error-banner"
                >
                  {guardError}
                </div>
              )}

              <div className="card-subtle stack-sm" data-testid="guard-query-card">
                <strong className="text-sm">{copy.guard.queryHeading}</strong>
                {projection.guard_query ? (
                  <>
                    <div className="row-wrap">
                      <StatusBadge
                        tone={
                          projection.guard_query.state === "ACTIVE" ||
                          projection.guard_query.state === "QUEUED"
                            ? "info"
                            : projection.guard_query.state === "APPROVED"
                              ? "ok"
                              : projection.guard_query.state === "DECLINED"
                                ? "danger"
                                : "warn"
                        }
                        label={`${copy.guard.queryStateLabel}: ${projection.guard_query.state}`}
                        testId="guard-query-state-badge"
                      />
                      <span className="text-xs text-muted">
                        {copy.guard.queryDeadlineLabel}:{" "}
                        {formatUtcDateTime(projection.guard_query.webapp_deadline_at)}
                      </span>
                      <span className="text-xs text-muted">
                        {copy.guard.queryExpiresLabel}:{" "}
                        {formatUtcDateTime(projection.guard_query.query_expires_at)}
                      </span>
                    </div>

                    {projection.guard_query.state === "EXPIRED" && (
                      <div
                        className="card-subtle state-panel--warn stack-xs"
                        role="status"
                        data-testid="guard-query-expired-banner"
                      >
                        <strong className="text-sm">{copy.guard.expiredBannerTitle}</strong>
                        <p className="text-xs" style={{ margin: 0 }}>
                          {copy.guard.expiredBannerBody}
                        </p>
                        {projection.local_decision?.submission_state && (
                          <p className="text-xs" style={{ margin: 0 }} data-testid="guard-preserved-submission">
                            {copy.guard.submissionPreservedLabel}:{" "}
                            <strong>{projection.local_decision.submission_state}</strong>
                          </p>
                        )}
                      </div>
                    )}

                    <div className="row-wrap">
                      <button
                        type="button"
                        className="btn btn-primary touch-target"
                        data-testid="guard-answer-approve-btn"
                        disabled={guardBusy || projection.guard_query.state !== "ACTIVE"}
                        onClick={() => void handleAnswerQuery("APPROVE")}
                      >
                        {copy.guard.approveBtn}
                      </button>
                      <button
                        type="button"
                        className="btn btn-secondary touch-target"
                        data-testid="guard-answer-decline-btn"
                        disabled={guardBusy || projection.guard_query.state !== "ACTIVE"}
                        onClick={() => void handleAnswerQuery("DECLINE")}
                      >
                        {copy.guard.declineBtn}
                      </button>
                      <button
                        type="button"
                        className="btn btn-secondary touch-target"
                        data-testid="guard-answer-queue-btn"
                        disabled={guardBusy || projection.guard_query.state !== "ACTIVE"}
                        onClick={() => void handleAnswerQuery("QUEUE")}
                      >
                        {copy.guard.queueBtn}
                      </button>
                    </div>
                  </>
                ) : (
                  <p className="text-xs text-muted" style={{ margin: 0 }}>
                    {copy.guard.queryEmpty}
                  </p>
                )}
              </div>
            </section>
          )}

          {/* TAB 3: FLEXIBLE & RESTRICTIONS */}
          {activeTab === "flexible" && (
            <section
              className="card stack-md"
              data-testid="entry-panel-flexible"
              aria-labelledby="entry-flexible-heading"
            >
              <div className="row-between">
                <h2 id="entry-flexible-heading" style={{ margin: 0, fontSize: "1.1rem" }}>
                  {copy.flexible.heading}
                </h2>
                <button
                  type="button"
                  className="btn btn-primary touch-target"
                  data-testid="flexible-complete-btn"
                  disabled={flexBusy}
                  onClick={() => void handleCompleteFlexible()}
                >
                  {copy.flexible.completeBtn}
                </button>
              </div>

              <p className="text-xs text-muted" style={{ margin: 0 }}>
                {copy.flexible.independentSanctionNote}
              </p>

              {canRestrict && (
                <div className="card-subtle stack-sm" data-testid="restriction-apply-form">
                  <strong className="text-sm">{copy.flexible.applyHeading}</strong>
                  <div className="entry-filter-grid">
                    <div className="field-group">
                      <label htmlFor="restriction-cause-select" className="field-label">
                        {copy.flexible.causeLabel}
                      </label>
                      <select
                        id="restriction-cause-select"
                        className="select touch-target"
                        data-testid="restriction-cause-select"
                        value={restrictionCause}
                        disabled={flexBusy}
                        onChange={(ev) =>
                          setRestrictionCause(ev.target.value as RestrictionCause)
                        }
                      >
                        <option value="ONBOARDING">{copy.flexible.onboardingCauseBadge}</option>
                        <option value="MANUAL">{copy.flexible.manualCauseBadge}</option>
                        <option value="SPAM">{copy.flexible.spamCauseBadge}</option>
                        <option value="ABUSE">{copy.flexible.abuseCauseBadge}</option>
                      </select>
                    </div>
                    <div className="field-group">
                      <label htmlFor="restriction-reason-input" className="field-label">
                        {copy.flexible.reasonLabel}
                      </label>
                      <input
                        id="restriction-reason-input"
                        type="text"
                        className="input touch-target"
                        data-testid="restriction-reason-input"
                        value={restrictionReason}
                        placeholder={copy.flexible.reasonPlaceholder}
                        disabled={flexBusy}
                        onChange={(ev) => setRestrictionReason(ev.target.value)}
                      />
                    </div>
                  </div>
                  <div>
                    <button
                      type="button"
                      className="btn btn-secondary touch-target"
                      data-testid="restriction-apply-btn"
                      disabled={flexBusy}
                      onClick={() => void handleApplyRestriction()}
                    >
                      {copy.flexible.applyBtn}
                    </button>
                  </div>
                </div>
              )}

              {flexNotice && (
                <div
                  className="card-subtle state-panel--ok text-xs"
                  role="status"
                  data-testid="flexible-complete-banner"
                >
                  {flexNotice}
                </div>
              )}

              {flexError && (
                <div
                  className="card-subtle state-panel--danger text-xs"
                  role="alert"
                  data-testid="restriction-error-banner"
                >
                  {flexError}
                </div>
              )}

              <div className="stack-sm" data-testid="restrictions-list">
                <strong className="text-sm">{copy.flexible.listHeading}</strong>
                {projection.restrictions.length === 0 ? (
                  <p className="text-xs text-muted" style={{ margin: 0 }}>
                    {copy.flexible.emptyList}
                  </p>
                ) : (
                  projection.restrictions.map((r) => (
                    <article
                      key={r.id}
                      className="card-subtle stack-xs"
                      data-testid="restriction-item"
                      data-restriction-cause={r.cause}
                      data-restriction-state={r.state}
                    >
                      <div className="row-between">
                        <div className="row-wrap">
                          <StatusBadge
                            tone={causeTone(r.cause)}
                            label={`${causeLabelFor(r.cause)} (${r.cause})`}
                          />
                          <StatusBadge
                            tone={r.state === "IN_FORCE" ? "warn" : "ok"}
                            label={`${copy.restrictionStates[r.state]} (${r.state})`}
                          />
                        </div>
                        {canRestrict && r.state === "IN_FORCE" && (
                          <button
                            type="button"
                            className="btn btn-secondary touch-target"
                            data-testid="restriction-lift-btn"
                            disabled={flexBusy}
                            onClick={() => void handleLiftRestriction(r.id, r.version)}
                          >
                            {copy.flexible.liftBtn}
                          </button>
                        )}
                      </div>
                      <p className="text-xs text-muted" style={{ margin: 0 }}>
                        {r.reason}
                      </p>
                    </article>
                  ))
                )}
              </div>
            </section>
          )}

          {/* TAB 4: FALLBACK & CHANNEL/DISCUSSION */}
          {activeTab === "fallback" && (
            <div data-testid="entry-panel-fallback">
              <EntryFallbackBanner
                resource={projection.resource}
                episode={projection.local_decision}
                observation={projection.telegram_observation}
                requesting={fallbackBusy}
                lastNotice={fallbackNotice}
                onRequestRecovery={() => void handleRequestRecovery()}
              />
            </div>
          )}

          {/* TAB 5: REMINDERS & 24H GATE */}
          {activeTab === "reminders" && (
            <section
              className="card stack-md"
              data-testid="entry-panel-reminders"
              aria-labelledby="entry-reminders-heading"
            >
              <div className="row-between">
                <h2 id="entry-reminders-heading" style={{ margin: 0, fontSize: "1.1rem" }}>
                  {copy.reminders.heading}
                </h2>
                <div className="row-wrap">
                  <button
                    type="button"
                    className="btn btn-secondary touch-target"
                    data-testid="reminder-schedule-btn"
                    disabled={reminderBusy}
                    onClick={() => void handleScheduleReminder()}
                  >
                    {copy.reminders.scheduleBtn}
                  </button>
                  <button
                    type="button"
                    className="btn btn-primary touch-target"
                    data-testid="reminder-evaluate-btn"
                    disabled={reminderBusy}
                    onClick={() => void handleEvaluateReminders()}
                  >
                    {copy.reminders.evaluateBtn}
                  </button>
                </div>
              </div>

              <div className="card-subtle stack-xs" data-testid="reminder-suppression-card">
                <strong className="text-sm">{copy.reminders.gateHeading}</strong>
                <div className="row-wrap">
                  <StatusBadge
                    tone={projection.reminders.suppression_gate.suppressed_now ? "warn" : "ok"}
                    label={
                      projection.reminders.suppression_gate.suppressed_now
                        ? copy.reminders.gateSuppressed
                        : copy.reminders.gateOpen
                    }
                    testId="reminder-suppressed-badge"
                  />
                  <StatusBadge
                    tone={
                      projection.reminders.suppression_gate.preserved_on_unknown
                        ? "warn"
                        : "neutral"
                    }
                    label={
                      projection.reminders.suppression_gate.preserved_on_unknown
                        ? copy.reminders.unknownGatePreserved
                        : copy.reminders.unknownGateNormal
                    }
                    testId="reminder-unknown-gate-badge"
                  />
                </div>
                {projection.reminders.suppression_gate.next_eligible_at && (
                  <p className="text-xs text-muted" style={{ margin: 0 }}>
                    {copy.reminders.nextEligibleLabel}:{" "}
                    {formatUtcDateTime(projection.reminders.suppression_gate.next_eligible_at)}
                  </p>
                )}
                <p className="text-xs text-muted" style={{ margin: 0 }}>
                  {copy.reminders.rolling24hNote}
                </p>
              </div>

              {reminderNotice && (
                <div
                  className="card-subtle state-panel--ok text-xs"
                  role="status"
                  data-testid="reminder-notice-banner"
                >
                  {reminderNotice}
                </div>
              )}

              {reminderError && (
                <div
                  className="card-subtle state-panel--danger text-xs"
                  role="alert"
                  data-testid="reminder-error-banner"
                >
                  {reminderError}
                </div>
              )}

              <div className="stack-sm" data-testid="reminders-list">
                <strong className="text-sm">{copy.reminders.listHeading}</strong>
                {projection.reminders.items.length === 0 ? (
                  <p className="text-xs text-muted" style={{ margin: 0 }}>
                    {copy.reminders.emptyList}
                  </p>
                ) : (
                  projection.reminders.items.map((rem) => (
                    <article
                      key={rem.id}
                      className="card-subtle stack-xs"
                      data-testid="reminder-item"
                      data-reminder-state={rem.state}
                    >
                      <div className="row-between">
                        <div className="row-wrap">
                          <StatusBadge
                            tone={
                              rem.state === "ADMITTED"
                                ? "ok"
                                : rem.state === "SCHEDULED"
                                  ? "info"
                                  : "neutral"
                            }
                            label={`${copy.reminderStates[rem.state]} (${rem.state})`}
                          />
                          <StatusBadge
                            tone={rem.delivery_channel === "FALLBACK_INSTRUCTION" ? "warn" : "info"}
                            label={
                              rem.delivery_channel === "FALLBACK_INSTRUCTION"
                                ? copy.reminders.channelFallback
                                : copy.reminders.channelDm
                            }
                            testId="reminder-channel-badge"
                          />
                        </div>
                        {rem.state === "SCHEDULED" && (
                          <button
                            type="button"
                            className="btn btn-secondary touch-target"
                            data-testid="reminder-cancel-btn"
                            disabled={reminderBusy}
                            onClick={() => void handleCancelReminder(rem.id)}
                          >
                            {copy.reminders.cancelBtn}
                          </button>
                        )}
                      </div>
                      <p className="text-xs text-muted" style={{ margin: 0 }}>
                        {copy.reminders.dueAtLabel}: {formatUtcDateTime(rem.next_due_at)} |{" "}
                        {copy.reminders.deadlineLabel}: {formatUtcDateTime(rem.deadline)}
                      </p>
                    </article>
                  ))
                )}
              </div>
            </section>
          )}

          {/* TAB 6: OPERATIONS & RECONCILIATION */}
          {activeTab === "operations" && (
            <section
              className="card stack-md"
              data-testid="entry-panel-operations"
              aria-labelledby="entry-ops-heading"
            >
              <h2 id="entry-ops-heading" style={{ margin: 0, fontSize: "1.1rem" }}>
                {copy.operations.heading}
              </h2>

              <div className="entry-three-axis-grid" data-testid="ops-three-axis-grid">
                <article
                  className="card-subtle stack-xs"
                  data-testid="ops-axis-local-decision"
                >
                  <strong className="text-sm">{copy.operations.axisDecisionTitle}</strong>
                  <span className="text-xs text-muted">
                    {copy.operations.localDecisionLabel}:{" "}
                    <strong>{projection.local_decision?.local_decision ?? "NONE"}</strong>
                  </span>
                  <span className="text-xs text-muted">
                    {copy.operations.routeClassLabel}:{" "}
                    {projection.local_decision?.route_classification ?? "—"}
                  </span>
                  <span className="text-xs text-muted">
                    {copy.operations.recoveryLabel}:{" "}
                    {projection.local_decision?.recovery_action ?? "NONE"}
                  </span>
                </article>

                <article
                  className="card-subtle stack-xs"
                  data-testid="ops-axis-operation-state"
                >
                  <strong className="text-sm">{copy.operations.axisOperationTitle}</strong>
                  {latestOp ? (
                    <>
                      <StatusBadge
                        tone={opStateTone(latestOp.state)}
                        label={`${copy.opStates[latestOp.state]} (${latestOp.state})`}
                      />
                      <span className="text-xs text-muted">
                        {copy.operations.opCommandLabel}: {latestOp.command_id}
                      </span>
                      <span className="text-xs text-muted">
                        {copy.operations.opReasonLabel}: {latestOp.reason_code}
                      </span>
                    </>
                  ) : (
                    <span className="text-xs text-muted">{copy.operations.emptyList}</span>
                  )}
                </article>

                <article
                  className="card-subtle stack-xs"
                  data-testid="ops-axis-telegram-observation"
                >
                  <strong className="text-sm">{copy.operations.axisObservationTitle}</strong>
                  <StatusBadge
                    tone={
                      projection.telegram_observation.member_presence === "PRESENT"
                        ? "ok"
                        : projection.telegram_observation.member_presence === "ABSENT"
                          ? "warn"
                          : "neutral"
                    }
                    label={copy.presence[projection.telegram_observation.member_presence]}
                  />
                  <span className="text-xs text-muted">
                    {copy.operations.obsChannelLabel}:{" "}
                    {projection.telegram_observation.channel_read_observed
                      ? copy.fallback.channelReadYes
                      : copy.fallback.channelReadNo}
                  </span>
                  <span className="text-xs text-muted">
                    {copy.operations.obsDiscussionLabel}:{" "}
                    {copy.presence[projection.telegram_observation.discussion_member_observed]}
                  </span>
                </article>
              </div>

              {opNotice && (
                <div
                  className="card-subtle state-panel--ok text-xs"
                  role="status"
                  data-testid="operation-action-banner"
                >
                  {opNotice}
                </div>
              )}

              {opError && (
                <div
                  className="card-subtle state-panel--danger text-xs"
                  role="alert"
                  data-testid="operation-error-banner"
                >
                  {opError}
                </div>
              )}

              <div className="stack-sm" data-testid="operations-list">
                <strong className="text-sm">{copy.operations.listHeading}</strong>
                {projection.operations.length === 0 ? (
                  <p className="text-xs text-muted" style={{ margin: 0 }}>
                    {copy.operations.emptyList}
                  </p>
                ) : (
                  projection.operations.slice(0, 12).map((op) => (
                    <article
                      key={op.operation_id}
                      className="card-subtle stack-xs"
                      data-testid="operation-item"
                      data-op-state={op.state}
                    >
                      <div className="row-between">
                        <div className="row-wrap">
                          <StatusBadge
                            tone={opStateTone(op.state)}
                            label={copy.opStates[op.state]}
                          />
                          <details><summary>{locale === "ru" ? "Коды операции" : "Operation codes"}</summary><code>{op.command_id} · {op.state}</code></details>
                          <span className="text-xs text-muted">
                            {op.dispatched
                              ? copy.operations.opDispatchedYes
                              : copy.operations.opDispatchedNo}
                          </span>
                        </div>
                        {canManageOps && (
                          <div className="row-wrap">
                            {(op.state === "UNKNOWN" || op.state === "RUNNING") && (
                              <button
                                type="button"
                                className="btn btn-primary touch-target"
                                data-testid="operation-reconcile-btn"
                                disabled={opBusyId === op.operation_id}
                                onClick={() => void handleReconcileOp(op.operation_id, op.version)}
                              >
                                {copy.operations.reconcileBtn}
                              </button>
                            )}
                            {(op.state === "QUEUED" ||
                              op.state === "RUNNING" ||
                              op.state === "UNKNOWN") && (
                              <button
                                type="button"
                                className="btn btn-secondary touch-target"
                                data-testid="operation-cancel-btn"
                                disabled={opBusyId === op.operation_id}
                                onClick={() => void handleCancelOp(op.operation_id, op.version)}
                              >
                                {copy.operations.cancelBtn}
                              </button>
                            )}
                          </div>
                        )}
                      </div>
                      <p className="text-xs text-muted" style={{ margin: 0 }}>
                        {op.summary} ({op.reason_code})
                      </p>
                    </article>
                  ))
                )}
              </div>
            </section>
          )}
        </>
      )}
    </section>
  );
}

type Managed = NonNullable<EntryControlViewProps["managed"]>;

function usableId(id: unknown): id is string {
  return (
    typeof id === "string" &&
    !!id &&
    id.trim() === id &&
    !/^(?:subj-dev\d+|(?:proj|comm|res)-alpha)(?:-|$)/.test(id)
  );
}
const versioned = (version: number) =>
  Number.isSafeInteger(version) && version > 0;

export function EntryControlView(props: EntryControlViewProps) {
  const session = useSession();
  const { locale } = useI18n();
  if (!session.operatorUI) return <LegacyEntryControl {...props} />;
  const m = props.managed;
  if (
    !m ||
    !session.authenticated ||
    !usableId(session.subjectId) ||
    !usableId(m.tenantId) ||
    !usableId(m.communityId) ||
    !usableId(m.resource?.resource_id) ||
    m.resource.community_id !== m.communityId ||
    !m.resource.name?.trim() ||
    !versioned(m.resource.version)
  ) {
    return (
      <p role="status">
        {locale === "ru"
          ? "Сначала выберите подключённую группу."
          : "Select a connected group first."}
      </p>
    );
  }
  return (
    <ManagedEntry
      key={JSON.stringify([
        session.sessionKey,
        session.subjectId,
        m.tenantId,
        m.communityId,
        m.resource.resource_id,
        m.resource.version,
      ])}
      {...m}
      actor={session.subjectId}
    />
  );
}

function matchesManaged(
  p: EntryProjectionResult,
  tenant: string,
  community: string,
  id: string,
) {
  const matches = (
    row: EntryProjectionResult["metadata"] | EntryProjectionResult["resource"],
  ) =>
    row?.tenant_id === tenant &&
    row.resource_id === id &&
    row.community_id === community;
  return (
    p?.view === "ADMIN" &&
    matches(p.metadata) &&
    matches(p.resource) &&
    Array.isArray(p.permitted_actions) &&
    [p.recent_episodes, p.restrictions, p.reminders?.items, p.operations].every(
      (rows) => rows == null || (Array.isArray(rows) && rows.every((r) => r && typeof r === "object")),
    ) &&
    (p.policy === null ||
      (p.policy?.community_id === community &&
        versioned(p.policy.version) &&
        versioned(p.policy.policy_revision) &&
        (p.policy.mode === "STRICT" || p.policy.mode === "FLEXIBLE")))
  );
}

// Read the full resource once, then filter locally. No subject selector is sent
// with an ADMIN projection, and no action accepts a free-form subject.
function ManagedEntry({
  tenantId,
  communityId,
  resource,
  actor,
}: Managed & { actor: string }) {
  const { locale, formatUtcDateTime } = useI18n();
  const t = (ru: string, en: string) => (locale === "ru" ? ru : en);
  const copy = ENTRY_COPY[locale];
  const resourceId = resource.resource_id;
  const scope = { tenantId, resourceId };
  const [data, setData] = useState<EntryProjectionResult | null>(null);
  const [savedVersion, setSavedVersion] = useState(resource.version);
  const [subject, setSubject] = useState("");
  const [busy, setBusy] = useState(true);
  const [notice, setNotice] = useState<
    "missing" | "denied" | "failed" | "uncertain" | "done" | "rejected" | null
  >(null);
  const request = useRef(0);
  const writing = useRef(false);
  const refresh = useCallback(
    async (done = false) => {
      const seq = ++request.current;
      setBusy(true);
      setNotice(null);
      setData(null);
      setSubject("");
      try {
        const { result } = await readEntryProjection({
          tenantId,
          resourceId,
          view: "ADMIN",
        });
        if (seq !== request.current) return;
        if (!matchesManaged(result, tenantId, communityId, resourceId))
          throw new Error();
        setData(result);
        if (done) setNotice("done");
      } catch (error) {
        if (seq !== request.current) return;
        setNotice(
          isApiError(error) && error.httpStatus === 403
            ? "denied"
            : isApiError(error) && error.httpStatus === 404
              ? "missing"
              : "failed",
        );
      } finally {
        if (seq === request.current) setBusy(false);
      }
    },
    [tenantId, communityId, resourceId],
  );
  useEffect(() => {
    void refresh();
    return () => {
      request.current++;
    };
  }, [refresh]);

  async function run(send: () => Promise<unknown>) {
    if (busy || writing.current || !data) return;
    const seq = request.current;
    writing.current = true;
    setBusy(true);
    setNotice(null);
    try {
      await send();
    } catch (error) {
      if (seq === request.current) {
        setData(null);
        setSubject("");
        setNotice(
          !isApiError(error) || error.unknown || error.offline
            ? "uncertain"
            : "rejected",
        );
        setBusy(false);
      }
      return;
    } finally {
      writing.current = false;
    }
    if (seq === request.current) await refresh(true);
  }
  const notices = {
    missing: t(
      "Для этой группы пока нет данных о входе.",
      "Entry details aren’t available for this group yet.",
    ),
    denied: t(
      "Нет доступа к настройкам входа.",
      "You don’t have access to entry settings.",
    ),
    failed: t(
      "Не удалось проверить настройки группы.",
      "Couldn’t verify this group’s settings.",
    ),
    uncertain: t(
      "Результат неизвестен. Обновите данные перед повтором.",
      "The result is unknown. Refresh before trying again.",
    ),
    rejected: t(
      "Действие не выполнено. Обновите данные.",
      "The action failed. Refresh to check the current settings.",
    ),
    done: t("Данные обновлены.", "Details updated."),
  };
  const header = (
    <section className="at-box">
      <strong>{resource.name}</strong>
      {notice && <p role="status">{notices[notice]}</p>}
      <button disabled={busy} onClick={() => void refresh()}>
        {busy ? t("Подождите…", "Please wait…") : t("Обновить", "Refresh")}
      </button>
    </section>
  );
  if (!data) return header;
  const p = data;
  const { policy, resource: meta } = p;
  const allowed = (key: string) => p.permitted_actions.includes(key);
  const manage = allowed("entry.manage"),
    restrict = allowed("moderation.restrict"),
    ops = allowed("operation.manage");
  const reminders = manage || ops;
  const scoped = (row: { resource_id: string; subject_id: string }) =>
    row.resource_id === resourceId && usableId(row.subject_id);
  const episodes = [p.local_decision, ...(p.recent_episodes ?? [])].filter(
    (row): row is NonNullable<typeof row> =>
      !!row &&
      scoped(row) &&
      (row.frozen_entry_mode === "STRICT" ||
        row.frozen_entry_mode === "FLEXIBLE") &&
      row.community_id === communityId &&
      usableId(row.episode_id),
  );
  const restrictions = (p.restrictions ?? []).filter(
    (r) => scoped(r) && r.tenant_id === tenantId && usableId(r.id),
  );
  const items = (p.reminders?.items ?? []).filter(
    (r) => scoped(r) && r.community_id === communityId && usableId(r.id),
  );
  const query =
    p.guard_query && scoped(p.guard_query) && usableId(p.guard_query.query_id)
      ? p.guard_query
      : null;
  const subjects = [
    ...new Set(
      [...episodes, ...restrictions, ...items, ...(query ? [query] : [])].map(
        (r) => r.subject_id,
      ),
    ),
  ];
  const target = subjects.includes(subject) ? subject : "";
  const episode = episodes.find((e) => e.subject_id === target);
  const self = target === actor && allowed("entry.read");
  const q =
    episode &&
    versioned(episode.entry_generation) &&
    query?.subject_id === target &&
    query.episode_id === episode?.episode_id &&
    query.entry_generation === episode?.entry_generation
      ? query
      : null;
  const now = Date.parse(p.metadata.as_of);
  const ttl = episode?.submission_ttl_expires_at;
  const pending = episode &&
    ["PENDING", "FALLBACK_REQUIRED"].includes(episode.local_decision) &&
    (!episode.submission_state || episode.submission_state === "IN_PROGRESS");
  const expired = episode?.submission_state === "EXPIRED" ||
    (pending && !!ttl && Date.parse(ttl) <= now);
  const windowClosed = episode?.reminder_window_end && episode.reminder_due_at &&
    Math.max(now, Date.parse(episode.reminder_due_at)) >= Date.parse(episode.reminder_window_end);
  const scheduled = items.filter((r) => r.subject_id === target && r.state === "SCHEDULED");
  const alreadyScheduled = scheduled.some((r) => r.episode_id === episode?.episode_id &&
    r.entry_generation === episode?.entry_generation);
  const gate = p.reminders?.suppression_gate;
  const mode = (m: EntryMode) =>
    m === "STRICT" ? copy.policy.modeStrict : copy.policy.modeFlexible;
  const decision: Record<string, string> = {
    PENDING: t("На рассмотрении", "Pending"),
    APPROVED: t("Одобрено", "Approved"),
    DECLINED: t("Отклонено", "Declined"),
    FALLBACK_REQUIRED: t("Требуется восстановление", "Recovery required"),
    ENTRY_UNAVAILABLE: t("Вход недоступен", "Entry unavailable"),
  };
  const recovery = {
    COMPLETE: t("Завершите анкету", "Complete the application"),
    REENTER: t("Войдите по актуальной ссылке", "Rejoin using the current link"),
    SUPPORT: t("Обратитесь в поддержку", "Contact support"),
    UNAVAILABLE: copy.fallback.unavailableWarningTitle,
  };
  const causes: Record<RestrictionCause, string> = {
    ONBOARDING: copy.flexible.onboardingCauseBadge,
    MANUAL: copy.flexible.manualCauseBadge,
    SPAM: copy.flexible.spamCauseBadge,
    ABUSE: copy.flexible.abuseCauseBadge,
  };
  const presence = {
    PRESENT: t("В группе", "In the group"),
    ABSENT: t("Вне группы", "Not in the group"),
    UNKNOWN: t("Нет данных", "Unknown"),
  };
  const action = (title: string, send: () => Promise<unknown>) => (
    <button type="button" disabled={busy} onClick={() => void run(send)}>
      {title}
    </button>
  );
  return (
    <>
      {header}
      <section className="at-box" data-testid="entry-panel-policy">
        <h2>{copy.policy.currentModeLabel}</h2>
        <p>
          {policy
            ? mode(policy.mode)
            : t("Режим входа пока не настроен.", "No entry policy is set yet.")}
        </p>
        {policy && (
          <p>
            {t("Версия правил", "Rules version")} · {policy.rules_version}
          </p>
        )}
        {meta.degraded && (
          <p role="alert">{copy.fallback.unavailableWarningTitle}</p>
        )}
        {p.entry_settings ? (
          <EntryModeSettings data={p} disabled={busy} refresh={() => void refresh()} />
        ) : manage &&
        policy &&
        !actor.startsWith("subj-tg-") &&
        Array.isArray(policy.initial_space_ids) &&
        policy.initial_space_ids.every(usableId) ? (
          <PolicyChange
            tenantId={tenantId}
            resource={resource}
            policy={policy}
            busy={busy}
            save={(entryMode, proofId) =>
              void run(async () => {
                const { result } = await updateEntryPolicy({
                  ...scope,
                  name: resource.name,
                  entryMode,
                  initialSpaceIds: policy.initial_space_ids,
                  expectedVersion: savedVersion,
                  expectedPolicyRevision: policy.policy_revision,
                  proofId,
                });
                if (result.id !== resourceId || !versioned(result.version))
                  throw new Error();
                setSavedVersion(result.version);
              })
            }
          />
        ) : (
          manage &&
          policy && (
            <p>
              {t(
                "Для смены режима требуется дополнительное подтверждение.",
                "Changing the entry mode requires additional verification.",
              )}
            </p>
          )
        )}
        <p>
          {t("Защитный бот", "Guard bot")} ·{" "}
          {meta.guard_assigned === "TRUE"
            ? t("Назначен", "Assigned")
            : meta.guard_assigned === "FALSE"
              ? copy.guard.notAssigned
              : t("Нет данных", "Unknown")}
        </p>
        {manage &&
          usableId(meta.guard_bot_id) &&
          action(copy.guard.verifyBtn, () =>
            verifyGuardConfig({ ...scope, botId: meta.guard_bot_id }),
          )}
      </section>
      {subjects.length > 0 && (
        <section className="at-box">
          <label>
            {t("Участник", "Member")}
            <select
              style={{ display: "block", width: "100%", minHeight: 44 }}
              disabled={busy}
              value={target}
              onChange={(e) => setSubject(e.target.value)}
            >
              <option value="">
                {t("Выберите участника", "Select a member")}
              </option>
              {subjects.map((id) => (
                <option key={id} value={id}>
                  {id === actor
                    ? t("Вы", "You")
                    : id.replace(/^subj-tg-(\d+)$/, "Telegram $1")}
                </option>
              ))}
            </select>
          </label>
        </section>
      )}
      {target && (
        <fieldset
          key={target}
          className="at-box"
          disabled={busy}
          style={{ minWidth: 0, margin: 0, border: 0 }}
        >
          {episode && (
            <>
              <h2>{copy.operations.axisDecisionTitle}</h2>
              <p>
                {decision[episode.local_decision] ?? t("Нет данных", "Unknown")}
              </p>
              <p>{mode(episode.frozen_entry_mode)}</p>
              {p.local_decision === episode && p.telegram_observation && (
                <p>
                  {copy.operations.axisObservationTitle} ·{" "}
                  {presence[p.telegram_observation.member_presence]}
                </p>
              )}
              {episode.recovery_action && (
                <p>{recovery[episode.recovery_action]}</p>
              )}
              {episode.recovery_action &&
                (manage || restrict || self) &&
                action(copy.fallback.requestBtn, () =>
                  requestFallbackRecovery({
                    ...scope,
                    subjectId: target,
                    episodeId: episode.episode_id,
                  }),
                )}
              {(episode.frozen_entry_mode === "FLEXIBLE" ||
                episode.recovery_action === "COMPLETE") &&
                (manage || restrict || self) &&
                action(copy.flexible.completeBtn, () =>
                  completeFlexibleOnboarding({
                    ...scope,
                    communityId,
                    subjectId: target,
                  }),
                )}
            </>
          )}
          {q &&
            q.state === "ACTIVE" &&
            Date.parse(q.query_expires_at) > Date.now() &&
            (manage || self) && (
              <>
                <h2>{copy.guard.queryHeading}</h2>
                {(["APPROVE", "DECLINE", "QUEUE"] as const).map((answer) => (
                  <button
                    type="button"
                    key={answer}
                    onClick={() => {
                      if (Date.parse(q.query_expires_at) <= Date.now()) {
                        void refresh();
                        return;
                      }
                      void run(() =>
                        answerGuardQuery({
                          ...scope,
                          queryId: q.query_id,
                          action: answer,
                        }),
                      );
                    }}
                  >
                    {
                      {
                        APPROVE: copy.guard.approveBtn,
                        DECLINE: copy.guard.declineBtn,
                        QUEUE: copy.guard.queueBtn,
                      }[answer]
                    }
                  </button>
                ))}
              </>
            )}
          {restrictions
            .filter((r) => r.subject_id === target)
            .map((r) => (
              <div key={r.id}>
                <p>
                  {causes[r.cause]} · {copy.restrictionStates[r.state]}
                </p>
                <p>{r.reason}</p>
                {restrict &&
                  r.state === "IN_FORCE" &&
                  versioned(r.version) &&
                  action(copy.flexible.liftBtn, () =>
                    liftRestriction({
                      ...scope,
                      restrictionId: r.id,
                      expectedVersion: r.version,
                      reason: "Operator lifted restriction",
                    }),
                  )}
              </div>
            ))}
          {restrict &&
            policy &&
            meta.bot_is_admin &&
            meta.can_restrict_members &&
            meta.resource_kind !== "BASIC_GROUP" && (
              <details>
                <summary>{copy.flexible.applyHeading}</summary>
                <form
                  style={{ display: "grid", gap: 12, minWidth: 0 }}
                  onSubmit={(e) => {
                    e.preventDefault();
                    const fields = new FormData(e.currentTarget);
                    const until = new Date(String(fields.get("until")));
                    const reason = String(fields.get("reason") ?? "").trim();
                    const cause = String(
                      fields.get("cause"),
                    ) as RestrictionCause;
                    if (
                      !reason ||
                      !Object.hasOwn(causes, cause) ||
                      !(until.getTime() > Date.now())
                    )
                      return;
                    void run(() =>
                      applyRestriction({
                        ...scope,
                        subjectSelector: target,
                        cause,
                        reason,
                        until: until.toISOString(),
                        expectedVersion: policy.version,
                      }),
                    );
                  }}
                >
                  <label>
                    {copy.flexible.causeLabel}
                    <select name="cause" required>
                      {Object.entries(causes).map(([key, value]) => (
                        <option key={key} value={key}>
                          {value}
                        </option>
                      ))}
                    </select>
                  </label>
                  <label>
                    {copy.flexible.reasonLabel}
                    <input required name="reason" pattern=".*\S.*" />
                  </label>
                  <label>
                    {t("Ограничить до", "Restrict until")}
                    <input
                      required
                      name="until"
                      type="datetime-local"
                      min={new Date(
                        Date.now() -
                          new Date().getTimezoneOffset() * 60000 +
                          60000,
                      )
                        .toISOString()
                        .slice(0, 16)}
                    />
                  </label>
                  <button>{copy.flexible.applyBtn}</button>
                </form>
              </details>
            )}
          <h2>{copy.tabs.reminders}</h2>
          {episode && <p>{t("Режим этой попытки", "Mode for this attempt")} · {mode(episode.frozen_entry_mode)}</p>}
          {ttl && <p>{t("Срок оформления", "Completion deadline")} · {formatUtcDateTime(ttl)}</p>}
          {expired ? (
            <p role="status">{t(
              "Срок оформления истёк. Для продолжения нужен повторный вход. Проверка закроет старые напоминания без изменения доступа.",
              "The completion deadline passed. Start a new attempt to continue. Checking closes old reminders without changing access.",
            )}</p>
          ) : pending && windowClosed ? (
            <p>{t("Время для напоминания закончилось.", "The reminder window has closed.")}</p>
          ) : pending && !alreadyScheduled && episode?.reminder_due_at ? (
            <p>{t("Напоминание возможно с", "Earliest reminder")} · {formatUtcDateTime(episode.reminder_due_at)}</p>
          ) : null}
          {gate?.subject_id === target && gate.suppressed_now && (
            <p>
              {t("Повторное напоминание пока недоступно.", "Another reminder isn’t available yet.")}
              {gate.next_eligible_at && <> {t("Повтор возможен с", "Eligible from")} {formatUtcDateTime(gate.next_eligible_at)}</>}
              {gate.preserved_on_unknown && t(" Доставка не подтверждена.", " Delivery is unconfirmed.")}
            </p>
          )}
          {items
            .filter((r) => r.subject_id === target)
            .map((r) => (
              <div key={r.id}>
                <p>
                  {r.state === "ADMITTED"
                    ? t("Принято в локальную очередь. Доставка не подтверждена.", "Queued locally. Delivery is unconfirmed.")
                    : copy.reminderStates[r.state]} · {formatUtcDateTime(r.next_due_at)}
                  {" · "}{t("Крайний срок напоминания", "Reminder deadline")} {formatUtcDateTime(r.deadline)}
                </p>
                {r.state === "SCHEDULED" &&
                  (reminders ||
                    (target === actor && allowed("operation.self"))) &&
                  action(copy.reminders.cancelBtn, () =>
                    cancelReminder({
                      ...scope,
                      reminderId: r.id,
                      expectedVersion: r.version,
                      reason: "OPERATOR_CANCELLED",
                    }),
                  )}
              </div>
            ))}
          {reminders &&
            policy &&
            pending && !expired && !windowClosed && !alreadyScheduled &&
            !(gate?.subject_id === target && gate.suppressed_now) &&
            episode &&
            action(copy.reminders.scheduleBtn, () =>
              scheduleReminder({
                ...scope,
                communityId,
                subjectId: target,
                episodeId: episode.episode_id,
                expectedVersion: policy.version,
              }),
            )}
          {reminders &&
            scheduled.length > 0 &&
            action(expired ? t("Закрыть просроченные напоминания", "Close expired reminders") : copy.reminders.evaluateBtn, () =>
              evaluateReminders({ ...scope, subjectId: target }),
            )}
        </fieldset>
      )}
      {!!p.operations?.length && (
        <section className="at-box">
          <h2>{copy.operations.listHeading}</h2>
          <div className="r6-list">
          {p.operations.map((op) => (
            <div className="r6-operation" key={op.operation_id}>
              <p>
                {copy.opStates[op.state]} · {formatUtcDateTime(op.observed_at)}
              </p>
              <p className="r6-meta">
                {copy.operations.axisObservationTitle} ·{" "}
                {presence[op.telegram_observation]}
              </p>
              {ops && usableId(op.operation_id) && versioned(op.version) && (
                <div className="r6-actions">
                  {(op.state === "UNKNOWN" || op.state === "RUNNING") &&
                    action(copy.operations.reconcileBtn, () =>
                      reconcileOperation({
                        ...scope,
                        operationId: op.operation_id,
                        expectedVersion: op.version,
                      }),
                    )}
                  {(op.state === "QUEUED" ||
                    op.state === "RUNNING" ||
                    op.state === "UNKNOWN") &&
                    action(copy.operations.cancelBtn, () =>
                      cancelOperation({
                        ...scope,
                        operationId: op.operation_id,
                        expectedVersion: op.version,
                      }),
                    )}
                </div>
              )}
            </div>
          ))}
          </div>
        </section>
      )}
    </>
  );
}

// A mode change always requires a fresh resource-bound proof. Keep an empty
// initial space list empty and preserve both independent version checks.
function PolicyChange({
  tenantId,
  resource,
  policy,
  busy,
  save,
}: Pick<Managed, "resource" | "tenantId"> & {
  policy: NonNullable<EntryProjectionResult["policy"]>;
  busy: boolean;
  save: (mode: EntryMode, proof: string) => void;
}) {
  const { locale } = useI18n();
  const copy = ENTRY_COPY[locale].policy;
  const [proof, setProof] = useState<StepUpReadyPayload | null>(null);
  const mode = policy.mode === "STRICT" ? "FLEXIBLE" : "STRICT";
  return (
    <details>
      <summary>{copy.targetModeLabel}</summary>
      <p>{mode === "STRICT" ? copy.modeStrict : copy.modeFlexible}</p>
      <StepUpPanel
        scope={{ kind: "TENANT", tenant_id: tenantId }}
        intentCommandId="CR-01.resource.update.v1"
        intentTargetId={resource.resource_id}
        disabled={busy}
        onReady={setProof}
      />
      {proof?.proofId && (
        <button disabled={busy} onClick={() => save(mode, proof.proofId)}>
          {copy.saveBtn}
        </button>
      )}
    </details>
  );
}

export default EntryControlView;
