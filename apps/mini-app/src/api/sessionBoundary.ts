type Listener = (status: 401 | 503) => void;
let current: Listener | undefined;
let activeRequests = 0;
let rotation: { done: Promise<boolean>; csrf: () => string | null } | null = null;

// The refresh request starts synchronously. Other requests made during it
// wait for the cookie pair, never resending an already dispatched mutation.
export function rotateWhenIdle(start: () => Promise<boolean>, csrf: () => string | null) {
  if (rotation || activeRequests) return null;
  const done = start().finally(() => { rotation = null; });
  rotation = { done, csrf };
  return done;
}

export function observeSession(listener: Listener) {
  current = listener;
  return () => {
    if (current === listener) current = undefined;
  };
}

export function missingSession() {
  current?.(401);
}

// Bind the response to the session that initiated the request. Never replay it.
export async function sessionFetch(...args: Parameters<typeof fetch>) {
  const listener = current;
  const pending = rotation;
  if (pending) {
    if (!(await pending.done) || listener !== current || args[1]?.signal?.aborted)
      throw new Error("Session changed before dispatch");
    const headers = new Headers(args[1]?.headers);
    if (headers.has("X-CSRF-Token")) {
      const csrf = pending.csrf();
      if (!csrf) throw new Error("Missing CSRF after refresh");
      headers.set("X-CSRF-Token", csrf);
      args[1] = { ...args[1], headers };
    }
  }
  activeRequests++;
  let response: Response;
  try {
    response = await fetch(...args);
  } finally {
    activeRequests--;
  }
  // These reads have local retry controls. Keep an unsent support message
  // or a confirmed team mutation visible when its follow-up read fails.
  const localRead = typeof args[0] === "string" &&
    (args[0].endsWith("/CR-11.ticket.get_availability.v1") ||
     args[0].endsWith("/CR-12.team.list.v1"));
  if (
    listener === current &&
    (response.status === 401 || (response.status === 503 && !localRead))
  )
    listener?.(response.status);
  return response;
}
