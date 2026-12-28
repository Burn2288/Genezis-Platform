import { rotateWhenIdle, sessionFetch } from "../api/sessionBoundary";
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
  openInstalledTelegramProviderLogin,
  loadTelegramProviderClient,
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
  contractManifest = false,
): Promise<Record<string, unknown>> {
  const controller = new AbortController();
  const timer = globalThis.setTimeout(() => controller.abort(), 15_000);
  try {
    const headers: Record<string, string> = {};
    if (body !== undefined) headers["Content-Type"] = "application/json";
    if (csrf) headers["X-CSRF-Token"] = csrf;
    if (contractManifest) headers["X-Contract-Manifest"] = "2";
    const response = await sessionFetch(path, {
      method: body === undefined ? "GET" : "POST",
      credentials: "same-origin",
      cache: "no-store",
      headers,
      body: body === undefined ? undefined : JSON.stringify(body),
      signal: controller.signal,
    });
    if (!response.ok) {
      // Do not surface arbitrary response bodies from the credential exchange.
      if (path === "/v2/auth/telegram/webapp" && [403, 503].includes(response.status)) {
        const failure = await response.json().catch(() => null);
        const reason = failure?.entry_reason;
        if (response.status === 403 &&
            (reason === "PLATFORM_CLOSED_TEST" || reason === "PLATFORM_REGISTRATION_CLOSED")) {
          throw { code: reason, retryable: false, httpStatus: 403 } satisfies ApiError;
        }
        const notice = failure?.maintenance_notice;
        if (response.status === 503 && reason === "PLATFORM_MAINTENANCE" &&
            typeof notice === "string" && notice.trim() && notice.length <= 512) {
          throw { code: reason, maintenanceNotice: notice, retryable: true, httpStatus: 503 } satisfies ApiError;
        }
      }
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
  readonly resourceId: string | null;
}

export interface NativeRegistrationState {
  readonly phase: "CONFIRMED" | "AWAITING_APPROVAL" | "REGISTERED" | "COMPLETED" | "UNKNOWN";
  readonly commandId?: string;
  readonly challengeId?: string;
  readonly approvalId?: string;
  readonly resourceId?: string;
}
type NativeMutationCommand = "CR-01.resource.register.v1" | "CR-01.custody.intake.v1"
  | "CR-01.binding.stage.v1" | "CR-01.resource.control.verify.v1" | "CR-01.binding.activate.v1";
export interface NativeByobSetup {
  readonly resourceVersion: number;
  readonly custodyReceiptId: string | null;
  readonly receiptVersion: number | null;
  readonly botId: string | null;
  readonly bindingId: string | null;
  readonly bindingVersion: number | null;
  readonly evidenceId: string | null;
  readonly active: boolean;
}
interface PendingNativeRegistration {
  readonly commandId: NativeMutationCommand;
  readonly requestJson: string;
  readonly sessionId: string;
  readonly sessionVersion: number;
  challengeId?: string;
  proofId?: string;
  approvalId?: string;
  unknown: boolean;
}
export interface NativePrimaryResourceInput {
  readonly name: string;
  readonly resource_type: "GROUP" | "CHANNEL";
  readonly provider_chat_id?: string;
}

interface PrivateProviderContext {
  readonly contextRef: string;
  readonly audience: string;
  readonly clientId: string;
  readonly nonce: string;
  readonly csrf: string;
  readonly expiresAt: string;
  candidateReceiptId?: string;
  nominationReceiptId?: string;
  finalReceiptId?: string;
}
export interface ProviderBootstrapState {
  readonly state: "ISSUED" | "VERIFIED" | "BOUND" | "CONSUMED" | "EXPIRED" | "REVOKED" | "UNKNOWN";
  readonly expiresAt: string;
}

export interface FirstOwnerState {
  readonly phase: "CREATED" | "ENROLLING" | "FACTOR_READY" | "CONFIRMED" | "PROVED" | "ACTIVE" | "UNKNOWN";
  readonly enrollmentId?: string;
  readonly factorId?: string;
  readonly challengeId?: string;
  readonly proofId?: string;
  readonly approvalId?: string;
}
type FirstOwnerOp = "begin_first" | "complete_factor" | "confirm" | "prove" | "activate" | "review_first" | "approve";
export interface FirstOwnerInput {
  admissionId?: string;
  credential?: string;
  contextRef?: string;
  projectId?: string;
  enrollmentId?: string;
  approvalId?: string;
}

import { useIdle } from "./useIdle";

export interface SessionContextValue {
  readonly idle: ReturnType<typeof useIdle>;
  readonly operatorUI: boolean;
  readonly sessionOwner: boolean;
  readonly runtimeEnvironment: string | null;
  readonly providerBootstrap: ProviderBootstrapState | null;
  readonly providerBootstrapAvailable: boolean;
  readonly providerClientState: "IDLE" | "LOADING" | "READY" | "UNAVAILABLE";
  readonly providerNominationReady: boolean;
  readonly beginProviderBootstrap: () => Promise<boolean>;
  readonly launchProviderLogin: () => Promise<boolean>;
  readonly readProviderBootstrapStatus: () => Promise<boolean>;
  readonly bindProviderBootstrap: () => Promise<boolean>;
  readonly consumeProviderBootstrap: () => Promise<boolean>;
  readonly syntheticEntryAvailable: boolean;
  readonly ownerBootstrapRequired: boolean;
  readonly nativeBootstrapSession: boolean;
  readonly nativeProjectSetup: NativeProjectSetup | null;
  readonly bootstrapContextRef: string | null;
  readonly firstOwner: FirstOwnerState | null;
  readonly firstOwnerReview: { admissionId?: string; approvalId?: string } | null;
  readonly runFirstOwner: (op: FirstOwnerOp, input?: FirstOwnerInput) => Promise<boolean>;
  readonly nativeTenantAdmitted: boolean;
  readonly createNativeProject: (name: string) => Promise<boolean>;
  readonly nativeRegistration: NativeRegistrationState | null;
  readonly nativeByobSetup: NativeByobSetup | null;
  readonly confirmNativeCustody: (token: string) => Promise<boolean>;
  readonly confirmNativeBindingStage: () => Promise<boolean>;
  readonly confirmNativeControl: (chatId: string) => Promise<boolean>;
  readonly confirmNativeBindingActivation: () => Promise<boolean>;
  readonly nativeReviewerApprovalId: string | null;
  readonly confirmNativeRegistration: (input: NativePrimaryResourceInput) => Promise<boolean>;
  readonly proveNativeRegistration: (factorId: string, credential: string) => Promise<boolean>;
  readonly consumeNativeRegistration: () => Promise<boolean>;
  readonly approveNativeRegistration: (approvalId: string, credential: string) => Promise<boolean>;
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
  readonly retryEntry: () => Promise<boolean>;
  readonly sessionExpiredNotice: boolean;
  readonly logoutNotice: "confirmed" | "unconfirmed" | null;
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
  const operatorRuntime = useRef(false);
  const [operatorUI, setOperatorUI] = useState(false);
  const [sessionOwner, setSessionOwner] = useState(false);
  const [runtimeEnvironment, setRuntimeEnvironment] = useState<string | null>(null);
  // Public selector must be supplied by current server config, never query,
  // WebApp user data, a synthetic constant, or an entered assertion/reference.
  const [providerBootstrapAudience, setProviderBootstrapAudience] = useState<string | null>(null);
  const [providerBootstrap, setProviderBootstrap] = useState<ProviderBootstrapState | null>(null);
  const [providerClientState, setProviderClientState] = useState<"IDLE" | "LOADING" | "READY" | "UNAVAILABLE">("IDLE");
  useEffect(() => {
    if (providerBootstrap?.state !== "ISSUED") return;
    let cancelled = false;
    setProviderClientState("LOADING");
    void loadTelegramProviderClient().then(
      () => { if (!cancelled) setProviderClientState("READY"); },
      () => { if (!cancelled) setProviderClientState("UNAVAILABLE"); },
    );
    return () => { cancelled = true; };
  }, [providerBootstrap?.state]);
  const [bootstrapContextRef, setBootstrapContextRef] = useState<string | null>(null);
  const [firstOwner, setFirstOwner] = useState<FirstOwnerState | null>(null);
  const [firstOwnerReview, setFirstOwnerReview] = useState<{ admissionId?: string; approvalId?: string } | null>(null);
  const firstOwnerChallenge = useRef<string | null>(null);
  const providerContext = useRef<PrivateProviderContext | null>(null);
  const providerBusy = useRef(false);
  const [syntheticEntryAvailable, setSyntheticEntryAvailable] = useState(false);
  const [ownerBootstrapRequired, setOwnerBootstrapRequired] = useState(false);
  const [nativeBootstrapSession, setNativeBootstrapSession] = useState(false);
  const [nativeProjectSetup, setNativeProjectSetup] = useState<NativeProjectSetup | null>(null);
  const [nativeTenantAdmitted, setNativeTenantAdmitted] = useState(false);
  const [nativeRegistration, setNativeRegistration] = useState<NativeRegistrationState | null>(null);
  const [nativeByobSetup, setNativeByobSetup] = useState<NativeByobSetup | null>(null);
  const [nativeReviewerApprovalId, setNativeReviewerApprovalId] = useState<string | null>(null);
  // Future mutation bytes and proof selectors stay in this tab only. Never put
  // them in storage/URLs or send the owner's request to the reviewer.
  const nativePending = useRef<PendingNativeRegistration | null>(null);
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
  const [viewVersion, setViewVersion] = useState(1);
  const [capabilityVersion, setCapabilityVersion] = useState<number>(1);
  const [defaultTenantId, setDefaultTenantId] = useState<string | null>(
    () => readStoredScopeHint().tenantId,
  );
  const [defaultCommunityId, setDefaultCommunityId] = useState<string | null>(
    () => readStoredScopeHint().communityId,
  );
  const [sessionExpiredNotice, setSessionExpiredNotice] = useState<boolean>(false);
  const [logoutNotice, setLogoutNotice] = useState<"confirmed" | "unconfirmed" | null>(null);
  const [lastError, setLastError] = useState<ApiError | null>(null);
  const [lastCorrelationId, setLastCorrelationId] = useState<string | null>(null);

  const clearLocalSession = useCallback((showExpiredNotice: boolean) => {
    setSessionOwner(false);
    setAuthenticated(false);
    setOwnerBootstrapRequired(false);
    setNativeBootstrapSession(false);
    setBootstrapContextRef(null);
    setFirstOwner(null);
    setFirstOwnerReview(null);
    firstOwnerChallenge.current = null;
    setNativeProjectSetup(null);
    setNativeTenantAdmitted(false);
    nativePending.current = null;
    setNativeRegistration(null);
    setNativeByobSetup(null);
    setNativeReviewerApprovalId(null);
    authCsrf.current = null;
    setSubjectId(null);
    setSessionId(null);
    setAudienceBotId(null);
    setExpiresAt(null);
    setSessionVersion(1);
    setViewVersion(1);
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
        role?: string;
        session_id?: string;
        owner_bootstrap_required?: boolean;
        scope_kind?: string;
        tenant_id?: string | null;
        bootstrap_context_ref?: string | null;
        csrf_token?: string;
      }>("CR-02.session.read.v1", {
        request_id: newRequestId("sess-read"),
        scope: { kind: "GLOBAL_OWNER" },
        input: {},
      });
      if (operatorRuntime.current && (typeof env.result.subject_id !== "string" || !env.result.subject_id ||
          typeof env.result.session_id !== "string" || !env.result.session_id ||
          env.result.purpose !== "STANDARD")) {
        clearLocalSession(false);
        setLastError({ code: "INVALID_RESPONSE", retryable: false });
        return false;
      }
      if (bridgeInfo.isTelegram && (typeof env.result.session_id !== "string" || !env.result.session_id)) {
        clearLocalSession(false);
        setLastError({ code: "INVALID_RESPONSE", retryable: false });
        return false;
      }
      const nativeRestricted = env.result.purpose === "BOOTSTRAP_RESTRICTED";
      setBootstrapContextRef(typeof env.result.bootstrap_context_ref === "string" && env.result.bootstrap_context_ref
        ? env.result.bootstrap_context_ref : null);
      authCsrf.current = typeof env.result.csrf_token === "string" ? env.result.csrf_token : null;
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
      setSessionOwner(env.result.purpose === "STANDARD" && env.result.role === "owner");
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
        if (env.result.version !== sessionVersion) setViewVersion(env.result.version);
      }
      setSessionExpiredNotice(false);
      setLogoutNotice(null);
      setLastError(null);
      setLastCorrelationId(env.correlation_id);
      return !pendingOwner && !nativeRestricted;
    } catch (rawErr) {
      const err = normalizeError(rawErr);
      if (err.httpStatus === 401 || err.code === "UNAUTHENTICATED" || err.code === "SESSION_EXPIRED") {
        sessionReadStatus.current = "missing";
        clearLocalSession(err.code === "SESSION_EXPIRED" || (operatorRuntime.current && authenticated));
        setLastError(null);
      } else {
        setLastError(err);
        setLastCorrelationId(err.correlation_id ?? null);
      }
      return false;
    } finally {
      setLoading(false);
    }
  }, [authenticated, bridgeInfo.isTelegram, clearLocalSession, nativeProjectSetup, sessionVersion]);

  const createNativeProject = useCallback(async (name: string): Promise<boolean> => {
    if (runtimeEnvironment !== "pilot" || !nativeBootstrapSession || !sessionId || entryInFlight.current || firstOwner?.phase === "UNKNOWN" || nativeProjectSetup) return false;
    const trimmed = name.trim();
    if (!trimmed || trimmed.length > 120) {
      setLastError({ code: "INVALID_REQUEST", retryable: false });
      return false;
    }
    entryInFlight.current = true;
    setLoading(true);
    setLastError(null);
    try {
      if (!bootstrapContextRef || !authCsrf.current) return false;
      const env = await authRequest("/v2/identity/bootstrap/first-owner", {
        request_id: newRequestId("first-owner-create"), pre_session_context_ref: bootstrapContextRef,
        command: { op: "create", name: trimmed },
      }, authCsrf.current);
      const data = env.result as Record<string, unknown>;
      if (!data || typeof data.project_id !== "string" || !data.project_id || data.project_id.length > 128
          || typeof data.community_id !== "string" || !data.community_id || data.community_id.length > 128
          || typeof data.version !== "number" || !Number.isSafeInteger(data.version) || data.version < 1
          || data.state !== "STAGED" || data.resource_setup !== null
          || data.next_action !== "REGISTER_PRIMARY_RESOURCE" || data.tenant_authority !== false) {
        throw { code: "UNKNOWN", unknown: true, retryable: false } satisfies ApiError;
      }
      setNativeProjectSetup({ projectId: data.project_id, communityId: data.community_id,
        version: data.version, resourceId: null });
      setNativeTenantAdmitted(false);
      setFirstOwner({ phase: "CREATED" });
      setLastCorrelationId(typeof env.correlation_id === "string" ? env.correlation_id : null);
      return true;
    } catch (rawErr) {
      const err = normalizeError(rawErr);
      if (err.unknown) setFirstOwner({ phase: "UNKNOWN" });
      setLastError(err);
      setLastCorrelationId(err.correlation_id ?? null);
      return false;
    } finally {
      entryInFlight.current = false;
      setLoading(false);
    }
  }, [bootstrapContextRef, firstOwner?.phase, nativeBootstrapSession, nativeProjectSetup, runtimeEnvironment, sessionId]);

  const runFirstOwner = useCallback(async (op: FirstOwnerOp, input: FirstOwnerInput = {}): Promise<boolean> => {
    if (runtimeEnvironment !== "pilot" || !sessionId || !authCsrf.current || entryInFlight.current
        || firstOwner?.phase === "UNKNOWN") return false;
    const reviewer = op === "review_first" || op === "approve";
    const contextRef = reviewer ? input.contextRef : bootstrapContextRef;
    const validId = (v: unknown): v is string => typeof v === "string" && v.length > 0 && v.length <= 256;
    if (!validId(contextRef)) return false;
    let command: Record<string, unknown>;
    const projectId = nativeProjectSetup?.projectId;
    if (op === "review_first") {
      if (!input.credential) return false;
      command = { op, credential: input.credential };
    } else if (op === "approve") {
      if (!validId(input.projectId) || !validId(input.enrollmentId) || !validId(input.approvalId) || !input.credential) return false;
      command = { op, project_id: input.projectId, enrollment_id: input.enrollmentId,
        approval_id: input.approvalId, credential: input.credential };
    } else {
      if (!nativeBootstrapSession || !projectId || !firstOwner) return false;
      if (op === "begin_first" && firstOwner.phase === "CREATED" && validId(input.admissionId)) {
        command = { op, admission_id: input.admissionId };
      } else if (op === "complete_factor" && firstOwner.phase === "ENROLLING" && firstOwnerChallenge.current && input.credential) {
        command = { op, enrollment_id: firstOwner.enrollmentId, challenge_response: firstOwnerChallenge.current, credential: input.credential };
      } else if (op === "confirm" && firstOwner.phase === "FACTOR_READY") {
        command = { op, project_id: projectId, enrollment_id: firstOwner.enrollmentId };
      } else if (op === "prove" && firstOwner.phase === "CONFIRMED" && input.credential) {
        command = { op, project_id: projectId, enrollment_id: firstOwner.enrollmentId,
          challenge_id: firstOwner.challengeId, factor_id: firstOwner.factorId, credential: input.credential };
      } else if (op === "activate" && firstOwner.phase === "PROVED") {
        command = { op, project_id: projectId, enrollment_id: firstOwner.enrollmentId,
          proof_id: firstOwner.proofId, approval_id: firstOwner.approvalId };
      } else return false;
    }
    entryInFlight.current = true; setLoading(true); setLastError(null);
    try {
      const env = await authRequest("/v2/identity/bootstrap/first-owner", {
        request_id: newRequestId(`first-owner-${op}`), pre_session_context_ref: contextRef, command,
      }, authCsrf.current);
      const data = env.result as Record<string, unknown> | undefined;
      const invalid = () => { throw { code: "UNKNOWN", unknown: true, retryable: false } satisfies ApiError; };
      if (!data) return invalid();
      if (op === "review_first") {
        if (!validId(data.admission_id) || data.state !== "ISSUED" || data.tenant_authority !== false) return invalid();
        setFirstOwnerReview({ admissionId: data.admission_id });
      } else if (op === "approve") {
        if (data.approval_id !== input.approvalId || data.state !== "APPROVED" || data.tenant_authority !== false) return invalid();
        setFirstOwnerReview({ approvalId: data.approval_id as string });
      } else if (op === "begin_first") {
        if (!validId(data.enrollment_id) || !validId(data.challenge_id) || typeof data.challenge !== "string" || !data.challenge || data.tenant_authority !== false) return invalid();
        firstOwnerChallenge.current = data.challenge;
        setFirstOwner({ phase: "ENROLLING", enrollmentId: data.enrollment_id });
      } else if (op === "complete_factor") {
        if (data.enrollment_id !== firstOwner?.enrollmentId || !validId(data.factor_id) || data.state !== "VERIFIED" || data.tenant_authority !== false) return invalid();
        firstOwnerChallenge.current = null;
        setFirstOwner({ ...firstOwner, phase: "FACTOR_READY", factorId: data.factor_id });
      } else if (op === "confirm") {
        if (!validId(data.challenge_id) || !validId(data.confirmation_id) || data.tenant_authority !== false) return invalid();
        setFirstOwner({ ...firstOwner, phase: "CONFIRMED", challengeId: data.challenge_id });
      } else if (op === "prove") {
        if (!validId(data.proof_id) || !validId(data.approval_id) || data.approval_state !== "PENDING" || data.tenant_authority !== false) return invalid();
        setFirstOwner({ ...firstOwner, phase: "PROVED", proofId: data.proof_id, approvalId: data.approval_id });
      } else {
        if (data.project_id !== projectId || data.scope_kind !== "TENANT" || data.tenant_id !== projectId
            || data.tenant_authority !== true || data.state !== "ACTIVE") return invalid();
        setFirstOwner({ ...firstOwner, phase: "ACTIVE" });
        firstOwnerChallenge.current = null;
        await readSession();
      }
      setLastCorrelationId(typeof env.correlation_id === "string" ? env.correlation_id : null);
      return true;
    } catch (rawErr) {
      const err = normalizeError(rawErr);
      if (err.unknown) { setFirstOwner({ ...firstOwner, phase: "UNKNOWN" }); firstOwnerChallenge.current = null; }
      setLastError(err); setLastCorrelationId(err.correlation_id ?? null); return false;
    } finally {
      delete command.credential; delete command.challenge_response; input.credential = undefined;
      entryInFlight.current = false; setLoading(false);
    }
  }, [bootstrapContextRef, firstOwner, nativeBootstrapSession, nativeProjectSetup, readSession, runtimeEnvironment, sessionId]);

  useEffect(() => {
    const pending = nativePending.current;
    if (pending && (pending.sessionId !== sessionId || pending.sessionVersion !== sessionVersion)) {
      nativePending.current = null;
      setNativeRegistration(null);
    }
  }, [sessionId, sessionVersion]);

  const nativeError = useCallback((rawErr: unknown, pending?: PendingNativeRegistration) => {
    const err = normalizeError(rawErr);
    setLastError(err);
    setLastCorrelationId(err.correlation_id ?? null);
    if (pending && nativePending.current === pending && err.unknown) {
      pending.unknown = true;
      setNativeRegistration({ phase: "UNKNOWN", commandId: pending.commandId, approvalId: pending.approvalId });
    }
  }, []);

  const confirmNativeAction = useCallback(async (commandId: NativeMutationCommand,
    input: Record<string, unknown>, expectedVersion: number): Promise<boolean> => {
    if (runtimeEnvironment !== "pilot" || !authenticated || !nativeTenantAdmitted
        || !nativeProjectSetup || !sessionId || !Number.isSafeInteger(expectedVersion) || expectedVersion < 1
        || nativePending.current || entryInFlight.current) return false;
    const request = {
      request_id: newRequestId("native-mutation"),
      idempotency_key: newRequestId("native-mutation-idem"), expected_version: expectedVersion,
      scope: { kind: "TENANT", tenant_id: nativeProjectSetup.projectId }, input,
    };
    const pending: PendingNativeRegistration = {
      commandId, requestJson: JSON.stringify(request), sessionId, sessionVersion, unknown: false,
    };
    nativePending.current = pending;
    entryInFlight.current = true;
    setLoading(true); setLastError(null); setNativeRegistration(null);
    try {
      const env = await callContract<Record<string, unknown>>("CR-14.assurance.establish.v1", {
        request_id: newRequestId("native-confirm"), scope: request.scope,
        input: { op: "confirm", command_id: pending.commandId, request: JSON.parse(pending.requestJson) },
      }, { mutation: true });
      if (typeof env.result.challenge_id !== "string" || !env.result.challenge_id
          || typeof env.result.intent_id !== "string" || env.result.next_action !== "PROVE") {
        throw { code: "UNKNOWN", retryable: false, unknown: true } satisfies ApiError;
      }
      if (nativePending.current !== pending) return false;
      pending.challengeId = env.result.challenge_id;
      setNativeRegistration({ phase: "CONFIRMED", commandId: pending.commandId, challengeId: pending.challengeId });
      return true;
    } catch (rawErr) {
      nativeError(rawErr, pending);
      if (!pending.unknown && nativePending.current === pending) nativePending.current = null;
      return false;
    } finally { entryInFlight.current = false; setLoading(false); }
  }, [authenticated, nativeError, nativeProjectSetup, nativeTenantAdmitted, runtimeEnvironment, sessionId, sessionVersion]);

  const confirmNativeRegistration = useCallback(async (input: NativePrimaryResourceInput): Promise<boolean> => {
    if (!nativeProjectSetup || nativeProjectSetup.resourceId) return false;
    const name = input.name.trim();
    if (!name || name.length > 120 || !["GROUP", "CHANNEL"].includes(input.resource_type)) return false;
    const mutationInput: Record<string, unknown> = {
      community_id: nativeProjectSetup.communityId, name, resource_type: input.resource_type,
    };
    if (input.provider_chat_id !== undefined) mutationInput.provider_chat_id = input.provider_chat_id;
    return confirmNativeAction("CR-01.resource.register.v1", mutationInput, 1);
  }, [confirmNativeAction, nativeProjectSetup]);

  const confirmNativeCustody = useCallback(async (token: string): Promise<boolean> => {
    if (!nativeProjectSetup?.resourceId || !nativeByobSetup || nativeByobSetup.custodyReceiptId || !token) return false;
    try {
      return await confirmNativeAction("CR-01.custody.intake.v1", {
        resource_id: nativeProjectSetup.resourceId, token, purpose: "STAGE",
      }, nativeByobSetup.resourceVersion);
    } finally { token = ""; }
  }, [confirmNativeAction, nativeByobSetup, nativeProjectSetup]);

  const confirmNativeBindingStage = useCallback(async (): Promise<boolean> => {
    if (!nativeProjectSetup?.resourceId || !nativeByobSetup?.custodyReceiptId
        || !nativeByobSetup.receiptVersion || nativeByobSetup.bindingId) return false;
    return confirmNativeAction("CR-01.binding.stage.v1", {
      resource_id: nativeProjectSetup.resourceId, custody_receipt_id: nativeByobSetup.custodyReceiptId,
      expected_receipt_version: nativeByobSetup.receiptVersion,
    }, nativeByobSetup.resourceVersion);
  }, [confirmNativeAction, nativeByobSetup, nativeProjectSetup]);

  const confirmNativeControl = useCallback(async (chatId: string): Promise<boolean> => {
    if (!nativeProjectSetup?.resourceId || !nativeByobSetup?.bindingId || nativeByobSetup.evidenceId
        || !/^-[1-9][0-9]*$/.test(chatId)) return false;
    return confirmNativeAction("CR-01.resource.control.verify.v1", {
      resource_id: nativeProjectSetup.resourceId, provider_chat_id: chatId,
    }, nativeByobSetup.resourceVersion);
  }, [confirmNativeAction, nativeByobSetup, nativeProjectSetup]);

  const confirmNativeBindingActivation = useCallback(async (): Promise<boolean> => {
    if (!nativeByobSetup?.bindingId || !nativeByobSetup.bindingVersion || !nativeByobSetup.evidenceId || nativeByobSetup.active) return false;
    return confirmNativeAction("CR-01.binding.activate.v1", {
      intent: "BINDING", binding_id: nativeByobSetup.bindingId, verification_id: nativeByobSetup.evidenceId,
    }, nativeByobSetup.bindingVersion);
  }, [confirmNativeAction, nativeByobSetup]);

  const proveNativeRegistration = useCallback(async (factorId: string, credential: string): Promise<boolean> => {
    const pending = nativePending.current;
    if (runtimeEnvironment !== "pilot" || !authenticated || !nativeTenantAdmitted || !pending
        || pending.unknown || !pending.challengeId || pending.proofId || entryInFlight.current
        || pending.sessionId !== sessionId || pending.sessionVersion !== sessionVersion
        || !factorId || factorId.length > 128 || !credential) return false;
    entryInFlight.current = true;
    setLoading(true); setLastError(null);
    try {
      const request = JSON.parse(pending.requestJson) as Record<string, unknown>;
      const env = await callContract<Record<string, unknown>>("CR-14.assurance.establish.v1", {
        request_id: newRequestId("native-prove"), scope: request.scope,
        input: { op: "prove", command_id: pending.commandId, request,
          challenge_id: pending.challengeId, factor_id: factorId, credential },
      }, { mutation: true });
      if (typeof env.result.proof_id !== "string" || !env.result.proof_id
          || env.result.reference_id !== env.result.proof_id
          || typeof env.result.approval_id !== "string" || !env.result.approval_id
          || env.result.approval_status !== "PENDING" || env.result.next_action !== "APPROVE") {
        throw { code: "UNKNOWN", retryable: false, unknown: true } satisfies ApiError;
      }
      if (nativePending.current !== pending) return false;
      pending.proofId = env.result.proof_id; pending.approvalId = env.result.approval_id;
      setNativeRegistration({ phase: "AWAITING_APPROVAL", commandId: pending.commandId, approvalId: pending.approvalId });
      return true;
    } catch (rawErr) { nativeError(rawErr, pending); return false; }
    finally { credential = ""; entryInFlight.current = false; setLoading(false); }
  }, [authenticated, nativeError, nativeTenantAdmitted, runtimeEnvironment, sessionId, sessionVersion]);

  const consumeNativeRegistration = useCallback(async (): Promise<boolean> => {
    const pending = nativePending.current;
    if (runtimeEnvironment !== "pilot" || !authenticated || !nativeTenantAdmitted || !nativeProjectSetup
        || !pending || pending.unknown || !pending.proofId || !pending.approvalId || entryInFlight.current
        || pending.sessionId !== sessionId || pending.sessionVersion !== sessionVersion) return false;
    entryInFlight.current = true;
    setLoading(true); setLastError(null);
    try {
      // Preserve ALL future-mutation fields exactly; only add proof selectors.
      const request = JSON.parse(pending.requestJson) as Record<string, unknown>;
      request.security_references = { proof_id: pending.proofId, approval_ids: [pending.approvalId] };
      const env = await callContract<Record<string, unknown>>(pending.commandId, request, { mutation: true });
      if (nativePending.current !== pending) return false;
      const data = env.result;
      const id = (value: unknown): value is string => typeof value === "string" && value.length > 0 && value.length <= 128;
      const version = (value: unknown): value is number => typeof value === "number" && Number.isSafeInteger(value) && value > 0;
      const invalid = () => { throw { code: "UNKNOWN", retryable: false, unknown: true } satisfies ApiError; };
      if (pending.commandId === "CR-01.resource.register.v1") {
        if (!id(data.resource_id) || data.community_id !== nativeProjectSetup.communityId
            || data.role !== "PRIMARY" || !version(data.version)) return invalid();
        setNativeProjectSetup({ ...nativeProjectSetup, resourceId: data.resource_id });
        setNativeByobSetup({ resourceVersion: data.version, custodyReceiptId: null, receiptVersion: null,
          botId: null, bindingId: null, bindingVersion: null, evidenceId: null, active: false });
        setNativeRegistration({ phase: "REGISTERED", commandId: pending.commandId, resourceId: data.resource_id });
      } else {
        if (!nativeByobSetup || !nativeProjectSetup.resourceId) return invalid();
        if (pending.commandId === "CR-01.custody.intake.v1") {
          if (!id(data.custody_receipt_id) || !id(data.bot_id) || !version(data.receipt_version)
              || data.state !== "STORED" || data.receipt_usable !== true) return invalid();
          setNativeByobSetup({ ...nativeByobSetup, custodyReceiptId: data.custody_receipt_id,
            receiptVersion: data.receipt_version, botId: data.bot_id });
        } else if (pending.commandId === "CR-01.binding.stage.v1") {
          if (!id(data.binding_id) || !version(data.version) || !version(data.receipt_version)
              || !version(data.resource_version) || data.state !== "STAGED"
              || data.custody_receipt_id !== nativeByobSetup.custodyReceiptId
              || data.resource_id !== nativeProjectSetup.resourceId || data.bot_id !== nativeByobSetup.botId) return invalid();
          setNativeByobSetup({ ...nativeByobSetup, bindingId: data.binding_id, bindingVersion: data.version,
            receiptVersion: data.receipt_version, resourceVersion: data.resource_version });
        } else if (pending.commandId === "CR-01.resource.control.verify.v1") {
          if (data.resource_id !== nativeProjectSetup.resourceId || data.state !== "VERIFIED"
              || !id(data.evidence_id) || !version(data.version)) return invalid();
          setNativeByobSetup({ ...nativeByobSetup, evidenceId: data.evidence_id, resourceVersion: data.version });
        } else {
          if (data.binding_id !== nativeByobSetup.bindingId || data.state !== "ACTIVE"
              || data.intent !== "BINDING" || !version(data.version)) return invalid();
          setNativeByobSetup({ ...nativeByobSetup, bindingVersion: data.version, active: true });
        }
        setNativeRegistration({ phase: "COMPLETED", commandId: pending.commandId });
      }
      nativePending.current = null;
      return true;
    } catch (rawErr) { nativeError(rawErr, pending); return false; }
    finally { entryInFlight.current = false; setLoading(false); }
  }, [authenticated, nativeByobSetup, nativeError, nativeProjectSetup, nativeTenantAdmitted, runtimeEnvironment, sessionId, sessionVersion]);

  const approveNativeRegistration = useCallback(async (approvalId: string, credential: string): Promise<boolean> => {
    if (runtimeEnvironment !== "pilot" || !authenticated || !sessionId || entryInFlight.current
        || !approvalId || approvalId.length > 128 || !credential) return false;
    entryInFlight.current = true;
    setLoading(true); setLastError(null); setNativeReviewerApprovalId(null);
    try {
      const env = await callContract<Record<string, unknown>>("CR-14.assurance.approve.v1", {
        request_id: newRequestId("native-review"), scope: { kind: "GLOBAL_OWNER" },
        input: { op: "approve", approval_id: approvalId, credential },
      }, { mutation: true });
      if (env.result.approval_id !== approvalId || env.result.state !== "APPROVED"
          || env.result.next_action !== "PROCEED") {
        throw { code: "UNKNOWN", retryable: false, unknown: true } satisfies ApiError;
      }
      setNativeReviewerApprovalId(approvalId);
      return true;
    } catch (rawErr) { nativeError(rawErr); return false; }
    finally { credential = ""; entryInFlight.current = false; setLoading(false); }
  }, [authenticated, nativeError, runtimeEnvironment, sessionId]);

  const providerFailure = useCallback((rawErr: unknown, context?: PrivateProviderContext) => {
    const err = normalizeError(rawErr);
    setLastError(err);
    if (err.unknown && context && providerContext.current === context) {
      setProviderBootstrap({ state: "UNKNOWN", expiresAt: context.expiresAt });
    }
  }, []);

  const beginProviderBootstrap = useCallback(async (): Promise<boolean> => {
    if (runtimeEnvironment !== "pilot" || !providerBootstrapAudience || providerContext.current || providerBusy.current) return false;
    providerBusy.current = true; setLoading(true); setLastError(null);
    try {
      const result = await authRequest("/v2/identity/bootstrap/telegram/begin", {
        request_id: newRequestId("provider-begin"), bootstrap_audience: providerBootstrapAudience,
      });
      if (typeof result.pre_session_context_ref !== "string" || !result.pre_session_context_ref || result.pre_session_context_ref.length > 128
          || typeof result.client_id !== "string" || !/^[1-9][0-9]{0,19}$/.test(result.client_id)
          || typeof result.nonce !== "string" || !/^[A-Za-z0-9_-]{43}$/.test(result.nonce)
          || typeof result.csrf_token !== "string" || !/^[A-Za-z0-9_-]{43}$/.test(result.csrf_token)
          || typeof result.expires_at !== "string" || !result.expires_at.endsWith("Z") || !Number.isFinite(Date.parse(result.expires_at))) {
        throw { code: "UNKNOWN", retryable: false, unknown: true } satisfies ApiError;
      }
      providerContext.current = { contextRef: result.pre_session_context_ref, audience: providerBootstrapAudience,
        clientId: result.client_id, nonce: result.nonce, csrf: result.csrf_token, expiresAt: result.expires_at };
      setProviderBootstrap({ state: "ISSUED", expiresAt: result.expires_at });
      return true;
    } catch (rawErr) { providerFailure(rawErr); return false; }
    finally { providerBusy.current = false; setLoading(false); }
  }, [providerBootstrapAudience, providerFailure, runtimeEnvironment]);

  // Only the installed nonce-capable provider adapter feeds this private
  // transport. No token textbox, URL parsing, user hints or WebApp substitute.
  const verifyProviderIdToken = useCallback(async (idToken: string): Promise<boolean> => {
    const context = providerContext.current;
    if (!context || providerBusy.current || providerBootstrap?.state !== "ISSUED") return false;
    if (idToken.length < 32 || idToken.length > 16384 || !/^[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+$/.test(idToken)) return false;
    providerBusy.current = true; setLoading(true); setLastError(null);
    try {
      const result = await authRequest("/v2/identity/bootstrap/telegram/verify", {
        request_id: newRequestId("provider-verify"), pre_session_context_ref: context.contextRef, id_token: idToken,
      }, context.csrf);
      if (typeof result.candidate_receipt_id !== "string" || !result.candidate_receipt_id
          || typeof result.expires_at !== "string" || !result.expires_at.endsWith("Z")) {
        throw { code: "UNKNOWN", retryable: false, unknown: true } satisfies ApiError;
      }
      if (providerContext.current !== context) return false;
      context.candidateReceiptId = result.candidate_receipt_id;
      setProviderBootstrap({ state: "VERIFIED", expiresAt: result.expires_at });
      return true;
    } catch (rawErr) { providerFailure(rawErr, context); return false; }
    finally { idToken = ""; providerBusy.current = false; setLoading(false); }
  }, [providerBootstrap?.state, providerFailure]);

  const launchProviderLogin = useCallback(async (): Promise<boolean> => {
    const context = providerContext.current;
    if (runtimeEnvironment !== "pilot" || !context || providerBusy.current || providerBootstrap?.state !== "ISSUED") return false;
    providerBusy.current = true; setLoading(true); setLastError(null);
    let idToken = "";
    try {
      idToken = await openInstalledTelegramProviderLogin(context.clientId, context.nonce);
      if (providerContext.current !== context) return false;
      providerBusy.current = false;
      return await verifyProviderIdToken(idToken);
    } catch (rawErr) { providerFailure(rawErr, context); return false; }
    finally { idToken = ""; providerBusy.current = false; setLoading(false); }
  }, [providerBootstrap?.state, providerFailure, runtimeEnvironment, verifyProviderIdToken]);

  const readProviderBootstrapStatus = useCallback(async (): Promise<boolean> => {
    const context = providerContext.current;
    if (!context || providerBusy.current) return false;
    providerBusy.current = true; setLoading(true); setLastError(null);
    try {
      const result = await authRequest("/v2/identity/bootstrap/telegram/status", {
        request_id: newRequestId("provider-status"), pre_session_context_ref: context.contextRef,
      }, context.csrf);
      const states = ["ISSUED", "VERIFIED", "BOUND", "CONSUMED", "EXPIRED", "REVOKED"] as const;
      if (result.pre_session_context_ref !== context.contextRef || !states.includes(result.state as typeof states[number])
          || typeof result.expires_at !== "string") throw { code: "INVALID_RESPONSE", retryable: false } satisfies ApiError;
      if (providerContext.current !== context) return false;
      for (const [field, key] of [["candidate_receipt_id", "candidateReceiptId"], ["nomination_receipt_id", "nominationReceiptId"],
        ["provider_assertion_receipt_id", "finalReceiptId"]] as const) {
        if (result[field] !== null && (typeof result[field] !== "string" || !result[field] || (result[field] as string).length > 128)) {
          throw { code: "INVALID_RESPONSE", retryable: false } satisfies ApiError;
        }
        context[key] = typeof result[field] === "string" ? result[field] as string : undefined;
      }
      if (["VERIFIED", "BOUND", "CONSUMED"].includes(String(result.state)) && !context.candidateReceiptId) {
        throw { code: "INVALID_RESPONSE", retryable: false } satisfies ApiError;
      }
      if (["BOUND", "CONSUMED"].includes(String(result.state)) && (!context.nominationReceiptId || !context.finalReceiptId)) {
        throw { code: "INVALID_RESPONSE", retryable: false } satisfies ApiError;
      }
      setProviderBootstrap({ state: result.state as typeof states[number], expiresAt: result.expires_at });
      if (result.state === "EXPIRED" || result.state === "REVOKED") providerContext.current = null;
      return true;
    } catch (rawErr) { providerFailure(rawErr, context); return false; }
    finally { providerBusy.current = false; setLoading(false); }
  }, [providerFailure]);

  const bindProviderBootstrap = useCallback(async (): Promise<boolean> => {
    const context = providerContext.current;
    if (!context?.candidateReceiptId || !context.nominationReceiptId || providerBusy.current
        || providerBootstrap?.state !== "VERIFIED") return false;
    providerBusy.current = true; setLoading(true); setLastError(null);
    try {
      const result = await authRequest("/v2/identity/bootstrap/telegram/bind", {
        request_id: newRequestId("provider-bind"), pre_session_context_ref: context.contextRef,
        candidate_receipt_id: context.candidateReceiptId, nomination_receipt_id: context.nominationReceiptId,
      }, context.csrf);
      if (typeof result.provider_assertion_receipt_id !== "string" || !result.provider_assertion_receipt_id
          || result.nomination_receipt_id !== context.nominationReceiptId || result.bootstrap_audience !== context.audience
          || typeof result.expires_at !== "string") throw { code: "UNKNOWN", retryable: false, unknown: true } satisfies ApiError;
      if (providerContext.current !== context) return false;
      context.finalReceiptId = result.provider_assertion_receipt_id;
      setProviderBootstrap({ state: "BOUND", expiresAt: result.expires_at });
      return true;
    } catch (rawErr) { providerFailure(rawErr, context); return false; }
    finally { providerBusy.current = false; setLoading(false); }
  }, [providerBootstrap?.state, providerFailure]);

  const consumeProviderBootstrap = useCallback(async (): Promise<boolean> => {
    const context = providerContext.current;
    if (!context?.finalReceiptId || !context.nominationReceiptId || providerBusy.current || providerBootstrap?.state !== "BOUND") return false;
    providerBusy.current = true; setLoading(true); setLastError(null);
    try {
      const response = await authRequest("/v2/contracts/CR-02.bootstrap.session.establish.v1", {
        request_id: newRequestId("provider-consume"), idempotency_key: newRequestId("provider-consume-idem"),
        expected_version: 1, scope: { kind: "GLOBAL_OWNER" },
        input: { provider_assertion_receipt_id: context.finalReceiptId,
          nomination_receipt_id: context.nominationReceiptId, bootstrap_audience: context.audience },
      }, context.csrf, true);
      const result = response.result as Record<string, unknown> | undefined;
      if (!result || typeof result.session_id !== "string" || !result.session_id) {
        throw { code: "UNKNOWN", retryable: false, unknown: true } satisfies ApiError;
      }
      if (providerContext.current !== context) return false;
      setProviderBootstrap({ state: "CONSUMED", expiresAt: context.expiresAt });
      // Actual current cookie read, not receipt refs or result flags, controls
      // restricted UI. Never restore/reissue a bearer from the returned ID.
      providerContext.current = null;
      await readSession();
      return true;
    } catch (rawErr) { providerFailure(rawErr, context); return false; }
    finally { providerBusy.current = false; setLoading(false); }
  }, [providerBootstrap?.state, providerFailure, readSession]);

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
  const retryEntry = useCallback(async () => {
    if (await readSession()) return true;
    if (sessionReadStatus.current === "missing" && bridgeInfo.isTelegram)
      return establishWithTelegram();
    return false;
  }, [bridgeInfo.isTelegram, establishWithTelegram, readSession]);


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
        operatorRuntime.current = runtime.ft_operator_profile === true && runtime.environment === "pilot";
        setOperatorUI(operatorRuntime.current);
        setRuntimeEnvironment(runtime.environment);
        setProviderBootstrapAudience(typeof runtime.bootstrap_audience === "string"
          && runtime.bootstrap_audience.length > 0 && runtime.bootstrap_audience.length <= 128
          ? runtime.bootstrap_audience : null);
        synthetic = runtime.environment === "synthetic"
          && (capabilities as Record<string, unknown>).synthetic_personas === true;
      } catch (rawErr) {
        // Missing/unknown runtime capability NEVER falls back to test entry.
        setLastError(normalizeError(rawErr));
        setLoading(false);
        return;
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
        // Dedicated OIDC login also establishes a real HttpOnly cookie outside
        // WebApp. Hydrate that cookie on reload; never repeat provider exchange.
        await readSession();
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
        setLogoutNotice(null);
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
      if (env.result.session_id !== sessionId || env.result.state !== "ACTIVE" ||
          env.result.version !== sessionVersion + 1 ||
          !Number.isFinite(Date.parse(env.result.expires_at))) {
        clearLocalSession(true);
        return false;
      }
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

  // A visible but idle Telegram window may receive neither a resume event
  // nor a 401. Use the last server deadline for the local expiry screen only.
  // A session read/rotation in progress must settle before using its deadline.
  useEffect(() => {
    if (!operatorUI || !authenticated || !bridgeInfo.isTelegram || !sessionId ||
        !expiresAt || loading || ownerBootstrapRequired || nativeBootstrapSession) return;
    const deadline = Date.parse(expiresAt);
    if (!Number.isFinite(deadline)) return;

    let timer: number;
    function checkDeadline() {
      const remaining = deadline - Date.now();
      if (remaining <= 0) {
        handleUnauthenticated();
        return;
      }
      timer = window.setTimeout(checkDeadline, Math.min(remaining, 2_147_483_647));
    }
    checkDeadline();
    return () => window.clearTimeout(timer);
  }, [operatorUI, authenticated, bridgeInfo.isTelegram, sessionId, sessionVersion,
      expiresAt, loading, ownerBootstrapRequired, nativeBootstrapSession, handleUnauthenticated]);

  const idle = useIdle(operatorUI && authenticated && !ownerBootstrapRequired &&
    !nativeBootstrapSession ? sessionId : null, sessionVersion, handleUnauthenticated);

  // Rotate access only within the independently acknowledged idle window.
  // Normal refresh never writes a human activity timestamp.
  const attemptedRefresh = useRef<string | null>(null);
  useEffect(() => {
    if (!operatorUI || !authenticated || !bridgeInfo.isTelegram || !sessionId ||
        !expiresAt || loading || ownerBootstrapRequired || nativeBootstrapSession) return;
    const deadline = Date.parse(expiresAt);
    const key = JSON.stringify([sessionId, sessionVersion]);
    if (!Number.isFinite(deadline) || attemptedRefresh.current === key) return;
    let timer: number | undefined;
    const tryRefresh = () => {
      timer = undefined;
      const remaining = deadline - Date.now();
      if (remaining <= 0 || remaining > 120000 || document.visibilityState !== "visible" ||
          attemptedRefresh.current === key || !getCsrfToken()) return;
      const request = rotateWhenIdle(refreshSession, getCsrfToken);
      if (request) attemptedRefresh.current = key;
    };
    const activity = (event: Event) => {
      if (!event.isTrusted || document.visibilityState !== "visible" ||
          timer !== undefined || deadline - Date.now() > 120000) return;
      timer = window.setTimeout(tryRefresh, 450);
    };
    const renewWithinIdle = () => {
      if (idle.until.current > deadline + 1500 && timer === undefined) tryRefresh();
    };
    const renewal = window.setTimeout(renewWithinIdle, Math.max(0, deadline - Date.now() - 60000));
    document.addEventListener("visibilitychange", renewWithinIdle);
    const events = ["input", "keydown", "pointerdown", "wheel", "touchmove"];
    for (const name of events) document.addEventListener(name, activity, true);
    return () => {
      window.clearTimeout(timer);
      window.clearTimeout(renewal);
      document.removeEventListener("visibilitychange", renewWithinIdle);
      for (const name of events) document.removeEventListener(name, activity, true);
    };
  }, [operatorUI, authenticated, bridgeInfo.isTelegram, sessionId, sessionVersion,
      expiresAt, loading, ownerBootstrapRequired, nativeBootstrapSession, refreshSession, idle]);

  const revokeSession = useCallback(async (): Promise<void> => {
    setLoading(true);
    setLastError(null);
    let confirmed = false;
    try {
      if (authenticated && sessionId) {
        const {result} = await callContract<SessionRevokeResult>(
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
        confirmed = result?.session_id === sessionId && result.state === "REVOKED";
      }
    } catch (rawErr) {
      const err = normalizeError(rawErr);
      setLastError(err);
      setLastCorrelationId(err.correlation_id ?? null);
    } finally {
      clearLocalSession(false);
      setLogoutNotice(confirmed ? "confirmed" : "unconfirmed");
      setLoading(false);
    }
  }, [authenticated, clearLocalSession, sessionId, sessionVersion]);

  const sessionKey = useMemo(() => {
    if (!authenticated || !subjectId) {
      return null;
    }
    return `${subjectId}:${sessionId ?? "cookie"}:v${operatorUI ? viewVersion : sessionVersion}:c${capabilityVersion}`;
  }, [authenticated, capabilityVersion, sessionId, sessionVersion, subjectId, operatorUI, viewVersion]);

  const value: SessionContextValue = useMemo(
    () => ({
      idle, operatorUI, sessionOwner,
      runtimeEnvironment,
      providerBootstrap,
      providerClientState,
      providerBootstrapAvailable: runtimeEnvironment === "pilot" && providerBootstrapAudience !== null,
      providerNominationReady: providerBootstrap?.state === "VERIFIED"
        && Boolean(providerContext.current?.candidateReceiptId && providerContext.current?.nominationReceiptId),
      beginProviderBootstrap,
      launchProviderLogin,
      readProviderBootstrapStatus,
      bindProviderBootstrap,
      consumeProviderBootstrap,
      syntheticEntryAvailable,
      ownerBootstrapRequired,
      nativeBootstrapSession,
      nativeProjectSetup,
      bootstrapContextRef,
      firstOwner,
      firstOwnerReview,
      runFirstOwner,
      nativeTenantAdmitted,
      createNativeProject,
      nativeRegistration,
      nativeByobSetup,
      confirmNativeCustody,
      confirmNativeBindingStage,
      confirmNativeControl,
      confirmNativeBindingActivation,
      nativeReviewerApprovalId,
      confirmNativeRegistration,
      proveNativeRegistration,
      consumeNativeRegistration,
      approveNativeRegistration,
      retryEntry,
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
      logoutNotice,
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
      idle, operatorUI, sessionOwner,
      runtimeEnvironment,
      providerBootstrap,
      providerClientState,
      providerBootstrapAudience,
      beginProviderBootstrap,
      launchProviderLogin,
      readProviderBootstrapStatus,
      bindProviderBootstrap,
      consumeProviderBootstrap,
      syntheticEntryAvailable,
      ownerBootstrapRequired,
      nativeBootstrapSession,
      nativeProjectSetup,
      bootstrapContextRef,
      firstOwner,
      firstOwnerReview,
      runFirstOwner,
      nativeTenantAdmitted,
      createNativeProject,
      nativeRegistration,
      nativeByobSetup,
      confirmNativeCustody,
      confirmNativeBindingStage,
      confirmNativeControl,
      confirmNativeBindingActivation,
      nativeReviewerApprovalId,
      confirmNativeRegistration,
      proveNativeRegistration,
      consumeNativeRegistration,
      approveNativeRegistration,
      retryEntry,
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
      logoutNotice,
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
