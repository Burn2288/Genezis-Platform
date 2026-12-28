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
import "./PlansView.css";
import { useContext, useCallback, useEffect, useRef, useState } from "react";
import { personalProjects } from "../api/ftProjects";
import { isApiError } from "../api/client";
import {
  changeTenantPlan,
  checkPlanQuota,
  fetchPortalProjection,
  mintPortalStepUpProof,
  type PlanTier,
  type PortalProjectionResult,
  type QuotaKind,
} from "../api/portal";
import type { ApiError } from "../api/types";
import { useLiveAnnouncer } from "../components/LiveAnnouncer";
import { AdminPlanScope, PlansEntitlementsPanel, type QuotaCheckOutcome } from "../components/PlansEntitlementsPanel";
import {
  ErrorState,
  LoadingState,
  OfflineLimitedBanner,
} from "../components/StateViews";
import { PORTAL_COPY } from "../i18n/portalCopy";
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
  return <ScopedPlans key={JSON.stringify([props.activeTenantId, props.subjectId])} {...props} />;
}

type CardPlanProps = PortalScreenProps & {
  readonly standalone?: boolean;
  readonly cardSubjectId: string;
  readonly ownedProjectId: string;
};

// The actor stays in subjectId. Only the selected owner's active test project
// can be opened here. The server verifies ownership again against the proof.
export function UserCardTestPlan(props: CardPlanProps) {
  const { locale, activeTenantId, ownedProjectId, subjectId, cardSubjectId } = props;
  const [opened, setOpened] = useState<string | null>(null);
  const scope = JSON.stringify([subjectId, activeTenantId, cardSubjectId]);
  if (!subjectId || !cardSubjectId?.trim() || cardSubjectId.trim() !== cardSubjectId ||
      ownedProjectId !== activeTenantId || !["proj-alpha", "proj-beta"].includes(activeTenantId) ||
      !props.permittedActions.includes("portal.plan.read") ||
      !props.permittedActions.includes("portal.plan.manage")) {
    return null;
  }
  if (props.standalone) return <ScopedPlans key={scope} {...props} />;
  return (
    <section className="stack-sm" data-testid="user-card-test-plan">
      <button type="button" className="btn touch-target" aria-expanded={opened === scope}
        onClick={() => setOpened(opened === scope ? null : scope)}>
        {locale === "ru" ? "Тестовый тариф проекта" : "Test project plan"}
      </button>
      {opened === scope && (
        <ScopedPlans key={scope} {...props} />
      )}
    </section>
  );
}

function ScopedPlans(props: PortalScreenProps & { readonly cardSubjectId?: string }) {
  const adminScope = useContext(AdminPlanScope);
  const { locale, activeTenantId, subjectId } = props;
  const ru = locale === "ru";
  const [quotaDenied, denyQuota] = useState(false);
  const copy = PORTAL_COPY[locale];
  const { announce } = useLiveAnnouncer();

  const [phase, setPhase] = useState<LoadPhase>("LOADING");
  const [projection, setProjection] = useState<PortalProjectionResult | null>(null);
  const [loadError, setLoadError] = useState<ApiError | null>(null);

  const [lastQuotaCheck, setLastQuotaCheck] = useState<QuotaCheckOutcome | null>(null);
  const [proof, setProof] = useState<{ id: string; intent: string }>();

  const [busy, setBusy] = useState<boolean>(false);
  const [feedback, setFeedback] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const loadedAnnouncementRef = useRef(copy.announcements.plansLoaded);
  loadedAnnouncementRef.current = copy.announcements.plansLoaded;

  // Clear transient banners on locale switch so RU text never leaks into EN.
  useEffect(() => {
    setFeedback(null);
    setError(null);
  }, [locale]);

  const mapActionError = useCallback(
    (err: unknown): string => {
      if (!isApiError(err)) {
        return copy.errors.genericActionError;
      }
      if (err.offline || err.code === "NETWORK_OFFLINE") {
        return copy.errors.offlineReadOnly;
      }
      if (err.code === "QUOTA_EXCEEDED") return ru
        ? "Лимита не хватит. Обновите данные тарифа." : "Not enough capacity. Refresh the plan details.";
      if (err.code === "FORBIDDEN") return ru
        ? "Для этого действия нет доступа." : "You do not have access to this action.";
      if (isVersionConflictCode(err.code)) return ru
        ? "Тариф изменился. Проверьте обновлённые лимиты." : "The plan changed. Review the updated limits.";
      if (err.code.startsWith("STEP_UP") || err.code === "CHALLENGE_EXPIRED") return ru
        ? "Подтвердите личность ещё раз." : "Verify your identity again.";
      return ru ? "Не удалось выполнить действие. Обновите тарифы." : "Action unsuccessful. Refresh plans.";
    },
    [copy, ru],
  );

  const loadWorkspace = useCallback(
    async (opts?: { readonly silent?: boolean; readonly signal?: AbortSignal }) => {
      setLastQuotaCheck(null);
      setProof(undefined);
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
        denyQuota(false);
        setProjection(result);
        setPhase("READY");
        if (!opts?.silent) {
          announce(loadedAnnouncementRef.current);
        }
        return result;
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

  const [personalQuota, setPersonalQuota] = useState<{ used: number; max: number }>();
  useEffect(() => {
    setPersonalQuota(undefined);
    // The list belongs to the signed-in owner, never to an admin card's subject.
    if (props.cardSubjectId || phase !== "READY" || !projection) return;
    const controller = new AbortController();
    void personalProjects({ op: "list" }, controller.signal).then(({ quota }) => {
      if (controller.signal.aborted || !quota || quota.plan_tier !== "FREE") return;
      const { projects_used: used, max_projects: max } = quota;
      if (max !== null && [used, max].every(n => Number.isSafeInteger(n) && n >= 0 && n <= 0xffffffff)) {
        setPersonalQuota({ used, max });
      }
    }).catch(() => {
      // An optional project count must not block the project's plan.
    });
    return () => controller.abort();
  }, [phase, projection, props.cardSubjectId]);

  const plan = projection?.entitlements;
  const fixture = activeTenantId === "proj-alpha" ? "pol-alpha-plan" :
    activeTenantId === "proj-beta" ? "pol-beta-plan" : null;
  const initial = plan?.last_change_reason === null && plan.plan_tier === "FREE";
  const owner = props.cardSubjectId;
  const reason = owner ? (initial ? "TEST_CARD_ASSIGN" : "TEST_CARD_CHANGE")
    : initial ? "TEST_PLAN_ASSIGN" : "TEST_PLAN_CHANGE";
  const intent = (tier: PlanTier) =>
    `${fixture}-${reason}-${tier}-v${plan?.version}` + (owner ? `-owner-${owner}` : "");
  const canManagePlan = (!owner || intent("ENTERPRISE").length <= 128) && !!fixture && !!plan && plan.tenant_id === activeTenantId &&
    plan.plan_id === fixture && plan.billing_payments_enabled === false &&
    plan.entitlement_grants_admin_rights === false && Number.isSafeInteger(plan.version) &&
    plan.version > 0 && projection?.permitted_actions.includes("portal.plan.manage") === true;
  const isOffline = phase === "OFFLINE_LIMITED";

  const runAction = useCallback(
    async (
      fn: () => Promise<string | null>,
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
            setProof(undefined);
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

  const canCheckQuota = !quotaDenied && projection?.permitted_actions.includes("portal.plan.read") === true;
  const handleCheckQuota = useCallback(
    (quotaKind: QuotaKind, delta: number) => {
      if (!canCheckQuota || phase !== "READY") return;
      void runAction(
        async () => {
          setLastQuotaCheck(null);
          if (!projection) throw new Error("Missing plan projection");
          const res = await checkPlanQuota(activeTenantId, {
            quotaKind,
            delta,
            consume: false,
            expectedVersion: projection.entitlements.version,
          }).catch((err: unknown) => {
            if (isApiError(err) && err.code === "QUOTA_EXCEEDED") {
              const reason = err.field_errors?.find(item => item?.field === "quota")?.reason;
              const match = typeof reason === "string" &&
                /^remaining=(\d+),limit=(\d+),used=(\d+)$/.exec(reason);
              const [remaining, limit, used] = match ? match.slice(1).map(Number) : [];
              const counts = [remaining, limit, used].every(n => Number.isSafeInteger(n) && n <= 0xffffffff)
                && remaining === Math.max(0, limit - used) ? { remaining, limit } : undefined;
              setLastQuotaCheck({ exceeded: true, quota_kind: quotaKind, delta, counts });
              return null;
            }
            if (isApiError(err) && err.code === "FORBIDDEN") denyQuota(true);
            throw err;
          });
          if (res === null) return null;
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
          return null;
        },
        { reloadAfter: false },
      );
    },
    [
      activeTenantId,
      canCheckQuota, phase,
      loadWorkspace,
      projection,
      runAction,
    ],
  );

  function handleMintPlanStepUp(tier: PlanTier) {
    if (!canManagePlan || phase !== "READY" || (!initial && tier === plan?.plan_tier)) return;
    void runAction(async () => {
      setProof(undefined);
      const target = intent(tier);
      const id = await mintPortalStepUpProof(activeTenantId, "CR-19.plan.change.v1", target);
      if (!id?.trim()) throw Error();
      setProof({ id, intent: target });
      return copy.plans.planStepUpMinted;
    }, { reloadAfter: false });
  }

  function handleChangePlan(tier: PlanTier) {
    if (!canManagePlan || !plan || phase !== "READY" || !proof || proof.intent !== intent(tier)) return;
    void runAction(async () => {
      setProof(undefined);
      let confirmed = false;
      try {
        const { result } = await changeTenantPlan(activeTenantId, {
          targetPlan: tier, reasonCode: reason, expectedVersion: plan.version, stepUpProofId: proof.id,
        });
        confirmed = result.previous_tier === plan.plan_tier && result.plan_tier === tier &&
          result.version === plan.version + 1 && result.entitlements.tenant_id === activeTenantId &&
          result.entitlements.plan_id === plan.plan_id;
      } finally {
        const current = (await loadWorkspace({ silent: true }))?.entitlements;
        confirmed = confirmed && !!current && current.plan_id === plan.plan_id &&
          current.plan_tier === tier && current.version === plan.version + 1 &&
          current.last_change_reason === reason && current.billing_payments_enabled === false &&
          current.entitlement_grants_admin_rights === false && current.downgrade_preserved_data === true;
      }
      if (!confirmed) throw Error();
      return locale === "ru"
        ? (initial ? "Тестовый тариф назначен" : "Тестовый тариф изменён") + " · " + tier
        : (initial ? "Test plan assigned" : "Test plan changed") + " · " + tier;
    }, { reloadAfter: false });
  }

  return (
    <section
      className={adminScope ? "portal-workspace plans-view r6-stack s6-plan" : "portal-workspace plans-view stack-md"}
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
            {adminScope?.change ? <strong>{adminScope.project}</strong> : adminScope ? <h2>{copy.plans.title}</h2> :
              <h1 style={{ margin: 0, fontSize: "1.25rem", overflowWrap: "anywhere" }}>{copy.plans.title}</h1>}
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

      </header>

      {adminScope && <small className="r6-meta">
        {locale === "ru"
          ? "Правила и ресурсы учитываются по проекту. Для экспорта действует суточная квота по UTC."
          : "Rules and resources are counted per project. Export quotas reset daily at midnight UTC."}
      </small>}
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
            {owner && (
              <div style={{ overflowWrap: "anywhere" }}>
                {locale === "ru" ? "Владелец проекта" : "Project owner"} · <bdi>{/^subj-tg-[0-9]+$/.test(owner) ? "Telegram ID · " + owner.slice(8) : owner}</bdi>
                <details><summary>{locale === "ru" ? "Код проекта" : "Project ID"}</summary><bdi>{activeTenantId}</bdi></details>
                {!canManagePlan && (locale === "ru" ? " · Назначение недоступно" : " · Assignment unavailable")}
              </div>
            )}
            <PlansEntitlementsPanel
              locale={locale}
              busy={busy || isOffline}
              canCheckQuota={canCheckQuota}
              canManagePlan={canManagePlan}
              key={projection.entitlements.version}
              initialAssignment={initial}
              onResetProof={() => { setProof(undefined); setFeedback(null); }}
              hasStepUpProof={!!proof}
              personalQuota={personalQuota}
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
