/**
 * DEV-36 S3 Freemium Plans, Entitlements & Quotas Workspace (`/app/plans`).
 *
 * Server-backed workspace wired to:
 * - `CR-19.portal.projection.v1`
 * - `CR-03.entitlements.read.v1`
 * - `CR-19.plan.quota.check.v1`
 * - `CR-19.plan.change.v1`
 * - `CR-14.assurance.browser.{start,complete}.v1` -> `establish.v1` (Step-Up for plan change)
 *
 * Explicitly communicates non-admin entitlements and zero billing/payment
 * integration (`FC-PLAN-PAYMENTS` remains `PROPOSED`), resets transient banners
 * on locale switch (`ru <-> en`), and stays overflow-safe at 320px.
 */
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { isApiError } from "../api/client";
import {
  changeTenantPlan,
  checkPlanQuota,
  fetchPortalProjection,
  mintPortalStepUpProof,
  type PlanTier,
  type PortalProjectionResult,
  type QuotaCheckResult,
  type QuotaKind,
} from "../api/portal";
import type { ApiError } from "../api/types";
import { useLiveAnnouncer } from "../components/LiveAnnouncer";
import { PlansEntitlementsPanel } from "../components/PlansEntitlementsPanel";
import {
  ErrorState,
  LoadingState,
  OfflineLimitedBanner,
} from "../components/StateViews";
import { useI18n } from "../i18n";
import { PORTAL_COPY, mapPortalErrorCode } from "../i18n/portalCopy";
import type { PortalScreenProps } from "./SupportView";

export type { PortalScreenProps } from "./SupportView";

type LoadPhase = "LOADING" | "READY" | "FORBIDDEN" | "OFFLINE_LIMITED" | "ERROR";

function isVersionConflictCode(code: string): boolean {
  return (
    code === "VERSION_CONFLICT" ||
    code === "PLAN_VERSION_CONFLICT" ||
    code === "EXPECTED_VERSION_MISMATCH"
  );
}

export function PlansView(props: PortalScreenProps) {
  const { locale, activeTenantId, subjectId, permittedActions } = props;
  const { translateErrorCode } = useI18n();
  const copy = PORTAL_COPY[locale];
  const { announce } = useLiveAnnouncer();

  const [phase, setPhase] = useState<LoadPhase>("LOADING");
  const [projection, setProjection] = useState<PortalProjectionResult | null>(null);
  const [loadError, setLoadError] = useState<ApiError | null>(null);

  const [lastQuotaCheck, setLastQuotaCheck] = useState<(QuotaCheckResult & { delta: number }) | null>(null);
  const [planProofId, setPlanProofId] = useState<string>("");

  const [busy, setBusy] = useState<boolean>(false);
  const [feedback, setFeedback] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const prevTenantRef = useRef<string>(activeTenantId);
  const loadedAnnouncementRef = useRef(copy.announcements.plansLoaded);
  loadedAnnouncementRef.current = copy.announcements.plansLoaded;

  // Clear transient banners on locale switch so RU text never leaks into EN.
  useEffect(() => {
    setFeedback(null);
    setError(null);
  }, [locale]);

  useEffect(() => {
    if (prevTenantRef.current !== activeTenantId) {
      prevTenantRef.current = activeTenantId;
      setLastQuotaCheck(null);
      setPlanProofId("");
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
    async (opts?: { readonly silent?: boolean; readonly signal?: AbortSignal }) => {
      setLastQuotaCheck(null);
      setFeedback(null);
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
        const result = env.result;
        if (result.tenant_id !== activeTenantId || result.subject_id !== subjectId ||
            !Array.isArray(result.permitted_actions) ||
            !result.permitted_actions.includes("portal.plan.read") ||
            result.entitlements?.tenant_id !== activeTenantId) {
          setProjection(null);
          setPhase("FORBIDDEN");
          return;
        }
        const { limits, plan_tier } = result.entitlements;
        if (!["FREE", "PRO", "ENTERPRISE"].includes(plan_tier) ||
            typeof limits?.custom_spaces_enabled !== "boolean" ||
            ![limits.max_rules, limits.max_resources, limits.max_exports_per_day, limits.retention_days]
              .every((n) => Number.isSafeInteger(n) && n >= 0)) {
          setProjection(null);
          setPhase("ERROR");
          return;
        }
        setProjection(result);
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
    [activeTenantId, subjectId, announce],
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

  const canManagePlan =
    effectivePermitted.has("portal.plan.manage") ||
    effectivePermitted.has("plan.change") ||
    effectivePermitted.has("tenant.manage");

  const isOffline = phase === "OFFLINE_LIMITED";
  const hasStepUpProof = planProofId.trim().length > 0;

  const runAction = useCallback(
    async (
      fn: () => Promise<string>,
      opts?: { readonly reloadAfter?: boolean },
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
        const message = await fn();
        setFeedback(message);
        if (opts?.reloadAfter !== false) {
          await loadWorkspace({ silent: true });
        }
      } catch (err) {
        if (isApiError(err)) {
          if (
            err.code === "STEP_UP_PROOF_ALREADY_CONSUMED" ||
            err.code === "STEP_UP_EXPIRED" ||
            err.code === "CHALLENGE_EXPIRED"
          ) {
            setPlanProofId("");
          }
          if (isVersionConflictCode(err.code)) {
            await loadWorkspace({ silent: true });
          }
        }
        setError(mapActionError(err));
      } finally {
        setBusy(false);
      }
    },
    [busy, copy.errors.offlineReadOnly, isOffline, loadWorkspace, mapActionError],
  );

  const handleCheckQuota = useCallback(
    (quotaKind: QuotaKind, delta: number) => {
      void runAction(
        async () => {
          setLastQuotaCheck(null);
          if (!projection) throw new Error("Missing plan projection");
          const res = await checkPlanQuota(activeTenantId, {
            quotaKind,
            delta,
            consume: false,
            expectedVersion: projection.entitlements.version,
          });
          const q = res.result;
          const plan = projection?.entitlements;
          if (!plan || q.tenant_id !== activeTenantId || q.plan_tier !== plan.plan_tier ||
              q.version !== plan.version || q.quota_kind !== quotaKind ||
              q.consumed !== false || q.allowed !== true ||
              ![q.used, q.limit, q.remaining].every(n => Number.isSafeInteger(n) && n >= 0) ||
              q.remaining !== q.limit - q.used || delta > q.remaining) {
            await loadWorkspace({ silent: true });
            throw new Error("Invalid or stale quota response");
          }
          setLastQuotaCheck({ ...q, delta });
          return copy.plans.quotaCheckedAllowed;
        },
        { reloadAfter: false },
      );
    },
    [
      activeTenantId,
      copy.plans.quotaCheckedAllowed,
      loadWorkspace,
      projection,
      runAction,
    ],
  );

  const handleMintPlanStepUp = useCallback(() => {
    void runAction(
      async () => {
        const proofId = await mintPortalStepUpProof(
          activeTenantId,
          "CR-19.plan.change.v1",
          projection?.entitlements.plan_id,
        );
        setPlanProofId(proofId);
        return copy.plans.planStepUpMinted;
      },
      { reloadAfter: false },
    );
  }, [activeTenantId, copy.plans.planStepUpMinted, projection, runAction]);

  const handleChangePlan = useCallback(
    (targetPlan: PlanTier, reasonCode: string) => {
      void runAction(async () => {
        const res = await changeTenantPlan(activeTenantId, {
          targetPlan,
          reasonCode,
          expectedVersion: Math.max(1, projection?.entitlements.version ?? 1),
          stepUpProofId: planProofId,
        });
        setPlanProofId("");
        setLastQuotaCheck(null);
        return `${copy.plans.planChangedPrefix} ${res.result.plan_tier}`;
      });
    },
    [
      activeTenantId,
      copy.plans.planChangedPrefix,
      planProofId,
      projection,
      runAction,
    ],
  );

  return (
    <section
      className="portal-workspace stack-md"
      data-testid="plans-view"
      aria-label={copy.plans.title}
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
              {copy.plans.title}
            </h1>
            <p className="text-sm text-muted" style={{ margin: 0 }}>
              {copy.plans.subtitle}
            </p>
          </div>

          <button
            type="button"
            className="btn btn-secondary touch-target"
            data-testid="plans-refresh-btn"
            disabled={phase === "LOADING" || busy}
            onClick={() => {
              void loadWorkspace();
            }}
            style={{ minHeight: "44px", minWidth: "44px" }}
          >
            {copy.common.refreshBtn}
          </button>
        </div>

        {/* Non-admin & zero-billing notices */}
        <div className="stack-xs" style={{ minWidth: 0 }}>
          <p
            className="text-xs text-muted"
            data-testid="plans-nonadmin-notice"
            style={{ margin: 0, overflowWrap: "anywhere" }}
          >
            {copy.plans.nonAdminNotice}
          </p>
          <p
            className="text-xs text-muted"
            data-testid="plans-nobilling-notice"
            style={{ margin: 0, overflowWrap: "anywhere" }}
          >
            {copy.plans.noBillingNotice}
          </p>
        </div>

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
          testId="plans-offline-banner"
        />
      )}

      {/* Loading / Forbidden / Error states */}
      {phase === "LOADING" && (
        <LoadingState
          message={copy.common.loadingMessage}
          testId="plans-loading-state"
        />
      )}

      {phase === "FORBIDDEN" && (
        <ErrorState
          code="FORBIDDEN"
          message={copy.common.forbiddenTitle}
          detail={copy.common.forbiddenBody}
          correlationId={loadError?.correlation_id ?? null}
          retryable={false}
          testId="plans-forbidden-state"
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
          testId="plans-error-state"
        />
      )}

      {/* Feedback & error banners */}
      {feedback && (
        <div
          className="card state-panel state-panel--ok"
          data-testid="plans-feedback"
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
          data-testid="plans-error"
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

      {/* Main Plans & Entitlements Panel */}
      {(phase === "READY" || (phase === "OFFLINE_LIMITED" && projection !== null)) &&
        projection?.tenant_id === activeTenantId && projection.subject_id === subjectId && (
          <div className="stack-md" style={{ minWidth: 0, maxWidth: "100%" }}>
            <PlansEntitlementsPanel
              locale={locale}
              busy={busy || isOffline}
              canManagePlan={canManagePlan}
              hasStepUpProof={hasStepUpProof}
              entitlements={projection.entitlements}
              lastQuotaCheck={lastQuotaCheck}
              auditLog={projection.audit_log ?? []}
              onCheckQuota={handleCheckQuota}
              onMintPlanStepUp={handleMintPlanStepUp}
              onChangePlan={handleChangePlan}
            />
          </div>
        )}
    </section>
  );
}

export default PlansView;
