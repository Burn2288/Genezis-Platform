import { sessionFetch, missingSession } from "../api/sessionBoundary";
import { getCsrfToken } from "./client";

export class ExternalEffectsDisabled extends Error {}

export class OnceQueueConflict extends Error {
  constructor(readonly code: "FT_ONCE_OTHER_UPDATE" | "FT_ONCE_NOT_FOUND") {
    super("409");
  }
}

export async function ftRequest<T>(
  endpoint: "projects" | "commands" | "connection",
  command: object,
  signal?: AbortSignal,
): Promise<T> {
  const token = getCsrfToken();
  if (!token) {
    missingSession();
    throw new Error("401");
  }
  const controller = new AbortController();
  const abort = () => controller.abort();
  signal?.addEventListener("abort", abort, { once: true });
  const timer = setTimeout(abort, 15000);
  try {
    const response = await sessionFetch(`/v2/contracts/FT.${endpoint}.v1`, {
      method: "POST",
      credentials: "same-origin",
      cache: "no-store",
      redirect: "error",
      signal: controller.signal,
      headers: {
        "Content-Type": "application/json",
        "X-Contract-Version": "1",
        "X-Contract-Manifest": "2",
        "X-CSRF-Token": token,
      },
      body: JSON.stringify(command),
    });
    if (
      (response.status === 403 || response.status === 409) &&
      endpoint === "commands" &&
      "op" in command &&
      command.op === "poll_membership_event"
    ) {
      const body = await response.json().catch(() => null);
      if (response.status === 409 &&
          (body?.code === "FT_ONCE_OTHER_UPDATE" || body?.code === "FT_ONCE_NOT_FOUND"))
        throw new OnceQueueConflict(body.code);
      if (response.status === 403 && body?.code === "EXTERNAL_EFFECTS_DISABLED")
        throw new ExternalEffectsDisabled("403");
    }
    if (!response.ok) throw new Error(String(response.status));
    const body = await response.json();
    if (
      typeof body?.correlation_id !== "string" ||
      !body.correlation_id.trim() ||
      !body.result ||
      body.error
    )
      throw Error();
    return body.result;
  } finally {
    clearTimeout(timer);
    signal?.removeEventListener("abort", abort);
  }
}
