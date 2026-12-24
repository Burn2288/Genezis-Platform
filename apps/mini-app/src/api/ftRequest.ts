import { sessionFetch, missingSession } from "../api/sessionBoundary";
import { getCsrfToken } from "./client";

export async function ftRequest<T>(
  endpoint: "projects" | "commands",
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
