import { useLayoutEffect, useRef, useState } from "react";
import { eligible, offer, submitOwner, type AuthorizeOwner, type OwnerGrant } from "../api/ownerTransfer";

type Props = {
  tenant: string;
  actor: string;
  en: boolean;
  grant?: OwnerGrant | null;
  authorize: AuthorizeOwner;
  finish: (state: "PENDING_ACCEPTANCE" | "COMPLETED" | "unknown") => void;
};

export function OwnerTransfer({ tenant, actor, grant, ...props }: Props) {
  if (!grant || grant.tenant !== tenant || grant.actor !== actor || !eligible(grant) ||
      typeof props.authorize !== "function") return null;
  return <Confirmation key={JSON.stringify(grant)} grant={grant} {...props} />;
}

function Confirmation({ grant: g, en, authorize, finish }: Omit<Props, "tenant" | "actor" | "grant"> &
  { grant: OwnerGrant }) {
  const [checked, check] = useState(false);
  const [busy, setBusy] = useState(false);
  const [expired, expire] = useState(false);
  const active = useRef<AbortController | null>(null);
  useLayoutEffect(() => {
    let timer: number;
    function tick() {
      const left = g.expiresAtMs - Date.now();
      if (left <= 0) {
        active.current?.abort();
        expire(true);
      } else timer = window.setTimeout(tick, Math.min(left, 2147483647));
    }
    tick();
    return () => { window.clearTimeout(timer); active.current?.abort(); };
  }, [g.expiresAtMs]);

  if (expired || !eligible(g)) return null;
  const initiating = g.command === offer;
  const title = initiating ? (en ? "Offer ownership" : "Предложить передачу владения")
    : (en ? "Accept ownership" : "Принять владение");
  async function confirm() {
    if (!checked || active.current || !eligible(g)) return;
    const controller = new AbortController();
    active.current = controller;
    setBusy(true);
    const result = await submitOwner(Object.freeze({ ...g }), authorize, controller.signal)
      .catch(() => "unknown" as const);
    if (controller.signal.aborted) return;
    if (result) return finish(result);
    active.current = null;
    check(false);
    setBusy(false);
  }

  const deadline = new Date(g.expiresAtMs);
  return <section aria-label={title} aria-busy={busy}>
    <h3>{title}</h3>
    <p>{en ? "Project" : "Проект"} <bdi>{g.tenant}</bdi> · {en ? "Version" : "Версия"} {g.version}</p>
    <p>{en ? "Owner" : "Владелец"} <bdi>{g.owner}</bdi> → {en ? "Recipient" : "Адресат"} <bdi>{g.recipient}</bdi></p>
    <p>{en ? "Valid until" : "Действует до"} <time dateTime={deadline.toISOString()}>
      {deadline.toLocaleString(en ? "en" : "ru", { timeZoneName: "short" })}</time></p>
    <p><strong>{initiating
      ? (en ? "Ownership changes only when the recipient accepts." : "Владелец сменится только после принятия заявки адресатом.")
      : (en ? "Acceptance immediately changes the project owner." : "После принятия владелец проекта сразу сменится.")}</strong>{" "}
      {en ? "The former owner’s delegated access will be revoked and pending invitations cancelled."
        : "Права, выданные по цепочке прежнего владельца, будут отозваны, а ожидающие приглашения отменены."}</p>
    <label><input type="checkbox" checked={checked} disabled={busy} onChange={e => check(e.target.checked)} />
      {en ? "I verified the recipient and understand the consequences" : "Я проверил адресата и понимаю последствия"}</label>
    <button type="button" disabled={!checked || busy} onClick={confirm}>{title}</button>
  </section>;
}
