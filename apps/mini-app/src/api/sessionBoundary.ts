type Listener = (status: 401 | 503) => void;
let current: Listener | undefined;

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
  const response = await fetch(...args);
  if (
    listener === current &&
    (response.status === 401 || response.status === 503)
  )
    listener?.(response.status);
  return response;
}
