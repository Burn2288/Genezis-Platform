import { sessionFetch } from "../api/sessionBoundary";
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
import {
  I18nContext,
  createI18nValue,
  normalizeLocale,
  useI18n,
  type Locale,
} from "../i18n";

export type PreferencesScopeSelector =
  | { kind: "TENANT"; tenant_id: string; resource_id?: string }
  | { kind: "GLOBAL_OWNER" };

export interface PreferencesResultPayload {
  locale: Locale;
  reduced_motion: boolean;
  version: number;
}

export type PreferencesSyncStatus =
  | "idle"
  | "loading"
  | "saving"
  | "saved"
  | "local_only"
  | "conflict"
  | "error"
  | "offline"
  | "unknown";

export type ContractCallOutcome<T> =
  | {
      ok: true;
      status: number;
      result: T;
      correlationId: string | null;
    }
  | {
      ok: false;
      status: number;
      code: string;
      correlationId: string | null;
      retryable: boolean;
    };

export type ContractCaller = <T>(
  commandId: string,
  body: Record<string, unknown>,
  isMutation: boolean,
) => Promise<ContractCallOutcome<T>>;

export interface PreferencesContextValue {
  locale: Locale;
  reducedMotion: boolean;
  osReducedMotion: boolean;
  effectiveReducedMotion: boolean;
  version: number;
  authenticated: boolean;
  scope: PreferencesScopeSelector;
  status: PreferencesSyncStatus;
  errorCode: string | null;
  errorCorrelationId: string | null;
  lastCorrelationId: string | null;
  refreshPreferences: () => Promise<void>;
  savePreferences: (next: {
    locale: Locale;
    reduced_motion: boolean;
  }) => Promise<boolean>;
  setLocaleQuick: (nextLocale: Locale) => Promise<boolean>;
}

export interface PreferencesProviderProps {
  authenticated?: boolean;
  scope?: PreferencesScopeSelector;
  communityDefaultLocale?: Locale;
  onUnauthenticated?: () => void;
  callContract?: ContractCaller;
  children: ReactNode;
}

const DEFAULT_SCOPE: PreferencesScopeSelector = { kind: "GLOBAL_OWNER" };
const REQUEST_TIMEOUT_MS = 15_000;

function resolveApiBase(): string {
  const meta = import.meta as ImportMeta & {
    env?: Record<string, string | undefined>;
  };
  const raw = meta.env?.VITE_API_BASE;
  if (raw && raw.trim().length > 0) {
    return raw.trim().replace(/\/+$/, "");
  }
  return "/v2/contracts";
}

function generateClientId(prefix: string): string {
  if (typeof crypto !== "undefined" && typeof crypto.randomUUID === "function") {
    return `${prefix}-${crypto.randomUUID()}`;
  }
  const rand = Math.floor(Math.random() * 1e12).toString(16);
  return `${prefix}-${Date.now().toString(16)}-${rand}`;
}

function readCookie(name: string): string | null {
  if (typeof document === "undefined" || !document.cookie) {
    return null;
  }
  const pairs = document.cookie.split(";");
  for (const pair of pairs) {
    const eq = pair.indexOf("=");
    if (eq < 0) {
      continue;
    }
    const key = pair.slice(0, eq).trim();
    if (key === name) {
      try {
        return decodeURIComponent(pair.slice(eq + 1).trim());
      } catch {
        return pair.slice(eq + 1).trim();
      }
    }
  }
  return null;
}

function detectBrowserLocale(fallback: Locale): Locale {
  if (typeof navigator !== "undefined" && typeof navigator.language === "string") {
    return normalizeLocale(navigator.language, fallback);
  }
  return fallback;
}

function detectOsReducedMotion(): boolean {
  if (typeof window === "undefined" || typeof window.matchMedia !== "function") {
    return false;
  }
  try {
    return window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  } catch {
    return false;
  }
}

async function defaultContractCaller<T>(
  commandId: string,
  body: Record<string, unknown>,
  isMutation: boolean,
): Promise<ContractCallOutcome<T>> {
  if (typeof navigator !== "undefined" && navigator.onLine === false) {
    return {
      ok: false,
      status: 0,
      code: "NETWORK_OFFLINE",
      correlationId: null,
      retryable: true,
    };
  }

  const controller = typeof AbortController !== "undefined" ? new AbortController() : null;
  const timer =
    controller !== null
      ? globalThis.setTimeout(() => controller.abort(), REQUEST_TIMEOUT_MS)
      : null;

  try {
    const headers: Record<string, string> = {
      "Content-Type": "application/json",
      "X-Contract-Manifest": "2",
    };
    if (isMutation) {
      const csrf = readCookie("genezis_csrf");
      if (csrf) {
        headers["X-CSRF-Token"] = csrf;
      }
    }

    const response = await sessionFetch(`${resolveApiBase()}/${encodeURIComponent(commandId)}`, {
      method: "POST",
      credentials: "same-origin",
      headers,
      body: JSON.stringify(body),
      signal: controller?.signal,
    });

    let parsed: Record<string, unknown> | null = null;
    try {
      const raw = (await response.json()) as unknown;
      if (raw && typeof raw === "object" && !Array.isArray(raw)) {
        parsed = raw as Record<string, unknown>;
      }
    } catch {
      parsed = null;
    }

    const correlationId =
      parsed && typeof parsed.correlation_id === "string" ? parsed.correlation_id : null;

    if (response.ok && parsed && "result" in parsed) {
      return {
        ok: true,
        status: response.status,
        result: parsed.result as T,
        correlationId,
      };
    }

    const code =
      (parsed && typeof parsed.code === "string" && parsed.code) ||
      (parsed && typeof parsed.error === "string" && parsed.error) ||
      (response.status === 401
        ? "UNAUTHENTICATED"
        : response.status === 403
          ? "FORBIDDEN"
          : response.status === 409
            ? "VERSION_CONFLICT"
            : response.status === 503
              ? "TEMPORARILY_UNAVAILABLE"
              : "INVALID_REQUEST");

    const retryable = Boolean(parsed && parsed.retryable === true);

    return {
      ok: false,
      status: response.status,
      code,
      correlationId,
      retryable,
    };
  } catch (err: unknown) {
    const isAbort =
      err instanceof Error && (err.name === "AbortError" || err.name === "TimeoutError");
    if (!isAbort && typeof navigator !== "undefined" && navigator.onLine === false) {
      return {
        ok: false,
        status: 0,
        code: "NETWORK_OFFLINE",
        correlationId: null,
        retryable: true,
      };
    }
    return {
      ok: false,
      status: 0,
      code: "UNKNOWN",
      correlationId: null,
      retryable: false,
    };
  } finally {
    if (timer !== null) {
      globalThis.clearTimeout(timer);
    }
  }
}

const DEFAULT_CONTEXT_VALUE: PreferencesContextValue = {
  locale: "ru",
  reducedMotion: false,
  osReducedMotion: false,
  effectiveReducedMotion: false,
  version: 1,
  authenticated: false,
  scope: DEFAULT_SCOPE,
  status: "idle",
  errorCode: null,
  errorCorrelationId: null,
  lastCorrelationId: null,
  refreshPreferences: async () => {},
  savePreferences: async () => false,
  setLocaleQuick: async () => false,
};

const PreferencesContext = createContext<PreferencesContextValue>(DEFAULT_CONTEXT_VALUE);

export function PreferencesProvider({
  authenticated = false,
  scope = DEFAULT_SCOPE,
  communityDefaultLocale = "ru",
  onUnauthenticated,
  callContract = defaultContractCaller,
  children,
}: PreferencesProviderProps) {
  const scopeKind = scope.kind;
  const scopeTenantId = scope.kind === "TENANT" ? scope.tenant_id : "";
  const scopeResourceId = scope.kind === "TENANT" ? (scope.resource_id ?? "") : "";

  const stableScope = useMemo<PreferencesScopeSelector>(() => {
    if (scopeKind === "TENANT" && scopeTenantId) {
      return scopeResourceId
        ? { kind: "TENANT", tenant_id: scopeTenantId, resource_id: scopeResourceId }
        : { kind: "TENANT", tenant_id: scopeTenantId };
    }
    return DEFAULT_SCOPE;
  }, [scopeKind, scopeTenantId, scopeResourceId]);

  const initialLocale = normalizeLocale(
    communityDefaultLocale,
    detectBrowserLocale("ru"),
  );

  const [locale, setLocale] = useState<Locale>(initialLocale);
  const [reducedMotion, setReducedMotion] = useState<boolean>(false);
  const [osReducedMotion, setOsReducedMotion] = useState<boolean>(() => detectOsReducedMotion());
  const [version, setVersion] = useState<number>(1);
  const [status, setStatus] = useState<PreferencesSyncStatus>(
    authenticated ? "loading" : "local_only",
  );
  const [errorCode, setErrorCode] = useState<string | null>(null);
  const [errorCorrelationId, setErrorCorrelationId] = useState<string | null>(null);
  const [lastCorrelationId, setLastCorrelationId] = useState<string | null>(null);

  const requestSeqRef = useRef<number>(0);
  const versionRef = useRef<number>(version);
  versionRef.current = version;

  const effectiveReducedMotion = reducedMotion || osReducedMotion;

  // Subscribe to OS/browser prefers-reduced-motion changes.
  useEffect(() => {
    if (typeof window === "undefined" || typeof window.matchMedia !== "function") {
      return;
    }
    const mq = window.matchMedia("(prefers-reduced-motion: reduce)");
    setOsReducedMotion(mq.matches);
    const onChange = (ev: MediaQueryListEvent) => {
      setOsReducedMotion(ev.matches);
    };
    mq.addEventListener("change", onChange);
    return () => {
      mq.removeEventListener("change", onChange);
    };
  }, []);

  // Synchronize document root lang and reduced-motion data attribute.
  useEffect(() => {
    if (typeof document !== "undefined" && document.documentElement) {
      document.documentElement.lang = locale;
      document.documentElement.dataset.reducedMotion = String(effectiveReducedMotion);
    }
  }, [locale, effectiveReducedMotion]);

  const readFromServer = useCallback(
    async (preserveConflictStatus: boolean) => {
      if (!authenticated) {
        setStatus("local_only");
        setErrorCode(null);
        setErrorCorrelationId(null);
        return;
      }

      const seq = ++requestSeqRef.current;
      if (!preserveConflictStatus) {
        setStatus("loading");
        setErrorCode(null);
        setErrorCorrelationId(null);
      }

      const outcome = await callContract<PreferencesResultPayload>(
        "CR-02.preferences.read.v1",
        {
          request_id: generateClientId("pref-read"),
          scope: stableScope,
          input: {},
        },
        false,
      );

      if (seq !== requestSeqRef.current) {
        return;
      }

      if (outcome.ok) {
        const nextLocale = normalizeLocale(outcome.result.locale, communityDefaultLocale);
        const nextReduced = Boolean(outcome.result.reduced_motion);
        const nextVersion =
          typeof outcome.result.version === "number" && outcome.result.version >= 1
            ? Math.floor(outcome.result.version)
            : 1;
        setLocale(nextLocale);
        setReducedMotion(nextReduced);
        setVersion(nextVersion);
        versionRef.current = nextVersion;
        setLastCorrelationId(outcome.correlationId);
        if (!preserveConflictStatus) {
          setStatus("idle");
          setErrorCode(null);
          setErrorCorrelationId(null);
        }
        return;
      }

      if (outcome.code === "UNAUTHENTICATED" || outcome.code === "SESSION_EXPIRED") {
        onUnauthenticated?.();
      }
      setErrorCode(outcome.code);
      setErrorCorrelationId(outcome.correlationId);
      if (outcome.code === "NETWORK_OFFLINE" || outcome.code === "OFFLINE_LIMITED") {
        setStatus("offline");
      } else if (outcome.code === "UNKNOWN") {
        setStatus("unknown");
      } else {
        setStatus("error");
      }
    },
    [authenticated, callContract, communityDefaultLocale, onUnauthenticated, stableScope],
  );

  const refreshPreferences = useCallback(async () => {
    await readFromServer(false);
  }, [readFromServer]);

  useEffect(() => {
    if (!authenticated) {
      setStatus("local_only");
      setErrorCode(null);
      setErrorCorrelationId(null);
      return;
    }
    void readFromServer(false);
  }, [authenticated, stableScope, readFromServer]);

  const savePreferences = useCallback(
    async (next: { locale: Locale; reduced_motion: boolean }): Promise<boolean> => {
      const normalizedLocale = normalizeLocale(next.locale, "ru");
      const nextReduced = Boolean(next.reduced_motion);

      if (!authenticated) {
        setLocale(normalizedLocale);
        setReducedMotion(nextReduced);
        setStatus("local_only");
        setErrorCode(null);
        setErrorCorrelationId(null);
        return true;
      }

      const seq = ++requestSeqRef.current;
      setStatus("saving");
      setErrorCode(null);
      setErrorCorrelationId(null);

      const outcome = await callContract<PreferencesResultPayload>(
        "CR-02.preferences.update.v1",
        {
          request_id: generateClientId("pref-upd"),
          scope: stableScope,
          input: {
            locale: normalizedLocale,
            reduced_motion: nextReduced,
          },
          idempotency_key: generateClientId("pref-idem"),
          expected_version: versionRef.current,
        },
        true,
      );

      if (seq !== requestSeqRef.current) {
        return false;
      }

      if (outcome.ok) {
        const savedLocale = normalizeLocale(outcome.result.locale, normalizedLocale);
        const savedReduced = Boolean(outcome.result.reduced_motion);
        const savedVersion =
          typeof outcome.result.version === "number" && outcome.result.version >= 1
            ? Math.floor(outcome.result.version)
            : versionRef.current;
        setLocale(savedLocale);
        setReducedMotion(savedReduced);
        setVersion(savedVersion);
        versionRef.current = savedVersion;
        setLastCorrelationId(outcome.correlationId);
        setStatus("saved");
        setErrorCode(null);
        setErrorCorrelationId(null);
        return true;
      }

      setErrorCode(outcome.code);
      setErrorCorrelationId(outcome.correlationId);

      if (outcome.code === "VERSION_CONFLICT") {
        setStatus("conflict");
        // Re-read authoritative server state without silently overwriting.
        await readFromServer(true);
        return false;
      }

      if (outcome.code === "UNAUTHENTICATED" || outcome.code === "SESSION_EXPIRED") {
        setStatus("error");
        onUnauthenticated?.();
        return false;
      }

      if (outcome.code === "NETWORK_OFFLINE" || outcome.code === "OFFLINE_LIMITED") {
        setStatus("offline");
        return false;
      }

      if (outcome.code === "UNKNOWN") {
        setStatus("unknown");
        return false;
      }

      setStatus("error");
      return false;
    },
    [authenticated, callContract, onUnauthenticated, readFromServer, stableScope],
  );

  const setLocaleQuick = useCallback(
    async (nextLocale: Locale): Promise<boolean> => {
      return savePreferences({ locale: nextLocale, reduced_motion: reducedMotion });
    },
    [reducedMotion, savePreferences],
  );

  const i18nValue = useMemo(() => createI18nValue(locale), [locale]);

  const contextValue = useMemo<PreferencesContextValue>(
    () => ({
      locale,
      reducedMotion,
      osReducedMotion,
      effectiveReducedMotion,
      version,
      authenticated,
      scope: stableScope,
      status,
      errorCode,
      errorCorrelationId,
      lastCorrelationId,
      refreshPreferences,
      savePreferences,
      setLocaleQuick,
    }),
    [
      locale,
      reducedMotion,
      osReducedMotion,
      effectiveReducedMotion,
      version,
      authenticated,
      stableScope,
      status,
      errorCode,
      errorCorrelationId,
      lastCorrelationId,
      refreshPreferences,
      savePreferences,
      setLocaleQuick,
    ],
  );

  return (
    <I18nContext.Provider value={i18nValue}>
      <PreferencesContext.Provider value={contextValue}>
        {children}
      </PreferencesContext.Provider>
    </I18nContext.Provider>
  );
}

export function usePreferences(): PreferencesContextValue {
  return useContext(PreferencesContext);
}

export { useI18n };
