import { useEffect, useRef, useState } from "react";
import { ResourceDisconnect } from "../screens/ResourceDisconnect";
import { callContract, newIdempotencyKey, newRequestId } from "../api/client";
import { confirmDevice, prepareDevice, proveDevice } from "../api/ftConnection";
import type { BotBindingItem, CustodyReceiptStatusItem, ManagedResourceItem } from "../api/types";

const commands = {
  intake: "CR-01.custody.intake.v1",
  rotate: "CR-01.binding.rotate.v1",
  disconnect: "CR-01.binding.disconnect.v1",
};
type Action = keyof typeof commands;
type Props = {
  binding: BotBindingItem;
  group: ManagedResourceItem;
  soleResource: boolean;
  receipts: readonly CustodyReceiptStatusItem[];
  subject: string;
  en: boolean;
  rememberIntake: (id: string) => void;
  finish: (result: "rotate" | "disconnect" | "unknown") => void;
};
type Request = {
  request_id: string;
  idempotency_key: string;
  expected_version: number;
  scope: { kind: "TENANT"; tenant_id: string };
  input: Record<string, unknown>;
};
type Pending = {
  action: Action;
  request: Request;
  challenge: Awaited<ReturnType<typeof confirmDevice>>;
};

export function BotLifecycle({ binding: b, group, soleResource, receipts, subject, en, finish, rememberIntake }: Props) {
  const t = (ru: string, english: string) => en ? english : ru;
  const [action, select] = useState<Action>();
  const [review, show] = useState(false);
  const [busy, wait] = useState(false);
  const [error, report] = useState("");
  const pending = useRef<Pending | undefined>(undefined);
  const live = useRef(false);
  const running = useRef(false);
  const field = useRef<HTMLInputElement>(null);
  const [receipt, setReceipt] = useState(() => {
    const matches = receipts.filter(r => r.purpose === "ROTATE" && r.receipt_usable === true &&
      r.receipt_state === "STORED" && r.binding_id === b.binding_id && r.resource_id === group.resource_id &&
      r.bot_id === b.bot_id && r.credential_version === b.credential_epoch && r.custody_receipt_id &&
      Date.parse(r.expires_at) > Date.now());
    // Never choose between multiple unused replacement credentials for the user.
    return matches.length === 1 ? { id: matches[0].custody_receipt_id, expires: Date.parse(matches[0].expires_at) } : undefined;
  });
  function clear() {
    if (pending.current) delete pending.current.request.input.token;
    pending.current = undefined;
    if (field.current) field.current.value = "";
  }
  useEffect(() => {
    live.current = true;
    return () => { live.current = false; clear(); };
  }, []);
  useEffect(() => {
    const p = pending.current;
    if (!p || !review || busy) return;
    const timer = window.setTimeout(() => {
      if (running.current || pending.current !== p) return;
      clear();
      show(false);
      report(t("Срок подтверждения истёк.", "Confirmation expired."));
    }, Math.max(0, p.challenge.expires - Date.now()));
    return () => window.clearTimeout(timer);
  }, [review, busy, en]);

  function build(kind: Action): Request {
    const request_id = newRequestId("byob");
    const input: Record<string, unknown> = { binding_id: b.binding_id };
    if (kind === "intake") {
      const token = field.current?.value.trim();
      if (field.current) field.current.value = "";
      if (!token || !group.evidence_id) throw Error();
      Object.assign(input, {
        token, purpose: "ROTATE", resource_id: group.resource_id, intent_id: request_id,
        control_evidence_id: group.evidence_id, expected_binding_version: b.version,
        expected_credential_epoch: b.credential_epoch,
      });
    } else if (kind === "rotate") {
      if (!receipt || receipt.expires <= Date.now()) throw Error();
      input.custody_receipt_id = receipt.id;
    }
    return {
      request_id, idempotency_key: newIdempotencyKey("byob"),
      scope: { kind: "TENANT", tenant_id: b.project_id },
      expected_version: kind === "intake" ? group.version : b.version, input,
    };
  }

  async function submit() {
    if (!action || running.current) return;
    running.current = true;
    wait(true);
    report("");
    let original: string | undefined;
    let sent = false;
    try {
      const command = commands[action];
      if (!review) {
        const request = build(action);
        const device = await prepareDevice(subject, b.project_id);
        if (!live.current) return;
        const challenge = await confirmDevice(device, command, request);
        if (!live.current) return;
        if (challenge.enrolling) throw Error();
        pending.current = { action, request, challenge };
        show(true);
        return;
      }
      const p = pending.current;
      if (!p || p.action !== action || Date.now() >= p.challenge.expires) throw Error();
      const { request, challenge } = p;
      const proof = await proveDevice(challenge.device, command, request, challenge.challenge,
        challenge.expires, () => live.current);
      if (!live.current) return;
      if (Date.now() >= challenge.expires || (action === "rotate" && (!receipt || Date.now() >= receipt.expires))) throw Error();
      if (action === "intake") original = request.request_id;
      sent = true;
      const response = await callContract<Record<string, unknown>>(command,
        { ...request, security_references: { proof_id: proof } }, { mutation: true });
      clear();
      if (!live.current) return;
      show(false);
      if (response.request_id !== request.request_id) throw Error();
      const r = response.result;
      if (action === "intake") {
        const expires = Date.parse(String(r.expires_at));
        if (r.state !== "STORED" || r.receipt_usable !== true || r.bot_id !== b.bot_id ||
            typeof r.custody_receipt_id !== "string" || !r.custody_receipt_id.trim() ||
            r.custody_receipt_id === b.custody_receipt_id || !(expires > Date.now())) throw Error();
        setReceipt({ id: r.custody_receipt_id, expires });
        select("rotate");
      } else {
        if (r.binding_id !== b.binding_id || r.version !== b.version + 1 ||
            typeof r.operation_id !== "string" || !r.operation_id.trim() ||
            (action === "rotate" ? r.state !== "ACTIVE" || r.credential_epoch !== b.credential_epoch + 1
              : r.state !== "DISABLED" || r.external_state !== "UNKNOWN")) throw Error();
        finish(action);
      }
    } catch {
      clear();
      if (!live.current) return;
      show(false);
      if (original) rememberIntake(original);
      if (sent) finish("unknown");
      else report(t("Не удалось подтвердить действие. Проверьте устройство и срок подтверждения.",
        "Could not confirm. Check the registered device and confirmation expiry."));
    } finally {
      running.current = false;
      if (live.current) wait(false);
    }
  }

  if (!action) return <div className="stack-sm">
    {group.evidence_id && <button className="r4-secondary" onClick={() => select("intake")}>{t("Заменить токен", "Replace token")}</button>}
    {receipt && receipt.expires > Date.now() && <button className="r4-secondary" onClick={() => select("rotate")}>
      {t("Продолжить замену токена", "Resume token replacement")}</button>}
    {soleResource
      ? <ResourceDisconnect binding={b} resource={group} refresh={() => finish("disconnect")} />
      : <button className="r4-danger" type="button" onClick={() => select("disconnect")}>
          {t("Отключить привязку целиком", "Disconnect entire binding")}
        </button>}
  </div>;
  return <form data-r4-level="lifecycle" className="r4-form s3-scope" onSubmit={e => { e.preventDefault(); void submit(); }}>
    <div className="s3-heading">
      <strong>{action === "disconnect" ? t("Отключение бота", "Disconnect bot") : t("Замена токена", "Replace token")}</strong>
      <span className="r6-meta">{review ? t("Подтверждение", "Confirmation") : t("Проверка", "Review")}</span>
    </div>
    <p>{action === "disconnect"
      ? t("Бот перестанет обслуживать все ресурсы этой привязки. Отключение не отзывает токен в Telegram.",
          "The bot will stop serving all resources on this binding. Disconnecting does not revoke the Telegram token.")
      : action === "intake"
        ? t("Введите новый токен этого же бота. После проверки отдельно подтвердите замену.",
            "Enter a new token for this same bot. Confirm replacement separately after verification.")
        : t("Бот проверен. Подтвердите переход на новый токен.", "Bot verified. Confirm the switch to the new token.")}</p>
    <strong>{group.name} · <bdi>{b.bot_id}</bdi></strong>
    {action === "rotate" && receipt && <p>{t("Завершите до", "Complete before")} {new Date(receipt.expires).toLocaleString(en ? "en-GB" : "ru-RU")}</p>}
    {action === "intake" && !review && <label>{t("Новый токен", "New token")}
      <input type="password" required ref={field} autoComplete="off" spellCheck={false} disabled={busy} />
    </label>}
    <button className={action === "disconnect" ? "r4-danger" : "r4-primary"} type="submit" disabled={busy}>{review ? t("Подтвердить на устройстве", "Confirm on device")
      : action === "disconnect" ? t("Перейти к отключению", "Review disconnection")
        : action === "intake" ? t("Проверить токен", "Verify token") : t("Перейти к замене", "Review replacement")}</button>
    <button data-r4-back className="r4-back" type="button" disabled={busy} onClick={() => { clear(); show(false); report(""); select(undefined); }}>
      {t("Назад", "Back")}</button>
    {error && <p role="alert">{error}</p>}
  </form>;
}
