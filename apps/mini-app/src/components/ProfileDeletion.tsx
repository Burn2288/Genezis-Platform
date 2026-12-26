import { useEffect, useState } from "react";
import { sessionFetch } from "../api/sessionBoundary";
import { getCsrfToken, newRequestId } from "../api/client";

async function ownerContract<T>(
  command: "CR-15.profile.delete.v1" | "CR-15.profile.deletion.read.v1",
  body: object, signal: AbortSignal,
) {
  const csrf = getCsrfToken();
  if (!csrf) throw Error();
  const response = await sessionFetch(`/v2/contracts/${command}`, {
    method: "POST", credentials: "same-origin", mode: "same-origin",
    cache: "no-store", redirect: "error", signal: AbortSignal.any([signal, AbortSignal.timeout(15000)]),
    headers: { "Content-Type": "application/json", "X-Contract-Manifest": "2",
      "X-Contract-Version": "1", "X-CSRF-Token": csrf },
    body: JSON.stringify(body),
  });
  if (!response.ok) throw Error();
  const envelope = await response.json();
  if (!envelope?.result || envelope.error || typeof envelope.correlation_id !== "string" ||
      !envelope.correlation_id.trim()) throw Error();
  return envelope as { request_id: string; result: T };
}

const scope = { kind: "GLOBAL_OWNER" };
const key = (subject: string) => JSON.stringify(["profile-deletion", subject]);
const valid = (value: unknown): value is string =>
  typeof value === "string" && /^[a-zA-Z0-9_.:-]{1,128}$/.test(value);

export function savedDeletion(subject: string) {
  try {
    const value = sessionStorage.getItem(key(subject));
    return valid(value) ? value : null;
  } catch { return null; }
}

export function rememberDeletion(subject: string, operation: string | null) {
  try {
    if (operation) sessionStorage.setItem(key(subject), operation);
    else sessionStorage.removeItem(key(subject));
  } catch { /* The owner's projection can recover the operation after reload. */ }
}

type Pending = {
  profile_id: string; version: number; state: string; profile_state: string;
  privacy_epoch: number; operation_id: string; fields: Record<string, unknown>;
};

export async function requestDeletion(profile: { profile_id: string; version: number },
  reason_code: string, signal: AbortSignal, idempotency_key: string) {
  const request_id = newRequestId("delete");
  const response = await ownerContract<Pending>("CR-15.profile.delete.v1", {
    request_id, scope, expected_version: profile.version,
    idempotency_key,
    input: { confirmation: "DELETE_PROFILE", confirmation_ref: profile.profile_id, reason_code },
  }, signal);
  const r = response.result;
  if (signal.aborted || response.request_id !== request_id || r.profile_id !== profile.profile_id ||
      r.version !== profile.version + 1 || r.state !== "DELETION_PENDING" ||
      r.profile_state !== "DISABLED" || !valid(r.operation_id) ||
      !Number.isSafeInteger(r.privacy_epoch) || r.privacy_epoch < 1 ||
      !r.fields || typeof r.fields !== "object" || Array.isArray(r.fields) ||
      Object.keys(r.fields).length !== 0) throw Error();
  return r.operation_id;
}

type Status = {
  operation_id: string; state: "PENDING" | "RUNNING" | "COMPLETED";
  visibility_denied: boolean; completed_at: string | null;
};

export function DeletionStatus({ operation, ru, onComplete }: {
  operation: string; ru: boolean; onComplete: (id: string) => void;
}) {
  const [revision, refresh] = useState(0);
  const [result, setResult] = useState<Status | null>();
  useEffect(() => {
    const controller = new AbortController();
    const signal = controller.signal;
    const request_id = newRequestId("deletion-status");
    setResult(undefined);
    ownerContract<Status>("CR-15.profile.deletion.read.v1", {
      request_id, scope, input: { operation_id: operation },
    }, signal).then(response => {
      if (signal.aborted) return;
      const r = response.result;
      if (response.request_id !== request_id || r.operation_id !== operation ||
          !["PENDING", "RUNNING", "COMPLETED"].includes(r.state) || r.visibility_denied !== true ||
          (r.state === "COMPLETED"
            ? !r.completed_at?.endsWith("Z") || !Number.isFinite(Date.parse(r.completed_at))
            : r.completed_at !== null)) throw Error();
      setResult(r);
      if (r.state === "COMPLETED") onComplete(operation);
    }).catch(() => { if (!signal.aborted) setResult(null); });
    return () => controller.abort();
  }, [operation, revision, onComplete]);

  return <section className="card stack-sm" data-testid="profile-deletion-status">
    <h2>{ru ? "Удаление профиля" : "Profile deletion"}</h2>
    <p role="status">{result === undefined ? (ru ? "Проверяем статус…" : "Checking status…")
      : !result ? (ru ? "Не удалось подтвердить статус удаления." : "Could not verify deletion status.")
      : result.state === "COMPLETED" ? (ru ? "Удаление завершено " : "Deletion completed ") +
        new Date(result.completed_at!).toLocaleString(ru ? "ru" : "en")
      : result.state === "PENDING" ? (ru ? "Профиль скрыт. Запрос в очереди." : "Profile hidden. Request queued.")
      : (ru ? "Профиль скрыт. Удаление продолжается." : "Profile hidden. Deletion in progress.")}</p>
    {result?.state !== "COMPLETED" && <button type="button" className="btn-secondary"
      disabled={result === undefined} onClick={() => refresh(n => n + 1)}>
      {ru ? "Проверить состояние удаления" : "Check deletion status"}
    </button>}
  </section>;
}
