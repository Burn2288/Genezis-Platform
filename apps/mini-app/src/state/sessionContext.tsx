/**
 * DEV-25 S2: Server-backed browser session state context.
 *
 * - Authenticates via HttpOnly `genezis_session` + `genezis_csrf` cookies
 *   backed by real PostgreSQL `dev10_identity.session`.
 * - Never stores credentials, cookies, CSRF tokens, or launch contexts in storage.
 * - Exposes `SessionProvider` & `useSession()` matching Wave 2/3 screen seams.
 */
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
import { callContract, getCsrfToken, isApiError, newRequestId, syntheticEntry } from "../api/client";
import type {
  ApiError,
  ScopeSelector,
  SessionEstablishResult,
  SessionReadResult,
  SessionRefreshResult,
  SessionRevokeResult,
  SyntheticPersona,
} from "../api/types";
import {
  initTelegramBridge,
  type TelegramBridgeInfo,
  type TelegramBridgeSource,
} from "../bridge/telegram";

const NON_SECRET_SESSION_ID_KEY = "genezis.session.opaque_id.v1";
const NON_SECRET_DEFAULT_SCOPE_KEY = "genezis.session.default_scope.v1";

interface StoredScopeHint {
  tenantId: string | null;
  communityId: string | null;
}

function readStoredSessionId(): string | null {
  try {
    if (typeof window === "undefined" || !window.sessionStorage) {
      return null;
    }
    const v = window.sessionStorage.getItem(NON_SECRET_SESSION_ID_KEY);
    return v && v.trim().length > 0 ? v.trim() : null;
  } catch {
    return null;
  }
}

function writeStoredSessionId(sessionId: string | null): void {
  try {
    if (typeof window === "undefined" || !window.sessionStorage) {
      return;
    }
    if (sessionId) {
      window.sessionStorage.setItem(NON_SECRET_SESSION_ID_KEY, sessionId);
    } else {
      window.sessionStorage.removeItem(NON_SECRET_SESSION_ID_KEY);
    }
  } catch {
    // Ignore restricted storage environments.
  }
}

function readStoredScopeHint(): StoredScopeHint {
  try {
    if (typeof window === "undefined" || !window.sessionStorage) {
      return { tenantId: null, communityId: null };
    }
    const raw = window.sessionStorage.getItem(NON_SECRET_DEFAULT_SCOPE_KEY);
    if (!raw) {
      return { tenantId: null, communityId: null };
    }
    const parsed = JSON.parse(raw) as Partial<StoredScopeHint>;
    return {
      tenantId: typeof parsed.tenantId === "string" ? parsed.tenantId : null,
      communityId: typeof parsed.communityId === "string" ? parsed.communityId : null,
    };
  } catch {
    return { tenantId: null, communityId: null };
  }
}

function writeStoredScopeHint(tenantId: string | null, communityId: string | null): void {
  try {
    if (typeof window === "undefined" || !window.sessionStorage) {
      return;
    }
    if (tenantId || communityId) {
      window.sessionStorage.setItem(
        NON_SECRET_DEFAULT_SCOPE_KEY,
        JSON.stringify({ tenantId, communityId }),
      );
    } else {
      window.sessionStorage.removeItem(NON_SECRET_DEFAULT_SCOPE_KEY);
    }
  } catch {
    // Ignore restricted storage environments.
  }
}

// These are HTTP auth projections, not client-created authority or Core grants.
interface TelegramAuthResult {
  authenticated: true;
  subject_id: string;
  telegram_user_id: number | string;
  role: "owner" | "member";
  owner_bootstrap_required: boolean;
  csrf_token: string;
  session_id?: string;
}

async function authRequest(
  path: string,
  body?: Record<string, unknown>,
  csrf?: string | null,
): Promise<Record<string, unknown>> {
  const controller = new AbortController();
  const timer = globalThis.setTimeout(() => controller.abort(), 15_000);
  try {
    const headers: Record<string, string> = {};
    if (body !== undefined) headers["Content-Type"] = "application/json";
    if (csrf) headers["X-CSRF-Token"] = csrf;
    const response = await fetch(path, {
      method: body === undefined ? "GET" : "POST",
      credentials: "same-origin",
      cache: "no-store",
      headers,
      body: body === undefined ? undefined : JSON.stringify(body),
      signal: controller.signal,
    });
    if (!response.ok) {
      // Do not surface arbitrary response bodies from the credential exchange.
      throw {
        code: response.status === 401 ? "UNAUTHENTICATED"
          : response.status === 403 ? "FORBIDDEN" : "TEMPORARILY_UNAVAILABLE",
        retryable: false,
        httpStatus: response.status,
      } satisfies ApiError;
    }
    const result: unknown = await response.json();
    if (!result || typeof result !== "object" || Array.isArray(result)) {
      throw { code: "INVALID_RESPONSE", retryable: false } satisfies ApiError;
    }
    return result as Record<string, unknown>;
  } catch (err) {
    if (isApiError(err)) throw err;
    // Indeterminate mutations are never retried automatically.
    throw { code: "UNKNOWN", retryable: false, unknown: true } satisfies ApiError;
  } finally {
    globalThis.clearTimeout(timer);
  }
}

function telegramAuthResult(value: Record<string, unknown>): TelegramAuthResult {
  if (value.authenticated !== true || typeof value.subject_id !== "string"
      || !value.subject_id || !["owner", "member"].includes(String(value.role))
      || typeof value.owner_bootstrap_required !== "boolean"
      || typeof value.csrf_token !== "string" || !value.csrf_token
      || !((typeof value.telegram_user_id === "number"
        && Number.isSafeInteger(value.telegram_user_id) && value.telegram_user_id > 0)
        || (typeof value.telegram_user_id === "string" && /^[1-9][0-9]*$/.test(value.telegram_user_id)))) {
    throw { code: "INVALID_RESPONSE", retryable: false } satisfies ApiError;
  }
  return value as unknown as TelegramAuthResult;
}

/** Server-returned setup DATA, never owner/Tenant admission or a resource permit. */
export interface NativeProjectSetup {
  readonly projectId: string;
  readonly communityId: string;
  readonly version: number;
  readonly resourceId: null;
}

export interface SessionContextValue {
  readonly runtimeEnvironment: string | null;
  readonly syntheticEntryAvailable: boolean;
  readonly ownerBootstrapRequired: boolean;
  readonly nativeBootstrapSession: boolean;
  readonly nativeProjectSetup: NativeProjectSetup | null;
  readonly nativeTenantAdmitted: boolean;
  readonly createNativeProject: (name: string) => Promise<boolean>;
  readonly establishWithTelegram: () => Promise<boolean>;
  readonly bootstrapOwner: () => Promise<boolean>;
  readonly authenticated: boolean;
  readonly loading: boolean;
  readonly subjectId: string | null;
  readonly sessionId: string | null;
  readonly sessionKey: string | null;
  readonly audienceBotId: string | null;
  readonly expiresAt: string | null;
  readonly sessionVersion: number;
  readonly capabilityVersion: number;
  readonly defaultTenantId: string | null;
  readonly defaultCommunityId: string | null;
  readonly bridgeSource: TelegramBridgeSource;
  readonly bridgeInfo: TelegramBridgeInfo;
  readonly sessionExpiredNotice: boolean;
  readonly lastError: ApiError | null;
  readonly lastCorrelationId: string | null;
  readonly establishWithPersona: (persona: SyntheticPersona) => Promise<boolean>;
  readonly establishWithLaunchContext: (
    launchContext: string,
    botId: string,
    resourceId: string,
    scope?: ScopeSelector,
    defaults?: { tenantId?: string | null; communityId?: string | null },
  ) => Promise<boolean>;
  readonly readSession: () => Promise<boolean>;
  readonly refreshSession: () => Promise<boolean>;
  readonly revokeSession: () => Promise<void>;
  readonly handleUnauthenticated: () => void;
}

const SessionContext = createContext<SessionContextValue | null>(null);

function normalizeError(err: unknown): ApiError {
  if (isApiError(err)) {
    return err;
  }
  return {
    code: "TEMPORARILY_UNAVAILABLE",
    retryable: true,
  };
}

export function SessionProvider({ children }: { readonly children: ReactNode }) {
  const [bridgeInfo, setBridgeInfo] = useState<TelegramBridgeInfo>(() => initTelegramBridge());
  const [runtimeEnvironment, setRuntimeEnvironment] = useState<string | null>(null);
  const [syntheticEntryAvailable, setSyntheticEntryAvailable] = useState(false);
  const [ownerBootstrapRequired, setOwnerBootstrapRequired] = useState(false);
  const [nativeBootstrapSession, setNativeBootstrapSession] = useState(false);
  const [nativeProjectSetup, setNativeProjectSetup] = useState<NativeProjectSetup | null>(null);
  const [nativeTenantAdmitted, setNativeTenantAdmitted] = useState(false);
  const authCsrf = useRef<string | null>(null);
  const entryInFlight = useRef(false);
  const initialized = useRef(false);
  const sessionReadStatus = useRef<"ready" | "missing" | "restricted" | "failed">("failed");
  const [authenticated, setAuthenticated] = useState<boolean>(false);
  const [loading, setLoading] = useState<boolean>(true);
  const [subjectId, setSubjectId] = useState<string | null>(null);
  const [sessionId, setSessionId] = useState<string | null>(() => readStoredSessionId());
  const [audienceBotId, setAudienceBotId] = useState<string | null>(null);
  const [expiresAt, setExpiresAt] = useState<string | null>(null);
  const [sessionVersion, setSessionVersion] = useState<number>(1);
  const [capabilityVersion, setCapabilityVersion] = useState<number>(1);
  const [defaultTenantId, setDefaultTenantId] = useState<string | null>(
    () => readStoredScopeHint().tenantId,
  );
  const [defaultCommunityId, setDefaultCommunityId] = useState<string | null>(
    () => readStoredScopeHint().communityId,
  );
  const [sessionExpiredNotice, setSessionExpiredNotice] = useState<boolean>(false);
  const [lastError, setLastError] = useState<ApiError | null>(null);
  const [lastCorrelationId, setLastCorrelationId] = useState<string | null>(null);

  const clearLocalSession = useCallback((showExpiredNotice: boolean) => {
    setAuthenticated(false);
    setOwnerBootstrapRequired(false);
    setNativeBootstrapSession(false);
    setNativeProjectSetup(null);
    setNativeTenantAdmitted(false);
    authCsrf.current = null;
    setSubjectId(null);
    setSessionId(null);
    setAudienceBotId(null);
    setExpiresAt(null);
    setSessionVersion(1);
    setCapabilityVersion(1);
    setDefaultTenantId(null);
    setDefaultCommunityId(null);
    setSessionExpiredNotice(showExpiredNotice);
    writeStoredSessionId(null);
    writeStoredScopeHint(null, null);
  }, []);

  const handleUnauthenticated = useCallback(() => {
    clearLocalSession(true);
  }, [clearLocalSession]);

  const readSession = useCallback(async (): Promise<boolean> => {
    setLoading(true);
    sessionReadStatus.current = "failed";
    setNativeBootstrapSession(false);
    setNativeTenantAdmitted(false);
    try {
      const env = await callContract<SessionReadResult & {
        session_id?: string;
        owner_bootstrap_required?: boolean;
        scope_kind?: string;
        tenant_id?: string | null;
      }>("CR-02.session.read.v1", {
        request_id: newRequestId("sess-read"),
        scope: { kind: "GLOBAL_OWNER" },
        input: {},
      });
      if (bridgeInfo.isTelegram && (typeof env.result.session_id !== "string" || !env.result.session_id)) {
        clearLocalSession(false);
        setLastError({ code: "INVALID_RESPONSE", retryable: false });
        return false;
      }
      const nativeRestricted = bridgeInfo.isTelegram && env.result.purpose === "BOOTSTRAP_RESTRICTED";
      const pendingOwner = bridgeInfo.isTelegram && !nativeRestricted
        && env.result.owner_bootstrap_required === true;
      if (bridgeInfo.isTelegram && env.result.purpose !== "STANDARD" && !pendingOwner && !nativeRestricted) {
        // A restricted purpose is not proof of eligibility for Telegram owner
        // bootstrap. The server must explicitly identify that pending flow.
        clearLocalSession(false);
        sessionReadStatus.current = "restricted";
        setLastError({ code: "FORBIDDEN", retryable: false });
        return false;
      }
      setOwnerBootstrapRequired(pendingOwner);
      setNativeBootstrapSession(nativeRestricted);
      setAuthenticated(!pendingOwner && !nativeRestricted);
      sessionReadStatus.current = pendingOwner || nativeRestricted ? "restricted" : "ready";
      // Neither Create DATA nor ACTIVATED_PENDING_SESSION_COMMIT proves Tenant
      // admission. Require the actual current server session after commit.
      const tenantAdmitted = nativeProjectSetup !== null
        && env.result.purpose === "STANDARD" && env.result.scope_kind === "TENANT"
        && env.result.tenant_id === nativeProjectSetup.projectId;
      setNativeTenantAdmitted(tenantAdmitted);
      if (tenantAdmitted) {
        setDefaultTenantId(nativeProjectSetup.projectId);
        setDefaultCommunityId(nativeProjectSetup.communityId);
        writeStoredScopeHint(nativeProjectSetup.projectId, nativeProjectSetup.communityId);
      }
      if (typeof env.result.session_id === "string" && env.result.session_id) {
        setSessionId(env.result.session_id);
        writeStoredSessionId(env.result.session_id);
      }
      setSubjectId(env.result.subject_id);
      setAudienceBotId(env.result.audience_bot_id);
      setExpiresAt(env.result.expires_at);
      setCapabilityVersion(env.result.capability_version);
      if (typeof env.result.version === "number" && env.result.version >= 1) {
        setSessionVersion(env.result.version);
      }
      setSessionExpiredNotice(false);
      setLastError(null);
      setLastCorrelationId(env.correlation_id);
      return !pendingOwner && !nativeRestricted;
    } catch (rawErr) {
      const err = normalizeError(rawErr);
      if (err.httpStatus === 401 || err.code === "UNAUTHENTICATED" || err.code === "SESSION_EXPIRED") {
        sessionReadStatus.current = "missing";
        clearLocalSession(err.code === "SESSION_EXPIRED");
        setLastError(null);
      } else {
        setLastError(err);
        setLastCorrelationId(err.correlation_id ?? null);
      }
      return false;
    } finally {
      setLoading(false);
    }
  }, [bridgeInfo.isTelegram, clearLocalSession, nativeProjectSetup]);

  const createNativeProject = useCallback(async (name: string): Promise<boolean> => {
    if (!nativeBootstrapSession || !sessionId || entryInFlight.current) return false;
    const trimmed = name.trim();
    if (!trimmed || trimmed.length > 120) {
      setLastError({ code: "INVALID_REQUEST", retryable: false });
      return false;
    }
    entryInFlight.current = true;
    setLoading(true);
    setLastError(null);
    try {
      const env = await callContract<Record<string, unknown>>("CR-01.project.create.v1", {
        request_id: newRequestId("native-project"),
        idempotency_key: newRequestId("native-project-idem"),
        expected_version: 1,
        scope: { kind: "GLOBAL_OWNER" },
        input: { name: trimmed },
      }, { mutation: true });
      const data = env.result;
      if (typeof data.project_id !== "string" || !data.project_id || data.project_id.length > 128
          || typeof data.community_id !== "string" || !data.community_id || data.community_id.length > 128
          || typeof data.version !== "number" || !Number.isSafeInteger(data.version) || data.version < 1
          || data.state !== "STAGED" || data.resource_setup !== null
          || data.next_action !== "REGISTER_PRIMARY_RESOURCE" || data.tenant_authority !== false) {
        throw { code: "INVALID_RESPONSE", retryable: false } satisfies ApiError;
      }
      setNativeProjectSetup({ projectId: data.project_id, communityId: data.community_id,
        version: data.version, resourceId: null });
      setNativeTenantAdmitted(false);
      setLastCorrelationId(env.correlation_id);
      return true;
    } catch (rawErr) {
      const err = normalizeError(rawErr);
      setLastError(err);
      setLastCorrelationId(err.correlation_id ?? null);
      return false;
    } finally {
      entryInFlight.current = false;
      setLoading(false);
    }
  }, [nativeBootstrapSession, sessionId]);

  const establishWithTelegram = useCallback(async (): Promise<boolean> => {
    if (entryInFlight.current) return false;
    const initData = initTelegramBridge().rawInitData;
    if (!initData) return false;
    entryInFlight.current = true;
    setLoading(true);
    clearLocalSession(false);
    setLastError(null);
    try {
      const result = telegramAuthResult(await authRequest(
        "/v2/auth/telegram/webapp", { initData },
      ));
      authCsrf.current = result.csrf_token;
      setOwnerBootstrapRequired(result.owner_bootstrap_required);
      setSubjectId(result.subject_id);
      if (typeof result.session_id === "string" && result.session_id) {
        setSessionId(result.session_id);
        writeStoredSessionId(result.session_id);
      }
      // A server-authenticated bootstrap session must not open the normal app
      // or trigger home readers before the explicit owner action completes.
      if (result.owner_bootstrap_required) return false;
      return await readSession();
    } catch (rawErr) {
      setLastError(normalizeError(rawErr));
      return false;
    } finally {
      entryInFlight.current = false;
      setLoading(false);
    }
  }, [clearLocalSession, readSession]);

  const bootstrapOwner = useCallback(async (): Promise<boolean> => {
    if (!ownerBootstrapRequired || entryInFlight.current) return false;
    const csrf = getCsrfToken() ?? authCsrf.current;
    if (!csrf) {
      setLastError({ code: "FORBIDDEN", retryable: false });
      return false;
    }
    entryInFlight.current = true;
    setLoading(true);
    setLastError(null);
    try {
      await authRequest("/v2/auth/telegram/owner-bootstrap", {}, csrf);
      const ok = await readSession();
      if (ok) setOwnerBootstrapRequired(false);
      return ok;
    } catch (rawErr) {
      setLastError(normalizeError(rawErr));
      return false;
    } finally {
      entryInFlight.current = false;
      setLoading(false);
    }
  }, [ownerBootstrapRequired, readSession]);

  useEffect(() => {
    if (initialized.current) return;
    initialized.current = true;
    void (async () => {
      let synthetic = false;
      try {
        const runtime = await authRequest("/v2/runtime");
        const capabilities = runtime.capabilities;
        if (typeof runtime.environment !== "string" || !runtime.environment
            || !capabilities || typeof capabilities !== "object" || Array.isArray(capabilities)
            || typeof (capabilities as Record<string, unknown>).synthetic_personas !== "boolean") {
          throw { code: "INVALID_RESPONSE", retryable: false } satisfies ApiError;
        }
        setRuntimeEnvironment(runtime.environment);
        synthetic = runtime.environment === "synthetic"
          && (capabilities as Record<string, unknown>).synthetic_personas === true;
      } catch (rawErr) {
        // Missing/unknown runtime capability NEVER falls back to test entry.
        setLastError(normalizeError(rawErr));
      }
      const bridge = initTelegramBridge(synthetic);
      setBridgeInfo(bridge);
      setSyntheticEntryAvailable(bridge.isSyntheticLoopback);
      if (bridge.isTelegram) {
        // A valid cookie survives reload even when signed initData has already
        // been consumed. Only a definite missing/expired session starts auth.
        const existing = await readSession();
        if (!existing && sessionReadStatus.current === "missing") {
          await establishWithTelegram();
        }
      } else if (bridge.isSyntheticLoopback) {
        await readSession();
      } else {
        clearLocalSession(false);
        setLoading(false);
      }
    })();
  }, [clearLocalSession, establishWithTelegram, readSession]);

  const establishWithLaunchContext = useCallback(
    async (
      launchContext: string,
      botId: string,
      resourceId: string,
      scope: ScopeSelector = { kind: "GLOBAL_OWNER" },
      defaults?: { tenantId?: string | null; communityId?: string | null },
    ): Promise<boolean> => {
      setLoading(true);
      setLastError(null);
      try {
        const env = await callContract<SessionEstablishResult>(
          "CR-02.session.establish.v1",
          {
            request_id: newRequestId("sess-est"),
            scope,
            input: {
              launch_context: launchContext,
              bot_id: botId,
              resource_id: resourceId,
            },
            idempotency_key: newRequestId("idem-est"),
            expected_version: 1,
          },
          { mutation: false },
        );

        const nextTenant = defaults?.tenantId ?? (scope.kind === "TENANT" ? scope.tenant_id : null);
        const nextComm = defaults?.communityId ?? null;

        setAuthenticated(true);
        setSessionId(env.result.session_id);
        setSubjectId(env.result.subject_id);
        setAudienceBotId(env.result.audience_bot_id);
        setExpiresAt(env.result.expires_at);
        setSessionVersion(env.result.version);
        setDefaultTenantId(nextTenant);
        setDefaultCommunityId(nextComm);
        setSessionExpiredNotice(false);
        setLastError(null);
        setLastCorrelationId(env.correlation_id);
        writeStoredSessionId(env.result.session_id);
        writeStoredScopeHint(nextTenant, nextComm);
        return true;
      } catch (rawErr) {
        const err = normalizeError(rawErr);
        setLastError(err);
        setLastCorrelationId(err.correlation_id ?? null);
        return false;
      } finally {
        setLoading(false);
      }
    },
    [],
  );

  const establishWithPersona = useCallback(
    async (persona: SyntheticPersona): Promise<boolean> => {
      if (!syntheticEntryAvailable || runtimeEnvironment !== "synthetic") {
        setLastError({ code: "FORBIDDEN", retryable: false });
        return false;
      }
      setLoading(true);
      setLastError(null);
      try {
        const entry = await syntheticEntry(persona);
        return await establishWithLaunchContext(
          entry.launch_context,
          entry.bot_id,
          entry.resource_id,
          { kind: "TENANT", tenant_id: entry.default_tenant_id },
          {
            tenantId: entry.default_tenant_id,
            communityId: entry.default_community_id,
          },
        );
      } catch (rawErr) {
        const err = normalizeError(rawErr);
        setLastError(err);
        setLastCorrelationId(err.correlation_id ?? null);
        setLoading(false);
        return false;
      }
    },
    [establishWithLaunchContext, runtimeEnvironment, syntheticEntryAvailable],
  );

  const refreshSession = useCallback(async (): Promise<boolean> => {
    if (!authenticated || !sessionId) {
      return false;
    }
    setLoading(true);
    setLastError(null);
    try {
      const env = await callContract<SessionRefreshResult>(
        "CR-02.session.refresh.v1",
        {
          request_id: newRequestId("sess-ref"),
          scope: { kind: "GLOBAL_OWNER" },
          input: { session_id: sessionId },
          idempotency_key: newRequestId("idem-ref"),
          expected_version: sessionVersion,
        },
        { mutation: true },
      );
      setExpiresAt(env.result.expires_at);
      setSessionVersion(env.result.version);
      setLastCorrelationId(env.correlation_id);
      return true;
    } catch (rawErr) {
      const err = normalizeError(rawErr);
      setLastError(err);
      setLastCorrelationId(err.correlation_id ?? null);
      if (err.code === "UNAUTHENTICATED" || err.code === "SESSION_EXPIRED") {
        clearLocalSession(true);
      }
      return false;
    } finally {
      setLoading(false);
    }
  }, [authenticated, clearLocalSession, sessionId, sessionVersion]);

  const revokeSession = useCallback(async (): Promise<void> => {
    setLoading(true);
    setLastError(null);
    try {
      if (authenticated && sessionId) {
        await callContract<SessionRevokeResult>(
          "CR-02.session.revoke.v1",
          {
            request_id: newRequestId("sess-rev"),
            scope: { kind: "GLOBAL_OWNER" },
            input: { session_id: sessionId },
            idempotency_key: newRequestId("idem-rev"),
            expected_version: sessionVersion,
          },
          { mutation: true },
        );
      }
    } catch (rawErr) {
      const err = normalizeError(rawErr);
      setLastError(err);
      setLastCorrelationId(err.correlation_id ?? null);
    } finally {
      clearLocalSession(false);
      setLoading(false);
    }
  }, [authenticated, clearLocalSession, sessionId, sessionVersion]);

  const sessionKey = useMemo(() => {
    if (!authenticated || !subjectId) {
      return null;
    }
    return `${subjectId}:${sessionId ?? "cookie"}:v${sessionVersion}:c${capabilityVersion}`;
  }, [authenticated, capabilityVersion, sessionId, sessionVersion, subjectId]);

  const value: SessionContextValue = useMemo(
    () => ({
      runtimeEnvironment,
      syntheticEntryAvailable,
      ownerBootstrapRequired,
      nativeBootstrapSession,
      nativeProjectSetup,
      nativeTenantAdmitted,
      createNativeProject,
      establishWithTelegram,
      bootstrapOwner,
      authenticated,
      loading,
      subjectId,
      sessionId,
      sessionKey,
      audienceBotId,
      expiresAt,
      sessionVersion,
      capabilityVersion,
      defaultTenantId,
      defaultCommunityId,
      bridgeSource: bridgeInfo.source,
      bridgeInfo,
      sessionExpiredNotice,
      lastError,
      lastCorrelationId,
      establishWithPersona,
      establishWithLaunchContext,
      readSession,
      refreshSession,
      revokeSession,
      handleUnauthenticated,
    }),
    [
      runtimeEnvironment,
      syntheticEntryAvailable,
      ownerBootstrapRequired,
      nativeBootstrapSession,
      nativeProjectSetup,
      nativeTenantAdmitted,
      createNativeProject,
      establishWithTelegram,
      bootstrapOwner,
      audienceBotId,
      authenticated,
      bridgeInfo,
      capabilityVersion,
      defaultCommunityId,
      defaultTenantId,
      establishWithLaunchContext,
      establishWithPersona,
      expiresAt,
      handleUnauthenticated,
      lastCorrelationId,
      lastError,
      loading,
      readSession,
      refreshSession,
      revokeSession,
      sessionExpiredNotice,
      sessionId,
      sessionKey,
      sessionVersion,
      subjectId,
    ],
  );

  return <SessionContext.Provider value={value}>{children}</SessionContext.Provider>;
}

export function useSession(): SessionContextValue {
  const ctx = useContext(SessionContext);
  if (!ctx) {
    throw new Error("useSession must be used inside SessionProvider");
  }
  return ctx;
}
