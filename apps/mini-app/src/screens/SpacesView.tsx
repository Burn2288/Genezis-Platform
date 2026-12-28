import { R3Title } from "../components/R3";
import "../components/s4.css";
/**
 * DEV-31 S3 Spaces & Access Workspace (`/app/spaces`).
 *
 * Server-backed workspace wired to:
 * - `CR-03.spaces.projection.v1`, `CR-03.spaces.interest.v1`
 * - `CR-01.initial_spaces.publish.v1`
 * - `CR-08.grant.{grant,revoke,expire,read,list}.v1`
 * - `CR-06.access.request.v1` (for additional space requests)
 *
 * Enforces strict ForumTopic navigation-only guards, honest local grant vs
 * Telegram observation separation, and responsive 320px/1280px layout.
 */
import { CreateInternalSpace } from "../components/CreateInternalSpace";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { bindDevice, confirmDevice, prepareDevice, proveDevice } from "../api/ftConnection";
import { useSession } from "../state/sessionContext";
import { useHome } from "../state/homeContext";
import { ftRequest } from "../api/ftRequest";
import { cancelAccessRequest, decideAccessRequest } from "../api/accessQueue";
import { isApiError } from "../api/client";
import {
  expireSpaceAccess,
  fetchSpacesProjection,
  grantSpaceAccess,
  type AdditionalReview,
  type SpaceAssignment,
  initialSpacesCommand,
  initialSpacesRequest,
  publishInitialSpacesPolicy,
  requestAdditionalSpaceAccess,
  revokeSpaceAccess,
  saveSpaceInterests,
  type SpaceCatalogGrantState,
  type SpaceCatalogItem,
  type SpaceKind,
  type SpaceObservationState,
  type SpacesProjectionResult,
} from "../api/spaces";
import type { ApiError } from "../api/types";
import { useI18n } from "../i18n";
import {
  SPACES_COPY,
  formatInterestTagLabel,
  formatSpaceKindLabel,
} from "../i18n/spacesCopy";
import { StatusBadge, type StatusTone } from "../components/StatusBadge";
import {
  EmptyState,
  ErrorState,
  LoadingState,
  OfflineLimitedBanner,
} from "../components/StateViews";
import { useLiveAnnouncer } from "../components/LiveAnnouncer";
import {
  InitialSpacesPolicyPanel,
  type PolicyRevisionSummary,
  type PolicySpaceOption,
} from "../components/InitialSpacesPolicyPanel";
export interface SpacesViewProps {
  locale: "ru" | "en";
  activeTenantId: string;
  subjectId: string;
  permittedActions: readonly string[];
  onGoOnboarding?: () => void;
  onGoQueue?: () => void;
}

type LoadPhase = "LOADING" | "READY" | "FORBIDDEN" | "OFFLINE_LIMITED" | "ERROR";
type KindFilterValue = "ALL" | SpaceKind;

function grantStateTone(state: SpaceCatalogGrantState | string): StatusTone {
  switch (state) {
    case "GRANTED":
      return "ok";
    case "PENDING":
      return "warn";
    case "REVOKED":
    case "EXPIRED":
      return "danger";
    default:
      return "neutral";
  }
}

function observationTone(state: SpaceObservationState | string): StatusTone {
  switch (state) {
    case "PRESENT":
      return "ok";
    case "ABSENT":
      return "danger";
    default:
      return "warn";
  }
}

function tracksMembership(kind?: SpaceKind) {
  return kind === "PRIVATE_CHAT" || kind === "CHANNEL";
}

function kindBadgeTone(kind: SpaceKind | string): StatusTone {
  switch (kind) {
    case "APP_SECTION":
      return "info";
    case "PRIVATE_CHAT":
      return "ok";
    case "CHANNEL":
      return "neutral";
    case "FORUM_TOPIC":
      return "warn";
    default:
      return "neutral";
  }
}

// Mirrors MAX_INTEREST_TAGS in spaces/model.rs.
const MAX_INTEREST_TAGS = 16;

function sameInterests(a: readonly string[], b: readonly string[]) {
  return a.length === b.length && a.every(tag => b.includes(tag));
}

export function SpacesView(props: SpacesViewProps) {
  const home = useHome();
  const session = useSession();
  const community = home.activeCommunityId;
  if (!session.sessionKey || session.subjectId !== props.subjectId || !community || !props.subjectId || home.activeProjectId !== props.activeTenantId ||
      home.homeRead?.community_id !== community || home.isOffline || home.lastError ||
      home.viewState !== "READY") {
    return <p role="status">{props.locale === "ru" ? "Данные сообщества недоступны" : "Community unavailable"}</p>;
  }
  return <ScopedSpaces key={JSON.stringify([session.sessionKey, props.subjectId, props.activeTenantId, community])}
    {...props} community={community}/>;
}

function ScopedSpaces({
  community,
  locale,
  activeTenantId,
  subjectId,
  onGoOnboarding,
  onGoQueue,
}: SpacesViewProps & {community:string}) {
  const { translateErrorCode } = useI18n();
  const copy = SPACES_COPY[locale];
  const { announce } = useLiveAnnouncer();

  const [phase, setPhase] = useState<LoadPhase>("LOADING");
  const [projection, setProjection] = useState<SpacesProjectionResult | null>(null);
  const [loadError, setLoadError] = useState<ApiError | null>(null);

  // Catalog filters
  const [editingInterests, editInterests] = useState(false);
  const [requestedOnly, showRequested] = useState(false);
  const [kindFilter, setKindFilter] = useState<KindFilterValue>("ALL");
  const [searchQuery, setSearchQuery] = useState<string>("");

  // Interests editor state
  const [draftInterests, setDraftInterests] = useState<string[]>([]);
  const [savingInterests, setSavingInterests] = useState<boolean>(false);
  const [interestsFeedback, setInterestsFeedback] = useState<string | null>(null);
  const [interestsError, setInterestsError] = useState<string | null>(null);

  // Additional space request state
  const [requestingResourceId, setRequestingResourceId] = useState<string | null>(null);
  const [requestFeedback, setRequestFeedback] = useState<string | null>(null);
  const [requestError, setRequestError] = useState<string | null>(null);

  // Policy panel state
  const [policyBusy, setPolicyBusy] = useState<boolean>(false);
  const [policyFeedback, setPolicyFeedback] = useState<string | null>(null);
  const [policyError, setPolicyError] = useState<string | null>(null);

  const prevTenantRef = useRef<string>(activeTenantId);

  useEffect(() => {
    if (prevTenantRef.current !== activeTenantId) {
      prevTenantRef.current = activeTenantId;
      setKindFilter("ALL"); showRequested(false);
      setSearchQuery("");
      setInterestsFeedback(null);
      setInterestsError(null);
      setRequestFeedback(null);
      setRequestError(null);
      setPolicyFeedback(null);
      setPolicyError(null);
    }
  }, [activeTenantId]);

  const loadWorkspace = useCallback(
    async (opts?: { readonly silent?: boolean; readonly signal?: AbortSignal }) => {
      if (!opts?.silent) {
        setPhase("LOADING");
      }
      setLoadError(null);

      try {
        const res = await fetchSpacesProjection(activeTenantId, {
          communityId: community,
          signal: opts?.signal,
        });
        if (opts?.signal?.aborted) {
          return;
        }
        const proj = res.result;
        if (proj.tenant_id !== activeTenantId || proj.community_id !== community ||
            proj.target_subject_id !== subjectId || !Array.isArray(proj.pending_access_requests) ||
            !proj.spaces.every(space => space.tenant_id === activeTenantId && space.community_id === community)) {
          setProjection(null);
          setPhase("FORBIDDEN");
          return;
        }
        if (proj.starter_policy && (proj.starter_policy.tenant_id !== activeTenantId ||
            proj.starter_policy.community_id !== community || proj.starter_policy.state !== "PUBLISHED" ||
            !Number.isSafeInteger(proj.starter_policy.policy_revision) ||
            proj.starter_policy.policy_revision < 1) ||
            proj.policies.some(p => p.tenant_id !== activeTenantId || p.community_id !== community)) {
          setProjection(null);
          setPhase("FORBIDDEN");
          return;
        }
        setProjection(proj);
        setDraftInterests([...proj.selected_interests]);

        setPhase("READY");
        announce(`${copy.announcements.loadedPrefix} ${proj.spaces.length}`);
        return proj;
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
    [
      activeTenantId, community, subjectId,
      announce,
      copy.announcements.loadedPrefix,
    ],
  );

  useEffect(() => {
    const controller = new AbortController();
    void loadWorkspace({ signal: controller.signal });
    return () => {
      controller.abort();
    };
  }, [loadWorkspace]);

  // A cached home action is insufficient for editing the current community.
  const token = projection?.community_version;
  const publishRight = projection?.permitted_actions.includes("community.initial_spaces.publish");
  const showPolicyPanel = publishRight || projection?.permitted_actions.includes("community.initial_spaces.read");
  const canPublishPolicy = publishRight === true && phase === "READY" &&
    typeof token === "number" && Number.isSafeInteger(token) && token > 0;
  const publishing = useRef(false);
  const [pending, review] = useState<{
    request: ReturnType<typeof initialSpacesRequest>;
    challenge: Awaited<ReturnType<typeof confirmDevice>>;
  }>();
  const liveProjection = useRef(projection);
  useEffect(() => {
    liveProjection.current = canPublishPolicy ? projection : null;
    review(undefined);
    return () => { liveProjection.current = null; };
  }, [projection, canPublishPolicy]);
  useEffect(() => {
    if (!pending) return;
    const timer = window.setTimeout(() => {
      review(undefined);
      setPolicyError(locale === "ru" ? "Время подтверждения истекло. Повторите проверку."
        : "Confirmation expired. Review again.");
    }, Math.max(0, pending.challenge.expires - Date.now()));
    return () => window.clearTimeout(timer);
  }, [pending, locale]);

  const showGrantsPanel = projection && (Array.isArray(projection.additional_reviews) ||
    Array.isArray(projection.active_assignments) || projection.permitted_actions.includes("access.manage"));

  const communityId = community;
  const isOffline = phase === "OFFLINE_LIMITED";

  // Keep previously selected tags removable even if the catalogue changes.
  const availableTags = useMemo(() => projection
    ? [...new Set([...projection.available_interest_tags, ...projection.selected_interests])].sort()
    : [], [projection]);
  const canEditInterests = projection?.permitted_actions.includes("spaces.interest.save") === true;
  const interestsBusy = phase !== "READY" || savingInterests || requestingResourceId !== null;
  const canSaveInterests = canEditInterests && !interestsBusy && projection &&
    Number.isSafeInteger(projection.member_interests.version) && projection.member_interests.version >= 0 &&
    draftInterests.length <= MAX_INTEREST_TAGS && !sameInterests(draftInterests, projection.selected_interests);

  const visibleSpaces = useMemo<readonly SpaceCatalogItem[]>(() => {
    if (!projection) {
      return [];
    }
    const q = searchQuery.trim().toLowerCase();
    return projection.spaces.filter((sp) => {
      if (requestedOnly && !projection.pending_access_requests.some(r =>
        r.resource_id === sp.resource_id && r.state === "PENDING")) return false;
      if (kindFilter !== "ALL" && sp.kind !== kindFilter) {
        return false;
      }
      if (q.length > 0) {
        const matchesName = sp.name.toLowerCase().includes(q);
        const matchesDesc = sp.description.toLowerCase().includes(q);
        const matchesId = sp.resource_id.toLowerCase().includes(q);
        const matchesTag = sp.interest_tags.some((t) => t.toLowerCase().includes(q));
        if (!matchesName && !matchesDesc && !matchesId && !matchesTag) {
          return false;
        }
      }
      return true;
    });
  }, [projection, kindFilter, searchQuery, requestedOnly]);

  const policySpaceOptions = useMemo<PolicySpaceOption[]>(() => {
    if (!projection) {
      return [];
    }
    return projection.spaces.map((sp) => ({
      resource_id: sp.resource_id,
      name: sp.name,
      kind: sp.kind,
      navigation_only: sp.navigation_only,
      acl_scope: sp.acl_scope,
    }));
  }, [projection]);

  const activePolicySummary = useMemo<PolicyRevisionSummary | null>(() => {
    const pol = projection?.starter_policy;
    if (!pol) {
      return null;
    }
    return {
      policy_id: pol.policy_id,
      policy_revision: pol.policy_revision,
      version: pol.version,
      state: pol.state,
      initial_space_ids: [...pol.initial_space_ids],
      published_by: pol.published_by,
    };
  }, [projection]);

  const policyHistorySummaries = useMemo<PolicyRevisionSummary[]>(() => {
    if (!projection) {
      return [];
    }
    return projection.policies.map((pol) => ({
      policy_id: pol.policy_id,
      policy_revision: pol.policy_revision,
      version: pol.version,
      state: pol.state,
      initial_space_ids: [...pol.initial_space_ids],
      published_by: pol.published_by,
    }));
  }, [projection]);

  const handleToggleInterest = (tag: string) => {
    setInterestsFeedback(null);
    setInterestsError(null);
    setDraftInterests((prev) =>
      prev.includes(tag) ? prev.filter((item) => item !== tag) : [...prev, tag],
    );
  };

  const handleSaveInterests = async () => {
    if (!canSaveInterests || !projection) {
      return;
    }
    setSavingInterests(true);
    setInterestsFeedback(null);
    setInterestsError(null);

    try {
      const { result } = await saveSpaceInterests(
        activeTenantId,
        communityId,
        draftInterests,
        projection.member_interests.version,
      );
      const current = await loadWorkspace({ silent: true });
      if (!current || result.tenant_id !== activeTenantId || result.community_id !== community ||
          result.subject_id !== subjectId || result.version !== projection.member_interests.version + 1 ||
          current.member_interests.version !== result.version ||
          !sameInterests(draftInterests, result.interest_tags) ||
          !sameInterests(draftInterests, current.selected_interests)) {
        setInterestsError(locale === "ru" ? "Изменение не подтверждено. Проверьте выбор." :
          "Change unconfirmed. Check your selection.");
        return;
      }
      setInterestsFeedback(copy.interests.savedBanner);
      announce(copy.announcements.interestsSaved);
    } catch (err) {
      if (isApiError(err) && (err.httpStatus === 409 || err.code === "VERSION_CONFLICT")) {
        await loadWorkspace({ silent: true });
        setInterestsError(locale === "ru" ? "Интересы изменились. Проверьте текущий выбор." :
          "Interests changed. Review the current selection.");
      } else {
        setInterestsError(isApiError(err) ? translateErrorCode(err.code) : copy.errors.genericActionError);
      }
    } finally {
      setSavingInterests(false);
    }
  };

  const canAct = projection?.permitted_actions.includes("access.self") === true;
  function accessAction(space: SpaceCatalogItem) {
    if (!projection || !canAct || space.navigation_only || space.kind === "FORUM_TOPIC") return;
    const pending = projection.pending_access_requests.filter(r => r.resource_id === space.resource_id);
    if (pending.length) {
      const r = pending[0];
      if (pending.length === 1 && r.kind === "ADDITIONAL" && r.state === "PENDING" &&
          r.request_id && Number.isSafeInteger(r.version) && r.version > 0) return r;
      return;
    }
    if (!projection.has_blocking_sanction && space.eligible_for_request &&
        !["GRANTED","PENDING"].includes(space.effective_grant_state ?? space.grant_state)) return "request";
  }

  const handleAccess = async (space: SpaceCatalogItem) => {
    const action = accessAction(space);
    if (!action || phase !== "READY" || requestingResourceId !== null) return;
    const ftSection = activeTenantId.startsWith("ft-project-") &&
      space.kind === "APP_SECTION" && space.acl_scope === "APP_ACL";
    if (ftSection && action !== "request" && !window.confirm(locale === "ru"
      ? `Отменить заявку на доступ к разделу «${space.name}»?`
      : `Cancel your access request for “${space.name}”?`)) return;
    setRequestingResourceId(space.resource_id);
    setRequestFeedback(null);
    setRequestError(null);
    try {
      if (ftSection) {
        const target = { project_id: activeTenantId, resource_id: space.resource_id, operation_id: crypto.randomUUID() };
        if (action === "request") {
          const result = await ftRequest<{ requested: boolean }>("projects", { op: "request_space", ...target });
          if (result.requested !== true) throw new Error();
        } else {
          const result = await ftRequest<{ cancelled: boolean }>("projects", {
            op: "cancel_space_request", ...target, request_id: action.request_id, expected_version: action.version,
          });
          if (result.cancelled !== true) throw new Error();
        }
      } else if (action === "request") {
        const {result} = await requestAdditionalSpaceAccess(activeTenantId, community, space.resource_id);
        if (!result.id || result.state !== "PENDING" || result.version !== 1) throw new Error();
      } else {
        const {result} = await cancelAccessRequest({
          tenantId:activeTenantId, resourceId:space.resource_id,
          requestId:action.request_id, expectedVersion:action.version,
        });
        if (result.id !== action.request_id || result.state !== "CANCELLED" ||
            result.version !== action.version + 1) throw new Error();
      }
      const feedback = action === "request" ? copy.catalog.requestCreatedBanner
        : locale === "ru" ? "Запрос доступа отменён" : "Access request cancelled";
      setRequestFeedback(feedback);
      announce(feedback);
    } catch (err) {
      setRequestError((isApiError(err) && err.httpStatus === 409) || (ftSection && err instanceof Error && err.message === "409")
        ? (locale === "ru" ? "Состояние заявки изменилось. Проверьте статус." : "Request changed. Check its status.")
        : (locale === "ru" ? "Изменение не подтверждено. Проверьте статус." : "Change unconfirmed. Check the status."));
    } finally {
      await loadWorkspace();
      setRequestingResourceId(null);
    }
  };

  const handlePublishPolicy = async (
    initialSpaceIds: string[],
  ): Promise<void> => {
    if (!canPublishPolicy || !projection || publishing.current || policyBusy) return;
    if (initialSpaceIds.some(id => !projection.spaces.some(space =>
      space.resource_id === id && !space.navigation_only && space.kind !== "FORUM_TOPIC"))) {
      setPolicyError(copy.policyFeedback.forumTopicBlocked);
      return;
    }
    publishing.current = true;
    setPolicyBusy(true);
    setPolicyFeedback(null);
    setPolicyError(null);

    const live = () => liveProjection.current === projection;
    let sending = false;
    try {
      if (!pending) {
        const request = initialSpacesRequest(activeTenantId, communityId, initialSpaceIds, token);
        const device = await prepareDevice(subjectId, activeTenantId);
        if (!live()) return;
        const challenge = await confirmDevice(device, initialSpacesCommand, request);
        if (live()) review({ request, challenge });
        return;
      }
      const { request, challenge } = pending;
      if (request.expected_version !== token || request.input.community_id !== communityId ||
          JSON.stringify(request.input.initial_space_ids) !== JSON.stringify(initialSpaceIds) ||
          Date.now() >= challenge.expires || !live()) throw Error();
      if (challenge.enrolling) await bindDevice(challenge.device);
      if (!live()) return;
      const proof = await proveDevice(challenge.device, initialSpacesCommand, request,
        challenge.challenge, challenge.expires, live);
      if (!live() || Date.now() >= challenge.expires) throw Error();
      sending = true;
      const { result } = await publishInitialSpacesPolicy(request, proof);
      const expectedRevision = (projection.starter_policy?.policy_revision ?? 0) + 1;
      const fresh = await loadWorkspace({ silent: true });
      if (!fresh || result.community_id !== community || result.state !== "PUBLISHED" ||
          !result.policy_id || result.policy_revision !== expectedRevision ||
          fresh.starter_policy?.policy_id !== result.policy_id ||
          fresh.starter_policy.policy_revision !== expectedRevision ||
          fresh.community_version !== token + 1 ||
          [result.initial_space_ids, fresh.starter_policy.initial_space_ids].some(ids =>
            ids.length !== initialSpaceIds.length || ids.some((id, i) => id !== initialSpaceIds[i]))) {
        setPolicyError(locale === "ru" ? "Публикация не подтверждена. Обновите список." :
          "Publication not confirmed. Refresh the list.");
        return;
      }
      setPolicyFeedback(copy.policyFeedback.published);
      announce(copy.announcements.policyPublished);
    } catch (err) {
      if (!live()) return;
      if (!sending) {
        setPolicyError(locale === "ru" ? "Подтверждение не получено. Проверьте устройство и права, затем повторите выбор."
          : "Confirmation failed. Check your device and permissions, then review again.");
        await loadWorkspace({ silent: true });
      } else if (isApiError(err)) {
        if (["STEP_UP_REQUIRED", "STEP_UP_EXPIRED", "CHALLENGE_EXPIRED"].includes(err.code)) {
          setPolicyError(locale === "ru" ? "Повторите подтверждение публикации." : "Confirm publication again.");
        } else if (err.code === "INVALID_STATE") {
          setPolicyError(copy.policyFeedback.forumTopicBlocked);
        } else if (err.httpStatus === 403) {
          setPolicyError(translateErrorCode(err.code));
          await loadWorkspace({ silent: true });
        } else if (err.code === "VERSION_CONFLICT") {
          setPolicyError(copy.policyFeedback.versionConflict);
          await loadWorkspace({ silent: true });
        } else {
          setPolicyError(translateErrorCode(err.code));
        }
      } else {
        setPolicyError(copy.errors.genericActionError);
      }
    } finally {
      if (pending) review(undefined);
      publishing.current = false;
      setPolicyBusy(false);
    }
  };

  const filterCount = [requestedOnly, kindFilter !== "ALL", searchQuery.trim()].filter(Boolean).length;
  const isFiltered = filterCount > 0;
  const pinnedStarter = projection?.pinned_starter ?? projection?.pinned_admission ?? null;

  return (
    <section
      className="spaces-workspace s4-panel stack-md"
      data-testid="spaces-view"
      data-s3-surface=""
      aria-label={copy.title}
      style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
    >
      {/* Header */}
      <header className="card stack-sm" style={{ minWidth: 0, boxSizing: "border-box" }}>
        <div className="row-between row-wrap" style={{ gap: "10px", minWidth: 0 }}>
          <div className="stack-xs" style={{ minWidth: 0 }}>
            <R3Title title={copy.title} help={locale === "ru" ? "Проверьте статус доступа перед подачей заявки. Доступ в проекте и участие в группе учитываются отдельно." : "Check access before requesting it. Project access and group membership are tracked separately."} />
            <p className="text-sm text-muted" style={{ margin: 0 }}>
              {copy.subtitle}
            </p>
          </div>

          <div className="row-wrap" style={{ gap: "8px" }}>
            {onGoOnboarding && (
              <button
                type="button"
                className="btn btn-secondary touch-target"
                data-testid="spaces-go-onboarding-btn"
                onClick={onGoOnboarding}
                style={{ minHeight: "44px" }}
              >
                {copy.goOnboardingBtn}
              </button>
            )}
            {onGoQueue && (
              <button
                type="button"
                className="btn btn-secondary touch-target"
                data-testid="spaces-go-queue-btn"
                onClick={onGoQueue}
                style={{ minHeight: "44px" }}
              >
                {copy.goQueueBtn}
              </button>
            )}
            <button
              type="button"
              className="btn btn-secondary touch-target"
              data-testid="spaces-refresh-btn"
              disabled={phase === "LOADING" || savingInterests || requestingResourceId !== null}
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

      {/* Offline limited banner */}
      {isOffline && (
        <OfflineLimitedBanner
          scopeLabel={communityId}
          onRetry={() => {
            void loadWorkspace();
          }}
          testId="spaces-offline-banner"
        />
      )}

      {/* Loading / Forbidden / Error */}
      {phase === "LOADING" && (
        <LoadingState
          message={copy.loadingMessage}
          testId="spaces-loading-state"
        />
      )}

      {phase === "FORBIDDEN" && (
        <ErrorState
          code="FORBIDDEN"
          message={copy.forbiddenTitle}
          detail={copy.forbiddenBody}
          correlationId={loadError?.correlation_id ?? null}
          retryable={false}
          testId="spaces-forbidden-state"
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
          testId="spaces-error-state"
        />
      )}

      {/* Ready content */}
      {(phase === "READY" || (phase === "OFFLINE_LIMITED" && projection !== null)) &&
        projection !== null && (
          <div className="spaces-layout stack-md" style={{ minWidth: 0, maxWidth: "100%" }}>
            {canEditInterests && !editingInterests && <button type="button" className="r4-secondary"
              onClick={() => editInterests(true)}>{locale === "ru" ? "Изменить интересы" : "Edit interests"}</button>}
            <div hidden={canEditInterests && editingInterests}>
            {/* Active moderation sanction warning */}
            {projection.has_blocking_sanction && (
              <div
                className="card state-panel state-panel--danger stack-xs"
                data-testid="spaces-sanction-banner"
                role="alert"
                style={{
                  minWidth: 0,
                  boxSizing: "border-box",
                  border: "1px solid var(--danger, #B91C1C)",
                }}
              >
                <p style={{ margin: 0, fontWeight: 700 }}>{copy.sanctionBannerTitle}</p>
                <p className="text-sm" style={{ margin: 0 }}>
                  {copy.sanctionBannerBody}
                </p>
              </div>
            )}

            {/* Pinned starter admission summary */}
            {pinnedStarter && (
              <div
                className="card card-subtle stack-xs"
                data-testid="spaces-pinned-starter"
                style={{ minWidth: 0, boxSizing: "border-box" }}
              >
                <div className="row-between row-wrap" style={{ gap: "8px" }}>
                  <strong className="text-sm">{copy.pinnedStarterTitle}</strong>
                  <StatusBadge
                    tone="info"
                    label={`${copy.pinnedStarterRevisionPrefix} #${pinnedStarter.policy_revision}`}
                  />
                </div>
                <p className="text-xs text-muted" style={{ margin: 0, overflowWrap: "anywhere" }}>
                  {copy.pinnedStarterSpacesLabel}:{" "}
                  {pinnedStarter.granted_resource_ids.map(id =>
                    projection.spaces.find(space => space.resource_id === id)?.name ?? "—"
                  ).join(", ") || "—"}
                </p>
              </div>
            )}

            </div>
            {canEditInterests && editingInterests && (
            <div data-r4-level="interests">
            <button type="button" data-r4-back className="r4-back" onClick={() => editInterests(false)}>
              {locale === "ru" ? "К пространствам" : "Back to spaces"}</button>
            <section
              className="card spaces-interests-card stack-sm"
              data-testid="spaces-interests-section"
              aria-label={copy.interests.sectionTitle}
              style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
            >
              <div className="row-between row-wrap" style={{ gap: "8px", minWidth: 0 }}>
                <div className="stack-xs" style={{ minWidth: 0 }}>
                  <h2 style={{ margin: 0, fontSize: "1rem" }}>{copy.interests.sectionTitle}</h2>
                  <p className="text-sm text-muted" style={{ margin: 0 }}>
                    {copy.interests.subtitle}{" "}
                    {locale === "ru" ? "Выбор интересов не даёт доступа к пространствам." :
                      "Selecting interests does not grant access to spaces."}
                  </p>
                </div>
                <span className="text-xs text-muted">
                  {copy.interests.selectedCountLabel}: {draftInterests.length}/{MAX_INTEREST_TAGS} ·{" "}
                  {copy.interests.versionLabel}: v{projection.member_interests.version}
                </span>
              </div>

              {availableTags.length === 0 ? (
                <p className="text-sm text-muted" style={{ margin: 0 }}>
                  {copy.interests.emptyTags}
                </p>
              ) : (
                <div
                  className="row-wrap spaces-interest-pills"
                  style={{ gap: "8px", minWidth: 0 }}
                >
                  {availableTags.map((tag) => {
                    const selected = draftInterests.includes(tag);
                    return (
                      <button
                        key={tag}
                        type="button"
                        className={
                          selected
                            ? "btn btn-primary touch-target"
                            : "btn btn-secondary touch-target"
                        }
                        data-testid={`interest-tag-${tag}`}
                        aria-pressed={selected}
                        disabled={interestsBusy || (!selected && draftInterests.length >= MAX_INTEREST_TAGS)}
                        onClick={() => handleToggleInterest(tag)}
                        style={{ minHeight: "44px" }}
                      >
                        {formatInterestTagLabel(tag, copy)}
                      </button>
                    );
                  })}
                </div>
              )}

              <div className="row-wrap" style={{ gap: "10px", alignItems: "center" }}>
                <button
                  type="button"
                  className="btn btn-primary touch-target"
                  data-testid="interests-save-btn"
                  disabled={!canSaveInterests}
                  onClick={() => {
                    void handleSaveInterests();
                  }}
                  style={{ minHeight: "44px" }}
                >
                  {savingInterests ? copy.interests.savingBtn : copy.interests.saveBtn}
                </button>
                {isOffline && (
                  <span className="text-xs text-muted">{copy.errors.offlineReadOnly}</span>
                )}
              </div>

              {interestsFeedback && (
                <div
                  className="state-panel state-panel--ok"
                  data-testid="interests-save-feedback"
                  role="status"
                  aria-live="polite"
                  style={{
                    padding: "10px 12px",
                    borderRadius: "8px",
                    border: "1px solid var(--success, #15803D)",
                  }}
                >
                  <p className="text-sm" style={{ margin: 0, fontWeight: 600 }}>
                    {interestsFeedback}
                  </p>
                </div>
              )}

              {interestsError && (
                <div
                  className="state-panel state-panel--danger"
                  data-testid="interests-save-error"
                  role="alert"
                  style={{
                    padding: "10px 12px",
                    borderRadius: "8px",
                    border: "1px solid var(--danger, #B91C1C)",
                  }}
                >
                  <p className="text-sm" style={{ margin: 0, fontWeight: 600 }}>
                    {interestsError}
                  </p>
                </div>
              )}
            </section>
            </div>
            )}

            <div hidden={canEditInterests && editingInterests}>
            <button type="button" className="r4-secondary" aria-pressed={requestedOnly}
              onClick={() => showRequested(!requestedOnly)}>
              {locale === "ru" ? "Мои запросы" : "My requests"} · {projection.pending_access_requests.filter(r => r.state === "PENDING").length}
            </button>
            {/* Filters + Catalog */}
            <section
              className="card spaces-catalog-card stack-sm"
              aria-label={copy.catalog.sectionTitle}
              style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
            >
              <div className="row-between row-wrap" style={{ gap: "8px" }}>
                <h2 style={{ margin: 0, fontSize: "1.05rem" }}>{copy.catalog.sectionTitle}</h2>
                {isFiltered && (
                  <button
                    type="button"
                    className="btn btn-ghost touch-target"
                    data-testid="spaces-reset-filters-btn"
                    onClick={() => {
                      setKindFilter("ALL"); showRequested(false);
                      setSearchQuery("");
                    }}
                    style={{ minHeight: "44px" }}
                  >
                    {copy.filters.resetBtn}
                  </button>
                )}
              </div>

              {phase === "READY" && activeTenantId.startsWith("ft-project-") && projection.permitted_actions.includes("access.manage") && (
                <CreateInternalSpace project={activeTenantId} community={community} ru={locale === "ru"}
                  reload={async (id, signal) => {
                    const updated = await loadWorkspace({ silent: true, signal });
                    return updated?.spaces.some(space => space.resource_id === id) === true;
                  }} />
              )}

              <details className="r4-section">
                <summary>{locale === "ru" ? "Поиск и фильтры" : "Search and filters"}{isFiltered && ` · ${filterCount}`}</summary>
              <div
                className="spaces-filters-grid"
                style={{
                  display: "grid",
                  gridTemplateColumns: "repeat(auto-fit, minmax(min(220px, 100%), 1fr))",
                  gap: "12px",
                  minWidth: 0,
                }}
              >
                <div className="stack-xs" style={{ minWidth: 0 }}>
                  <label className="field-label" htmlFor="spaces-kind-filter-select">
                    {copy.filters.kindLabel}
                  </label>
                  <select
                    id="spaces-kind-filter-select"
                    className="field-select"
                    data-testid="spaces-kind-filter"
                    value={kindFilter}
                    onChange={(e) => setKindFilter(e.target.value as KindFilterValue)}
                    style={{
                      width: "100%",
                      maxWidth: "100%",
                      minHeight: "44px",
                      boxSizing: "border-box",
                    }}
                  >
                    <option value="ALL">{copy.filters.kinds.ALL}</option>
                    <option value="APP_SECTION">{copy.filters.kinds.APP_SECTION}</option>
                    <option value="PRIVATE_CHAT">{copy.filters.kinds.PRIVATE_CHAT}</option>
                    <option value="CHANNEL">{copy.filters.kinds.CHANNEL}</option>
                    <option value="FORUM_TOPIC">{copy.filters.kinds.FORUM_TOPIC}</option>
                  </select>
                </div>

                <div className="stack-xs" style={{ minWidth: 0 }}>
                  <label className="field-label" htmlFor="spaces-search-field">
                    {copy.filters.searchLabel}
                  </label>
                  <input
                    id="spaces-search-field"
                    type="search"
                    className="field-input"
                    data-testid="spaces-search-input"
                    value={searchQuery}
                    placeholder={copy.filters.searchPlaceholder}
                    onChange={(e) => setSearchQuery(e.target.value)}
                    style={{
                      width: "100%",
                      maxWidth: "100%",
                      minHeight: "44px",
                      boxSizing: "border-box",
                    }}
                  />
                </div>
              </div>

              </details>
              {/* Additional request feedback banners */}
              {requestFeedback && (
                <div
                  className="state-panel state-panel--ok stack-xs"
                  data-testid="spaces-request-feedback"
                  role="status"
                  aria-live="polite"
                  style={{
                    padding: "12px",
                    borderRadius: "10px",
                    border: "1px solid var(--success, #15803D)",
                  }}
                >
                  <p className="text-sm" style={{ margin: 0, fontWeight: 600 }}>
                    {requestFeedback}
                  </p>
                  <div className="row-wrap" style={{ gap: "8px" }}>
                    {onGoQueue && (
                      <button
                        type="button"
                        className="btn btn-secondary touch-target"
                        data-testid="spaces-feedback-go-queue"
                        onClick={onGoQueue}
                        style={{ minHeight: "44px" }}
                      >
                        {copy.catalog.openQueueLink}
                      </button>
                    )}
                    {onGoOnboarding && (
                      <button
                        type="button"
                        className="btn btn-secondary touch-target"
                        data-testid="spaces-feedback-go-onboarding"
                        onClick={onGoOnboarding}
                        style={{ minHeight: "44px" }}
                      >
                        {copy.catalog.openOnboardingLink}
                      </button>
                    )}
                  </div>
                </div>
              )}

              {requestError && (
                <div
                  className="state-panel state-panel--danger"
                  data-testid="spaces-request-error"
                  role="alert"
                  style={{
                    padding: "12px",
                    borderRadius: "10px",
                    border: "1px solid var(--danger, #B91C1C)",
                  }}
                >
                  <p className="text-sm" style={{ margin: 0, fontWeight: 600 }}>
                    {requestError}
                  </p>
                </div>
              )}

              {/* Catalog list */}
              {visibleSpaces.length === 0 ? (
                <EmptyState
                  title={copy.catalog.emptyTitle}
                  message={
                    isFiltered ? copy.catalog.emptyFilteredBody : copy.catalog.emptyAllBody
                  }
                  actionLabel={isFiltered ? copy.filters.resetBtn : undefined}
                  onAction={
                    isFiltered
                      ? () => {
                          setKindFilter("ALL"); showRequested(false);
                          setSearchQuery("");
                        }
                      : undefined
                  }
                  testId="spaces-empty-state"
                />
              ) : (
                <div
                  className="spaces-grid s3-register"
                  data-testid="spaces-catalog-grid"
                  style={{
                    display: "grid",
                    gridTemplateColumns: "minmax(0,1fr)",
                    gap: 0,
                    minWidth: 0,
                    maxWidth: "100%",
                  }}
                >
                  {visibleSpaces.map((space) => {
                    const isTopic = space.navigation_only || space.kind === "FORUM_TOPIC";
                    const parentName = isTopic && space.parent_resource_id
                      ? projection.spaces.find(item => item.resource_id === space.parent_resource_id)?.name
                      : undefined;
                    const displayGrantState: SpaceCatalogGrantState =
                      space.effective_grant_state ?? space.grant_state;
                    const observation = tracksMembership(space.kind) && space.effective_grant_id &&
                      displayGrantState === "GRANTED" && space.observation_state !== "UNKNOWN"
                      ? projection.grants?.find(g => g.grant_id === space.effective_grant_id &&
                        g.state === "GRANTED" && g.tenant_id === activeTenantId && g.community_id === community &&
                        g.subject_id === subjectId && g.resource_id === space.resource_id &&
                        g.observation_state === space.observation_state) : undefined;
                    const observedAt = Date.parse(observation?.observed_at ?? "");
                    const action = accessAction(space);
                    const isRequestingThis = requestingResourceId === space.resource_id;

                    return (
                      <article
                        key={space.resource_id}
                        className="card-subtle spaces-item-card stack-xs"
                        data-testid={`space-card-${space.resource_id}`}
                        style={{
                          padding: "12px",
                          minWidth: 0,
                          maxWidth: "100%",
                          boxSizing: "border-box",
                        }}
                      >
                        <div className="row-between row-wrap" style={{ gap: "6px", minWidth: 0 }}>
                          <h3
                            style={{
                              margin: 0,
                              fontSize: "1rem",
                              overflowWrap: "anywhere",
                            }}
                          >
                            {space.name}
                          </h3>
                          <StatusBadge
                            tone={kindBadgeTone(space.kind)}
                            label={formatSpaceKindLabel(space.kind, copy)}
                          />
                        </div>

                        {space.description && (
                          <p
                            className="text-sm text-muted"
                            style={{ margin: 0, overflowWrap: "anywhere" }}
                          >
                            {space.description}
                          </p>
                        )}

                        {!isTopic && (
                          <div className="stack-xs">
                            <strong className="text-sm">{copy.catalog.grantStateLabel}</strong>
                            <div className="row-wrap" style={{ gap: "6px" }}>
                              <StatusBadge
                                tone={grantStateTone(displayGrantState)}
                                label={copy.catalog.grantStates[displayGrantState]}
                                testId={`space-grant-state-${space.resource_id}`}
                              />
                            </div>
                          </div>
                        )}

                        <details className="r4-section">
                          <summary>{locale === "ru" ? "Источник и участие" : "Source and membership"}</summary>
                        {/* Starter / Recommended badges */}
                        <div className="row-wrap" style={{ gap: "6px" }}>
                          {space.starter_included && (
                            <StatusBadge
                              tone="info"
                              label={copy.catalog.starterBadge}
                              testId={`space-starter-badge-${space.resource_id}`}
                            />
                          )}
                          {!space.starter_included && !space.navigation_only && space.kind !== "FORUM_TOPIC" && (
                            <StatusBadge tone="neutral" label={locale === "ru" ? "Дополнительное" : "Additional"} />
                          )}
                          {space.recommended && (
                            <StatusBadge
                              tone="ok"
                              label={copy.catalog.recommendedBadge}
                              testId={`space-recommended-badge-${space.resource_id}`}
                            />
                          )}
                        </div>

                        {/* Interest tags */}
                        {space.interest_tags.length > 0 && (
                          <div className="row-wrap" style={{ gap: "6px" }}>
                            {space.interest_tags.map((tag) => (
                              <span
                                key={tag}
                                className="status-badge status-badge--neutral"
                                style={{ fontSize: "0.75rem" }}
                              >
                                #{formatInterestTagLabel(tag, copy)}
                              </span>
                            ))}
                          </div>
                        )}

                            {tracksMembership(space.kind) && (
                              <div className="stack-xs">
                                <strong>{locale === "ru" ? "Автоматические сведения Telegram" : "Automatic Telegram observation"}</strong>
                                <StatusBadge
                                  tone={observationTone(space.observation_state)}
                                  label={copy.catalog.observationStates[space.observation_state]}
                                  testId={`space-observation-state-${space.resource_id}`}
                                />
                                <small>{Number.isFinite(observedAt) && observedAt <= Date.now()
                                  ? <>{locale === "ru" ? "Время наблюдения в записи доступа" : "Observation time on the grant"} · {" "}
                                    <time dateTime={observation?.observed_at ?? undefined}>{new Date(observedAt).toLocaleString(locale)}</time></>
                                  : locale === "ru" ? "Время наблюдения неизвестно." : "Observation time unknown."}</small>
                                <small>{locale === "ru" ? "Сведения могут запаздывать. Выдача доступа сама по себе не подтверждает участие."
                                  : "Observations may lag. A grant alone does not confirm membership."}</small>
                              </div>
                            )}
                        </details>
                        {/* ForumTopic navigation-only panel (NEVER private ACL / NEVER grantable) */}
                        {isTopic && (
                          <div
                            className="card stack-xs"
                            data-testid={`space-topic-nav-${space.resource_id}`}
                            style={{
                              padding: "10px",
                              borderRadius: "8px",
                              border: "1px dashed var(--warning, #B45309)",
                              minWidth: 0,
                              boxSizing: "border-box",
                            }}
                          >
                            <strong className="text-xs">{copy.catalog.topicNavTitle}</strong>
                            <p className="text-xs text-muted" style={{ margin: 0 }}>
                              {copy.catalog.topicNavNotice}
                            </p>
                            {parentName && (
                              <p className="text-xs text-muted" style={{ margin: 0, overflowWrap: "anywhere" }}>
                                {copy.catalog.topicParentLabel}: {parentName}
                              </p>
                            )}
                            {space.topic_link && /^https:\/\/t\.me\//i.test(space.topic_link) && (
                              <a href={space.topic_link} target="_blank" rel="noopener noreferrer">
                                {copy.catalog.topicLinkLabel}
                              </a>
                            )}
                          </div>
                        )}

                        {/* Request additional space button (strictly eligible non-topic non-granted spaces only) */}
                        {action && (
                          <div style={{ paddingTop: "4px" }}>
                            <button
                              type="button"
                              className="btn btn-primary touch-target"
                              data-testid={`space-${action === "request" ? "request" : "cancel"}-btn-${space.resource_id}`}
                              disabled={isOffline || savingInterests || requestingResourceId !== null}
                              onClick={() => {
                                void handleAccess(space);
                              }}
                              style={{ minHeight: "44px" }}
                            >
                              {isRequestingThis
                                ? copy.catalog.requestingBtn
                                : action === "request" ? copy.catalog.requestBtn
                                : locale === "ru" ? "Отменить запрос" : "Cancel request"}
                              {!isRequestingThis && <> · <bdi>{space.name}</bdi></>}
                            </button>
                          </div>
                        )}
                      </article>
                    );
                  })}
                </div>
              )}
            </section>

            {/* Management Panels (Starter Policy + Grants Lifecycle) */}
            {(showPolicyPanel || showGrantsPanel) && (
              <div
                className="spaces-admin-grid"
                style={{
                  display: "grid",
                  gridTemplateColumns: "repeat(auto-fit, minmax(min(280px, 100%), 1fr))",
                  gap: "16px",
                  alignItems: "start",
                  minWidth: 0,
                  maxWidth: "100%",
                }}
              >
                {showPolicyPanel && (
                  <div className="stack-sm" style={{ minWidth: 0 }}>
                  <p>{locale === "ru"
                    ? "Отметьте стартовые пространства для новых участников. Остальные пространства доступны по отдельной заявке при соблюдении условий доступа. Темы форума служат только для навигации."
                    : "Select starter spaces for new members. Other eligible spaces require a separate request. Forum topics are for navigation only."}</p>
                  {publishRight && !isOffline && !canPublishPolicy && <p role="alert">
                    {locale === "ru" ? "Версия сообщества недоступна. Обновите список." : "Community version unavailable. Refresh the list."}
                  </p>}
                  <InitialSpacesPolicyPanel
                    key={JSON.stringify([token, canPublishPolicy, projection.starter_policy?.policy_id])}
                    locale={locale}
                    communityId={communityId}
                    activePolicy={activePolicySummary}
                    policies={policyHistorySummaries}
                    spaces={policySpaceOptions}
                    canPublish={canPublishPolicy && !isOffline}
                    busy={policyBusy}
                    feedback={policyFeedback}
                    error={policyError}
                    review={pending ? { enrolling: pending.challenge.enrolling,
                      version: pending.request.expected_version, ids: pending.request.input.initial_space_ids } : null}
                    onCancel={() => review(undefined)}
                    onPublish={handlePublishPolicy}
                  />
                  </div>
                )}

                {showGrantsPanel && (
                  <SpaceAssignments projection={projection} ru={locale === "ru"}
                    disabled={phase !== "READY"} reload={() => loadWorkspace({ silent: true })} />
                )}
              </div>
            )}
            </div>
          </div>
        )}
    </section>
  );
}

export default SpacesView;

type AssignmentAction =
  | { kind: "grant"; row: { resource_id: string; subject_id: string } }
  | { kind: "approve" | "decline"; row: AdditionalReview }
  | { kind: "revoke" | "expire"; row: SpaceAssignment };

function SpaceAssignments({ projection, ru, disabled, reload }: {
  projection: SpacesProjectionResult;
  ru: boolean;
  disabled: boolean;
  reload: () => Promise<SpacesProjectionResult | undefined>;
}) {
  const [query, search] = useState("");
  const [resource, choose] = useState("");
  const [number, identify] = useState("");
  const [reason, explain] = useState("");
  const [busy, wait] = useState(false);
  const [notice, report] = useState("");
  const running = useRef(false);
  const tenantId = projection.tenant_id;
  const manage = projection.permitted_actions.includes("access.manage");
  const grants = projection.permitted_actions.includes("grant.read") ? projection.active_assignments : null;
  const reviews = projection.additional_reviews;
  const spaces = projection.spaces.filter(s => !s.navigation_only && s.kind !== "FORUM_TOPIC");
  const findSpace = (id: string) => spaces.find(s => s.resource_id === id);
  const name = (id: string) => findSpace(id)?.name;
  const matches = (row: {resource_id:string}) => (name(row.resource_id) ?? "").toLowerCase().includes(query.toLowerCase().trim());
  const person = (id: string) => /^subj-tg-[1-9]\d*$/.test(id) ? "Telegram № " + id.slice(8) : id;
  const labels = {
    grant: ru ? "Выдать доступ" : "Grant access",
    approve: ru ? "Одобрить заявку" : "Approve request",
    decline: ru ? "Отказать" : "Decline",
    revoke: ru ? "Отозвать доступ" : "Revoke access",
    expire: ru ? "Завершить срок" : "Expire access",
  };
  const blocked = disabled || busy || !reason.trim();
  const uncertain = ru ? "Результат не подтверждён. Обновите данные перед повтором."
    : "Result unconfirmed. Refresh before retrying.";
  async function act(action: AssignmentAction) {
    const { resource_id, subject_id } = action.row;
    const title = name(resource_id);
    if (!title || !subject_id || running.current || blocked) return;
    if (action.kind !== "grant" && (!Number.isSafeInteger(action.row.version) || action.row.version < 1)) return;
    const why = reason.trim();
    if (!window.confirm([labels[action.kind], title, person(subject_id), why].join("\n"))) return;
    running.current = true;
    wait(true);
    report("");
    let message = uncertain;
    try {
      if (action.kind === "approve" || action.kind === "decline") {
        const row = action.row;
        if (!reviews?.includes(row)) return;
        const decision = action.kind === "approve" ? "APPROVE" : "DECLINE";
        const { result } = await decideAccessRequest({ tenantId, resourceId: resource_id,
          requestId: row.request_id, expectedVersion: row.version, decision, reason: why });
        if (result.request_id !== row.request_id || result.version !== row.version + 1 ||
            result.decision !== decision) throw Error();
        message = decision === "APPROVE"
          ? (ru ? "Заявка одобрена. Проверьте выдачу в действующих назначениях."
            : "Request approved. Check active assignments for the grant.")
          : (ru ? "Заявка отклонена." : "Request declined.");
      } else if (action.kind === "grant" && manage) {
        const { result } = await grantSpaceAccess(tenantId, resource_id, subject_id, why);
        if (!result.grant_id || result.state !== "GRANTED" || result.version !== 1) throw Error();
        message = ru ? "Доступ назначен в проекте." : "Project access granted.";
      } else if ((action.kind === "revoke" || action.kind === "expire") && manage) {
        const row = action.row;
        if (!grants?.includes(row)) return;
        const revoke = action.kind === "revoke";
        const { result } = await (revoke ? revokeSpaceAccess : expireSpaceAccess)(
          tenantId, row.grant_id, row.version, why, undefined, undefined, row);
        if (result.grant_id !== row.grant_id || result.version !== row.version + 1 ||
            result.state !== (revoke ? "REVOKED" : "EXPIRED")) throw Error();
        message = revoke ? (ru ? "Назначение отозвано." : "Assignment revoked.")
          : (ru ? "Срок назначения завершён." : "Assignment expired.");
      }
      explain("");
      identify("");
    } catch (err) {
      if (isApiError(err) && err.code === "VERSION_CONFLICT") {
        message = ru ? "Данные изменились. Проверьте актуальный список." : "Data changed. Review the updated list.";
      } else if (isApiError(err) && err.httpStatus === 403) {
        message = ru ? "Недостаточно прав." : "Permission denied.";
      }
    } finally {
      const current = await reload();
      report(current ? message : uncertain);
      running.current = false;
      wait(false);
    }
  }
  const button = (action: AssignmentAction) => (
    <button type="button" className="btn touch-target" disabled={blocked || !name(action.row.resource_id)}
      onClick={() => void act(action)}>{labels[action.kind]}</button>
  );
  return <section className="card stack-sm" style={{ minWidth: 0, overflowWrap: "anywhere" }}>
    <h2>{ru ? "Доступ к пространствам" : "Space access"}</h2>
    <p>{ru ? "Назначение в проекте не подтверждает участие в Telegram."
      : "A project assignment does not confirm Telegram membership."}</p>
    {notice && <p role="status">{notice}</p>}
    {(manage || !!reviews?.length) && <label className="stack-xs">
      {ru ? "Причина действия" : "Reason for action"}
      <input className="input" disabled={busy || disabled} value={reason} maxLength={256}
        onChange={e => explain(e.target.value)} />
    </label>}
    {manage && <details className="s3-grant">
      <summary>{ru ? "Назначить доступ" : "Grant access"}</summary>
      <label>{ru ? "Пространство" : "Space"}
        <select className="input" value={resource} disabled={busy || disabled} onChange={e => choose(e.target.value)}>
          <option value="">{ru ? "Выберите пространство" : "Select space"}</option>
          {spaces.map(s => <option key={s.resource_id} value={s.resource_id}>{s.name}</option>)}
        </select>
      </label>
      <label>{ru ? "Номер пользователя Telegram" : "Telegram user ID"}
        <input className="input" inputMode="numeric" value={number} disabled={busy || disabled}
          onChange={e => identify(e.target.value.trim())} />
      </label>
      <button className="btn btn-primary" type="button" disabled={blocked || !name(resource) || !/^[1-9]\d{0,18}$/.test(number)}
        onClick={() => void act({ kind: "grant", row: { resource_id: resource, subject_id: "subj-tg-" + number } })}>
        {labels.grant}
      </button>
    </details>}
    {(reviews || grants) && <div className="s4-controls">
      <input type="search" className="field-input" autoComplete="off" disabled={busy}
        value={query} onChange={e => search(e.target.value)}
        aria-label={ru ? "Поиск по пространству" : "Filter by space"}
        placeholder={ru ? "Пространство в заявках и назначениях" : "Space in requests and assignments"} />
      {query && <button type="button" disabled={busy} onClick={() => search("")}>{ru ? "Очистить" : "Clear"}</button>}
    </div>}
    {reviews && <>
      <h3>{ru ? "Заявки на дополнительный доступ" : "Additional requests"} · {reviews.filter(matches).length} / {reviews.length}</h3>
      {reviews.length > 0 && !reviews.some(matches) && <p role="status">{ru ? "Заявок по запросу нет" : "No matching requests"}</p>}
      <div className="s3-register">{reviews.filter(matches).map(row => <article className="s4-item" key={row.request_id}>
        <strong>{name(row.resource_id)} · {person(row.subject_id)}</strong>
        <div>{button({ kind: "approve", row })}{button({ kind: "decline", row })}</div>
      </article>)}</div>
    </>}
    {grants && <>
      <h3>{ru ? "Действующие назначения" : "Active assignments"} · {grants.filter(matches).length} / {grants.length}</h3>
      {grants.length > 0 && !grants.some(matches) && <p role="status">{ru ? "Назначений по запросу нет" : "No matching assignments"}</p>}
      <div className="s3-register">{grants.filter(matches).map(row => <article className="s4-item" key={row.grant_id}>
        <strong>{name(row.resource_id)} · {person(row.subject_id)}</strong>
        {tracksMembership(findSpace(row.resource_id)?.kind) &&
          <p>{SPACES_COPY[ru ? "ru" : "en"].catalog.observationStates[row.observation_state]}</p>}
        {manage && <div>{button({ kind: "revoke", row })}{button({ kind: "expire", row })}</div>}
      </article>)}</div>
    </>}
  </section>;
}
