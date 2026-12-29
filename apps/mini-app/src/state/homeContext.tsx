import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { callContract, isApiError, newRequestId } from "../api/client";
import type {
  ApiError,
  DiagnosticsReadResult,
  HomeContextResult,
  HomeProjectSummary,
  HomeReadResult,
  PermittedAction,
  ProjectListResult,
  ProjectReadResult,
  ScopeSelector,
  UiViewState,
} from "../api/types";

/**
 * Strictly non-secret, read-only presentation snapshot retained only while the
 * same authenticated scope or public visitor context remains active.
 * Never stores cookies, CSRF tokens, secrets, or mutable capabilities.
 */
export interface OfflineHomeSnapshot {
  readonly scopeKey: string;
  readonly cachedAt: string;
  readonly community_id: string;
  readonly name: string;
  readonly description: string;
  readonly publication_state: "PUBLISHED" | "UNCONFIGURED";
  readonly rules_version: number | null;
  readonly onboarding: HomeReadResult["onboarding"];
  readonly grant: HomeReadResult["grant"];
  readonly observation: HomeReadResult["observation"];
  readonly observed_at: string | null;
}

export interface GuardedPreflightOutcome {
  readonly commandId: string;
  readonly code: string;
  readonly correlationId: string | null;
  readonly forbidden: boolean;
}

export interface HomeContextValue {
  readonly viewState: UiViewState;
  readonly isOffline: boolean;
  readonly homeContext: HomeContextResult | null;
  readonly homeRead: HomeReadResult | null;
  readonly offlineSnapshot: OfflineHomeSnapshot | null;
  readonly projectList: ProjectListResult | null;
  readonly projectRead: ProjectReadResult | null;
  readonly diagnostics: DiagnosticsReadResult | null;
  readonly diagnosticsError: ApiError | null;
  readonly diagnosticsLoading: boolean;
  readonly activeProjectId: string | null;
  readonly activeCommunityId: string | null;
  readonly activeProject: HomeProjectSummary | null;
  readonly permittedActions: readonly PermittedAction[];
  readonly lastError: ApiError | null;
  readonly lastCorrelationId: string | null;
  readonly hasPermittedAction: (commandId: string) => boolean;
  readonly selectProject: (projectId: string, communityId?: string) => Promise<void>;
  readonly selectPublicCommunity: (tenantId: string, communityId: string) => Promise<void>;
  readonly afterDraftDeleted: (id: string) => void;
  readonly refreshHome: () => Promise<void>;
  readonly loadProjectList: (cursor?: string) => Promise<ProjectListResult | null>;
  readonly loadProjectDetail: (tenantId: string) => Promise<ProjectReadResult | null>;
  readonly loadDiagnostics: (tenantId?: string) => Promise<DiagnosticsReadResult | null>;
  readonly preflightGuardedAction: (
    commandId: "CR-09.rule.publish.v1" | "CR-01.binding.rotate.v1",
    tenantId?: string,
  ) => Promise<GuardedPreflightOutcome>;
  readonly clearHomeCache: () => void;
}

export interface HomeProviderProps {
  readonly authenticated: boolean;
  readonly sessionSubjectId: string | null;
  readonly sessionKey: string | null;
  readonly defaultTenantId?: string | null;
  readonly defaultCommunityId?: string | null;
  readonly onUnauthenticated?: () => void;
  readonly children: ReactNode;
}

const OFFLINE_CACHE_STORAGE_KEY = "genezis.home.readonly_snapshot.v1";

function buildScopeKey(
  authenticated: boolean,
  subjectId: string | null,
  tenantId: string | null,
  communityId: string | null,
): string {
  const actor = authenticated && subjectId ? `auth:${subjectId}` : "public:visitor";
  return `${actor}|${tenantId ?? "none"}|${communityId ?? "none"}`;
}

function readOfflineSnapshot(expectedScopeKey: string): OfflineHomeSnapshot | null {
  try {
    if (typeof window === "undefined" || !window.sessionStorage) {
      return null;
    }
    const raw = window.sessionStorage.getItem(OFFLINE_CACHE_STORAGE_KEY);
    if (!raw) {
      return null;
    }
    const parsed = JSON.parse(raw) as Partial<OfflineHomeSnapshot>;
    if (parsed.scopeKey !== expectedScopeKey || !parsed.community_id) {
      return null;
    }
    return parsed as OfflineHomeSnapshot;
  } catch {
    return null;
  }
}

function writeOfflineSnapshot(snapshot: OfflineHomeSnapshot): void {
  try {
    if (typeof window === "undefined" || !window.sessionStorage) {
      return;
    }
    window.sessionStorage.setItem(OFFLINE_CACHE_STORAGE_KEY, JSON.stringify(snapshot));
  } catch {
    // Storage quota or private browsing restriction — fail silently without breaking UI.
  }
}

function removeOfflineSnapshot(): void {
  try {
    if (typeof window === "undefined" || !window.sessionStorage) {
      return;
    }
    window.sessionStorage.removeItem(OFFLINE_CACHE_STORAGE_KEY);
  } catch {
    // Ignore storage cleanup error.
  }
}

function normalizeError(err: unknown): ApiError {
  if (isApiError(err)) {
    return err;
  }
  return {
    code: "TEMPORARILY_UNAVAILABLE",
    retryable: true,
  };
}

const HomeStateContext = createContext<HomeContextValue | null>(null);

export function HomeProvider({
  authenticated,
  sessionSubjectId,
  sessionKey,
  defaultTenantId = null,
  defaultCommunityId = null,
  onUnauthenticated,
  children,
}: HomeProviderProps) {
  const [viewState, setViewState] = useState<UiViewState>("LOADING");
  const [isOffline, setIsOffline] = useState<boolean>(
    typeof navigator !== "undefined" ? !navigator.onLine : false,
  );
  const [homeContext, setHomeContext] = useState<HomeContextResult | null>(null);
  const [homeRead, setHomeRead] = useState<HomeReadResult | null>(null);
  const [offlineSnapshot, setOfflineSnapshot] = useState<OfflineHomeSnapshot | null>(null);
  const [projectList, setProjectList] = useState<ProjectListResult | null>(null);
  const [projectRead, setProjectRead] = useState<ProjectReadResult | null>(null);
  const [diagnostics, setDiagnostics] = useState<DiagnosticsReadResult | null>(null);
  const [diagnosticsError, setDiagnosticsError] = useState<ApiError | null>(null);
  const [diagnosticsLoading, setDiagnosticsLoading] = useState<boolean>(false);
  const [activeProjectId, setActiveProjectId] = useState<string | null>(defaultTenantId);
  const [activeCommunityId, setActiveCommunityId] = useState<string | null>(defaultCommunityId);
  const [lastError, setLastError] = useState<ApiError | null>(null);
  const [lastCorrelationId, setLastCorrelationId] = useState<string | null>(null);

  const memorySnapshotRef = useRef<OfflineHomeSnapshot | null>(null);
  const fetchGenerationRef = useRef<number>(0);

  const clearHomeCache = useCallback(() => {
    fetchGenerationRef.current += 1;
    memorySnapshotRef.current = null;
    removeOfflineSnapshot();
    setOfflineSnapshot(null);
    setHomeContext(null);
    setHomeRead(null);
    setProjectList(null);
    setProjectRead(null);
    setDiagnostics(null);
    setDiagnosticsError(null);
    setLastError(null);
    setLastCorrelationId(null);
  }, []);

  const handleTransportFailure = useCallback(
    (err: ApiError, scopeKey: string) => {
      setLastError(err);
      setLastCorrelationId(err.correlation_id ?? null);

      if (err.code === "UNAUTHENTICATED" || err.code === "SESSION_EXPIRED") {
        clearHomeCache();
        setViewState("ERROR");
        onUnauthenticated?.();
        return;
      }

      if (err.unknown) {
        // Indeterminate timeout/network state: surface UNKNOWN without auto-retry.
        setViewState("UNKNOWN");
        return;
      }

      if (err.offline || (typeof navigator !== "undefined" && !navigator.onLine)) {
        setIsOffline(true);
        const cached =
          memorySnapshotRef.current?.scopeKey === scopeKey
            ? memorySnapshotRef.current
            : readOfflineSnapshot(scopeKey);
        setOfflineSnapshot(cached);
        setViewState("OFFLINE_LIMITED");
        return;
      }

      setViewState("ERROR");
    },
    [clearHomeCache, onUnauthenticated],
  );

  const fetchCommunityHome = useCallback(
    async (
      tenantId: string,
      communityId: string,
      generation: number,
    ): Promise<HomeReadResult | null> => {
      const scopeKey = buildScopeKey(authenticated, sessionSubjectId, tenantId, communityId);
      const env = await callContract<HomeReadResult>("CR-03.home.read.v1", {
        request_id: newRequestId("home-read"),
        scope: {
          kind: "TENANT",
          tenant_id: tenantId,
        },
        input: {
          community_id: communityId,
        },
      });
      if (fetchGenerationRef.current !== generation) {
        return null;
      }
      if (env.result.community_id !== communityId) {
        throw new Error("HOME_COMMUNITY_MISMATCH");
      }
      setHomeRead(env.result);
      setLastCorrelationId(env.correlation_id);
      setLastError(null);

      // Persist ONLY safe read-only presentation fields for OFFLINE_LIMITED fallback.
      const snapshot: OfflineHomeSnapshot = {
        scopeKey,
        cachedAt: new Date().toISOString(),
        community_id: env.result.community_id,
        name: env.result.name,
        description: env.result.description,
        publication_state: env.result.publication_state ?? "PUBLISHED",
        rules_version: env.result.rules_version,
        onboarding: env.result.onboarding,
        grant: env.result.grant,
        observation: env.result.observation,
        observed_at: env.result.observed_at,
      };
      memorySnapshotRef.current = snapshot;
      writeOfflineSnapshot(snapshot);
      setOfflineSnapshot(snapshot);
      return env.result;
    },
    [authenticated, sessionSubjectId],
  );

  const loadForScope = useCallback(
    async (overrideTenantId?: string | null, overrideCommunityId?: string | null) => {
      const generation = fetchGenerationRef.current + 1;
      fetchGenerationRef.current = generation;

      const targetTenant = overrideTenantId !== undefined ? overrideTenantId : activeProjectId;
      const targetCommunity =
        overrideCommunityId !== undefined ? overrideCommunityId : activeCommunityId;
      const scopeKey = buildScopeKey(
        authenticated,
        sessionSubjectId,
        targetTenant ?? defaultTenantId,
        targetCommunity ?? defaultCommunityId,
      );

      if (typeof navigator !== "undefined" && !navigator.onLine) {
        setIsOffline(true);
        const cached =
          memorySnapshotRef.current?.scopeKey === scopeKey
            ? memorySnapshotRef.current
            : readOfflineSnapshot(scopeKey);
        setOfflineSnapshot(cached);
        setViewState("OFFLINE_LIMITED");
        return;
      }

      setIsOffline(false);
      setViewState("LOADING");
      setLastError(null);
      setDiagnostics(null);
      setDiagnosticsError(null);

      try {
        if (!authenticated) {
          setHomeContext(null);
          setProjectList(null);
          setProjectRead(null);
          const pubTenant = targetTenant ?? defaultTenantId;
          const pubComm = targetCommunity ?? defaultCommunityId;
          if (!pubTenant || !pubComm) {
            setHomeRead(null);
            setViewState("EMPTY");
            return;
          }
          setActiveProjectId(pubTenant);
          setActiveCommunityId(pubComm);
          const readRes = await fetchCommunityHome(pubTenant, pubComm, generation);
          if (fetchGenerationRef.current !== generation) {
            return;
          }
          setViewState(readRes ? "READY" : "EMPTY");
          return;
        }

        const contextScope: ScopeSelector = targetTenant
          ? { kind: "TENANT", tenant_id: targetTenant }
          : { kind: "GLOBAL_OWNER" };

        const ctxEnv = await callContract<HomeContextResult>("CR-03.home.context.v1", {
          request_id: newRequestId("home-ctx"),
          scope: contextScope,
          input: {},
        });
        if (fetchGenerationRef.current !== generation) {
          return;
        }

        const ctx = ctxEnv.result;
        if (targetTenant && ctx.active_project_id && ctx.active_project_id !== targetTenant) {
          throw new Error("HOME_PROJECT_MISMATCH");
        }
        if (targetCommunity && ctx.active_community_id && ctx.active_community_id !== targetCommunity) {
          throw new Error("HOME_COMMUNITY_MISMATCH");
        }
        setHomeContext(ctx);
        setLastCorrelationId(ctxEnv.correlation_id);

        // A removed personal scope may still be cached by a second browser tab.
        // Never reconstruct it from the request when the server omitted it.
        const personal = targetTenant ?? defaultTenantId;
        if (!ctx.active_project_id && personal?.startsWith("ft-project-") &&
            !ctx.projects.some(p => p.project_id === personal)) {
          memorySnapshotRef.current = null;
          removeOfflineSnapshot();
          setOfflineSnapshot(null);
          setActiveProjectId(null);
          setActiveCommunityId(null);
          setHomeRead(null);
          setProjectList(null);
          setProjectRead(null);
          setViewState(ctx.projects.length ? "READY" : "EMPTY");
          return;
        }
        const resolvedTenant = ctx.active_project_id ?? targetTenant ?? defaultTenantId;
        const resolvedCommunity = ctx.active_community_id ?? targetCommunity ?? defaultCommunityId;
        setActiveProjectId(resolvedTenant);
        setActiveCommunityId(resolvedCommunity);

        if (resolvedTenant && resolvedCommunity) {
          await fetchCommunityHome(resolvedTenant, resolvedCommunity, generation);
          if (fetchGenerationRef.current !== generation) {
            return;
          }
          setViewState("READY");
        } else if (ctx.projects.length === 0) {
          setHomeRead(null);
          setViewState("EMPTY");
        } else {
          setHomeRead(null);
          setViewState("READY");
        }
      } catch (rawErr) {
        if (fetchGenerationRef.current !== generation) {
          return;
        }
        handleTransportFailure(normalizeError(rawErr), scopeKey);
      }
    },
    [
      activeCommunityId,
      activeProjectId,
      authenticated,
      defaultCommunityId,
      defaultTenantId,
      fetchCommunityHome,
      handleTransportFailure,
      sessionSubjectId,
    ],
  );

  // Immediately wipe cached state on account switch, session change, or sign-out.
  useEffect(() => {
    clearHomeCache();
    setActiveProjectId(defaultTenantId);
    setActiveCommunityId(defaultCommunityId);
    void loadForScope(defaultTenantId, defaultCommunityId);
    // Intentionally keyed on session identity & default entry scope.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [authenticated, sessionSubjectId, sessionKey, defaultTenantId, defaultCommunityId]);

  useEffect(() => {
    if (typeof window === "undefined") {
      return;
    }
    const handleOffline = () => {
      setIsOffline(true);
      const scopeKey = buildScopeKey(
        authenticated,
        sessionSubjectId,
        activeProjectId,
        activeCommunityId,
      );
      const cached =
        memorySnapshotRef.current?.scopeKey === scopeKey
          ? memorySnapshotRef.current
          : readOfflineSnapshot(scopeKey);
      setOfflineSnapshot(cached);
      setViewState("OFFLINE_LIMITED");
    };
    const handleOnline = () => {
      setIsOffline(false);
    };
    window.addEventListener("offline", handleOffline);
    window.addEventListener("online", handleOnline);
    return () => {
      window.removeEventListener("offline", handleOffline);
      window.removeEventListener("online", handleOnline);
    };
  }, [activeCommunityId, activeProjectId, authenticated, sessionSubjectId]);

  const selectProject = useCallback(
    async (projectId: string, communityId?: string) => {
      // Immediately clear previous project cache so no data bleeds across tenants.
      setHomeRead(null);
      setHomeContext(null);
      memorySnapshotRef.current = null;
      removeOfflineSnapshot();
      setOfflineSnapshot(null);
      setProjectRead(null);
      setDiagnostics(null);
      setDiagnosticsError(null);

      const matched = homeContext?.projects.find((p) => p.project_id === projectId);
      const nextComm = communityId ?? matched?.community_id ?? null;
      setActiveProjectId(projectId);
      setActiveCommunityId(nextComm);
      await loadForScope(projectId, nextComm);
    },
    [homeContext, loadForScope],
  );

  const selectPublicCommunity = useCallback(
    async (tenantId: string, communityId: string) => {
      memorySnapshotRef.current = null;
      removeOfflineSnapshot();
      setOfflineSnapshot(null);
      setActiveProjectId(tenantId);
      setActiveCommunityId(communityId);
      await loadForScope(tenantId, communityId);
    },
    [loadForScope],
  );

  const afterDraftDeleted = useCallback((id: string) => {
    if (activeProjectId !== id && homeContext?.active_project_id !== id) {
      if (homeContext?.projects.some(p => p.project_id === id))
        void loadForScope(activeProjectId, activeCommunityId);
      return;
    }
    clearHomeCache();
    setActiveProjectId(null);
    setActiveCommunityId(null);
    void loadForScope(null, null);
  }, [activeProjectId, activeCommunityId, homeContext, clearHomeCache, loadForScope]);

  const refreshHome = useCallback(async () => {
    await loadForScope(activeProjectId, activeCommunityId);
  }, [activeCommunityId, activeProjectId, loadForScope]);

  const loadProjectList = useCallback(
    async (cursor?: string): Promise<ProjectListResult | null> => {
      if (!authenticated) {
        return null;
      }
      try {
        const page: Record<string, unknown> = { limit: 25 };
        if (cursor) {
          page.cursor = cursor;
        }
        const env = await callContract<ProjectListResult>("CR-01.project.list.v1", {
          request_id: newRequestId("proj-list"),
          scope: { kind: "GLOBAL_OWNER" },
          input: { page },
        });
        setProjectList(env.result);
        setLastCorrelationId(env.correlation_id);
        return env.result;
      } catch (rawErr) {
        const err = normalizeError(rawErr);
        const scopeKey = buildScopeKey(
          authenticated,
          sessionSubjectId,
          activeProjectId,
          activeCommunityId,
        );
        handleTransportFailure(err, scopeKey);
        return null;
      }
    },
    [activeCommunityId, activeProjectId, authenticated, handleTransportFailure, sessionSubjectId],
  );

  const loadProjectDetail = useCallback(
    async (tenantId: string): Promise<ProjectReadResult | null> => {
      if (!authenticated) {
        return null;
      }
      try {
        const env = await callContract<ProjectReadResult>("CR-01.project.read.v1", {
          request_id: newRequestId("proj-read"),
          scope: { kind: "TENANT", tenant_id: tenantId },
          input: {},
        });
        setProjectRead(env.result);
        setLastCorrelationId(env.correlation_id);
        return env.result;
      } catch (rawErr) {
        const err = normalizeError(rawErr);
        setLastError(err);
        setLastCorrelationId(err.correlation_id ?? null);
        if (err.code === "UNAUTHENTICATED" || err.code === "SESSION_EXPIRED") {
          clearHomeCache();
          onUnauthenticated?.();
        }
        return null;
      }
    },
    [authenticated, clearHomeCache, onUnauthenticated],
  );

  const loadDiagnostics = useCallback(
    async (tenantId?: string): Promise<DiagnosticsReadResult | null> => {
      const targetTenant = tenantId ?? activeProjectId;
      if (!authenticated || !targetTenant) {
        return null;
      }
      setDiagnosticsLoading(true);
      setDiagnosticsError(null);
      try {
        const env = await callContract<DiagnosticsReadResult>("CR-10.diagnostics.read.v1", {
          request_id: newRequestId("diag-read"),
          scope: { kind: "TENANT", tenant_id: targetTenant },
          input: {},
        });
        setDiagnostics(env.result);
        setLastCorrelationId(env.correlation_id);
        return env.result;
      } catch (rawErr) {
        const err = normalizeError(rawErr);
        setDiagnostics(null);
        setDiagnosticsError(err);
        setLastCorrelationId(err.correlation_id ?? null);
        if (err.code === "UNAUTHENTICATED" || err.code === "SESSION_EXPIRED") {
          clearHomeCache();
          onUnauthenticated?.();
        }
        return null;
      } finally {
        setDiagnosticsLoading(false);
      }
    },
    [activeProjectId, authenticated, clearHomeCache, onUnauthenticated],
  );

  const preflightGuardedAction = useCallback(
    async (
      commandId: "CR-09.rule.publish.v1" | "CR-01.binding.rotate.v1",
      tenantId?: string,
    ): Promise<GuardedPreflightOutcome> => {
      const targetTenant = tenantId ?? activeProjectId;
      if (!authenticated || !targetTenant) {
        return {
          commandId,
          code: "UNAUTHENTICATED",
          correlationId: null,
          forbidden: true,
        };
      }
      try {
        const env = await callContract<Record<string, unknown>>(
          commandId,
          {
            request_id: newRequestId("preflight"),
            scope: { kind: "TENANT", tenant_id: targetTenant },
            input: {},
          },
          { mutation: true },
        );
        setLastCorrelationId(env.correlation_id);
        return {
          commandId,
          code: "INVALID_STATE",
          correlationId: env.correlation_id,
          forbidden: false,
        };
      } catch (rawErr) {
        const err = normalizeError(rawErr);
        setLastError(err);
        setLastCorrelationId(err.correlation_id ?? null);
        if (err.code === "UNAUTHENTICATED" || err.code === "SESSION_EXPIRED") {
          clearHomeCache();
          onUnauthenticated?.();
        }
        return {
          commandId,
          code: err.code,
          correlationId: err.correlation_id ?? null,
          forbidden: err.code === "FORBIDDEN",
        };
      }
    },
    [activeProjectId, authenticated, clearHomeCache, onUnauthenticated],
  );

  // Never carry the previous project's actions into loading or error screens.
  const permittedActions: readonly PermittedAction[] = useMemo(() => {
    if (!authenticated || isOffline || viewState !== "READY" ||
        !activeCommunityId || homeRead?.community_id !== activeCommunityId) {
      return [];
    }
    return homeRead?.permitted_actions ?? [];
  }, [activeCommunityId, authenticated, homeRead, isOffline, viewState]);

  const hasPermittedAction = useCallback(
    (commandId: string): boolean =>
      permittedActions.some((item) => item.command_id === commandId),
    [permittedActions],
  );

  const activeProject = useMemo(
    () => homeContext?.projects.find((p) => p.project_id === activeProjectId) ?? null,
    [activeProjectId, homeContext],
  );

  const value: HomeContextValue = useMemo(
    () => ({
      viewState,
      isOffline,
      homeContext,
      homeRead,
      offlineSnapshot,
      projectList,
      projectRead,
      diagnostics,
      diagnosticsError,
      diagnosticsLoading,
      activeProjectId,
      activeCommunityId,
      activeProject,
      permittedActions,
      lastError,
      lastCorrelationId,
      hasPermittedAction,
      selectProject,
      selectPublicCommunity,
      afterDraftDeleted,
      refreshHome,
      loadProjectList,
      loadProjectDetail,
      loadDiagnostics,
      preflightGuardedAction,
      clearHomeCache,
    }),
    [
      activeCommunityId,
      activeProject,
      activeProjectId,
      clearHomeCache,
      diagnostics,
      diagnosticsError,
      diagnosticsLoading,
      hasPermittedAction,
      homeContext,
      homeRead,
      isOffline,
      lastCorrelationId,
      lastError,
      loadDiagnostics,
      loadProjectDetail,
      loadProjectList,
      offlineSnapshot,
      permittedActions,
      preflightGuardedAction,
      projectList,
      projectRead,
      afterDraftDeleted,
      refreshHome,
      selectProject,
      selectPublicCommunity,
      viewState,
    ],
  );

  return <HomeStateContext.Provider value={value}>{children}</HomeStateContext.Provider>;
}

export function useHome(): HomeContextValue {
  const ctx = useContext(HomeStateContext);
  if (!ctx) {
    throw new Error("useHome must be used inside HomeProvider");
  }
  return ctx;
}
