/**
 * DEV-36 S3 Voluntary Profile & Global Handle Registry Workspace (`/app/profile`).
 *
 * Server-backed workspace wired to:
 * - `CR-19.portal.projection.v1`
 * - `CR-15.profile.{create,update,publish,lookup,unpublish,delete}.v1`
 * - `CR-16.handle.{availability,claim,release,reissue.review}.v1`
 * - `CR-14.assurance.browser.{start,complete}.v1` -> `establish.v1` (Step-Up for reissue)
 *
 * Demonstrates operational UID independence from profile lifecycle, resets
 * transient banners on locale switch (`ru <-> en`), and stays overflow-safe at 320px.
 */
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { isApiError } from "../api/client";
import {
  checkHandleAvailability,
  claimHandle,
  createProfile,
  deleteProfile,
  fetchPortalProjection,
  lookupProfile,
  mintPortalStepUpProof,
  publishProfile,
  releaseHandle,
  reviewHandleReissue,
  updateProfile,
  withdrawProfile,
  type HandleAvailabilityResult,
  type HandleReissueDecision,
  type PortalProjectionResult,
  type ProfileLookupResult,
} from "../api/portal";
import type { ApiError } from "../api/types";
import { HandleRegistryPanel } from "../components/HandleRegistryPanel";
import { useLiveAnnouncer } from "../components/LiveAnnouncer";
import { ProfilePrivacyPanel } from "../components/ProfilePrivacyPanel";
import {
  ErrorState,
  LoadingState,
  OfflineLimitedBanner,
} from "../components/StateViews";
import { StatusBadge } from "../components/StatusBadge";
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

function normalizeHandleKey(handle: string): string {
  return handle.trim().replace(/^@+/, "").toLowerCase();
}

export function ProfileView(props: PortalScreenProps) {
  const { locale, activeTenantId, subjectId, permittedActions } = props;
  const { translateErrorCode } = useI18n();
  const copy = PORTAL_COPY[locale];
  const { announce } = useLiveAnnouncer();

  const [phase, setPhase] = useState<LoadPhase>("LOADING");
  const [projection, setProjection] = useState<PortalProjectionResult | null>(null);
  const [loadError, setLoadError] = useState<ApiError | null>(null);

  const [lookupResult, setLookupResult] = useState<ProfileLookupResult | null>(null);
  const [availabilityResult, setAvailabilityResult] =
    useState<HandleAvailabilityResult | null>(null);
  const [reissueProofId, setReissueProofId] = useState<string>("");

  const [busy, setBusy] = useState<boolean>(false);
  const [feedback, setFeedback] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const prevTenantRef = useRef<string>(activeTenantId);
  const loadedAnnouncementRef = useRef(copy.announcements.profileLoaded);
  loadedAnnouncementRef.current = copy.announcements.profileLoaded;

  // Clear transient banners on locale switch so RU text never leaks into EN.
  useEffect(() => {
    setFeedback(null);
    setError(null);
  }, [locale]);

  useEffect(() => {
    if (prevTenantRef.current !== activeTenantId) {
      prevTenantRef.current = activeTenantId;
      setLookupResult(null);
      setAvailabilityResult(null);
      setReissueProofId("");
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
        setProjection(env.result);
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

  const canReissue =
    effectivePermitted.has("portal.handle.reissue") ||
    effectivePermitted.has("handle.reissue.review") ||
    effectivePermitted.has("portal.plan.manage") ||
    effectivePermitted.has("tenant.manage");

  const isOffline = phase === "OFFLINE_LIMITED";
  const hasStepUpProof = reissueProofId.trim().length > 0;
  const effectiveSubjectId = projection?.subject_id || subjectId;

  const runAction = useCallback(
    async (
      fn: () => Promise<string>,
      opts?: {
        readonly reloadAfter?: boolean;
        readonly onError?: (err: unknown) => void;
      },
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
        opts?.onError?.(err);
        if (isApiError(err)) {
          if (
            err.code === "STEP_UP_PROOF_ALREADY_CONSUMED" ||
            err.code === "STEP_UP_EXPIRED" ||
            err.code === "CHALLENGE_EXPIRED"
          ) {
            setReissueProofId("");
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

  const handleCreateProfile = useCallback(
    (p: { displayName: string; bio: string }) => {
      void runAction(async () => {
        await createProfile(activeTenantId, {
          displayName: p.displayName,
          bio: p.bio,
          expectedVersion: Math.max(1, projection?.state_version ?? 1),
        });
        setLookupResult(null);
        return copy.profile.profileCreated;
      });
    },
    [activeTenantId, copy.profile.profileCreated, projection, runAction],
  );

  const handleUpdateProfile = useCallback(
    (p: { displayName: string; bio: string }) => {
      void runAction(async () => {
        await updateProfile(activeTenantId, {
          displayName: p.displayName,
          bio: p.bio,
          expectedVersion: Math.max(1, projection?.own_profile?.version ?? 1),
        });
        return copy.profile.profileUpdated;
      });
    },
    [activeTenantId, copy.profile.profileUpdated, projection, runAction],
  );

  const handlePublishProfile = useCallback(
    (p: { publishedFields: readonly string[]; visibility: "COMMUNITY" | "PUBLIC" }) => {
      void runAction(async () => {
        await publishProfile(activeTenantId, {
          publishedFields: p.publishedFields,
          visibility: p.visibility,
          expectedVersion: Math.max(1, projection?.own_profile?.version ?? 1),
        });
        return copy.profile.profilePublished;
      });
    },
    [activeTenantId, copy.profile.profilePublished, projection, runAction],
  );

  const handleLookupProfile = useCallback(
    (
      profileId: string,
      audience: "COMMUNITY" | "PUBLIC",
      expectedGeneration?: number,
    ) => {
      void runAction(
        async () => {
          const res = await lookupProfile(activeTenantId, {
            profileId,
            callerAudience: audience,
            expectedGeneration,
          });
          setLookupResult(res.result);
          return copy.profile.profileLookupOk;
        },
        {
          reloadAfter: false,
          onError: () => {
            setLookupResult(null);
          },
        },
      );
    },
    [activeTenantId, copy.profile.profileLookupOk, runAction],
  );

  const handleWithdrawProfile = useCallback(() => {
    void runAction(async () => {
      await withdrawProfile(activeTenantId, {
        expectedVersion: Math.max(1, projection?.own_profile?.version ?? 1),
      });
      setLookupResult(null);
      return copy.profile.profileWithdrawn;
    });
  }, [activeTenantId, copy.profile.profileWithdrawn, projection, runAction]);

  const handleDeleteProfile = useCallback(
    (reasonCode: string) => {
      void runAction(async () => {
        await deleteProfile(activeTenantId, {
          reasonCode,
          expectedVersion: Math.max(1, projection?.own_profile?.version ?? 1),
        });
        setLookupResult(null);
        return copy.profile.profileDeleted;
      });
    },
    [activeTenantId, copy.profile.profileDeleted, projection, runAction],
  );

  const handleCheckAvailability = useCallback(
    (handle: string) => {
      void runAction(
        async () => {
          const res = await checkHandleAvailability(activeTenantId, handle);
          setAvailabilityResult(res.result);
          return copy.profile.handleChecked;
        },
        {
          reloadAfter: false,
          onError: () => {
            setAvailabilityResult(null);
          },
        },
      );
    },
    [activeTenantId, copy.profile.handleChecked, runAction],
  );

  const handleClaimHandle = useCallback(
    (handle: string) => {
      void runAction(async () => {
        await claimHandle(activeTenantId, {
          handle,
          expectedVersion: Math.max(1, projection?.state_version ?? 1),
        });
        setAvailabilityResult(null);
        return copy.profile.handleClaimed;
      });
    },
    [activeTenantId, copy.profile.handleClaimed, projection, runAction],
  );

  const handleReleaseHandle = useCallback(
    (handle: string, generation: number) => {
      void runAction(async () => {
        const key = normalizeHandleKey(handle);
        const rec = projection?.handle_records.find(
          (h) => normalizeHandleKey(h.normalized_handle) === key,
        );
        await releaseHandle(activeTenantId, {
          handle,
          generation,
          expectedVersion: Math.max(1, rec?.version ?? 1),
        });
        return copy.profile.handleReleased;
      });
    },
    [activeTenantId, copy.profile.handleReleased, projection, runAction],
  );

  const handleMintReissueStepUp = useCallback(
    (reservationId: string) => {
      void runAction(
        async () => {
          const proofId = await mintPortalStepUpProof(
            activeTenantId,
            "CR-16.handle.reissue.review.v1",
            reservationId.trim(),
          );
          setReissueProofId(proofId);
          return copy.profile.handleStepUpMinted;
        },
        { reloadAfter: false },
      );
    },
    [activeTenantId, copy.profile.handleStepUpMinted, runAction],
  );

  const handleApproveReissue = useCallback(
    (
      reservationId: string,
      generation: number,
      decision: HandleReissueDecision,
      reasonCode: string,
    ) => {
      void runAction(async () => {
        const rec = projection?.handle_records.find(
          (h) => h.reservation_id === reservationId,
        );
        await reviewHandleReissue(activeTenantId, {
          reservationId,
          generation,
          decision,
          reasonCode,
          expectedVersion: Math.max(1, rec?.version ?? 1),
          stepUpProofId: reissueProofId,
        });
        setReissueProofId("");
        return copy.profile.handleReissueReviewed;
      });
    },
    [
      activeTenantId,
      copy.profile.handleReissueReviewed,
      projection,
      reissueProofId,
      runAction,
    ],
  );

  return (
    <section
      className="portal-workspace stack-md"
      data-testid="profile-view"
      aria-label={copy.profile.title}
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
              {copy.profile.title}
            </h1>
            <p className="text-sm text-muted" style={{ margin: 0 }}>
              {copy.profile.subtitle}
            </p>
          </div>

          <div className="row-wrap" style={{ gap: "8px", alignItems: "center" }}>
            {projection && (
              <StatusBadge
                tone={projection.uid_active ? "ok" : "danger"}
                label={
                  projection.uid_active
                    ? copy.profile.uidBadgeActive
                    : copy.profile.uidBadgeInactive
                }
                testId="profile-uid-badge"
              />
            )}
            <button
              type="button"
              className="btn btn-secondary touch-target"
              data-testid="profile-refresh-btn"
              disabled={phase === "LOADING" || busy}
              onClick={() => {
                void loadWorkspace();
              }}
              style={{ minHeight: "44px", minWidth: "44px" }}
            >
              {copy.common.refreshBtn}
            </button>
          </div>
        </div>

        <p className="text-xs text-muted" style={{ margin: 0, overflowWrap: "anywhere" }}>
          {copy.profile.uidIndependenceNote}
        </p>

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
          testId="profile-offline-banner"
        />
      )}

      {/* Loading / Forbidden / Error states */}
      {phase === "LOADING" && (
        <LoadingState
          message={copy.common.loadingMessage}
          testId="profile-loading-state"
        />
      )}

      {phase === "FORBIDDEN" && (
        <ErrorState
          code="FORBIDDEN"
          message={copy.common.forbiddenTitle}
          detail={copy.common.forbiddenBody}
          correlationId={loadError?.correlation_id ?? null}
          retryable={false}
          testId="profile-forbidden-state"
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
          testId="profile-error-state"
        />
      )}

      {/* Feedback & error banners */}
      {feedback && (
        <div
          className="card state-panel state-panel--ok"
          data-testid="profile-feedback"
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
          data-testid="profile-error"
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

      {/* Main Profile + Handle Panels */}
      {(phase === "READY" || (phase === "OFFLINE_LIMITED" && projection !== null)) &&
        projection !== null && (
          <div className="portal-grid stack-md" style={{ minWidth: 0, maxWidth: "100%" }}>
            <ProfilePrivacyPanel
              locale={locale}
              busy={busy || isOffline}
              subjectId={effectiveSubjectId}
              uidActive={projection.uid_active}
              deleteWatermark={projection.deleted_watermark}
              cacheAckGeneration={projection.cache_ack_generation}
              ownProfile={projection.own_profile}
              lookupResult={lookupResult}
              onCreateProfile={handleCreateProfile}
              onUpdateProfile={handleUpdateProfile}
              onPublishProfile={handlePublishProfile}
              onLookupProfile={handleLookupProfile}
              onWithdrawProfile={handleWithdrawProfile}
              onDeleteProfile={handleDeleteProfile}
            />

            <HandleRegistryPanel
              locale={locale}
              busy={busy || isOffline}
              subjectId={effectiveSubjectId}
              canReissue={canReissue}
              hasStepUpProof={hasStepUpProof}
              handleRecords={projection.handle_records}
              availabilityResult={availabilityResult}
              onCheckAvailability={handleCheckAvailability}
              onClaimHandle={handleClaimHandle}
              onReleaseHandle={handleReleaseHandle}
              onMintReissueStepUp={handleMintReissueStepUp}
              onApproveReissue={handleApproveReissue}
            />
          </div>
        )}
    </section>
  );
}

export default ProfileView;
