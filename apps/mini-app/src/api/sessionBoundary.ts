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
  // An optional hours lookup has its own retry UI. A transient failure there
  // must not tear down the open support form or discard an unsent message.
  const hoursLookup = typeof args[0] === "string" &&
    args[0].endsWith("/CR-11.ticket.get_availability.v1");
  if (
    listener === current &&
    (response.status === 401 || (response.status === 503 && !hoursLookup))
  )
    listener?.(response.status);
  return response;
}
