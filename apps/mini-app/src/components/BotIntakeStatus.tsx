import { useRef, useState } from "react";
import { callContract, newRequestId } from "../api/client";
import type { CustodyReceiptStatusItem } from "../api/types";

const states: Record<string, [string, string]> = {
  PENDING_VALIDATION: ["Ожидает проверки", "Awaiting validation"],
  VERIFYING: ["Проверяется", "Verifying"],
  RETRYABLE_VALIDATION: ["Проверку можно повторить", "Validation can be retried"],
  VERIFIED: ["Проверен", "Verified"],
  REJECTED: ["Отклонён", "Rejected"],
  REVOKED: ["Отозвано", "Revoked"],
  EXPIRED: ["Срок истёк", "Expired"],
  ISSUED: ["Выдана", "Issued"],
  CONSUMED: ["Использована", "Consumed"],
  EXTERNAL_CONFIRMATION_PENDING: ["Ожидается внешнее подтверждение", "Awaiting external confirmation"],
};
type Status = {
  intake_request_id: string;
  intake_version: number;
  custody_receipt_id: string | null;
  receipt_state: string | null;
  state: string;
  receipt_usable: boolean;
  readiness: string;
  bot_identity: { bot_id: string } | null;
  expires_at: string;
};

export function BotIntakeStatus({ tenant, history, en, original }: {
  original?: string; tenant: string; history: readonly CustodyReceiptStatusItem[]; en: boolean;
}) {
  const [status, set] = useState<Status>();
  const [busy, wait] = useState(false);
  const [failed, fail] = useState(false);
  const seq = useRef(0);
  const label = (value: string) => states[value]?.[en ? 1 : 0] ?? (en ? "Unknown" : "Неизвестно");
  async function check(row: Pick<CustodyReceiptStatusItem, "intake_request_id"> & Partial<CustodyReceiptStatusItem>) {
    const generation = ++seq.current;
    set(undefined);
    fail(false);
    wait(true);
    try {
      const request_id = newRequestId("byob-status");
      const response = await callContract<Status>("CR-01.custody.status.v1", {
        request_id, scope: { kind: "TENANT", tenant_id: tenant },
        input: row.custody_receipt_id ? { custody_receipt_id: row.custody_receipt_id }
          : { original_request_id: row.intake_request_id },
      }, { mutation: false });
      const r = response.result;
      if (response.request_id !== request_id || r.intake_request_id !== row.intake_request_id ||
          (row.custody_receipt_id && r.custody_receipt_id !== row.custody_receipt_id) ||
          (row.bot_id && r.bot_identity && r.bot_identity.bot_id !== row.bot_id) ||
          !Number.isSafeInteger(r.intake_version) || r.intake_version < 1 ||
          !Number.isFinite(Date.parse(r.expires_at))) throw Error();
      if (generation === seq.current) set(r);
    } catch {
      if (generation === seq.current) fail(true);
    } finally {
      if (generation === seq.current) wait(false);
    }
  }
  return <details className="s3-scope">
    <summary>{en ? "Token intake status" : "Статус приёма токена"}</summary>
    {original && <button type="button" disabled={busy} onClick={() => void check({ intake_request_id: original })}>
      {en ? "Check the last request" : "Проверить последний запрос"}
    </button>}
    {!original && !history.length && <>
      <p>{en ? "No records in this session." : "В этой сессии записей нет."}</p>
      <details>
        <summary>{en ? "Already sent the token?" : "Уже отправили токен?"}</summary>
        <p>{en
          ? "Do not resend the token to check its status. Select “Refresh connections” below, then reopen “Token intake status”. If the bot appears, select “Check” next to it."
          : "Не отправляйте токен повторно для проверки. Нажмите «Обновить подключения» внизу и снова откройте «Статус приёма токена». Если появилась запись, нажмите «Проверить» рядом с ботом."}</p>
      </details>
    </>}
    <div className="s3-register">{history.map((row, i) => <button type="button" key={row.intake_request_id} disabled={busy}
      onClick={() => void check(row)}>
      {en ? "Check" : "Проверить"} · {row.purpose === "ROTATE" ? (en ? "Replacement" : "Замена")
        : (en ? "Connection" : "Подключение")} · {row.bot_id} · №{history.length - i}
    </button>)}</div>
    {busy && <p role="status">{en ? "Checking…" : "Проверяем…"}</p>}
    {failed && <p role="alert">{en ? "Status unavailable. Refresh connections." : "Статус недоступен. Обновите подключения."}</p>}
    {status && <div role="status">
      <p>{en ? "Intake" : "Приём"} · {label(status.state)} {status.bot_identity?.bot_id}</p>
      {status.receipt_state && <p>{en ? "Receipt" : "Квитанция"} · {label(status.receipt_state)}</p>}
      <p>{en ? "Expiry" : "Срок действия"} · {new Date(status.expires_at).toLocaleString(en ? "en-GB" : "ru-RU")}</p>
      {status.readiness === "EXTERNAL_CONFIRMATION_PENDING" && <p>{label(status.readiness)}</p>}
      {status.receipt_state && <p>{status.receipt_usable === true && status.receipt_state === "ISSUED" &&
        status.state === "VERIFIED" && status.readiness === "READY" && Date.parse(status.expires_at) > Date.now()
        ? (en ? "Available at last check" : "Доступна на момент проверки")
        : (en ? "Unavailable for use" : "Недоступна для использования")}</p>}
    </div>}
  </details>;
}
