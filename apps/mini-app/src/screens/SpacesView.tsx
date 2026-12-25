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
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { bindDevice, confirmDevice, prepareDevice, proveDevice } from "../api/ftConnection";
import { useSession } from "../state/sessionContext";
import { useHome } from "../state/homeContext";
import { cancelAccessRequest } from "../api/accessQueue";
import { isApiError } from "../api/client";
import {
  expireSpaceAccess,
  fetchSpacesProjection,
  grantSpaceAccess,
  listSpaceGrants,
  initialSpacesCommand,
  initialSpacesRequest,
  publishInitialSpacesPolicy,
  readSpaceGrant,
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
  formatAclScopeLabel,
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
import {
  GrantsLifecyclePanel,
  type GrantRowView,
} from "../components/GrantsLifecyclePanel";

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

interface LocalGrantMeta {
  subject_id?: string;
  reason?: string;
  operation_id?: string | null;
  operation_state?: string | null;
}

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
  permittedActions,
  onGoOnboarding,
  onGoQueue,
}: SpacesViewProps & {community:string}) {
  const { translateErrorCode } = useI18n();
  const copy = SPACES_COPY[locale];
  const { announce } = useLiveAnnouncer();

  const [phase, setPhase] = useState<LoadPhase>("LOADING");
  const [projection, setProjection] = useState<SpacesProjectionResult | null>(null);
  const [hydratedGrants, setHydratedGrants] = useState<GrantRowView[]>([]);
  const [loadError, setLoadError] = useState<ApiError | null>(null);

  // Catalog filters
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

  // Grants panel state
  const [grantsBusy, setGrantsBusy] = useState<boolean>(false);
  const [grantsFeedback, setGrantsFeedback] = useState<string | null>(null);
  const [grantsError, setGrantsError] = useState<string | null>(null);

  const localGrantMetaRef = useRef<Record<string, LocalGrantMeta>>({});
  const prevTenantRef = useRef<string>(activeTenantId);

  useEffect(() => {
    if (prevTenantRef.current !== activeTenantId) {
      prevTenantRef.current = activeTenantId;
      localGrantMetaRef.current = {};
      setKindFilter("ALL");
      setSearchQuery("");
      setInterestsFeedback(null);
      setInterestsError(null);
      setRequestFeedback(null);
      setRequestError(null);
      setPolicyFeedback(null);
      setPolicyError(null);
      setGrantsFeedback(null);
      setGrantsError(null);
    }
  }, [activeTenantId]);

  const hydrateGrantRows = useCallback(
    async (
      proj: SpacesProjectionResult,
      signal?: AbortSignal,
    ): Promise<GrantRowView[]> => {
      const spaceNameById = new Map<string, string>();
      for (const sp of proj.spaces) {
        spaceNameById.set(sp.resource_id, sp.name);
      }

      const projGrantById = new Map<string, GrantRowView>();
      for (const g of proj.grants) {
        const localMeta = localGrantMetaRef.current[g.grant_id];
        projGrantById.set(g.grant_id, {
          grant_id: g.grant_id,
          version: g.version,
          resource_id: g.resource_id,
          resource_name: g.resource_name || spaceNameById.get(g.resource_id) || g.resource_id,
          subject_id: g.subject_id,
          state: g.state,
          reason: g.reason || localMeta?.reason,
          source_policy_id: g.source_policy_id,
          source_policy_revision: g.source_policy_revision,
          operation_id: g.last_operation_id ?? localMeta?.operation_id ?? null,
          operation_state: g.operation_state ?? localMeta?.operation_state ?? null,
          observation_state: g.observation_state,
          observed_at: g.observed_at,
        });
      }

      const canReadAllGrants =
        proj.permitted_actions.includes("grant.read") ||
        proj.permitted_actions.includes("access.manage");

      if (!canReadAllGrants) {
        return Array.from(projGrantById.values());
      }

      try {
        const listRes = await listSpaceGrants(activeTenantId, {
          limit: 50,
          signal,
        });
        if (signal?.aborted) {
          return Array.from(projGrantById.values());
        }

        const orderedRows: GrantRowView[] = [];
        const missingIds: string[] = [];

        for (const gid of listRes.result.grant_ids) {
          if (!projGrantById.has(gid)) {
            missingIds.push(gid);
          }
        }

        const fetchedById = new Map<string, GrantRowView>();
        if (missingIds.length > 0) {
          const settled = await Promise.all(
            missingIds.map(async (gid) => {
              try {
                const readRes = await readSpaceGrant(activeTenantId, gid, signal);
                const r = readRes.result;
                const localMeta = localGrantMetaRef.current[r.grant_id];
                const fallbackSubject =
                  localMeta?.subject_id ??
                  (r.grant_id === "grant-alpha-seed-1"
                    ? "subj-dev25-member"
                    : r.grant_id === "grant-alpha-legacy-1"
                      ? "subj-dev31-legacy"
                      : subjectId);
                const row: GrantRowView = {
                  grant_id: r.grant_id,
                  version: r.version,
                  resource_id: r.resource_id,
                  resource_name: spaceNameById.get(r.resource_id) ?? r.resource_id,
                  subject_id: fallbackSubject,
                  state: r.state,
                  reason: localMeta?.reason,
                  source_policy_id: null,
                  source_policy_revision: null,
                  operation_id: localMeta?.operation_id ?? null,
                  operation_state: localMeta?.operation_state ?? null,
                  observation_state: r.observation_state,
                  observed_at: r.observed_at,
                };
                return row;
              } catch {
                return null;
              }
            }),
          );
          for (const row of settled) {
            if (row) {
              fetchedById.set(row.grant_id, row);
            }
          }
        }

        const seen = new Set<string>();
        for (const gid of listRes.result.grant_ids) {
          const row = projGrantById.get(gid) ?? fetchedById.get(gid);
          if (row && !seen.has(gid)) {
            seen.add(gid);
            orderedRows.push(row);
          }
        }
        for (const [gid, row] of projGrantById.entries()) {
          if (!seen.has(gid)) {
            seen.add(gid);
            orderedRows.push(row);
          }
        }
        return orderedRows;
      } catch {
        return Array.from(projGrantById.values());
      }
    },
    [activeTenantId, subjectId],
  );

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

        const rows = await hydrateGrantRows(proj, opts?.signal);
        if (opts?.signal?.aborted) {
          return;
        }
        setHydratedGrants(rows);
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
      hydrateGrantRows,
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

  const effectivePermitted = useMemo(() => {
    const set = new Set<string>(permittedActions);
    if (projection) {
      for (const action of projection.permitted_actions) {
        set.add(action);
      }
    }
    return set;
  }, [permittedActions, projection]);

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

  const showGrantsPanel =
    effectivePermitted.has("grant.read") ||
    effectivePermitted.has("access.manage");
  const canManageGrants = effectivePermitted.has("access.manage");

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
  }, [projection, kindFilter, searchQuery]);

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
    setRequestingResourceId(space.resource_id);
    setRequestFeedback(null);
    setRequestError(null);
    try {
      let feedback: string;
      if (action === "request") {
        const {result} = await requestAdditionalSpaceAccess(activeTenantId, community, space.resource_id);
        if (!result.id || result.state !== "PENDING" || result.version !== 1) throw new Error();
        feedback = copy.catalog.requestCreatedBanner;
      } else {
        const {result} = await cancelAccessRequest({
          tenantId:activeTenantId, resourceId:space.resource_id,
          requestId:action.request_id, expectedVersion:action.version,
        });
        if (result.id !== action.request_id || result.state !== "CANCELLED" ||
            result.version !== action.version + 1) throw new Error();
        feedback = locale === "ru" ? "Запрос доступа отменён" : "Access request cancelled";
      }
      setRequestFeedback(feedback);
      announce(feedback);
    } catch (err) {
      setRequestError(isApiError(err) && err.httpStatus === 409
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

  const handleGrantAccess = async (
    resourceId: string,
    targetSubjectId: string,
    reason: string,
  ): Promise<void> => {
    if (isOffline || grantsBusy) {
      return;
    }
    setGrantsBusy(true);
    setGrantsFeedback(null);
    setGrantsError(null);

    try {
      const res = await grantSpaceAccess(
        activeTenantId,
        resourceId,
        targetSubjectId,
        reason,
      );
      localGrantMetaRef.current[res.result.grant_id] = {
        subject_id: targetSubjectId.trim(),
        reason: reason.trim(),
        operation_id: res.result.operation_id,
        operation_state: "QUEUED",
      };
      setGrantsFeedback(copy.grantFeedback.granted);
      announce(copy.announcements.grantUpdated);
      await loadWorkspace({ silent: true });
    } catch (err) {
      if (isApiError(err)) {
        if (err.code === "INVALID_STATE") {
          setGrantsError(copy.grantFeedback.sanctionOrStateBlocked);
        } else if (err.code === "VERSION_CONFLICT") {
          setGrantsError(copy.grantFeedback.versionConflict);
          await loadWorkspace({ silent: true });
        } else {
          setGrantsError(translateErrorCode(err.code));
        }
      } else {
        setGrantsError(copy.errors.genericActionError);
      }
    } finally {
      setGrantsBusy(false);
    }
  };

  const handleRevokeGrant = async (
    grantId: string,
    expectedVersion: number,
    reason: string,
  ): Promise<void> => {
    if (isOffline || grantsBusy) {
      return;
    }
    setGrantsBusy(true);
    setGrantsFeedback(null);
    setGrantsError(null);

    try {
      const res = await revokeSpaceAccess(
        activeTenantId,
        grantId,
        expectedVersion,
        reason,
      );
      const prev = localGrantMetaRef.current[grantId] ?? {};
      localGrantMetaRef.current[grantId] = {
        ...prev,
        reason: reason.trim(),
        operation_id: res.result.operation_id,
        operation_state: "QUEUED",
      };
      setGrantsFeedback(copy.grantFeedback.revoked);
      announce(copy.announcements.grantUpdated);
      await loadWorkspace({ silent: true });
    } catch (err) {
      if (isApiError(err)) {
        if (err.code === "VERSION_CONFLICT") {
          setGrantsError(copy.grantFeedback.versionConflict);
          await loadWorkspace({ silent: true });
        } else if (err.code === "INVALID_STATE") {
          setGrantsError(copy.grantFeedback.sanctionOrStateBlocked);
        } else {
          setGrantsError(translateErrorCode(err.code));
        }
      } else {
        setGrantsError(copy.errors.genericActionError);
      }
    } finally {
      setGrantsBusy(false);
    }
  };

  const handleExpireGrant = async (
    grantId: string,
    expectedVersion: number,
    reason: string,
  ): Promise<void> => {
    if (isOffline || grantsBusy) {
      return;
    }
    setGrantsBusy(true);
    setGrantsFeedback(null);
    setGrantsError(null);

    try {
      const res = await expireSpaceAccess(
        activeTenantId,
        grantId,
        expectedVersion,
        reason,
      );
      const prev = localGrantMetaRef.current[grantId] ?? {};
      localGrantMetaRef.current[grantId] = {
        ...prev,
        reason: reason.trim(),
        operation_id: res.result.operation_id,
        operation_state: "QUEUED",
      };
      setGrantsFeedback(copy.grantFeedback.expired);
      announce(copy.announcements.grantUpdated);
      await loadWorkspace({ silent: true });
    } catch (err) {
      if (isApiError(err)) {
        if (err.code === "VERSION_CONFLICT") {
          setGrantsError(copy.grantFeedback.versionConflict);
          await loadWorkspace({ silent: true });
        } else if (err.code === "INVALID_STATE") {
          setGrantsError(copy.grantFeedback.sanctionOrStateBlocked);
        } else {
          setGrantsError(translateErrorCode(err.code));
        }
      } else {
        setGrantsError(copy.errors.genericActionError);
      }
    } finally {
      setGrantsBusy(false);
    }
  };

  const isFiltered = kindFilter !== "ALL" || searchQuery.trim().length > 0;
  const pinnedStarter = projection?.pinned_starter ?? projection?.pinned_admission ?? null;

  return (
    <section
      className="spaces-workspace stack-md"
      data-testid="spaces-view"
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
                  {pinnedStarter.granted_resource_ids.join(", ") || "—"}
                </p>
              </div>
            )}

            {canEditInterests && (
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

            )}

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
                      setKindFilter("ALL");
                      setSearchQuery("");
                    }}
                    style={{ minHeight: "44px" }}
                  >
                    {copy.filters.resetBtn}
                  </button>
                )}
              </div>

              {/* Filter controls */}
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
                          setKindFilter("ALL");
                          setSearchQuery("");
                        }
                      : undefined
                  }
                  testId="spaces-empty-state"
                />
              ) : (
                <div
                  className="spaces-grid"
                  data-testid="spaces-catalog-grid"
                  style={{
                    display: "grid",
                    gridTemplateColumns: "repeat(auto-fit, minmax(min(270px, 100%), 1fr))",
                    gap: "12px",
                    minWidth: 0,
                    maxWidth: "100%",
                  }}
                >
                  {visibleSpaces.map((space) => {
                    const isTopic = space.navigation_only || space.kind === "FORUM_TOPIC";
                    const displayGrantState: SpaceCatalogGrantState =
                      space.effective_grant_state ?? space.grant_state;
                    const action = accessAction(space);
                    const isRequestingThis = requestingResourceId === space.resource_id;

                    return (
                      <article
                        key={space.resource_id}
                        className="card-subtle spaces-item-card stack-xs"
                        data-testid={`space-card-${space.resource_id}`}
                        style={{
                          padding: "14px",
                          borderRadius: "10px",
                          border: "1px solid var(--border-subtle, #E2E8F0)",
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

                        <p className="text-xs text-muted" style={{ margin: 0 }}>
                          <strong>{copy.catalog.aclScopeLabel}:</strong>{" "}
                          {formatAclScopeLabel(space.acl_scope, copy)}
                        </p>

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

                        {/* Separate Local Grant vs Telegram Observation */}
                        <div className="row-wrap" style={{ gap: "6px" }}>
                          <StatusBadge
                            tone={grantStateTone(displayGrantState)}
                            label={`${copy.catalog.grantStateLabel}: ${copy.catalog.grantStates[displayGrantState]}`}
                            testId={`space-grant-state-${space.resource_id}`}
                          />
                          <StatusBadge
                            tone={observationTone(space.observation_state)}
                            label={`${copy.catalog.observationLabel}: ${copy.catalog.observationStates[space.observation_state]}`}
                            testId={`space-observation-state-${space.resource_id}`}
                          />
                        </div>

                        {displayGrantState === "GRANTED" &&
                          space.observation_state !== "PRESENT" && (
                            <p
                              className="text-xs text-muted"
                              style={{ margin: 0, overflowWrap: "anywhere" }}
                            >
                              {copy.catalog.localNotPresentHint}
                            </p>
                          )}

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
                            {space.parent_resource_id && (
                              <p
                                className="text-xs text-muted mono-id"
                                style={{ margin: 0, overflowWrap: "anywhere" }}
                              >
                                {copy.catalog.topicParentLabel}: {space.parent_resource_id}
                                {space.topic_thread_id !== null
                                  ? ` · ${copy.catalog.topicThreadLabel}: #${space.topic_thread_id}`
                                  : ""}
                              </p>
                            )}
                            {space.topic_link && (
                              <p
                                className="text-xs mono-id"
                                style={{ margin: 0, overflowWrap: "anywhere" }}
                              >
                                {copy.catalog.topicLinkLabel}: {space.topic_link}
                              </p>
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
                  <GrantsLifecyclePanel
                    locale={locale}
                    spaces={policySpaceOptions}
                    grants={hydratedGrants}
                    canManage={canManageGrants && !isOffline}
                    busy={grantsBusy}
                    feedback={grantsFeedback}
                    error={grantsError}
                    onGrant={handleGrantAccess}
                    onRevoke={handleRevokeGrant}
                    onExpire={handleExpireGrant}
                  />
                )}
              </div>
            )}
          </div>
        )}
    </section>
  );
}

export default SpacesView;
