import { sessionFetch } from "../api/sessionBoundary";
/**
 * DEV-25 S2: Contract manifest 2 HTTP client for GENEZIS Mini App.
 *
 * - Sends `POST /v2/contracts/{childID}` with `X-Contract-Manifest: 2`,
 *   `Content-Type: application/json`, `credentials: "same-origin"`,
 *   and `X-CSRF-Token` from the `genezis_csrf` cookie on mutations.
 * - Never stores secrets or session tokens in localStorage/sessionStorage or URLs.
 * - Network timeout maps to `UNKNOWN` without auto-retry.
 * - Offline navigator state maps to `OFFLINE_LIMITED` / `NETWORK_OFFLINE`.
 */
import type {
  ApiError,
  ApiFieldError,
  ContractEnvelope,
  SyntheticEntryResult,
  SyntheticPersona,
} from "./types";

const DEFAULT_TIMEOUT_MS = 15_000;
const CSRF_COOKIE_NAME = "genezis_csrf";

export function resolveApiBase(): string {
  const meta = import.meta as ImportMeta & {
    env?: Record<string, string | undefined>;
  };
  const raw = meta.env?.VITE_API_BASE;
  if (raw && raw.trim().length > 0) {
    return raw.trim().replace(/\/+$/, "");
  }
  return "/v2/contracts";
}

export function newRequestId(prefix = "req"): string {
  if (typeof crypto !== "undefined" && typeof crypto.randomUUID === "function") {
    return `${prefix}-${crypto.randomUUID()}`;
  }
  const rand = Math.floor(Math.random() * 1e12).toString(16);
  return `${prefix}-${Date.now().toString(16)}-${rand}`;
}

export function newIdempotencyKey(prefix = "idem"): string {
  return newRequestId(prefix);
}

export function getCsrfToken(): string | null {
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
    if (key === CSRF_COOKIE_NAME) {
      const rawVal = pair.slice(eq + 1).trim();
      try {
        return decodeURIComponent(rawVal);
      } catch {
        return rawVal;
      }
    }
  }
  return null;
}

export function isApiError(err: unknown): err is ApiError {
  if (!err || typeof err !== "object") {
    return false;
  }
  const candidate = err as Partial<ApiError>;
  return typeof candidate.code === "string" && typeof candidate.retryable === "boolean";
}

function makeApiError(fields: ApiError): ApiError {
  return fields;
}

function mapStatusToDefaultCode(status: number): string {
  switch (status) {
    case 401:
      return "UNAUTHENTICATED";
    case 403:
      return "FORBIDDEN";
    case 404:
      return "NOT_FOUND";
    case 409:
      return "VERSION_CONFLICT";
    case 429:
      return "RATE_LIMITED";
    case 503:
      return "TEMPORARILY_UNAVAILABLE";
    default:
      return "INVALID_REQUEST";
  }
}

export interface CallContractOptions {
  readonly mutation?: boolean;
  readonly signal?: AbortSignal;
  readonly timeoutMs?: number;
}

export async function callContract<TResult>(
  childId: string,
  body: Record<string, unknown>,
  options: CallContractOptions = {},
): Promise<ContractEnvelope<TResult>> {
  if (typeof navigator !== "undefined" && navigator.onLine === false) {
    throw makeApiError({
      code: "NETWORK_OFFLINE",
      correlation_id: null,
      retryable: true,
      httpStatus: 0,
      offline: true,
      unknown: false,
    });
  }

  const timeoutMs = options.timeoutMs ?? DEFAULT_TIMEOUT_MS;
  const controller = typeof AbortController !== "undefined" ? new AbortController() : null;
  let timedOut = false;

  const onExternalAbort = () => {
    controller?.abort();
  };
  if (options.signal && controller) {
    if (options.signal.aborted) {
      controller.abort();
    } else {
      options.signal.addEventListener("abort", onExternalAbort, { once: true });
    }
  }

  const timer =
    controller !== null
      ? globalThis.setTimeout(() => {
          timedOut = true;
          controller.abort();
        }, timeoutMs)
      : null;

  try {
    const headers: Record<string, string> = {
      "Content-Type": "application/json",
      "X-Contract-Manifest": "2",
    };
    if (childId === "FT.platform.admin.v1" || childId === "FT.session.idle.v1" || childId === "FT.support.schedule.v1") {
      headers["X-Contract-Version"] = "1";
    }
    if (options.mutation) {
      const csrf = getCsrfToken();
      if (csrf) {
        headers["X-CSRF-Token"] = csrf;
      }
    }

    const url = `${resolveApiBase()}/${encodeURIComponent(childId)}`;
    const response = await sessionFetch(url, {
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

    if (
      response.ok &&
      parsed &&
      "result" in parsed &&
      typeof parsed.request_id === "string"
    ) {
      return {
        request_id: parsed.request_id,
        result: parsed.result as TResult,
        correlation_id: correlationId ?? "",
      };
    }

    const code =
      (parsed && typeof parsed.code === "string" && parsed.code) ||
      (parsed && typeof parsed.error === "string" && parsed.error) ||
      mapStatusToDefaultCode(response.status);

    const retryable = Boolean(parsed && parsed.retryable === true);
    const fieldErrors = Array.isArray(parsed?.field_errors)
      ? (parsed.field_errors as ApiFieldError[])
      : undefined;

    throw makeApiError({
      code,
      correlation_id: correlationId,
      retryable,
      httpStatus: response.status,
      offline: false,
      unknown: false,
      field_errors: fieldErrors,
    });
  } catch (err: unknown) {
    if (isApiError(err)) {
      throw err;
    }
    const isAbort =
      timedOut ||
      (err instanceof Error && (err.name === "AbortError" || err.name === "TimeoutError"));
    if (!isAbort && typeof navigator !== "undefined" && navigator.onLine === false) {
      throw makeApiError({
        code: "NETWORK_OFFLINE",
        correlation_id: null,
        retryable: true,
        httpStatus: 0,
        offline: true,
        unknown: false,
      });
    }
    // Network timeout or indeterminate transport error -> UNKNOWN with ZERO auto-retry.
    throw makeApiError({
      code: "UNKNOWN",
      correlation_id: null,
      retryable: false,
      httpStatus: 0,
      offline: false,
      unknown: true,
    });
  } finally {
    if (timer !== null) {
      globalThis.clearTimeout(timer);
    }
    if (options.signal) {
      options.signal.removeEventListener("abort", onExternalAbort);
    }
  }
}

/**
 * Calls the loopback-only Synthetic Functional Test Adapter (`POST /v2/testing/synthetic-entry`)
 * to obtain a signed short-lived `launch_context`. Does NOT set cookies or grant authority;
 * caller MUST subsequently execute `CR-02.session.establish.v1`.
 */
export async function syntheticEntry(persona: SyntheticPersona): Promise<SyntheticEntryResult> {
  if (typeof navigator !== "undefined" && navigator.onLine === false) {
    throw makeApiError({
      code: "NETWORK_OFFLINE",
      correlation_id: null,
      retryable: true,
      httpStatus: 0,
      offline: true,
      unknown: false,
    });
  }

  const response = await fetch("/v2/testing/synthetic-entry", {
    method: "POST",
    credentials: "same-origin",
    headers: {
      "Content-Type": "application/json",
    },
    body: JSON.stringify({ persona }),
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

  if (response.ok && parsed && typeof parsed.launch_context === "string") {
    return parsed as unknown as SyntheticEntryResult;
  }

  const code =
    (parsed && typeof parsed.code === "string" && parsed.code) ||
    (parsed && typeof parsed.error === "string" && parsed.error) ||
    mapStatusToDefaultCode(response.status);

  throw makeApiError({
    code,
    correlation_id:
      parsed && typeof parsed.correlation_id === "string" ? parsed.correlation_id : null,
    retryable: response.status === 503,
    httpStatus: response.status,
    offline: false,
    unknown: false,
  });
}
