import { ProfileLevel, type ProfilePage } from "../components/ProfileLevels";
import { R3Row } from "../components/R3";
import { HandleReview, ProfileConfirmation, releaseOwnHandle } from "../components/HandleReview";
import { DeletionStatus, requestDeletion } from "../components/ProfileDeletion";
import { ProfileExport } from "../components/ProfileExport";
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
import { useContext, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { isApiError, newIdempotencyKey } from "../api/client";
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
import { useHome } from "../state/homeContext";
import { useSession } from "../state/sessionContext";
import { HandleRegistryPanel, PersonalHandlePanel } from "../components/HandleRegistryPanel";
import { useLiveAnnouncer } from "../components/LiveAnnouncer";
import { ProfilePlan, ProfilePlanAccess } from "../components/ProfilePlan";
import { PublishedProfile } from "../components/PublishedProfile";
import { ProfilePrivacyPanel, PersonalPrivacyPanel } from "../components/ProfilePrivacyPanel";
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

export function ProfileView(props: PortalScreenProps & { onSettings?: () => void }) {
  const session = useSession();
  if (!session.operatorUI) return <LegacyProfileView {...props} />;
  return (
    <PersonalProfileView
      {...props}
      key={JSON.stringify([session.sessionKey, props.subjectId, props.activeTenantId])}
    />
  );
}

const personalMessages = {
  loading: ["Загружаем профиль…", "Loading profile…"],
  denied: ["Данные профиля сейчас недоступны.", "Profile details are unavailable."],
  failed: [
    "Не удалось загрузить данные. Попробуйте ещё раз.",
    "Could not load details. Try again.",
  ],
  retry: ["Обновить", "Refresh"],
  conflict: [
    "Данные изменились. Проверьте их перед повторной попыткой.",
    "Details changed. Review them before trying again.",
  ],
  unknown: [
    "Результат неизвестен. Обновите данные перед повторной попыткой.",
    "The outcome is unknown. Refresh before trying again.",
  ],
  unavailable: [
    "Имя уже занято или временно недоступно.",
    "This username is taken or temporarily unavailable.",
  ],
  limit: ["Слишком много проверок. Попробуйте позже.", "Too many checks. Try again later."],
  invalid: ["Проверьте введённые данные.", "Check the details you entered."],
  created: ["Профиль создан. Данные видны только вам.", "Private profile created."],
  saved: ["Изменения сохранены.", "Changes saved."],
  shared: ["Выбранные поля опубликованы.", "Selected fields shared."],
  hidden: ["Профиль скрыт.", "Profile is private."],
  deletionRequested: ["Профиль скрыт. Запрос на удаление принят.", "Profile hidden. Deletion requested."],
  deletionUnverified: ["Запрос на удаление принят. Завершение не подтверждено.", "Deletion request accepted. Completion is unconfirmed."],
  claimed: ["Имя закреплено за вами.", "Username claimed."],
  released: [
    "Имя освобождено. Повторно занять его пока нельзя.",
    "Username released. It cannot be claimed again yet.",
  ],
} as const;
type PersonalMessage = keyof typeof personalMessages;
type PersonalData = Pick<
  PortalProjectionResult,
  "state_version" | "permitted_actions" | "own_profile" | "handle_records"
> & {
  entitlements?: PortalProjectionResult["entitlements"];
  journal: boolean;
  recentExport?: unknown;
  operation?: string;
};

export function ProfilePrivacySettings({ locale }: Pick<PortalScreenProps, "locale">) {
  const home = useHome();
  const session = useSession();
  const project = home.activeProject;
  const [expanded, setExpanded] = useState<string | null>(null);
  const scope = JSON.stringify([session.sessionKey, project?.project_id, session.subjectId]);
  if (!session.operatorUI || !session.subjectId || project?.state !== "ACTIVE" ||
      !(home.hasPermittedAction("portal.profile.self") || home.hasPermittedAction("portal.read") ||
        home.hasPermittedAction("CR-19.portal.projection.v1"))) return null;
  return (
    <details key={scope} className="card" data-testid="settings-privacy"
      onToggle={event => setExpanded(event.currentTarget.open ? scope : null)}>
      <summary style={{ cursor: "pointer", paddingBlock: 12 }}>
        {locale === "ru" ? "Приватность профиля" : "Profile privacy"} · {project.name}
      </summary>
      {expanded === scope && (
        <PersonalProfileView
          locale={locale} activeTenantId={project.project_id} subjectId={session.subjectId}
          privacyOnly
        />
      )}
    </details>
  );
}

function PersonalProfileView({ locale, activeTenantId: tenant, subjectId, privacyOnly = false, onSettings }:
  Omit<PortalScreenProps, "permittedActions"> & { privacyOnly?: boolean; onSettings?: () => void }) {
  const home = useHome();
  const session = useSession();
  const {page, open, title, reportOwn} = useContext(ProfileLevel);
  const section = privacyOnly ? "visibility" : page;
  const row = (key: ProfilePage, icon: string) =>
    <R3Row icon={icon} title={title(key)} onClick={() => open(key)} disabled={busy} />;
  const text = (key: PersonalMessage) => personalMessages[key][locale === "ru" ? 0 : 1];
  const validContext = Boolean(
    tenant &&
      subjectId &&
      session.subjectId === subjectId &&
      session.authenticated &&
      home.viewState === "READY" &&
      !home.lastError &&
      !home.isOffline &&
      home.homeContext?.subject_id === subjectId &&
      home.homeContext.active_project_id === tenant &&
      home.activeProject?.project_id === tenant,
  );
  const deletionAttempt = useRef<{ target: string; key: string } | null>(null);
  const [completed, setCompleted] = useState<string | null>(null);
  const [data, setData] = useState<PersonalData | null>(null);
  const [availability, setAvailability] = useState<HandleAvailabilityResult | null>(null);
  const [failure, fail] = useState<PersonalMessage | null>(null);
  const [feedback, notify] = useState<PersonalMessage | null>(null);
  const [busy, wait] = useState(false);
  const active = useRef<AbortController | null>(null);

  // The parent key scopes these refs to this session, subject and project.
  const usage = useRef<HTMLDetailsElement>(null);
  const anchor = useRef<{ node: HTMLDetailsElement; top: number } | null>(null);
  const [refreshingPlan, setRefreshingPlan] = useState(false);

  useLayoutEffect(() => {
    const saved = anchor.current;
    anchor.current = null;
    if (!validContext || !saved || usage.current !== saved.node || !saved.node.open) return;
    const delta = saved.node.getBoundingClientRect().top - saved.top;
    if (Math.abs(delta) < 1) return;
    for (let el = saved.node.parentElement; el; el = el.parentElement) {
      if (el.scrollHeight > el.clientHeight && /^(auto|scroll|overlay)$/.test(getComputedStyle(el).overflowY)) {
        el.scrollTop += delta;
        return;
      }
    }
    window.scrollBy({ top: delta, behavior: "instant" });
  }, [data, validContext]);

  const load = useCallback(
    async (signal: AbortSignal, manualRefresh = false) => {
      try {
        const { result } = await fetchPortalProjection(tenant, { signal });
        if (signal.aborted) return;
        if (
          result.tenant_id !== tenant ||
          result.subject_id !== subjectId ||
          !Array.isArray(result.permitted_actions) ||
          !Number.isSafeInteger(result.state_version) ||
          result.state_version < 0
        )
          throw Error();
        const rights = result.permitted_actions;
        const profile = rights.includes("portal.profile.self") ? result.own_profile : null;
        if (
          profile &&
          (profile.subject_id !== subjectId ||
            (profile.tenant_id && profile.tenant_id !== tenant) ||
            !Array.isArray(profile.published_fields) ||
            !Number.isSafeInteger(profile.version) ||
            profile.version < 1 ||
            !["PRIVATE", "COMMUNITY", "PUBLIC"].includes(profile.visibility))
        )
          throw Error();
        const records = !privacyOnly && rights.includes("portal.handle.self") ? result.handle_records : [];
        const own = records.filter(
          (h) =>
            h.owner_subject_id === subjectId &&
            h.state === "CLAIMED" &&
            typeof h.reservation_id === "string" && h.reservation_id.trim().length > 0 &&
            typeof h.normalized_handle === "string" && /^[a-z0-9_]{3,24}$/.test(h.normalized_handle) &&
            Number.isSafeInteger(h.version) &&
            h.version > 0 &&
            Number.isSafeInteger(h.generation) &&
            h.generation > 0,
        );
        const ownerView = result as PortalProjectionResult & {
          recent_own_export?: unknown;
          profile_deletion_journal?: boolean;
          profile_deletion_operation_id?: string | null;
        };
        const journal = ownerView.profile_deletion_journal === true;
        const operation = ownerView.profile_deletion_operation_id ?? undefined;
        if (operation !== undefined && (!journal || (profile && !profile.deleted) ||
            typeof operation !== "string" || !/^[a-zA-Z0-9_.:-]{1,128}$/.test(operation))) throw Error();
        // Measure just before replacing data so scrolling during the request is respected.
        const node = usage.current;
        if (node?.open && manualRefresh) anchor.current = { node, top: node.getBoundingClientRect().top };
        setData({
          journal, operation,
          recentExport: rights.includes("data.export") ? ownerView.recent_own_export : undefined,
          state_version: result.state_version,
          permitted_actions: rights,
          own_profile: profile?.deleted ? null : profile,
          handle_records: own,
          entitlements: !privacyOnly && rights.includes("portal.plan.read") &&
            result.entitlements?.tenant_id === tenant ? result.entitlements : undefined,
        });
      } catch (err) {
        if (signal.aborted) return;
        setData(null);
        fail(isApiError(err) && [403, 404].includes(err.httpStatus ?? 0) ? "denied" : "failed");
      }
    },
    [tenant, subjectId, privacyOnly],
  );

  const refresh = useCallback((manual = false, section?: ProfilePage) => {
    if (!validContext || active.current) return;
    const controller = new AbortController();
    active.current = controller;
    // A same-version read should not discard edits or publication choices.
    // The form key still resets them on a new profile generation/version.
    const preserveForm = manual && (section === "edit" || section === "visibility");
    wait(preserveForm);
    const preservePlan = manual && usage.current !== null;
    setRefreshingPlan(preservePlan);
    if (!preservePlan && !preserveForm) setData(null);
    setAvailability(null);
    fail(null);
    notify(null);
    void load(controller.signal, preservePlan).finally(() => {
      if (active.current === controller) {
        active.current = null;
        wait(false);
        setRefreshingPlan(false);
      }
    });
  }, [validContext, load]);

  useEffect(() => {
    refresh();
    return () => {
      anchor.current = null;
      active.current?.abort();
      active.current = null;
    };
  }, [refresh]);

  async function run(action: (signal: AbortSignal) => Promise<unknown>, success?: PersonalMessage) {
    if (!validContext || !data || active.current) return;
    const controller = new AbortController();
    const { signal } = controller;
    active.current = controller;
    wait(true);
    fail(null);
    notify(null);
    setAvailability(null);
    try {
      await action(signal);
      if (signal.aborted || !success) return;
      notify(success);
      await load(signal);
    } catch (err) {
      if (signal.aborted) return;
      if (!isApiError(err) || err.unknown || err.offline || (err.httpStatus ?? 0) >= 500) {
        fail("unknown");
        setData(null);
      } else if (err.httpStatus === 403 || err.httpStatus === 401) {
        fail("denied");
        setData(null);
      } else if (err.httpStatus === 429) fail("limit");
      else if (["HANDLE_ALREADY_CLAIMED", "HANDLE_QUARANTINED"].includes(err.code))
        fail("unavailable");
      else if (err.httpStatus === 409 || isVersionConflictCode(err.code)) {
        fail("conflict");
        await load(signal);
      } else fail("invalid");
    } finally {
      if (active.current === controller) {
        active.current = null;
        wait(false);
      }
    }
  }

  const project = validContext ? home.activeProject : null;
  const canOpenTeam = Boolean(
    project?.state === "ACTIVE" &&
    ["OWNER", "ADMIN"].includes(project.presentation_role) &&
    project.community_id &&
    project.community_id === home.homeContext?.active_community_id &&
    project.community_id === home.activeCommunityId &&
    project.community_id === home.homeRead?.community_id &&
    home.hasPermittedAction("CR-12.team.list.v1"),
  );
  const chooseProject = !privacyOnly && (
    <ProfilePlanAccess
      ru={locale === "ru"}
      project={project?.name}
      access={!project ? "unselected" : data ? "denied" : "unavailable"}
      canOpenTeam={canOpenTeam}
    />
  );
  const profile = data?.own_profile;
  // Reuse the authenticated, scoped result already checked by load().
  // The privacy form embedded in preferences must never replace this identity.
  useLayoutEffect(() => {
    if (!reportOwn || privacyOnly) return;
    if (!validContext || !data) {
      reportOwn(null);
      return;
    }
    const name = data.permitted_actions.includes("portal.profile.self") &&
      !data.own_profile?.deleted && typeof data.own_profile?.display_name === "string"
      ? data.own_profile.display_name.trim() : "";
    const handles = data.permitted_actions.includes("portal.handle.self")
      ? Array.from(new Set(data.handle_records
        .filter(record => record.owner_subject_id === subjectId && record.state === "CLAIMED")
        .map(record => record.normalized_handle)))
      : [];
    reportOwn({ name, handles });
    return () => reportOwn(null);
  }, [reportOwn, privacyOnly, validContext, data, subjectId, tenant, session.sessionKey]);
  const canProfile = data?.permitted_actions.includes("portal.profile.self");
  const canExport = !privacyOnly && (home.hasPermittedAction("data.export") || data?.permitted_actions.includes("data.export"));
  const canPlan = !privacyOnly && data?.permitted_actions.includes("portal.plan.read");
  const canView = !privacyOnly && data?.permitted_actions.includes("portal.profile.visible");
  const canReview = home.hasPermittedAction("portal.handle.reissue") ||
    data?.permitted_actions.includes("portal.handle.reissue") === true;
  const canHandle = !privacyOnly && data?.permitted_actions.includes("portal.handle.self");
  return (
    <section
      data-testid="profile-view"
      className="stack-md personal-data"
      style={{ overflowWrap: "anywhere" }}
    >
      <style>{`
      .personal-data :is(input,textarea,select,button) {font:inherit;max-width:100%;width:100%;min-height:46px;white-space:normal}
      .personal-data .self-choice {display:flex;align-items:center;gap:12px;min-height:44px;cursor:pointer}
      .personal-data .self-choice input {margin:0;padding:0;flex:0 0 22px;width:22px;min-height:22px;height:22px;accent-color:var(--accent-primary)}
      .personal-data .btn-secondary {background:var(--accent-soft);color:var(--accent-primary)}
      .personal-data .self-action:enabled {background:var(--accent-primary);color:var(--accent-soft);cursor:pointer}
      .personal-data .self-action:disabled {background:var(--accent-soft);color:var(--ink-secondary);cursor:not-allowed}
      .personal-data .btn-ghost {background:transparent;color:var(--ink-secondary)}
      .personal-data .btn-danger {background:#b42318;color:white}
      .personal-data section + section {border-top:1px solid var(--border-strong);padding-top:16px}
    `}</style>
      {!validContext ? (
        <><p role="status">{text("denied")}</p>{chooseProject}</>
      ) : (
        <>
          {failure && (
            <p role="alert" data-testid="profile-error">
              {text(failure)}
            </p>
          )}
          {feedback && (
            <p role="status" data-testid="profile-feedback">
              {text(feedback)}
            </p>
          )}
          {!data && !failure && <p role="status">{text("loading")}</p>}
          {data && !canPlan && !canView && !canProfile && !canHandle && !canExport && <p role="status">{text("denied")}</p>}
          {/* Keep the original trigger mounted for ProfileLevels back navigation. */}
          {!privacyOnly && data && <div hidden={section !== "data"} className="r6-stack">
            <div className="r6-list">
            {canProfile && (!data.operation || completed === data.operation) && row("edit", "user")}
            {canProfile && profile && row("visibility", "shield")}
            {canView && row("public", "team")}
            {canHandle && row("handle", "handle")}
            {canExport && row("export", "download")}
            {(canProfile || canReview) && row("security", "shield")}
            {canHandle && row("review", "log")}
            </div>
            {canProfile && (profile || data.operation) &&
              <button type="button" className="r4-danger" disabled={busy} onClick={() => open("remove")}>
                {data.operation ? (locale === "ru" ? "Состояние удаления" : "Deletion status") : title("remove")}
              </button>}
          </div>}
          {section === "remove" && data?.operation && canProfile && (
            <DeletionStatus key={data.operation} operation={data.operation}
              ru={locale === "ru"} onComplete={setCompleted} />
          )}
          {data && canProfile && (!data.operation || completed === data.operation) && (
            <PersonalPrivacyPanel
              section={section}
              privacyOnly={privacyOnly}
              key={JSON.stringify([profile?.profile_id, profile?.generation, profile?.version])}
              locale={locale}
              busy={busy}
              ownProfile={profile ?? null}
              onCreateProfile={(values) =>
                !profile &&
                void run(
                  (signal) =>
                    createProfile(tenant, {
                      ...values,
                      optIn: true,
                      expectedVersion: Math.max(1, data.state_version),
                      signal,
                    }),
                  "created",
                )
              }
              onUpdateProfile={(values) =>
                profile &&
                void run(
                  (signal) =>
                    updateProfile(tenant, { ...values, expectedVersion: profile.version, signal }),
                  "saved",
                )
              }
              onPublishProfile={(values) =>
                profile &&
                values.publishedFields.length > 0 &&
                void run(
                  (signal) =>
                    publishProfile(tenant, { ...values, expectedVersion: profile.version, signal }),
                  "shared",
                )
              }
              onWithdrawProfile={() =>
                profile &&
                void run(
                  (signal) => withdrawProfile(tenant, { expectedVersion: profile.version, signal }),
                  "hidden",
                )
              }
              onDeleteProfile={(reasonCode) =>
                profile &&
                void run(
                  async (signal) => {
                    if (!data.journal) {
                      return deleteProfile(tenant, { reasonCode, expectedVersion: profile.version, signal });
                    }
                    const target = JSON.stringify([profile.profile_id, profile.version, reasonCode]);
                    if (deletionAttempt.current?.target !== target) {
                      deletionAttempt.current = { target, key: newIdempotencyKey("delete") };
                    }
                    const operation = await requestDeletion(profile, reasonCode, signal, deletionAttempt.current.key);
                    if (signal.aborted) return;
                    deletionAttempt.current = null;
                    setData({ ...data, own_profile: null, handle_records: [], operation });
                  },
                  data.journal ? "deletionRequested" : "deletionUnverified",
                )
              }
            />
          )}
          {section === "public" && data && canView && !busy && (
            <PublishedProfile tenant={tenant} own={profile} ru={locale === "ru"} />
          )}
          {data && canHandle && (
            <div hidden={section !== "handle"}><PersonalHandlePanel
              shown={section === "handle"}
              key={JSON.stringify(data.handle_records.map(record => [
                record.reservation_id, record.normalized_handle, record.generation, record.version,
              ]))}
              locale={locale}
              busy={busy}
              subjectId={subjectId}
              handleRecords={data.handle_records}
              availabilityResult={availability}
              clearAvailability={() => setAvailability(null)}
              onCheckAvailability={(handle) =>
                void run(async (signal) => {
                  const { result } = await checkHandleAvailability(tenant, handle, signal);
                  if (!signal.aborted && result.normalized_handle === handle)
                    setAvailability(result);
                })
              }
              onClaimHandle={(handle) => {
                if (
                  availability?.normalized_handle !== handle ||
                  !availability.available ||
                  availability.status_code !== "AVAILABLE"
                )
                  return;
                void run(
                  (signal) =>
                    claimHandle(tenant, {
                      handle,
                      expectedVersion: Math.max(1, data.state_version),
                      signal,
                    }),
                  "claimed",
                );
              }}
              onReleaseHandle={(handle, generation) => {
                const own = data.handle_records.find(
                  (h) => h.normalized_handle === handle && h.generation === generation,
                );
                if (own)
                  void run(
                    signal => releaseOwnHandle(own, signal),
                    "released",
                  );
              }}
            /></div>
          )}
          {section === "review" && data && canHandle && <HandleReview key={data.state_version} ru={locale === "ru"} />}
          {section === "export" && data && canExport && (
            <ProfileExport tenant={tenant} subject={subjectId} ru={locale === "ru"} recent={data.recentExport} />
          )}
          {section === "security" && data && !privacyOnly && (canProfile || canReview) &&
            <ProfileConfirmation key={JSON.stringify([session.sessionKey, subjectId, tenant, data.state_version])}
              project={tenant} ru={locale === "ru"} canReview={canReview} onSettings={onSettings} />}
          {section === "plan" && ((data && !canPlan) || failure === "denied") && chooseProject}
          {section === "plan" && data && canPlan && home.activeProject && (
            <ProfilePlan usageRef={usage} project={home.activeProject.name} plan={data.entitlements} ru={locale === "ru"} />
          )}
          {data && section !== "data" && section !== "plan" && section !== "menu" &&
            !({ edit:canProfile, visibility:canProfile, remove:canProfile, public:canView,
              handle:canHandle, security:canProfile || canReview, review:canHandle, export:canExport })[section] &&
            <p role="status">{text("denied")}</p>}
          {(failure || data) && (
            <button
              type="button"
              className="btn btn-ghost"
              disabled={busy || refreshingPlan}
              aria-busy={refreshingPlan}
              data-testid="profile-refresh-btn"
              onClick={() => refresh(true, section)}
            >
              {text(refreshingPlan ? "loading" : "retry")}
            </button>
          )}
        </>
      )}
    </section>
  );
}

function LegacyProfileView(props: PortalScreenProps) {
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
